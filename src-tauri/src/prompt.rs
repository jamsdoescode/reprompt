use crate::media::MediaError;
use crate::timeline::TimelineProject;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptResult {
    pub summary: String,
    pub project: TimelineProject,
}

pub fn apply_prompt(project: TimelineProject, prompt: &str) -> Result<PromptResult, MediaError> {
    let lower = prompt.to_lowercase();
    let mut project = project;

    if lower.trim().is_empty() {
        return Err(MediaError::Other("describe what you want to do with your clips".into()));
    }

    let every_n = if lower.contains("every 4 beat") || lower.contains("slow") {
        4
    } else if lower.contains("every 2 beat") || lower.contains("half beat") {
        2
    } else {
        1
    };

    let is_montage = lower.contains("montage")
        || lower.contains("quick cut")
        || lower.contains("fast cut")
        || (lower.contains("beat") && (lower.contains("cut") || lower.contains("sync") || lower.contains("on")));

    let is_split = lower.contains("split") && lower.contains("beat");

    let is_sequence = lower.contains("sequence")
        || lower.contains("back to back")
        || lower.contains("one after")
        || lower.contains("in order");

    let summary = if is_montage {
        crate::timeline::apply_beat_montage(&mut project, every_n)?;
        format!(
            "Beat montage — new cut every {} beat{}",
            every_n,
            if every_n > 1 { "s" } else { "" }
        )
    } else if is_split || (lower.contains("beat") && lower.contains("cut")) {
        crate::timeline::split_clips_on_beats(&mut project, every_n)?;
        format!(
            "Split on beats — cut every {} beat{}",
            every_n,
            if every_n > 1 { "s" } else { "" }
        )
    } else if is_sequence {
        crate::timeline::resequence_clips(&mut project);
        "Clips sequenced back-to-back".into()
    } else if lower.contains("beat") {
        crate::timeline::analyze_project_beats(&mut project)?;
        let n = project.beats_ms.len();
        format!("Detected {n} beats — try \"cut to the beat\" or \"montage on the beat\"")
    } else if lower.contains("trim") && lower.contains("first") {
        // "trim to first 5 seconds each"
        let sec = extract_seconds(&lower).unwrap_or(5.0);
        let ms = (sec * 1000.0) as u64;
        for clip in &mut project.clips {
            let max_end = clip.source_start_ms + ms;
            clip.source_end_ms = clip.source_end_ms.min(max_end);
        }
        crate::timeline::resequence_clips(&mut project);
        format!("Trimmed each clip to first {sec:.0}s")
    } else {
        return Err(MediaError::Other(format!(
            "Try prompts like:\n\
             • \"cut to the beat of the music\"\n\
             • \"montage on every 2 beats\"\n\
             • \"sequence these back to back\"\n\
             • \"split on beats\""
        )));
    };

    Ok(PromptResult { summary, project })
}

fn extract_seconds(text: &str) -> Option<f64> {
    let words: Vec<&str> = text.split_whitespace().collect();
    for (i, word) in words.iter().enumerate() {
        if let Ok(n) = word.parse::<f64>() {
            return Some(n);
        }
        if *word == "first" {
            if let Some(next) = words.get(i + 1) {
                if let Ok(n) = next.parse::<f64>() {
                    return Some(n);
                }
            }
        }
    }
    None
}
