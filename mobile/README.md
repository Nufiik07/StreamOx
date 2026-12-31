# StreamOx Mobile (Public Beta)

Native **Android & iOS** Flutter companion app for **StreamOx Desktop** — connect over local Wi-Fi, Tailscale 4G/5G, or Cloudflare Quick Tunnel with zero monthly fees.

## Highlights
- **1-Tap QR Pairing** with saved Home PC profile + automatic reconnect.
- **No Day Off Daily Streak + Push Reminders**: tracks your daily stream goal & fires a local push reminder before midnight if you haven't hit your goal yet.
- **Safe Remote Go Live**: Pre-Flight Check strip + **2-second Hold-to-Go-Live** safety button + **Wake-on-LAN** magic packet + **PC Performance Sleep** toggle + **PANIC SHIELD**.
- **Deck & Audio**: Scene switcher, WASAPI Audio Mixer sliders + Mute/VOD toggles, Soundboard pads, Macros, Timer (`+1m`/`+5m`), Pet Care, **Instant Replay 0.5x**, and **Save 9:16 Clip**.
- **IRL Studio**: Live Home-PC telemetry, **Live GPS Map Share** (with Home Privacy Zone & 1-tap **Hide Map**), **Native BLE `0x180D` Heart Rate** strap/watch streaming, and SRT copy card for Moblin/Larix.
- **Unified Chat & Mini-Games**: Twitch + Kick + YouTube live chat with Outdoor Big Font toggle, Skip TTS, and 1-tap `Chat Race` / `Live Trivia` / `Boss Fight` launch.

---

## Option 1: Install Android Beta `.apk` Directly (0 € — Free)
1. Open [GitHub Releases](https://github.com/Nufiik07/streamox/releases) on your Android phone.
2. Download **`StreamOx-Mobile-v1.5.0-beta.1.apk`**.
3. Tap the downloaded `.apk` (enable *"Install unknown apps"* for your browser once if prompted).
4. Open StreamOx Desktop on your PC → click **Mobile Remote** → scan the QR code!

## Option 2: Build Locally (Android & iOS)
Install Flutter SDK on Windows (`winget install Google.Flutter`) or macOS (`brew install --cask flutter`), then:

```bash
cd mobile
flutter create --platforms=android,ios --org dev.streamox --project-name streamox_mobile .
flutter pub get
flutter test
flutter build apk --release
```

### Building for iPhone (iOS / TestFlight / App Store)
Requires macOS with Xcode installed:
```bash
cd mobile
flutter create --platforms=ios --org dev.streamox --project-name streamox_mobile .
flutter pub get
flutter build ios --release
# Open ios/Runner.xcworkspace in Xcode -> select your Apple Developer Team -> Archive -> Upload to TestFlight!
```

Licensed strictly under **GNU AGPL-3.0-only** — Copyright © 2026 StreamOx Studio (Nufiiik).
