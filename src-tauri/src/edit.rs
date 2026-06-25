use crate::media::{ensure_tools, MediaError};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeRange {
    pub start_ms: u64,
    pub end_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum IntentOp {
    CutSilences {
        threshold_db: f32,
        min_silence_ms: u64,
    },
    TightenHook {
        hook_window_sec: f64,
        target_hook_sec: f64,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditPreview {
    pub keep_segments: Vec<TimeRange>,
    pub removed_segments: Vec<TimeRange>,
    pub output_duration_ms: u64,
    pub summary: String,
}

#[derive(Debug, Clone)]
struct SilenceRegion {
    start_sec: f64,
    end_sec: f64,
}

pub fn preview_edit(
    duration_ms: u64,
    silences: &[SilenceRegion],
    ops: &[IntentOp],
) -> EditPreview {
    let duration_sec = duration_ms as f64 / 1000.0;
    let mut keep = vec![TimeRange {
        start_ms: 0,
        end_ms: duration_ms,
    }];

    let mut summaries = Vec::new();

    for op in ops {
        match op {
            IntentOp::CutSilences {
                threshold_db: _,
                min_silence_ms,
            } => {
                let min_sec = *min_silence_ms as f64 / 1000.0;
                let to_remove: Vec<_> = silences
                    .iter()
                    .filter(|s| (s.end_sec - s.start_sec) >= min_sec)
                    .cloned()
                    .collect();
                keep = subtract_regions(&keep, &to_remove, duration_sec);
                summaries.push(format!(
                    "Cut {} silence gaps (>{}ms)",
                    to_remove.len(),
                    min_silence_ms
                ));
            }
            IntentOp::TightenHook {
                hook_window_sec,
                target_hook_sec,
            } => {
                let hook_ms = (*hook_window_sec * 1000.0) as u64;
                let hook_silences: Vec<_> = silences
                    .iter()
                    .filter(|s| s.start_sec < *hook_window_sec)
                    .cloned()
                    .collect();
                keep = subtract_regions(&keep, &hook_silences, duration_sec);

                let hook_keep_ms = keep
                    .iter()
                    .filter(|s| s.start_ms < hook_ms)
                    .map(|s| {
                        let end = s.end_ms.min(hook_ms);
                        if end > s.start_ms {
                            end - s.start_ms
                        } else {
                            0
                        }
                    })
                    .sum::<u64>();

                let target_ms = (*target_hook_sec * 1000.0) as u64;
                if hook_keep_ms > target_ms && hook_keep_ms > 0 {
                    let ratio = target_ms as f64 / hook_keep_ms as f64;
                    keep = compress_hook(&keep, hook_ms, ratio);
                    summaries.push(format!(
                        "Tightened hook: {:.1}s → {:.1}s target",
                        hook_keep_ms as f64 / 1000.0,
                        target_hook_sec
                    ));
                } else {
                    summaries.push(format!(
                        "Tightened hook (silence removal in first {:.0}s)",
                        hook_window_sec
                    ));
                }
            }
        }
    }

    keep = merge_adjacent(&keep);
    let removed = invert_segments(&keep, duration_ms);
    let output_duration_ms: u64 = keep.iter().map(|s| s.end_ms - s.start_ms).sum();

    EditPreview {
        keep_segments: keep,
        removed_segments: removed,
        output_duration_ms,
        summary: summaries.join(" · "),
    }
}

fn detect_silences(path: &str, noise_db: f32, min_silence_sec: f64) -> Result<Vec<SilenceRegion>, MediaError> {
    ensure_tools()?;
    let filter = format!("silencedetect=noise={noise_db}dB:d={min_silence_sec}");

    let output = Command::new("ffmpeg")
        .args(["-i", path, "-af", &filter, "-f", "null", "-"])
        .stderr(Stdio::piped())
        .stdout(Stdio::null())
        .output()
        .map_err(|e| MediaError::Other(e.to_string()))?;

    let stderr = String::from_utf8_lossy(&output.stderr);
    let start_re = Regex::new(r"silence_start:\s*([0-9.]+)").unwrap();
    let end_re = Regex::new(r"silence_end:\s*([0-9.]+)").unwrap();

    let starts: Vec<f64> = start_re
        .captures_iter(&stderr)
        .filter_map(|c| c.get(1)?.as_str().parse().ok())
        .collect();
    let ends: Vec<f64> = end_re
        .captures_iter(&stderr)
        .filter_map(|c| c.get(1)?.as_str().parse().ok())
        .collect();

    let mut regions = Vec::new();
    for (i, start) in starts.iter().enumerate() {
        if let Some(end) = ends.get(i) {
            regions.push(SilenceRegion {
                start_sec: *start,
                end_sec: *end,
            });
        }
    }
    Ok(regions)
}

impl SilenceRegion {
    fn to_ms_range(&self) -> TimeRange {
        TimeRange {
            start_ms: (self.start_sec * 1000.0).round() as u64,
            end_ms: (self.end_sec * 1000.0).round() as u64,
        }
    }
}

fn subtract_regions(keep: &[TimeRange], remove: &[SilenceRegion], duration_sec: f64) -> Vec<TimeRange> {
    let mut result = keep.to_vec();
    for silence in remove {
        let r = silence.to_ms_range();
        result = subtract_one(&result, &r);
    }
    let max_ms = (duration_sec * 1000.0).round() as u64;
    result
        .into_iter()
        .filter(|s| s.end_ms > s.start_ms && s.start_ms < max_ms)
        .map(|mut s| {
            s.end_ms = s.end_ms.min(max_ms);
            s
        })
        .collect()
}

fn subtract_one(keep: &[TimeRange], remove: &TimeRange) -> Vec<TimeRange> {
    let mut out = Vec::new();
    for seg in keep {
        if remove.end_ms <= seg.start_ms || remove.start_ms >= seg.end_ms {
            out.push(seg.clone());
            continue;
        }
        if remove.start_ms > seg.start_ms {
            out.push(TimeRange {
                start_ms: seg.start_ms,
                end_ms: remove.start_ms,
            });
        }
        if remove.end_ms < seg.end_ms {
            out.push(TimeRange {
                start_ms: remove.end_ms,
                end_ms: seg.end_ms,
            });
        }
    }
    out
}

fn compress_hook(keep: &[TimeRange], hook_ms: u64, ratio: f64) -> Vec<TimeRange> {
    keep.iter()
        .map(|s| {
            if s.start_ms >= hook_ms {
                return s.clone();
            }
            let local_end = s.end_ms.min(hook_ms);
            let len = local_end - s.start_ms;
            let new_len = (len as f64 * ratio).round() as u64;
            TimeRange {
                start_ms: s.start_ms,
                end_ms: s.start_ms + new_len.max(100),
            }
        })
        .collect()
}

fn merge_adjacent(segments: &[TimeRange]) -> Vec<TimeRange> {
    if segments.is_empty() {
        return vec![];
    }
    let mut sorted = segments.to_vec();
    sorted.sort_by_key(|s| s.start_ms);
    let mut merged = vec![sorted[0].clone()];
    for seg in sorted.iter().skip(1) {
        let last = merged.last_mut().unwrap();
        if seg.start_ms <= last.end_ms + 50 {
            last.end_ms = last.end_ms.max(seg.end_ms);
        } else {
            merged.push(seg.clone());
        }
    }
    merged
}

fn invert_segments(keep: &[TimeRange], duration_ms: u64) -> Vec<TimeRange> {
    let mut removed = Vec::new();
    let mut cursor = 0u64;
    for seg in keep {
        if seg.start_ms > cursor {
            removed.push(TimeRange {
                start_ms: cursor,
                end_ms: seg.start_ms,
            });
        }
        cursor = seg.end_ms;
    }
    if cursor < duration_ms {
        removed.push(TimeRange {
            start_ms: cursor,
            end_ms: duration_ms,
        });
    }
    removed
}

pub fn preview_chip_for_path(path: &str, chip: &str) -> Result<EditPreview, MediaError> {
    let probe = crate::media::probe_media(path)?;
    let silences = detect_silences(path, -30.0, 0.5)?;
    let ops = default_ops_for_chip(chip);
    Ok(preview_edit(probe.duration_ms, &silences, &ops))
}

pub fn preview_ops_for_path(path: &str, ops: &[IntentOp]) -> Result<EditPreview, MediaError> {
    let probe = crate::media::probe_media(path)?;
    let silences = detect_silences(path, -30.0, 0.5)?;
    Ok(preview_edit(probe.duration_ms, &silences, ops))
}

pub fn count_silences(path: &str) -> Result<usize, MediaError> {
    Ok(detect_silences(path, -30.0, 0.5)?.len())
}

pub fn default_ops_for_chip(chip: &str) -> Vec<IntentOp> {
    match chip {
        "tighten_hook" => vec![
            IntentOp::TightenHook {
                hook_window_sec: 15.0,
                target_hook_sec: 8.0,
            },
            IntentOp::CutSilences {
                threshold_db: -30.0,
                min_silence_ms: 500,
            },
        ],
        _ => vec![IntentOp::CutSilences {
            threshold_db: -30.0,
            min_silence_ms: 700,
        }],
    }
}
