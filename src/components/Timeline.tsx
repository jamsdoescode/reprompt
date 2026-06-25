import { useEffect, useRef, useState, type MouseEvent as ReactMouseEvent } from "react";
import { clipDuration, formatMs, getSortedClips } from "../lib/timeline";
import { TimelineProject } from "../types";

interface TimelineProps {
  project: TimelineProject;
  playheadMs: number;
  isPlaying: boolean;
  onSeek: (ms: number) => void;
  selectedClipId: string | null;
  onSelectClip: (id: string | null) => void;
}

const CLIP_COLORS = [
  "#0a84ff",
  "#bf5af2",
  "#ff375f",
  "#30d158",
  "#ffd60a",
  "#64d2ff",
  "#ff9f0a",
];

export function Timeline({
  project,
  playheadMs,
  isPlaying,
  onSeek,
  selectedClipId,
  onSelectClip,
}: TimelineProps) {
  const { totalDurationMs, audioTracks, beatsMs } = project;
  const clips = getSortedClips(project);

  const [pxPerSec, setPxPerSec] = useState(80);
  const [dragging, setDragging] = useState(false);
  const scrollRef = useRef<HTMLDivElement>(null);
  const width = Math.max((totalDurationMs / 1000) * pxPerSec, 800);

  const timeFromEvent = (e: ReactMouseEvent | MouseEvent, el: HTMLDivElement) => {
    const rect = el.getBoundingClientRect();
    const x = e.clientX - rect.left + el.scrollLeft;
    return Math.max(0, Math.min((x / pxPerSec) * 1000, totalDurationMs));
  };

  const handleScrub = (e: ReactMouseEvent<HTMLDivElement>) => {
    if ((e.target as HTMLElement).closest(".clip-block")) return;
    onSeek(timeFromEvent(e, e.currentTarget));
  };

  // Auto-scroll playhead into view during playback
  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    const playheadPx = (playheadMs / 1000) * pxPerSec;
    const margin = 80;
    if (playheadPx < el.scrollLeft + margin) {
      el.scrollLeft = Math.max(0, playheadPx - margin);
    } else if (playheadPx > el.scrollLeft + el.clientWidth - margin) {
      el.scrollLeft = playheadPx - el.clientWidth + margin;
    }
  }, [playheadMs, pxPerSec, isPlaying]);

  // Drag playhead
  useEffect(() => {
    if (!dragging) return;
    const onMove = (e: MouseEvent) => {
      const el = scrollRef.current;
      if (el) onSeek(timeFromEvent(e, el));
    };
    const onUp = () => setDragging(false);
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
    return () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
  }, [dragging, onSeek, pxPerSec, totalDurationMs]);

  const ticks: number[] = [];
  const tickInterval =
    pxPerSec >= 120 ? 500 : pxPerSec >= 60 ? 1000 : pxPerSec >= 30 ? 2000 : 5000;
  for (let t = 0; t <= totalDurationMs; t += tickInterval) {
    ticks.push(t);
  }

  return (
    <div className="timeline-wrap">
      <div className="timeline-header">
        <span className="timeline-label">Timeline</span>
        <div className="timeline-tools">
          <label className="zoom-control">
            Zoom
            <input
              type="range"
              min={20}
              max={200}
              value={pxPerSec}
              onChange={(e) => setPxPerSec(Number(e.target.value))}
            />
          </label>
          <span className="timeline-time">
            {formatMs(playheadMs)} / {formatMs(totalDurationMs)}
          </span>
        </div>
      </div>

      <div
        ref={scrollRef}
        className="timeline-scroll"
        onClick={handleScrub}
      >
        <div className="timeline-canvas" style={{ width: `${width}px` }}>
          <div className="timeline-ruler">
            {ticks.map((t) => (
              <div
                key={t}
                className="ruler-tick"
                style={{ left: `${(t / 1000) * pxPerSec}px` }}
              >
                <span>{formatMs(t)}</span>
              </div>
            ))}
          </div>

          {beatsMs.length > 0 && (
            <div className="timeline-track beats-track">
              <span className="track-label">Beats</span>
              <div className="track-lane">
                {beatsMs.map((b, i) => (
                  <div
                    key={`beat-${i}`}
                    className="beat-marker"
                    style={{ left: `${(b / 1000) * pxPerSec}px` }}
                    title={`Beat ${formatMs(b)}`}
                  />
                ))}
              </div>
            </div>
          )}

          <div className="timeline-track video-track">
            <span className="track-label">V1</span>
            <div className="track-lane">
              {clips.map((clip, i) => {
                const dur = clipDuration(clip);
                const left = (clip.timelineStartMs / 1000) * pxPerSec;
                const w = (dur / 1000) * pxPerSec;
                const color = CLIP_COLORS[i % CLIP_COLORS.length];
                return (
                  <button
                    key={clip.id}
                    type="button"
                    className={`clip-block ${selectedClipId === clip.id ? "selected" : ""}`}
                    style={{ left: `${left}px`, width: `${Math.max(w, 4)}px`, background: color }}
                    onClick={(e) => {
                      e.stopPropagation();
                      onSelectClip(clip.id);
                      onSeek(clip.timelineStartMs);
                    }}
                    title={`${clip.name} · ${formatMs(clip.sourceStartMs)}–${formatMs(clip.sourceEndMs)}`}
                  >
                    <span className="clip-name">{clip.name}</span>
                  </button>
                );
              })}
            </div>
          </div>

          <div className="timeline-track audio-track">
            <span className="track-label">A1</span>
            <div className="track-lane">
              {audioTracks.length === 0 ? (
                <span className="track-empty">Drop music here (+ Music)</span>
              ) : (
                audioTracks.map((track) => {
                  const left = (track.timelineStartMs / 1000) * pxPerSec;
                  const w = (track.durationMs / 1000) * pxPerSec;
                  return (
                    <div
                      key={track.id}
                      className="audio-block"
                      style={{ left: `${left}px`, width: `${w}px` }}
                      title={track.name}
                    >
                      <span className="audio-wave" aria-hidden />
                      🎵 {track.name}
                    </div>
                  );
                })
              )}
            </div>
          </div>

          <div
            className="playhead"
            style={{ left: `${(playheadMs / 1000) * pxPerSec}px` }}
            onMouseDown={(e) => {
              e.stopPropagation();
              setDragging(true);
            }}
          >
            <div className="playhead-head" />
          </div>
        </div>
      </div>
    </div>
  );
}
