import { formatMs, formatTimecode } from "../lib/timeline";

interface TransportControlsProps {
  playheadMs: number;
  durationMs: number;
  isPlaying: boolean;
  onToggle: () => void;
  onStop: () => void;
  onSeek: (ms: number) => void;
}

export function TransportControls({
  playheadMs,
  durationMs,
  isPlaying,
  onToggle,
  onStop,
  onSeek,
}: TransportControlsProps) {
  return (
    <div className="transport">
      <div className="transport-buttons">
        <button type="button" className="transport-btn" onClick={onStop} title="Stop (Home)">
          ⏹
        </button>
        <button
          type="button"
          className="transport-btn primary"
          onClick={onToggle}
          title="Play / Pause (Space)"
        >
          {isPlaying ? "⏸" : "▶"}
        </button>
        <button
          type="button"
          className="transport-btn"
          onClick={() => onSeek(Math.max(0, playheadMs - 1000))}
          title="Back 1s"
        >
          ⏪
        </button>
        <button
          type="button"
          className="transport-btn"
          onClick={() => onSeek(Math.min(durationMs, playheadMs + 1000))}
          title="Forward 1s"
        >
          ⏩
        </button>
      </div>

      <div className="transport-scrub">
        <span className="timecode">{formatTimecode(playheadMs)}</span>
        <input
          type="range"
          className="scrubber"
          min={0}
          max={durationMs || 1}
          value={playheadMs}
          onChange={(e) => onSeek(Number(e.target.value))}
        />
        <span className="timecode dim">{formatMs(durationMs)}</span>
      </div>
    </div>
  );
}
