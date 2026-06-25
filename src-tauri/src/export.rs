use crate::media::{ensure_tools, MediaError};
use crate::timeline::{AudioTrack, ExportSegment};
use std::collections::HashMap;
use std::path::Path;
use std::process::Command;

pub fn export_timeline(
    segments: &[ExportSegment],
    audio_tracks: &[AudioTrack],
    output: &str,
) -> Result<(), MediaError> {
    ensure_tools()?;
    if segments.is_empty() {
        return Err(MediaError::Other("nothing to export".into()));
    }

    let out_path = Path::new(output);
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent).ok();
    }

    // Assign each unique source path an ffmpeg input index
    let mut path_to_input: HashMap<String, usize> = HashMap::new();
    let mut input_paths: Vec<String> = Vec::new();

    for seg in segments {
        if !path_to_input.contains_key(&seg.path) {
            path_to_input.insert(seg.path.clone(), input_paths.len());
            input_paths.push(seg.path.clone());
        }
    }

    let mut audio_input_idx: Option<usize> = None;
    for track in audio_tracks {
        if !path_to_input.contains_key(&track.path) {
            path_to_input.insert(track.path.clone(), input_paths.len());
            input_paths.push(track.path.clone());
        }
        audio_input_idx = Some(*path_to_input.get(&track.path).unwrap());
    }

    let mut filter_parts = Vec::new();
    let mut concat_inputs = Vec::new();

    for (i, seg) in segments.iter().enumerate() {
        let input_idx = path_to_input[&seg.path];
        let start = seg.source_start_ms as f64 / 1000.0;
        let end = seg.source_end_ms as f64 / 1000.0;

        filter_parts.push(format!(
            "[{input_idx}:v]trim=start={start:.3}:end={end:.3},setpts=PTS-STARTPTS[v{i}]"
        ));

        if seg.has_audio {
            filter_parts.push(format!(
                "[{input_idx}:a]atrim=start={start:.3}:end={end:.3},asetpts=PTS-STARTPTS[a{i}]"
            ));
        } else {
            let dur = end - start;
            filter_parts.push(format!(
                "anullsrc=r=44100:cl=stereo,atrim=duration={dur:.3},asetpts=PTS-STARTPTS[a{i}]"
            ));
        }
        concat_inputs.push(format!("[v{i}][a{i}]"));
    }

    let n = segments.len();
    filter_parts.push(format!(
        "{}concat=n={n}:v=1:a=1[vout][aout]",
        concat_inputs.join("")
    ));

    let map_video = "[vout]".to_string();
    let mut map_audio = "[aout]".to_string();

    if let (Some(track), Some(idx)) = (audio_tracks.first(), audio_input_idx) {
        let vol = track.volume;
        let delay = track.timeline_start_ms;
        let dur = track.duration_ms as f64 / 1000.0;
        filter_parts.push(format!(
            "[{idx}:a]atrim=duration={dur:.3},asetpts=PTS-STARTPTS,volume={vol}[music]"
        ));
        if delay > 0 {
            filter_parts.push(format!("[music]adelay={delay}|{delay}[musicd]"));
            filter_parts.push("[aout][musicd]amix=inputs=2:duration=longest:dropout_transition=0[aout2]".into());
        } else {
            filter_parts.push("[aout][music]amix=inputs=2:duration=longest:dropout_transition=0[aout2]".into());
        }
        map_audio = "[aout2]".to_string();
    }

    let filter_complex = filter_parts.join(";");

    let mut cmd = Command::new("ffmpeg");
    cmd.arg("-y");
    for path in &input_paths {
        cmd.args(["-i", path]);
    }
    cmd.args([
        "-filter_complex",
        &filter_complex,
        "-map",
        &map_video,
        "-map",
        &map_audio,
        "-c:v",
        "libx264",
        "-preset",
        "fast",
        "-crf",
        "23",
        "-c:a",
        "aac",
        "-b:a",
        "192k",
        output,
    ]);

    let status = cmd
        .output()
        .map_err(|e| MediaError::Other(e.to_string()))?;

    if status.status.success() {
        Ok(())
    } else {
        Err(MediaError::Other(
            String::from_utf8_lossy(&status.stderr)
                .lines()
                .rev()
                .find(|l| !l.is_empty())
                .unwrap_or("export failed")
                .to_string(),
        ))
    }
}

// Legacy single-file export kept for compatibility
use crate::edit::TimeRange;

pub fn export_video(input: &str, keep: &[TimeRange], output: &str) -> Result<(), MediaError> {
    let probe = crate::media::probe_media(input)?;
    let segments: Vec<ExportSegment> = keep
        .iter()
        .map(|seg| ExportSegment {
            path: input.to_string(),
            source_start_ms: seg.start_ms,
            source_end_ms: seg.end_ms,
            has_audio: probe.has_audio,
        })
        .collect();

    export_timeline(&segments, &[], output)
}
