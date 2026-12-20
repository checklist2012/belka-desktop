# Belka Desktop 0.4.1

- Choose Clearnet or Yggdrasil at first launch. Belka checks the route before
  showing login and remembers the last reachable instance on each network.
- Browse named instances, add your own, and switch through **Settings →
  Connection**. Lists are refreshed in parallel and cached. Pending and active
  calls must end before a switch.
- The AppImage, Windows ZIP/MSI, and macOS app bundles include `yggstack`.
  Belka can also use an existing Yggdrasil route, reuse a working embedded node,
  and reopen an idle route after repeated probe failures.
- IPv6 instance addresses work over SOCKS5 with full certificate and IP
  subject alternative name verification.
- Opt in to passwordless session restoration using the OS keyring. Belka
  verifies the account and its public key before entering chat. Private CA
  settings apply only to the selected instance.
- Windows and macOS now use the v2.39 artwork as the application icon.
  The client continues to use the Belka 2.56 server and native iced UI.

Windows packages are unsigned. macOS packages are ad-hoc signed and are not
notarized. See `ALL_SHA256SUMS` for the packaged binaries and
[`FEATURE_PARITY.md`](docs/FEATURE_PARITY.md) for platform limitations.
