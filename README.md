<p align="center">
  <img src="assets/logo.png" width="140" alt="Belka">
</p>

<h1 align="center">Belka Desktop</h1>

<p align="center">
  <strong>Нативный клиент Belka для Windows, macOS и Linux — open-source альтернативы Discord, которую вы поднимаете сами.</strong><br>
  Чаты со сквозным шифрованием, звонки с камерой и демонстрацией экрана со звуком,
  голосовые сообщения и обе сети Belka — Clearnet и Yggdrasil — в одном приложении.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-native%20iced%20%E2%80%94%20no%20Electron-8a5a2b?style=flat-square" alt="Rust native">
  <img src="https://img.shields.io/badge/Windows%20%7C%20macOS%20%7C%20Linux-2b6cb0?style=flat-square" alt="Windows macOS Linux">
  <img src="https://img.shields.io/badge/Yggdrasil-built--in%20yggstack-718096?style=flat-square" alt="Yggdrasil">
  <img src="https://img.shields.io/badge/E2E-ECDH%20%2B%20AES--GCM-276749?style=flat-square" alt="E2E">
</p>

<p align="center"><strong>Русский</strong> · <a href="README.en.md">English</a> · <a href="README.zh.md">中文</a> · <a href="README.hi.md">हिन्दी</a></p>

> **Не получается установить вручную?** Попросите своего ИИ-агента выполнить установку по этому README.
> Документ написан как буквальная инструкция: команды, ожидаемые результаты и проверки идут по шагам.

Belka Desktop — нативный клиент на Rust и iced без Electron и WebView. Он работает
с серверами Belka 2.60.1 (совместим с 2.60; старые голосовые без шифрования воспроизводятся), поддерживает Clearnet и Yggdrasil,
локальные аккаунты на каждом инстансе, E2E-переписку, серверы с каналами и ролями,
звонки, демонстрацию экрана со звуком и голосовые сообщения. Актуальная версия —
**1.12.2**. Все платформы и готовые сборки: <https://checklist2012.github.io/belka-yggdrasil/>.

## Возможности

- **Обе сети в одном приложении.** Clearnet — обычный интернет; Yggdrasil — mesh-сеть
  поверх интернета, где не нужен публичный IP и VPN. Встроенный `yggstack` лежит рядом
  с приложением, находит существующую системную ноду или локальный SOCKS5, а при
  обрыве ветки асинхронно пересобирает ноду с ротацией пиров.
- **Быстрые звонки и экономия трафика.** Камера и демонстрация экрана кодируются до
  **30 кадров/с** с адаптивным бюджетом байт (камера 280 КБ/с, экран 240 КБ/с):
  сначала снижается качество JPEG, затем пропускаются лишние кадры, статичная
  картинка не кодируется (keepalive 900 мс). Адаптивный jitter-буфер 60–320 мс,
  переподключение медиа-WebSocket без разрыва звонка, отдельные аудио/видео-полосы.
- **Нативный захват.** На macOS камера работает через AVFoundation (`objc2`) с
  выбором формата 640×480/640×360 и выводом 32BGRA/420v/420f; экран — через
  ScreenCaptureKit с fallback на `CGWindowListCreateImage`. На Linux/Windows — nokhwa/xcap.
- **Разрешения macOS без сюрпризов.** Стабильная подпись
  `designated => identifier "space.djparkour.belka.desktop"` сохраняет TCC-разрешения
  между обновлениями; устаревшая запись Screen Recording один раз автоматически
  сбрасывается через `tccutil` и запрашивается заново. В настройках «Звук и видео»
  есть кнопки перехода в системные разделы камеры и записи экрана.
- **Сквозное шифрование.** ECDH P-256, PBKDF2-SHA-256 (600 000 итераций),
  AES-256-GCM для сообщений, медиа и новых голосовых (BELKA 2.60+, ключ в E2E-сообщении), пины ключей по пользователю и явный сброс пина.
- **Серверы, роли, друзья, группы.** Текстовые/голосовые каналы, роли с правами и
  цветом, приглашения, публичные серверы, консоль сервера, значок артиста/спонсора,
  заявки и модерация.
- **Переписка как на сайте.** Ответы, реакции на сообщения (10 эмодзи), карточки
  файлов, голосовые сообщения до 30 секунд, встроенные системные карточки
  пропущенных/завершённых звонков, время в каждом сообщении.
- **Внешний вид.** Три темы, квадратная геометрия, встроенные шрифты Noto Sans/CJK/
  Devanagari/Color Emoji, канонические SVG-иконки сайта, локализация RU/EN/ZH/HI.
- **Поиск людей.** По нику/имени, эмодзи-аватарке («панда»/«panda» → 🐼) и номеру регистрации `#1`, `#2`… — как на сайте, Android и сервере 2.60.1.
- **Безопасность.** HTTPS-only (кроме локального loopback), запрет редиректов,
  пиннинг встроенного сертификата Yggdrasil-роутера (и только для его адреса и срока
  действия), проверка внешних ссылок только http/https без credentials, секреты
  только в системном keyring (на macOS — item v2 с ACL по подписи приложения,
  миграция со старого `-A`), локальная SQLite 0600 в каталоге 0700.
- **Самообновление сервера и APK.** Клиент не хранит пароль; сессия и локальный ключ
  устройства лежат в keyring, при запуске проверяются через `/me` и публичный ключ.
- **Экономия RAM/CPU.** Переиспользуемые RGB/JPEG-буферы, сигнатура кадра 9×16,
  адаптивный бюджет, компактные сообщения без шифртекста после расшифровки,
  предрасчёт времени, сжатие истории, заимствование строк в UI.

## Скриншоты

<table>
  <tr>
    <td width="50%"><img src="docs/reference-screenshots/web-login.png" alt="Экран входа Belka"><br><sub>Окно авторизации: только никнейм и пароль, без почты и телефона</sub></td>
    <td width="50%"><img src="docs/reference-screenshots/web-chat.png" alt="Чат Belka"><br><sub>Интерфейс чата: личная переписка со сквозным шифрованием</sub></td>
  </tr>
  <tr>
    <td width="50%" colspan="2" align="center"><img src="docs/reference-screenshots/web-call.png" alt="Звонок Belka" width="65%"><br><sub>Интерфейс звонка: голос, камера и демонстрация экрана; медиа идёт через релей или WebRTC</sub></td>
  </tr>
</table>

Скриншоты — эталонные кадры веб-клиента, с которым desktop следует визуальному
стилю; живые сборки публикуются в ассетах релизов.

## Как это работает

```
┌───────────────────────────── Belka Desktop (Rust/iced) ─────────────────────────────┐
│  UI (iced) ──► App state ──► Api (reqwest + rustls, cookie jar, pinning)             │
│      │              │                │                                                │
│      │              ├─ SQLite 0600   ├─ HTTPS/WSS: REST + /ws (события, сигналинг)   │
│      │              └─ keyring       └─ /voice-media/{room}: бинарный медиа-релей    │
│      │                                                                                │
│  Media crate: AVFoundation (macOS camera), xcap ScreenCaptureKit (screen),            │
│  cpal/opus (голос), JPEG-энкодер с бюджетом, адаптивный jitter, Relay                │
│                                                                                       │
│  Yggdrasil: системный SOCKS5 / BELKA_YGGSTACK / встроенный yggstack + ротация пиров   │
└───────────────────────────────────────────────────────────────────────────────────────┘
```

### Транспорт и подключение

При первом запуске выберите **Clearnet — быстрый вход** или **Yggdrasil**. После
подготовки транспорта открывается **выбор сервера** по сетям: выберите инстанс или
нажмите **Добавить свой сервер**. Вход и сессия привязаны к инстансу; при следующих
запусках Belka сама подключает последнюю доступную сеть и сервер. Если Clearnet
недоступен, пробуется Yggdrasil; если недоступен Ygg-инстанс — кэшированный
альтернативный маршрут. Активный/входящий звонок блокирует смену сети.

Встроенный сертификат роутера (`assets/router_certificate.pem`, тот же, что в
Android) доверяется только для встроенного Ygg-адреса и только пока действителен;
остальные хосты проверяются обычным WebPKI и hostname. Для Yggdrasil клиент ищет
системный маршрут/SOCKS5 (`BELKA_SYSTEM_SOCKS`, `YGGDRASIL_SOCKS`,
`127.0.0.1:1080`), затем `BELKA_YGGSTACK`/`yggstack` рядом или в `PATH`.
Watchdog проверяет узел каждые 15 секунд и пересобирает его после двух неудач;
`alternate_route` гоняет внешние маршруты против быстрой пересборки встроенной ноды.

### Звонки и медиа

Управляющий канал `/ws` несёт события, presence, сигналинг и медиа-события;
медиа идёт отдельным WebSocket `/voice-media/{room}` бинарными зашифрованными
пакетами. Сервер делит аудио (PCM 24 кГц) и видео (JPEG) на независимые полосы,
видео хранит как «последний кадр», клиенты режут тишину VAD-гейтом, пропускают
неизменные кадры и ограничивают видео бюджетом байт. При включённом администратором
`media_transport=webrtc` клиент поднимает двунаправленный WebRTC-звук через
`voice_signal` и оставляет websocket-релей для видео/совместимости/fallback.

В звонке: микрофон, звук, PTT по пробелу, камера, демонстрация экрана со звуком,
выбор устройств и монитора, шумовой гейт, громкость/мьют участников и модерация.
Входящие/исходящие звонки с 30-секундным таймаутом, плавающая кнопка «Вернуться
к звонку», групповой превью-экран.

### Безопасность и приватность

- Сообщения и медиа шифруются на устройстве; сервер хранит только шифротекст и
  обёрнутые ключи. Пароль не сохраняется, в keyring лежат токен и ключ устройства.
- На macOS ключ устройства пишется в keyring v2 через системный API (ACL привязан к
  стабильной подписи приложения); старые записи `-A` читаются и мигрируются, после
  успешной записи удаляются. В CLI-фолбэке секрет передаётся только через stdin.
- Локальная SQLite (`desktop.sqlite3`: настройки, пины, маршруты) — 0600 в каталоге
  0700. Ссылки открываются только `http(s)` без логина/пароля. Размеры кадров и
  декодирование ограничены (1920×1080, 32 МБ, 52 КБ на кадр).
- Полный аудит и остаточные риски — в [`docs/SUPER_PROMPT_SELF_REGRESSION_111.md`](docs/SUPER_PROMPT_SELF_REGRESSION_111.md)
  и [`docs/SUPER_PROMPT_SELF_REGRESSION_100.md`](docs/SUPER_PROMPT_SELF_REGRESSION_100.md).

## Скачивание и установка

Готовые сборки публикуются в [Releases](https://github.com/checklist2012/belka-linux-rust-client/releases/latest)
и на сайте загрузок <https://checklist2012.github.io/belka-yggdrasil/>:

- **Windows:** `Belka-Windows-x86_64.zip` (portable) или `Belka-Windows-x86_64.msi`
  (установка для пользователя).
- **macOS:** `Belka-macos-arm64.zip` (Apple Silicon) или `Belka-macos-x64.zip` (Intel).
  Распакуйте `Belka.app` в `/Applications`. Сборка подписана ad-hoc со стабильным
  designated requirement; при первом запуске разрешите камеру/микрофон/запись экрана
  в «Настройки → Конфиденциальность и безопасность» и перезапустите Belka.
- **Linux:** `Belka-x86_64.AppImage`:

```sh
sha256sum -c SHA256SUMS
chmod +x Belka-x86_64.AppImage
./Belka-x86_64.AppImage
# без FUSE:
APPIMAGE_EXTRACT_AND_RUN=1 ./Belka-x86_64.AppImage
```

Проверка контрольных сумм Windows/macOS: файл `ALL_SHA256SUMS` в релизе.

### Первый запуск

1. Выберите сеть: **Clearnet** или **Yggdrasil**.
2. Дождитесь подготовки транспорта и выберите сервер (или добавьте свой `https://…`).
3. Войдите или зарегистрируйтесь. Первый аккаунт на новом сервере может требовать
   код первого администратора (см. README сервера).
4. В настройках «Звук и видео» выберите микрофон, камеру, вывод звука и источник
   звука экрана; при необходимости включите шумовой гейт и PTT.
5. При проблемах с разрешениями macOS откройте «Звук и видео» → «Разрешения macOS»
   и нажмите кнопку нужного раздела системных настроек.

## Сборка из исходников

Нужны Rust (stable), C/C++ тулчейн, CMake и системные библиотеки. На Linux
(Debian/Ubuntu) установите зависимости:

```sh
sudo apt-get install -y libasound2-dev libwayland-dev libxkbcommon-dev libdbus-1-dev \
  libopus-dev libpipewire-0.3-dev libxcb-randr0-dev libclang-dev libgbm-dev libegl-dev nasm
```

Сборка текущей платформы:

```sh
cargo build --locked --release -p belka-desktop
cargo test --locked -p belka-media -p belka-desktop
```

Кросс-сборка macOS-архитектур на macOS:

```sh
CMAKE_POLICY_VERSION_MINIMUM=3.5 MACOSX_DEPLOYMENT_TARGET=11.0 \
  cargo build --locked --release -p belka-desktop --target aarch64-apple-darwin
CMAKE_POLICY_VERSION_MINIMUM=3.5 MACOSX_DEPLOYMENT_TARGET=11.0 \
  cargo build --locked --release -p belka-desktop --target x86_64-apple-darwin
```

Для Yggdrasil соберите `yggstack` из закреплённого коммита
`dd5b2b2356da8dd8330ccdf6e9f6a83eef24ff63` (`CGO_ENABLED=0 go install
github.com/yggdrasil-network/yggstack/cmd/yggstack@…`) и положите рядом с
`belka-desktop` или укажите `BELKA_YGGSTACK`. Упаковка AppImage — `sh
packaging/appimage/build.sh` (нужны `APPIMAGETOOL`, `APPIMAGE_RUNTIME`,
`YGGSTACK_BINARY`). CI-пакетинг и подпись macOS — в
`.github/workflows/desktop.yml`.

## Разработка и проверки

```sh
cargo check --workspace --locked --all-targets
cargo test --workspace --locked
cargo fmt --all -- --check   # существующий код может иметь отступления
```

Тесты крипто-пакета включают Web Crypto совместимость; API-интеграционный тест
поднимает локальный эталонный сервер. При `BELKA_WEB_CRYPTO_JS` проверяется
расшифровка сообщений Rust-клиента в Deno. Скриншоты проверяются
`python3 scripts/validate_screenshots.py`.

## Карта репозитория

- `crates/app` — iced UI, состояние, роутинг, настройки, звонки, keyring/SQLite.
- `crates/media` — захват камеры/экрана, JPEG-пайплайн, аудио, jitter, Relay,
  нативный `mac_camera.rs` (AVFoundation).
- `crates/api` — HTTP/WebSocket клиент, rustls-пиннинг, SOCKS/прокси, медиа-тикеты.
- `crates/crypto` — E2E: ECDH P-256, PBKDF2, AES-GCM, пины.
- `crates/protocol` — общие типы REST/WS-протокола Belka.
- `crates/webrtc` — двунаправленный WebRTC-звук.
- `assets/` — логотип, шрифты, канонические SVG-иконки, сертификат роутера.
- `packaging/` — AppImage/Windows MSI/иконки/лицензии yggstack.
- `docs/` — матрица паритета, аудит и супер-промты, эталонные скриншоты.

## Диагностика

- **macOS: «Нет доступа к камере/записи экрана».** Разрешите Belka в «Настройки →
  Конфиденциальность и безопасность → Камера / Запись экрана» и перезапустите
  приложение. Для Screen Recording устаревшая запись сбрасывается автоматически
  один раз; кнопки открытия разделов — в «Звук и видео».
- **Не подключается Yggdrasil.** Проверьте системный SOCKS5 или наличие `yggstack`
  рядом с приложением; лог `yggstack.log` лежит в каталоге данных Belka. Watchdog
  сам пересоберёт ноду с другой группой пиров.
- **Звонок прерывается на слабой сети.** Медиа-WebSocket переподключается сам;
  при долгом обрыве нажмите «Повторить подключение» в окне звонка. Адаптивный
  jitter-буфер сглаживает дрожание задержки, статичные кадры не шлются.
- **Обновления сервера.** Серверы Clearnet/Yggdrasil 2.60.1 совместимы с desktop
  1.12.2; при обновлении сервера перезапустите клиент, чтобы сбросить кэш списка
  серверов.

## Поддержать разработчиков Belka

- BTC: `bc1qtt67fvj2r8g9u60dxnlvp9q7h4r4cctl0ar7vp`
- ETH: `0x09a404df79d3521e6a317d8a455416e442b0a8a9`
- USDT (TRC-20): `TBz6d1yGetZfkA9a4C1KphKYtTTjnTS5Zx`

## Лицензия

MIT — см. `LICENSE`. Сторонние компоненты и лицензии: `packaging/appimage/THIRD_PARTY_NOTICES`,
`packaging/appimage/yggstack.LICENSE`, `assets/fonts/licenses/`.
