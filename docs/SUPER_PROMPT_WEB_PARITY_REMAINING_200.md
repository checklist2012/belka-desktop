# Belka Desktop — 200 Remaining Concrete Website Parity Mismatches (English Super Prompt)

You are fixing the native Rust/iced desktop client in `/Users/logininto/Documents/Default Project/belka-linux-rust-client`. The canonical website client is in `../belka-clearnet/belka-0.1.0/static/` (`index.html`, `style.css`, `app.js`, `ui.js`, `directory.js`, `console.js`, `voice-ui.js`, `voice-media.js`, `webrtc.js`, `sounds.js`, `i18n.js`, `watch.js`); server contracts are in `../belka-clearnet/belka-0.1.0/src/main.rs`. Every numbered item below is a concrete mismatch, incorrect implementation, or broken behavior that still exists in the desktop client at commit `b801abd` (`crates/app/src/view.rs`, `state.rs`, `text.rs`, `store.rs`, `main.rs`, `crates/media/src/`). Fix all 200 items so the desktop client matches the website's DOM structure, computed CSS geometry/colors/borders/typography, copy, loading/error states, and interaction behavior.

Rules: modify only `belka-linux-rust-client`; keep native Rust/iced (no WebView/CEF/Electron/Tauri webview, no fake controls); preserve Belka 2.56 server contracts, v2.39 logo, Yggdrasil certificate pinning, keyring restore and the v0.4.2 connection/server picker; route every visible string through `text.rs` with RU/EN/ZH/HI; use canonical website SVG assets; match website runtime theme tokens from `applyUiTheme()`/`applyAccent()` (`app.js:3649-3678`); verify with `cargo check --workspace --locked --all-targets`, `cargo test --workspace --locked`, and real runtime screenshots before finishing.

## A. Shell, overlays, theme tokens, typography, global controls, profile (1-30)

**1. Desktop still nests full-window overlay stacks inside one another.**
- Desktop: `view()` (`view.rs:1153-1265`) takes `desktop()` (which already returns a full-window `stack!` containing return-to-call, settings shade/drawer, history notice, profile layer and zoom overlay) and `modal_frame()` (`view.rs:10218-10254`) wraps the entire page again in `stack![page, shade, outer]`; `profile_layer()` (`view.rs:2256-2284`) and `call_overlay()` (`view.rs:1324-1436`) each add further nested stacks.
- Website: `ui.js:15-133` has one `.ui-layer` modal root, `directory.js:36-86` has one `.profile-popover` layer, `.call-overlay` and `.settings-drawer` are siblings in the top-level stacking context with fixed z-indexes.
- Fix: build one root `stack!` in `view()` and push workspace, call overlay, return-to-call, settings drawer, history notice, profile popover/loading, admin banner, modal shade/dialog and toast as direct layers in the website z-order; overlays must never nest full-window stacks inside another layer.

**2. Modal dialog widths are fixed instead of being clamped to the viewport.**
- Desktop: `modal_frame()` (`view.rs:10218-10254`) uses fixed `.width(width)` values from `view.rs:10199-10207` (460, 520, 720, 620, 440, 340) with only outer padding 20; on windows narrower than width+40 the dialog is clipped/overflows.
- Website: `.ui-dialog{width:min(460px,100%);max-height:86vh}` and overrides `min(520px,100%)`, `min(720px,100%)`, `min(340px,100%)` (`style.css:1577-1587,1044-1049,1994-2005`), with `.ui-layer{padding:20px}`.
- Fix: compute each dialog width as `min(base_width, window_width - 40)` (and clamp height to 86% of window height), preserving per-dialog base widths.

**3. Profile popover position is derived from the cursor, not the clicked trigger's bounds.**
- Desktop: `profile_layer()` (`view.rs:2256-2284`) computes `left = app.cursor_x - 16` and `top = app.cursor_y + 8`, ignoring `ProfileAnchor` and the trigger widget; keyboard activation or a cursor far from the trigger places the card away from the name/server/roster/voice/settings trigger.
- Website: `positionProfile()` (`directory.js:53-70`) reads `profileAnchor.getBoundingClientRect()`, uses `left = rect.left`, `top = rect.bottom + 8`, flips above when overflowing, clamps 12px to viewport edges and repositions on resize/scroll.
- Fix: store the actual clicked widget rectangle (or compute per-trigger anchor coordinates) when dispatching `Ui::Profile`, position below+8 with vertical flip and 12px viewport clamping, and recompute on window resize/scroll.

**4. Profile height flip/clamp uses a hard-coded 560px estimate instead of the measured card height.**
- Desktop: `profile_layer()` (`view.rs:2259-2268`) sets `estimated_height = max_height.min(560.0)` and uses it for flipping/clamping; short cards flip too early near the bottom and taller cards can still overflow.
- Website: `positionProfile()` (`directory.js:53-70`) uses the actual `profilePopover.offsetHeight` and `offsetWidth`, clamps `top` between 12 and `innerHeight - height - 12`.
- Fix: measure the rendered profile card dimensions (or store actual height after layout) and use real width/height for below/flip/clamp logic.

**5. Profile popover card has a fixed 340px width that overflows narrow windows.**
- Desktop: `profile_popover()` (`view.rs:2224-2240`) and `profile_loading_popover()` (`view.rs:2286-2300`) set `.width(340)` unconditionally.
- Website: `.profile-popover{width:min(340px,calc(100vw - 24px));max-height:calc(100dvh - 24px)}` (`style.css:1305-1321`).
- Fix: clamp the card width to `window_width - 24` (minimum sensible width) and the max height to `window_height - 24` for both loaded and loading states.

**6. Profile display name can wrap to multiple lines instead of single-line ellipsis.**
- Desktop: `profile_popover()` (`view.rs:2044-2060`) puts `heading(display).size(17)` inside `.width(Length::Fill).clip(true)` without `Wrapping::None`, so long names wrap inside the header column.
- Website: `.profile-titles h3{overflow:hidden;font-size:17px;text-overflow:ellipsis;white-space:nowrap}` (`style.css:1326`).
- Fix: render the profile name with no wrapping and single-line clipping/ellipsis behavior inside the title column.

**7. Profile admin heading uses medium body styling instead of the website strong heading and action hierarchy.**
- Desktop: `profile_popover()` (`view.rs:2170-2240`) renders `Administration` as `text(...).size(15).font(Weight::Medium)` and custom 15px buttons with no bold/strong heading treatment or spacing parity.
- Website: `directory.js:170-232` creates `.profile-admin` with `<strong>Администрирование</strong>` and `.ui-button` buttons inside `display:grid;gap:8px;padding-top:12px;border-top:1px solid var(--border)` (`style.css:1362-1368`).
- Fix: match the bold strong heading, full-width `.ui-button` sizing/weights and 8px gap, preserving the border-top separator only for the admin section.

**8. The admin update banner's click layer spans the entire window and swallows/dismisses unrelated clicks.**
- Desktop: `view()` (`view.rs:1187-1234`) wraps the centered banner in `mouse_area(container(banner).width(Length::Fill).height(Length::Fill)...).on_press(Ui::DismissAdminUpdate)`; the mouse area covers the whole viewport, so clicking anywhere outside the banner dismisses it and blocks underlying UI for up to 10 seconds.
- Website: `checkAdminUpdates()` (`app.js:3606-3629`) appends `.admin-update-banner` as a small centered fixed box with `banner.onclick = () => banner.remove()`; only clicks on the banner dismiss it, other UI remains clickable.
- Fix: hit-test only the banner itself (no full-window interactive container), keep the outer layer non-interactive, and keep click-to-dismiss plus 10s auto-removal.

**9. Toast error styling is guessed from English substrings and fails for localized error text.**
- Desktop: `view()` (`view.rs:1250-1258`) decides `error = lower.contains("error") || lower.contains("could not") ...` on `app.status`; Russian/Chinese/Hindi error messages or messages like "Link copied" etc. are misclassified, and there is no explicit success/error kind in state.
- Website: `toast(message, 'error')` (`ui.js`/`app.js`) explicitly uses `.toast-error{border-color:var(--danger)}` (`style.css:1685-1704`), independent of message language.
- Fix: carry an explicit status/toast severity (`Info`/`Error`/`Success`) in desktop state and render `.toast-error` border/colors from that severity, never by parsing text.

**10. Desktop has a single global status message instead of the website toast queue and fade-out.**
- Desktop: `view()` (`view.rs:1239-1265`) renders one `app.status` box bottom-right; a newer status immediately overwrites the previous one, and `tick()` clears it after 3s with no queue/exit transition.
- Website: `.toast-host` (`style.css:1685-1704`) stacks `.toast` children, appends/removes individual toasts independently, and `.toast.out` fades/translates on dismissal.
- Fix: implement a toast queue/list with stable IDs, independent timeouts, stacking gap 8, bottom/right 18px host, and fade/out state while preserving non-toast inline statuses (settings/admin/media/console).

**11. Login hint uses the themed muted token instead of the website's fixed #a3a3a9 hint color.**
- Desktop: `Colors::from` (`view.rs:142-173`) sets `hint` to `#a3a3a9` only for theme 0 and to `muted` for Steam 2004/Ice; `login()` (`view.rs:1640-1649`) uses `.color(c.hint)` for the hint paragraph.
- Website: `.hint{margin-top:20px;color:#a3a3a9;font-size:12px;line-height:1.75}` (`style.css:183-188`) stays fixed across themes.
- Fix: use a fixed `#a3a3a9` login hint color (or a dedicated hint token equal to the website computed value) regardless of theme.

**12. Eyebrow typography omits website weight, tracking and line-height values.**
- Desktop: `eyebrow()` (`view.rs:42-47`) uses size 9, `Weight::Medium`, line_height 1.5; chat header wraps it with only bottom padding 3 and call overlay uses container bottom padding 8.
- Website: `.eyebrow{display:block;margin-bottom:3px;color:var(--text-muted);font-size:9px;font-weight:800;letter-spacing:1.35px}`; `.call-dialog .eyebrow{margin-bottom:8px}` (`style.css:477-484,597-599`).
- Fix: match the bold/extra-bold weight, 1.35px tracking approximation, compact line-height and exact bottom margins for chat header and call dialog eyebrows.

**13. Website letter-spacing rules are missing across brand, headings, badges and controls.**
- Desktop: `text()`/`heading()`/`section_title()`/`profile_badge_pills()`/`unread_pill()` (`view.rs:31-47,901-908,1053-1087,1106-1151`) never apply tracking; brand uses default spacing (`view.rs:2760-2775`); buttons have no tracking.
- Website: `.section-title{letter-spacing:1.15px}`, `.eyebrow{letter-spacing:1.35px}`, `.sidebar-brand{letter-spacing:-.5px}`, `.profile-badge{letter-spacing:1.15px}`, `.chat-header h1{letter-spacing:-.25px}`, calm rules `.section-title,.eyebrow,.profile-badge,.unread-badge{letter-spacing:.06em}`, `.sidebar-brand,.chat-header h1,.file-card-name{letter-spacing:-.01em}`, `.reaction-chip`/buttons `.01em` (`style.css:271-281,359-366,486-498,1339-1352,2501-2506`).
- Fix: add a tracking-capable text helper/layout strategy (or custom text draw) and apply the per-role letter-spacing values to these elements.

**14. Disabled buttons are simulated by mixing colors instead of website opacity.**
- Desktop: `button_style()` (`view.rs:251-294`), `ui_button_style()` (`view.rs:296-335`), `toolbar_style()` (`view.rs:5157-5202`) and `icon_button()`/`glyph_button()` (`view.rs:631-715`) replace disabled fill/text/border with `mix(base, bg, .45/.55)` instead of applying opacity to the whole rendered control.
- Website: `button:disabled{opacity:.45}` and `.ui-button:disabled{opacity:.55}` / `.voice-button` disabled inherit opacity (`style.css:1873-1877,1681`), so borders/icons/text fade uniformly over the backdrop.
- Fix: support real compositing opacity for disabled button content (or compute a consistent alpha composite over background for all parts including child SVG icons) matching `.45`/`.55`, and stop substituting muted color tokens.

**15. Base secondary-button hover border uses a 30% accent mix instead of the website 45% mix.**
- Desktop: `button_style()` `ButtonKind::Plain` hover (`view.rs:263-270`) uses `mix(c.border, c.accent, 0.30)`.
- Website: `button.secondary:hover:not(:disabled){border-color:color-mix(in srgb,var(--accent) 45%,var(--border));background:var(--bg-hover)}` (`style.css:177-180`).
- Fix: use the 45% accent-border mix for secondary/base Plain controls (while keeping `.ui-button` neutral hover rules separate).

**16. The generic `input()` helper applies sign-in padding/size to console, role-editor and channel forms.**
- Desktop: `input()` (`view.rs:743-791`) hard-codes size 15 and padding `[13,14]`; it is still used in Role editor name/color/rank (`view.rs:10077-10105`), Console Overview name (`view.rs:9658`), Channel create (`view.rs:9958`), Invite group (`view.rs:7355`).
- Website: `.ui-input{width:100%;padding:10px 12px;background:var(--bg);border:1px solid var(--border);border-radius:12px;font:inherit}`, `.console-field .ui-input{font-size:14px}` (`style.css:1599-1607,2159-2166`); only `.login-box input` uses padding 13px 14px (`style.css:134-138`).
- Fix: split login inputs from form `.ui-input` helpers; use padding 10px 12px, font 15px (14px inside console fields), radius 12/square 0, accent focus border/outline for all non-login fields.

**17. `select_choice()` uses a 13px hover-filled select style and is reused for role/channel/invite controls.**
- Desktop: `select_choice()` (`view.rs:793-824`) hard-codes `text_size(13)`, padding `[9,11]`, and changes background to `c.bg_hover` on Hovered/Opened; it is used for console role selects and channel-kind selectors (`view.rs:9741-9751,9996-10008`).
- Website: `.role-select{max-width:190px;padding:6px 8px;border:1px solid var(--border);background:var(--bg-dark);color:var(--text);font-size:12px}` (`style.css:2111-2116`); settings selects use `.settings-drawer select{width:100%;padding:9px 11px;background:var(--bg);border:1px solid var(--border);font:inherit}` (`style.css:1767-1776`).
- Fix: create distinct select styles/components for `.role-select`, settings selects and other choices, with matching font sizes, padding, background (including `--bg-dark` runtime = bg) and no hover background swap.

**18. Custom checkboxes are only clickable on the 18px square; their text labels do not toggle and have no focus/disabled behavior.**
- Desktop: `web_checkbox()` (`view.rs:6302-6340`) returns a standalone `button` 18×18; `settings_check_row()` (`view.rs:6342-6360`) and the role permission row (`view.rs:10150-10175`) put text in separate widgets, so clicking label text does nothing.
- Website: every checkbox is wrapped inside a `<label>` (`index.html:433,443,445-450,469-493`) or `.permission` label (`console.js:612-627`), so clicking the whole label toggles the input; global custom checkbox styles at `style.css:2527-2545`.
- Fix: make each checkbox row one interactive `mouse_area`/button covering box and label, toggle on the whole row, and expose hover/focus-visible/disabled visual states.

**19. Focus-visible outlines/rings are missing on custom buttons, checkboxes, selects and most inputs.**
- Desktop: focus state is only a border-color swap to `c.accent` in `input()`, `settings_input()`, `settings_textarea()` and `select_choice()`; custom buttons/checkboxes/swatches have no `:focus-visible` equivalent at all.
- Website: `button:focus-visible,input:focus-visible{outline:2px solid var(--accent);outline-offset:2px}`, `.ui-input:focus{outline:2px solid var(--accent);outline-offset:1px}`, `.ui-input:focus-visible` inherits global (`style.css:65-69,1607`).
- Fix: implement keyboard-focus tracking and a 2px accent focus ring/offset for all interactive controls (buttons, inputs, selects, checkboxes, swatches, tabs, tiles), without showing it for pointer clicks.

**20. The startup/connection card lost its outline after `surface()` stopped drawing borders.**
- Desktop: `surface()` (`view.rs:209-219`) now sets `width: 0.0`; `startup()` (`view.rs:1522-1530`) still uses `.style(surface(c, c.surface, true))`, so choosing/restoring/failed network cards render with no 1px border, unlike the website's card treatment.
- Website: `.login-box{border:1px solid var(--border);border-radius:18px;background:var(--surface)}` and all native dialogs/cards use `border:1px solid var(--border)` (`style.css:80-87`).
- Fix: use an explicit bordered card style for the startup screens (and audit remaining `surface()` call sites) so the border/radius/background match the website card tokens.

**21. Modal Prompt dialogs never autofocus or select the input.**
- Desktop: `Dialog::Prompt` (`view.rs:9001-9164`) renders `text_input(...)` without an `id`, and `open_dialog()` (`state.rs:3034-3132`) returns `Task::none()` for Prompt, so keyboard focus stays on the opening control and typing does nothing until Tab.
- Website: `BelkaUI.modal({...,focusInput:true})` (`ui.js:117-133`) focuses the first `input,textarea` and selects its text when the prompt opens.
- Fix: assign a prompt input id, return an iced focus task when opening/stacking Prompt dialogs, and focus/select the input (preserving focus when the second stacked prompt opens).

**22. Several still-reachable legacy dialogs bypass the standard website modal title/body/actions system.**
- Desktop: `Dialog::InviteGroup` (`view.rs:7353-7358`) uses title size 19, no field label, Invite primary then Cancel plain left-aligned; `Dialog::RecordVoice` (`view.rs:7348-7352`) and `Dialog::DeleteAccount` (`view.rs:7514-7538`) still use old size 16/20 columns and left-wrapped button rows; `Dialog::BadgeRequest` (`view.rs:8172-8200`) still uses old size-20 form whereas badge requests now go through prompts.
- Website: all modal dialogs use `.ui-dialog` with `.ui-title` 16px, `.ui-body`, `.ui-field/.ui-label/.ui-input`, and right-aligned `.ui-actions` gap 14 margin-top 22 with Cancel before primary/danger (`ui.js:82-150`, `style.css:1593-1623`).
- Fix: migrate InviteGroup to a normal labeled field with right-aligned Cancel/Invite, remove dead legacy branches or convert them to the same modal components, and ensure no branch keeps ad-hoc title sizes/order.

**23. `secondary_natural()` hard-codes 13px text while website `button.secondary` inherits 15px body text.**
- Desktop: `secondary_natural()` (`view.rs:7263-7271`) uses `text(label).size(13).font(Medium)`, used for console "+ New role", "Edit (admin)", instance Back and similar buttons.
- Website: `button.primary,button.secondary{min-height:40px;font-weight:650}` inherits `font:15px/1.5` from `html,body` (`style.css:14-24,155-165`), and `.sidebar-actions button` is the only 12px override.
- Fix: use inherited 15px text (weight ~650/Medium) with correct padding for secondary controls, keeping the explicit 12px compact overrides only where CSS specifies them.

**24. Buttons and controls lack the website's 1px active-press translate feedback.**
- Desktop: `button_style`, `ui_button_style`, `toolbar_style` handle `Pressed` by only darkening the fill; no vertical transform is applied.
- Website: `button:active:not(:disabled){transform:translateY(1px)}` applies to every button (`style.css:61-63`).
- Fix: apply equivalent 1px downward press offset/visual translation for pressed pointer states across custom buttons/tabs/tiles where feasible.

**25. Tooltip helper spawns tooltips for every control even when the website relies on native `title`/`aria-label` only, and some controls have no accessible tooltip/label.**
- Desktop: `icon_button()`/`glyph_button()` (`view.rs:631-715`) always wrap a `tooltip`; custom controls such as sidebar channel "+" (`view.rs:2837-2866`), account identity, reaction picker cells, modal close buttons lack title/aria equivalents or use mismatched tooltip keys.
- Website: interactive controls carry `title`/`aria-label` (e.g. `#channel-new title="Создать текстовый канал"`, `#settings-close aria-label="Закрыть настройки"`, `.voice-reaction-button aria-label`, `#return-to-call aria-label/title`) and no custom tooltip wrappers.
- Fix: provide consistent tooltip/accessible labels for every icon-only/compact control with website-equivalent localized text and avoid double-wrapped tooltips where `icon_button` already adds one.

**26. Color/typography constants still reference hard-coded values that diverge from runtime theme/CSS variables.**
- Desktop: `view.rs` still contains hard-coded `#ff8291`, `#8be5ba`, `#ff9aa7`, `#b7b2d8`, `#86868c`, `#777a8d`, `#707386`, `#f3f2fa`, `#999bad`, etc. in scattered widgets; several don't map to theme tokens exactly when theme colors change, and `DANGER_TEXT` is unused while other code uses different error shades.
- Website: theme-dependent colors come from CSS variables/computed mixes (`var(--accent)`, `color-mix(...)`) while only fixed semantic accents are hard-coded intentionally (`#77e2b2`, `#ff8291`, `#86868c`, `#f3f2fa`, etc.); colors must be applied to the exact selectors they belong to.
- Fix: centralize semantic colors in the theme/color helper and replace scattered magic colors with the exact website token/mix per component (especially error, muted, call status, hover and accent-ink shades).

**27. The connection/network picker still uses native-only typography and layout conventions not aligned with the website's modal/card system.**
- Desktop: `instances()` (`view.rs:1726-1860`) uses a custom 18px heading/13px subtitle, 11px section headers, a `secondary_natural` Back button (13px) and a 20px card padding; `startup()` (`view.rs:1450-1535`) uses size-30 brand, size-24 status headings and generic action buttons.
- Website: the site's card/modal system uses `.ui-dialog`/`.ui-title` (16px), 15px body text, `button.secondary`/`button.primary` typography (min-height 40, weight 650), and consistent 18px card radius/border tokens (`style.css:155-180,1568-1593`).
- Fix: restyle both native connection screens with the website's modal/card typography, button metrics, spacing and theme tokens while retaining the v0.4.2 server discovery/selection behaviors.

**28. Theme-aware `accent-ink` contrast computation diverges for light/colored accents and disabled states.**
- Desktop: `Colors::from` (`view.rs:93-173`) sets `ink` light text to `rgb(0xf7f4f0)` for low luminance but many components hard-code `Color::WHITE`, `#0b0d0e`, or `c.ink` inconsistently; e.g reaction/voice glyph colors, file/invite buttons and disabled label mixes don't consistently use accent-ink/interactive tokens.
- Website: `applyAccent()` computes `--accent-ink = luminance >= .179 ? '#0b0d0e' : '#f7f4f0'` and all primary/accent text uses `var(--accent-ink)`; fixed whites are used only where selectors explicitly specify `#fff` (`app.js:3655-3668`, `style.css`).
- Fix: derive every text/icon color on accent/primary surfaces from `c.ink`, use white only for website-explicit white labels (e.g. voice name pill), and verify OLED/Steam/Ice plus square theme combinations.

**29. Animation/transition parity is absent for overlays, toasts, call card, profile and loading indicators.**
- Desktop: `modal_frame` (`view.rs:10218-10254`), `call_overlay` (`view.rs:1267-1436`), `profile_popover` (`view.rs:2016-2250`) and toast rendering have no enter/exit animation; loading dots (`view.rs:4098-4110`) are static alpha dots.
- Website: `.ui-dialog`/`.profile-popover` `ui-in .16s`, `.call-dialog` `call-pop 180ms`, `.call-avatar` `ring-pulse 1.8s`, `.toast` opacity/transform transition, `loading-dot` `belka-dot 1.15s` staggered (`style.css:1584-1592,564-595,1204-1238,1685-1704`).
- Fix: implement tick-driven enter/fade/pulse/dot animations for these overlays using iced time subscription state, respecting reduced-motion fallbacks; do not leave static dots or abrupt overlays.

**30. Profile/self/admin action feedback returns generic toast strings instead of website-specific localized results.**
- Desktop: `pending_success` mapping (`state.rs:4630-4690`) contains static keys such as `"Server name saved"`, `"Administrator granted"`, `"Role deleted"`, `"Tester badge granted"`, `"Invite friend"`, etc., and several new keys are not fully translated in `text.rs`; errors go to one generic status line.
- Website: actions produce specific localized messages/toasts and update the originating view (e.g. `toast(\`${profile.username} теперь администратор\`)`, remove-badge toasts, role updated with member name, saved status lines) (`directory.js:170-322`, `console.js:430-560`).
- Fix: carry action-specific success/error message payloads (including username/role/server name) and render them in the component's website location (toast vs inline status), adding complete RU/EN/ZH/HI translations in `text.rs`.

## B. Main rail, sidebar, home lists, friends, search, account shell, roster (31-60)

**31. Conversation list ordering ignores client-side recent-activity sorting.**
- Desktop: `Ui::Latest` (`state.rs:1410-1420`) stores `self.conversations = items` in server response order; `sidebar()` (`view.rs:2920-2980`) iterates `app.conversations` directly; no `conversationActivity` tracking exists.
- Website: `loadConversations()` (`app.js:2018-2024`) sorts conversations by `Math.max(conversationActivity.get(id)||0, b.updated_at||0)` descending before rendering.
- Fix: maintain per-conversation activity timestamps from messages/events and sort the Groups list by max(activity, updated_at) descending like the website.

**32. Opening a conversation with no name passes an empty title to the chat header.**
- Desktop: `sidebar()` (`view.rs:2950-2967`) renders `Untitled` fallback only visually but dispatches `Ui::Select(conversation.id, name)` with raw `name` (`conversation.name.unwrap_or_default()`), so the header title becomes empty when the name is absent.
- Website: `loadConversations()` (`app.js:2034`) computes `const label = c.name || 'Без названия'` and uses that label for both row and `openConversation(c.id, label, c.kind)`.
- Fix: use the same non-empty localized fallback label for both selecting the conversation and rendering the row.

**33. Conversation right-click delete uses a generic confirmation without the conversation name or group/DM-specific copy.**
- Desktop: conversation rows dispatch `Ui::Confirm(Action::DeleteConversation(id))` (`view.rs:2985-2990`); `Dialog::Confirm` (`view.rs:8875-8947`) resolves static `confirm_labels` text "Delete this conversation?..." and ok label "Delete", with no conversation name or distinction between group and DM.
- Website: `deleteConversationWithConfirm(id,label,what)` (`app.js:1992-2010`) uses modal title `label`, body "Delete group permanently?..." vs "Delete dialog permanently?...", and danger actions "Delete group"/"Delete dialog".
- Fix: add a conversation-specific confirmation dialog carrying the label and kind with website title/body/action copy and reload conversations/clear active view after success.

**34. Group invitation rows and friend request rows use plain non-interactive containers instead of `.list-item` styling.**
- Desktop: `sidebar()` (`view.rs:3228-3270` for requests, `view.rs:3285-3335` for room invites, `view.rs:3385-3440` for search results) builds `container(row_content).height(43).padding([6,9])` with no `list_item_style`, transparent border/radius14/hover background/text transitions, and no 2px vertical margin around each row.
- Website: `loadRequests()`/`loadRoomInvites()`/`searchUsers()` create `div.list-item` (`app.js:2130-2187,2191-2224`), using `.list-item{min-height:43px;gap:10px;margin:2px 0;padding:6px 9px;border:1px solid transparent;border-radius:14px;color:var(--text-muted);font-size:13px}` with hover border `--border`/background `--bg-hover`/color text and active accent border (`style.css:372-397`).
- Fix: wrap all list rows in the same `list-item` interactive style/container with 2px vertical margins, gap 10, radius 14, hover colors and proper label/actions alignment.

**35. Friend rows nest the profile-link and remove buttons inside an outer row button, so click propagation cannot match the website.**
- Desktop: `sidebar()` (`view.rs:3040-3105`) makes the entire row a `button(...).on_press(Ui::Run(Action::Dm(...)))` and embeds `label_button` (`Ui::Profile`) and `action_square` (`Ui::RemoveFriend`) inside it; nested buttons in iced can lose distinct hit handling or trigger both actions, unlike website `item.onclick` with `e.stopPropagation()` on label/remove handlers (`app.js:2080-2103`).
- Website: `<div class="list-item">` row handles DM on background, `.profile-link` calls `event.stopPropagation(); openProfile(...)`, and `.btn-decline` calls `e.stopPropagation(); removeFriend(...)` (`app.js:2089-2107`, `directory.js:18-25`).
- Fix: render friend rows as non-button containers with separate hit areas (row background area for DM, profile link button for profile, remove button for removal) so each control performs only its own action.

**36. Friend remove button typography and optical padding differ from `.actions button`.**
- Desktop: `action_square()` (`view.rs:2651-2700`) uses `text(glyph).size(15).line_height(1.0)` with Noto Sans and zero bottom padding, and `width(27).height(27).padding(0)`.
- Website: `.list-item .actions button{display:inline-flex;align-items:center;justify-content:center;line-height:1;font-family:"Helvetica Neue",Arial,sans-serif;text-align:center;width:27px;height:27px;padding:0 0 2px 0;border:1px solid rgba(255,255,255,.07);font-size:15px}` (`style.css:419-436`).
- Fix: use a Helvetica-like/optical font fallback or adjust glyph vertical alignment and add 2px bottom optical padding with matching 27×27 box and border/radius.

**37. Presence-dot DND inner white dot is drawn at the top-left rather than centered.**
- Desktop: `dot()` (`view.rs:999-1034`) stacks a 9×9 red circle and a 3×3 white circle using `stack!` with container default alignment, placing the white 3px child at the top-left corner.
- Website: `.presence-dot.dnd::after{content:'';position:absolute;width:3px;height:3px;border-radius:50%;background:white;inset:2.5px}` (`style.css:1282-1284`) centers the white dot 2.5px inside the 9px dot.
- Fix: center the 3×3 white child in the stack (container fill center align) so the DND dot renders as a centered white dot inside the red circle.

**38. Conversation/friend/profile presence dots and status colors lack the website title/aria semantics.**
- Desktop: `dot()` (`view.rs:999-1034`) returns plain containers with no tooltip/title (`Не беспокоить`/`Онлайн`/`Офлайн`), and presence helpers don't attach role/title information.
- Website: `BelkaDirectory.status()` (`directory.js:13-24`) creates `.presence-dot` with `title`, `role="img"`, `aria-label` equal to localized DND/online/offline text.
- Fix: wrap or label every presence dot with localized tooltip/accessible text for DND, online and offline states, matching the website labels.

**39. Search debounce schedules independent 300ms sleep tasks for every keystroke without cancelling earlier timers or guarding request generations.**
- Desktop: `Ui::Field(Field::Search)` (`state.rs:1282-1293`) returns `Task::perform(tokio::time::sleep(300ms), move |_| Ui::Search)` on every input; `search()` (`state.rs:4407-4428`) and `Ui::Found` (`state.rs:1450-1458`) only compare query string, so multiple timers fire overlapping requests for the latest query and stale responses for the same query can overwrite results.
- Website: `searchTimer = setTimeout(()=>searchUsers(q),300)` with `clearTimeout(searchTimer)` on each input (`app.js:4332-4338`) cancels previous timers.
- Fix: track a debounce token/generation and ignore superseded timers/responses; ensure only the latest query issues one request and stale responses are discarded.

**40. Search results show “No one found” before the request completes and keep stale results from the previous query.**
- Desktop: `sidebar()` (`view.rs:3370-3440`) renders `No one found` whenever `!app.search.trim().is_empty() && app.found.is_empty()`, and only clears `found` when the query becomes empty; there is no search-in-flight or results-query state, so the placeholder flashes immediately while debounce/network runs and old results stay visible during a new search.
- Website: `searchUsers()` (`app.js:2191-2224`) leaves the list until the response arrives, then clears `list.innerHTML=''` and shows "No one found" only for an empty response.
- Fix: track search loading/query state, clear/hold results appropriately during debounce/request, and show the empty result hint only after a successful empty response for the current query.

**41. Sending a friend request does not refresh the search results like the website.**
- Desktop: `Action::AddFriend` (`state.rs:4700-4708`) only posts `/friends/requests`; `Ui::Finished` (`state.rs:1780-1860`) refreshes directory but never re-runs `search()`, so the "+" button remains in search results and can be clicked repeatedly.
- Website: `sendFriendRequest()` (`app.js:2230-2238`) awaits `searchUsers($('#user-search').value.trim())` after a successful request to remove/update the result row.
- Fix: set a search-refresh flag after successful `AddFriend` and re-run the current search query (or update/remove the matching row) with error feedback matching the website alert.

**42. Account identity label can wrap to multiple lines and has no profile title/bio tooltip.**
- Desktop: `sidebar()` (`view.rs:3480-3515`) places `text(identity_label).size(13)` inside `.width(Length::Fill).clip(true)` without `Wrapping::None`, and the identity button has no tooltip with bio/’Open profile’ text.
- Website: `.current-user{max-width:185px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;font-size:13px;font-weight:700}` and `node.title = myProfile.bio || 'Открыть профиль'` (`style.css:283-290`, `app.js:3640-3645`).
- Fix: use single-line no-wrap/ellipsis on the account identity, apply font size 13 / bold-weight styling, and attach a tooltip with the profile bio fallback localized "Open profile".

**43. The bottom account controls box omits the website's header sizing/margins and spacing metrics.**
- Desktop: `sidebar()` (`view.rs:3520-3605`) wraps the bottom controls in `container(links).padding([10,11]).style(bordered_box(...))` inside outer padding top0/right6/bottom6/left6; no `min-height:58`, no `margin-bottom:10`, and the row/links wrap metrics differ.
- Website: `.sidebar-header{min-height:58px;margin-bottom:10px;padding:10px 11px;border:1px solid var(--border);border-radius:18px;background:var(--bg)}` plus `.account-controls{grid-column:2;margin:6px;gap:4px}` (`style.css:291-305,1176-1182`).
- Fix: match the 58px minimum height, 10px bottom separation, 10×11 padding, 6px outer margins, 4px gaps and wrap behavior for account controls.

**44. Sidebar channel “+” mini button has no tooltip/aria title and uses a custom style instead of the website `.mini` button.**
- Desktop: `sidebar()` channel head (`view.rs:2837-2866`) renders a raw button with `+` text size 12, padding `[4,9]`, background transparent, border `c.border`, and no tooltip; it is not using the shared mini-button style.
- Website: `#channel-new` is `<button class="mini" title="Создать текстовый канал">+</button>` with `.mini{padding:4px 9px;border:1px solid var(--border);background:transparent;color:var(--text-muted);font-size:12px;line-height:1.4}` and hover `background:var(--bg-hover);border-color:rgba(255,255,255,.2);color:var(--text)` (`style.css:1961-1975`, `index.html:138-140`).
- Fix: share one `.mini` style helper with rounded 12/square 0, hover colors, disabled opacity .45 and localized tooltip "Create text channel"; ensure title/aria label is present.

**45. `mini_button()` forces square corners (radius 0) while website `.mini` buttons inherit the 12px global button radius (and square 0 only in square-ui).**
- Desktop: `mini_button()` (`view.rs:470-521`) sets `radius: c.radius(0.0)` which is always 0; it is used for channel mute buttons (`view.rs:2880-2895`), console member actions, console role/channel/delete controls (`view.rs:9700-10040`).
- Website: `.mini` does not override border-radius, so `button{border-radius:12px}` applies in rounded theme and `body.square-ui button{border-radius:0!important}` in square theme (`style.css:48-52,1961-1975,2433`).
- Fix: use `c.radius` (12 in rounded themes, 0 in square) for mini buttons and match website padding/line-height/hover/danger colors.

**46. Channel names in the sidebar can wrap instead of single-line ellipsis.**
- Desktop: `sidebar()` channel rows (`view.rs:2800-2835`) render `text(channel.name.clone()).size(14)` inside a width-Fill clip container but without `Wrapping::None`; Text default word wrapping can produce two lines inside the 14px row.
- Website: `.channel-name{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}` and `.channel{...font-size:14px}` (`style.css:1920-1955`).
- Fix: render channel names with no wrapping and single-line clipping/ellipsis, preserving full name in a tooltip/title.

**47. Voice participant rows in the sidebar use 24px avatars with radius 8px and names that can wrap.**
- Desktop: `sidebar()` participant row (`view.rs:2740-2795`) builds a 24×24 container with `radius c.radius(8.0)`, background `c.bg_hover`, border 2px transparent/accent when speaking, and a profile text button inside `.width(Fill).clip(true)` without no-wrap.
- Website: `.voice-avatar{display:grid;place-items:center;width:2em;height:2em;border:2px solid transparent;border-radius:12px;background:var(--bg-hover)}` `.voice-avatar.speaking{border-color:var(--accent)}` and `.voice-person{display:flex;align-items:center;gap:6px;margin:3px 4px 3px 20px;font-size:12px}` `.voice-person-name{min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}` (`style.css:1088-1099,1172-1174`).
- Fix: use 24px avatar with radius 12px (square 0), 3px 4px 3px 20px row margins, gap 6, and single-line ellipsis on participant names.

**48. Voice participant admin-mute mini button is added for every non-self member without the website's exact label/style and can overflow row.**
- Desktop: `sidebar()` participant rows (`view.rs:2865-2892`) append `mini_button` with labels "Mute"/"Unmute" (`t.get(...)`) after indicators; the row uses width Fill and text button Fill, so with avatar + name + indicator + mini button the name/label spacing and label wording differs from website `Мут`/`Снять мут`.
- Website: `renderChannels()` (`console.js:166-170`) appends `.mini` text `'Мут'`/`'Снять мут'` for non-self when `permissions().kick`, with `.voice-person .mini{margin-left:auto}` (`style.css:1175`) and muted label localization keys.
- Fix: add localized compact mute/unmute labels matching website wording, push mini button to the right with auto margin, and keep row ellipsis from squeezing controls.

**49. Channel/voice-participant context menu for non-owners does not reliably show the permission toast on left/right click when over inner controls.**
- Desktop: `sidebar()` wraps channel button `mouse_area(...).on_right_press(Ui::ChannelContext {...})` (`view.rs:2815-2830`); inner voice participant rows are separate children in the entry column and right-click participant menu is only attached when `current_voice == Some(channel.id)`; right-click over the mini mute button/label can be intercepted by child widgets rather than bubbling to channel context.
- Website: `button.oncontextmenu` is attached directly to each channel button (`console.js:130-140`) and always prevents default/shows permission toast or delete modal; participant menus are attached to `.voice-person` rows only when in that voice view (`console.js:163-165`).
- Fix: attach context-menu handlers to dedicated hit surfaces that do not get swallowed by nested buttons, always prevent default, show localized permission toast for non-managers, and use website participant menu conditions.

**50. Server action buttons use 13px Medium text instead of inherited 15px secondary typography and lack exact 6px margin layout.**
- Desktop: `sidebar_action_secondary()` (`view.rs:2702-2722`) renders `text(label).size(13).font(Medium)` with height 40 and padding `[8,12]`; server actions wrap each in bottom padding 6.
- Website: `#server-panel .secondary{width:100%;margin-bottom:6px}` and `button.secondary{min-height:40px;border:1px solid var(--border);background:var(--surface);color:var(--text);font-weight:650}` with inherited 15px font (`style.css:155-180,266-269`).
- Fix: use inherited 15px text/weight 650-like typography and exact full-width secondary padding/hover/border/radius, with 6px bottom margins between server actions.

**51. Server panel summary is missing `.section-title` padding/typography and role count fallback is shown uppercase inconsistently.**
- Desktop: `sidebar()` summary container (`view.rs:2710-2728`) pads top10/bottom7/left9/right9 with text size 10 Medium muted, not the 17px top padding of `.section-title`; if `server.role` or `member_count` is absent it displays ` · 0 / 64` instead of a meaningful website role label.
- Website: `#server-summary` has class `section-title` (`padding:17px 9px 7px;font-size:10px;letter-spacing:1.15px;text-transform:uppercase`) and `renderServers()` sets `${roleLabels[active.role]} · ${active.member_count} / 64` (`index.html:142`, `style.css:359-366`, `app.js:1829`).
- Fix: apply exact section-title padding/tracking/weight, localize role labels for owner/admin/member/banned, and render summary from server role/member_count fields without spurious separators.

**52. Group invitations copy/row structure is missing the website placeholder/wrapping treatment and row hover state.**
- Desktop: `sidebar()` group invitations (`view.rs:3285-3335`) only adds `No group invitations` placeholder when list empty, rows are plain containers without `.list-item` hover/active styling or per-row ellipsis constraints, and accept/decline actions are `action_square` widgets without row label width rules.
- Website: `loadRoomInvites()` (`app.js:2149-2187`) uses `.list-item` rows with `.label` sentence, `.actions` ✓/✗ 27×27 buttons, refreshed lists after accept/decline, and localized templates `'{inviter} invited you to "{room}"'`; empty list is simply cleared (no placeholder text for rooms in JS).
- Fix: use list-item styling and ellipsis label for room invitations, remove non-website placeholder or match actual website DOM, and reload room invites/conversations after actions.

**53. Friend search results do not reset/refresh profile row actions when friend request state changes and use generic disabled/hover states.**
- Desktop: `sidebar()` search result row (`view.rs:3385-3440`) renders `+` `action_square` always enabled and `Action::AddFriend` has no pending state; after request success results stay stale and no error alert is shown (errors only become global status).
- Website: `searchUsers()`/`sendFriendRequest()` (`app.js:2191-2238`) rebuild result rows after request success and `BelkaUI.alert(await errorText(res), {title:'Request not sent'})` for failure; `+` button has title "Add friend".
- Fix: track per-result pending state/disable while sending, show localized error alert/status on failure, rebuild/remove row on success, and provide localized tooltip/aria title on `+`.

**54. Sidebar empty-state placeholder copy/colors/padding differ from website `.placeholder` selectors.**
- Desktop: `sidebar()` placeholders use `text(...).size(12).color(c.muted)` with varying padding `[12,10]`, `[8,10]`, `[8,9]`, `[8,10]` (`view.rs:2960,3030,3200,3250,3360`) and don't distinguish website placeholder color `#7d8091`.
- Website: `.placeholder{color:#7d8091;font-size:12px}` and JS uses `<div class="placeholder" style="padding:8px">Пока нет друзей</div>` for friends, `padding:12px` for conversations, `padding:8px` for requests/search (`style.css:771-775`, `app.js:2058,2122,2210`).
- Fix: add a shared placeholder helper using `#7d8091`/12px with website padding values per list (12px conversations, 8px friends/requests/search) and proper localized strings.

**55. Voice channel title in chat header lacks the website's 🔊, and voice-room header tools/keys are not hidden.**
- Desktop: `sidebar()` voice channel event uses `Ui::StartCall(channel.id, channel.name.clone(), false)` (`view.rs:2795-2810`); `chat()` title prints raw `channel.name` (`view.rs:3940-3968`) with no `"🔊 "` prefix, and for voice rooms header still pushes `Keys E2E`/voice-status/call button rather than hiding website `.voice-room-open` controls.
- Website: `openVoiceChannel()` (`console.js:176-180`) sets `#chat-title.textContent = \`🔊 ${channel.name}\`` and `#chat-subtitle = 'Голосовой канал'`; CSS `.voice-room-open :is(.messages,.composer,#show-keys,#room-invite){display:none}` (`style.css:1176`).
- Fix: prefix voice-channel titles with 🔊, keep subtitle "Voice channel", hide messages/composer/Keys/room-invite in voice-room view as website CSS does, and leave only voice panel/header status/quick leave per website.

**56. Sidebar friend/search/room request rows lack the website's `.label` and `.actions` flex behaviour with long names.**
- Desktop: `sidebar()` uses `container(button).width(Length::Fill).clip(true)` / plain Text in rows without consistent `min-width:0`, `overflow-wrap`/single-line rules; long friend names or invite sentences can push action buttons or clip text unpredictably.
- Website: `.list-item .label{min-width:0;overflow-wrap:anywhere}`, `.list-item .actions{margin-left:auto}`, action buttons fixed 27×27 (`style.css:410-436`).
- Fix: give labels a proper `min-width:0` flexible area with website wrapping/ellipsis rules, push actions with auto left margin, and keep action buttons fixed-size without shrinking.

**57. Account icon/bell pressed states use danger red based on notification sound while website only toggles sound muted state with no danger-pressed icon styling.**
- Desktop: `sidebar()` account row (`view.rs:3538-3569`) passes `danger_state = app.settings.notification_sound` for the bell (`account_icon_button`) and toggles `Ui::NotificationSound(!setting)`, coloring the icon red when sound is enabled.
- Website: `sounds.js:12-18` toggles `muted` local storage/sound state and updates `aria-pressed`/icon styling only per `.account-controls button[aria-pressed=true]` rules for mic/deafen; the sound button's pressed state is not used to color it red merely because notifications are enabled, and it doesn't share desktop's red danger color for enabled sounds.
- Fix: align bell button semantics/state and colors with website sounds.js (pressed/accent vs danger only for specific states), adjust tooltip/title to website localization, and keep sound-muted setting distinctly handled.

**58. Account 2FA/What's new/Badge requests/Log out links have larger padding/font layout than website `.link` controls.**
- Desktop: `link_button()` (`view.rs:2411-2439`) uses padding `[4,7]` and 12px Noto Sans; account row wraps multiple links + 30px icon buttons inside width 260 sidebar; website `button.link` has compact browser/default padding and is laid in `.account-controls` with gap4/wrap metrics.
- Website: `button.link{background:transparent;border:1px solid transparent;color:var(--text-muted);font-size:12px}` with hover red text/background (`style.css:334-342,1858-1871`), placed among account controls wrapping in grid column width 322 total.
- Fix: match website `.link` padding/font/height and wrapping distribution so 2FA/What's new/Badge requests/Log out fit/wrap like the canonical account controls without oversized click boxes.

**59. Server rail online/server-list block does not include the website 8px vertical padding around grouped server buttons.**
- Desktop: `rail()` (`view.rs:2578-2608`) wraps server buttons in a column with top/bottom 1px lines but only `.spacing(8)` and no 8px top/bottom padding around the group.
- Website: `.server-list:not(:empty){flex:none;padding:8px 0;border-block:1px solid var(--border)}` with `.server-list` column gap8 (`style.css:225-237`).
- Fix: add 8px top/bottom padding inside the server-list group container (between separator lines and first/last button) while preserving 8px gaps and 42×42 buttons.

**60. Roster panel (right side server members) is still the old editable moderation panel instead of the website's read-only compact roster.**
- Desktop: `roster()` (`view.rs:5006-5152`) renders a custom column with `Members · N online` text only (no header row/close button), shows all `app.members` including banned members, renders rows as filled generic buttons (`button_style Plain`) with `Ui::Profile`, and embeds role chips (`No role` + every role), Promote/Demote/Kick/Ban/Unban controls for moderators; visibility condition in `desktop()` (`view.rs:1861-1875`) requires an active conversation and doesn't hide in voice-room view; container uses `surface(c,c.surface,false)` so after `surface()` change it has no left border.
- Website: `directory.js:331-425` draws `#server-roster` with `<header><strong id="server-roster-title">Members · N online</strong><button id="server-roster-close" class="link">×</button></header>`, filters out `role === 'banned'`, sorts by `Number(b.online)-Number(a.online)||b.rank-a.rank`, renders rows `.server-roster-person` with presence dot + `BelkaDirectory.link(avatar display_name, active server, role_color)` only (no moderation controls), CSS `.server-roster{flex:0 0 225px;min-width:0;overflow:auto;padding:12px;border-left:1px solid var(--border);background:var(--surface)}`, `.server-roster header{...justify-content:space-between}`, `.server-roster-person{display:flex;align-items:center;gap:8px;padding:6px 0;font-size:13px;opacity:.75?}` (check current CSS lines 1286-1302), and `sync()` shows roster only when `activeServerId !== null && activeConversationKind === 'server' && voiceChannelView === null`.
- Fix: make the roster read-only: exclude banned members, add header title + close × link toggling roster, sort by online/rank, render transparent presence-dot + profile-link rows with role-colored name and 12px padding + 1px left border, remove role chips/Promote/Demote/Kick/Ban controls from roster, and replicate website visibility (hidden in voice-channel view/without server context, toggle state preserved).

## C. Server sidebar console, members, roles, channels (61-80)

**61. Switching the console to Overview leaves it stuck on “Loading…” forever.**
- Desktop: `Ui::ConsoleTab(tab)` (`state.rs:2465-2500`) sets `self.console_loading = true`, clears `console_error`, then for `ConsoleTab::Overview` performs no fetch and returns `Task::none()`; nothing clears `console_loading` for Overview, and `Dialog::ServerConsole` (`view.rs:9582-10055`) checks `if app.console_loading { pane = Loading… }`.
- Website: `drawOverview(pane, server)` (`console.js:338-378`) renders the overview form synchronously without a loading state on tab click; `select(id)` calls `draw()` directly.
- Fix: clear `console_loading` for Overview (or render it synchronously without loading wrapper), and only set loading flags for tabs whose fetch is actually in flight.

**62. A console load/action error replaces the whole pane and hides all rows instead of showing a bottom `.console-status` line.**
- Desktop: `view.rs:9612-9618` renders `if app.console_loading { loading } else if !app.console_error.is_empty() { console_status_line(error) } else { match current { rows... } }`; any `console_error` skips rendering the tab's list/footer entirely.
- Website: `drawMembers/drawRoles/drawChannelsTab` (`console.js:380-770`) keep the `<ul class="console-list">` and footer rendered and write action errors to `<p class="console-status">` below them (`style.css:2118-2135`).
- Fix: always render the tab content and place the console error/status line beneath the list/footer; only replace the pane with an error when the initial fetch itself failed.

**63. `console_error` is not cleared on subsequent successful loads or actions, so old errors persist and duplicate.**
- Desktop: `Ui::Channels`, `Ui::Roles`, `Ui::ConsoleMembers` (`state.rs:1500-1560,1780-1800`) assign results without clearing `console_error`; `view.rs:10045-10050` also appends `console_error` a second time after the match, producing duplicate error lines when `console_error` is non-empty and not loading.
- Website: each `draw*`/action rebuild replaces the previous `.console-status` text (`console.js:316-327,452-479,536-543,656-660,703-707,750-754`), and `statusLine('')` starts empty.
- Fix: clear `console_error` before/after every successful fetch or action, store errors in one status line only (remove the second append), and keep the list visible.

**64. Console Overview save-name success is not shown in the console's status line; it only fires a global toast.**
- Desktop: `Dialog::ServerConsole` Overview (`view.rs:9630-9655`) renders Save name but no status text; successful `Action::RenameServer` sets global `status = "Server name saved"` via `pending_success`, while `console_error` stays empty and the inline console status line is absent/blank.
- Website: `drawOverview()` (`console.js:338-378`) puts `<p class="console-status">` in the form and sets `status.textContent = 'Название сохранено'` after success, or the server error message on failure.
- Fix: add a dedicated console inline status line (empty until needed) and populate it with localized "Server name saved" or the request error for Overview save/delete flows.

**65. Delete-server confirmation uses the server name as its title and repeats a long wrong sentence instead of the website confirm copy.**
- Desktop: `Dialog::DeleteServerConfirm` (`view.rs:8613-8642`) renders the server name as a 16px heading and body `Delete server "{name}"? Messages and all information will be deleted from the server for all participants.`; it is opened both from Overview and Public Servers.
- Website: `console.js:352-367` calls `BelkaUI.confirm(\`Удалить «${server.name}» и его историю?\`, {danger:true, okLabel:'Удалить'})`; default confirm modal title is "Подтверждение" and body is a single sentence; Public Servers uses `Удалить сервер «${server.name}» и все его данные?` with danger action `Удалить`.
- Fix: render standard `.ui-title` "Confirmation", the website alert sentence, Cancel left and danger Delete right; use a context-appropriate message for Overview vs Public Servers.

**66. Deleting a channel from the console uses the sidebar generic copy instead of the console-specific channel-delete prompt.**
- Desktop: Console Channels delete button (`view.rs:9945-9952`) opens `Dialog::DeleteChannelConfirm` (`view.rs:8503-8540`), whose body is `Delete {kind}? Messages and all information will be deleted from the server for all participants.` and title is the channel name; the same dialog is used from sidebar right-click.
- Website: console `drawChannelsTab()` (`console.js:700-711`) calls `BelkaUI.confirm(\`Удалить канал «${channel.name}»? Переписка в нём удалится вместе с каналом.\`, {danger:true})`; sidebar right-click uses `deleteConversationWithConfirm()` with a separate text/voice-channel sentence (`console.js:131-141` / `app.js:1992-2004`).
- Fix: use a console-specific confirmation body/action copy for tab deletion and channel-specific wording/action labels for sidebar deletion, carrying the channel name and kind.

**67. Member role select has no busy/disabled state and success feedback does not include the member name.**
- Desktop: Console Members renders `select_choice(...)` (`view.rs:9740-9757`) with no pending flag; on_select immediately dispatches `Ui::Run(Action::AssignRole(...))`, and `pending_success` for `AssignRole` is generic `"Role updated"` (`state.rs:4620-4635`); errors replace the pane (see item 62).
- Website: `drawMembers()` (`console.js:421-460`) disables the select while POSTing role update, shows error in `console-status` and re-enables the select, and on success toasts `${member.display_name || member.username}: role updated` then reloads servers + members.
- Fix: track pending member-role updates, disable that select while in flight, show success toast with member name and reload members/servers, and show failure inline without replacing rows.

**68. Member Ban/Unban/Kick buttons use wrong `.mini` variant/color and state handling compared with the website moderation controls.**
- Desktop: Console Members moderation controls (`view.rs:9760-9805`) call `mini_button` with `danger: true` for Ban, normal for Kick/Unban; no pending disabled state after opening `MemberModerationConfirm`; labels use sentence-case keys (`Kick`, `Ban`, `Unban`).
- Website: `moderate(action,label,kind)` (`console.js:462-492`) renders `.mini` (no `danger` class for kick/ban/unban; only role delete uses `.mini.danger`) with labels `Выгнать`/`Блок`/`Разблокировать`, disables the button while request in flight, and on success reloads servers/members; errors go to bottom status.
- Fix: style member moderation buttons as normal `.mini` (no danger coloring for Ban), disable during request and reload members/servers on success, and report errors in the inline console status line.

**69. Console lists do not scroll internally at max-height 46vh; instead the whole modal scrolls and moves tabs/footer off-screen.**
- Desktop: Console tabs/pane (`view.rs:9860-10055`) put `clean_scrollable(list).height(Length::Shrink)` inside the pane; no container limits list height or scrolls the list separately, so long Members/Roles/Channels lists expand the entire dialog and the modal frame scrolls tabs/title/Close with the rows.
- Website: `.console-list{display:flex;flex-direction:column;gap:6px;max-height:46vh;overflow-y:auto}` inside `.console-pane{display:flex;flex-direction:column;gap:10px;min-height:120px}`; `.ui-dialog:has(.console){width:min(720px,100%)}`, keeping tabs/footer stable while the list scrolls (`style.css:1994-2061`).
- Fix: bound each console list scrollable to ~46vh with its own scroll, keep pane min-height ~120, and keep title/tabs/footer outside the scrolling list area.

**70. Role editor modal does not bound the form to a 58vh scroll region with fixed title/actions.**
- Desktop: `Dialog::RoleEditor` (`view.rs:10057-10198`) renders a single column title/form/permissions/actions inside the outer `modal_frame` scrollable; on short windows the entire dialog including title and actions scrolls/clips, and there is no `.role-form` max-height constraint.
- Website: `editRole()` (`console.js:563-661`) wraps fields in `form.role-form{display:flex;flex-direction:column;gap:10px;max-height:58vh;overflow-y:auto;padding-right:2px;}` inside the modal body with `.ui-title` and `.ui-actions` outside the scroll area (`style.css:2213-2220`), and labels/inputs are `.console-field` blocks.
- Fix: keep modal title/actions fixed and scroll only the role form region capped near 58vh; match `.console-field` label above input spacing and `.ui-input` font 14/padding 10×12 inside fields.

**71. Role editor color swatch is a preset-cycling button instead of a native arbitrary color picker synchronized with hex input.**
- Desktop: Color row (`view.rs:10112-10148`) uses a 38×30 button dispatching `Ui::RoleColorCycle`; `state.rs:2410-2425` cycles through only 7 fixed hex presets; clicking the swatch overwrites the user's typed color.
- Website: `editRole()` (`console.js:579-599`) renders `<input type="color" value="#99aab5 or role.color">`; color input updates hex text; valid `#RRGGBB` hex input updates swatch; arbitrary colors are possible and empty string remains allowed.
- Fix: open a native color chooser (or editable RGB/hex popup) from the swatch, keep it bidirectionally synced with the 7-character hex text input, preserve empty-color behavior, and never cycle arbitrary values.

**72. Role permissions box is always a fixed two-column layout even on narrow windows.**
- Desktop: Role editor permissions (`view.rs:10150-10185`) always splits fields into `left` and `right` columns in a `row!.spacing(14)`.
- Website: `.permission-box{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:8px 14px;margin:0;padding:12px;border:1px solid var(--border)}` and responsive `@media (max-width:640px){.permission-box{grid-template-columns:1fr}}` (`style.css:2164-2197,2235-2238`).
- Fix: switch to a single column when the available window/modal content width is below 640px, keeping two columns otherwise.

**73. Role rank input truncates/filter non-digits while typing, making out-of-range validation impossible and diverging from number input behavior.**
- Desktop: `Field::RoleRank` handler (`state.rs:1295-1297`) filters to digits and takes 2 chars; typing "100" silently becomes "10", negative/decimal input is dropped, and the placeholder "0–99" plus text input look like free text; `Ui::SaveRole` validates only after truncation.
- Website: `editRole()` (`console.js:601-610`) uses `<input class="ui-input" type="number" min="0" max="99" value="{role?.rank ?? 1}">` under label "Rank (higher means higher role)" so values outside 0–99 are visible for validation rather than silently rewritten.
- Fix: use a numeric input experience that preserves/rejects invalid text explicitly, shows the 0–99 constraint and default rank 1 for new roles, and shows a localized validation error instead of silent truncation.

**74. Creating a channel succeeds but leaves the form's old name and kind in state, causing stale input and accidental duplicate creation.**
- Desktop: Console Channels form (`view.rs:9955-9998`) binds `Field::ChannelName` to `app.channel_name`; `Action::CreateChannel` posts it (`state.rs:4735-4743`), `Finished` reloads channels but never clears `channel_name` or resets `channel_kind` (`state.rs:1780-1860`), so the old name stays in the input after creation.
- Website: `drawChannelsTab()` (`console.js:720-757`) rebuilds a fresh `<form class="channel-form">` with an empty `<input placeholder="Название канала">` and text kind default after every `loadChannels`/`drawChannelsTab`.
- Fix: clear `channel_name` and reset `channel_kind` to "text" after successful channel creation (and on dialog/close reopen), while keeping the error text/name on failure.

**75. Console Overview server-name field keeps stale unsaved text when returning to Overview without closing the console.**
- Desktop: `open_dialog(Dialog::ServerConsole(tab))` (`state.rs:3108-3122`) sets `self.name = server.name` only when the dialog is first opened with `Overview`; `Ui::ConsoleTab` (`state.rs:2465-2500`) does not refresh `self.name`, so switching Members→Overview shows previously typed/unsaved text rather than the active server's current name.
- Website: `drawOverview(pane, server)` (`console.js:338-343`) reads `input.value = activeServer()?.name ?? server.name` every time Overview is drawn, so the current server list value is always shown.
- Fix: reset `self.name` from the current server object whenever Overview is selected/opened (and after rename success), not only on dialog open.

**76. Role deletion confirmation uses generic text and does not include the role name.**
- Desktop: Console Roles delete button dispatches `Ui::Confirm(Action::DeleteRole(server.id, role.id))` (`view.rs:9913-9918`); `confirm_labels` (`view.rs:7280-7300`) renders "Delete this role? Members with this role will stay on the server without it." with ok label "Delete", without the role name.
- Website: `drawRoles()` (`console.js:527-534`) calls `BelkaUI.confirm(\`Удалить роль «${role.name}»? Люди с этой ролью останутся на сервере без неё.\`, {danger:true})` with default danger ok label.
- Fix: add a role-specific confirmation dialog carrying the role name and using localized website body/title/actions; reload roles and show errors in console status.

**77. Channel kind option labels and type tags use noun keys “Text”/“Voice” instead of website adjectives and tag copy.**
- Desktop: Console Channels form builds `Choice::new(t.get("Text"), "text")` / `t.get("Voice")` (`view.rs:9980-9995`), and channel rows pass `t.get(if voice {"Voice"} else {"Text"})` to `console_member_tag` (`view.rs:9935-9945`); existing translations are nouns ("Текст"/"Голос") rather than "Текстовый"/"Голосовой".
- Website: channel create select options and `.member-tag` use `Текстовый`/`Голосовой` (the localized adjectives; `console.js:682-688,733-737`), plus channel-row icon `#`/`🔈`.
- Fix: add localized adjective keys for channel kinds and use them in the select, tags and delete confirm copy, keeping noun labels only where the website uses channel count nouns.

**78. Console Members/Roles/Channels show non-website empty-state placeholder lines when lists are empty.**
- Desktop: Console tabs push `console_status_line("No members yet")`, `"No roles yet"`, `"No channels yet"` into the list when empty (`view.rs:9800-9810,9930-9940,9960-9970`).
- Website: `drawMembers`, `drawRoles`, `drawChannelsTab` simply leave `<ul class="console-list">` empty when there are no items (`console.js:497-556,660-757`); no placeholder text is inserted inside console lists.
- Fix: remove these non-website placeholder lines from console lists (keep only true loading/error status lines and the website footer/hints).

**79. Console error state is rendered twice when both error branch and trailing status append fire.**
- Desktop: In `Dialog::ServerConsole` (`view.rs:9610-10055`) the pane starts with `if app.console_loading ... else if !app.console_error.is_empty() { pane = pane.push(error) } else { match ... }`; after that logic an unconditional `if !app.console_error.is_empty() && !app.console_loading { pane = pane.push(error); }` appends the same error text a second time.
- Website: `statusLine(...)` creates exactly one `<p class="console-status">` per tab (`console.js:316-327`) and replaces its text; errors are never duplicated.
- Fix: keep a single status/error element per console pane (prefer bottom of pane) and remove the duplicate append.

**80. Console status line lacks a dedicated reserved/clean structure and mixes loading/error/action states.**
- Desktop: `console_status_line()` (`view.rs:7224-7231`) is used for loading placeholder, empty placeholders and error replacement, each with different insertion points; there is no separate bottom status node that persists with rows (compare item 62/63).
- Website: `statusLine(text)` (`console.js:317-327`) creates `<p class="console-status">` (`margin:0;min-height:1em;color:var(--danger);font-size:12px`, hidden when empty via `:empty{display:none}`) and `draw*` appends it after list/footer; fetch errors replace the whole pane content with the error message (`console.js:316-327`).
- Fix: implement a dedicated bottom console status node styled like `.console-status`, used for action results/errors, with loading/error pane replacement only for initial fetch failures and empty text hidden cleanly.

## D. Chat header, messages, reactions, attachments, voice messages, composer (81-130)

**81. “Load previous messages” is rendered whenever any messages exist instead of only when older history is actually available.**
- Desktop: `chat()` (`view.rs:4030-4048`) checks only `if !app.messages.is_empty()` and renders the older-messages button; there is no `has_older_messages`/weekly-history state, so the button appears for non-weekly/complete conversations too.
- Website: `loadMessages()` sets `hasOlderMessages` from `rtcConfig.weeklyHistory`/history response and `#older-messages` is shown only when `weeklyHistory && hasOlderMessages` (`app.js:2482-2483,2538-2540`, `index.html:272`); CSS hides it during voice room (`style.css:1197`).
- Fix: track whether older history exists (including `x-belka-weekly-history` header), show the control only when available and not loading, hide when no older pages exist, and disable/show busy during fetch.

**82. Message loading ignores `x-belka-history-floor` and `x-belka-weekly-history` response headers.**
- Desktop: `load_chat()` (`state.rs:4230-4287`) uses `api.get::<Vec<Message>>`, which discards response headers; it never filters messages below `historyFloor`, never populates older-history availability, and only clears messages on the separate `HistoryReset` websocket event (`state.rs:5525-5537`).
- Website: `loadMessages()` (`app.js:2448-2500`) reads `x-belka-history-floor` and `x-belka-weekly-history`, updates `historyFloor`, deletes `olderMessages` below floor, filters fetched messages `id >= floor`, shows `#history-reset` notice when floor advances, and updates `hasOlderMessages/loadedEarlier` for the Older button.
- Fix: use a raw response/header-capable API request for message loading, parse both headers, filter/reconcile messages against the floor, update older-history state, clear stale cached older pages, and show the history notice when the floor advances.

**83. Loading older messages does not preserve the user's scroll anchor when earlier messages are prepended.**
- Desktop: `Ui::More` (`state.rs:1470-1474`) calls `load_chat(id, true)`; `Ui::Loaded` older path (`state.rs:1498-1520`) inserts older messages and returns `Task::none()`, with no scroll offset compensation or requirement to keep the currently visible message anchored.
- Website: `loadMessages()` (`app.js:2510-2523`) measures the first visible `[data-id]` message's offset before prepending older browser messages and restores scroll position relative to that anchor; snap-to-bottom only happens on initial load.
- Fix: before prepending older messages record the first visible message/id and offset (or content-height delta) and restore scrollable offset after prepend with the iced scrollable controller/scroll_to operation.

**84. Messages-loading dots are static and the loading block replaces the message area instead of overlaying at 45% with animation.**
- Desktop: `chat()` loading branch (`view.rs:4098-4122`) renders three containers with fixed alpha `.45/.7/1.0` and text inside a fill-center container, replacing the scrollable messages area; there is no animated dot state.
- Website: `#messages-loading` is absolutely positioned at `left:0;right:0;top:45%;transform:translateY(-50%)` with `.loading-dot` animated by `belka-dot 1.15s` and delays `.18s/.36s`; it toggles `.hidden` while `#messages` remains in DOM (`index.html:273-276`, `style.css:1204-1238`).
- Fix: add time-driven dot scale/opacity animation (tick/subscription), position the loading overlay around 45% height over the messages container, keep messages present beneath, and toggle visibility via loading state.

**85. Reply-jump highlight is ignored for other users' messages and uses a background fill instead of the website outline flash.**
- Desktop: `bubble()` highlight only affects `mine` bubble background (`view.rs:4756-4765`); non-own messages never show a visual highlight, and own messages change fill to accent22% instead of an outline. `Ui::Jump` sets `highlight`/`highlight_since` (`state.rs:2000-2020`).
- Website: `scrollToMessage()` adds `.message-flash` to the target message for 1500ms, styled `outline:2px solid var(--accent);outline-offset:2px;border-radius:12px` regardless of owner (`app.js:2285-2294`, `style.css:809`).
- Fix: apply a visible flash outline/state to all message rows (own and other) for ~1.5s after jump, not only an own-message background change.

**86. Reply-jump scrolling estimates a relative offset from message index instead of scrolling the exact target message.**
- Desktop: `Ui::Jump` (`state.rs:1990-2015`) finds message index and computes `(index + 0.5)/len * 1.08` as a relative scrollable offset, ignoring variable message heights and current virtualized/viewport layout; it never guarantees the target is centered.
- Website: `scrollToMessage()` (`app.js:2285-2294`) queries `.message[data-id="${id}"]` and calls `target.scrollIntoView({behavior:'smooth',block:'center'})`, or shows toast "Message is not loaded — load older" if absent.
- Fix: scroll directly to the target message widget (scrollable `scroll_to` with absolute y if available, or track per-message layout position) so the exact message is centered, falling back to the localized not-loaded notice only when absent.

**87. Reply quotes inside messages expand to the full maximum message width even for short messages.**
- Desktop: `reply_quote()` (`view.rs:4618-4660`) returns a `.width(Length::Fill)` button inside the inner column (`view.rs:4995-5008`) whose container is `.width(Length::Fill).max_width(max_message)`; the quote row then always spans max_message, and the message block stretches with it.
- Website: `.message-reply` is a block inside `.message` (whose width is content-driven up to `max-width:min(76%,720px)`), with `margin:0 0 5px;padding:4px 8px;border-left:2px solid var(--accent);...white-space:nowrap;overflow:hidden;text-overflow:ellipsis` (`style.css:797-808`); it hugs the message content width rather than forcing max width.
- Fix: size the quote to the message's content/available width (no full-row Fill forcing max width), keep left 2px accent border, padding 4×8, bottom 5, 88% font, single-line ellipsis, hover bg/text.

**88. Timestamp `width(Length::Fill)` inside bubble content stretches timestamped bubbles to the maximum allowed width.**
- Desktop: `bubble()` (`view.rs:4815-4830`) appends a timestamp child `container(text(timestamp).size(10)...).width(Length::Fill).align_x(Alignment::End)` inside the shrink `bubble_content` column; in iced the Fill child resolves to the available max width, expanding the bubble card to full `max_message - 42` for every timestamped message.
- Website: `.message .bubble{display:flex;flex-wrap:wrap;...}` is content-sized; `.message-time{flex:0 0 100%;width:100%;margin:8px 0 0;text-align:right;...}` only spans the bubble that itself hugs its text up to the message max-width (`style.css:748-767,2442`).
- Fix: keep the bubble container content-sized (max-width bound only), and place the timestamp in a full-row flex-like child without causing the outer bubble to expand beyond its natural content width.

**89. The message row/container always fills the maximum message width, giving the context-menu hit area and layout full-row span.**
- Desktop: `bubble()` wraps the row in `container(inner).width(Length::Fill).max_width(max_message)` and outer `container(...).width(Length::Fill).align_x(...)` (`view.rs:4990-5010`), and attaches `mouse_area(...).on_right_press(...)` to the whole full-width inner container; empty space far from the avatar/bubble is clickable and rows occupy full max width.
- Website: `.message{max-width:min(76%,720px)}` with content-driven width, own `.message.own{align-self:flex-end}`, and contextmenu listener is attached to the `.message` element sized to its content; `.message-row` only contains avatar+msg-body.
- Fix: make the message widget content-sized up to max-width (shrink-to-fit), attach the context-menu/hit area only to the message content block, and keep alignment via parent flex start/end.

**90. Voice message loading shows the playing (pause) state and “Playing…” immediately while bytes are still being fetched.**
- Desktop: `voice_clip()` (`state.rs:5073-5094`) sets `self.playing = Some(id)` before the async byte fetch completes; `voice_card()` (`view.rs:4662-4746`) renders glyph "⏸" and status "Playing…" whenever `app.playing == Some(voice.id)`, with no disabled/loading state.
- Website: `appendVoiceCards()` (`app.js:2835-2875`) disables the play button, keeps text "▶", and sets status `"Loading…"` until the blob resolves and audio plays; only on `audio.onplay` changes text to "⏸" and on `onpause` back to "▶".
- Fix: add separate voice-loading state (`voice_loading: Option<i64>` or enum Playing/Loading), keep glyph "▶" + disabled/dimmed button and localized "Loading…" status during fetch, switch to "⏸" only when playback starts, and re-enable on failure.

**91. Voice playback errors show raw backend error strings plus an extra Retry button instead of the website localized status/play behavior.**
- Desktop: `voice_errors` stores raw API error strings (`state.rs:2210-2225, 4890-4915`); `voice_card()` (`view.rs:4698-4735`) renders `text(error.clone())` and an `invite_bubble_button("Retry", Ui::PlayVoice(id))` as an additional control.
- Website: `appendVoiceCards()` (`app.js:2858-2870`) sets status to localized "Could not load voice"/"Voice unavailable" on timeout/failure, keeps the original play `▶` button enabled/clickable for retry, and never adds a separate Retry button or raw network error string.
- Fix: map playback failures to localized website error states, keep one play button `▶` re-enabled for retry, remove the separate Retry button/raw error display, and preserve loading/played states.

**92. Replaying your own voice message can trigger autoplay of the next remote voice message, unlike the website.**
- Desktop: `Ui::VoicePlayed` (`state.rs:2235-2252`) inserts `id` into `voice_played` and, when `settings.autoplay` is true, calls `next_unplayed_voice(id)` regardless of whether the finished message was own; `next_unplayed_voice` (`state.rs:5056-5072`) looks for the next unplayed remote voice.
- Website: `appendVoiceCards()` own `audio.onended` (`app.js:2815-2822`) sets status "Прослушано" and returns without calling `playNextVoiceAfter`; autoplay next is triggered only in the non-own `audio.onended` branch after `playNextVoiceAfter(currentId)`.
- Fix: only call `next_unplayed_voice`/autoplay after finishing a non-own voice message; own replay should stop at status "Listened" and restore play glyph.

**93. Invite card Join button is not disabled while the join request is running.**
- Desktop: Invite card (`view.rs:4905-4935`) always renders `action(app, "Join", Ui::Run(Action::JoinCode(code.clone())), Primary)` with no pending state; clicking repeatedly posts join multiple times; state has no per-code join pending flag.
- Website: `appendInviteCards()` (`app.js:2898-2905`) sets `join.disabled = true` before `await joinServer(code, true)` and re-enables after it finishes (button disabled during request).
- Fix: track join-in-progress per invite code (or globally), disable the button and ignore repeat clicks while joining, and restore on completion/error.

**94. Reaction chips are never disabled while their reaction POST is pending; `reaction_pending` state is unused by the view.**
- Desktop: `reaction_chip()` (`view.rs:4577-4616`) always has `.on_press(event)`; state stores `self.reaction_pending = Some(message_id)` in `action()` (`state.rs:4565-4570`) but clears it in `Finished` without view ever checking it, so rapid clicks send concurrent POSTs.
- Website: `renderMessageReactions()` (`app.js:2729-2744`) sets `chip.disabled = true` before the POST and re-enables in `finally`, preventing concurrent reaction mutations from the same chip.
- Fix: pass disabled/pending state into `reaction_chip` (or per-message reaction pending) and disable all reaction chips for the message while a reaction request is in flight; restore after completion/error.

**95. Reaction picker cells are fixed-height rectangular buttons and lack the website square aspect ratio and hover transform.**
- Desktop: `Dialog::ReactionPicker` (`view.rs:9229-9297`) builds each cell with `.width(Length::Fill).height(62).padding(8)`, radius16, `mix(surface,accent,.20)` hover; no square aspect ratio and no translate/scale lift.
- Website: `.ui-actions .ui-button.reaction{display:grid;place-items:center;aspect-ratio:1;min-height:56px;padding:8px;border-radius:16px;background:var(--surface);border-color:var(--border);font-size:27px;line-height:1;transition:transform .14s ease,border-color .14s ease,background .14s ease,box-shadow .14s ease}` and `:hover{transform:translateY(-2px) scale(1.04);border-color:var(--accent);background:color-mix(in srgb,var(--accent) 20%,var(--surface))}` (`style.css:1624-1665`).
- Fix: make reaction cells equal square grid cells (4 equal columns/gap 12, aspect ratio 1, min-height 56), implement hover lift/scale or equivalent translation/visual, border accent and accent20% surface background; keep dialog width 340/overflow hidden.

**96. Message context-menu modal body/title typography and spacing differ from the website modal.**
- Desktop: `Dialog::MessageActions` (`view.rs:9166-9228`) renders `text(t.get("Message")).size(16).font(Weight::Bold)` followed by `.size(13)` body with column spacing10; buttons are in a wrapping row with spacing14 but no `.ui-body` bottom margin system.
- Website: `messageContextMenu()` (`app.js:2636-2648`) uses `BelkaUI.modal({title: BelkaI18n.t('Сообщение'), body: escapeHtml(m.text), actions})`; `.ui-title` is 16px with margin-bottom14, `.ui-body` margin-bottom14 with body 15px inherited (`style.css:1593,1612-1623,2466`).
- Fix: use standard modal title 16 + margin-bottom14 and 15px body text with 14px body bottom spacing and `.ui-actions` right-aligned gap14 margin-top22 for the action buttons.

**97. When no conversation is selected, the header omits the website's persistent tools (voice status, call button when active, quick leave, keys), instead of only hiding conversation-specific actions.**
- Desktop: `chat()` (`view.rs:3920-4015`) builds all `tools` inside `if let Some((id,_)) = active { ... }`; with `active == None` only the empty header column is rendered.
- Website: `#chat-header .chat-tools` always exists; `renderVoiceUi()` always updates `#voice-status`, `renderCallUi()` shows `#call-button` when `callState !== 'idle'`, `#voice-quick-leave` shows when in voice/channel view differs/call idle, while `#show-keys`/`#room-invite` hide via their own `id === null`/kind checks (`index.html:182-206`, `app.js:707-737,1022-1072,2338-2355`).
- Fix: keep header tools rendered for all views, conditionally hiding only conversation-specific controls (Members, Block, room invite, Keys when `active` is None) while preserving voice-status, call button/active-call controls and quick-leave per website state.

**98. The header call button renders a second “Leave voice” control while inside an active voice-channel room.**
- Desktop: `header_call_button()` (`view.rs:3677-3781`) receives any `app.call`; when `call.phase==Active && !call.direct` it returns label "Leave voice"/event `Ui::Hangup`, and `chat()` adds this button whenever `app.call.is_some() || is_dm || is_group` (`view.rs:3965-3980`). In an active voice channel header this duplicates the toolbar's leave button.
- Website: `renderCallUi()` (`app.js:707-737`) hides `#call-button` for voice channels because `inDirectMessage = ['dm','group'].includes(activeConversationKind) || callState !== 'idle'` is false (voice channel keeps `callState` idle), leaving voice leave to `#voice-leave` in the voice toolbar; CSS also hides call button when `.video-panel.voice-dm:not(.hidden)` (`style.css:1162`).
- Fix: hide the header call button in active voice-channel rooms (non-direct channel calls); show call button only for DM/group/direct-call states matching website conditions, and keep only the toolbar leave control in voice channels.

**99. Empty conversation message placeholder is centered in the full area instead of using the website left-aligned `.placeholder` inside `.messages` padding.**
- Desktop: `chat()` empty branch (`view.rs:4123-4135`) returns a fill container `.center_x(Length::Fill).center_y(Length::Fill)` with text size12 color `#7d8091`, losing the messages container padding/left alignment.
- Website: `renderMessages([])` sets `<div class="placeholder">Сообщений пока нет — напишите первым!</div>` inside `#messages`, which is `display:flex;flex-direction:column;align-items:flex-start;padding:24px clamp(16px,4vw,56px)`; `.placeholder{color:#7d8091;font-size:12px}` (`app.js:2992-2995`, `style.css:707-720,771-775`).
- Fix: render the no-messages placeholder as a normal child inside the scrollable messages column with responsive padding, left alignment and body `.placeholder` styling (no full-area centering).

**100. Composer text input omits the website's explicit 46px minimum height.**
- Desktop: `chat()` composer text input (`view.rs:4295-4320`) uses `.size(13).padding([12,15])` only; with 13px text/1.5 line-height the total height is ~43.5px instead of 46px and differs from adjacent 48px buttons/vertical alignment.
- Website: `.composer input{flex:1;min-width:0;min-height:46px;padding:12px 15px;font-size:13px}` (`style.css:842-849`).
- Fix: enforce a 46px minimum height on the composer text input (via container/height or explicit sizing) while keeping padding 12×15 and font 13px so it aligns with the 48×48 buttons.

**101. Send button/Enter remain enabled while a message send is already in flight.**
- Desktop: `App.sending` is set true in `send()` (`state.rs:4348-4405`) and cleared in `Ui::SentDraft`, but it is private and not exposed to `view()`; `chat()` allowed calculation (`view.rs:4215-4225`) checks only `!muted && !recording && !uploading && count>0 && count<=limit`, so repeated clicks/Enter can call `send()` concurrently and send duplicate drafts.
- Website: `updateComposer()` (`app.js:3034-3055`) disables `#btn-send` when `sending.has(activeConversationId)`, and `sendMessage()` clears `#message-input`/marks sending while awaiting the encrypted send; `#btn-attach`/`#btn-voice` also disable while sending.
- Fix: expose current-conversation sending state to the view, include `!sending` in send/attach/voice enabled conditions and Enter-submit gating, and clear it on success/error.

**102. Attach and voice-message buttons are not disabled during in-flight sending.**
- Desktop: `composer_icon` events (`view.rs:4322-4348`) gate attach only on `!app.uploading`, voice on `can_record_voice() && !recording && !app.uploading`; neither checks `App.sending`, so users can start uploads/recordings while a text send is pending.
- Website: `updateComposer()` (`app.js:3034-3055`) disables attach and voice buttons whenever `sending.has(activeConversationId)` (in addition to muted/activeConversationId checks), and `#btn-voice` is only visible for DM non-muted conversations.
- Fix: pass sending state into composer button gating and disable attach/voice (and their keyboard activation) while a send is pending for the active conversation, restoring when it finishes.

**103. File uploads show only a static “Uploading…” status and never report upload progress percentages like the website.**
- Desktop: `upload()` (`state.rs:5026-5044`) sets `message_status = "Uploading…"` and awaits `belka_api::upload_file(path)` as one future; `Ui::Uploaded` (`state.rs:2070-2100`) clears/replaces status on completion; no progress channel/callback exists.
- Website: `#file-input` change handler (`app.js:3365-3378`) calls `BelkaFiles.upload(file, (text) => { status.textContent = text; })` and writes progress/status text into `#message-status` until completion.
- Fix: surface upload progress/stage updates from the uploader into `message_status` inline (e.g. bytes/% or stage text where API allows), clear on success, and show failure inline in the same status region.

**104. The inline `message-status` pipeline is almost entirely missing; most message/voice/media/TOTP statuses go to global toast or errors instead.**
- Desktop: `message_status` is only set for upload (`state.rs:5030, 2078`); load/older errors, send errors, delete/voice revoke errors, voice mute warnings, camera/screen errors, TOTP success all set global `self.status` or raw voice error maps, and `chat()` only renders the `message_status` text (`view.rs:4180-4200`).
- Website: `#message-status` is used for load/older errors (`app.js:2486,2542`), voice mute warnings (`:677`), camera errors (`:1514`), TOTP success (`:1738`), send/delete/voice errors (`:3101,3140`), upload progress/errors (`:3370`), cleared on conversation change/send; `#screen-share-status` handles screen errors.
- Fix: add explicit inline status channels to state (message-status, screen-share-status, settings-status, admin-status, media-status) and route each event to its website location with appropriate lifetimes, leaving global toast only for website toast events.

**105. File/invite cards shrink to their content inside the message body instead of stretching to the message-body width expected by website flex stretch.**
- Desktop: In `bubble()` (`view.rs:4884-4945`) file-card and invite-card containers are pushed directly into `body = column![]` with no `.width(Length::Fill)`; the column's default shrink width keeps them only as wide as their text/actions, not filling the `.msg-body` width like block children.
- Website: `.msg-body{display:flex;flex-direction:column;max-width:100%}` has default `align-items:stretch`; `.file-card` and `.invite-card` are block-level flex/column containers that stretch across the message body width (`style.css:2437-2442,2259-2296`).
- Fix: stretch file/invite/voice cards to the message-body width rules (with padding/max-width constraints) matching website card layout, while keeping padding/margins/borders exact.

**106. Opening file-card links (and other external content links) goes through an extra desktop confirmation modal instead of direct website link activation.**
- Desktop: File card actions (`view.rs:4860-4890`) and invite/artist/donation/workshop links dispatch `Ui::Link(url)`; `Ui::Link` handler (`state.rs:2140-2145`) always pushes `Dialog::Confirm(Action::OpenLink(url))` and `Action::OpenLink` (`state.rs:4884-4890`) opens the browser only after confirming.
- Website: `appendFileCards()` (`app.js:2917-2958`) uses `<a href target="_blank" rel="noopener noreferrer">Open/Download</a>` anchors directly; donation `window.open(url,'_blank','noopener,noreferrer')` (`app.js:4041-4048`), artist link is `<a target="_blank" rel="noopener noreferrer nofollow">`, Workshop APK link downloads directly.
- Fix: open already-external http(s) links directly in the system browser with no interstitial confirmation (keep URL safety validation via `external_link`), or restrict confirmation only to non-website native circumstances.

**107. DM Block button label doesn't reflect the blocked state and clicking it on an already-blocked user silently unblocks without confirmation.**
- Desktop: Header Block button (`view.rs:3935-3952`) always uses label `t.get("Block")`; clicking dispatches `Ui::BlockDm(peer)` (`state.rs:2130-2140`), which loads profile and if `blocked_by_me` directly runs `Action::BlockUser(peer,false)` without confirmation, and label remains "Block"; no disabled state while request in flight.
- Website: `syncDmBlockButton()` (`app.js:2360-2405`) loads peer profile to set label to localized "Unblock"/"Block", only asks confirm when about to block, disables the button during API call, updates label/profile state after success, and toasts blocked/unblocked messages; button stays hidden until synced for DM conversations.
- Fix: store peer blocked state per DM conversation, show localized Block/Unblock label, require confirm only for block, disable during request, reload profile/list state after switch, and keep button visibility synced like website.

**108. Reply-banner cancel glyph size/style and reply label typography differ from website `.invite-button`.**
- Desktop: `reply_cancel()` (`view.rs:575-602`) uses a 16px `×` with `.height(36).padding([7,10])`, styled via base `button_style Plain`; reply label in chat() (`view.rs:4267-4275`) uses `.size(13).color(c.muted)` with `Wrapping::None`; recording reply bar inner row has padding 8×12.
- Website: `#reply-cancel.invite-button` inherits `.invite-button{min-height:36px;padding:7px 10px;border:1px solid var(--border);background:var(--surface);color:var(--text);font-size:11px;font-weight:700}` (glyph size 11px); `.reply-banner{...padding:8px 12px;border-left:3px solid var(--accent);border-radius:8px;background:var(--surface);color:var(--muted)}` with label span flex1 ellipsis (`style.css:785-796,1120-1128`).
- Fix: use an invite-button-sized cancel with the website 11px glyph/weight and exact padding/border/hover/radius, and match reply label font-size/color (inherited banner text color/size) and ellipsis behavior.

**109. Recording-bar pulse dot relies on the 1-second Tick and is effectively frozen instead of continuously pulsing.**
- Desktop: `chat()` recording branch (`view.rs:4230-4255`) computes pulse alpha from `started.elapsed().as_millis() % 1000` at render time, but app state only ticks/rebuilds every 1s (`state.rs:1223-1262`), so alpha samples nearly the same phase each second and the dot appears static.
- Website: `.rec-dot{width:10px;height:10px;border-radius:50%;background:var(--danger);animation:voice-dot 1s infinite alternate}` animates opacity continuously via CSS (`style.css:2365`, keyframes `style.css` voice-dot).
- Fix: drive recording-bar pulse with a faster/sub-second tick or time-based animation subscription while recording, alternating opacity/phase smoothly (or use an animated visual primitive) and stop when recording ends.

**110. After automatic 30s voice recording stop, the recording bar stays visible until upload/send finishes.**
- Desktop: Recording timeout in `voice_note::record` (`crates/media/src/voice_note.rs:61-75`) breaks `keep=true` at `MAX_FRAMES`; `record_voice()` only clears `recording_since` in `Ui::FinishRecording` (`state.rs:2195-2202`) or `Ui::VoiceSent` (`state.rs:2204-2211`); until `VoiceSent` returns after network send, the UI still shows `recording_since` with timer at `0:30` and active Cancel/Send controls.
- Website: `startVoiceRecord()` tick (`app.js:3414-3424`) calls `finishVoiceRecord(true)` at 30s; `finishVoiceRecord()` immediately sets `voiceRecState=null`, hides `#voice-rec`, re-enables `#btn-voice`, then sends the blob asynchronously (`app.js:3430-3460`).
- Fix: clear `recording_since` as soon as the recorder stops (both 30s auto-stop and send/cancel), hide recording bar and re-enable voice button immediately while the encoded note sends, keeping upload/sending status in message-status.

**111. Voice-card status text and play glyph lack the website loading/played/error state machine and accessible titles.**
- Desktop: `voice_card()` (`view.rs:4662-4746`) chooses glyph from `app.voice_played`/`app.playing` only and renders status "Listened"/"Playing…"; no "Loading…" state, no per-message loading/error differentiation, and the play button has a single tooltip "Play voice message" regardless of own vs other/listened/disabled state.
- Website: `appendVoiceCards()` (`app.js:2789-2879`) uses title `Прослушать (можно повторять)` for own and `Прослушать (сообщение удалится после прослушивания)` for others, `aria-label="Прослушать голосовое сообщение"`, status "Загрузка…", "Прослушано", error states, disabled check `✓` for listened other messages and `.voice-played{opacity:.65}` on card.
- Fix: implement full voice state (Idle/Loading/Playing/Listened/Error with own/other semantics), website tooltips/titles, disabled check glyph for listened others, card opacity/color for played-other, and localized status copy.

**112. File-card/invite-card labels and actions lose website block/flex wrapping behavior in narrow message width.**
- Desktop: File card actions row (`view.rs:4878-4890`) uses `.spacing(8)` without `.wrap()`; invite card content row has `.wrap()` (`view.rs:4920-4942`), but file card inner columns/rows lack `min_width(0)`/wrap constraints so long file names/actions can overflow the card or clip instead of wrapping.
- Website: `.file-card{display:flex;flex-direction:column;gap:6px;...}` `.file-card-name{font-weight:600;word-break:break-all}` `.file-card-actions{display:flex;flex-wrap:wrap;gap:8px}` and `.invite-card{display:flex;flex-wrap:wrap;gap:10px;...}` (`style.css:2259-2296`).
- Fix: make file actions wrap, allow file names/URLs to break anywhere, give cards full available width with min-width 0 behavior, and match invite-card flex-wrap/gap/alignment.

**113. Message-body author profile link hover uses color mix instead of website underline and lacks role-color validation fallback behavior parity.**
- Desktop: Author button (`view.rs:4781-4808`) uses `text(author_name).size(11).line_height(1.4).color(name_color)` with hover `mix(name_color, Color::WHITE, 0.2)`; no underline styling and `name_color` falls back to `c.muted` if role color invalid.
- Website: `.msg-body > .profile-link{font-size:11px;font-weight:400;color:var(--text-muted);padding:0;background:none;border:0;line-height:1.4}` `.profile-link:hover{text-decoration:underline}`; server-validated `m.role_color` is passed as inline color only when valid hex (`directory.js:18-25`, `style.css:1263-1273,2441`).
- Fix: use the website profile-link typography/padding/transparent styles and underline-on-hover behavior (or closest iced text decoration/underline implementation), with role-color validation via `hex_color`.

**114. Message author avatar lacks the website color/hover neutrality because it is rendered as a bordered box with text color but no consistent 1px border/radius mapping across stacked/empty avatar states.**
- Desktop: `bubble()` avatar (`view.rs:4960-4985`) renders a static `container(text(avatar_emoji).size(13).line_height(1.0).color(c.text))` width/height32 radius `c.radius(11.0)`; when `avatar_emoji` is empty it still draws an empty bordered box (matches empty span box), but grouped state uses `Space::new(32.0,32.0)` whereas website grouped avatar keeps layout space hidden via visibility (`style.css:2438`), and no vertical alignment/size/color role token audit.
- Website: `.message-avatar{display:inline-flex;align-items:center;justify-content:center;align-self:center;flex:0 0 auto;width:32px;height:32px;border-radius:11px;background:var(--surface);border:1px solid var(--border);font-size:13px}` `.message.grouped .message-avatar{visibility:hidden}` and square-ui radius0 (`style.css:2435-2444`).
- Fix: keep exact 32×32 centered box with 11px radius (square 0), surface/border tokens, and preserve invisible grouped avatar space; ensure empty/emoji/column widths align like website flex row.

**115. Reaction picker preview box uses static `max_height(64).clip(true)` without website line-height/overflow behavior and grid container spacing differs.**
- Desktop: Reaction preview (`view.rs:9235-9265`) uses `.size(12).line_height(1.45).padding([9,11]).max_height(64).clip(true)` and title/body stack spacing0 with grid padding top18; action cells fixed height62 (item 95).
- Website: `.reaction-preview{overflow:hidden;max-height:64px;padding:9px 11px;border:1px solid var(--border);border-radius:11px;background:var(--surface);color:var(--text-muted);font-size:12px;line-height:1.45;overflow-wrap:anywhere}`; `.ui-reaction-dialog .ui-title{margin-bottom:14px}`, `.ui-body{min-width:0}`, `.ui-actions{margin-top:18px;gap:12px}` (`style.css:1645-1666`).
- Fix: match preview padding/overflow/word wrapping and title margin-bottom14, dialog body min-width0, grid top margin18/gap12; remove clipping that hides overflow without ellipsis/scroll behavior? Match `.reaction-preview` overflow hidden/line metrics.

**116. Reaction picker cells all share the same static hover color and no per-emoji `--reaction-color`/button semantics; keyboard/aria labels are missing.**
- Desktop: Reaction picker buttons (`view.rs:9267-9293`) are raw emoji text buttons with no tooltip/aria label, fixed hover fill accent20% surface; website reaction picker buttons are `.ui-button.reaction` with action labels from emoji values and no per-emoji color (in-call reactions differ), and they support keyboard focus/Enter in modal stack.
- Website: `messageContextMenu()` (`app.js:2695-2712`) maps available emojis to `.ui-actions .ui-button.reaction` labels; modal focuses first `.ui-button.primary` or `.ui-button`, Escape/outside closes (`ui.js:117-146`), CSS hover transforms (`style.css:1624-1645`).
- Fix: provide accessible button labels/tooltips for emojis, focus management, Escape/outside handling, and website hover/focus visuals (do not add per-emoji colors for message reaction picker).

**117. Voice message cards do not show a duration format matching website `fmtVoiceDur` for 0/>=60 edge cases and waveform bounds.**
- Desktop: `format_duration(seconds)` (`view.rs:938-940`) always formats `m:ss` (e.g. `0:05`), and `voice_waveform()` (`view.rs:4559-4576`) uses formula `6 + ((voice_id*(index+7)*13)%16)` with widths/heights; for duration zero/rounded/capped states there is no website clamp formatting check.
- Website: `fmtVoiceDur(sec)` (`app.js` near voice helpers) formats seconds as `m:ss` with bounds; waveform builds 14 bars height `6 + ((info.id*(i+7)*13)%16)` and width3/radius2/color muted from `style.css:2366-2376`.
- Fix: ensure duration formatting/clamping matches website helper exactly (including zero/truncation), keep 14 bars with same formula/color/gap, and verify bar alignment/radius/space matches CSS.

**118. The chat message list hides scrollbars completely instead of the website's thin themed scrollbar.**
- Desktop: `clean_scrollable()` (`view.rs:49-54`) sets `Scrollbar::new().width(0.0).scroller_width(0.0)` for every scrollable, used for `#messages`, sidebar lists, profile, modal body and more.
- Website: `.messages{scrollbar-color:var(--border) transparent;scrollbar-width:thin}`, `.sidebar-content{scrollbar-color:var(--border) transparent;scrollbar-width:thin}`, `.server-rail` also thin; only selector-specific elements hide/scrollbar as defined (`style.css:200-237,707-718`).
- Fix: keep hidden scrollbars only where website explicitly hides them (if any), and implement a thin themed scrollbar (track transparent, thumb border color) for messages/sidebar/rail/roster/scroll regions matching website.

**119. Chat scroll container does not keep the view pinned to bottom behavior exactly on new messages when user is scrolled up.**
- Desktop: `server_event` Message handler (`state.rs:5320-5365`) always calls `scrollable::snap_to(message_scroll(), End)` when a message arrives in the open conversation, regardless of whether user was at bottom; `Ui::Loaded` initial also snaps to END.
- Website: `appendLiveMessage()` / loadMessages (`app.js:2510-2525,2566-2586`) checks `box.scrollHeight - box.clientHeight - box.scrollTop < 50` before auto-scrolling; if user is reading older messages, it preserves anchor/position and does not force them to bottom.
- Fix: track whether the message viewport is near bottom (using scrollable viewport/content metrics), auto-scroll only when near bottom or on initial load, and otherwise preserve the current anchor when prepending/appending.

**120. Reply banner is inserted inside the same bottom column as composer but its border/background/margin geometry differs from website and cancel button lacks invite-button styling.**
- Desktop: `chat()` reply banner (`view.rs:4258-4292`) wraps row in outer container padding top0/right16/bottom6/left16, inner container padding 8×12 with `bordered_box(c, c.surface, c.surface, 8.0)`, left accent container width3, label width Fill clipped with `Wrapping::None` (no ellipsis), cancel `reply_cancel`; no `reply-banner` hover/typography tokens from website.
- Website: `.reply-banner{display:flex;align-items:center;gap:10px;margin:0 16px 6px;padding:8px 12px;border-left:3px solid var(--accent);border-radius:8px;background:var(--surface);color:var(--muted)}` with `span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap;flex:1}`; `#reply-cancel` invite-button (`style.css:785-796,1120-1128`).
- Fix: match exact banner CSS semantics (3px accent left edge, radius8, bg surface, margins 0 16 6, padding8×12, gap10), label flex1 ellipsis/no-wrap, and invite-button cancel with 11px glyph/weight/padding/hover.

**121. Recording-bar layout places its separator line below the bar instead of above it and uses a different surrounding order than website.**
- Desktop: `chat()` recording block (`view.rs:4224-4262`) builds `column![container(row).padding([10,26])..., border_px(c,false)]`, appending a bottom border after the recording bar; then pre_composer pushes reply banner then bottom composer pushes its own `border_px` + composer. Website `#voice-rec` has `border-top:1px solid var(--border)` above the recording bar and sits directly before reply-banner/composer inside the chat main, not with a bottom divider.
- Website: `.voice-rec{display:flex;align-items:center;gap:10px;padding:10px 26px;border-top:1px solid var(--border);background:var(--surface);font-size:13px}` (`style.css:2364`, `index.html:285-303`).
- Fix: put the 1px border above the recording bar (top border), keep bar padding10×26/gap10/surface background/font13, and render it as sibling above reply-banner/composer without an extra bottom border.

**122. Voice recording bar time label and buttons lack website typography/color hierarchy and cancel/send button styles.**
- Desktop: Recording row (`view.rs:4235-4260`) uses dot container, `text(format!("{} / 0:30", ...)).size(13)` default line-height1.5, invite_bubble_button Cancel (11px, invite style) and a custom primary `button(text(t.get("Send")).size(13).font(Medium)).height(40).padding([8,12])`; no explicit `role=status`/record status semantics.
- Website: `#voice-rec` uses `font-size:13px`, `.rec-dot` 10px danger circle, `#voice-rec-cancel.invite-button`, `#voice-rec-send.primary` (`button.primary` min-height40 font-weight650 inherits size 13 via parent? CSS `.voice-rec` font-size13; button inherits font, min-height40, padding? default). Markup includes `role="status"` (`index.html:285-290`, `style.css:2364-2365`).
- Fix: match exact row typography/status semantics and button styles (invite-button Cancel, primary `.primary` Send) with local-time format and disabled/hidden states while recording.

**123. File card buttons are implemented as buttons with hover border only and no link/target semantics, and `Open` is always hidden/shown by a rough extension heuristic.**
- Desktop: `PREVIEW_EXT` and `is_gofile` in `state.rs:35-78` decide previewability with a fixed extension list/GoFile host; `file_link_button()` (`view.rs:4538-4557`) renders `<button>` with border/hover accent for Open/Download and dispatches `Ui::Link`; no website `BelkaFiles.card` unknown-host filtering parity audit; link rel/target semantics aren't represented natively.
- Website: `BelkaFiles.card` (`files.js`/app.js file cards) decides previewable vs download and unknown hosts produce no file card; anchors include `target="_blank" rel="noopener noreferrer"` (`app.js:2917-2958`).
- Fix: align file-card detection/previewability/name-size parsing with the website `BelkaFiles` implementation (including marker/localized formats and unknown hosts), and render Open/Download as link-styled controls with identical hover/padding/radius/font/behavior (no extra confirm modal).

**124. The chat title header `eyebrow`/`chat-heading` spacing and subtitle clearing during message loading differ from website.**
- Desktop: `chat()` header (`view.rs:3940-4015`) always renders `Messages` eyebrow with bottom padding3, title container, and subtitle with top padding3; during `app.loading` it still shows the normal subtitle ("End-to-end encryption"/group members) rather than clearing it, and header column spacing0/padding13×26.
- Website: `.chat-heading{flex:1;min-width:0}`, `.eyebrow{margin-bottom:3px}`, `.chat-header h1{letter-spacing:-.25px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}`, `#chat-subtitle{margin-top:3px;color:#86868c;font-size:11px}`; `setMessagesLoading(true)` clears `#chat-subtitle` while loading and restores it via `renderChatSubtitle()` when done (`app.js:2425-2439`, `style.css:462-500`).
- Fix: clear/hide subtitle (or show blank) during initial message loading exactly like website, restore on completion, and match heading spacing/tracking/ellipsis.

**125. Chat header `Messages` eyebrow/label uses `.to_uppercase()` on a key but website uses a dedicated `eyebrow` markup with exact localized copy; check capitalization differences for non-Latin languages.**
- Desktop: `eyebrow(t.get("Messages").to_uppercase())` (`view.rs:3941`) forces Unicode uppercase on Russian/Chinese/Hindi strings; website `.eyebrow` uses CSS `text-transform`/pre-uppercased Russian text ("СООБЩЕНИЯ") and `BelkaI18n.t` for translation.
- Website: `index.html:183` contains `<span class="eyebrow">СООБЩЕНИЯ</span>` and localization strings are applied elsewhere; CSS styles `.eyebrow` (no forced uppercase rule on chat eyebrow except source text).
- Fix: use a dedicated localized uppercase eyebrow string from `text.rs` rather than `to_uppercase()` at render time so each language matches website casing and avoids changing Chinese/Hindi text.

**126. Header call button does not implement website disabled/calling logic for no websocket connection.**
- Desktop: `header_call_button()` (`view.rs:3677-3781`) only sets `event = app.connected.then_some(Ui::StartCall(...))` in idle no-call state; when call state outgoing/active it always provides `Some(Ui::Hangup)`/incoming None; it does not explicitly disable call button for incoming status (`call.phase Incoming` event None yes) or show calling class state? It sets `calling` true for any non-idle call phase including incoming and uses red colors; website `renderCallUi()` computes `calling = callState !== 'idle'` and disables button when `!inDirectMessage || (!['outgoing','active'].includes(callState) && (!ws || readyState!==OPEN)) || callState==='incoming'`.
- Website: `renderCallUi()` (`app.js:707-737`) toggles `button.classList.toggle('calling', callState !== 'idle')`, sets `aria-label` to current label, sets `disabled` based on connection/incoming, and updates label text to Cancel call/End call/Incoming call/Join call/Return to call/Call.
- Fix: wire header call button disabled/calling/aria-label states exactly to website connection/call state, hide/show via inDirectMessage rules, and use localized dynamic labels/tooltips.

**127. Header `call-status` temporary notice handling reuses global `app.status` and call_notice; it is not cleared/rendered independently from other statuses.**
- Desktop: `call_status_text()` (`view.rs:3635-3650`) checks `app.call_notice` (set in state with `Instant`) and returns text if <3s; other statuses set `/clear` global `status`, and temporary call notices also set global status in `set_call_notice()` (`state.rs:3396-3400`); `tick()` clears `call_notice` after 3s (`state.rs:6527-6533`).
- Website: `renderCallUi()` uses `#call-status` with `dataset.temporary` and its own `callStatusTimer` (`app.js:725-760`); `showTemporaryCallStatus()` only affects `#call-status` and restores via `renderCallUi()` after 3s, separate from toasts/other statuses.
- Fix: keep call-status text/temporary timer strictly in header state separate from toast/status, don't set global toast for temporary call notices, and restore prior call label/status after timer like website.

**128. Chat group subtitle only updates from message-load members snapshot and can be overwritten by unrelated state changes.**
- Desktop: `chat()` computes group subtitle from `app.members` (`view.rs:3900-3918`); `app.members` is only set when `Ui::Loaded` with `!older` (`state.rs:1498-1510`) and `clear_chat()` clears it; opening conversation before initial load, switching/reloading members, or member list fetch failure leaves subtitle "End-to-end encryption" instead of group members; member updates require chat reload.
- Website: `openConversation()` (`app.js:2313-2320`) fetches `/conversations/${id}/members` independently per group conversation, stores `groupMembers`/`groupMembersFor`, keeps it separate from message history loading/voice exit/reopen (`renderChatSubtitle()` `app.js:2255-2271`), and updates subtitle only when response matches active conversation.
- Fix: load group members independently with generation/id guards (not tied to message load), cache per conversation, keep subtitle rendering separate from message loading/older fetch, and clear/retain according to website active conversation rules.

**129. `Dialog::MessageActions` reply action label/author/text handling uses raw decoded body including JSON markers for replies/voice/invite cards rather than displayed text semantics.**
- Desktop: `Ui::ReplyFromMessage` (`state.rs:2220-2240`) stores `reply { id, author: item.wire.sender.username, text: item.body.chars().take(240) }`; for reply messages `item.body` is unwrapped text but for voice messages body is JSON marker and for invite/file messages contains full URL/text; website uses `m.text` raw decrypted text (same JSON for voice?) but author uses `m.username` from sender vs display name; check `replyingTo={id:m.id, author:m.username, text:m.text.slice(0,240)}` (`app.js:2650-2665`); our reply label key uses `t.reply_label` maybe formats differently.
- Website: `replyLabel` templates (`app.js:2651-2663`) are `Replying to {author}: {text}`/RU `Ответ {author}: {text}`/ZH/HI matching; author is sender username, text slice UTF-16 code units; reply preview `#reply-label` uses that template, message reply quote format `↪ {author}: {text}`.
- Fix: use sender username exactly like website for reply author, match template strings/fallback localization in `text.rs`, and ensure reply quote text rendering uses the same truncated preview semantics.

**130. Browser-side message-status clear on conversation change/send is incomplete; desktop message_status can leak between conversations/after sends.**
- Desktop: `message_status` is cleared in `clear_chat()` (`state.rs:4198-4218`) on `select()`/clear, and on upload success (`state.rs:2075`), but `Ui::Send`/`send()` (`state.rs:4348-4405`) does not clear stale `message_status`, `Ui::VoiceSent`/`SentDraft` errors don't manage it, and `Ui::Uploaded` only clears on Some text/None path (`state.rs:2070-2090`) leaving error status after switching/reopening if same chat? `select` clears via clear_chat yes, but within same conversation after successful send stale error/upload text may remain until next upload.
- Website: `sendMessage()` clears `$('#message-status').textContent = ''` at start (`app.js:3088`), voice record completion/upload handlers set/clear status, `openConversation` clears `#message-status` when conversation changes (`app.js:2332`), and errors are written to the same status.
- Fix: clear `message_status` at start of send/upload/record/delete operations as website does and manage per-conversation status lifecycle consistently, never leaving stale inline error text after a successful action.

## E. Calls, voice panel, tiles, focus/zoom, reactions, toolbar, PTT, capture/media (131-170)

**131. Screen-share audio is never enabled because `controls.screen_audio` is never set by any capture flow.**
- Desktop: A scan of `crates/app/src/state.rs` finds `controls.screen_audio` only in the unused `Ui::ToggleScreenAudio` handler (`state.rs:2538-2543`); `capture()`/`spawn_capture()`/`relay()` never store it true, and the media loop gate `if !self.controls.screen_audio.load(...) { continue; }` (`crates/media/src/lib.rs:858-860`) plus monitor start `if enabled` (`lib.rs:668-679`) therefore always sees false.
- Website: `captureDisplay()` (`app.js:1452-1479`) requests `getDisplayMedia` with `audio: !input, systemAudio:'include', windowAudio:'system'` and loopback device when configured, adds the audio track to the stream (`:1423-1436`), and `setVisualTrack`/peer tracks send screen audio during screen sharing (`app.js:1404,1430-1450`).
- Fix: set the screen-audio control true while Screen capture is active (and false on stop/leave), start/stop the loopback monitor stream in the relay/audio worker when Screen is active and `settings.screen_audio` is configured, and forward/mute screen audio per website visibility rules.

**132. Changing the screen-audio source only prints a deferred message but a running Relay keeps the stale `screen_audio_device`, so the next screen share does not use it.**
- Desktop: `Field::ScreenAudio` (`state.rs:1298-1308`) only saves the value and sets `media_status`; `relay()` (`state.rs:6200-6230`) snapshots `screen_audio_device: self.settings.screen_audio.clone()` into the `Relay` struct once when started; the relay loop never reads updated settings, so a later screen share during the same relay uses the old device.
- Website: `mediaSettings.screenAudio` is read at `captureDisplay()` time each screen-share start (`const input = mediaSettings.screenAudio; app.js:1454-1478,3507-3510`) and the chosen loopback device is added to that display stream immediately for the next share without reconnecting the call.
- Fix: pass the screen-audio device selection dynamically to the loopback capture for each screen-share start (watch/channel/atomic selection read at start), not a startup snapshot, so the deferred setting takes effect on the next share while keeping current call audio untouched.

**133. Opening a camera or screen capture blocks the UI/update thread synchronously for up to 10 seconds.**
- Desktop: `spawn_capture()` (`state.rs:6277-6309`) calls `video::start_monitor(..., tx, ended)` synchronously inside the state update; `video::start_monitor` (`crates/media/src/video.rs:105-143`) blocks on `ready_rx.recv_timeout(Duration::from_secs(10))`; `Field::Camera`/`replace_capture`/`Ui::Capture` all call this from `update()` before returning a Task.
- Website: `toggleVisual()` (`app.js:1478-1519`) is `async`, shows `mediaBusy` disabled state, awaits `getUserMedia`/`getDisplayMedia` without freezing the page, and only then enables the visual track.
- Fix: move capture open/negotiation into an async task/worker with a readiness result message (`CaptureStarted`/`CaptureFailed`), keep UI responsive with a pending state, and use a short timeout/cancellation guard instead of blocking the update thread.

**134. Screen capture signals “ready” before the monitor/recorder actually starts, and later failures are silently lost while the capture handle remains marked active.**
- Desktop: `video::screen()` (`crates/media/src/video.rs:215-250`) sends `ready.send(Ok(()))` as its first action before `xcap::Monitor::all()`/`monitor.video_recorder()`/`capture.start()`; if those fail, `start_monitor` tries to send `Err` on the already-consumed ready channel (fails) and returns without calling `ended(source)`; `spawn_capture` has already inserted the handle and `broadcast_media_state()` sent `screen:true`.
- Website: `toggleVisual('screen')` (`app.js:1478-1519`) awaits `getDisplayMedia` and only then calls `setVisualTrack`, while `captureDisplay()` (`:1452-1479`) validates `video.readyState` and throws an error to callers on failure; errors clear busy state and show message.
- Fix: send the readiness result only after monitor lookup, recorder creation and `capture.start()` succeed (and after first camera open for camera), propagate failures through one error path that removes any capture state, broadcasts false, and reports the localized error.

**135. When camera/screen capture ends unexpectedly, the last own video frame remains visible for up to 3 seconds until `Ui::ExpireVideo`.**
- Desktop: `Ui::CaptureEnded` (`state.rs:2877-2898`) removes only `call.captures[source]` and broadcasts media state; it never removes `call.video[(own, source.wire_kind())]` or `call.zoom` keys, so `voice_tile`/`call()` keep rendering the stale handle until `Ui::ExpireVideo` retains frames younger than 3 seconds (`state.rs:2899-2918`).
- Website: `setVisualTrack(kind, null)` (`app.js:1423-1436`) immediately stops old tracks, removes/clears the local video element/source and rerenders tiles without a frame (`voice-ui.js:284-354`), so own camera/screen tile falls back to avatar/absent tile immediately.
- Fix: on capture end/stop remove the own `call.video` entry for that wire kind immediately (and prune related zoom/focus state), broadcast media state, and rerender tiles; keep 3s expiry only for stale remote frames if needed.

**136. Capture-ended status messages are raw English string literals not routed through `text.rs`.**
- Desktop: `Ui::CaptureEnded` sets `self.status = match source { Camera => "Camera capture ended or permission was denied", Screen => "Screen sharing ended or permission was denied" }.into();` (`state.rs:2890-2893`) directly, bypassing `self.language.get(...)`; also the displayed copy is generic rather than the website's error path.
- Website: visual capture failures route through caught errors into localized `message-status`/`screen-share-status` text (`app.js:1512-1515`) and successful user-initiated stop calls `setVisualTrack(kind,null)` without showing an error at all.
- Fix: distinguish explicit toggle-off (no error message) from unexpected capture end, localize resulting error copy through `text.rs` for RU/EN/ZH/HI, and place it in the appropriate inline status (message-status/screen-share-status).

**137. Camera “Default” selection opens device index 0 rather than the backend/system default device.**
- Desktop: `Field::Camera` stores `self.settings.camera.parse::<u32>().unwrap_or(u32::MAX)` (`state.rs:1309-1318`), and `video::camera()` (`crates/media/src/video.rs:147-166`) maps `u32::MAX` explicitly to `CameraIndex::Index(0)`; an empty Default setting therefore always picks the first enumerated device, which may not be the system default or may fail if camera 0 is unavailable.
- Website: `toggleVisual('camera')` passes `deviceId: mediaSettings.camera ? { exact: mediaSettings.camera } : undefined` (`app.js:1492-1499`), letting `getUserMedia` choose the browser/system default when no camera is selected; selected values use stable deviceIds from `enumerateDevices`.
- Fix: represent Default as `None`/explicit default flag, ask the native backend for the system default device (or backend default API, falling back only when unsupported), use stable device identifiers when enumerated, and reflect failure with a localized error.

**138. Camera/screen toolbar buttons remain enabled and report “Video is not ready yet” when relay/video sender is not initialized, instead of disabled/available state matching website conditions.**
- Desktop: Toolbar always builds `toolbar_button(..., Some(Ui::Capture(Source::Camera)), camera_on)` and screen `Some(Ui::Capture/OpenDialog)` (`view.rs:5985-6015`), regardless of `call.video_tx`/relay readiness; `spawn_capture()` (`state.rs:6287-6290`) checks `video_tx` and sets `status = "Video is not ready yet"` toast if absent instead of disabling the control or queuing.
- Website: `renderVoiceUi()` (`app.js:1043-1052`) shows camera/screen controls only when in voice and `getUserMedia`/`getDisplayMedia` is available, disables them only while `mediaBusy.has(kind)`, and `toggleVisual()` independently requests media streams not gated on audio stream readiness (`app.js:1492-1505`).
- Fix: decouple video capture transport/forwarding from audio-relay readiness or expose an explicit pending state, disable buttons only for actual unavailability/busy, and queue/attach captured frames once transport is ready instead of emitting a toast on a button that looked enabled.

**139. Toolbar microphone button appears pressed/danger-red whenever push-to-talk is enabled and Space is not held.**
- Desktop: `call()` computes `let blocked = app.controls.microphone_blocked(); let mic_pressed = blocked || deafened;` (`view.rs:5970-5985`); `Controls::microphone_blocked()` (`crates/media/src/lib.rs:35-45`) includes `push_to_talk && !ptt_held`, so with PTT enabled the mic button is rendered with `pressed=true` (red `#48232e`), though it is not actually muted.
- Website: `renderVoiceUi()` (`app.js:1026-1037`) sets `muteButton.setAttribute('aria-pressed', String(micMuted || deafened || adminMuted))`, where `micMuted` is the persistent mic mute state only; PTT is represented solely by `#voice-ptt`'s `in-voice`/`aria-pressed` state (`app.js:1392-1393`).
- Fix: compute toolbar mic pressed state from persistent mute/deafen/admin-muted controls only, not PTT gate; render PTT separately with its own pressed state when held, and keep mic button disabled when deafened/admin-muted as website does.

**140. Space-bar push-to-talk state does not check whether a text field/edit widget is focused.**
- Desktop: Subscription `event::listen_with` (`state.rs:1223-1262`) emits `Ui::Ptt(true)` for ignored Space key presses and `Ui::Ptt(false)` on release; `Ui::Ptt` handler (`state.rs:1340-1352`) allows PTT whenever `settings.push_to_talk && call active && dialogs empty && show_profile none && panel Chat && connected`, with no focused-input/edit/dialog target check. If the composer/search/settings text widget does not consume Space as handled, typing a space triggers PTT/mic gate.
- Website: keydown handler (`app.js:3538-3550`) ignores Space when `event.target.closest('input, textarea, select, button, [contenteditable], dialog')` unless target is exactly `#voice-ptt`; it also checks `localVoiceStream` and uses `preventDefault` only when handling PTT.
- Fix: track focused text-input/editor state (or use a custom message that reports targeting the PTT widget) and ignore global Space PTT while any input/textarea/select/button/contenteditable/modal is focused, except the dedicated hold-to-talk control.

**141. Toolbar PTT hold gesture has no pointer capture/lost-release handling and window blur does not clear PTT.**
- Desktop: PTT toolbar control uses `mouse_area(container).on_press(Ui::Ptt(true)).on_release(Ui::Ptt(false))` (`view.rs:6000-6015`); if the pointer drags outside/release is lost while held, no `on_release` message may arrive, leaving `ptt_held=true`. `Ui::Focus(false)` handler (`state.rs:2040-2050`) only updates `window_focused` and does not clear `ptt_held`; leaving call/dialog open may also keep it until `stop_call`.
- Website: `#voice-ptt` uses pointerdown with pointer capture, `setPointerCapture`, and `lostpointercapture`/`pointerup` clear handlers; window blur/visibilitychange hidden clears PTT; call/join/leave/controls reset `pttHeld=false` (`app.js:3526-3550,1039-1046`).
- Fix: implement press-and-hold pointer capture semantics (release on pointer leave/cancel/lost capture), clear PTT on window blur/visibility hidden/call change/modal open/leaving call, and keep a safety timeout/reset path.

**142. Voice toolbar/focus-close controls only render when `panel_hovered`; the keyboard focus-visible reveal state (`panel_focus`) is never set, so keyboard users cannot reveal controls.**
- Desktop: `Call` has `panel_focus: bool` initialized false (`state.rs:342-352,6845-6865`), production code only sets `panel_hovered` via `Ui::CallPanelHover` (`state.rs:2400-2405`); `call()` computes `toolbar_visible = call.panel_hovered || call.panel_focus` (`view.rs:6060-6070`) and omits toolbar/close widgets entirely when false (`view.rs:6065-6160`).
- Website: `@media(hover:hover){.voice-toolbar,.voice-focus-close{opacity:0;pointer-events:none;transition:opacity .16s ease}.video-panel:hover :is(.voice-toolbar,.voice-focus-close),.video-panel:has(:focus-visible) :is(.voice-toolbar,.voice-focus-close){opacity:1;pointer-events:auto}}` (`style.css:1163-1169`) keeps controls in DOM, reveals on keyboard focus-visible, and fades.
- Fix: remove or correctly maintain the dead `panel_focus` flag by tracking keyboard focus-visible inside panel (or a focus-enter key path), keep toolbar/close mounted with opacity-like reveal/pointer enable behavior, and ensure keyboard Tab/arrow focus can reach and keep controls visible.

**143. Voice toolbar reveal removes widgets from the hit tree on hover changes instead of preserving layout/pointer-events semantics.**
- Desktop: `call()` conditionally pushes `toolbar_layer`/`close_layer` only when `toolbar_visible` (`view.rs:6060-6160`), so moving the pointer out hides widgets by dropping them from the stack; moving over the panel triggers a full re-layout/rerender that inserts controls under the cursor, and tooltips/stack sizing change.
- Website: toolbar/focus-close always exist with only `opacity` and `pointer-events` toggled by CSS (`style.css:1123-1169`); layout stack size doesn't change and hover transition is CSS-based.
- Fix: keep toolbar/close elements mounted in the stack with a controlled visible/enabled state (dim/hidden rendering or opacity-style compositing + `on_press_maybe(None)` when hidden) so layout/hit geometry is stable while matching fade/reveal.

**144. Focus-stage close grid button is positioned at the top-right of the entire call panel/tile strip instead of inside the focus stage box.**
- Desktop: `close_layer` (`view.rs:6107-6155`) is pushed as a full-panel stack layer with `.align_x(End).align_y(Start).padding(top8,right8)`; in stage layouts the stage box is on the left and tiles strip is on the right, so the close button overlays the top-right of the strip rather than the stage.
- Website: `#voice-focus .voice-focus-close{position:absolute;right:8px;top:8px}` inside `.voice-focus` (`style.css:1100-1111`), i.e. the close grid icon sits at top-right of the large focused media box, not over the side tiles column.
- Fix: render the close button as an overlay child of the stage/focus box container so its 8px/8px coordinates are relative to the stage media area.

**145. In focused-stage layout the side tile strip is top-aligned with bottom padding instead of website column semantics with short lists pushed toward the bottom.**
- Desktop: `tiles_layer` stage branch (`view.rs:5770-5860`) places `tiles.wrap()` in `clean_scrollable(...padding(bottom44))` inside a `column` width `strip_width`; there is no column flex direction or bottom auto spacer, so one/few tiles sit at the top with a 44px empty bottom area? Actually container padding bottom44 reserves bottom but tiles top; website `.voice-focused .voice-tiles{flex:0 0 min(25%,165px);flex-direction:column;flex-wrap:nowrap;align-items:stretch;justify-content:flex-start}` with `::before{content:'';margin-top:auto}` pushes short list toward bottom (`style.css:1112-1122`).
- Website: focused `.voice-tiles` is a vertical column of width min(25%,165px), tile width100% stacked with gap12, `::before` margin-top auto aligns short lists to the lower right, and tile strip scrolls vertically inside remaining panel height.
- Fix: render focused strip as a true vertical column of full-width tiles with gap12; add flexible top spacer so a short list sits toward bottom when desired, remove arbitrary bottom44 padding, and keep vertical scrolling.

**146. Remote camera/screen tiles appear only after decoded frames arrive; there is no remote `visible`/media-track state or awaiting-frame placeholder.**
- Desktop: `call()` defines `camera_on`/`screen_on` (`view.rs:5574-5598`) from `call.captures` (own) or `call.video.contains_key(&(id,kind))` (decoded Relay `Notice::Video` entries `state.rs:6449-6485`), so a peer's enabled camera/screen is invisible until the first JPEG is sent/decoded; no tile with `.awaiting-frame`/waiting placeholder exists before that.
- Website: `BelkaVoice.render()` (`voice-ui.js:284-354`) uses `cameraOn(id)`/`screenOn(id)` from `visualTracks` for own and `peerConnections.get(id)?.visible.camera/screen` updated by media signals (`app.js:1401-1450`), creates tiles immediately with `.voice-tile-video`/`.voice-tile-screen`, hides video with `.awaiting-frame` until loadeddata/playing, and shows avatar/waiting label.
- Fix: track remote media visibility state from peer media signals/relay presence, create camera/screen tiles as soon as declared, render awaiting-frame placeholder/avatar state until first decoded frame, and clear visibility on media-off/leave.

**147. Incoming `VoiceSignal` handler ignores `media` and `screen_watch` signals from peers; only `rtc` signals are forwarded.**
- Desktop: `Update::Event(Event::VoiceSignal(signal))` (`state.rs:5567-5585`) checks only `signal.signal.get("rtc").is_some()` and sends it to the WebRTC input; signals with `type:"media"` (`{camera,screen}`) and `type:"screen_watch"` (`{enabled}`) are dropped, and there is no remote media visibility or screen-watch state.
- Website: WebRTC/media signaling (`app.js:1398-1450`, `voice-media.js`/`webrtc.js`) handles remote `media` flags to show/hide camera/screen tracks/tiles and `screen_watch` to mark which peer watches your screen, updating peer track send/receive state and rerendering voice UI.
- Fix: parse and handle incoming `media` and `screen_watch` signals in state, update per-peer visible/watch state, and drive tile visibility/track publication and screen-watch reporting accordingly (while preserving RTC forwarding for rtc signals).

**148. Camera stage with no decoded frame shows only the participant avatar, while website camera focus uses the video element + “Waiting for image…” affordance until loadeddata.**
- Desktop: `call()` camera stage branch (`view.rs:5705-5755`) if handle is `None` renders a centered avatar box; it never displays a localized waiting label/placeholder for camera focus (only screen stage shows `Waiting for image…`).
- Website: `BelkaVoice.render()` (`voice-ui.js:330-355`) always creates the focus `<video>` plus `<span class="voice-screen-wait">Ждём изображение…</span>` for any stage; `bindTrack()` keeps `.awaiting-frame` (opacity 0) and `voice-screen-wait` visible until `loadeddata`/`playing` receives a real frame; for camera stage the waiting label is shown over the empty video area.
- Fix: show a consistent website-style waiting label over the focus stage when no frame is available for both camera and screen focus, hide it when a valid frame arrives, and render avatar fallback only as a secondary background if website does.

**149. Camera zoom overlay closes on any click anywhere in the window, leaves other tiles visible at its margins, and lacks an explicit expand-control affordance.**
- Desktop: `zoomed_camera_overlay()` (`view.rs:6187-6300`) returns a full-window `mouse_area(overlay).on_press(Ui::ZoomCamera(user))` containing the 94%-ish padded tile; any click on the surrounding transparent area closes zoom, underlying tiles remain rendered behind the margins (not hidden), and camera tiles themselves only get an invisible hover background overlay with no visible expand button/icon or labelled control (`voice_tile` `view.rs:5450-5460`).
- Website: `.voice-tile.zoomed{position:fixed;inset:3vh 3vw;width:94vw;height:94vh;z-index:120;background:#000}` with `.voice-tiles:has(.voice-tile.zoomed) .voice-tile:not(.zoomed){display:none}` hides other tiles; `.voice-camera-expand` is an inset-0 button toggling zoom with hover rgba(255,255,255,.08), aria labels Expand/Collapse camera, and no outside-click-anywhere close (`style.css:984-993,2408-2411,2550-2554`, `voice-ui.js:200-250`).
- Fix: hide other tiles while zoomed, make overlay geometry match fixed 94vw/94vh black frame, stop closing on arbitrary outside clicks (only expand/collapse gesture/Escape if website supports), and add an explicit hover expand/collapse control with localized aria/title on camera tiles.

**150. `show_camera_grid` is never reset when camera tracks disappear, so camera stage auto-focus stops working after all cameras turn off and on again.**
- Desktop: `call()` computes `show_camera_grid = call.show_camera_grid && !cameras.is_empty()` locally (`view.rs:5578-5585`) and uses it for `automatic_camera`, but when `cameras` becomes empty no state update sets `call.show_camera_grid=false`; `Ui::StageCloseCamera` sets true (`state.rs:2425-2430`) and nothing clears it until a new Call is created, so future remote camera enables won't auto-open stage.
- Website: `BelkaVoice.render()` (`voice-ui.js:305-310`) does `if (!cameras.length) showCameraGrid = false;` every render, resetting the preference when all cameras are gone so a newly enabled camera auto-focuses again.
- Fix: clear `show_camera_grid` when the camera list becomes empty (in tick/render-state message or whenever camera captures/frames drop) so later camera activation restores automatic stage behavior.

**151. Toolbar hangup tooltip/label text differs from website's dynamic voice-leave wording.**
- Desktop: Toolbar leave button (`view.rs:6030-6055`) chooses labels `"Leave group call"` when `call.group && call.direct`, `"End call"` when direct, else `"Leave voice"`; for an active voice channel it displays the generic "Leave voice" text/tooltip.
- Website: `renderVoiceUi()` (`app.js:1022-1035`) sets dynamic label `callState === 'active' ? (groupCall ? 'Покинуть групповой звонок' : 'Завершить звонок') : 'Выйти из голосового канала'` on `#voice-leave` aria-label/title; localized English equivalents are "Leave group call"/"End call"/"Leave voice channel".
- Fix: use the dedicated localized "Leave voice channel" key/copy for non-direct channel calls (and proper aria/title/tooltip), keeping group/direct labels aligned with website state derivation.

**152. Right-clicking your own camera tile triggers an extra device-cycling SwitchCamera action that does not exist on the website.**
- Desktop: `voice_tile()` attaches `.on_right_press(Ui::SwitchCamera)` for own camera tile (`view.rs:5505-5512`); `Ui::SwitchCamera` calls `switch_camera()` (`state.rs:6344-6371`) which increments camera index through `camera_devices.len()`/default wraps and replaces capture/settings silently.
- Website: `tile()` (`voice-ui.js:224-250`) clears `tile.oncontextmenu` for own tiles (`!screen && member.user_id !== myId ... ? participantMenu : null`), and camera device switching is only via the Media Settings camera select (`app.js:3503-3506`); there is no right-click own-camera switch gesture or toolbar switch button.
- Fix: remove the own-camera right-click switch action (and any unused switch control) so device changes happen only through the camera selector/MediaSettings with the website's replace stream behavior.

**153. Participant menu admin mute action is rendered as red Danger button and uses different labels than the website's neutral modal actions.**
- Desktop: `Dialog::ParticipantMenu` (`view.rs:9298-9377`) renders Close + local mute as `ButtonKind::Plain` and admin mute as `ButtonKind::Danger` (red danger surface/text) with labels `"Mute microphone"`/`"Unmute microphone"`; local labels `"Mute for me"`/`"Unmute for me"`; body/title/actions spacing mostly website-like.
- Website: `participantMenu()` (`voice-ui.js:38-71`) builds actions `[{label:'Закрыть',value:null},{label:muted?'Вернуть звук для меня':'Выключить звук для меня',value:'local'}]` and conditionally pushes `{label: member.admin_muted ? 'Снять мут в канале' : 'Выключить микрофон в канале', value:'admin'}` — all default neutral `.ui-button` kind (no danger/primary) and localized phrasing for channel mute/unmute; volume label is `Громкость для тебя` + range.
- Fix: style all participant menu actions as neutral `.ui-button` per website, use website-equivalent localized labels for local sound and channel mic mute/unmute, and keep title/body/actions spacing match.

**154. Group-call preview participants come from chat member snapshots instead of the `/calls` available-call member list.**
- Desktop: `group_call_preview()` (`view.rs:4399-4537`) iterates `app.members` to draw preview tiles; state `Lists` parsing (`state.rs:1430-1450`) extracts only `(id, group)` booleans from `/calls` `active_calls`, discarding `members`/other payload fields; `available_calls` stores only `HashMap<i64,bool>`.
- Website: `availableCalls` (`app.js:107-110,1450-1465`) stores available call object including `members` from `/calls`; `BelkaVoice.render()` in preview mode uses `const current = preview ? (available.members || []) : ...` (`voice-ui.js:284-290`) to render actual call participants in `#video-panel.voice-preview`.
- Fix: parse and store the available call members/group metadata from `/calls` events/responses in state and pass those members to `group_call_preview` instead of conversation `app.members`.

**155. Group-call preview tiles are static avatar/name boxes without profile links, mute indicators, speaking state or interactive semantics.**
- Desktop: `group_call_preview()` (`view.rs:4410-4485`) builds each tile manually as a `stack!` with `.voice-avatar`-like box and text name, no `Ui::Profile` link button, no mute/deafen/admin/local-mute icons, no `speaking` border class, and no participant context menu; it also shows fallback text tile `Group call in progress` instead of website tiles.
- Website: preview tiles are produced by the same `BelkaVoice.tile()` path (`voice-ui.js:180-250,303-330`), including `BelkaDirectory.link` clickable name, `muteIcon(member)`, speaking avatar/tile border, `data-tile` attributes, and context menu conditions (`voiceConversationId` guards); preview only changes participant source, toolbar visibility, and join button visibility (`voice-ui.js:269-280`).
- Fix: reuse the real voice tile component for preview members with profile links, speaking/mute indicators and consistent fallback behavior, while hiding toolbar/join controls per website preview semantics.

**156. Group-call preview panel height is a fixed window clamp (180–420) instead of the website's 43dvh voice-dm flex constraints and bottom join-button space.**
- Desktop: `group_call_preview()` (`view.rs:4403-4407`) sets panel height `(window_height*0.43).clamp(180.0,420.0)` and adds a separate bottom join overlay; no `.voice-dm` class-equivalent max/min-height115/flex-basis behavior or `padding-bottom56` preview space on tile area.
- Website: `.video-panel.voice-dm{flex:0 1 43dvh;max-height:43dvh;min-height:115px;border-bottom:1px solid var(--border)}` and `.voice-preview{padding-bottom:56px}` positions `#voice-join-group` absolute bottom8 center (`style.css:941-966,1084-1086`, `index.html:209-251`).
- Fix: size preview panel with flex-basis 43dvh, max-height 43dvh, min-height 115px, border-bottom only, and reserve 56px bottom padding for the centered Connect primary button absolutely positioned bottom 8px.

**157. Return-to-call button is still a large labeled primary button instead of the fixed 52×52 icon-only accent control.**
- Desktop: `desktop()` (`view.rs:1878-1910`) builds a floating bottom-right `button(row![icon(phone,20,c.text), optional text("· label").size(11)]).padding(12).style(button_style(Primary))` inside a full-size container padded 18, showing the call label text and no fixed 52×52 dimensions/min-height; it is hidden only when call is visible/dialogs empty (no settings/profile/modal-open rule beyond dialogs).
- Website: `#return-to-call.return-to-call` contains only 22px phone SVG; CSS `position:fixed;z-index:36;right:max(16px,env(safe-area-inset-right));bottom:max(76px,calc(env(safe-area-inset-bottom)+60px));display:grid;place-items:center;width:52px;height:52px;border:1px solid var(--border);border-radius:12px;color:var(--accent-ink);background:color-mix(in srgb,var(--accent) 74%,var(--surface))`; hidden while call visible or body `.ui-modal-open` (`style.css:1029-1043,2406`, `app.js:1070-1072`, `index.html:504-506`).
- Fix: render fixed-position 52×52 icon-only square button with centered 22px phone SVG, accent74% surface fill, ink color, border/radius12, right16/bottom~76, no call label text, and hide when the active call is visible in the chat, when any modal/dialog/profile/settings overlay is open, or when not in a call.

**158. Call dialog card width is fixed 360px and overflows narrow windows.**
- Desktop: `call_overlay()` (`view.rs:1267-1436`) sets `container(card).width(360).padding(...)` unconditionally; on windows narrower than 400px including 20px outer padding the dialog clips/overflows.
- Website: `.call-dialog{width:min(360px,100%);padding:30px 26px 24px;border:1px solid var(--border);border-radius:18px;background:var(--surface)}` (`style.css:564-571`) inside a grid-centered overlay with padding20.
- Fix: clamp call dialog width to `min(360, window_width - 40)` and keep padding 30×26×24, border/radius/background, actions gap10/top25.

**159. Call overlay dialog has no website enter/avatar pulse animation and uses a static avatar border treatment.**
- Desktop: `call_overlay()` (`view.rs:1267-1436`) builds the 76×76 avatar and 360px card with static styles and no animation state; `Ui::Tick` does not drive call-dialog animation/ring pulse.
- Website: `.call-dialog{animation:call-pop 180ms ease-out both}` and `.call-avatar{...animation:ring-pulse 1.8s ease-in-out infinite}` (`style.css:564-595`).
- Fix: add tick-driven enter scale/opacity and avatar pulse animation states when an incoming/outgoing call appears (with reduced-motion fallback), matching website timing.

**160. Screen picker is a custom modal listing only xcap monitors, loaded synchronously in `open_dialog`, instead of website screen/window/tab selection with audio options.**
- Desktop: `Dialog::ScreenPicker` branch (`view.rs:8643-8672`) shows a plain list of `app.screen_monitors` buttons calling `Ui::CaptureMonitor(id)`; `open_dialog(Dialog::ScreenPicker)` (`state.rs:3095-3100`) synchronously calls `belka_media::video::list_monitors()` (which calls `xcap::Monitor::all()` on the UI update thread); only monitor IDs/names are offered, no window/tab choice, no cancel/capture audio selection, and no per-share `getDisplayMedia` behavior.
- Website: `captureDisplay()` (`app.js:1452-1479`) calls `navigator.mediaDevices.getDisplayMedia({video:{width:{max:1920},height:{max:1080},frameRate:{ideal:30,max:30}},audio:!input,systemAudio:'include',windowAudio:'system'})`, letting the user pick screen/window/tab and audio or cancel via the OS/browser picker, with errors handled in `toggleVisual()`.
- Fix: move monitor enumeration off the UI thread asynchronously, offer available screen sources (and platform windows where APIs allow) with Cancel handling, let users cancel before capture, and handle system/loopback audio according to screen-audio settings with localized errors.

**161. Camera and screen capture frames are transcoded to at most 960×540 low-quality JPEG at ~11–14 fps, far below website video quality/rate.**
- Desktop: `video::compress()` (`crates/media/src/video.rs:251-273`) unconditionally resizes every frame to fit 960×540 using `FilterType::Triangle` and JPEG quality ladder starting at 66/54/42/34 with CAP 52,000 bytes; `Source::interval()` (`video.rs:25-32`) uses 71ms camera (~14fps) and 91ms screen (~11fps); `decode()` (`video.rs:275-295`) limits decode to 1920×1080 and compressed relay only carries these JPEGs.
- Website: `toggleVisual('camera')` requests getUserMedia width ideal 1280×720 and `captureDisplay()` requests display video max 1920×1080 frameRate ideal/max 30 (`app.js:1452-1499`), sending native WebRTC video tracks/streams without forcing 960×540 JPEG recompression.
- Fix: raise native capture/encode resolution/frame-rate/quality targets to match website (1280×720 camera, up to 1920×1080@30 screen) using a transport that preserves detail (WebRTC/native video or higher-quality bounded codec), and keep bandwidth-adaptive caps only as fallback rather than hard default downscale.

**162. Own camera/screen preview is not local-first; it only appears after frames pass through the media relay’s image channel/JPEG decode path.**
- Desktop: `spawn_capture()` sends frames only into `call.video_tx` (`state.rs:6287-6309`), which is consumed by the Relay task (`crates/media/src/lib.rs:846-885`); own `call.video` preview entries are created only when `Ui::Relay` receives `Notice::Video` from the relay's `image_tx` (`state.rs:5440-5477,6449-6480`). Before relay starts/`video_tx` exists, capture cannot even start; after start, preview depends on relay JPEG encode/decode loop and recipient loop scheduling.
- Website: `cameraTrack(id)`/`screenTrack(id)` return local `visualTracks.camera`/`visualTracks.screen` for `myId` directly, and `BelkaVoice.tile()` binds that local MediaStream immediately to the own `<video>` (`voice-ui.js:290-294,309-311,122-149`); local preview does not wait for network or transcode echo.
- Fix: add a direct local preview path from capture workers to App state (own frame handle without relay roundtrip) that starts as soon as capture opens, while the relay/network path only handles outbound frames to peers; remove preview dependence on Relay `Notice::Video`.

**163. Media retry loop gives up after 10 attempts but the UI continues to display “Media isn't connecting. Retrying…” indefinitely.**
- Desktop: `media_notice()` (`state.rs:6449-6510`) `Notice::Stopped | Failed` increments `call.attempts`, stops RTC, returns `Task::none()` after `attempts > 10`; `voice_status_text()` (`view.rs:3652-3676`) returns `"Media isn't connecting. Retrying…"` whenever `call.attempts > 0` and `!call.ready`, with no terminal failed state/message or user action button.
- Website: `renderVoiceUi()` (`app.js:1022-1075`) distinguishes requesting mic, voice off, reconnecting ws, media status, peerConnection failed ("Медиа не соединяется. Пробуем переподключиться…"), connecting, or connected/idle status; failed state is shown with retry/rejoin logic and can be superseded by a retry, not a lying infinite "Retrying" string after giving up.
- Fix: track a terminal media failure state after retry budget, show localized failure copy with an explicit retry action (or keep retrying with truthful indicator), and include attempt/status feedback consistent with website `BelkaMedia.status()`/peer state.

**164. Changing microphone/output device performs a full relay reconnect (and drops audio) instead of website in-place track/sink updates.**
- Desktop: `Field::Microphone` and `Field::AudioOutput` (`state.rs:1264-1290`) call `self.restart_media()` (`state.rs:3307-3318`), which sets `stop_media=None`, `stop_rtc()`, increments `media_generation`, and calls `join(room)` (sends `VoiceJoin`) while leaving `call.ready` stale until a new `Notice::Started`; audio capture/playback is torn down and rebuilt.
- Website: microphone change calls `replaceMicrophone()` (`app.js:1557-1583`): gets a new audio track, swaps it into local voice stream/monitor/peers, stops old track, reports errors in `#media-status`; output change calls `setSinkId` on each peer audio (`app.js:3511-3525`) without touching connection; only noise suppression attempts `applyConstraints` locally and reports unsupported error (`app.js:3520-3525`).
- Fix: implement live audio reconfiguration: swap microphone capture stream/track in the running audio worker without restarting relay/room, change output sink/stream live while preserving room state/peers/captures, and show localized errors in `#media-status`; reserve full rejoin for genuine relay failures.

**165. Voice tile name pill is overly truncated (subtracts a fixed 64px even without mute icon) and omits website nested profile-link padding/background treatment.**
- Desktop: `voice_tile()` (`view.rs:5390-5460`) builds name row with `container(nick).max_width((width - 64.0).max(30.0)).clip(true)` and a profile text button with `.padding(0)` transparent style inside a pill container `.padding([2,6]).style(bg_darker,radius12)`; website subtracts only 14px from tile width for the tag and gives the nested profile link its own `padding:2px 6px;background:color-mix(in srgb,var(--bg) 82%,transparent)`.
- Website: `.voice-tile-name{position:absolute;inset:auto auto 7px 7px;display:flex;align-items:center;gap:5px;max-width:calc(100% - 14px);padding:2px 6px;background:var(--bg-darker);border-radius:12px;font-size:11px;color:#fff}` `.voice-tile-nick{display:block;min-width:0;overflow:hidden;white-space:nowrap;text-overflow:ellipsis}` `.voice-tile .profile-link{padding:2px 6px;background:color-mix(in srgb,var(--bg) 82%,transparent)}` (`style.css:1001-1020,1274`).
- Fix: let the name pill use max-width `calc(100% - 14px)` with children ellipsizing naturally, give clickable name its nested padding/background, and only reserve icon width when a mute icon is actually present.

**166. Reconnecting tile dots are static and do not animate their opacity delays like website `.voice-reconnect-dots`.**
- Desktop: `voice_tile()` reconnect overlay (`view.rs:5440-5465`) renders three 6×6 white dots with fixed alphas `0.28/0.55/1.0`; no animation phase changes on Tick, and dots remain static.
- Website: `.voice-reconnect-dots i{width:6px;height:6px;border-radius:50%;background:white;animation:voice-dot .95s infinite alternate}` with nth-child delays `.16s/.32s` and `@media(prefers-reduced-motion){animation:none}` (`style.css:1188-1195`, `voice-ui.js:226-230`).
- Fix: drive reconnect-dot opacity animation with sub-second/subscription tick or reduced-motion-safe animation, matching dot size/gap/color and delays; stop animation when reconnecting ends.

**167. Voice tile with camera declared but no decoded frame uses video aspect sizing and video-only layout instead of website awaiting-frame/trackless tile classification.**
- Desktop: `call()` (`view.rs:5650-5705`) passes `video_kind=1` and `handle=None` whenever `camera_on(id)` is true even if no `call.video` handle exists; `voice_tile()` then treats it as a video tile (`compact && !matches!(video_kind,1|2)` false -> height 16/9 instead of compact square for non-video; `hover/zoom` checks handle None for expand but name/speaking layout differs) whereas website `tile(..., screen=false, track=null)` classes `voice-tile-video = Boolean(track) || screen`, so a trackless camera tile keeps non-video square compact sizing/avatar layout and `.voice-reconnect-dots` awaiting behavior.
- Website: `voice-ui.js:122-149,180-250,309-330`: `tile` derives `track` from local/remote stream, toggles `.voice-tile-video` only when `Boolean(track) || screen`, and `bindTrack` keeps `.awaiting-frame` on video until frames load; `render()` calls camera tile with `track=cameraOn(id) ? cameraTrack(id) : null`.
- Fix: separate camera-visible state from decoded track availability; only render `.voice-tile-video`/video aspect when a real local/remote video track/frame exists, otherwise render trackless avatar/awaiting tile with compact square sizing and reconnect/waiting behavior.

**168. Own participant fallback tile uses profile display name/avatar instead of website session-username/empty-avatar fallback.**
- Desktop: `call_participants()` (`view.rs:5516-5554`) builds a fallback own `VoiceUser` from `app.lists.profile` display name (copying display_name into both username/display_name) and avatar_emoji, or `You` if no profile; this fallback name/avatar is passed to `voice_tile` when the roster does not yet contain self.
- Website: `BelkaVoice.render()` (`voice-ui.js:285-289`) defines `me = voiceMember(myId) || {user_id: myId, username: cryptoSession?.username || 'Вы', avatar_emoji: ''}`; fallback uses the logged-in session username or localized "You" and an empty avatar (rendered as default 👤 by tile), not the profile display name/emoji, and tile label uses `display_name || username`.
- Fix: match website fallback fields for a missing own roster entry (session username/localized You, empty avatar emoji so tile fallback applies), using roster member values whenever present; keep display ordering `[me, ...members without self]`.

**169. Automatic camera-stage/spotlight opens in voice-channel rooms whenever any camera is active, where website only auto-focuses cameras during active calls (`inCall`).**
- Desktop: `call()` (`view.rs:5563-5605`) computes `automatic_camera = if !show_camera_grid { cameras.find(id!=own).or(cameras.first()) } else None` and `stage` for every active call regardless of direct/compact status; in a voice-channel room (`call.direct == false`, compact false) enabling any camera opens the left focus stage and shrinks tiles into a side strip.
- Website: `BelkaVoice.render()` (`voice-ui.js:292-330`) defines `inCall = callState === 'active' && voiceConversationId === callConversationId && activeConversationId === callConversationId` and `automaticCamera = inCall && !showCameraGrid ? (cameras.find(id!==myId)||cameras[0])?.user_id ?? null : null`; in a voice-channel room `callState` is idle, so `inCall` is false and cameras stay in the normal centered tile grid unless screen focus is explicitly selected.
- Fix: gate automatic camera focus/spotlight on the website's direct/group active-call state, not voice-channel rooms; keep voice-channel camera tiles in the grid (and preserve explicit screen focus behavior).

**170. No `#screen-share-status` status element is rendered in the call panel for screen-share errors/status.**
- Desktop: `call()` (`view.rs:5563-6160`) builds `stack!` layers only for tiles/stage/reactions/toolbar/close; no screen-share status text exists; screen capture failures are written to global `self.status` (`state.rs:6300-6308,2890-2894`) or `message_status` and appear as bottom-right toast, not over the call panel.
- Website: `index.html:220-251` has `<p id="screen-share-status" role="status"></p>` inside `#video-panel`; `toggleVisual('screen')` catches errors and writes `#screen-share-status.textContent = error.message` (and clears it at capture start) for screen kind, while camera errors use `#message-status` (`app.js:1512-1515,1490-1492`); CSS positions it absolute z2 top8 center width max-content max-width calc(100%-24px) padding6×10 radius12 bg surface, hidden when empty (`style.css:1146-1161`).
- Fix: add the screen-share status layer inside the video panel (top center, surface pill radius12, hidden when empty) and route screen capture errors/status there with localized copy; keep camera errors in the website message-status location.

## F. Settings drawer, media dialog, admin controls, notifications, admin update banner (171-188)

**171. The bio textarea editor is not resynchronized when profile data arrives after Settings is already open.**
- Desktop: `Ui::Panel(Settings)` syncs `bio_editor = Content::with_text(&self.bio)` only when opening Settings (`state.rs:1360-1372`); `Ui::Lists` (`state.rs:1430-1460`) updates `self.bio` when not dirty/panel Settings rule allows, but never updates `self.bio_editor`, so opening Settings while initial `/me` list is still loading leaves the textarea empty/stale while `app.bio` holds the profile value.
- Website: `renderSettings()` (`app.js:3698-3714`) sets `bio.value = myProfile.bio || ''` and count whenever profile data renders/loads, keeping the textarea in sync with `myProfile`.
- Fix: whenever profile data refreshes while the Settings panel is open and the bio field is not dirty/focused (or on profile load before edits), resync both `bio` and `bio_editor` content and the counter; preserve unsaved user edits only while dirty.

**172. `bio_dirty` and `dm_policy_dirty` are cleared before the save request succeeds, so failed profile saves lose unsaved edits on the next list refresh.**
- Desktop: In `action()` (`state.rs:4560-4570`), `Action::UpdateBio(_)`/`UpdateDmPolicy(_)` set both dirty flags to false immediately before returning the network Task; if the request fails, `Ui::Lists` (`state.rs:1445-1452`) later overwrites `self.bio`/`self.dm_policy` from server profile because dirty flags are already false, discarding the user's changes.
- Website: `saveProfile()` (`app.js:3830-3851`) reads current input/privacy values on Save, posts `/profile`, on success reloads profile and shows Saved; on failure shows error in `#settings-status` while leaving the user's input values untouched until they change/reload.
- Fix: clear dirty flags only after a successful save response; on failure keep local bio/dm_policy/editor state and show the localized error inline, reverting only when the user discards/reopens settings.

**173. Settings reuses the global `status` string and suppresses all toasts while open, so errors/status from any section are displayed in the Profile section's status line.**
- Desktop: `settings()` (`view.rs:6680-6725`) renders a single `status_text = app.status` text node under the Bio section regardless of origin; `view()` (`view.rs:1239-1247`) suppresses toast rendering whenever `app.panel == Panel::Settings`; state actions for nickname, presence, DM, admin, etc. all write `self.status`.
- Website: settings has separate `#settings-status` (profile save only, cleared after 1.8s), `#adm-status` (admin limits/update actions), `#media-status` (media dialog), while other actions/errors use toast/alerts; `saveProfile()` clears `#settings-status` after 1.8s and wraps it muted (`app.js:3830-3851`, `index.html:405-493`).
- Fix: introduce distinct settings status fields for profile save, admin actions, etc., render each in its website location with proper lifetimes/colors, and do not globally suppress toasts or funnel unrelated statuses into the profile field.

**174. Failed Admin Save/Update actions do not write `admin_status`, so the admin status line can remain stale while errors surface in the Profile status line.**
- Desktop: `Ui::SaveAdmin` validation sets `admin_status` (`state.rs:2770-2815`), but submission uses `Action::SaveAdmin` whose result flows through `Ui::Finished` (`state.rs:1720-1800`): errors set global `self.status`, not `self.admin_status`; `Ui::AdminSaved` handler (`state.rs:2845-2855`) is not used by that task, and success sets `admin_status` only via `pending_success "Limits saved"`.
- Website: `saveAdminLimits()` (`app.js:3789-3811`) writes success/error text directly to `#adm-status` and never to `#settings-status`; cleanup/update/install actions also set `#adm-status` (`app.js:3805-3830,4200-4215`).
- Fix: route every admin action result/error to `admin_status` (or a dedicated admin task result) rendered under the admin buttons, reset/clear it appropriately, and leave profile settings-status unrelated.

**175. “Allow notifications” button only sets a status message and cannot request/enable notifications; it reports success unconditionally.**
- Desktop: `settings` Notifications section (`view.rs:6640-6655`) dispatches `Ui::AllowNotifications`; handler (`state.rs:1355-1358`) only assigns `self.status = language.get("Notifications enabled")` — no permission/capability check, no native notification request/enablement, and no failure path; if desktop notifications remain muted/unsupported it still claims enabled.
- Website: `renderSettings()` binds `#settings-notify-permission` handler (`app.js:3716-3721`) that checks `Notification` support, awaits `Notification.requestPermission()`, and toasts localized "Notifications enabled" or "Notifications denied"; button label reflects allow notifications (`index.html:427-430`).
- Fix: implement an explicit native notification permission/enable flow that checks platform support, requests/enables OS notification delivery where available, updates a real notification-enabled state used by `notify()`, and reports localized granted/denied/unsupported result instead of always claiming success.

**176. Profile settings status line has no reserved `min-height:16px`, causing layout shifts when messages appear.**
- Desktop: `settings()` (`view.rs:6700-6720`) pushes a `container(text(status_text).size(12).color(c.muted))` with no fixed/min height; when empty the container collapses, shifting Save button/section border when text appears and back when it disappears.
- Website: `.settings-status{min-height:16px;font-size:12px;color:var(--text-muted)}` (`style.css:1779`) reserves 16px always for `#settings-status` and `#adm-status`.
- Fix: reserve 16px minimum height for the profile settings status line (and any other website `.settings-status` equivalents) even when empty.

**177. Administration limit fields are plain text inputs without website type=number/min/max/step semantics.**
- Desktop: Admin fields (`view.rs:6728-6775`) build a generic `text_input("", value)` per loop item with `.size(15).padding([10,12])`, labels above as plain text; no numeric type/spinner, no `min`/`max` (`50..100000`, `0..100000`, `1..100`, `1..100`, `2..200`, `2..500`, `0..100`), no `step=50` for message/history, no default value `10` for voice message limit before load; `Ui::SaveAdmin` only validates on click and error shows in admin_status/global status mismatch.
- Website: `#admin-limits-section` (`index.html:469-494`) uses `.settings-label` display block margin-top8 wrapping `<input class="ui-input" type="number">` with explicit min/max/step attributes and values populated from `/admin/settings`; `.settings-status` reserved line shows validation/server result.
- Fix: render numeric input controls with equivalent min/max/step validation/defaults/step buttons where supported, keep labels/inputs in the website order and form field styling, and show per-save errors in `#adm-status`.

**178. “Clear all messages now” button lacks website `.adm-danger` spacing/hover colors and is not styled as a secondary danger control.**
- Desktop: The custom red button (`view.rs:6805-6825`) uses default height40/padding8×12 with no top margin8, hover fills `mix(surface, danger, .14)` while text/border danger; it is not wrapped with the admin section's spacing semantics beyond column gap8.
- Website: `<button id="adm-clean-now" class="secondary adm-danger">` with `.adm-danger{color:var(--danger);border-color:var(--danger);margin-top:8px}` and `.adm-danger:hover{background:var(--danger-surface);color:var(--danger)}` (`style.css:1786-1787`) plus `button.secondary` sizes/weight/background.
- Fix: style it as secondary danger with danger text/border, margin-top 8, hover background `var(--danger-surface)` (#48232e) and danger text, and website secondary height/padding/weight.

**179. The native Connection section remains appended inside the scrollable website Settings drawer after Sound and video.**
- Desktop: `settings()` still pushes `connection_footer` (`view.rs:7010-7048`) at the bottom of the scrolling `sections` column after the "Sound and video" section: current connection text, network explanation paragraph, and link buttons Switch network/Switch instance. Website drawer ends after Sound and video.
- Website: `index.html:495-500` ends `#settings-drawer` immediately after `<section><h3>Sound and video</h3><button id="settings-media" class="secondary">…</button></section>`; no connection section/explanations exist in settings.
- Fix: remove the extra Connection text/buttons from the website-parity scrolling sections (keep v0.4.2 connection/server switching reachable via a separate native dialog/footer outside `.settings-drawer` content or compact external control that doesn't add non-website DOM/order inside settings).

**180. MediaSettings `media_status` is rendered only under the Screen audio hint instead of as a dedicated `#media-status` form status line after all checkboxes.**
- Desktop: `Dialog::MediaSettings` (`view.rs:9378-9580`) appends `app.media_status` inside `screen_col` right after screen-audio hint and before Noise/PTT checkboxes; there is no dedicated status `p` before Close, and other statuses (device errors, microphone unavailable, capture errors) are not routed there.
- Website: `#media-dialog` form has a dedicated `<p id="media-status" role="status"></p>` after both checkbox labels and before the Close secondary button (`index.html:334-348`); `showMediaSettings()` clears it on open, screen-audio change writes the deferred message there, and microphone/output/noise handlers write errors there (`app.js:3507-3525,1557-1583`).
- Fix: render a dedicated media-status text block (role/status semantics, muted/error styling) after checkboxes and before Close, clear on open, and route screen-audio deferred note plus device/media errors there instead of embedding inside the screen-audio label.

**181. Admin section shows a dedicated “Loading…” section while `/admin/settings` loads instead of matching website hidden/empty form behavior.**
- Desktop: `settings()` (`view.rs:6960-6970`) checks `if admin && app.admin_loaded` to show Administration; `if admin && !app.admin_loaded` pushes `settings_section("Administration", [text(Loading…)])`, displaying a loading section while server fetch is pending.
- Website: `#admin-limits-section` starts `.hidden`; `openSettings()` calls `loadAdminLimits()` which immediately removes `.hidden` (`app.js:3765-3771`) before awaiting `/admin/settings`, leaving the fields with existing/empty values (no "Loading…" placeholder section) and silently returns on fetch failure; `renderSettings()` only shows section to admins.
- Fix: hide the admin section until allowed/admin state known, then show the admin form without an artificial Loading placeholder while fetching (or use field-level status matching website), while keeping non-admin users from seeing it.

**182. Bio textarea is a fixed-height 82px editor with no website resize/rows3 behavior.**
- Desktop: `settings_textarea()` (`view.rs:6453-6485`) calls `.height(Length::Fixed(height))` with `height=82.0` for bio (`view.rs:6680-6688`); iced text editor has fixed 82px height, no user resize handle, and no rows/min-height semantic beyond that constant.
- Website: `<textarea id="settings-bio" maxlength="100" rows="3" placeholder="…">` styled `.settings-drawer textarea{width:100%;padding:9px 11px;background:var(--bg);border:1px solid var(--border);color:var(--text);font:inherit;resize:vertical}` (`index.html:401-405`, `style.css:1767-1776`), allowing vertical resizing with rows3 natural height.
- Fix: make the bio editor match rows3/padding9×11/border/bg/font metrics and support vertical resizing (or mimic multi-line textarea sizing/overflow behavior) instead of a hard-coded non-resizable 82px height.

**183. Settings section headings omit the website 0.14em tracking/weight treatment.**
- Desktop: `settings_section()` (`view.rs:6362-6390`) renders heading `text(...).size(11).font(Medium).color(c.muted).line_height(1.5)` with no letter-spacing; heading spacing uses plain column gap8.
- Website: `.settings-section h3{font-size:11px;letter-spacing:.14em;text-transform:uppercase;color:var(--text-muted)}` and `.settings-section{padding:16px 0;border-top:1px solid var(--border);display:flex;flex-direction:column;gap:8px}` (`style.css:1747-1759`).
- Fix: add matching uppercase/11px/weight and .14em tracking to settings section headings (within iced text capabilities/custom draw) and keep section padding/border/gap values.

**184. Theme swatch row lacks website grid margin-top 10px and selected/checkless label semantics are approximated rather than matching computed geometry.**
- Desktop: `settings()` theme block (`view.rs:6785-6825`) wraps swatches in `container(swatches).padding(top2)` inside section gap8; swatches are custom transparent buttons containing `Space::new(Length::Fill,Length::Fill)` with width/height34; selected border color #d6d6d6 width2, tooltip title; no `grid-template-columns`/explicit 3-column layout semantics and spacing top differs from 10px.
- Website: `.theme-swatches{display:grid;grid-template-columns:repeat(3,34px);gap:10px;margin-top:10px;justify-content:start}` with `.theme-swatch` 34×34 border2 transparent/selected #d6d6d6 radius10; ID/title/aria-label per swatch; no checkmark (`style.css:2422-2431`, `index.html:435-444`).
- Fix: render an explicit 3-column left-aligned 34×34 grid with 10px gaps and 10px top margin, matching selected border (#d6d6d6), square-theme radius0, localized title/aria labels and no checkmark.

**185. Profile save success/error status clearing uses global 3-second Tick timing instead of website 1.8s inline timer.**
- Desktop: `Ui::Finished` success sets `self.status` (`state.rs:1760-1775`), and `tick()` clears `status` after 3s (`state.rs:6550-6565`); there is no dedicated settings-status clear timer, and any status overwrite resets global `status_seen` timing.
- Website: `saveProfile()` (`app.js:3845-3851`) sets `#settings-status` text "Saved" and schedules `setTimeout(()=>{ if (status.textContent==='Saved') status.textContent=''; }, 1800)`; errors remain until next save/render; `loadProfile`/renderSettings resets status field appropriately.
- Fix: implement a dedicated profile-save status value and 1.8s clear timer (only clearing if still same message), keeping errors until next action and not reusing global toast timing.

**186. MediaSettings close button placement/hierarchy differs from the native dialog form button and lacks website form dialog sizing.**
- Desktop: `Dialog::MediaSettings` (`view.rs:9535-9575`) appends Close as a custom button in a container padded top8 left6 inside column gap0; `settings_select` padding9×11/text15 is not the native dialog `#media-dialog select` padding8px; form layout is a custom scroll column inside modal_frame.
- Website: `#media-dialog` `<form method="dialog">` with h2, label blocks margin12 0, select display block width100% padding8px border1 border background bg color text, and `<button class="secondary">Закрыть</button>` directly in form flow; native dialog width min(620,100vw-32), max-height85dvh, padding20, border1 border, background surface, backdrop color-mix(bg82%, transparent) (`index.html:334-348`, `style.css:874-939`).
- Fix: use a native-dialog-equivalent form layout: labels display block/margin12, select padding8px full width, checkbox labels block margin12, Close secondary button in form flow, and frame sizing/backdrop matching `#media-dialog`.

**187. Settings notification sound account button state semantics/colors differ from website sounds.js local muted toggle.**
- Desktop: `sidebar()` account row (`view.rs:3538-3569`) passes `danger_state = app.settings.notification_sound` to `account_icon_button` and toggles `Ui::NotificationSound(!setting)`; bell icon turns red when notification sound is enabled, and state persists `settings.notification_sound` but no muted/sound state distinction from website `BelkaSounds` localStorage behavior.
- Website: `sounds.js:11-18` reads/writes `localStorage 'belka:sound-muted'` and tracks a local `muted` boolean; `notification-sound` button aria-pressed/style reflects muted state (not "enabled = red danger"), and ring/notification playback respects that mute state; server/desktop settings storage differs in naming but visible pressed state should match website.
- Fix: align bell button pressed/color/aria semantics and mute persistence with website sounds.js behavior, keeping clear tooltip/label and not coloring enabled sound red like a danger/muted control.

**188. Admin auto-update banner text is joined into one multi-line Text instead of separate line elements like website `.admin-update-banner` children.**
- Desktop: `view()` (`view.rs:1187-1234`) receives `admin_update_notice: Option<(String, Instant)>` built in `Ui::AdminUpdateBanner` (`state.rs:2465-2495`) as `parts.join("\n")`, then renders one `text(notice.clone()).size(14).line_height(1.45).color(c.text).align_x(Center)` in a box with padding12×16; multi-line newline layout in iced Text may differ in centering/line spacing and no per-line div semantics.
- Website: `checkAdminUpdates()` (`app.js:3618-3626`) appends one `<div>` child per version line inside `.admin-update-banner` (`style.css:1793-1801`), each line centered via inherited text-align center and normal line boxes; only shows when `server_update`/`apk_update` lines exist.
- Fix: store banner lines as a Vec<String> and render each as a separate centered text row with website spacing/line-height inside the banner (or equivalent multi-line layout verified), preserving click-to-dismiss/10s timeout.

## G. Remaining dialogs, login, prompts, keys, TOTP, public/donation flows, translations (189-200)

**189. Invite-to-group dialog is still an unmigrated legacy form with size-19 title, missing field label, and left-aligned Invite-before-Cancel actions.**
- Desktop: `Dialog::InviteGroup(room)` (`view.rs:7353-7358`) renders `text("Invite to group").size(19)` (not `.ui-title`16), only placeholder `input("Username", ...)` with no `.ui-label` above, and `row![Invite Primary, Cancel Plain].spacing(10)` left-aligned/no top margin; old styles like `.ui-field`/`.ui-actions` are absent.
- Website: all modal prompts use `.ui-dialog` with `.ui-title`16 margin-bottom14, `.ui-field` with `.ui-label`12 muted above `.ui-input`15, and right-aligned `.ui-actions` gap14 margin-top22 with Cancel before primary (`ui.js:82-150`, `style.css:1593-1623`), e.g. `createRoom`/`inviteRoomMember` use `BelkaUI.prompt`/modal conventions.
- Fix: rebuild this dialog using standard modal title16 + labeled Username field + input geometry + right-aligned Cancel then Invite primary, adding localized title/label keys through `text.rs` and preserving invite action.

**190. TOTP dialog instruction sentences are passed dynamically to `t.get()` but missing from `text.rs`, so they remain English in RU/ZH/HI.**
- Desktop: `Dialog::Totp` (`view.rs:7359-7395`) selects three English literal sentences (`"To disable, enter your password and a new code from the app."`, `"Add the key to your authenticator: TOTP, 6 digits, 30 seconds. Then enter the code."`, `"An authenticator app will create one-time codes for signing in. Save the key: without it access cannot be restored."`) and calls `t.get(instructions)`; `text.rs` has no match arms for these keys, and iced fallback returns the English label unchanged.
- Website: `showTotp()`/`submitTotp()` (`app.js:1685-1745`) set localized dynamic instructions through `BelkaI18n.t`/localized strings for each state (disable instructions, enable explanation, after-prepare TOTP add-key instructions) so RU/ZH/HI show translated text.
- Fix: add these three keys with complete RU/EN/ZH/HI translations to `text.rs` (or dedicated `Language::totp_instructions` method) and use only those localized keys in the view.

**191. Login TOTP field masks the 6-digit code like a password instead of showing plain numeric text.**
- Desktop: `login()` (`view.rs:1580-1605`) renders TOTP input via `input(app, "Two-factor code", &app.totp, Field::Totp).secure(true).on_submit...`; `.secure(true)` hides digits as bullets and placeholder is generic label.
- Website: `#login-totp` is `<input type="text" inputmode="numeric" autocomplete="one-time-code" maxlength="6" placeholder="Код 2FA" aria-label="Код 2FA">` revealed when 428 TOTP needed (`index.html:71`, `app.js:1615-1620`); digits are visible, numeric keyboard/autocomplete hints apply, maxlength6.
- Fix: render login TOTP as plain visible text input with numeric input hint/placeholder/aria label, restrict to 6 digits (already sanitized in state), and avoid `.secure(true)`; keep password field masked.

**192. `prompt_submit()` trims all prompt values, corrupting self-delete account passwords that contain leading/trailing spaces.**
- Desktop: `prompt_submit()` (`state.rs:3134-3140`) immediately does `let value = prompt.value.trim().to_owned();` and uses that trimmed value for every PromptAction, including `SelfDeletePassword` (`state.rs:3260-3270`) which stores it as `delete_password`; unlike password fields, website `BelkaUI.prompt` returns raw `input.value` for delete password prompt (`directory.js:297-304`).
- Website: `directory.js:297-304` stores `const password = await BelkaUI.prompt({...})` and sends it raw; only user-entered cancel/empty check is `if (!password) return`; other prompts like usernames/names trim explicitly where needed by callers (e.g. `typed.trim()===profile.username`, `url.trim()`).
- Fix: preserve the raw prompt value where passwords are collected (trim only per-action where website trims; store raw password for self-delete), and ensure enter-submit/cancel semantics don't alter secrets.

**193. Keys dialog omits member avatar emoji because `Peer` deserialization drops `avatar_emoji` returned by `/keys`.**
- Desktop: `keys()` (`state.rs:4999-5024`) requests `Vec<Peer>` from `/conversations/{id}/keys`; protocol `Peer` (`crates/protocol/src/lib.rs:120-124`) has only `user_id, username, crypto_public_key`, dropping the server's `avatar_emoji` field (server `ConversationKey` includes avatar_emoji at `main.rs:6000-6010`); `Dialog::Keys` (`view.rs:8948-9000`) renders only `format!("{name}: {fingerprint}")` without any avatar emoji.
- Website: `showKeys()` (`app.js:2413-2428`) builds list items `row.textContent = \`${member.avatar_emoji} ${member.username}: ${fingerprint}\`` after fetching `/conversations/${id}/keys`; avatar emoji is part of each key row.
- Fix: extend the key fetch response type (or protocol Peer) to carry `avatar_emoji` (serde default empty) and render `${avatar_emoji} ${username}: ${fingerprint}` in the dialog/key rows, preserving fingerprint formatting and single-row spacing.

**194. Reopening Public Servers, Donation, or Badge Requests shows stale cached data during the new fetch because loading/error branches only apply when the cached list is empty.**
- Desktop: `Dialog::PublicServers` (`view.rs:7759-7860`) checks `if app.public_loading && app.public_servers.is_empty()` / `if !app.public_error.is_empty() && app.public_servers.is_empty()`, `Dialog::Donation` (`view.rs:7880-8104`) checks only `if let Some(info)=app.donation` first and shows old URL/method while `donation_loading` is true (no loading branch), `Dialog::BadgeRequests` (`view.rs:8201-8372`) checks `badge_loading && badge_requests.is_empty()`; `open_dialog` sets loading true but cached vectors remain from previous open, so old rows/links remain shown until response.
- Website: `openPublicServers()` (`app.js:4115-4124`) replaces body with `<p class="ui-hint">Загрузка…</p>` on every open; `openDonation()` (`app.js:4002-4030`) shows "Loading payment link…" status on each open until `/donation` resolves; `openBadgeAdmin()` (`app.js:3891-3905`) sets host text "Загрузка заявок…" before fetching; each then replaces with fresh result/error.
- Fix: on each dialog open render loading placeholders regardless of cached data (clear/replace visual lists while loading), show fetch errors in the appropriate body/status, and only render fresh results when the current generation's request succeeds.

**195. Public Servers Join button has no pending/disabled state, allowing repeated join requests and no error alert title.**
- Desktop: `Dialog::PublicServers` (`view.rs:7788-7815`) renders `label_action(..., Ui::Run(Action::JoinPublicServer(server.id)), Primary)` with no per-server pending state; errors from `Finished` set `status` toast but button never disables; clicking again posts join multiple times; success handling clears dialogs via pending join server.
- Website: `openPublicServers()` (`app.js:4148-4165`) sets `button.disabled = true` before POST `/public-servers/{id}/join`, re-enables on failure and shows `BelkaUI.alert(await errorText(join), {title:'Could not join'})`, then loads servers/closes/selects joined server on success.
- Fix: track join-in-progress server id, disable Open/Join/Delete or at least the clicked Join button until response, re-enable on error with localized error alert/status titled "Could not join", and close/select on success.

**196. Deleting a public server closes the entire Public Servers dialog because `Action::DeleteServer` clears all dialogs before the keep-dialog list is evaluated.**
- Desktop: `action()` handles `if let Action::DeleteServer(server) = &action { self.dialogs.clear(); ... }` at the top (`state.rs:4450-4475`); when invoked from Public Servers via `DeleteServerConfirm`, `Ui::ConfirmRun` pops the confirm dialog then calls `action(DeleteServer)`, which clears the remaining PublicServers dialog instead of keeping it open; website deletes row (`row.remove()`) and keeps modal open with remaining list.
- Website: Public Servers delete handler (`app.js:4172-4185`) confirms `Удалить сервер «${server.name}» и все его данные?`, DELETE `/servers/{id}`, on failure toast error, on success `row.remove()`, `await loadServers()`, toast "Сервер удалён"; the Public Servers modal stays open.
- Fix: perform row-level removal/reload of public servers without clearing the PublicServers dialog (only clear dialogs when deleting the active server from console/sidebar context), and show website-specific confirmation/copy/toasts.

**197. Donation footer buttons use 15px Unicode action widgets instead of website `.donation-footer button{font-size:12px}` sizing/typography.**
- Desktop: `Dialog::Donation` footer (`view.rs:7980-8015`) renders `Prove donation` and admin `Configure payment` via `action(...)`/`utils` default `.ui-button` 15px text, `action()` helper size15/padding9×15; there is no donation-footer wrapper with 12px button font or gap6 styling.
- Website: `.donation-footer{display:flex;gap:6px;flex-wrap:wrap}` `.donation-footer button{font-size:12px}` (`style.css:1078-1079`); `body.querySelector('.donation-proof')` and admin edit button use `.ui-button` box metrics with 12px footer font override (`app.js:4011,4110`).
- Fix: wrap footer in a flex row gap6 and apply the website 12px button font override over `.ui-button` padding/border/radius/hover while preserving Prove/Configure actions and ordering.

**198. Badge request review failure does not show the website-style error alert and success flow does not refresh profile/list robustly with specific result feedback.**
- Desktop: `Dialog::BadgeRequests` (`view.rs:8201-8372`) on `Action::ReviewBadge` success sets global pending status `Badge granted`/`Request declined` and `Finished` reloads badge requests only if last dialog BadgeRequests (`state.rs:1760-1780`); on error `Finished` writes `badge_error` (`state.rs:1715-1735`) shown as an extra red line under the cached list (only when list nonempty after our patch), no alert modal titled Error, and profile reload is not triggered by admin review flow specifically (only generic show_profile reload if open).
- Website: `loadBadgeRequests()` (`app.js:3934-3960`) disables controls, on failure `BelkaUI.alert(error,{title:'Ошибка'})` and re-enables, on success toast `Значок выдан`/`Заявка отклонена`, calls `loadBadgeRequests(host)` and `loadProfile()` (so admin identity/badges update).
- Fix: disable per-request controls while pending, on failure restore and show localized error alert/title, on success show grant/decline-specific toast, reload the requests panel and profile data, and preserve modal/scroll state.

**199. After TOTP 428 login response the TOTP field appears but focus is not moved to it, and no inline error/loading hint tells the user why the second field appeared.**
- Desktop: `authenticated()` `Err(AuthFailure::Totp(password))` (`state.rs:3940-3947`) sets `self.needs_totp = true` and restores password; `login()` (`view.rs:1580-1605`) conditionally renders TOTP input but returns no focus task/id and no status explanation; user must manually click the new field before entering the code, and Enter on password may resubmit without code.
- Website: `authenticate()` (`app.js:1615-1622`) on `res.status === 428` removes `hidden` from `#login-totp`, calls `$('#login-totp').focus()`, and its keydown listener submits on Enter; `#login-error` stays empty until actual error, and focus immediately lands on the code input.
- Fix: on TOTP challenge set a focus request for the numeric login TOTP field (with stable widget id), clear/refocus appropriately, and support Enter-to-submit from both password/TOTP fields when TOTP is shown.

**200. Several action success/error status keys used by `pending_success` are missing translations in `text.rs`, leaving English toasts in RU/ZH/HI.**
- Desktop: `pending_success` in `state.rs:4615-4690` uses `"Artist badge removed"`, `"Sponsor badge removed"`, `"Tester badge removed"`, `"Tester badge granted"`, and `"Saved"` (plus other keys), and those strings are not present as match arms in `text.rs`; `Language::get` falls back to the English literal for Russian/Chinese/Hindi. Other dynamic paths like capture errors/status (`state.rs:2889-2894`) also bypass localization or add new English copy.
- Website: every toast/status/alert is passed through `BelkaI18n.t(...)` or localized strings (e.g. profile badge toasts, `"Saved"`, server/error text via `errorText`), so RU/ZH/HI users never see untranslated English action statuses.
- Fix: add complete RU/EN/ZH/HI translations in `text.rs` for every `pending_success`, status, label and dynamic key introduced in view/state (including badge remove/grant, profile saved, capture errors, TOTP instructions, and new dialog labels), and add a test asserting every literal key used by `language.get`/`t.get` is covered.
