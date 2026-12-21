# Belka Desktop 0.9.5 — Corrective Self-Review Prompt

You are fixing concrete desktop/site parity and runtime defects in the native
Rust/iced client at `/Users/logininto/Documents/Default Project/belka-linux-rust-client`
after 0.9.0, then publishing 0.9.5. Preserve the Belka 2.56 server contract,
v2.39 logo, Yggdrasil certificate pinning, native Rust/iced rendering, and
RU/EN/ZH/HI localization. Canonical icon sources are the website SVG symbols
and inline SVGs; do not introduce custom replacement icons.

## Confirmed defects and required fixes

**1. Screen sharing and webcam on macOS arm64 show no image.**
- Capture frames in `crates/media/src/video.rs` were timestamped *before*
  JPEG encoding and downscaling. The relay rejects frames whose timestamp is
  older than `MAX_FRAME_AGE_MS` (150 ms). On Retina/4K screens and Mac cameras,
  resizing + JPEG encoding could exceed that budget, so every frame was
  discarded while the toolbar still looked enabled.
- Fix: timestamp each `Capture` *after* encoding, avoid upscaling native frames,
  and use a fast bounded downscale for frames larger than 1280×720 so every
  frame remains inside the relay freshness window.
- Fix macOS bundle metadata: add `NSCameraUsageDescription` and
  `NSMicrophoneUsageDescription` to the app `Info.plist` in the release
  workflow so macOS can grant camera/microphone permission instead of silently
  denying capture.
- Local preview remains delivered through the relay's same-process image
  channel, but frames are no longer stale on arrival; camera/screen tile
  previews now appear.

**2. Profile popover/modal follows the mouse pointer.**
- `profile_layer()` positioned the card from live `cursor_x/cursor_y` on every
  render, so any `CursorMoved` event moved the popup with the cursor.
- Fix: store the click position in `App::profile_anchor_pos` when `Ui::Profile`
  is dispatched and anchor the popover to that fixed position with viewport
  clamping and titlebar-safe minimum top offset. Moving the pointer no longer
  moves the popover.

**3. Some emoji render as monochrome text glyphs (for example ❤️).**
- UI text uses Noto Sans with `text()`, so code points present in Noto Sans
  (such as ❤️ or other symbols) render as text symbols instead of color emoji.
- Fix: add an emoji-text helper using the embedded `Noto Color Emoji` family
  and apply it to emoji-only UI content: reaction picker cells, reaction chip
  emoji, profile/roster/console avatars, message author avatars, sidebar list
  and voice-member avatars, voice tiles, call stage/zoom avatars, group preview
  avatars, profile badge icons, and account identity emoji. Keep plain text
  glyphs only where the website itself uses text symbols.

**4. Legacy “Load previous messages” button must not exist.**
- The desktop still rendered an `older` button whenever `older_available` was
  true. The current website auto-loads older history when the user scrolls to
  the top.
- Fix: remove the button entirely from `chat()`. Add
  `.on_scroll(|viewport| Ui::MessagesScrolled(viewport.relative_offset().y))`
  to the messages scrollable; arm loading when the user has scrolled away from
  the top and automatically call `load_chat(room, true)` when they reach the
  top while more history is available and no load is in flight. Reset arming
  on conversation clear and prevent repeated trigger loops.

**5. Call interface lacks status signaling and tiles are not centered.**
- Render a visible in-panel call status pill for connecting/reconnecting/media
  status/in-voice state; keep the existing failed-media retry overlay.
- Replace the wrapping-row call grid with explicit rows computed from available
  panel width/columns and tile size. Center every row horizontally and compute
  top padding from panel height vs estimated grid height so participant tiles
  are vertically and horizontally centered while remaining scrollable on
  overflow. Keep the focused-stage side strip unbroken.

**6. Native-looking dropdown menus in settings/console.**
- `pick_list` controls (presence DND/Invisible, DM policy, language, media
  devices, role/channel choices) used the default menu drop-down palette.
- Fix: apply website runtime tokens to `pick_list::menu_style` for both
  `select_choice()` and `settings_select()` — surface background, border color,
  corner radius, text color, selected text and `bg_hover` selected background.

**7. Sound and video settings button in calls does nothing.**
- `open_dialog(Dialog::MediaSettings)` returned a camera-enumeration task
  before `self.dialogs.push(dialog)`, so the dialog was never opened.
- Fix: push the dialog before returning the async camera-list task (same
  pattern as `ScreenPicker`), keeping output/input device refresh and camera
  enumeration.

**8. Long nickname wraps in the account panel; buttons must sit below nickname.**
- Account panel placed identity and icon buttons on one row, squeezing long
  display names into multi-line wrapping.
- Fix: make identity a full-width single-line row (emoji + no-wrap clipped bold
  name + presence dot, tooltip bio/open-profile), and place all controls/links
  on wrapped rows strictly underneath the nickname.

**9. Remembered-session keychain prompt (“Allow”) on macOS.**
- Ad-hoc signed macOS builds get a new code identity across versions, so the
  default keychain ACL prompts the user to allow access to the saved device
  session each time. The user should never have to press “Allow” to enter a
  remembered session.
- Fix: on macOS store/read/delete the device-session generic-password item via
  `/usr/bin/security` with `add-generic-password -U -A` (any-application ACL,
  no warning), preserving silent restore in the login keychain and keeping the
  existing keyring path on other platforms. Guard the vault mutex against
  self-deadlock during forget.

**10. OS-native title bar buttons; wanted Discord-like custom controls.**
- Use an undecorated window (`decorations(false)`) and draw a 28px custom
  title bar above every screen: drag area (`Ui::WindowDrag`) on the left and
  custom minimize/maximize/close buttons on the right (`—`, `□`, `×`) with
  hover styling and red close hover. Resolve the window id at startup via
  `window::get_latest()` -> `Ui::WindowId`, toggle maximize state, minimize and
  close through iced window tasks. Pad the workspace below the title bar and
  keep the title bar as the topmost layer.

**11. Project cleanup.**
- Remove `.DS_Store` files and local build/temp debris from
  `belka-linux-rust-client`; do not commit ignored build output or stale
  screenshots. Keep only release/verification artifacts that are referenced.

## Acceptance checklist for 0.9.5

- On macOS arm64, starting screen share or camera opens capture, shows a live
  own preview tile, and keeps producing frames; Info.plist includes camera and
  microphone usage descriptions.
- Popover stays fixed where it was opened when the mouse moves; window can be
  dragged/minimized/maximized/closed using custom title bar buttons.
- ❤️ and other UI emoji render with the color emoji font in reaction picker,
  chips and avatars.
- No “Load previous messages” control; scrolling to the top auto-loads older
  messages once per arming cycle and older history can be read.
- Call panel shows visible call status signaling; tiles are centered both axes
  in normal grid and visible on stage strip; Sound and video dialog opens from
  the call toolbar.
- DND/Invisible/language/device/role selects use themed website dropdown menus.
- Long nickname stays on one line; all account controls wrap below it inside
  the viewport.
- Remembered session restores silently on macOS without an Allow prompt.
- No untracked junk files in the repository; `cargo check --workspace --locked
  --all-targets` passes; build AppImage, macOS arm64/x64, Windows ZIP/MSI and
  publish `v0.9.5` with checksums.
