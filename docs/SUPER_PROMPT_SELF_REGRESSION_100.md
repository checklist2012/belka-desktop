# Belka 1.0.0 — супер-промт: аудит уязвимостей, залатывание дыр и финальная оптимизация

Этот документ — рабочий «супер-промт» для Belka 1.0.0 и одновременно отчёт об
аудите всего проекта: нативного desktop-клиента, Android-клиента (только
чтение, без изменений по требованию), обеих серверных/сайтовых сборок 2.58
(Clearnet и Yggdrasil), протокола и WebSocket/voice-контура. Он описывает
найденные уязвимости, что уже исправлено в этом релизе, что осталось как
остаточный риск и в каком порядке это добивать дальше.

## 0. Правила для будущего сопровождающего (супер-промт)

1. Не ломать контракт Belka 2.58/2.57: серверы, Android 2.58 и desktop 1.0.0
   должны работать вместе; новые поля протокола — только с `#[serde(default)]`
   и обратной совместимостью.
2. Не менять логотип v2.39, не отключать пиннинг сертификата Yggdrasil
   (`PinnedRouterVerifier`), не ломать восстановление сессии из keyring и
   локализацию RU/EN/ZH/HI.
3. Никогда не писать токены, пароли, приватные ключи и session/device-ключи в
   файлы, логи, документацию, аргументы процессов или git-remote. Для
   секретов в CLI — только stdin/env/защищённые файлы с правами 0600.
4. Сохранять стабильную macOS-подпись:
   `designated => identifier "space.djparkour.belka.desktop"`. Не возвращать
   ad-hoc подпись без requirement: TCC-разрешения перестанут переживать
   обновления.
5. Любое изменение static/*.js/*.css сопровождать проверкой `node --check`,
   поднятием `?v=` в `index.html` и проверкой CSP/экранирования.
6. Любой серверный SQL-запрос на горячем пути — без N+1 и без полного скана
   таблиц; проверять `EXPLAIN QUERY PLAN` и индексы.
7. После изменений прогонять: `cargo check --workspace --locked --all-targets`,
   `cargo test --workspace --locked`, серверные `cargo check --locked` и
   `--locked --no-default-features`, `node --check` статики, smoke-тест
   звонков/голосовых, сборку всех артефактов и проверку подписей.
8. Android в этом цикле не трогать: он уже без реакций на демонстрацию экрана
   и признан эталонным. Все будущие изменения Android — отдельным релизом с
   bump `VERSION_CODE`/`VERSION_NAME`.

## 1. Карта проекта и версии на момент 1.0.0

| Компонент | Репозиторий | Версия | Статус |
|---|---|---|---|
| Desktop (Rust/iced) | `belka-linux-rust-client` | **1.0.0** | этот релиз |
| Сервер Clearnet + сайт | `belka-clearnet` | **2.58** (пересобран) | этот релиз |
| Сервер Yggdrasil/OpenWrt + сайт | `belka-yggdrasil` | **2.58** (пересобран) | этот релиз |
| Android (Kotlin/Views) | `belka-android` | 2.58 (81) | без изменений |

Архив релиза Desktop 1.0.0: 12 ассетов (macOS arm64/x64 ZIP, Windows ZIP/MSI,
Linux AppImage, скриншот, лицензии, исходник yggstack, `SHA256SUMS`,
`ALL_SHA256SUMS`, `FEATURE_PARITY.md`).

## 2. Реестр уязвимостей

Обозначения: **Critical/High/Medium/Low** — оценка влияния; **Fixed** —
исправлено в этом релизе; **Residual** — остаточный риск/рекомендация.

| ID | Важность | Компонент | Находка | Статус |
|---|---|---|---|---|
| D-1 | High (функц.+приватность) | Desktop macOS / TCC | После переподписи ad-hoc сборок TCC хранил `cdhash`-требование старого бинарника. System Settings показывал «Запись экрана» включённой, а `CGPreflight/CGRequest` возвращали отказ — «разрешение не дано». | **Fixed**: стабильный designated requirement с 0.9.9 + одноразовый `tccutil reset ScreenCapture space.djparkour.belka.desktop` при первом отказе и повторный запрос; маркер не даёт снести только что выданное разрешение до перезапуска. |
| D-2 | High (утечка секрета) | Desktop macOS / keyring | `security add-generic-password ... -w <session-json>` передавал токен и device-ключ в argv — любой локальный процесс видел их в `ps`. | **Fixed**: секрет передаётся через stdin-приглашения `security -w` (дважды), в argv остаются только service/account (хеш инстанса). |
| D-3 | Medium (локальная приватность) | Desktop / SQLite | `desktop.sqlite3` (настройки, пины identity, маршруты) создавался с umask по умолчанию (обычно 0644) в каталоге 0755. | **Fixed**: каталог 0700, файл 0600 на Unix. |
| D-4 | Low (лишняя поверхность/CPU) | Desktop / UI | В звонке и на демонстрации экрана оставались кнопки реакций «сердце/угар», цвета, команда `VoiceReaction`, событие и отрисовка. | **Fixed**: удалено из desktop, протокола, API-команд и UI. Реакции на сообщения в чате сохранены. |
| D-5 | Info (проверено) | Desktop / ссылки | Внешние ссылки (`Ui::Link`) должны открываться только для http/https без credentials; `file:`, `javascript:` и опции CLI недопустимы. | **Verified**: `external_link` проверяет схему/host/credentials; `open::that_detached` получает только проверенный URL. |
| D-6 | Info (проверено) | Desktop / медиа | Декодирование JPEG из сети ограничено 1920×1080 и 32 МБ, кадр ≤52 КБ; аудио/видео-очереди ограничены. | **Verified**: `video::decode` выставляет `image::Limits`; `Relay` использует `try_send`/последний кадр и адаптивный буфер. |
| D-7 | Residual | Desktop macOS / keyring | Исторические элементы `Belka Desktop Device Sessions` создавались с ACL `-A` (доступ любому приложению) ради тихого restore на ad-hoc сборках; любой локальный процесс с доступом к login keychain может прочитать токен/device-ключ. | **Residual**: убрать `-A` и перейти на нативный `SecItem`/`keyring` с ACL по стабильному designated requirement; требуется миграция существующих записей и проверка на реальном keychain (не ломать restore). |
| D-8 | Residual | Desktop macOS / FFI | Новый нативный захват камеры (`mac_camera.rs`) использует `unsafe` ObjC/AVFoundation и ручную работу с `CVPixelBuffer`. | **Residual**: проверки длин/stride и время жизни delegate/queue сделаны; рекомендуется ASan/TSan-прогон и тест на внешних камерах (OBS/continuity). |
| S-1 | High (утечка токена) | Server (`github_latest_release`) | GitHub-токен передавался в `curl -H "Authorization: Bearer ..."` — виден в `ps` всем локальным пользователям. | **Fixed**: токен уходит через `curl -K -` (stdin config), управляющие символы вырезаются, кавычки экранируются. |
| S-2 | High (stored XSS/content spoofing) | Server `/voice-messages` | `Content-Type` загрузки сохранялся как есть и возвращался при скачивании без `nosniff`/CSP: можно было загрузить HTML и открыть его на origin Belka. | **Fixed**: белый список аудио-MIME (`webm/ogg/mp4/mpeg/wav`), fallback `audio/webm`; ответ с `X-Content-Type-Options: nosniff`, `Content-Security-Policy: default-src 'none'; sandbox`, `Content-Disposition: inline`; MIME проверяется и при отдаче старых записей. |
| S-3 | Medium (defense-in-depth) | Server `admin_install_update` | Путь скрипта вставлялся в `sh -c "nohup sh -c '... sh \"...\"'"`; лог писался в предсказуемый `/tmp/belka-install.log`. | **Fixed**: фиксированная команда `sh -c 'sleep 2; exec sh "$1"'` с путём как `$1`, отдельная process group, лог в `data_dir/belka-install.log` (только для админа/сервиса). |
| S-4 | Medium (ссылки) | Server/Web badge URL | Ссылка артиста проверялась на этапе заявки, но не перепроверялась при одобрении; веб-клиент подставлял `myProfile.badge_url` в `href` без проверки схемы. | **Fixed**: повторная валидация при approve, запрет control-символов; в `app.js` и `directory.js` ссылка используется только при `/^https?:\/\//i`, иначе строка скрыта. |
| S-5 | Medium (заголовки) | Server web | Не хватало части защитных заголовков. | **Fixed**: добавлены `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, `Permissions-Policy` (камера/микрофон/демонстрация только self, геолокация запрещена), `Cross-Origin-Opener-Policy: same-origin` поверх CSP и `frame-ancestors 'none'`. |
| S-6 | Low (defense-in-depth) | Web `escapeHtml` | Функция не экранировала одинарную кавычку. | **Fixed**: добавлено `&#39;`; все шаблоны с `${...}` проверены на экранирование. |
| S-7 | Medium (устаревший код в кэше) | Web static | После удаления функций браузер мог сутки исполнять старый `app.js`/`voice-ui.js`/`style.css` из кэша (max-age=86400) и слать удалённые события. | **Fixed**: подняты версии `?v=` (`app.js?v=35`, `voice-ui.js?v=13`, `style.css?v=27`) в обеих сборках 2.58. |
| S-8 | Residual | Server auth | Логин отвечает быстрее для несуществующего пользователя (нет dummy Argon2 verify) — теоретическое перечисление имён; смягчено rate-limit 8/мин/IP. | **Residual**: добавить фиктивный Argon2-хеш для отсутствующих аккаунтов или единый тайминг-контур (аккуратно с CPU на роутере). |
| S-9 | Residual | Server `/voice-messages` | Нет отдельного rate-limit на загрузку голосовых (ограничение только `voice_message_limit` на беседу и лимит размера 1 МБ). | **Residual**: добавить `rate_guard("voice", ...)` на IP/пользователя (например, 20/мин) после профилирования на роутере. |
| S-10 | Residual | Server admin/update | Токен GitHub читается из env/файлов (`github-token`) и передаётся curl; файл должен иметь права 0600 и владельца сервиса. | **Residual**: проверить права при старте и предупреждать в лог, если файл читаем группой/другими. |
| S-11 | Residual | Server доставка APK | Сервер отдаёт `belka.apk` и `android-latest.json`; целостность проверяется клиентом по SHA-256 из JSON, но сам JSON не подписан. | **Residual**: подписывать `android-latest.json` ключом проекта или проверять подпись APK на сервере при обновлении файла. |
| W-1 | Medium (нежелательный код) | Website Clearnet/Yggdrasil | В `index.html`, `voice-ui.js`, `app.js`, `style.css` и WS-обработчике сервера оставались реакции на демонстрацию экрана (сердце/угар). | **Fixed**: полностью удалены из обеих сборок 2.58, серверный `"voice_reaction"` удалён; в i18n ключей не было. |
| W-2 | Residual | Website / CSP | `img-src https:` разрешает внешние изображения (возможен трекинг через внешний URL, если он попадёт в контент), `style-src 'unsafe-inline'` нужен для динамических стилей. | **Residual**: ужесточать по мере отказа от inline-стилей; проверять внешние URL в профилях/значках. |
| A-1 | Info (read-only) | Android 2.58 | Проверено чтение: нет реакций на демонстрацию экрана, время в каждом бабле, системные карточки звонков, нет WebView, адаптивный jitter и ускоренный reconnect. | **Без изменений** по требованию. Будущие идеи: certificate pinning для Clearnet, периодический аудит JS-bridge (отсутствует), вынос крипто-операций в отдельный процесс не требуется. |

## 3. Что именно изменено в 1.0.0

### 3.1. Desktop 1.0.0

- **TCC Screen Recording**: в `crates/media/src/video.rs` добавлен
  `screen_reset_marker()` и одноразовый сброс устаревшей записи через
  `/usr/bin/tccutil reset ScreenCapture space.djparkour.belka.desktop` перед
  повторным `CGRequestScreenCaptureAccess()`. Маркер
  `~/Library/Application Support/Belka/screen_capture_reset_v1` создаётся
  только при успешном сбросе, поэтому повторные нажатия «Поделиться экраном»
  до перезапуска не стирают только что выданное разрешение.
- **Keychain**: `store_device_session` в `crates/app/src/store.rs` пишет
  JSON сессии в stdin `security add-generic-password -w` (два приглашения),
  без `-w <secret>` в командной строке.
- **Права файлов**: `Store::open` выставляет 0700 на каталог и 0600 на
  `desktop.sqlite3` (Unix).
- **Удалены реакции звонка/демонстрации**: убраны `VoiceReactionEvent`,
  `Event::VoiceReaction`, `Command::VoiceReaction` из `belka-protocol`,
  `Ui::CallReaction`, `Call.reactions`, цвета/счётчики из `state.rs`, панель
  реакций и константы из `view.rs`, строки `Heart`/`Laugh` из `text.rs`.
  Реакции на сообщения (`Action::Reaction`, `ReactionPicker`) не затронуты.
- **Рендер**: `avatar()` и `list_avatar()` теперь заимствуют `&str` вместо
  аллокации `String` на каждый кадр; `identity_avatar` оставлен как был из-за
  времени жизни профиля. Вместе с буферами захвата, JPEG-scratch, заранее
  посчитанными метками времени и компактным payload сообщений из 0.9.9 это
  снижает нагрузку на UI-поток при активных чатах и списках участников.
- **nokhwa-импорты** на macOS закрыты `#[cfg(not(target_os = "macos"))]` —
  macOS использует только `mac_camera.rs` и permission-check nokhwa, лишних
  зависимостей в бинарнике нет.

### 3.2. Серверы и сайт 2.58 (пересобраны)

- Удалён `"voice_reaction"` из `handle_ws_command` и вся разметка/стили/логика
  реакций из `static/index.html`, `static/voice-ui.js`, `static/app.js`,
  `static/style.css` в обоих репозиториях.
- `AppState.tx` переведён на `broadcast::Sender<Arc<str>>`: каждое событие
  сериализуется один раз и подписчики клонируют дешёвый `Arc`, а не `String`.
- `list_conversations`: вместо запроса списка + двух запросов на каждую
  беседу (DM-собеседник, участники группы) — два запроса всего; `MAX(created_at)`
  по беседе идёт коррелированным подзапросом по индексу
  `messages_conversation_created`.
- `github_latest_release`: токен через stdin-конфиг curl, без argv.
- `admin_install_update`: `sh -c 'sleep 2; exec sh "$1"'` + `process_group(0)`,
  лог в `data_dir/belka-install.log`.
- `voice_mime` whitelist + защитные заголовки на `/voice-messages/{id}`.
- Заголовки безопасности на все ответы, `escapeHtml` с `&#39;`, проверка
  `badge_url` в вебе и при approve на сервере, обновлён текст патчноута 2.58.
- Версия сервера осталась **2.58**, Android APK 2.58 (81) встроен в оба
  пакета, тег `v2.58` пересобран, релизы пересозданы.

## 4. Производительность и стабильность: что уже даёт выигрыш

| Область | Изменение | Эффект |
|---|---|---|
| Сервер, список чатов | N+1 (1+2N) → 2 SQL-запроса + индексный `MAX` | На порядке величины меньше round-trip к SQLite при 20+ беседах; меньше нагрузка на слабый роутер. |
| Сервер, события | `Arc<str>` в broadcast | Нет глубокой копии JSON на каждого подписчика; при 50–100 онлайн-сокетах меньше аллокаций и CPU в пиках. |
| Сервер, медиа | Видео-полоса `watch` (последний кадр), аудио-очередь 64 | Нет накопления устаревших кадров при просадке сети; голос не ждёт видео. |
| Сервер, SQLite | `cache_size=-4000`, `temp_store=MEMORY`, `mmap_size=32MB`, индексы | Быстрее горячие выборки сообщений/реакций/друзей; меньше случайных lock-ов в WAL. |
| Desktop, звонки | Relay reconnect in-place, heartbeat 2с/таймаут 7с, jitter 60–320 мс | Звонок переживает обрыв медиа-WebSocket и слабый мобильный/домашний канал без разрыва UI и «телепорта» речи. |
| Desktop, Yggdrasil | Watchdog 2 фейла/15с, гонка внешних маршрутов с `embedded_fast` (6 пиров, 4–8с) | Быстрое переключение при смерти ветки без убийства старого узла до готовности нового. |
| Desktop, захват | Нативный AVFoundation, 32BGRA/420v, переиспользуемые RGB/JPEG-буферы, 9×16 сигнатура, 15 fps | Камера работает на Apple Silicon, CPU/аллокации на кадр снижены; статичный экран не кодируется. |
| Desktop, UI | Заранее посчитанные метки времени, компактный payload, `&str`-аватары, кэш превью ≤512, сжатие истории | Меньше аллокаций на кадр iced и памяти под длинные чаты. |
| Сайт | Удалены неиспользуемые реакции, версии `?v=` подняты | Чище DOM/JS, свежие ассеты сразу после обновления сервера. |

## 5. Остаточные риски и план следующих работ

1. **Подпись/нотаризация**: ad-hoc подпись с стабильным requirement — шаг
   вперёд, но не Developer ID/notarization. Для распространения в интернете
   нужен Apple Developer ID + notarization; Windows — Authenticode.
2. **Keychain ACL (D-7)**: перейти на `SecItemAdd`/`SecItemCopyMatching` с
   доступом по designated requirement, мигрировать старые `-A` записи.
3. **Сервер**: добавить rate-limit голосовых (S-9), dummy-Argon2 для логина
   (S-8), проверку прав `github-token` (S-10), подпись `android-latest.json`
   (S-11).
4. **Веб**: ужесточение CSP (`style-src` без `unsafe-inline` после выноса
   инлайн-стилей), проверка всех внешних URL, `Subresource Integrity` не
   применим к встроенной статике, но полезен при выносе на CDN (не планируется).
5. **Протокол/E2EE**: сервер по-прежнему видит метаданные (кто, когда, размер,
   участники, реакции); E2EE не покрывает метаданные и внешние файлохостинги
   (там явное предупреждение). Не обещать пользователям больше, чем даёт
   архитектура.
6. **Android**: отдельный цикл — обновить зависимости WebRTC/OkHttp, проверить
   certificate pinning для Yggdrasil, фоновые ограничения батареи; в этом
   релизе Android не менялся.
7. **Регулярный аудит**: `cargo audit`/`npm audit` (Playwright только в CI),
   fuzzing парсеров (`parse_axml_version`, WS JSON, `scan_envelope`), нагрузочный
   тест WS-фанаута и звонка на 20 участников.

## 6. Чек-лист релиза 1.0.0 (выполнено)

- [x] Desktop: экранное разрешение macOS (одноразовый сброс stale TCC +
      повторный запрос), удаление реакций звонка, keychain stdin, права 0600,
      заимствование аватаров, версия 1.0.0, metainfo/workflow/доки.
- [x] Серверы Clearnet/Yggdrasil 2.58: удаление реакций из web и WS, MIME,
      curl stdin, безопасный updater, заголовки, badge URL, `escapeHtml`,
      оптимизация `list_conversations`, `Arc<str>` broadcast, пересборка
      тега `v2.58` и релизов с Android 2.58 внутри.
- [x] Android 2.58 (81): без изменений, SHA-256 APK совпадает в серверных
      пакетах и `android-latest.json`.
- [x] Проверки: `cargo check --workspace --locked --all-targets` (arm64/x64),
      `cargo test --workspace --locked`, серверные `cargo check --locked` и
      `--locked --no-default-features`, `node --check`, smoke-тест звонков +
      unread + список чатов + voice MIME.
- [x] Артефакты Desktop 1.0.0: macOS arm64/x64 ZIP с проверкой подписи и
      `BELKA_CHECK_YGGSTACK=1`, Linux AppImage (smoke `tiny-skia`/`wgpu`,
      скриншот), Windows ZIP/MSI 1.0.0, 12 ассетов на `v1.0.0`.
