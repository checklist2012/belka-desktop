# Belka Desktop 0.4.2

- The default Yggdrasil router certificate (`router_certificate.pem`, matching
  the Android app) is now built into the client. It is pinned only for the
  built-in Yggdrasil address and checked for validity, so Yggdrasil connects
  without TLS verification errors or manual certificate selection.
- The connection UI is simplified to match Android: a network chooser, grouped
  server selection, an **Add your server** dialog with Clearnet/Yggdrasil
  choices, and **Go back to instances** on login. The manual SOCKS5, proxy, CA
  file, custom name and advanced connection fields were removed; old saved
  connection overrides are ignored.
- The first network choice now opens the server picker once the transport is
  ready, and clicking a server connects immediately. Clearnet → Yggdrasil
  fallback, cached Yggdrasil failover and transport reuse still work
  automatically.
- **Settings → Connection** shows the current network and instance with
  **Switch to Clearnet/Yggdrasil** and **Switch instance** actions, a call
  guard, and a localized switch confirmation.
- Passwordless session restoration is automatic through the OS keyring, with
  the same account/public-key validation and sign-out behavior, without the
  extra login checkbox.
- macOS x64 builds explicitly use deployment target 11.0 so the binary links
  CoreMedia normally and passes its bundled-`yggstack` startup check.
- The client continues to use the Belka 2.56 server and native iced UI.

Windows packages are unsigned. macOS packages are ad-hoc signed and are not
notarized. See `ALL_SHA256SUMS` for the packaged binaries and
[`FEATURE_PARITY.md`](docs/FEATURE_PARITY.md) for platform limitations.
