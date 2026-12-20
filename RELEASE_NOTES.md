# Belka Desktop 0.6.0

This release is a second, website-grounded 1:1 UI/UX parity pass for the native
Rust/iced desktop client. It keeps the Belka 2.56 server contract, the native
renderer (no WebView/Electron/Tauri webview/CEF), the v2.39 logo and the
Android-style Clearnet/Yggdrasil connection flow from 0.4.2.

## Confirmed visual and modal fixes

- **Overlay stack collapse fixed.** The settings drawer, profile popover and
  floating **Return to call** button were composed inside a nested `stack!` whose
  first child was a zero-sized `Space`; iced sizes a Stack from its first child,
  so those overlays could resolve to `0×0` and disappear/unhittable. Desktop
  layers now sit on one full-size stack in deterministic website z-order:
  workspace → floating return button → drawer/backdrop → profile → modal layer →
  toast, with call overlays placed above the workspace and below profile/drawer/
  modal layers.
- **Profile popover and submodals open reliably.** Usernames/avatars open a
  non-dimming anchored profile card; Make administrator, Delete account, badge
  removal and self-delete prompts are stacked above the profile and return to it
  on cancel. The card now matches website geometry (340px, 18px radius,
  `bg-darker`, 48px avatar, title/id hierarchy, badge pills only inside the
  profile, full-width actions, no fingerprint block).
- **Badge emojis removed from nicknames.** Message author rows no longer render
  compact badge emojis; rewards appear only as pills in the profile popover and
  as badge state text in Settings.
- **Embedded website font system.** Noto Sans (Regular/Bold), Noto Sans CJK,
  Noto Sans Devanagari (Regular/Bold) and Noto Color Emoji are embedded in the
  binary and registered at startup; the default iced font is `Noto Sans`, body
  text uses website-matched line-height/weights, and CJK/Devanagari/emoji no
  longer depend on `BELKA_FONT_DIR` or system fonts.
- **Scrollbars hidden.** Every `scrollable` uses a single hidden-scrollbar
  direction (transparent track, zero visible bar); wheel, trackpad, touch and
  keyboard scrolling remain active in sidebar, rail, messages, profile, drawer,
  modal bodies, roster, server console and lists.
- **Canonical website SVGs.** All icon assets are extracted from the website's
  inline `<symbol>` block, with exact inline paths for workshop hammer, donation
  hand/arrow, Android card icon, laugh reaction, microphone-off and
  headphones-off indicators. Custom `close.svg`/`join.svg` were replaced by the
  website's `×` and `↪` glyphs.

## Website-matched UI structure

- Login uses the website 420px card, 38px padding, 18px radius, 68px brand mark,
  30px title, equal-width Log in/Register buttons, hint, inline error and stats.
- Chat header uses the website eyebrow/title/subtitle hierarchy, 78px-style
  header spacing, ordered tools, green-tinted call button, 11px call/voice
  status text and 36px invite-style tool buttons.
- Message bubbles follow the website hierarchy: 32px avatar box, clickable-name
  row without inline badges, reply quote outside the bubble, 11px/14px padding,
  14px radius, 13px/1.55 body text, right-aligned 10px/75%-opacity timestamp,
  reaction chips only when reactions exist, no empty default heart, and
  right-click message modal with website-style horizontal action row.
- The reaction picker uses the website 340px dialog, 4-column grid, 56px cells,
  27px emoji and close-after-pick behavior.
- Composer uses 48px square icon buttons with canonical 21px SVGs, website count
  placement, reply banner outside the composer, recording bar above it with
  pulsing dot-equivalent, and website hidden/disabled states while muted.
- Settings is a 400px right drawer with 18px padding, `bg-dark` background,
  uppercase section headings separated by rules, native select-style privacy
  and language controls, administration loading state, website labels/hints and
  a compact native Connection section.
- Privacy, Language and Sound and video use dropdown select controls matching the
  website fields (microphone, camera, output, screen audio). Two-step prompt
  flows are implemented for donation proof and artist badge requests.
- Calls use the website 360px call dialog, 76px phone avatar, 23px title,
  128px+ action buttons and website overlay layering. Participant volume uses a
  0–100 slider mapped to the 0–1 local mix range; mute/deafen icons use the
  website inline SVG paths.
- Profile submodals include prompt labels/counters, typed admin confirmations,
  full-width profile actions and two-step badge/donation prompts.
- Darker website modal/shade colors, 18px modal radius, 20px modal padding,
  per-dialog widths (340 reaction, 440 patch notes, 460 standard, 520
  donation/payment, 620 media/keys/TOTP, 720 console), bottom-right toasts and
  website input/button/danger/hover states.

## Preserved behavior and limitations

- Native Rust/iced rendering only; no WebView/Electron/Tauri webview/CEF.
- v2.39 logo, bundled Yggdrasil certificate pinning, keyring session restore,
  automatic Clearnet/Yggdrasil failover, call-safe network switching, E2E
  encryption, bidirectional WebRTC audio (send + receive) with relay/bridge
  coexistence, full server console permissions, and RU/EN/ZH/HI localization.
- Watch Together is not implemented because it would require a WebView or a new
  native media integration; no fake controls are exposed.
- The website's animated wind/pointer canvas background is not reproduced in the
  native renderer; the flat themed background remains.
- Screen audio capture remains dependent on an OS monitor/loopback input device.
- Windows packages remain unsigned portable ZIP/MSI builds; macOS bundles remain
  ad-hoc signed without Developer ID/notarization. See `ALL_SHA256SUMS` and
  [`FEATURE_PARITY.md`](docs/FEATURE_PARITY.md).
