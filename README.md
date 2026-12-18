# Outage Guard

A small Windows tray app that warns you before a planned power outage and then hibernates (or shuts down) your PC, so you don't lose your work.

It reads your outage schedule from [bargheman.com](https://bargheman.com), keeps a copy on your PC, and works from that copy even when the internet is down.

> **Unofficial.** This project is not affiliated with Bargh-e Man or any power company. It relies on the website's own requests, which can change at any time. Check that "Updated" in the app stays recent, and don't rely on it as your only protection for important work.

## Features

- Warning and final alarm before every outage, with your own sounds if you like
- Hibernate, shut down, or alarm only (for laptops)
- Cancel the pending hibernation or shutdown at any moment from the tray menu or the panel (and undo that)
- Frameless tray panel with light/dark themes and accent colors
- English and Persian (RTL, Vazirmatn font), with a first-run guide
- Your login is stored encrypted on your PC (Windows DPAPI) and only ever sent to bargheman.com

## Install

1. Download `OutageGuard-Setup-1.0.0.exe` from the [Releases](../../releases) page.
2. Windows may show a SmartScreen warning because the app isn't code-signed. Choose *More info > Run anyway* only if you trust this page.
3. Open the app from the tray, press **Log in**, sign in on the website window, select the power shortage plan, then your bill.
4. For hibernation to work it must be enabled in Windows: `powercfg /hibernate on` (the installer can do this for you).
5. If you use a VPN, let `bargheman.com` and `api.bargheman.com` bypass it.

## Build from source

Needs Windows, [Rust](https://rustup.rs), and [Inno Setup 6.6+](https://jrsoftware.org/isinfo.php) for the installer.

1. *(Optional)* Connection chime: if you want the same sound as the official build, download *New Notification 010* by Universfield from Pixabay and save it as `chime.mp3` next to `Cargo.toml`. It isn't in this repository because Pixabay's license doesn't allow redistributing the file on its own. Without it, a built-in tone (`chime.wav`) is used.
2. `cargo build --release`
3. For the installer, put Microsoft's [WebView2 Evergreen Bootstrapper](https://developer.microsoft.com/microsoft-edge/webview2/) (`MicrosoftEdgeWebview2Setup.exe`) next to `installer.iss` and compile it.

The built-in fallback tone is `chime.wav`; `python tools/make_chime.py --help` regenerates it with a different pitch or length.

## Privacy

Nothing is sent anywhere except to bargheman.com. A diagnostics log is kept in `%LOCALAPPDATA%\OutageGuard\log.txt` and never contains your login.

## Credits

The notification chime was synthesized for this project. Designed and tested by the repository owner. The code was written with [Claude](https://claude.ai), an AI assistant made by Anthropic.
Font: [Vazirmatn](https://github.com/rastikerdar/vazirmatn) (SIL Open Font License, see `Vazirmatn-OFL.txt`).

## License

MIT, see `LICENSE`. No warranty.
