export interface MediaProbe {
  path: string;
  durationMs: number;
  width: number;
  height: number;
  hasAudio: boolean;
  codec: string;
}

export interface TimelineClip {
  id: string;
  path: string;
  name: string;
  sourceStartMs: number;
  sourceEndMs: number;
  timelineStartMs: number;
  probe: MediaProbe;
}

export interface AudioTrack {
  id: string;
  path: string;
  name: string;
  timelineStartMs: number;
  durationMs: number;
  volume: number;
}

export interface TimelineProject {
  clips: TimelineClip[];
  audioTracks: AudioTrack[];
  beatsMs: number[];
  totalDurationMs: number;
}

export interface PromptResult {
  summary: string;
  project: TimelineProject;
}

export type Screen = "import" | "editor";

// Re-export helpers for convenience
export { formatMs, basename, clipDuration, findClipAtTime } from "./lib/timeline";
