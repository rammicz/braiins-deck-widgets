# YouTube Subscribers — Braiins Deck Widget

A lightweight WebAssembly (`.nar`) widget for **Braiins Deck** (and compatible Braiins display devices) that shows any YouTube channel's live subscriber count, circular channel logo, channel name, and total video count — **without needing a YouTube API key**.

## Features

- **Zero API key setup** — enter any YouTube `@handle` (default `@jirkahernik`) or paste a channel URL.
- **Optional circular channel logo** — automatically downloads and renders the channel's avatar in the header, or falls back to a crisp YouTube badge when disabled.
- **Responsive across all Braiins Deck layouts** — scales cleanly for **Small** (`317×238`), **Medium** (`638×238`), **Large** (`638×480`), **Full** (`1280×480`), and **Round** (`480×480`) viewports.
- **Resilient polling** — caches the resolved channel ID, keeps last known stats visible during transient network glitches, and lets you configure the refresh interval (`1–60 min`).
- **Tiny footprint** — ~100 KB `.nar` archive built in Rust against the official `bmc-wasm-sdk`.

---

## Installation

> **Prerequisite:** Update your Braiins Deck to the latest firmware release (`26.10` or newer, WASM protocol v0).

### Option 1: Install via Braiins Deck Web UI (Recommended)

1. Download **`youtube-subscribers.nar`** from the [**Latest Release**](https://github.com/rammicz/braiins-deck-youtube-subscribers/releases/latest).
2. Open your Braiins Deck web interface in a browser (e.g. `http://<deck-ip>/`).
3. Go to **Display Widgets** → **Install Widget**.
4. Drag and drop `youtube-subscribers.nar` (or browse for it), review the third-party widget notice, and confirm installation.
5. Add **YouTube Subscribers** (under the **Media** category) to any scene and set your desired `@handle`.

### Option 2: Install via command line

```bash
curl -X POST \
  -H "Content-Type: application/x-nix-archive" \
  --data-binary @youtube-subscribers.nar \
  http://<deck-ip>/api/install_widget_package
```

---

## Configuration

| Parameter | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| **YouTube Handle** (`handle`) | string | `@jirkahernik` | YouTube channel handle (with or without `@`, or a full `youtube.com/@handle` URL) |
| **Show channel logo** (`show_channel_logo`) | boolean | `true` | Displays the channel's circular avatar in the header (when off, shows the YouTube badge) |
| **Show channel name** (`show_channel_name`) | boolean | `true` | Displays the channel title in the header |
| **Show video count** (`show_video_count`) | boolean | `true` | Displays the channel's total video count beside the handle in the footer |
| **Refresh interval** (`refresh_minutes`) | integer (`1–60`) | `5` | How often to refresh subscriber data (in minutes) |

---

## Building from Source

Requires Rust (`rustup target add wasm32-unknown-unknown`) and Python 3.10+ (no Nix installation required to create the `.nar` package):

```bash
# Run unit tests
cargo test

# Build optimized WASM module
cargo build --target wasm32-unknown-unknown --release

# Package into a Braiins Deck .nar archive
python .scripts/pack_nar.py \
  --maintainer rammicz \
  --name youtube-subscribers \
  --manifest manifest.json \
  --wasm target/wasm32-unknown-unknown/release/youtube_subscribers.wasm \
  --icon assets/icon.svg \
  --protocol-major 0 \
  --output dist/youtube-subscribers.nar
```

To build and upload directly to your Deck in one step, add `--upload http://<deck-ip>`.

---

## How It Works

1. Resolves the configured `@handle` to a channel `browseId` via YouTube's web InnerTube `resolve_url` endpoint and caches it in memory.
2. Periodically fetches the compact channel header via InnerTube `browse` to read the channel title, subscriber count, video count, and avatar URL.
3. When **Show channel logo** is enabled, downloads and decodes the avatar bitmap asynchronously via `BitmapSlot::set_fit`.

---

## License

Licensed under [GPL-3.0-or-later](LICENSE).
