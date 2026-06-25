# RePrompt

macOS desktop app for prompt-driven video editing. Import multiple clips or a folder, add music, describe your edit, preview on a timeline, export.

## Requirements

- Node.js 18+
- Rust (via `brew install rust`)
- FFmpeg (via `brew install ffmpeg`)

## Development

```bash
cd reprompt
npm install
npm run tauri dev
```

## Build

```bash
npm run tauri build
```

Output: `src-tauri/target/release/bundle/macos/RePrompt.app`

## Workflow

1. **Import** — add multiple videos or pick a folder
2. **Add music** — optional MP3/WAV for beat-synced cuts
3. **Prompt** — describe what you want (e.g. "cut to the beat of the music")
4. **Timeline** — review clips, beats, and playhead
5. **Export** — render final MP4 (sources never modified)

## Prompt examples

- `cut to the beat of the music`
- `montage on every beat`
- `montage on every 2 beats`
- `split on beats`
- `sequence these back to back`
- `trim to first 5 seconds each`

## Features

- Multi-video & folder import
- MP3/audio track support
- Beat detection & beat-synced montage cuts
- Visual timeline with clip blocks and beat markers
- Prompt-first editing (no automatic silence cutting)
- Local files — nothing uploaded
