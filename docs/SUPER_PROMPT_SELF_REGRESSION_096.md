# Belka Desktop 0.9.6 — Corrective Self-Review Prompt

You are fixing the regressions and website-parity issues reported after 0.9.5
in the native Rust/iced client at
`/Users/logininto/Documents/Default Project/belka-linux-rust-client`, then
publishing 0.9.6. Preserve the Belka 2.56 server contract, v2.39 logo,
Yggdrasil certificate pinning, native Rust/iced rendering, keyring/session
restore, RU/EN/ZH/HI localization in `text.rs`, and canonical website SVG icon
paths. Never write tokens/passwords/keys into files, logs, docs or remotes.

## Reported defects, root causes and fixes

**1. Bubble corner rounding looks harsh/unantialiased.**
- Desktop message bubbles use the website 14px radius, surface fill and 1px
  `rgba(255,255,255,.055)` border, but iced's wgpu renderer blends alpha in
  linear light: 5.5% white over the dark surface came out as a bright `#454544`
  hard ring instead of the website's subtle `#272220`, emphasizing the
  one-physical-pixel rounded-quad edge transition so corners looked jagged.
- Fix: pre-blend the non-own border to the exact CSS composite
  `mix(surface, white, 0.055)` (opaque, matching browsers' sRGB compositing) and
  add a subtle soft same-surface halo behind the bubble card to feather the
  outer corner edge. Keep the exact website radius/border/colors (square UI
  still returns radius 0 and no halo).

**2. Webcam preview stutters.**
- Capture requested 1280×720 at 30fps and re-encoded the full frame at quality
  64, then tried smaller sizes if >52 KB, blocking the camera thread and
  rebuilding the UI 30 times a second. Website capture is 640×360 max, ~15 fps,
  quality ~0.5/0.3, 40 KB budget.
- Fix in `crates/media/src/video.rs`: camera format `640×360@30`, send interval
  66 ms camera / 90 ms screen, source max sizes 640×360 / 854×480, one
  nearest-neighbor fit-within downscale, JPEG encode at quality 50 (fallback
  30, then 0.66 shrink) under a 40 KB budget. Capture stays responsive and
  preview update rate matches the website.

**3. Voice-channel participant count does not change on join.**
- Sidebar count reads `channel.voice_members.len()`. `Event::VoicePresence`
  only updated `self.call.roster`, never `self.channels`.
- Fix: on `VoicePresence`, replace `voice_members` for the matching channel in
  `self.channels` (even when not in a call) before updating call state. Join /
  leave / mute state reflects in `N/capacity` and the sidebar voice list.

**4. Speaking indicator (including own avatar) is not working.**
- `Relay::connected` skipped audio activity detection when the recipient list
  was empty (`if recipients.is_empty() { continue; }` before peak detection), so
  a user alone in a voice channel never sent `voice_activity`; the server only
  broadcasts `voice_speaking` after a change event. Threshold was also higher
  than the website's ~2.2% RMS threshold. `VoiceSpeaking` did not update sidebar
  `voice_members`.
- Fix: compute speaking state before checking recipients and send
  `Command::VoiceActivity` regardless of recipient count; lower loud threshold
  to peak > 1000 (hold 350 ms), matching website; update both call roster and
  matching sidebar channel `voice_members` on `VoiceSpeaking`.

**5. User-panel buttons show red tint on hover.**
- `link_button` and `account_icon_button` used `#ff8491` text and
  `rgba(255,101,122,.10)` red hover fill.
- Website: `.account-controls button:hover` uses background
  `color-mix(in srgb, var(--accent) 14%, var(--bg-hover))` and border
  `color-mix(in srgb, var(--accent) 30%, var(--border))`; `button.link:hover`
  color becomes `var(--text)`. Pressed state uses `var(--danger)` `#ffa6b0` and
  `var(--bg-hover)`.
- Fix: account hover helpers produce those exact mixes for link and icon
  buttons; hover text/ink uses `--text`; pressed/danger uses `c.danger`.

**6. Two “Leave voice” buttons in the top menu; prettier expand/collapse button.**
- While connected to a voice channel and viewing another conversation,
  `chat()` pushed `header_call_button` (“Leave voice”) *and* the quick-leave
  `tool_action`.
- Fix: suppress `header_call_button` when in an active non-direct voice channel
  whose room is not the active conversation, leaving only the single
  quick-leave button.
- Window maximize button used a raw `□` glyph and never switched to restore.
  Replace all three title bar controls with crisp inline SVGs (minimize,
  maximize/restore based on `window_maximized`, close), 36×24 hit targets,
  refined hover/pressed fills and red close hover. Also polish the call stage
  collapse button (36×36, green website voice-button tint, accent hover, subtle
  shadow) and replace the full-tile camera expand wash with a compact top-right
  rounded badge.

**7. Emoji should come from the platform font.**
- Desktop always used embedded `Noto Color Emoji` on every OS.
- Fix: `emoji_font()` selects `Apple Color Emoji` on macOS, `Segoe UI Emoji`
  on Windows, and `Noto Color Emoji` on Linux/other. `main.rs` embeds/registers
  `NotoColorEmoji.ttf` only on non-macOS/non-Windows platforms so macOS and
  Windows use their native color emoji font.

**8. Joining a public/foreign server shows an HTTP error yet still joins.**
- Endpoint `/public-servers/{id}/join` returns `{"ok": true, "server_id": id}`.
  Desktop deserialized it as `belka_protocol::Server` (requiring `id`, `name`),
  so `.json::<Server>()` failed after the server committed membership. The
  resulting `Err` set global error status while `pending_join_server` remained
  stuck (its error branch never cleared it).
- Fix: parse `Value`, read `server_id`, use the captured public server name for
  the navigation result; clear `pending_join_server` in the `Ui::Finished` error
  branch as well.

**9. Language picker shows tofu cubes on macOS for 中文 / हिन्दी.**
- `iced_widget::pick_list` defaults to `text::Shaping::Basic`, unlike the
  app's `text()` helper which uses `Shaping::Advanced`. Basic shaping does not
  perform per-glyph multi-font fallback, so embedded Noto Sans misses CJK and
  Devanagari even though the localized UI text renders fine.
- Fix: set `.text_shaping(Shaping::Advanced)` and
  `.font(ui_font(Weight::Normal))` on both `select_choice()` and
  `settings_select()`; the pick list forwards shaping to its menu.

**10. Hovering left rail shows duplicated description text (e.g. `(лес)`).**
- `rail_icon`, `rail_text` and server buttons were wrapped in `tooltip(...)`.
- Fix: remove rail tooltips; rail items are plain buttons again.

**11. Cleanup old build debris.**
- Remove repo `.DS_Store`, ignored `target/`, and stale temporary packaging/build
  directories from previous versions while keeping current release scripts/tools
  and required binaries.

## Acceptance checklist for 0.9.6

- Bubble corners look smoothly rounded on macOS Retina; square-UI mode still
  yields square corners.
- Webcam/screen capture runs at ~15/11 fps, 640×360 / 854×480 max, no camera
  thread backlog or multi-pass encoding; preview is fluid.
- Joining/leaving a voice channel updates `N/capacity` and sidebar voice members
  immediately for every member; speaking rings light for remote users and for
  yourself, including when alone.
- User-panel buttons hover with the neutral accent-mixed surface/border, not a
  red tint; muted/deafened pressed state uses website danger color.
- Exactly one Leave voice button is visible in the header while in a voice
  channel viewing another conversation.
- Title bar minimize/maximize/restore/close icons are crisp; restore icon shows
  when maximized; stage collapse/expand affordances look polished.
- macOS renders native Apple Color Emoji, Windows native Segoe UI Emoji, Linux
  embedded Noto Color Emoji; no Noto Color Emoji embedded in macOS/Windows.
- Joining a public server succeeds without any spurious error status/toast.
- Language selector shows English, Русский, 中文, हिन्दी and system names without
  tofu cubes; selecting any language localizes immediately.
- Hovering rail icons shows no custom tooltip/description.
- `cargo check --workspace --locked --all-targets` and tests pass; AppImage,
  macOS arm64/x64, Windows ZIP/MSI built; `v0.9.6` released with 12 assets and
  checksums; repository and old temp build junk cleaned.
