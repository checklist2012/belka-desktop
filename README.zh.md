<p align="center">
  <img src="assets/logo.png" width="140" alt="Belka">
</p>

<h1 align="center">Belka Desktop</h1>

<p align="center">
  <strong>Belka 原生桌面客户端（Windows、macOS、Linux）——可自行部署的开源 Discord 替代品。</strong><br>
  端到端加密聊天、带摄像头和屏幕共享（含声音）的通话、语音消息，
  以及 Clearnet 与 Yggdrasil 双网络，全部集成在一个应用中。
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-native%20iced%20%E2%80%94%20no%20Electron-8a5a2b?style=flat-square" alt="Rust native">
  <img src="https://img.shields.io/badge/Windows%20%7C%20macOS%20%7C%20Linux-2b6cb0?style=flat-square" alt="Windows macOS Linux">
  <img src="https://img.shields.io/badge/Yggdrasil-built--in%20yggstack-718096?style=flat-square" alt="Yggdrasil">
  <img src="https://img.shields.io/badge/E2E-ECDH%20%2B%20AES--GCM-276749?style=flat-square" alt="E2E">
</p>

<p align="center"><a href="README.md">Русский</a> · <a href="README.en.md">English</a> · <strong>中文</strong> · <a href="README.hi.md">हिन्दी</a></p>

Belka Desktop 是用 Rust + iced 编写的原生客户端，不使用 Electron 或 WebView，
适配 Belka 2.59 服务器（兼容 2.58/2.57）。当前版本 **1.11.0**。
所有平台的下载地址：<https://checklist2012.github.io/belka-yggdrasil/>。

## 功能

- **双网络**：Clearnet 普通互联网；Yggdrasil mesh 网络无需公网 IP 或 VPN。
  内置 `yggstack` 位于应用旁，可复用系统节点/本地 SOCKS5，并在分支失效时
  异步轮换节点并重建连接。
- **更快且节省流量的通话**：摄像头和屏幕共享最高 **30 帧/秒**，并受自适应
  字节预算约束（摄像头 280 KB/s，屏幕 240 KB/s）：先降低 JPEG 质量，再跳过
  多余帧，静态画面不编码（900 ms 保活）。音频 60–320 ms 自适应抖动缓冲，
  媒体 WebSocket 原地重连，音视频独立通道。
- **原生采集**：macOS 摄像头通过 `objc2` 使用 AVFoundation（640×480/640×360、
  32BGRA 或 420v/420f），屏幕使用 ScreenCaptureKit 并支持
  `CGWindowListCreateImage` 回退；Linux/Windows 使用 nokhwa/xcap。
- **macOS 权限**：使用稳定的
  `designated => identifier "space.djparkour.belka.desktop"` 签名，使 TCC 权限
  跨更新保留；过期的屏幕录制授权会通过 `tccutil` 自动重置一次并重新请求。
  “声音与视频”设置中有打开系统摄像头/屏幕录制权限面板的按钮。
- **端到端加密**：ECDH P-256、PBKDF2-SHA-256（600,000 次）、消息与媒体
  AES-256-GCM，按用户固定公钥并可显式重置。
- **完整聊天与社区**：服务器、频道、角色权限与颜色、好友、群组、邀请、
  公开服务器、服务器控制台、艺术家/赞助者徽章、消息回应（10 种表情）、
  文件卡片、30 秒语音消息、嵌入式未接/已结束通话卡片、每条消息显示时间。
- **界面**：三套主题、方形几何选项、内置 Noto 字体、网站同款 SVG 图标、
  俄/英/中/印四语言。
- **安全**：仅 HTTPS（本机回环除外）、禁止重定向、内置 Yggdrasil 路由器证书
  固定（仅限其地址与有效期）、外部链接仅允许无凭据 http(s)、密钥只存系统
  keyring（macOS v2 条目绑定应用签名并迁移旧 `-A` 条目）、本地 SQLite
  位于 0700 目录且权限 0600。
- **资源效率**：复用 RGB/JPEG 缓冲、9×16 帧签名、字节预算编码、精简消息
  载荷、预计算时间戳、历史压缩与 UI 字符串借用。

- **用户搜索。** 支持昵称/姓名、表情头像（“панда”/“panda” → 🐼）和注册编号 `#1`、`#2`…，与网页、Android 和 2.59 服务器一致。

## 截图

<table>
  <tr>
    <td width="50%"><img src="docs/reference-screenshots/web-login.png" alt="Belka 登录"><br><sub>登录界面：仅需昵称与密码</sub></td>
    <td width="50%"><img src="docs/reference-screenshots/web-chat.png" alt="Belka 聊天"><br><sub>端到端加密聊天界面</sub></td>
  </tr>
  <tr>
    <td width="50%" colspan="2" align="center"><img src="docs/reference-screenshots/web-call.png" alt="Belka 通话" width="65%"><br><sub>通话界面：语音、摄像头和屏幕共享，通过中继或 WebRTC</sub></td>
  </tr>
</table>

## 工作原理

首次启动选择 **Clearnet** 或 **Yggdrasil**，等待传输就绪后选择服务器
（或“添加自己的服务器”）。会话、密钥固定和自定义条目按实例隔离。内置路由器
证书（`assets/router_certificate.pem`，与 Android 相同）仅对内置 Yggdrasil
地址且在校期内受信；其他主机使用系统 WebPKI 与主机名校验。Yggdrasil 会先检测
系统 SOCKS5 路由，再使用 `BELKA_YGGSTACK`/同目录 `yggstack`/`PATH`；看门狗每
15 秒探测一次，连续两次失败后重建，并在备用路由与快速内置重建之间竞速。

通话信令走 `/ws`，媒体走独立的 `/voice-media/{room}` WebSocket。服务器分离
音频（24 kHz PCM）与视频（JPEG）通道，视频只保留最新帧；客户端启用 VAD 静音
门控、静态帧跳过与字节预算。管理员开启 `media_transport=webrtc` 时，客户端
通过 `voice_signal` 协商双向 WebRTC 音频，同时保留中继用于视频/兼容/回退。

## 安全与隐私

消息和媒体在设备端加密，服务器只保存密文与包裹密钥；密码不保存，令牌和设备
密钥在系统 keyring 中。macOS 设备密钥通过系统 API 写入 v2 条目（ACL 绑定稳定
应用签名），旧 `-A` 条目在成功迁移后删除；命令行回退只通过 stdin 传密钥。
本地 SQLite 权限 0600（目录 0700），外部链接仅允许无凭据 `http(s)`，解码限制
为 1920×1080、32 MB、单帧 52 KB。完整审计见
[`docs/SUPER_PROMPT_SELF_REGRESSION_111.md`](docs/SUPER_PROMPT_SELF_REGRESSION_111.md)。

## 下载与安装

- **Windows**：`Belka-Windows-x86_64.zip`（便携）或 `Belka-Windows-x86_64.msi`。
- **macOS**：`Belka-macos-arm64.zip`（Apple Silicon）或 `Belka-macos-x64.zip`（Intel）。
  将 `Belka.app` 放入 `/Applications`，在“系统设置 → 隐私与安全性”中允许
  摄像头/麦克风/屏幕录制，然后重启 Belka。
- **Linux**：`Belka-x86_64.AppImage`：

```sh
sha256sum -c SHA256SUMS
chmod +x Belka-x86_64.AppImage
./Belka-x86_64.AppImage
APPIMAGE_EXTRACT_AND_RUN=1 ./Belka-x86_64.AppImage   # 无 FUSE 时
```

## 从源码构建

```sh
sudo apt-get install -y libasound2-dev libwayland-dev libxkbcommon-dev libdbus-1-dev \
  libopus-dev libpipewire-0.3-dev libxcb-randr0-dev libclang-dev libgbm-dev libegl-dev nasm
cargo build --locked --release -p belka-desktop
cargo test --locked -p belka-media -p belka-desktop
```

Yggdrasil 需要从固定提交 `dd5b2b2356da8dd8330ccdf6e9f6a83eef24ff63` 构建
`yggstack`，放在 `belka-desktop` 旁或设置 `BELKA_YGGSTACK`。AppImage 打包脚本在
`packaging/appimage/build.sh`，CI 打包与 macOS 签名在 `.github/workflows/desktop.yml`。

## 仓库结构

- `crates/app` — iced 界面、状态、设置、通话、keyring/SQLite、Yggdrasil。
- `crates/media` — 摄像头/屏幕采集、JPEG 预算管线、音频、抖动缓冲、Relay。
- `crates/api` — HTTP/WS 客户端、TLS 固定、SOCKS/代理、媒体票据。
- `crates/crypto`、`crates/protocol`、`crates/webrtc` — E2E、协议类型、WebRTC。
- `assets/`、`packaging/`、`docs/` — 资源、各平台打包、文档与审计。

MIT 许可证；第三方声明见 `packaging/appimage/`。
