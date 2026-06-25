use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Command;
use thiserror::Error;

pub const MAX_DURATION_SEC: f64 = 20.0 * 60.0;

#[derive(Debug, Error)]
pub enum MediaError {
    #[error("ffprobe not found — install ffmpeg (brew install ffmpeg)")]
    FfprobeMissing,
    #[error("ffmpeg not found — install ffmpeg (brew install ffmpeg)")]
    FfmpegMissing,
    #[error("file not found: {0}")]
    NotFound(String),
    #[error("probe failed: {0}")]
    ProbeFailed(String),
    #[error("no audio stream in file")]
    NoAudio,
    #[error("video exceeds v0 limit ({MAX_DURATION_SEC}s max)")]
    TooLong,
    #[error("{0}")]
    Other(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaProbe {
    pub path: String,
    pub duration_ms: u64,
    pub width: u32,
    pub height: u32,
    pub has_audio: bool,
    pub codec: String,
}

pub fn ensure_tools() -> Result<(), MediaError> {
    if Command::new("ffprobe").arg("-version").output().is_err() {
        return Err(MediaError::FfprobeMissing);
    }
    if Command::new("ffmpeg").arg("-version").output().is_err() {
        return Err(MediaError::FfmpegMissing);
    }
    Ok(())
}

pub fn probe_media(path: &str) -> Result<MediaProbe, MediaError> {
    ensure_tools()?;
    let p = Path::new(path);
    if !p.exists() {
        return Err(MediaError::NotFound(path.to_string()));
    }

    let duration = ffprobe_field(path, None, "format=duration")?;
    let duration_sec: f64 = duration
        .parse()
        .map_err(|_| MediaError::ProbeFailed("invalid duration".into()))?;
    if duration_sec > MAX_DURATION_SEC {
        return Err(MediaError::TooLong);
    }

    let has_video = ffprobe_has_stream(path, "v")?;
    let has_audio = ffprobe_has_stream(path, "a")?;

    if !has_video && !has_audio {
        return Err(MediaError::ProbeFailed(
            "no video or audio streams found".into(),
        ));
    }

    let (width, height, codec) = if has_video {
        (
            ffprobe_field(path, Some("v:0"), "stream=width")?
                .parse()
                .unwrap_or(0),
            ffprobe_field(path, Some("v:0"), "stream=height")?
                .parse()
                .unwrap_or(0),
            ffprobe_field(path, Some("v:0"), "stream=codec_name")
                .unwrap_or_else(|_| "unknown".into()),
        )
    } else {
        (
            0,
            0,
            ffprobe_field(path, Some("a:0"), "stream=codec_name")
                .unwrap_or_else(|_| "audio".into()),
        )
    };

    Ok(MediaProbe {
        path: path.to_string(),
        duration_ms: (duration_sec * 1000.0).round() as u64,
        width,
        height,
        has_audio,
        codec,
    })
}

fn ffprobe_has_stream(path: &str, stream_selector: &str) -> Result<bool, MediaError> {
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            stream_selector,
            "-show_entries",
            "stream=codec_type",
            "-of",
            "csv=p=0",
            path,
        ])
        .output()
        .map_err(|e| MediaError::ProbeFailed(e.to_string()))?;
    Ok(!out.stdout.is_empty())
}

fn ffprobe_field(path: &str, stream: Option<&str>, entry: &str) -> Result<String, MediaError> {
    let mut cmd = Command::new("ffprobe");
    cmd.args([
        "-v",
        "error",
        "-show_entries",
        entry,
        "-of",
        "default=noprint_wrappers=1:nokey=1",
    ]);
    if let Some(st) = stream {
        cmd.arg("-select_streams").arg(st);
    }
    let out = cmd
        .arg(path)
        .output()
        .map_err(|e| MediaError::ProbeFailed(e.to_string()))?;

    if !out.status.success() {
        return Err(MediaError::ProbeFailed(
            String::from_utf8_lossy(&out.stderr).trim().to_string(),
        ));
    }

    let val = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if val.is_empty() {
        return Err(MediaError::ProbeFailed(format!("missing {entry}")));
    }
    Ok(val)
}
