import { useState } from "react";

interface PromptBarProps {
  onSubmit: (prompt: string) => void;
  loading: boolean;
  lastSummary: string | null;
}

const SUGGESTIONS = [
  "cut to the beat of the music",
  "montage on every beat",
  "montage on every 2 beats",
  "split on beats",
  "sequence these back to back",
];

export function PromptBar({ onSubmit, loading, lastSummary }: PromptBarProps) {
  const [prompt, setPrompt] = useState("");

  const submit = () => {
    const trimmed = prompt.trim();
    if (!trimmed || loading) return;
    onSubmit(trimmed);
  };

  return (
    <div className="prompt-bar">
      <label htmlFor="edit-prompt">What do you want to do with these clips?</label>
      <div className="prompt-input-row">
        <textarea
          id="edit-prompt"
          rows={2}
          placeholder='e.g. "cut to the beat of the music" or "montage on every 2 beats"'
          value={prompt}
          onChange={(e) => setPrompt(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) submit();
          }}
          disabled={loading}
        />
        <button className="btn primary" onClick={submit} disabled={loading || !prompt.trim()}>
          {loading ? "Working…" : "Apply"}
        </button>
      </div>
      {lastSummary && <p className="prompt-result">{lastSummary}</p>}
      <div className="prompt-suggestions">
        {SUGGESTIONS.map((s) => (
          <button
            key={s}
            type="button"
            className="suggestion-chip"
            onClick={() => setPrompt(s)}
            disabled={loading}
          >
            {s}
          </button>
        ))}
      </div>
    </div>
  );
}
