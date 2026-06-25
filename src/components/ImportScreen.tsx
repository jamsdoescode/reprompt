import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { TimelineProject } from "../types";

interface ImportScreenProps {
  onProjectReady: (project: TimelineProject) => void;
}

export function ImportScreen({ onProjectReady }: ImportScreenProps) {
  const [loading, setLoading] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [pendingPaths, setPendingPaths] = useState<string[]>([]);
  const [pendingAudio, setPendingAudio] = useState<string | null>(null);

  const importPaths = async (paths: string[]) => {
    if (paths.length === 0) return;
    setLoading(`Importing ${paths.length} clip${paths.length > 1 ? "s" : ""}…`);
    setError(null);
    try {
      let project = await invoke<TimelineProject>("import_videos", { paths });
      if (pendingAudio) {
        project = await invoke<TimelineProject>("add_music_track", {
          project,
          path: pendingAudio,
        });
      }
      onProjectReady(project);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(null);
    }
  };

  const pickVideos = async () => {
    setError(null);
    const paths = await invoke<string[]>("pick_video_files");
    if (paths.length > 0) {
      setPendingPaths((prev) => [...prev, ...paths.filter((p) => !prev.includes(p))]);
    }
  };

  const pickFolder = async () => {
    setError(null);
    const paths = await invoke<string[]>("pick_video_folder");
    if (paths.length > 0) {
      setPendingPaths((prev) => [...prev, ...paths.filter((p) => !prev.includes(p))]);
    }
  };

  const pickAudio = async () => {
    setError(null);
    const path = await invoke<string | null>("pick_audio_file");
    if (path) setPendingAudio(path);
  };

  const continueToEditor = () => importPaths(pendingPaths);

  return (
    <div className="app home">
      <header className="hero import-hero">
        <p className="eyebrow">RePrompt</p>
        <h1>Drop in your footage, then tell it what to do</h1>
        <p className="subtitle">
          Import multiple videos or a whole folder, add music, describe your edit in plain
          English — no automatic silence cutting.
        </p>

        <div className="import-actions">
          <button className="btn primary" onClick={pickVideos} disabled={!!loading}>
            Add videos
          </button>
          <button className="btn ghost" onClick={pickFolder} disabled={!!loading}>
            Import folder
          </button>
          <button className="btn ghost" onClick={pickAudio} disabled={!!loading}>
            {pendingAudio ? "Change music" : "Add MP3 / audio"}
          </button>
        </div>

        {pendingPaths.length > 0 && (
          <div className="import-queue">
            <h3>{pendingPaths.length} video{pendingPaths.length > 1 ? "s" : ""} ready</h3>
            <ul>
              {pendingPaths.slice(0, 6).map((p) => (
                <li key={p}>{p.split(/[/\\]/).pop()}</li>
              ))}
              {pendingPaths.length > 6 && (
                <li>…and {pendingPaths.length - 6} more</li>
              )}
            </ul>
            {pendingAudio && (
              <p className="audio-ready">🎵 {pendingAudio.split(/[/\\]/).pop()}</p>
            )}
            <button
              className="btn primary wide"
              onClick={continueToEditor}
              disabled={!!loading}
            >
              {loading ?? "Continue to editor →"}
            </button>
          </div>
        )}

        {error && <p className="error">{error}</p>}

        <ul className="feature-list">
          <li>Multi-video & folder import</li>
          <li>MP3 music tracks for beat-synced cuts</li>
          <li>Prompt-first — you decide, it executes</li>
          <li>Timeline editor with beat markers</li>
        </ul>
      </header>
    </div>
  );
}
