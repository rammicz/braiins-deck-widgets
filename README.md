# Rammi's Braiins Deck Widgets

A collection of lightweight, open-source WebAssembly (`.nar`) widgets for **Braiins Deck** (and compatible Braiins display devices), built in Rust against the official `bmc-wasm-sdk`.

All widgets work **out of the box without mandatory API keys**, adapt cleanly across every Braiins Deck viewport (**Small** `317×238`, **Medium** `638×238`, **Large** `638×480`, **Full** `1280×480`, and **Round** `480×480`), and keep last known data visible during transient network glitches.

---

## Widgets Included

| Widget | Description | API Key Needed? | Download (`.nar`) |
| :--- | :--- | :--- | :--- |
| **[OpenRouter Top Model](widgets/openrouter-top-model/)** | `#1` most used LLM model on OpenRouter with a Bitcoin-ticker-style sparkline chart & Top 5 breakdown. | **Optional** (zero-setup via public rankings, or add a free OpenRouter key for instant multi-day daily history) | [`openrouter-top-model.nar`](https://github.com/rammicz/braiins-deck-widgets/releases/latest/download/openrouter-top-model.nar) |
| **[OpenRouter Top Agent](widgets/openrouter-top-agent/)** | `#1` most used AI agent / app on OpenRouter (`24H` / `7D` / `30D`) with a live trend sparkline & pace delta. | **Optional** (zero-setup via public rankings, or add a free OpenRouter key for Data API) | [`openrouter-top-agent.nar`](https://github.com/rammicz/braiins-deck-widgets/releases/latest/download/openrouter-top-agent.nar) |
| **[GitHub Trending Issue](widgets/github-trending-issue/)** | Most trending open GitHub issue ranked by reactions or comments (`24H` / `7D` / `30D`), with optional repo/language filters & author avatar. | **Optional** (works anonymously; optional GitHub token raises Search API rate limits) | [`github-trending-issue.nar`](https://github.com/rammicz/braiins-deck-widgets/releases/latest/download/github-trending-issue.nar) |
| **[YouTube Subscribers](widgets/youtube-subscribers/)** | Live subscriber count, circular channel avatar, channel name, and total video count for any YouTube `@handle`. | **No** | [`youtube-subscribers.nar`](https://github.com/rammicz/braiins-deck-widgets/releases/latest/download/youtube-subscribers.nar) |
| **[Donio Campaign](widgets/donio-campaign/)** | Live Donio crowdfunding campaign progress bar, raised amount, target, milestones, and campaign title (`donio.cz` / `donio.sk`). | **No** | [`donio-campaign.nar`](https://github.com/rammicz/braiins-deck-widgets/releases/latest/download/donio-campaign.nar) |

---

## Installation

> **Prerequisite:** Update your Braiins Deck to firmware **`26.10` or newer** (WASM protocol v0).

### Option 1: Install via Braiins Deck Web UI (Recommended)

1. Download any `.nar` file from the [**Latest Release**](https://github.com/rammicz/braiins-deck-widgets/releases/latest).
2. Open your Braiins Deck web interface in a browser (e.g. `http://<deck-ip>/`).
3. Go to **Display Widgets** → **Install Widget**.
4. Drag and drop the `.nar` file, review the third-party widget notice, and confirm installation.
5. Add the widget to any scene and tweak its parameters if desired.

### Option 2: Install via command line

```bash
curl -X POST \
  -H "Content-Type: application/x-nix-archive" \
  --data-binary @dist/openrouter-top-model.nar \
  http://<deck-ip>/api/install_widget_package
```

---

## Widget Details & Configuration

### 1. OpenRouter Top Model (`openrouter-top-model`)
- **Hybrid data source:**
  - **Zero-key mode (default):** Reads live weekly model rankings directly from `openrouter.ai/rankings`, caches historical snapshots in the Deck's KV store to build a live sparkline over time, and renders a ranked curve immediately on first boot.
  - **Data API mode (optional free key):** Provide any OpenRouter API key (`sk-or-v1-...`, no credits consumed) to fetch `GET /api/v1/datasets/rankings-daily` with an instant 7–30 day daily sparkline chart. Automatically falls back to zero-key mode if the key fails.
- **Parameters:** `api_key` (optional), `history_days` (`7–30`, default `14`), `show_runner_ups` (`true`), `refresh_minutes` (`5–120`, default `15`).

### 2. OpenRouter Top Agent (`openrouter-top-agent`)
- **Hybrid data source:**
  - **Zero-key mode (default):** Cross-links `24H`, `7D`, and `30D` app leaderboards from `openrouter.ai/rankings` to show the `#1` AI agent (e.g. CLI / coding / personal agents), its live daily pace trend (`+X.X%` vs. 7-day average), and an immediate Bitcoin-style sparkline that enriches over time in KV storage.
  - **Data API mode (optional free key):** Uses `GET /api/v1/datasets/app-rankings` with automatic fallback to public rankings.
- **Parameters:** `window` (`day` / `week` / `month`), `filter` (`agents` / `all`), `api_key` (optional), `show_runner_ups` (`true`), `refresh_minutes` (`5–120`, default `15`).

### 3. GitHub Trending Issue (`github-trending-issue`)
- Queries GitHub's public Search Issues API for open issues created within the chosen timeframe, ranked by total **reactions** or **comments**.
- Displays the repository (`owner/repo #number`), auto-fitted issue headline, crisp vector reaction & comment counters, author circular avatar, tap-to-cycle through the Top 5 trending issues, and an editorial runner-up queue on **Large** and **Full** viewports.
- **Parameters:** `window` (`1d` / `7d` / `30d`), `sort` (`reactions` / `comments`), `repo` (optional `owner/repo`), `language` (optional, e.g. `rust`), `show_avatar` (`true`), `github_token` (optional), `refresh_minutes` (`5–120`, default `15`).

### 4. YouTube Subscribers (`youtube-subscribers`)
- Resolves any YouTube `@handle` (default `@jirkahernik`) or channel URL via InnerTube with zero API key setup, optional circular channel avatar, channel title, and total video count.
- **Parameters:** `handle`, `show_channel_logo`, `show_channel_name`, `show_video_count`, `refresh_minutes`.

### 5. Donio Campaign (`donio-campaign`)
- Tracks any `donio.cz` or `donio.sk` campaign (default `https://donio.cz/ceska-ai`) with zero API keys, displaying the campaign title, raised amount, target, milestone-segmented progress bar, donor count, and days remaining.
- **Parameters:** `campaign` (URL or slug), `show_cover_image`, `show_milestones`, `refresh_minutes` (`5–120`, default `20`).

---

## Workspace Architecture

```text
braiins-deck-widgets/
├── crates/
│   ├── deck-charts/              # Shared BTC-style sparklines, leaderboard bars, compact formatters, KV history
│   └── openrouter/               # Hybrid OpenRouter rankings client (public RSC + official Data API)
├── widgets/
│   ├── openrouter-top-model/     # OpenRouter Top Model widget
│   ├── openrouter-top-agent/     # OpenRouter Top Agent widget
│   ├── github-trending-issue/    # GitHub Trending Issue widget
│   ├── youtube-subscribers/      # YouTube Subscribers widget
│   └── donio-campaign/           # Donio Campaign crowdfunding widget
└── .scripts/
    ├── pack_nar.py               # Single-widget Nix Archive (.nar) packager
    └── build_all.py              # Build, validate, package, and optionally upload all widgets
```

## Building from Source

Requires Rust (`rustup target add wasm32-unknown-unknown`) and Python 3.10+ (no Nix installation required):

```bash
# Run all unit tests across crates and widgets
cargo test --workspace

# Build and package all 5 widgets into dist/*.nar
python .scripts/build_all.py

# Or build & upload a single widget directly to your Braiins Deck
python .scripts/build_all.py --widget openrouter-top-model --upload http://<deck-ip>
```

---

## License

Licensed under [GPL-3.0-or-later](LICENSE).
OpenRouter rankings data is attributed under CC BY 4.0 (`Source: OpenRouter — openrouter.ai/rankings`).
