import { useCallback, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useTimelinePlayback } from "../hooks/useTimelinePlayback";
import {
  basename,
  clipDuration,
  DEFAULT_MIX,
  findClipAtTime,
  formatMs,
  MixSettings,
} from "../lib/timeline";
import { PromptResult, TimelineProject } from "../types";
import { PreviewPanel } from "./PreviewPanel";
import { PromptBar } from "./PromptBar";
import { Timeline } from "./Timeline";

interface EditorProps {
  initialProject: TimelineProject;
  onBack: () => void;
}

export function Editor({ initialProject, onBack }: EditorProps) {
  const [project, setProject] = useState(initialProject);
  const [selectedClipId, setSelectedClipId] = useState<string | null>(null);
  const [loading, setLoading] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [lastSummary, setLastSummary] = useState<string | null>(null);
  const [exportMsg, setExportMsg] = useState<string | null>(null);
  const [exporting, setExporting] = useState(false);
  const [mix, setMix] = useState<MixSettings>(DEFAULT_MIX);

  const playback = useTimelinePlayback({ project, mix });
  const activeClip = findClipAtTime(project, playback.playheadMs);
  const selectedClip = project.clips.find((c) => c.id === selectedClipId);

  const runPrompt = async (prompt: string) => {
    playback.pause();
    setLoading("Applying edit…");
    setError(null);
    try {
      const result = await invoke<PromptResult>("run_prompt", { project, prompt });
      setProject(result.project);
      setLastSummary(result.summary);
      playback.seek(0);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(null);
    }
  };

  const addMusic = async () => {
    setError(null);
    const path = await invoke<string | null>("pick_audio_file");
    if (!path) return;
    playback.pause();
    setLoading("Adding music…");
    try {
      const updated = await invoke<TimelineProject>("add_music_track", { project, path });
      setProject(updated);
      setLastSummary(`Added ${basename(path)}`);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(null);
    }
  };

  const detectBeats = async () => {
    setLoading("Analyzing beats…");
    setError(null);
    try {
      const updated = await invoke<TimelineProject>("detect_beats", { project });
      setProject(updated);
      setLastSummary(`Detected ${updated.beatsMs.length} beats`);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(null);
    }
  };

  const exportVideo = async () => {
    playback.pause();
    setExporting(true);
    setError(null);
    try {
      const outPath = await invoke<string | null>("pick_export_path");
      if (!outPath) {
        setExporting(false);
        return;
      }
      await invoke("export_project", { project, outputPath: outPath });
      setExportMsg(`Exported to ${basename(outPath)}`);
    } catch (e) {
      setError(String(e));
    } finally {
      setExporting(false);
    }
  };

  const updateMix = useCallback((patch: Partial<MixSettings>) => {
    setMix((prev) => ({ ...prev, ...patch }));
  }, []);

  return (
    <div className="app editor-shell">
      <header className="toolbar">
        <button className="btn ghost" onClick={onBack}>
          ← Import
        </button>
        <div className="toolbar-meta">
          <span>
            {project.clips.length} clip{project.clips.length !== 1 ? "s" : ""} ·{" "}
            {formatMs(playback.durationMs)}
            {project.beatsMs.length > 0 && ` · ${project.beatsMs.length} beats`}
          </span>
        </div>
        <div className="toolbar-actions">
          <button className="btn ghost" onClick={addMusic}>
            + Music
          </button>
          <button className="btn ghost" onClick={detectBeats} disabled={!!loading}>
            Detect beats
          </button>
          <button className="btn primary" onClick={exportVideo} disabled={exporting}>
            {exporting ? "Exporting…" : "Export"}
          </button>
        </div>
      </header>

      {loading && <div className="banner loading">{loading}</div>}
      {error && <div className="banner error">{error}</div>}
      {exportMsg && <div className="banner success">{exportMsg}</div>}

      <div className="editor-body">
        <PreviewPanel
          videoRef={playback.videoRef}
          musicRef={playback.musicRef}
          playheadMs={playback.playheadMs}
          durationMs={playback.durationMs}
          isPlaying={playback.isPlaying}
          activeClip={activeClip}
          hasMusic={project.audioTracks.length > 0}
          onToggle={playback.toggle}
          onStop={playback.stop}
          onSeek={playback.seek}
        />

        <aside className="side-panel">
          <h2>Mixer</h2>
          <div className="mixer-group">
            <label>
              <span>Video audio</span>
              <input
                type="range"
                min={0}
                max={1}
                step={0.05}
                value={mix.muteVideo ? 0 : mix.videoVolume}
                disabled={mix.muteVideo}
                onChange={(e) => updateMix({ videoVolume: Number(e.target.value) })}
              />
            </label>
            <label className="check">
              <input
                type="checkbox"
                checked={mix.muteVideo}
                onChange={(e) => updateMix({ muteVideo: e.target.checked })}
              />
              Mute video
            </label>
          </div>

          <div className="mixer-group">
            <label>
              <span>Music</span>
              <input
                type="range"
                min={0}
                max={1}
                step={0.05}
                value={mix.muteMusic ? 0 : mix.musicVolume}
                disabled={mix.muteMusic || project.audioTracks.length === 0}
                onChange={(e) => updateMix({ musicVolume: Number(e.target.value) })}
              />
            </label>
            <label className="check">
              <input
                type="checkbox"
                checked={mix.muteMusic}
                onChange={(e) => updateMix({ muteMusic: e.target.checked })}
              />
              Mute music
            </label>
          </div>

          <p className="hint">Space = play · ←/→ = scrub · K = pause</p>

          <h2>Clips</h2>
          <div className="clip-list">
            {project.clips.map((clip) => (
              <button
                key={clip.id}
                type="button"
                className={`clip-row ${selectedClipId === clip.id ? "active" : ""}`}
                onClick={() => {
                  setSelectedClipId(clip.id);
                  playback.seek(clip.timelineStartMs);
                }}
              >
                <span className="clip-row-name">{clip.name}</span>
                <span className="clip-row-meta">
                  {formatMs(clipDuration(clip))} @ {formatMs(clip.timelineStartMs)}
                </span>
              </button>
            ))}
          </div>

          {selectedClip && (
            <div className="clip-detail">
              <strong>{selectedClip.name}</strong>
              <span>
                Source {formatMs(selectedClip.sourceStartMs)} –{" "}
                {formatMs(selectedClip.sourceEndMs)}
              </span>
            </div>
          )}
        </aside>
      </div>

      <PromptBar onSubmit={runPrompt} loading={!!loading} lastSummary={lastSummary} />

      <Timeline
        project={project}
        playheadMs={playback.playheadMs}
        isPlaying={playback.isPlaying}
        onSeek={playback.seek}
        selectedClipId={selectedClipId}
        onSelectClip={setSelectedClipId}
      />

      <footer className="status-bar">
        <span>
          {playback.isPlaying ? "▶ Playing timeline" : "⏸ Paused"} · Sources unmodified until
          export
        </span>
      </footer>
    </div>
  );
}
