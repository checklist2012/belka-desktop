# Belka Desktop 0.9.6

Belka Desktop 0.9.6 fixes the runtime and website-parity issues reported after
0.9.5: smoother bubble rendering, laggy webcam preview, stale voice-channel
participant counts, speaking activity, user-panel hover colors, duplicate leave
voice controls, platform emoji fonts, public-server join errors, language
picker glyphs, left-rail hover descriptions and window/expand controls. Full
root-cause notes are in `docs/SUPER_PROMPT_SELF_REGRESSION_096.md`.

## Fixes

- **Message bubbles:** the website's `rgba(255,255,255,.055)` border was being
  blended in linear space and appeared as a bright hard gray ring around the
  corner; it is now pre-blended to the exact website composite (#272220). Bubble
  cards also get a subtle same-surface outer halo so Retina corners read smoothly
  instead of jagged. Website 14px radius/colors are preserved (square UI stays
  square).
- **Webcam preview:** camera capture now requests 640×360 at a website-matched
  ~15 fps interval (screen share ~11 fps) with a 40 KB JPEG budget and single
  fast fit-within downscale instead of 1280×720 30 fps multi-pass encoding. The
  capture thread keeps up with the camera and preview no longer stutters.
- **Voice channel counts:** `voice_presence` events now update the server's
  `channels[].voice_members` list even outside an active call, so the channel
  participant counter (`N/capacity`) and sidebar roster update immediately when
  someone joins or leaves.
- **Speaking indicator:** microphone activity (`voice_activity`) is now sent
  even when alone in a voice channel (previously skipped when the recipient
  list was empty), uses the website-equivalent RMS threshold, and
  `voice_speaking` updates both call tiles and sidebar voice-member rings,
  including your own avatar.
- **User panel hover colors:** account icon and link buttons now use the
  website token hover (14% accent mixed into `--bg-hover` background, 30%
  accent mixed into `--border` border, text color `--text`) instead of the red
  tint. Pressed/muted states use website `--danger` (#ffa6b0).
- **Leave voice duplicate:** when viewing another conversation while connected
  to a voice channel, the header now renders only the single quick-leave
  button instead of both the call button and quick-leave.
- **Expand/collapse controls:** window minimize/maximize/close controls now use
  crisp inline SVG icons with a restore icon when maximized and refined
  hover/pressed states. The call stage collapse button and camera hover-expand
  affordance were polished to match the website voice button styling.
- **Platform emoji fonts:** emoji-only UI text uses the platform system emoji
  font — `Apple Color Emoji` on macOS, `Segoe UI Emoji` on Windows — while
  Linux embeds and uses `Noto Color Emoji`. Noto Color Emoji is no longer
  embedded on macOS/Windows bundles.
- **Joining public servers:** `/public-servers/{id}/join` returns
  `{ok, server_id}`, not a `Server` object. The desktop now parses that response
  correctly and resets pending join state on errors, so joining no longer shows
  a spurious HTTP/request error after already joining.
- **Language picker tofu:** `pick_list` now uses advanced text shaping with the
  UI font, matching `text()` fallback across embedded Noto CJK and Devanagari
  fonts. 中文 and हिन्दी render in the language selector instead of cubes.
- **Left rail hover:** removed custom tooltips from the server/home/action rail
  buttons; hovering no longer pops up duplicated server or action descriptions.
- **Cleanup:** removed old build caches/temp artifacts and `.DS_Store` junk.

## Preserved behavior

- Native Rust/iced rendering only; Belka 2.56 server contract; v2.39 logo;
  Yggdrasil certificate pinning; RU/EN/ZH/HI localization; canonical website SVG
  icon paths; silent macOS keychain device-session restore.

## Verification

- `cargo check --workspace --locked --all-targets`
- `cargo test -p belka-media -p belka-desktop --locked`
- Linux AppImage, macOS arm64/x64 app bundles and Windows ZIP/MSI built for
  0.9.6; checksums published with the GitHub release.
