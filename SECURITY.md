# Security Policy

**StreamOx** handles sensitive creator credentials locally (`stream_key`, `twitch_oauth_token`, `youtube_api_key`, IRL GPS coordinates, and Moderator access tokens). Security and streamer privacy are first-class priorities.

## Built-In Privacy & Secret Guarantees
- **Local-Only Secrets**: `config.toml`, `scene.json`, `producer.toml`, and local user files are excluded from Git via `.gitignore` and strictly excluded from `.soxpack` exports, `.soxpatch` sync files, and `/mod` Moderator Producer snapshots.
- **Anti-Dox Protection**: `IrlMapWidget` enforces a Haversine Home Privacy Zone (`500m–5km`) and instant `Hide Map` / `PANIC` overrides.
- **LAN / Tunnel Auth**: Mobile Remote (`/ws`) and Moderator Producer (`/mod`) require auto-generated session PINs or revocable per-mod tokens.

## Reporting a Vulnerability
If you discover a security vulnerability (e.g., secret leakage, WebSocket auth bypass, RCE, or XSS in the embedded Mobile Remote / Mod Producer HTML):
1. **Do NOT open a public GitHub issue.**
2. Use **GitHub Private Vulnerability Reporting** (*Security → Advisories → Report a vulnerability*) at https://github.com/Nufiik07/streamox/security/advisories.
3. Include reproduction steps, affected version/commit, and potential impact. We aim to acknowledge reports within 48 hours.
