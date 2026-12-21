//! Parse FFprobe's bounded JSON output into stable fields needed by playback negotiation.
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
pub struct ProbeResult {
    pub format: Option<Format>,
    #[serde(default)]
    pub streams: Vec<Stream>,
}
#[derive(Debug, Deserialize, Serialize)]
pub struct Format {
    pub duration: Option<String>,
}
#[derive(Debug, Deserialize, Serialize)]
pub struct Stream {
    pub codec_type: Option<String>,
    pub codec_name: Option<String>,
    pub width: Option<i32>,
    pub height: Option<i32>,
}

impl ProbeResult {
    pub fn duration_ms(&self) -> Option<i64> {
        let seconds = self
            .format
            .as_ref()?
            .duration
            .as_deref()?
            .parse::<f64>()
            .ok()?;
        (seconds.is_finite() && seconds >= 0.0).then_some((seconds * 1000.0).round() as i64)
    }
    pub fn video_codec(&self) -> Option<&str> {
        self.streams
            .iter()
            .find(|s| s.codec_type.as_deref() == Some("video"))?
            .codec_name
            .as_deref()
    }
    pub fn audio_codec(&self) -> Option<&str> {
        self.streams
            .iter()
            .find(|s| s.codec_type.as_deref() == Some("audio"))?
            .codec_name
            .as_deref()
    }
    pub fn dimensions(&self) -> Option<(i32, i32)> {
        let s = self
            .streams
            .iter()
            .find(|s| s.codec_type.as_deref() == Some("video"))?;
        Some((s.width?, s.height?))
    }
}
