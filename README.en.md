<p align="center">
  <img src="assets/vidkatalog-logo-en.png" alt="VidKatalog — Your Video Library" width="520" />
</p>

# VidKatalog

> 🌐 **Language / Idioma:** [Português (Brasil)](README.md) | **English**

> **A fast, local-first, distraction-free organizer for your video library** — built with **Rust**, **Iced 0.14**, **SQLite**, and **GStreamer**.

**VidKatalog** lets you search, save, organize, watch, caption, transcribe, annotate, chat with AI, and download YouTube videos directly on your desktop — with **100% of your data stored locally in SQLite** and zero algorithmic feeds.

---

## Table of Contents

- [Features](#features)
- [Architecture & Tech Stack](#architecture--tech-stack)
- [Project Structure](#project-structure)
- [Database & Local Storage](#database--local-storage)
- [System Prerequisites](#system-prerequisites)
- [Installation & Running (Development)](#installation--running-development)
- [Environment Variables (.env)](#environment-variables-env)
- [Quick Start Guide](#quick-start-guide)
- [Languages & Community Translations (`locales/`)](#languages--community-translations-locales)
- [Keyboard Shortcuts](#keyboard-shortcuts)
- [Testing, Linting & Quality](#testing-linting--quality)
- [Building Releases (Linux AppImage, macOS & Windows)](#building-releases-linux-appimage-macos--windows)
- [Technical Documentation](#technical-documentation)
- [AI-Assisted Development (Google Antigravity)](#ai-assisted-development-google-antigravity)
- [Privacy, Security & Disclaimer](#privacy-security--disclaimer)
- [License](#license)

---

## Features

### Organization & Curation
- **Hierarchical Catalogs (`Catalog`):** create root catalogs and nested subcatalogs with video counters, breadcrumb navigation, and instant catalog switching.
- **Subscribed Channels (`Subscribed Channels`):** add channels manually or with 1 click via the `+ Subscribe` button inside the player, and filter your library by channel.
- **Favorites & Tags (`#tag`):** star favorite videos (`★`), attach multiple normalized tags per video, and filter quickly from the top of your workspace.
- **Grid or List View:** toggle between rich thumbnail cards (locally cached) or compact table rows.

### Hybrid Search (Local + YouTube)
- **Instant Local Search:** combined search across titles, channel names, `#tags`, and personal notes directly in SQLite.
- **Integrated YouTube Search (works with or without an API key):** search straight from the top bar (**21 results** per query — a complete 3×7 grid with no trailing empty slot):
  - **Keyless mode (`yt-dlp`):** works out of the box in the AppImage/desktop binary without needing a `.env` file or Google Cloud project.
  - **YouTube Data API v3 mode (optional):** configure your `YOUTUBE_API_KEY` directly in **`⚙ Settings → YouTube API Key`** (or via `.env`) for faster searches and native language filtering (`All languages`, Portuguese, English, Spanish, French, German, Japanese).
  - **Built-in Local Preview (`▶ Watch`):** watch any search result directly in the native player before saving it, with a **`+ Save to Library`** button in the player header and instant return to your search results.
  - **Single or Batch Saving:** save an individual video or all search results at once into a target catalog.
- **Direct URL Import:** add any YouTube URL (`watch?v=`, `youtu.be/`, `shorts/`, `embed/`) via `+ Add URL` or the quick-import footer bar, with automatic **oEmbed** fallback when `YOUTUBE_API_KEY` is not set.

### Built-in Native Player, Captions & Notes
- **In-app Playback:** embedded native player powered by **GStreamer** (real-time RGBA frame rendering) + **`yt-dlp`** stream resolution.
- **Full Controls:** Play/Pause, seek progress bar, skip `±10s`, volume, mute, and **Fullscreen** (`⛶ Fullscreen`).
- **Synced Video Captions (`CC Captions`):** renders synced subtitles at the bottom of the video (both windowed and fullscreen) parsed from `[MM:SS]` / `[HH:MM:SS]` transcript timestamps.
- **Notes Panel:** right-hand editor with **`+ Timestamp [MM:SS]`** insertion at the current playback time and SQLite persistence linked to `video_id` (`video_notes` + `videos.notes`).

### AI Transcription & Contextual Chat
- **Multi-pass Caption Extraction:** extracts official/manual subtitles first and falls back to the video's original track (`.*-orig`) via `yt-dlp`, avoiding `HTTP 429` rate limits on auto-translated tracks.
- **AI Audio Transcription (Fallback or On-Demand):** when captions are unavailable (or when clicking `Transcribe w/ AI`), temporarily downloads audio and transcribes via AI:
  - **Google Gemini:** native support for short audio (`inline_data`) and **long audio (>14 MB) via the Gemini Files API** (automatic cleanup of the remote file afterward).
  - **OpenAI / Compatible (OpenAI Whisper, Groq Whisper, etc.):** optional `ffmpeg` mono `16 kHz / 24 kbps` speech compression when audio exceeds 24 MB.
- **Multiple Named AI Keys (`⚙ Settings → AI Keys`):** add, **edit**, set default, and remove multiple named API keys for **Google Gemini** or any **OpenAI-compatible** provider (OpenAI, Groq, OpenRouter, local Ollama).
- **Contextual Video AI Chat (`AI CHAT`):** chat panel below your notes that provides the selected AI model with the video's metadata, tags, your notes, and saved transcript; full history is stored locally in SQLite per `video_id`.

### Local Downloads, JSON Export, Languages & Help
- **Local Video Download with Quality Selection:** download any video from the library or player in **`Low (360p)`**, **`Medium (720p)`**, or **`High (1080p+)`**, choosing the output folder (defaults to `~/Videos/VidKatalog` or `~/Downloads/VidKatalog`), with shortcuts to open the folder or file.
- **Full JSON Library Export (`⚙ Settings → Export JSON`):** exports catalogs, subscribed channels, videos (with tags and notes), transcripts, and AI chat history to `~/Downloads/vidkatalog-export-<timestamp>.json` (API keys are **never** exported).
- **Languages & Community Translations (`⚙ Settings → Language / Translation`):** external JSON language pack support, shipping with **Portuguese (Brazil)** (`locales/pt-BR.json`), **English** (`locales/en.json`), and a **community template** (`locales/template.json`), automatically switching the header logo between PT and EN.
- **Settings Menu & Built-in Help (`? Help`):** clean header with a floating Settings popup and an interactive, fully localized Help modal.

---

## Architecture & Tech Stack

The project follows **Clean Architecture** across a 3-crate Cargo Workspace with strict separation of concerns:

| Layer / Crate | Responsibility | Key Technologies |
| :--- | :--- | :--- |
| **`yt-core`** | Domain models, URL parser, HTTP client (YouTube Data API v3 + oEmbed + `yt-dlp` fallback), thumbnail cache, stream resolver & downloader (`yt-dlp`), VTT/timestamp caption parser, multi-provider AI client, and external JSON i18n loader | `reqwest` (rustls), `serde`, `serde_json`, `tokio`, `base64`, `url`, `thiserror` |
| **`yt-db`** | SQLite connection (WAL + Foreign Keys), automatic `sqlx` migrations, async repositories (`Folder`, `Video`, `Channel`, `AiKey`, `Transcript`, `Chat`), and `LibraryExport` snapshot | `sqlx` (`sqlite`, `migrate`, `runtime-tokio`) |
| **`yt-gui`** | Dark-mode desktop UI (The Elm Architecture: `App`, `Message`, `update`, `view`, `subscription`), embedded GStreamer player, and Design System matching `docs/06_Design_System.md` | `iced 0.14` (`tokio`, `image`), `gstreamer 0.23`, `gstreamer-app`, `gstreamer-video`, `open` |

---

## Project Structure

```text
VidKatalog/
├── Cargo.toml                         # Rust workspace & shared dependencies
├── .env.example                       # Environment variables template
├── README.md                          # Documentation (Portuguese)
├── README.en.md                       # Documentation (English)
├── assets/
│   ├── vidkatalog.svg                 # Vector application icon
│   ├── vidkatalog.png                 # PNG icon (256x256) for window & AppImage
│   ├── vidkatalog-logo-pt.png         # Full brand logo (Portuguese)
│   ├── vidkatalog-logo-en.png         # Full brand logo (English)
│   └── vidkatalog.desktop             # Linux / AppImage desktop entry
├── locales/
│   ├── pt-BR.json                     # Portuguese (Brazil) translation
│   ├── en.json                        # English translation
│   └── template.json                  # Standard template for community translations
├── scripts/
│   ├── package-linux-appimage.sh      # Linux AppImage packager (x86_64)
│   ├── package-macos.sh               # macOS packager (.app + .dmg)
│   └── package-windows.ps1            # Windows packager (.exe + GStreamer DLLs .zip)
├── .github/workflows/
│   └── release.yml                    # Multi-OS CI/CD (Linux AppImage, macOS DMG, Windows EXE)
├── docs/                              # Product, architecture, LLD & Design System specs
└── crates/
    ├── yt_core/src/
    │   ├── i18n.rs                    # External JSON locale loader + embedded fallback
    │   ├── models.rs                  # Domain structs (Folder, Video, Channel, AiApiKey, LibraryExport...)
    │   ├── youtube_url.rs             # URL parser & ISO-8601 duration formatter
    │   ├── youtube_client.rs          # YouTube Data API v3 + oEmbed + keyless yt-dlp search
    │   ├── thumbnail_cache.rs         # Local thumbnail cache
    │   ├── stream_resolver.rs         # Video stream resolver via yt-dlp
    │   ├── video_downloader.rs        # Local video downloader (Low/Medium/High) via yt-dlp
    │   ├── transcript_extractor.rs    # Multi-pass VTT extraction, audio download & caption cues
    │   └── ai_client.rs               # Gemini (Inline + Files API) & OpenAI-compatible client
    ├── yt_db/
    │   ├── migrations/                # 4 versioned SQLite migrations
    │   ├── src/db.rs                  # WAL/FK connection & export_library()
    │   ├── src/repositories/          # folder, video, channel, ai_key, transcript, chat
    │   └── tests/qa_integration.rs    # QA integration test suite
    └── yt_gui/src/
        ├── app.rs                     # Global state, async update(), and view()
        ├── message.rs                 # Elm Architecture event enum
        ├── state.rs                   # Catalog tree, filters, and pickers
        ├── player.rs                  # GStreamer playback engine (RGBA appsink)
        ├── theme.rs                   # Dark Mode Design System tokens & styles
        └── components/                # header, sidebar, workspace, video_card, youtube_search, player_view, modals
```

---

## Database & Local Storage

All data is stored automatically in your OS user local data directory:

- **Linux:** `~/.local/share/vidkatalog/library.db`
- **macOS:** `~/Library/Application Support/vidkatalog/library.db`
- **Windows:** `%LOCALAPPDATA%\vidkatalog\library.db`

### SQLite Tables (Migrations in `crates/yt_db/migrations/`)
1. `folders` — Hierarchical catalogs and subcatalogs (`parent_id` with `ON DELETE CASCADE`).
2. `videos` — Video metadata, cached thumbnail path, duration, favorite flag, `folder_id`, and notes.
3. `video_tags` — Normalized tags linked by `video_id`.
4. `channels` — User-subscribed channels.
5. `video_notes` — Dedicated per-video notes indexed by `video_id` (synced with `videos.notes`).
6. `video_transcripts` — Saved transcripts (`youtube_subtitles`, `ai_transcription`, `manual`) per `video_id`.
7. `video_chat_messages` — Per-video AI Chat conversation history.
8. `ai_api_keys` — Named AI API keys, provider, chat model, transcription model, base URL, and default flag.

**Other local directories:**
- **Thumbnail cache:** `~/.cache/vidkatalog/thumbnails/` (Linux) / OS equivalent.
- **External locales:** `~/.local/share/vidkatalog/locales/` (Linux) / OS equivalent.
- **Downloaded videos:** `~/Videos/VidKatalog/` (or `~/Downloads/VidKatalog/`, configurable in the download modal).
- **JSON exports:** `~/Downloads/vidkatalog-export-<unix_timestamp>.json`.

---

## System Prerequisites

### 1. Rust Toolchain (to build from source)
- **Rust 1.85+** (Edition 2021) with `cargo`, `rustfmt`, and `clippy`.

### 2. Native Media Libraries (GStreamer) & CLI Tools
The built-in player uses **GStreamer**, and stream resolution / downloads use **`yt-dlp`** (`ffmpeg` is strongly recommended for merging high-quality MP4 streams and compressing long audio for Whisper):

#### Linux (Ubuntu / Pop!_OS / Debian)
```bash
sudo apt update
sudo apt install -y \
  pkg-config \
  libgstreamer1.0-dev \
  libgstreamer-plugins-base1.0-dev \
  gstreamer1.0-plugins-base \
  gstreamer1.0-plugins-good \
  gstreamer1.0-plugins-bad \
  gstreamer1.0-libav \
  ffmpeg
```

Install the latest **`yt-dlp`** (VidKatalog automatically prioritizes `~/.local/bin/yt-dlp`):
```bash
mkdir -p ~/.local/bin
curl -L https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp -o ~/.local/bin/yt-dlp
chmod +x ~/.local/bin/yt-dlp
```

#### macOS (Homebrew)
```bash
brew install pkg-config gstreamer gst-plugins-base gst-plugins-good gst-plugins-bad gst-libav yt-dlp ffmpeg
```

#### Windows
1. Install the **GStreamer Runtime** and **Development** installers (MSVC or MinGW x86_64) from [gstreamer.freedesktop.org/download](https://gstreamer.freedesktop.org/download/).
2. Add `C:\gstreamer\1.0\msvc_x86_64\bin` to `PATH` and `C:\gstreamer\1.0\msvc_x86_64\lib\pkgconfig` to `PKG_CONFIG_PATH`.
3. Install `yt-dlp` and `ffmpeg` (e.g. `winget install yt-dlp.yt-dlp Gyan.FFmpeg`).

---

## Installation & Running (Development)

```bash
# 1. Clone the repository
git clone <REPOSITORY_URL>
cd VidKatalog

# 2. Configure environment variables (optional)
cp .env.example .env

# 3. Build and run in development mode
cargo run
```

For an optimized release build:
```bash
cargo build --release
./target/release/yt-gui
```

---

## Environment Variables (`.env`)

Create a `.env` file in the project root (never commit it):

```dotenv
# Optional: enables faster YouTube Data API v3 search and native language filtering.
# Without it, YouTube search works via yt-dlp and direct URL import works via oEmbed.
YOUTUBE_API_KEY=your_youtube_data_api_v3_key
```

You can also configure `YOUTUBE_API_KEY` directly in the UI via **`⚙ Settings → YouTube API Key`**.  
**AI API keys** (Gemini, OpenAI, Groq, OpenRouter, Ollama) are managed directly in **`⚙ Settings → AI Keys`** and persisted in local SQLite.

---

## Quick Start Guide

1. **Create Catalogs:** click `+ New` under `CATALOG` in the left sidebar to create root catalogs or subcatalogs.
2. **Add Videos:**
   - Click **`+ Add URL`** in the header (or use the quick-import footer bar) to save a link with catalog, tags, and initial notes.
   - Or switch the top search bar to **`YouTube`**, search (21 results in a 3×7 grid), preview locally with **`▶ Watch`**, and click **`+ Save`** (or **`+ Save Results to Catalog`**).
3. **Watch, Caption & Annotate:**
   - Click **`▶ Watch`** on any video.
   - In the right panel, switch between **`Notes`** (`+ Timestamp [MM:SS]` + `Save Notes to DB`) and **`Transcript`** (`Extract Captions` or `Transcribe w/ AI`).
   - Toggle **`CC Captions`** in the player controls to overlay synced subtitles on the video.
4. **Configure AI & Chat:**
   - Open **`⚙ Settings → AI Keys`** and add one or more named keys (e.g. `Personal Gemini` with `gemini-2.5-flash`, `Groq` with `https://api.groq.com/openai/v1`, or `Ollama` with `http://localhost:11434/v1`).
   - Edit any key's name, model, URL, or secret anytime with **`Edit`**.
   - Use **`AI CHAT`** below the notes panel to ask contextual questions about the video.
5. **Download Videos Locally:**
   - Click **`↓`** on a card or **`↓ Download`** in the player, pick **`Low (360p)`**, **`Medium (720p)`**, or **`High (1080p+)`**, and start the download.
6. **Export Library to JSON:**
   - Open **`⚙ Settings → Export JSON`** to save a portable backup to `~/Downloads/vidkatalog-export-<timestamp>.json`.

---

## Languages & Community Translations (`locales/`)

**VidKatalog** loads external **JSON** language packs so anyone can contribute or customize translations without recompiling the app.

### Included Language Packs
- [`locales/pt-BR.json`](locales/pt-BR.json) — **Portuguese (Brazil)** (default)
- [`locales/en.json`](locales/en.json) — **English**
- [`locales/template.json`](locales/template.json) — **Official template for new translations**

### How to Add or Test a Translation
1. In the app, open **`⚙ Settings → Language / Translation`** and click **`Open Locales Folder`** (the app automatically creates the directory and writes the latest `template.json`):
   - **Linux:** `~/.local/share/vidkatalog/locales/`
   - **macOS:** `~/Library/Application Support/vidkatalog/locales/`
   - **Windows:** `%LOCALAPPDATA%\vidkatalog\locales\`
2. Copy `template.json` to `<bcp47-code>.json` (for example `es-ES.json`, `fr-FR.json`, `de-DE.json`).
3. Update the header metadata (`code`, `name`, `native_name`, `author`) and translate the values inside `"strings"` (keeping all keys unchanged).
4. Click **`Reload Translations`** in the Language modal and pick your new language from the dropdown.

> **Safe fallback:** any missing or empty key in a community file automatically falls back to the built-in `pt-BR` string, so partial translations never break the UI.

---

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl + F` | Immediately focuses the search bar (exits the player if open) |
| `Esc` | Closes open Settings menu or modals → exits Fullscreen → returns from player to library → clears active filters/search |

---

## Testing, Linting & Quality

The workspace includes **84 automated tests** covering `yt-core`, `yt-db` (unit + QA integration), and `yt-gui` (state transitions):

```bash
# Run the full test suite
cargo test

# Strict Clippy lint
cargo clippy --all-targets -- -D warnings

# Format check
cargo fmt --check

# Release build
cargo build --release
```

---

## Building Releases (Linux AppImage, macOS & Windows)

> **Native packaging note:** because `yt-gui` links native **GStreamer** C libraries (`pkg-config`) and OS-specific graphics backends (`Vulkan/OpenGL` on Linux, `Metal/AppKit` on macOS, `DirectX/WGL` on Windows), each release binary must be built on its respective target OS (locally or via multi-OS CI/CD).

### 1. Automated Multi-OS Release (GitHub Actions)
The workflow [`.github/workflows/release.yml`](.github/workflows/release.yml) automatically builds and packages all 3 targets on native runners (**Ubuntu**, **macOS**, and **Windows**) whenever a `v*` tag is pushed (or via manual `workflow_dispatch`):

```bash
git tag v0.1.0
git push origin v0.1.0
```

Artifacts published automatically to the Release:
- **Linux:** `VidKatalog-<version>-x86_64.AppImage`
- **macOS (Apple Silicon & Intel):** `VidKatalog-<version>-macos-arm64.dmg` and `VidKatalog-<version>-macos-x86_64.dmg`
- **Windows:** `VidKatalog-<version>-windows-x86_64.zip` (containing `VidKatalog.exe` + GStreamer runtime DLLs/plugins + `locales/`)

### 2. Local Platform Packaging

#### Linux — AppImage (`x86_64`)
```bash
chmod +x scripts/package-linux-appimage.sh
./scripts/package-linux-appimage.sh
# Output: dist/VidKatalog-0.1.0-x86_64.AppImage
```

#### macOS — `.app` & `.dmg` (run on macOS)
```bash
chmod +x scripts/package-macos.sh
./scripts/package-macos.sh
# Output: dist/VidKatalog-0.1.0-macos-<arch>.dmg
```

#### Windows — `.exe` & portable `.zip` (run in PowerShell on Windows)
```powershell
.\scripts\package-windows.ps1
# Output: dist\VidKatalog-0.1.0-windows-x86_64.exe and dist\VidKatalog-0.1.0-windows-x86_64.zip
```

---

## Technical Documentation

See the `docs/` folder for full project specifications:

- [`docs/01_Product_Brief.md`](docs/01_Product_Brief.md) — Product overview and core user workflows
- [`docs/02_UX_UI_Guidelines.md`](docs/02_UX_UI_Guidelines.md) — UX flows and interface principles
- [`docs/03_Architecture_Overview.md`](docs/03_Architecture_Overview.md) — High-level architecture and system boundaries
- [`docs/04_High_Level_Design.md`](docs/04_High_Level_Design.md) — Crate-level structural design
- [`docs/05_Low_Level_Design.md`](docs/05_Low_Level_Design.md) — Internal structures, state machines, and async pipelines
- [`docs/06_Design_System.md`](docs/06_Design_System.md) — Dark Mode palette, typography, spacing, and component specs
- [`docs/07_Roadmap.md`](docs/07_Roadmap.md) — Phased execution roadmap

---

## AI-Assisted Development (Google Antigravity)

This application was designed, implemented, tested, and documented with the assistance of **[Google Antigravity](https://antigravity.google/)** (Google DeepMind's agentic software engineering environment).

### Agents & Capabilities Used
- **Antigravity (Primary Engineering Agent):** end-to-end Clean Architecture implementation in Rust (`yt-core`, `yt-db`, `yt-gui`), SQLite migrations, YouTube Data API v3 / oEmbed / `yt-dlp` integration, embedded GStreamer player, multi-provider AI transcription & chat, community JSON i18n (`locales/`), 84 automated tests, and cross-platform release packaging.
- **`research` Subagent (Codebase & Spec Analysis):** read-only inspection of architecture docs (`docs/`), API surface verification, and dependency checks.
- **`iced` Skill (`.agents/skills/iced`):** idiomatic Rust Iced GUI patterns (The Elm Architecture — `App`, `Message`, `update`, `view`, `Task`, `Subscription`, and custom widget styling).
- **Repository Engineering Rules (`AGENTS.md`):** continuous enforcement of the Dark Mode Design System (`docs/06_Design_System.md`), code quality gates (`cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test`), and Conventional Commits.

---

## Privacy, Security & Disclaimer

- **Local-First:** SQLite database, thumbnail cache, notes, transcripts, and AI chat history stay exclusively on your machine.
- **Protected Secrets:** `.env` and local credentials are excluded via `.gitignore`; JSON library exports **never** include stored API keys.
- **Zero Telemetry:** network connections are only made when you explicitly search/import/watch/download YouTube content or query an AI provider you configured.
- **Trademark Disclaimer:** **VidKatalog** is an independent, open-source project and is **not affiliated with, sponsored by, or endorsed by YouTube or Google LLC**. *YouTube* is a registered trademark of Google LLC.

---

## License

Distributed under the **MIT License**. See [`LICENSE`](LICENSE) for details.
