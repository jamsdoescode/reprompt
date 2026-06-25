import { RefObject } from "react";
import { ClipHit } from "../lib/timeline";
import { TransportControls } from "./TransportControls";

interface PreviewPanelProps {
  videoRef: RefObject<HTMLVideoElement | null>;
  musicRef: RefObject<HTMLAudioElement | null>;
  playheadMs: number;
  durationMs: number;
  isPlaying: boolean;
  activeClip: ClipHit | null;
  hasMusic: boolean;
  onToggle: () => void;
  onStop: () => void;
  onSeek: (ms: number) => void;
}

export function PreviewPanel({
  videoRef,
  musicRef,
  playheadMs,
  durationMs,
  isPlaying,
  activeClip,
  hasMusic,
  onToggle,
  onStop,
  onSeek,
}: PreviewPanelProps) {
  return (
    <section className="preview-panel">
      <div className="program-monitor">
        <video
          ref={videoRef}
          className="video-player"
          playsInline
          preload="auto"
        />
        {!activeClip && (
          <div className="monitor-empty">
            <span>No clip at playhead</span>
          </div>
        )}
        {/* Music plays through this element — synced to timeline */}
        <audio ref={musicRef} preload="auto" />
      </div>

      <TransportControls
        playheadMs={playheadMs}
        durationMs={durationMs}
        isPlaying={isPlaying}
        onToggle={onToggle}
        onStop={onStop}
        onSeek={onSeek}
      />

      <div className="monitor-status">
        {activeClip ? (
          <>
            <span className="monitor-clip">{activeClip.clip.name}</span>
            <span className="monitor-meta">
              Clip {activeClip.clipIndex + 1} · source {formatSource(activeClip)}
            </span>
          </>
        ) : (
          <span className="monitor-meta">Scrub timeline to preview</span>
        )}
        {hasMusic && <span className="monitor-music">🎵 Music synced</span>}
      </div>
    </section>
  );
}

function formatSource(hit: ClipHit): string {
  const s = (hit.sourceTimeMs / 1000).toFixed(1);
  const end = (hit.clip.sourceEndMs / 1000).toFixed(1);
  return `${s}s / ${end}s`;
}
