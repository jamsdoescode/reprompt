import { TimelineClip, TimelineProject } from "../types";

export interface MixSettings {
  videoVolume: number;
  musicVolume: number;
  muteVideo: boolean;
  muteMusic: boolean;
}

export const DEFAULT_MIX: MixSettings = {
  videoVolume: 1,
  musicVolume: 0.85,
  muteVideo: false,
  muteMusic: false,
};

export function clipDuration(clip: TimelineClip): number {
  return clip.sourceEndMs - clip.sourceStartMs;
}

export function getSortedClips(project: TimelineProject): TimelineClip[] {
  return [...project.clips].sort((a, b) => a.timelineStartMs - b.timelineStartMs);
}

export function computeTotalDuration(project: TimelineProject): number {
  let max = 0;
  for (const clip of project.clips) {
    max = Math.max(max, clip.timelineStartMs + clipDuration(clip));
  }
  for (const track of project.audioTracks) {
    max = Math.max(max, track.timelineStartMs + track.durationMs);
  }
  return Math.max(max, project.totalDurationMs);
}

export interface ClipHit {
  clip: TimelineClip;
  sourceTimeMs: number;
  clipIndex: number;
}

/** Find which clip is under the playhead (sorted timeline order). */
export function findClipAtTime(project: TimelineProject, timeMs: number): ClipHit | null {
  const clips = getSortedClips(project);
  for (let i = 0; i < clips.length; i++) {
    const clip = clips[i];
    const clipEnd = clip.timelineStartMs + clipDuration(clip);
    if (timeMs >= clip.timelineStartMs && timeMs < clipEnd) {
      const offset = timeMs - clip.timelineStartMs;
      return { clip, sourceTimeMs: clip.sourceStartMs + offset, clipIndex: i };
    }
  }
  return null;
}

/** Next clip after current timeline position (for preloading). */
export function findNextClip(project: TimelineProject, timeMs: number): ClipHit | null {
  const clips = getSortedClips(project);
  for (let i = 0; i < clips.length; i++) {
    const clip = clips[i];
    if (clip.timelineStartMs > timeMs) {
      return { clip, sourceTimeMs: clip.sourceStartMs, clipIndex: i };
    }
  }
  return null;
}

export function formatMs(ms: number): string {
  const totalSec = Math.floor(ms / 1000);
  const m = Math.floor(totalSec / 60);
  const s = totalSec % 60;
  const f = Math.floor((ms % 1000) / 10);
  if (m > 0) {
    return `${m}:${s.toString().padStart(2, "0")}.${f.toString().padStart(2, "0")}`;
  }
  return `${s}.${f.toString().padStart(2, "0")}s`;
}

export function formatTimecode(ms: number): string {
  const totalSec = Math.floor(ms / 1000);
  const m = Math.floor(totalSec / 60);
  const s = totalSec % 60;
  const f = Math.floor((ms % 1000) / 33.33); // ~30fps frames
  return `${m.toString().padStart(2, "0")}:${s.toString().padStart(2, "0")}:${f.toString().padStart(2, "0")}`;
}

export function basename(path: string): string {
  return path.split(/[/\\]/).pop() ?? path;
}
