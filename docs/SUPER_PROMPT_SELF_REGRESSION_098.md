# Belka Desktop 0.9.8 — Corrective Self-Review Prompt

You are fixing the regressions and parity gaps reported after 0.9.6 in the
native Rust/iced client at
`/Users/logininto/Documents/Default Project/belka-linux-rust-client`, then
publishing 0.9.8. Preserve the Belka 2.57/2.56 server contract, v2.39 logo,
Yggdrasil certificate pinning, native Rust/iced rendering, keyring/session
restore, RU/EN/ZH/HI localization in `text.rs`, and canonical website SVG icon
paths. Never write tokens/passwords/keys into files, logs, docs or remotes.

## Reported defects, root causes and fixes

**1. macOS arm64 webcam stopped enabling after 0.9.6.**
- `nokhwa` AVFoundation access was attempted lazily from `Camera::new` on the
  capture thread without calling `nokhwa_initialize` / checking
  `nokhwa_check`; the stream then only tried a single `640×360` format at
  30 fps and aborted on the first decode error.
- Fix in `crates/media/src/video.rs`: on macOS call `ensure_camera_permission()`
  (fast-path `nokhwa_check`, otherwise `nokhwa_initialize` and wait up to 30 s)
  before opening the device, and allow 45 s for the overall startup handshake
  so the OS permission prompt can be answered. Try MJPEG/YUYV/NV12/GRAY across
  640×360, 640×480 and 1280×720 at 15 fps. Skip up to 8 transient decode
  failures instead of ending the stream. Map timeouts to “Could not enable
  camera” instead of “access not granted”.

**2. Screen sharing never works on macOS even with permission granted.**
- xcap's ScreenCaptureKit recorder was created with defaults (60 fps native
  pixel size, large queue) and without checking screen-capture authorization
  first; a missing grant surfaced as a generic failure.
- Fix: add CoreGraphics FFI for `CGPreflightScreenCaptureAccess` /
  `CGRequestScreenCaptureAccess` and fail with a clear restart message when
  access is still denied. Use `video_recorder_with_options` on macOS/Windows
  with `fps(11)`, `OutputSize::Logical` and `channel_capacity(1)` so the
  recorder composites at logical resolution and replaces stale frames instead
  of queueing them. Add `NSScreenCaptureUsageDescription` to the macOS bundle
  Info.plist and localised capture errors. Keep the existing 854×480 fit for
  platforms that still deliver native pixels.

**3. Client is too heavy on system resources at idle.**
- `App::subscription()` always created a 250 ms `iced::time::every` timer that
  emitted `Ui::Tick`, so an idle connected window ran `update()` and rebuilt
  the full `view()` four times a second. Every mouse move emitted
  `Ui::CursorMoved`, causing a full update/view rebuild per cursor pixel even
  though the cursor position is only read when opening a profile popover.
- Fix in `crates/app/src/state.rs`: maintain `CURSOR_POS` in the runtime event
  handler and return `None` for `CursorMoved`; read the stored position when a
  profile anchor is needed. Run the animation/transient timer only while
  loading, uploading, recording, showing a call notice, status/toast,
  settings status, highlight/history-reset banner, admin update notice, or an
  incoming/outgoing/reconnecting call needs timed work. Drain notification
  clicks when the window gains focus, with a 1 Hz fallback timer only while
  unfocused. Move the Yggdrasil node watchdog tick to a dedicated
  `Ui::WatchdogTick` subscription every 10 s (instead of depending on the UI
  tick), keeping embedded-node recovery working while idle.
- Fix in `crates/media/src/video.rs`: compute a 9×16 luma signature before JPEG
  encoding and skip encoding entirely for a static frame inside the 900 ms
  keepalive window; avoid cloning the JPEG into `Capture`; remove the extra
  screen pacing timer because the recorder already delivers ~11 fps.

**4. Button text is not centered and buttons do not match the website.**
- iced button padding lays out direct text children from the top-left with
  inherited line height, so several `button(text(...))` builders (modal
  actions, console tabs, profile-admin actions, tool chips, links, donation
  footer, placeholders) looked off-center and inconsistent.
- Fix in `crates/app/src/view.rs`: add `centered()` / `centered_label()` helpers
  that wrap labels in fill containers centered on both axes and pair them with
  explicit heights matching website controls (40 px actions/settings, 36 px
  tool/tabs/chips, 34 px console tabs, 28 px mini buttons, 30 px file actions,
  26 px account links). Apply to `action`, `label_action`, `tool_action`,
  `mini_button`, `chip`, `invite_bubble_button`, `link_button`,
  `file_link_button`, `secondary_natural`, `glyph_button`, profile admin
  actions, “Send DM”, donation footer, and reply cancel. Keep website
  `.ui-button` padding (9×15) and button styles; add the website
  `.secondary.adm-danger` outline/hover style for settings account deletion.

**5. Selected text/voice channel is highlighted as a wide rectangle.**
- `channel_button` used `radius(0.0)` and raw `rgba(255,255,255,.07)` (which
  iced blends in linear space), producing a bright square block unlike the
  website.
- Fix: use the website 12 px pill radius (`c.radius(12.0)`), pre-blend 7% white
  over the sidebar background (`mix(mix(c.bg, c.surface, .88), WHITE, .07)`),
  keep `c.border` on the active pill, transparent default border and
  `c.bg_hover` on hover. Square UI still yields 0 radius.

**6. Settings has no website/Android-style Log out and Delete account.**
- The web and Android clients expose these in Settings → Account; desktop only
  had a sidebar link and admin user deletion.
- Fix: add a Settings “Account” section before “Sound and video” with
  `Log out` (`Ui::Logout`) and a danger-styled `Delete account` button opening
  the existing `Dialog::DeleteAccount` password + optional TOTP confirmation.
  Add localised strings; keep existing `DELETE /me` and session-forget flow.

**7. No leave-server flow and admin channel deletion on other servers.**
- Desktop had no `/servers/{id}/leave` handling and no right-click action on
  server rail icons. Server 2.57 adds `POST /servers/{id}/leave` (owner
  rejected) and gives instance admins full `Perms::all()` so the desktop
  console can delete channels on other servers.
- Fix: add `Action::LeaveServer(i64)`, `Dialog::LeaveServer { server, name }`,
  and `Ui::OpenDialog` on right-click of server rail buttons. Render a
  Discord-style modal with the server initials icon, name, owner/member
  subtitle, owner explanation or leave confirmation, and Cancel / Leave server
  (or Got it for owners). On success clear the selected server, its channels,
  roles and console state, leave/hang up only voice calls or chats belonging to
  that server, close dialogs and show “You left the server”. Handle
  `Event::ServerMembershipChanged` similarly when removed remotely, taking care
  not to clear an unrelated DM when `removed_channels` is empty. Refresh
  servers after WS reconnect-style events is not required here; carry pending
  leave state through `Finished` success/error paths.

**8. Version, release and cleanup.**
- Bump workspace `Cargo.toml`/`Cargo.lock` to 0.9.8, workflow
  `BELKA_VERSION` to 0.9.8, metainfo to 0.9.8, README/parity docs to Belka 2.57,
  add macOS screen-capture usage key and update release notes. Confirm both
  Clearnet and Yggdrasil server packages 2.57 embed Android 2.57 APK. Clean
  target/Docker/temp build junk when finished.

## Acceptance checklist for 0.9.8

- [ ] `cargo check --workspace --locked --all-targets` passes.
- [ ] `cargo test --locked -p belka-media -p belka-desktop` passes.
- [ ] macOS camera requests/checks permission and opens a supported format
      with a recoverable error for denial/timeout; screen sharing checks
      permission and configures xcap at 11 fps/logical/queue 1.
- [ ] Idle focused window has no 100/250 ms `Ui::Tick`; Yggdrasil watchdog still
      runs; mouse movement does not emit Ui messages.
- [ ] Channel active pill uses radius 12 and pre-blended 7% white; buttons use
      centered labels with website heights/styles.
- [ ] Settings Account section has Log out and Delete account; right-click
      server rail opens leave modal; owners see delete-server guidance.
- [ ] Server 2.57 + Android 2.57 artifacts exist; desktop v0.9.8 released with
      macOS arm64/x64, Linux AppImage, Windows ZIP/MSI and checksums.
- [ ] RU/EN/ZH/HI strings cover new UI keys.
