//! Durable metadata normalization and conservative local title enrichment.
use crate::tasks;
use serde_json::Value;
use sqlx::PgPool;
use std::time::Duration;
use tokio::sync::watch;
use uuid::Uuid;
const LEASE: Duration = Duration::from_secs(300);
const POLL: Duration = Duration::from_secs(5);

pub async fn run(pool: PgPool, mut shutdown: watch::Receiver<bool>) {
    let worker = format!("media-metadata-{}", Uuid::new_v4());
    loop {
        if *shutdown.borrow() {
            return;
        }
        match tasks::claim_kind(&pool, "media.metadata", &worker, LEASE).await {
            Ok(Some(task)) => {
                if let Err(error) = process(&pool, &task, &worker).await {
                    let _ = tasks::fail_attempt(
                        &pool,
                        task.id,
                        &worker,
                        task.attempts,
                        error,
                        Duration::from_secs(30),
                    )
                    .await;
                }
            }
            Ok(None) | Err(_) => tokio::select! {
                _ = tokio::time::sleep(POLL)=>{}, changed=shutdown.changed()=>if changed.is_err()||*shutdown.borrow(){return}
            },
        }
    }
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct MetadataCandidate {
    id: Uuid,
    server_id: Uuid,
    title: String,
    release_year: Option<i32>,
    original_title: Option<String>,
    preferred_language: Option<String>,
    metadata_locked: bool,
}

#[derive(Debug, serde::Deserialize)]
struct TmdbSearch {
    #[serde(default)]
    results: Vec<TmdbMovie>,
    total_pages: Option<u32>,
    page: Option<u32>,
}

#[derive(Debug, serde::Deserialize)]
struct TmdbMovie {
    id: i64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    original_title: String,
    release_date: Option<String>,
    vote_average: Option<f64>,
    #[serde(default)]
    genre_ids: Vec<i64>,
    overview: Option<String>,
    poster_path: Option<String>,
    backdrop_path: Option<String>,
    production_countries: Option<Vec<TmdbCountry>>,
    spoken_languages: Option<Vec<TmdbLanguage>>,
}

#[derive(Debug, serde::Deserialize)]
struct TmdbCountry {
    iso_3166_1: String,
}

#[derive(Debug, serde::Deserialize)]
struct TmdbLanguage {
    iso_639_1: String,
}

#[derive(Debug, serde::Deserialize)]
struct TmdbCredits {
    #[serde(default)]
    cast: Vec<TmdbCast>,
}

#[derive(Debug, serde::Deserialize)]
struct TmdbCast {
    name: String,
}

async fn process(pool: &PgPool, task: &tasks::Task, worker: &str) -> Result<(), &'static str> {
    let force_provider = task
        .payload
        .get("force_provider")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let item_id = task
        .payload
        .get("item_id")
        .and_then(Value::as_str)
        .and_then(|value| Uuid::parse_str(value).ok())
        .ok_or("metadata_invalid_payload")?;
    let candidate: MetadataCandidate = sqlx::query_as(
        "SELECT id,server_id,title,release_year,original_title,languages[1] AS preferred_language,metadata_locked FROM media_items WHERE id=$1",
    )
    .bind(item_id)
    .fetch_optional(pool)
    .await
    .map_err(|_| "metadata_read_failed")?
    .ok_or("metadata_missing")?;
    let normalized = normalize(&candidate.title);
    let year = year_from_title(&candidate.title).or(candidate.release_year);
    let mut tx = pool.begin().await.map_err(|_| "metadata_begin_failed")?;
    if !fence(&mut tx, task, worker).await? {
        return Err("metadata_lease_lost");
    }
    sqlx::query("UPDATE media_items SET normalized_title=CASE WHEN metadata_locked THEN normalized_title ELSE $2 END,release_year=CASE WHEN metadata_locked THEN release_year ELSE COALESCE(release_year,$3) END,metadata_source=CASE WHEN metadata_locked THEN metadata_source ELSE 'filename' END,updated_at=clock_timestamp() WHERE id=$1")
        .bind(item_id).bind(&normalized).bind(year).execute(&mut *tx).await.map_err(|_|"metadata_write_failed")?;
    tx.commit().await.map_err(|_| "metadata_commit_failed")?;
    if !candidate.metadata_locked || force_provider {
        if let Some(token) = tmdb_token() {
            if let Some(movie) = fetch_tmdb_match(
                &candidate.title,
                candidate.original_title.as_deref(),
                candidate.preferred_language.as_deref(),
                year,
                &token,
            )
            .await?
            {
                persist_tmdb(pool, task, worker, &candidate, &movie, &token).await?;
            }
        }
    }
    let mut tx = pool.begin().await.map_err(|_| "metadata_begin_failed")?;
    if !fence(&mut tx, task, worker).await? {
        return Err("metadata_lease_lost");
    }
    if !tasks::complete_attempt(&mut *tx, task.id, worker, task.attempts)
        .await
        .map_err(|_| "metadata_complete_failed")?
    {
        return Err("metadata_lease_lost");
    }
    tx.commit().await.map_err(|_| "metadata_commit_failed")?;
    Ok(())
}

fn valid_image_path(value: &str) -> bool {
    value.starts_with('/')
        && value.len() <= 512
        && !value.chars().any(char::is_control)
        && !value.contains("..")
        && !value.contains('\\')
}

fn normalize(value: &str) -> String {
    value
        .chars()
        .flat_map(char::to_lowercase)
        .filter(|value| value.is_alphanumeric())
        .collect()
}

fn year_from_title(title: &str) -> Option<i32> {
    title
        .split(|value: char| !value.is_ascii_digit())
        .find_map(|part| {
            (part.len() == 4)
                .then(|| part.parse::<i32>().ok())
                .flatten()
        })
        .filter(|year| (1800..=3000).contains(year))
}

fn tmdb_token() -> Option<String> {
    let value = std::env::var("YUNOVA_TMDB_READ_ACCESS_TOKEN").ok()?;
    (!value.is_empty() && value.len() <= 4096 && !value.chars().any(char::is_control))
        .then_some(value)
}

async fn fetch_tmdb_match(
    title: &str,
    alternate_title: Option<&str>,
    language: Option<&str>,
    year: Option<i32>,
    token: &str,
) -> Result<Option<TmdbMovie>, &'static str> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "metadata_provider_unavailable")?;
    let query_title = alternate_title
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(title);
    let language = language
        .filter(|value| {
            value.len() <= 16
                && value
                    .chars()
                    .all(|value| value.is_ascii_alphanumeric() || value == '-')
        })
        .unwrap_or("en-US");
    let mut request = client
        .get("https://api.themoviedb.org/3/search/movie")
        .bearer_auth(token)
        .query(&[
            ("query", query_title),
            ("language", language),
            ("include_adult", "false"),
        ]);
    if let Some(year) = year {
        request = request.query(&[("year", year.to_string())]);
    }
    let response = request
        .send()
        .await
        .map_err(|_| "metadata_provider_unavailable")?;
    if !response.status().is_success() {
        return Err("metadata_provider_failed");
    }
    let result: TmdbSearch = response
        .json()
        .await
        .map_err(|_| "metadata_provider_invalid")?;
    if result.page.is_some_and(|page| page != 1)
        || result.total_pages.is_some_and(|pages| pages == 0)
    {
        return Ok(None);
    }
    let expected = normalize(title);
    if expected.len() < 2 {
        return Ok(None);
    }
    let matches: Vec<TmdbMovie> = result
        .results
        .into_iter()
        .filter(|movie| {
            let title_match =
                normalize(&movie.title) == expected || normalize(&movie.original_title) == expected;
            let year_match = year.is_none_or(|year| {
                movie
                    .release_date
                    .as_deref()
                    .and_then(|date| date.get(..4))
                    .and_then(|value| value.parse::<i32>().ok())
                    .is_some_and(|candidate| candidate == year)
            });
            title_match && year_match
        })
        .collect();
    if matches.len() != 1 {
        return Ok(None);
    }
    Ok(matches.into_iter().next())
}

async fn persist_tmdb(
    pool: &PgPool,
    task: &tasks::Task,
    worker: &str,
    candidate: &MetadataCandidate,
    movie: &TmdbMovie,
    token: &str,
) -> Result<(), &'static str> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "metadata_provider_unavailable")?;
    let details_response = client
        .get(format!("https://api.themoviedb.org/3/movie/{}", movie.id))
        .bearer_auth(token)
        .query(&[("language", "en-US")])
        .send()
        .await
        .map_err(|_| "metadata_provider_unavailable")?;
    if !details_response.status().is_success() {
        return Err("metadata_provider_failed");
    }
    let details: TmdbMovie = details_response
        .json()
        .await
        .map_err(|_| "metadata_provider_invalid")?;
    let countries: Vec<String> = details
        .production_countries
        .unwrap_or_default()
        .into_iter()
        .map(|value| value.iso_3166_1)
        .filter(|value| value.len() == 2)
        .take(100)
        .collect();
    let languages: Vec<String> = details
        .spoken_languages
        .unwrap_or_default()
        .into_iter()
        .map(|value| value.iso_639_1)
        .filter(|value| value.len() == 2)
        .take(100)
        .collect();
    let credits_response = client
        .get(format!(
            "https://api.themoviedb.org/3/movie/{}/credits",
            movie.id
        ))
        .bearer_auth(token)
        .query(&[("language", "en-US")])
        .send()
        .await
        .map_err(|_| "metadata_provider_unavailable")?;
    if !credits_response.status().is_success() {
        return Err("metadata_provider_failed");
    }
    let credits: TmdbCredits = credits_response
        .json()
        .await
        .map_err(|_| "metadata_provider_invalid")?;
    let genres: Vec<String> = movie
        .genre_ids
        .iter()
        .take(100)
        .map(|id| format!("tmdb:{id}"))
        .collect();
    let actors: Vec<String> = credits
        .cast
        .iter()
        .take(100)
        .map(|cast| cast.name.clone())
        .filter(|name| !name.is_empty() && name.len() <= 128 && !name.chars().any(char::is_control))
        .collect();
    let poster_path = movie
        .poster_path
        .as_deref()
        .filter(|value| valid_image_path(value))
        .map(str::to_owned);
    let backdrop_path = movie
        .backdrop_path
        .as_deref()
        .filter(|value| valid_image_path(value))
        .map(str::to_owned);
    let release_year = movie
        .release_date
        .as_deref()
        .and_then(|date| date.get(..4))
        .and_then(|value| value.parse::<i32>().ok())
        .filter(|year| (1800..=3000).contains(year));
    let mut tx = pool.begin().await.map_err(|_| "metadata_begin_failed")?;
    if !fence(&mut tx, task, worker).await? {
        return Err("metadata_lease_lost");
    }
    let current_locked: bool =
        sqlx::query_scalar("SELECT metadata_locked FROM media_items WHERE id=$1 FOR UPDATE")
            .bind(candidate.id)
            .fetch_one(&mut *tx)
            .await
            .map_err(|_| "metadata_read_failed")?;
    if !current_locked
        || task
            .payload
            .get("force_provider")
            .and_then(Value::as_bool)
            .unwrap_or(false)
    {
        sqlx::query("UPDATE media_items SET original_title=COALESCE($2,original_title),overview=COALESCE($3,overview),poster_path=COALESCE($4,poster_path),backdrop_path=COALESCE($5,backdrop_path),tmdb_id=$6,release_year=COALESCE($7,release_year),community_rating=COALESCE($8,community_rating),genres=CASE WHEN cardinality($9::text[])>0 THEN $9 ELSE genres END,actor_names=CASE WHEN cardinality($10::text[])>0 THEN $10 ELSE actor_names END,country_codes=CASE WHEN cardinality($11::text[])>0 THEN $11 ELSE country_codes END,languages=CASE WHEN cardinality($12::text[])>0 THEN $12 ELSE languages END,metadata_source='tmdb',updated_at=clock_timestamp() WHERE id=$1 AND (NOT metadata_locked OR $13)")
            .bind(candidate.id)
            .bind((!movie.original_title.is_empty()).then_some(movie.original_title.as_str()))
            .bind(movie.overview.as_deref())
            .bind(poster_path.as_deref())
            .bind(backdrop_path.as_deref())
            .bind(movie.id)
            .bind(release_year)
            .bind(movie.vote_average)
            .bind(&genres)
            .bind(&actors)
            .bind(&countries)
            .bind(&languages)
            .bind(task.payload.get("force_provider").and_then(Value::as_bool).unwrap_or(false))
            .execute(&mut *tx).await.map_err(|_|"metadata_write_failed")?;
        let alias = movie.original_title.trim();
        if !alias.is_empty() && alias.len() <= 1024 && !alias.chars().any(char::is_control) {
            let normalized_alias = normalize(alias);
            if !normalized_alias.is_empty() {
                sqlx::query("INSERT INTO media_item_aliases(server_id,item_id,alias,normalized_alias,source) VALUES($1,$2,$3,$4,'tmdb') ON CONFLICT(server_id,item_id,normalized_alias) DO NOTHING").bind(candidate.server_id).bind(candidate.id).bind(alias).bind(normalized_alias).execute(&mut *tx).await.map_err(|_|"metadata_write_failed")?;
            }
        }
    }
    tx.commit().await.map_err(|_| "metadata_commit_failed")?;
    Ok(())
}

async fn fence(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    task: &tasks::Task,
    worker: &str,
) -> Result<bool, &'static str> {
    let row:Option<i32>=sqlx::query_scalar("SELECT 1 FROM task_queue WHERE id=$1 AND lease_owner=$2 AND attempts=$3 AND status='running' AND lease_until>clock_timestamp() FOR UPDATE").bind(task.id).bind(worker).bind(task.attempts).fetch_optional(&mut **tx).await.map_err(|_|"metadata_lease_lost")?;
    Ok(row.is_some())
}
