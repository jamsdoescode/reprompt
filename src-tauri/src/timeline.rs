use crate::beat::detect_beats;
use crate::media::{probe_media, MediaError, MediaProbe};
use serde::{Deserialize, Serialize};
use std::path::Path;

const VIDEO_EXTENSIONS: &[&str] = &["mp4", "mov", "m4v", "webm", "mkv"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineClip {
    pub id: String,
    pub path: String,
    pub name: String,
    pub source_start_ms: u64,
    pub source_end_ms: u64,
    pub timeline_start_ms: u64,
    pub probe: MediaProbe,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioTrack {
    pub id: String,
    pub path: String,
    pub name: String,
    pub timeline_start_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineProject {
    pub clips: Vec<TimelineClip>,
    pub audio_tracks: Vec<AudioTrack>,
    pub beats_ms: Vec<u64>,
    pub total_duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportSegment {
    pub path: String,
    pub source_start_ms: u64,
    pub source_end_ms: u64,
    pub has_audio: bool,
}

pub fn scan_folder_for_videos(folder: &str) -> Result<Vec<String>, MediaError> {
    let dir = Path::new(folder);
    if !dir.is_dir() {
        return Err(MediaError::NotFound(folder.to_string()));
    }

    let mut paths: Vec<String> = std::fs::read_dir(dir)
        .map_err(|e| MediaError::Other(e.to_string()))?
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            entry
                .path()
                .extension()
                .and_then(|e| e.to_str())
                .map(|ext| VIDEO_EXTENSIONS.contains(&ext.to_lowercase().as_str()))
                .unwrap_or(false)
        })
        .map(|entry| entry.path().to_string_lossy().to_string())
        .collect();

    paths.sort();
    Ok(paths)
}

pub fn build_project_from_paths(paths: &[String]) -> Result<TimelineProject, MediaError> {
    if paths.is_empty() {
        return Err(MediaError::Other("no video files to import".into()));
    }

    let mut clips = Vec::new();
    let mut timeline_cursor = 0u64;

    for (i, path) in paths.iter().enumerate() {
        let probe = probe_media(path)?;
        if probe.width == 0 && probe.height == 0 {
            let name = Path::new(path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(path);
            return Err(MediaError::Other(format!(
                "{name} is not a video file — use Add MP3 for audio"
            )));
        }
        let duration = probe.duration_ms;
        let name = Path::new(path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("clip")
            .to_string();

        clips.push(TimelineClip {
            id: format!("clip-{i}"),
            path: path.clone(),
            name,
            source_start_ms: 0,
            source_end_ms: duration,
            timeline_start_ms: timeline_cursor,
            probe,
        });
        timeline_cursor += duration;
    }

    Ok(TimelineProject {
        clips,
        audio_tracks: vec![],
        beats_ms: vec![],
        total_duration_ms: timeline_cursor,
    })
}

pub fn add_audio_track(project: &mut TimelineProject, path: &str) -> Result<(), MediaError> {
    let probe = probe_media(path)?;
    let name = Path::new(path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("audio")
        .to_string();

    project.audio_tracks.push(AudioTrack {
        id: format!("audio-{}", project.audio_tracks.len()),
        path: path.to_string(),
        name,
        timeline_start_ms: 0,
        duration_ms: probe.duration_ms,
        volume: 1.0,
    });

    if project.total_duration_ms < probe.duration_ms {
        project.total_duration_ms = probe.duration_ms;
    }
    recalc_duration(project);

    Ok(())
}

pub fn analyze_project_beats(project: &mut TimelineProject) -> Result<(), MediaError> {
    let source = project
        .audio_tracks
        .first()
        .map(|a| a.path.as_str())
        .or_else(|| project.clips.iter().find(|c| c.probe.has_audio).map(|c| c.path.as_str()));

    let Some(path) = source else {
        return Err(MediaError::Other(
            "add an MP3 or a video with audio to detect beats".into(),
        ));
    };

    project.beats_ms = detect_beats(path)?;
    Ok(())
}

pub fn apply_beat_montage(project: &mut TimelineProject, every_n_beats: usize) -> Result<(), MediaError> {
    if project.beats_ms.is_empty() {
        analyze_project_beats(project)?;
    }
    if project.beats_ms.is_empty() {
        return Err(MediaError::Other("no beats detected".into()));
    }

    let beats: Vec<u64> = project
        .beats_ms
        .iter()
        .copied()
        .step_by(every_n_beats.max(1))
        .collect();

    if beats.len() < 2 {
        return Err(MediaError::Other("not enough beats for a montage".into()));
    }

    // Collect all source footage as a flat pool
    let pool: Vec<(String, u64, u64, bool)> = project
        .clips
        .iter()
        .map(|c| {
            (
                c.path.clone(),
                c.source_start_ms,
                c.source_end_ms,
                c.probe.has_audio,
            )
        })
        .collect();

    if pool.is_empty() {
        return Err(MediaError::Other("no clips on timeline".into()));
    }

    let mut new_clips = Vec::new();
    let mut pool_cursor = 0usize;
    let mut pool_offset = 0u64;

    for i in 0..beats.len().saturating_sub(1) {
        let seg_start = beats[i];
        let seg_end = beats[i + 1];
        let seg_len = seg_end - seg_start;
        if seg_len < 80 {
            continue;
        }

        let (path, src_start, src_end, has_audio) = &pool[pool_cursor];
        let src_len = src_end - src_start;
        let take = seg_len.min(src_len.saturating_sub(pool_offset));
        if take < 80 {
            pool_cursor = (pool_cursor + 1) % pool.len();
            pool_offset = 0;
            continue;
        }

        let clip_src_start = src_start + pool_offset;
        let clip_src_end = clip_src_start + take;

        let probe = project
            .clips
            .iter()
            .find(|c| c.path == *path)
            .map(|c| c.probe.clone())
            .unwrap_or_else(|| probe_media(path).unwrap_or_else(|_| MediaProbe {
                path: path.clone(),
                duration_ms: *src_end,
                width: 0,
                height: 0,
                has_audio: *has_audio,
                codec: "unknown".into(),
            }));

        new_clips.push(TimelineClip {
            id: format!("beat-{i}"),
            path: path.clone(),
            name: format!("Beat {}", i + 1),
            source_start_ms: clip_src_start,
            source_end_ms: clip_src_end,
            timeline_start_ms: seg_start,
            probe,
        });

        pool_offset += take;
        if pool_offset >= src_len.saturating_sub(80) {
            pool_cursor = (pool_cursor + 1) % pool.len();
            pool_offset = 0;
        }
    }

    if new_clips.is_empty() {
        return Err(MediaError::Other("beat montage produced no segments".into()));
    }

    project.clips = new_clips;
    recalc_duration(project);
    Ok(())
}

pub fn resequence_clips(project: &mut TimelineProject) {
    let mut cursor = 0u64;
    for clip in &mut project.clips {
        let duration = clip.source_end_ms - clip.source_start_ms;
        clip.timeline_start_ms = cursor;
        cursor += duration;
    }
    recalc_duration(project);
}

fn recalc_duration(project: &mut TimelineProject) {
    let mut max = 0u64;
    for clip in &project.clips {
        max = max.max(clip.timeline_start_ms + (clip.source_end_ms - clip.source_start_ms));
    }
    for track in &project.audio_tracks {
        max = max.max(track.timeline_start_ms + track.duration_ms);
    }
    project.total_duration_ms = max;
}

pub fn split_clips_on_beats(project: &mut TimelineProject, every_n_beats: usize) -> Result<(), MediaError> {
    if project.beats_ms.is_empty() {
        analyze_project_beats(project)?;
    }

    let cut_points: Vec<u64> = project
        .beats_ms
        .iter()
        .copied()
        .step_by(every_n_beats.max(1))
        .filter(|&t| t > 0 && t < project.total_duration_ms)
        .collect();

    if cut_points.is_empty() {
        return Err(MediaError::Other("no cut points on timeline".into()));
    }

    let mut new_clips = Vec::new();
    for clip in &project.clips {
        let clip_start = clip.timeline_start_ms;
        let clip_end = clip.timeline_start_ms + (clip.source_end_ms - clip.source_start_ms);

        let mut boundaries = vec![clip_start, clip_end];
        for &cut in &cut_points {
            if cut > clip_start && cut < clip_end {
                boundaries.push(cut);
            }
        }
        boundaries.sort();
        boundaries.dedup();

        for w in boundaries.windows(2) {
            let seg_timeline_start = w[0];
            let seg_timeline_end = w[1];
            let seg_len = seg_timeline_end - seg_timeline_start;
            if seg_len < 50 {
                continue;
            }

            let offset_in_clip = seg_timeline_start - clip_start;
            new_clips.push(TimelineClip {
                id: format!("{}-{}", clip.id, seg_timeline_start),
                path: clip.path.clone(),
                name: clip.name.clone(),
                source_start_ms: clip.source_start_ms + offset_in_clip,
                source_end_ms: clip.source_start_ms + offset_in_clip + seg_len,
                timeline_start_ms: seg_timeline_start,
                probe: clip.probe.clone(),
            });
        }
    }

    project.clips = new_clips;
    recalc_duration(project);
    Ok(())
}

pub fn project_to_export_segments(project: &TimelineProject) -> Vec<ExportSegment> {
    let mut sorted = project.clips.clone();
    sorted.sort_by_key(|c| c.timeline_start_ms);

    sorted
        .into_iter()
        .map(|c| ExportSegment {
            path: c.path,
            source_start_ms: c.source_start_ms,
            source_end_ms: c.source_end_ms,
            has_audio: c.probe.has_audio,
        })
        .collect()
}
