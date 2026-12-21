<p align="center">
  <img src="assets/logo.png" width="140" alt="Belka">
</p>

<h1 align="center">Belka Desktop</h1>

<p align="center">
  <strong>Windows, macOS और Linux के लिए Belka का नेटिव क्लाइंट — स्वयं होस्ट किया जाने वाला ओपन-सोर्स Discord विकल्प।</strong><br>
  एंड-टू-एंड एन्क्रिप्टेड चैट, कैमरा और स्क्रीन शेयरिंग (आवाज़ के साथ) वाली कॉल,
  वॉइस संदेश और Clearnet तथा Yggdrasil — दोनों नेटवर्क एक ऐप में।
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-native%20iced%20%E2%80%94%20no%20Electron-8a5a2b?style=flat-square" alt="Rust native">
  <img src="https://img.shields.io/badge/Windows%20%7C%20macOS%20%7C%20Linux-2b6cb0?style=flat-square" alt="Windows macOS Linux">
  <img src="https://img.shields.io/badge/Yggdrasil-built--in%20yggstack-718096?style=flat-square" alt="Yggdrasil">
  <img src="https://img.shields.io/badge/E2E-ECDH%20%2B%20AES--GCM-276749?style=flat-square" alt="E2E">
</p>

<p align="center"><a href="README.md">Русский</a> · <a href="README.en.md">English</a> · <a href="README.zh.md">中文</a> · <strong>हिन्दी</strong></p>

Belka Desktop Rust + iced में लिखा नेटिव क्लाइंट है (Electron/WebView नहीं),
Belka 2.59 सर्वर (2.58/2.57 संगत) के लिए। वर्तमान संस्करण **1.11.0**।
सभी प्लेटफ़ॉर्म डाउनलोड: <https://checklist2012.github.io/belka-yggdrasil/>।

## विशेषताएँ

- **एक ऐप में दो नेटवर्क:** Clearnet सामान्य इंटरनेट; Yggdrasil mesh नेटवर्क —
  सार्वजनिक IP या VPN की ज़रूरत नहीं। ऐप के साथ बंडल `yggstack` सिस्टम नोड/लोकल
  SOCKS5 का उपयोग करता है और ब्रांच बंद होने पर पीयर बदलकर नोड फिर बनाता है।
- **तेज़ कॉल, कम ट्रैफ़िक:** कैमरा और स्क्रीन शेयरिंग अधिकतम **30 fps** तक,
  अनुकूली बाइट बजट के साथ (कैमरा 280 KB/s, स्क्रीन 240 KB/s): पहले JPEG गुणवत्ता
  घटती है, अतिरिक्त फ्रेम छूटते हैं, स्थिर दृश्य एन्कोड नहीं होते। 60–320 ms
  अनुकूली जिटर बफर, मीडिया WebSocket का इन-प्लेस रीकनेक्ट, अलग ऑडियो/वीडियो लेन।
- **नेटिव कैप्चर:** macOS कैमरा AVFoundation (`objc2`) से (640×480/640×360,
  32BGRA या 420v/420f); स्क्रीन ScreenCaptureKit से, `CGWindowListCreateImage`
  फ़ॉलबैक सहित। Linux/Windows पर nokhwa/xcap।
- **macOS अनुमतियाँ:** स्थिर हस्ताक्षर
  `designated => identifier "space.djparkour.belka.desktop"` से TCC अनुमतियाँ
  अपडेट के बाद भी बनी रहती हैं; पुरानी Screen Recording प्रविष्टि एक बार
  `tccutil` से साफ़ होकर फिर माँगी जाती है। “आवाज़ और वीडियो” में सिस्टम
  सेटिंग्स खोलने के बटन हैं।
- **E2E एन्क्रिप्शन:** ECDH P-256, PBKDF2-SHA-256 (600,000), संदेश/मीडिया हेतु
  AES-256-GCM, प्रति-उपयोगकर्ता कुंजी पिन और स्पष्ट रीसेट।
- **सर्वर, भूमिकाएँ, मित्र, समूह:** टेक्स्ट/वॉइस चैनल, अनुमतियों व रंग वाली भूमिकाएँ,
  आमंत्रण, सार्वजनिक सर्वर, सर्वर कंसोल, बैज, संदेश प्रतिक्रियाएँ (10 इमोजी),
  फ़ाइल कार्ड, 30 सेकंड तक वॉइस संदेश, मिस्ड/समाप्त कॉल कार्ड, हर संदेश में समय।
- **इंटरफ़ेस:** तीन थीम, वर्गाकार ज्यामिति, अंतर्निहित Noto फ़ॉन्ट, वेबसाइट जैसे
  SVG आइकन, RU/EN/ZH/HI भाषाएँ।
- **सुरक्षा:** केवल HTTPS (लूपबैक छोड़कर), रीडायरेक्ट बंद, बिल्ट-इन Yggdrasil
  राउटर सर्टिफ़िकेट पिनिंग (केवल उसके पते व वैधता के लिए), बाहरी लिंक केवल
  बिना क्रेडेंशियल http(s), सीक्रेट केवल OS keyring में (macOS v2 आइटम ऐप हस्ताक्षर
  से बंधा, पुराना `-A` आइटम माइग्रेट होकर हटता है), स्थानीय SQLite 0600 (0700 डायर).
- **संसाधन दक्षता:** पुनः उपयोग RGB/JPEG बफर, 9×16 फ्रेम हस्ताक्षर, बाइट-बजट
  एन्कोडिंग, संक्षिप्त संदेश पेलोड, पहले से गणना किया समय, इतिहास संकुचन, UI में
  स्ट्रिंग उधार।

- **लोगों की खोज।** उपनाम/नाम, इमोजी अवतार (“панда”/“panda” → 🐼) और पंजीकरण नंबर `#1`, `#2`… से — वेब, Android और सर्वर 2.59 जैसा।

## स्क्रीनशॉट

<table>
  <tr>
    <td width="50%"><img src="docs/reference-screenshots/web-login.png" alt="Belka लॉगिन"><br><sub>लॉगिन: केवल उपनाम और पासवर्ड</sub></td>
    <td width="50%"><img src="docs/reference-screenshots/web-chat.png" alt="Belka चैट"><br><sub>एन्क्रिप्टेड चैट इंटरफ़ेस</sub></td>
  </tr>
  <tr>
    <td width="50%" colspan="2" align="center"><img src="docs/reference-screenshots/web-call.png" alt="Belka कॉल" width="65%"><br><sub>कॉल UI: वॉइस, कैमरा और स्क्रीन शेयरिंग — रिले या WebRTC से</sub></td>
  </tr>
</table>

## यह कैसे काम करता है

पहले लॉन्च पर **Clearnet** या **Yggdrasil** चुनें, ट्रांसपोर्ट तैयार होने पर
सर्वर चुनें (या “अपना सर्वर जोड़ें”)। सत्र, कुंजी पिन और कस्टम प्रविष्टियाँ प्रति
इंस्टेंस अलग रहती हैं। बिल्ट-इन राउटर सर्टिफ़िकेट (`assets/router_certificate.pem`,
Android जैसा ही) केवल बिल्ट-इन Yggdrasil पते और वैधता अवधि में भरोसेमंद है; बाकी
होस्ट सामान्य WebPKI व hostname जाँच का उपयोग करते हैं। Yggdrasil के लिए क्लाइंट
सिस्टम SOCKS5/`BELKA_YGGSTACK`/साथ रखा `yggstack`/`PATH` देखता है; वॉचडॉग हर 15
सेकंड जाँचता है और दो विफलताओं पर नोड फिर बनाता है।

कॉल सिग्नलिंग `/ws` से और मीडिया अलग `/voice-media/{room}` WebSocket से जाता है।
सर्वर ऑडियो (24 kHz PCM) और वीडियो (JPEG) अलग लेन में रखता है, वीडियो की केवल
नवीनतम फ्रेम; क्लाइंट VAD मौन गेट, स्थिर फ्रेम स्किप और बाइट बजट लागू करते हैं।
एडमिन द्वारा `media_transport=webrtc` चालू करने पर क्लाइंट `voice_signal` से
दोतरफ़ा WebRTC ऑडियो जोड़ता है, वीडियो/फ़ॉलबैक के लिए रिले बना रहता है।

## सुरक्षा और गोपनीयता

संदेश व मीडिया डिवाइस पर एन्क्रिप्ट होते हैं; सर्वर केवल सिफरटेक्स्ट और लिपटी
कुंजियाँ रखता है। पासवर्ड कभी सेव नहीं होता; टोकन व डिवाइस कुंजी OS keyring में
रहती हैं। macOS पर डिवाइस कुंजी सिस्टम API से v2 आइटम में लिखी जाती है (ACL
स्थिर ऐप हस्ताक्षर से बंधा), पुराना `-A` आइटम माइग्रेट होकर हट जाता है; CLI
फ़ॉलबैक सीक्रेट केवल stdin से भेजता है। स्थानीय SQLite 0600 (डायर 0700), बाहरी
लिंक केवल बिना क्रेडेंशियल `http(s)`, डिकोड सीमा 1920×1080, 32 MB, 52 KB/फ्रेम।
पूरा ऑडिट: [`docs/SUPER_PROMPT_SELF_REGRESSION_111.md`](docs/SUPER_PROMPT_SELF_REGRESSION_111.md)।

## डाउनलोड और इंस्टॉल

- **Windows:** `Belka-Windows-x86_64.zip` (पोर्टेबल) या `Belka-Windows-x86_64.msi`।
- **macOS:** `Belka-macos-arm64.zip` (Apple Silicon) या `Belka-macos-x64.zip` (Intel)।
  `Belka.app` को `/Applications` में रखें, “सिस्टम सेटिंग्स → प्राइवेसी और सुरक्षा”
  में कैमरा/माइक्रोफ़ोन/स्क्रीन रिकॉर्डिंग की अनुमति दें और Belka पुनः आरंभ करें।
- **Linux:** `Belka-x86_64.AppImage`:

```sh
sha256sum -c SHA256SUMS
chmod +x Belka-x86_64.AppImage
./Belka-x86_64.AppImage
APPIMAGE_EXTRACT_AND_RUN=1 ./Belka-x86_64.AppImage   # FUSE न हो तो
```

## स्रोत से बिल्ड

```sh
sudo apt-get install -y libasound2-dev libwayland-dev libxkbcommon-dev libdbus-1-dev \
  libopus-dev libpipewire-0.3-dev libxcb-randr0-dev libclang-dev libgbm-dev libegl-dev nasm
cargo build --locked --release -p belka-desktop
cargo test --locked -p belka-media -p belka-desktop
```

Yggdrasil के लिए निश्चित कमिट `dd5b2b2356da8dd8330ccdf6e9f6a83eef24ff63` से
`yggstack` बनाएँ और `belka-desktop` के पास रखें या `BELKA_YGGSTACK` सेट करें।
AppImage पैकेजिंग `packaging/appimage/build.sh` में, CI व macOS हस्ताक्षर
`.github/workflows/desktop.yml` में हैं।

## रिपॉज़िटरी मैप

- `crates/app` — iced UI, स्टेट, सेटिंग्स, कॉल, keyring/SQLite, Yggdrasil।
- `crates/media` — कैमरा/स्क्रीन कैप्चर, JPEG बजट पाइपलाइन, ऑडियो, जिटर, Relay।
- `crates/api` — HTTP/WS क्लाइंट, TLS पिनिंग, SOCKS/प्रॉक्सी, मीडिया टिकट।
- `crates/crypto`, `crates/protocol`, `crates/webrtc` — E2E, प्रोटोकॉल, WebRTC।
- `assets/`, `packaging/`, `docs/` — संसाधन, पैकेजिंग, दस्तावेज़ व ऑडिट।

MIT लाइसेंस; तृतीय-पक्ष सूचनाएँ `packaging/appimage/` में हैं।
