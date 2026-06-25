import { useCallback, useEffect, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import {
  computeTotalDuration,
  DEFAULT_MIX,
  findClipAtTime,
  MixSettings,
} from "../lib/timeline";
import { TimelineProject } from "../types";

interface UseTimelinePlaybackOptions {
  project: TimelineProject;
  mix?: MixSettings;
}

export function useTimelinePlayback({ project, mix = DEFAULT_MIX }: UseTimelinePlaybackOptions) {
  const [playheadMs, setPlayheadMs] = useState(0);
  const [isPlaying, setIsPlaying] = useState(false);

  const videoRef = useRef<HTMLVideoElement>(null);
  const musicRef = useRef<HTMLAudioElement>(null);
  const playheadRef = useRef(0);
  const playingRef = useRef(false);
  const activeClipKeyRef = useRef<string | null>(null);
  const musicPathRef = useRef<string | null>(null);
  const rafRef = useRef<number>(0);
  const lastTickRef = useRef(0);

  const durationMs = computeTotalDuration(project);

  const syncVideo = useCallback(
    async (timeMs: number, shouldPlay: boolean) => {
      const vid = videoRef.current;
      if (!vid) return;

      const hit = findClipAtTime(project, timeMs);

      if (!hit) {
        vid.pause();
        return;
      }

      const clipKey = hit.clip.path;
      const targetSec = hit.sourceTimeMs / 1000;
      const src = convertFileSrc(hit.clip.path);

      if (activeClipKeyRef.current !== clipKey) {
        activeClipKeyRef.current = clipKey;
        vid.src = src;
        vid.load();
        await new Promise<void>((resolve) => {
          const done = () => {
            vid.removeEventListener("loadeddata", done);
            resolve();
          };
          if (vid.readyState >= 2) resolve();
          else vid.addEventListener("loadeddata", done);
        });
      }

      vid.volume = mix.muteVideo ? 0 : mix.videoVolume;
      vid.muted = mix.muteVideo;

      if (Math.abs(vid.currentTime - targetSec) > 0.12) {
        try {
          vid.currentTime = targetSec;
        } catch {
          /* seek while loading */
        }
      }

      if (shouldPlay) {
        try {
          await vid.play();
        } catch {
          /* autoplay blocked or loading */
        }
      } else {
        vid.pause();
      }
    },
    [project, mix.muteVideo, mix.videoVolume],
  );

  const syncMusic = useCallback(
    async (timeMs: number, shouldPlay: boolean) => {
      const music = musicRef.current;
      const track = project.audioTracks[0];
      if (!music || !track) return;

      const src = convertFileSrc(track.path);
      if (musicPathRef.current !== track.path) {
        musicPathRef.current = track.path;
        music.src = src;
        music.load();
        await new Promise<void>((resolve) => {
          const done = () => {
            music.removeEventListener("loadeddata", done);
            resolve();
          };
          if (music.readyState >= 2) resolve();
          else music.addEventListener("loadeddata", done);
        });
      }

      music.volume = mix.muteMusic ? 0 : mix.musicVolume * track.volume;

      const musicTimeSec = (timeMs - track.timelineStartMs) / 1000;
      const maxSec = track.durationMs / 1000;

      if (musicTimeSec < 0 || musicTimeSec >= maxSec) {
        music.pause();
        return;
      }

      if (Math.abs(music.currentTime - musicTimeSec) > 0.12) {
        try {
          music.currentTime = musicTimeSec;
        } catch {
          /* seek while loading */
        }
      }

      if (shouldPlay) {
        try {
          await music.play();
        } catch {
          /* autoplay blocked */
        }
      } else {
        music.pause();
      }
    },
    [project.audioTracks, mix.muteMusic, mix.musicVolume],
  );

  const syncAll = useCallback(
    (timeMs: number, shouldPlay: boolean) => {
      syncVideo(timeMs, shouldPlay);
      syncMusic(timeMs, shouldPlay);
    },
    [syncVideo, syncMusic],
  );

  const seek = useCallback(
    (ms: number) => {
      const clamped = Math.max(0, Math.min(ms, durationMs));
      playheadRef.current = clamped;
      setPlayheadMs(clamped);
      syncAll(clamped, playingRef.current);
    },
    [durationMs, syncAll],
  );

  const play = useCallback(() => {
    if (playheadRef.current >= durationMs) {
      seek(0);
    }
    playingRef.current = true;
    setIsPlaying(true);
    syncAll(playheadRef.current, true);
  }, [durationMs, seek, syncAll]);

  const pause = useCallback(() => {
    playingRef.current = false;
    setIsPlaying(false);
    syncAll(playheadRef.current, false);
  }, [syncAll]);

  const toggle = useCallback(() => {
    if (playingRef.current) pause();
    else play();
  }, [play, pause]);

  const stop = useCallback(() => {
    playingRef.current = false;
    setIsPlaying(false);
    playheadRef.current = 0;
    setPlayheadMs(0);
    activeClipKeyRef.current = null;
    syncAll(0, false);
  }, [syncAll]);

  // Master playback clock — drives the whole timeline
  useEffect(() => {
    if (!isPlaying) return;

    lastTickRef.current = performance.now();

    const tick = (now: number) => {
      if (!playingRef.current) return;

      const delta = now - lastTickRef.current;
      lastTickRef.current = now;

      let next = playheadRef.current + delta;
      if (next >= durationMs) {
        next = durationMs;
        playingRef.current = false;
        setIsPlaying(false);
        playheadRef.current = next;
        setPlayheadMs(next);
        syncAll(next, false);
        return;
      }

      playheadRef.current = next;
      setPlayheadMs(next);
      syncAll(next, true);

      rafRef.current = requestAnimationFrame(tick);
    };

    rafRef.current = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(rafRef.current);
  }, [isPlaying, durationMs, syncAll]);

  // Re-sync when project or mix changes while paused
  useEffect(() => {
    if (!playingRef.current) {
      activeClipKeyRef.current = null;
      musicPathRef.current = null;
      syncAll(playheadRef.current, false);
    }
  }, [project, mix, syncAll]);

  // Keyboard shortcuts
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.target instanceof HTMLTextAreaElement || e.target instanceof HTMLInputElement) return;
      if (e.code === "Space") {
        e.preventDefault();
        toggle();
      } else if (e.code === "KeyK") {
        pause();
      } else if (e.code === "Home") {
        seek(0);
      } else if (e.code === "End") {
        seek(durationMs);
      } else if (e.code === "ArrowLeft") {
        seek(playheadRef.current - (e.shiftKey ? 1000 : 100));
      } else if (e.code === "ArrowRight") {
        seek(playheadRef.current + (e.shiftKey ? 1000 : 100));
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [toggle, pause, seek, durationMs]);

  return {
    videoRef,
    musicRef,
    playheadMs,
    isPlaying,
    durationMs,
    play,
    pause,
    toggle,
    stop,
    seek,
  };
}
