//! Bounded FFprobe process invocation for local managed media.
use std::{path::Path, process::Stdio, time::Duration};

use tokio::{io::AsyncReadExt, process::Command, time::timeout};

use crate::probe_media::ProbeResult;

const PROBE_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_STDOUT: usize = 1024 * 1024;
const MAX_STDERR: usize = 8 * 1024;

pub async fn probe(path: &Path) -> Result<ProbeResult, &'static str> {
    let path = validate_probe_path(path)?;
    let executable = std::env::var("YUNOVA_FFPROBE").unwrap_or_else(|_| "ffprobe".into());
    let mut child = Command::new(executable)
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration:stream=codec_type,codec_name,width,height",
            "-of",
            "json",
            "--",
        ])
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| "probe_unavailable")?;
    let stderr = child.stderr.take().ok_or("probe_unavailable")?;
    let stderr_reader = tokio::spawn(async move {
        let mut reader = stderr;
        let mut discarded = [0_u8; 1024];
        let mut total = 0usize;
        let mut too_large = false;
        loop {
            let read = reader.read(&mut discarded).await.unwrap_or(0);
            if read == 0 {
                return too_large;
            }
            total = total.saturating_add(read);
            too_large |= total > MAX_STDERR;
        }
    });
    let stdout = child.stdout.take().ok_or("probe_unavailable")?;
    let output = timeout(PROBE_TIMEOUT, async move {
        let stdout = stdout;
        let mut bytes = Vec::new();
        stdout
            .take((MAX_STDOUT + 1) as u64)
            .read_to_end(&mut bytes)
            .await
            .map_err(|_| "probe_failed")?;
        Ok::<_, &'static str>(bytes)
    })
    .await
    .map_err(|_| "probe_timeout")??;
    if output.len() > MAX_STDOUT {
        return Err("probe_output_too_large");
    }
    let status = timeout(PROBE_TIMEOUT, child.wait())
        .await
        .map_err(|_| "probe_timeout")?
        .map_err(|_| "probe_failed")?;
    let stderr_too_large = stderr_reader.await.map_err(|_| "probe_failed")?;
    if stderr_too_large {
        return Err("probe_stderr_too_large");
    }
    if !status.success() {
        return Err("probe_failed");
    }
    serde_json::from_slice(&output).map_err(|_| "probe_invalid_json")
}

pub fn validate_probe_path(path: &Path) -> Result<std::path::PathBuf, &'static str> {
    let metadata = std::fs::symlink_metadata(path).map_err(|_| "media_path_unavailable")?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("media_path_invalid");
    }
    let canonical = std::fs::canonicalize(path).map_err(|_| "media_path_unavailable")?;
    let root = path.parent().ok_or("media_path_invalid")?;
    let canonical_root = std::fs::canonicalize(root).map_err(|_| "media_path_unavailable")?;
    if !canonical.starts_with(canonical_root) {
        return Err("media_path_invalid");
    }
    Ok(canonical)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_duration_and_video_fields() {
        let value:ProbeResult=serde_json::from_str(r#"{"format":{"duration":"12.34"},"streams":[{"codec_type":"video","codec_name":"h264","width":1920,"height":1080},{"codec_type":"audio","codec_name":"aac"}]}"#).unwrap();
        assert_eq!(value.duration_ms(), Some(12340));
        assert_eq!(value.video_codec(), Some("h264"));
        assert_eq!(value.audio_codec(), Some("aac"));
        assert_eq!(value.dimensions(), Some((1920, 1080)));
    }
}

#[cfg(test)]
mod path_tests {
    use super::*;
    #[test]
    fn rejects_symlink_and_directory_paths() {
        let root = std::env::temp_dir().join(format!("probe-path-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("media.mp4");
        std::fs::write(&file, b"sample").unwrap();
        assert!(validate_probe_path(&file).is_ok());
        assert_eq!(validate_probe_path(&root), Err("media_path_invalid"));
        #[cfg(unix)]
        {
            let link = root.join("link.mp4");
            std::os::unix::fs::symlink(&file, &link).unwrap();
            assert_eq!(validate_probe_path(&link), Err("media_path_invalid"));
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
