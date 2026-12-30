# Belka 2.71 (Desktop 2.71.0)

- Seven Russian TLS peers, with at most two connections and cold standby.
- Keep one embedded node and SOCKS endpoint through failover.

# Belka 2.70 (Desktop 2.70.0)

- Unified release train across all four projects; strict 24 kHz voice transport, no narrowband transition.
- Request receipts prevent duplicate messages on retry.
- Cancel superseded Yggdrasil recovery and control tasks; do not re-poll a completed future.
- Adaptive audio queues, bounded packet age and congestion-aware video.
- Native Android route and activity lifecycle improvements.

# Belka Desktop 1.12.10

- Always send the full 24 kHz compressed microphone frame, including before the media roster settles.
- Keep drafts across chats and restore failed sends to the originating conversation.
- Serialize Yggdrasil recovery and keep healthy sockets untouched; bound peer groups and use slower reconnect backoff.
- Disable routine Yggdrasil file logging unless BELKA_DEBUG_YGG=1.
- Verify common Android/web/desktop audio vectors in CI; fix package version.

# Belka Desktop 1.12.7

- Normalize quiet microphone speech with bounded smooth gain and peaks; keep noise attenuation and screen audio unchanged.
- Level the existing ringtone and trim its quiet tail.

# Belka Desktop 1.12.6

- Continuous PCM, soft noise attenuation and dropout fades; avoid dual WebRTC/relay playback in mixed calls.
- Higher video budget and independent audio/video queues; macOS screen capture fallback.
- Layout-independent editing shortcuts.
- Bounded Yggdrasil startup, last successful peer group, shutdown cleanup.
- macOS opt-in device sessions and Ygg identity use local private files without Keychain prompts (one-time sign-in after upgrade).

# Belka Desktop 1.12.5

- Fix WebRTC signal ownership compilation error.
- Includes audio and notification fixes from 1.12.4.

# Belka Desktop 1.12.4

- Initialize macOS notifications with the packaged Belka bundle identifier.
- Negotiate standard two-channel Opus SDP while encoding mono microphone audio.
- Read RTCP sender feedback, pace audio using capture frames, and keep RTP receivers alive during silence.
- Buffer early call signaling and fall back to default audio devices when a configured device cannot be opened.

# Belka Desktop 1.12.3

- Исправлена причина пустого списка сообщений после автопрокрутки: карточки пропущенного/завершённого звонка больше не растягивают историю на неограниченную высоту.
- При фоновой загрузке истории список сообщений остаётся видимым и интерактивным; состояние загрузки показывается в заголовке.
- В консоли сервера сглажены рамки строк участников, ролей и каналов, а также меню назначения роли. Квадратная тема сохранена.
- Все подсказки при наведении используют оформление под ОС, задержку 500 мс и выбор свободной стороны без перекрытия элемента. В KDE используются заданные в системной теме цвета подсказок; на macOS, Windows и GTK-подобных окружениях оформление адаптируется к светлой/тёмной системной теме.
- Добавлены регрессионные тесты позиционирования подсказок, обработки наведения, компоновки истории и меню ролей. Протокол Belka 2.60.1, E2EE и все целевые платформы сохранены.

## Belka Desktop 1.12.2

- **Пустые диалоги исправлены.** История переписки и список участников теперь загружаются независимыми задачами: медленный или недоступный `/members` больше не задерживает сообщения. Устаревший локальный `history_floor` больше не скрывает полученные сервером сообщения, а входящее сообщение в пустом чате инициирует повторную загрузку истории. Добавлен интеграционный тест загрузки `/conversations/{id}/messages` с расшифровкой против сервера 2.60.1.
- **«Лесенки» на скруглённых кнопках и аватарках убраны.** Вместо обводки 1 px по круговому контуру (которая растрировалась ступенчато даже при MSAA) рамка строится двумя вложенными залитыми скруглёнными формами: внешнее кольцо + внутренняя заливка. Это даёт ровный сглаженный контур на wgpu и tiny-skia для аватарок, кнопок приглашений/remove, иконок рельсы и карточек звонка.
- **Контракт Belka 2.60.1 сохранён:** E2EE-голосовые (`application/vnd.belka.encrypted`), код первого администратора, вложения на GoFile.


- **Belka 2.60.1 server contract.** New voice messages are encrypted end to
  end before upload (`application/vnd.belka.encrypted`, AES-256-GCM with AAD
  `["Belka v1", "blob-v1", "voice"]`); the raw 32-byte key travels only inside
  the E2E-encrypted chat marker, matching website 2.60.1 and Android 2.60.1.
  Legacy unencrypted voice messages remain playable. File attachments stay on
  GoFile as on server 2.60.1 (attachment encryption was reverted).
- **First administrator code.** Registration shows a dedicated code field when
  the server replies `bootstrap_required:`, matching web and Android.
- **Smooth rounded controls.** Circular and rounded button borders are
  pre-blended in sRGB instead of relying on translucent linear-light compositing,
  eliminating the bright stair-stepped outline on round buttons and cards;
  MSAA stays enabled.

## Belka Desktop 1.11.1


- Сглаженные скругления интерфейса: включён MSAA в iced/wgpu, радиусы кнопок, аватарок и карточек больше не выглядят ступенчатыми.
- Исправлены пустые длинные диалоги: история показывается сразу, а превью приглашений догружаются отдельными задачами и больше не блокируют загрузку переписки.
- В «Мастерской Belka» добавлена кнопка «Скачать клиент для ПК» с иконкой монитора и ссылкой на репозиторий belka-desktop.

## Belka Desktop 1.11.0

Belka Desktop 1.11.0 raises camera and screen-sharing smoothness to desktop
level (up to 30 fps with an adaptive byte budget that keeps traffic at or below
the previous profile), fixes vertically stacked toolbar/account buttons, closes
the remaining macOS keychain audit item, and ships rewritten documentation in
four languages. It works with Belka 2.59 servers (compatible with 2.58/2.57),
keeps the native Rust/iced client, v2.39 logo, pinned Yggdrasil router
certificate, keyring restore and RU/EN/ZH/HI localization.

## What's new

- **Up to 30 fps camera and screen sharing.** macOS AVFoundation capture,
  xcap ScreenCaptureKit recorder and the fallback capture loop now pace at
  30 fps instead of 15/11 fps. The encoder uses a continuous token bucket
  (camera 280 KB/s, screen 240 KB/s): at low budget it encodes at lower JPEG
  quality first, drops frames only when the budget is exhausted, keeps the
  40 KB frame cap and the 900 ms static-frame keepalive. Smoothness improves
  without increasing server relay/Yggdrasil upload traffic.
- **Horizontal toolbars and account controls.** Header tool buttons, message
  reaction chips and sidebar link buttons now use intrinsic label widths
  instead of full-width centered containers, so iced `wrap()` lays them out in
  horizontal website-style rows rather than one button per line. The bottom
  user panel wraps horizontally like the website `.account-controls`.
- **macOS keychain audit closed.** Device sessions are written through the
  system keyring as a v2 item bound to the stable designated requirement
  (`space.djparkour.belka.desktop`). Legacy `-A` any-application items are read
  once, migrated and deleted after a successful keyring write; the locked
  keychain fallback still writes via `security` stdin only.
- **Calls and traffic.** Adaptive 60–320 ms audio jitter buffer, in-place media
  WebSocket reconnect, 2 s control heartbeat / 7 s dead-link timeout, isolated
  audio/video lanes and latest-frame video relay remain; desktop, website
  2.59 and Android 2.59 now share the same camera/screen byte budgets
  (280/240 KB/s).
- **Seamless call invitations.** The call toolbar now shows the friend picker
  in server voice channels as well as DM/group calls (the same flow as
  Android): pick a friend from a list instead of typing a nickname. Invites
  from PC/web reach Android and vice versa; accepting a server-channel invite
  opens the server voice channel automatically. Website 2.59 gained the same
  friend picker and invite button in voice channels.
- **Documentation.** README rewritten in Russian, English, Chinese and Hindi
  in the style of the Android/Yggdrasil repositories (features, architecture,
  security, install, build, repository map, diagnostics). New audit document:
  `docs/SUPER_PROMPT_SELF_REGRESSION_111.md`.
- **Download site.** All platforms are listed at
  <https://checklist2012.github.io/belka-yggdrasil/>; Belka Workshop on the website now has a
  PC client entry linking there.

## Compatibility and verification

- Belka 2.59/2.58/2.57 server contract; Yggdrasil certificate pinning; keyring
  restore; RU/EN/ZH/HI localization; v2.39 logo.
- `cargo check --workspace --locked --all-targets` (macOS arm64/x64);
  `cargo test --workspace --locked` (media/video tests confirm 52 KB frame cap
  and decode limits); macOS arm64/x64 app bundles signed with the stable
  requirement and `BELKA_CHECK_YGGSTACK=1`; Linux AppImage smoke tests
  (`tiny-skia`, `wgpu` Vulkan) and screenshot validation; Windows ZIP/MSI
  1.11.0; 12 release assets with checksums.
- `RELEASE_NOTES.md`, `FEATURE_PARITY.md`, READMEs and audit docs are included
  in the release archives.
