use crate::media::{ensure_tools, MediaError};
use std::process::{Command, Stdio};

const SAMPLE_RATE: usize = 22050;
const WINDOW: usize = 1024;
const HOP: usize = 512;
const MIN_BEAT_GAP_MS: u64 = 280;

/// Detect beat/onset timestamps (ms) from an audio or video file.
pub fn detect_beats(path: &str) -> Result<Vec<u64>, MediaError> {
    ensure_tools()?;
    let samples = extract_mono_samples(path)?;
    if samples.len() < WINDOW * 4 {
        return Ok(vec![]);
    }

    let energies = window_energies(&samples);
    if energies.is_empty() {
        return Ok(vec![]);
    }

    let mean = energies.iter().sum::<f32>() / energies.len() as f32;
    let variance = energies
        .iter()
        .map(|e| (e - mean).powi(2))
        .sum::<f32>()
        / energies.len() as f32;
    let std = variance.sqrt();
    let threshold = mean + std * 1.35;

    let mut onsets = Vec::new();
    for i in 1..energies.len().saturating_sub(1) {
        let e = energies[i];
        if e > threshold && e > energies[i - 1] && e >= energies[i + 1] {
            let ms = (i * HOP) as u64 * 1000 / SAMPLE_RATE as u64;
            if onsets.last().map(|last| ms - last >= MIN_BEAT_GAP_MS).unwrap_or(true) {
                onsets.push(ms);
            }
        }
    }

    if onsets.len() >= 4 {
        return Ok(onsets);
    }

    // Fallback: regular grid from estimated BPM
    let duration_ms = (samples.len() as u64 * 1000) / SAMPLE_RATE as u64;
    let bpm = estimate_bpm(&onsets).unwrap_or(120.0);
    Ok(generate_beat_grid(duration_ms, bpm))
}

fn extract_mono_samples(path: &str) -> Result<Vec<f32>, MediaError> {
    let output = Command::new("ffmpeg")
        .args([
            "-i",
            path,
            "-vn",
            "-ac",
            "1",
            "-ar",
            &SAMPLE_RATE.to_string(),
            "-f",
            "f32le",
            "-",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| MediaError::Other(e.to_string()))?;

    if !output.status.success() && output.stdout.is_empty() {
        return Err(MediaError::Other("could not extract audio for beat analysis".into()));
    }

    let mut samples = Vec::with_capacity(output.stdout.len() / 4);
    for chunk in output.stdout.chunks_exact(4) {
        samples.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
    }
    Ok(samples)
}

fn window_energies(samples: &[f32]) -> Vec<f32> {
    let mut energies = Vec::new();
    let mut i = 0;
    while i + WINDOW <= samples.len() {
        let rms = (samples[i..i + WINDOW]
            .iter()
            .map(|s| s * s)
            .sum::<f32>()
            / WINDOW as f32)
            .sqrt();
        energies.push(rms);
        i += HOP;
    }
    energies
}

fn estimate_bpm(onsets: &[u64]) -> Option<f64> {
    if onsets.len() < 2 {
        return None;
    }
    let mut intervals: Vec<f64> = onsets
        .windows(2)
        .map(|w| (w[1] - w[0]) as f64)
        .filter(|&ms| ms >= 250.0 && ms <= 2000.0)
        .collect();
    if intervals.is_empty() {
        return None;
    }
    intervals.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = intervals[intervals.len() / 2];
    Some(60_000.0 / median)
}

fn generate_beat_grid(duration_ms: u64, bpm: f64) -> Vec<u64> {
    let interval = (60_000.0 / bpm) as u64;
    if interval == 0 {
        return vec![];
    }
    let mut beats = Vec::new();
    let mut t = 0u64;
    while t < duration_ms {
        beats.push(t);
        t += interval;
    }
    beats
}
