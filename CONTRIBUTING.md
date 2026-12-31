# Contributing to StreamOx

Thank you for your interest in contributing to **StreamOx**! Whether you are a Rust developer, a UI/theme designer, a translator, or a streamer reporting bugs, your contributions are welcome.

StreamOx is built around three core principles:
1. **100% Native Rust (`egui` / `eframe`)** — zero Electron, zero Chromium/CEF, and minimal idle RAM (<100 MB).
2. **Real Hardware & Broadcast Reliability** — real Windows WASAPI audio, hardware encoders (`NVENC`/`AMF`/`QSV`), and crash-safe recording.
3. **Strict Privacy & Security** — stream keys, OAuth tokens, and API keys are never exposed in `.soxpack` bundles, `/mod` snapshots, diagnostics, or MCP responses.

---

## Local Development Setup

### Prerequisites
- **OS:** Windows 10 or Windows 11 (x64)
- **Rust:** Stable toolchain via [rustup.rs](https://rustup.rs/)
- **FFmpeg:** Installed and available on `PATH` (e.g. `winget install Gyan.FFmpeg`)

### Clone, Test & Run

```powershell
git clone https://github.com/Nufiik07/streamox.git
cd streamox

# Run all unit tests across all 14 workspace crates (must pass with 0 warnings)
cargo test --workspace

# Run the desktop Studio in debug mode
cargo run -p streamox-app

# Build optimized release binaries (streamox.exe + streamox-mcp.exe)
cargo build --release --workspace
```

Release binaries are written to:
- `target\release\streamox.exe`
- `target\release\streamox-mcp.exe`

*(Optional)* For the Flutter companion app in `mobile/`:
```powershell
cd mobile
flutter pub get
flutter analyze --no-fatal-infos
flutter test
```

---

## Contributing a Custom `.soxtheme` Preset (No Rust Required)

Anyone can design and share a custom UI color & geometry preset without writing a single line of Rust:

1. Open StreamOx and go to **Settings -> Appearance & Layout -> Customize UI**.
2. Adjust the live color pickers (**Accent**, **Canvas Well**, **Dock Surface**, **Header/Bars**, **Primary Text**, **Muted Text**, **Border**), **Corner Radius** (`0–10 px`), **UI Scale** (`85%–125%`), and **Border Contrast**.
3. Click **Export Theme (`.soxtheme`)** to save your JSON preset.

A valid `.soxtheme` file uses the `streamox_theme_v1` envelope:

```json
{
  "format": "streamox_theme_v1",
  "theme": {
    "name": "Midnight Emerald",
    "bg_base": "#070A09",
    "bg_panel": "#101614",
    "bg_bar": "#161E1B",
    "accent": "#10B981",
    "text_primary": "#F0F6F4",
    "text_muted": "#8FA69E",
    "border_color": "#212E29",
    "corner_radius": 6,
    "border_thickness": 1.0,
    "border_contrast": "subtle",
    "font_scale": 1.0,
    "density": "normal",
    "base_layout": "modern"
  }
}
```

Valid enum values:
- `border_contrast`: `"subtle"`, `"crisp"`, `"borderless"`
- `density`: `"compact"`, `"normal"`, `"comfortable"`
- `base_layout`: `"modern"`, `"classic_bottom_dock"`, `"pixel_arcade"`, `"kick_player"`, `"twitch_manager"`, `"youtube_studio"`

Submit your `.soxtheme` via the **[Translation or Theme Contribution](.github/ISSUE_TEMPLATE/translation_or_theme.yml)** issue template or a Pull Request.

---

## Improving Any of the 26 Locales

StreamOx ships with 26 European & global locales compiled directly into the binary from [`crates/streamox-app/locales/`](crates/streamox-app/locales/):

> `bg`, `cs`, `da`, `de`, `el`, `en`, `es`, `et`, `fi`, `fr`, `hr`, `hu`, `it`, `lt`, `lv`, `nb`, `nl`, `pl`, `pt`, `ro`, `sk`, `sl`, `sr`, `sv`, `tr`, `uk`

### Translation Rules
1. Use `crates/streamox-app/locales/en.json` as the source of truth.
2. **Never rename or delete JSON keys** — edit only the translated string values.
3. **Preserve placeholder tokens verbatim** (e.g. `{name}`, `{count}`, `{version}`).
4. Keep standard streaming terminology natural for native creators (terms like *Scene*, *Bitrate*, *Stream Key*, *Overlay*, *Audio Mixer* should match what local streamers actually use rather than stiff literal translations).
5. Keep labels concise so buttons and OBS Classic dock headers do not overflow at `1280×720`.

### Verify Your Translation Automatically
StreamOx includes automated locale integrity tests that enforce **100% key parity** and **identical placeholders** across all 26 files:

```powershell
cargo test -p streamox-app i18n
```

Both `key_parity_100_percent_across_all_26_locales` and `placeholder_integrity_identical_across_all_26_locales` must pass before opening a PR.

---

## Pull Request Guidelines

1. **Fork & branch** from `main` using a descriptive branch name (e.g. `fix/wasapi-loopback-retry` or `i18n/polish-de-locale`).
2. **Keep PRs focused** — one feature, bug fix, theme, or locale improvement per PR.
3. **Zero warnings & passing tests** — run both commands cleanly before pushing:
   ```powershell
   cargo test --workspace
   cargo build --release --workspace
   ```
4. **Include screenshots or short recordings** whenever your PR changes UI layout, themes, overlays, or widgets.
5. **Never commit secrets or local state** — verify `git status` does not include `config.toml`, `scene.json`, `bot.toml`, stream keys, or OAuth tokens.
6. **Licensing & Brand Policy** — all code contributions are licensed under **[GNU AGPL-3.0-only](LICENSE)**. Please review [`NOTICE`](NOTICE) and [`TRADEMARK.md`](TRADEMARK.md) before submitting.

Looking to connect Claude or another AI agent to StreamOx? Check out [`docs/MCP_GUIDE.md`](docs/MCP_GUIDE.md).
