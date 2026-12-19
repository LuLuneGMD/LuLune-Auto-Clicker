<div align="center">
  <img src="assets/logo.svg" width="96" alt="" />
  <h1>RustClicker</h1>
  <p>Fast, precise and lightweight auto clicker for Windows, macOS and Linux.</p>
</div>

![Simple mode](docs/screenshots/app-simple.png)

| Advanced mode | Zones | Click points |
| --- | --- | --- |
| ![Advanced](docs/screenshots/app-advanced.png) | ![Zones](docs/screenshots/app-zones.png) | ![Points](docs/screenshots/app-points.png) |

Written in Rust (engine, OS layer) and Tauri 2 + React (interface). The interface is available in English and French. MIT licence.
The project is inspired by the features and the look of Blur AutoClicker, but all the code, design, icons, texts and sounds are original.

> [!NOTE]
> RustClicker replaces **LuLune AutoClicker**, the Electron app that used to live here. It is a new program written from scratch.
> Versions start at 3.0.0 to follow on from it. Download RustClicker from the [website](https://lulunegmd.github.io/RustClicker/#download). [LuLune AutoClicker v2.0.1](https://github.com/LuLuneGMD/RustClicker/releases/tag/v2.0.1) stays available.

## Status

| System | Builds | Automated tests | Run for real |
| --- | --- | --- | --- |
| Windows 10 / 11 | ✅ | ✅ | ✅ On a Windows 11 PC. Install, update over a running copy and uninstall were tested in an isolated folder |
| Linux | ✅ | ✅ | On a GitHub test machine (Ubuntu, X11): the `.deb` installs, the hotkey starts and stops real clicks, a zone can be drawn, the `.AppImage` updates itself. Not tried yet: Wayland, `.rpm` |
| macOS | ✅ | ✅ | On a GitHub test machine (Apple Silicon): the app installs from the DMG, the hotkey starts and stops real clicks, the app updates itself. Not tried yet: Intel Macs, the permission screens, drawing a zone |

RustClicker looks for new versions when it starts and offers to install them.

## Installation

### Windows 10 / 11

Download `RustClicker-<version>-setup.exe` and run it. No grey "Next > Next" wizard: one window, one button.

| Welcome | Options | Progress | Done |
| --- | --- | --- | --- |
| ![Welcome](docs/screenshots/installer-welcome.png) | ![Options](docs/screenshots/installer-options.png) | ![Progress](docs/screenshots/installer-progress.png) | ![Done](docs/screenshots/installer-done.png) |

- No administrator rights: it installs to `%LOCALAPPDATA%\Programs\RustClicker` (you can change this in Options).
- Start menu shortcut, plus an optional desktop shortcut and launch at login.
- Listed in Settings › Installed apps, with an uninstaller in the same style that offers to keep your settings.

![Uninstaller](docs/screenshots/installer-uninstall.png)

- Over an existing version, it updates or repairs. A running copy is closed cleanly (settings saved), then started again.
- Without installing: `RustClicker-<version>-portable.zip`. Settings, statistics and logs stay in the `Data` folder next to the executable.
- Silent install: `RustClicker-<version>-setup.exe /S` (options `/D=<folder>`, `--lang fr|en`). Silent uninstall: `uninstall.exe --uninstall /S [--keep-settings]`.

As long as the executable is not signed with a certificate, SmartScreen may show a warning on first launch ("More info › Run anyway").

### macOS 11 and later (Intel and Apple Silicon)

Open the `.dmg` and drag RustClicker to Applications.

![DMG preview](docs/screenshots/macos-dmg-preview.png)
*Preview rendered from the real DMG background, not a screenshot taken on a Mac.*

On first launch, RustClicker asks for two permissions (System Settings › Privacy & Security) and shows a screen that takes you there:
**Accessibility** to click, and **Input Monitoring** to see the hotkey while other apps are in front.

If the build is not signed with an Apple Developer ID, macOS blocks the first launch: open System Settings › Privacy & Security and click Open Anyway.

### Linux (X11 and Wayland)

- `.deb` (Debian, Ubuntu) or `.rpm` (Fedora, openSUSE): menu entry, icons and udev rule are installed for you.
- `.AppImage`: make it executable and run it. On Wayland, the app offers to install the udev rule (`/dev/uinput`) in one click, because that is the only way to send clicks there.

## What RustClicker does better

- **Measured precision, not promised precision.** The engine schedules every click against an absolute deadline (no accumulated drift) and wakes up with the system's high-resolution timer. You can measure it yourself in Settings › Developer, or with `npm run measure:cps`:

  | Requested | Measured | Error | Median delay | CPU |
  | --- | --- | --- | --- | --- |
  | 10 cps | 10.000 | 0.004% | 0.27 ms | 0.3% |
  | 50 cps | 49.997 | 0.007% | 0.21 ms | 0.2% |
  | 100 cps | 99.998 | 0.002% | 0.21 ms | 0.3% |
  | 250 cps | 249.992 | 0.003% | 0.21 ms | 1.4% |
  | 500 cps | 500.000 | 0.000% | 0.23 ms | 0.6% |
  | 1000 cps | 999.963 | 0.004% | 0.22 ms | 1.2% |

  *One Windows 11 PC, 10 s per speed, fixed interval. This measures the real scheduler and timer without sending clicks: a game or an app may handle fewer. With 35% randomness, the average stays within 0.3% over 10 s. On shared GitHub test machines, the worst error was 0.0034% on Linux and 0.14% on macOS (3 s per speed).*
- **Quiet when idle.** About 0.4% of one core when nothing is clicking (measured on Windows 11 with the window open and the snow effect off). No allocation in the click loop, at most 10 interface updates per second, and the mouse is only watched when a hotkey uses one of its buttons. The installer is 4 MB.
- **Memory: no miracle.** The Rust program itself uses about 6 MB, but the Windows web engine (WebView2) that draws the interface brings the total to about 200 MB of private memory.
- **Pause and start zones** on top of stop zones, drawn directly on the screen.
- **Click points** with their own click count and spread, captured at the cursor with a countdown.
- **Interval mode** in milliseconds, on top of clicks per second, minute, hour or day.
- **Presets** to save and recall a complete setup, and appearance profiles (a different look per page if you like).
- **Master switch**: one key that turns every hotkey on or off, handy before typing text.
- **Green dot on the icon** in the notification area (menu bar on macOS) while clicking, and a floating indicator with the time or clicks left.
- **Windows, macOS and Linux** with the same features, and each system's limits shown in the app.
- **Custom installers** and built-in updates on every system, including in-place updates for the portable version.
- **Readable**: text colour adapts to the chosen accent to keep good contrast, and animations can be reduced.

## Hotkeys and command line

Default hotkey: **Ctrl + Y** (toggle). Everything can be changed in the app, including the in-app shortcuts (pages, presets, options).

```
RustClicker --page simple|advanced|zones|points|settings   open this page
RustClicker --quit                                         close the running copy (settings saved)
RustClicker --autostart                                    launch at login (used by the system)
```

Where your data is:

| | Settings and statistics | Logs |
| --- | --- | --- |
| Windows | `%APPDATA%\RustClicker` | `%LOCALAPPDATA%\RustClicker\Logs` |
| macOS | `~/Library/Application Support/RustClicker` | `~/Library/Logs/RustClicker` |
| Linux | `~/.config/rustclicker` | `~/.local/state/rustclicker/logs` |

A `portable.txt` file next to the executable moves everything into a `Data` folder beside it.

## Limits of each system

They are also shown in the app when they apply.

| System | Limit | Why |
| --- | --- | --- |
| Windows | A program without administrator rights cannot click in an administrator window | UIPI security. The app tells you and offers to restart as administrator |
| macOS | Accessibility and Input Monitoring permissions are required | Apple's privacy protection |
| Linux X11 | Keys sent by other programs cannot always be told apart from real ones | Simulated events are not marked |
| Linux Wayland | Clicks and hotkeys go through `/dev/uinput` and `/dev/input` (udev rule) | Wayland does not let apps simulate or listen to input |
| Linux Wayland | Corners, edges and zones: Hyprland only. App filter: Hyprland and Sway | Other desktops (GNOME, KDE) share neither the cursor position nor the active app |
| Linux | The window cannot be hidden from screen captures | X11 and Wayland have no such feature |

## Feature parity with Blur AutoClicker

✅ means the feature is written for that system. "System limit" means it is impossible there, see the table above. What has really been tested is in [Status](#status).

| Blur feature | Windows | macOS | Linux | In RustClicker |
| --- | --- | --- | --- | --- |
| On / off light | ✅ | ✅ | ✅ | Title bar, dot on the icon, floating indicator |
| Left, middle and right button | ✅ | ✅ | ✅ | |
| Double click | ✅ | ✅ | ✅ | |
| Repeated key press, with upper case | ✅ | ✅ | ✅ | |
| Toggle or hold mode | ✅ | ✅ | ✅ | Plus a master switch |
| Custom hotkeys | ✅ | ✅ | ✅ | Exact modifiers, optionally ignores simulated keys |
| Speed per second, minute, hour, day | ✅ | ✅ | ✅ | Interval mode in ms |
| 500 cps cap, 1000 as an option | ✅ | ✅ | ✅ | |
| Adjustable press length | ✅ | ✅ | ✅ | Per click or held down |
| Random speed | ✅ | ✅ | ✅ | Keeps the average you asked for |
| Stop in corners and on edges | ✅ | ✅ | ✅ X11, Hyprland · system limit elsewhere | On-screen preview |
| Custom stop zones | ✅ | ✅ | ✅ X11, Hyprland · system limit elsewhere | Pause and start zones, drawn on screen |
| Stop on Alt+Tab | ✅ | ✅ (⌘+Tab) | ✅ | |
| Click or time limit | ✅ | ✅ | ✅ | Shows the time or clicks left |
| Click at a chosen position | ✅ | ✅ | ✅ | Sequence of points, clicks and spread per point |
| App filter (allow or block list) | ✅ | ✅ | ✅ X11, Hyprland, Sway · system limit elsewhere | |
| Show the stop zones | ✅ | ✅ | ✅ | |
| Stop reason | ✅ | ✅ | ✅ | |
| Floating indicator and countdown | ✅ | ✅ | ✅ | Choice of countdown formats |
| Custom sounds with trimming | ✅ | ✅ | ✅ | Six built-in sounds |
| Theme, accent colour, background image | ✅ | ✅ | ✅ | Profiles, look per page, tinted icon |
| Interface scale | ✅ | ✅ | ✅ | |
| Usage statistics | ✅ | ✅ | ✅ | 30-day chart, day streak |
| Search in settings | ✅ | ✅ | ✅ | |
| First-run setup | ✅ | ✅ | ✅ | Guides you through macOS and Linux permissions |
| Hide from screen captures | ✅ | ✅ | System limit | |
| Restart as administrator | ✅ | Not needed (Accessibility permission) | Not needed (udev rule) | |
| Notification area, launch at login | ✅ | ✅ | ✅ | |
| Built-in updates | ✅ | ✅ | ✅ AppImage, .deb, .rpm | Portable version updated in place |
| Snow from December to February | ✅ | ✅ | ✅ | Turning crystals, wind, settles on the status bar; adjustable amount, pauses out of focus |
| Diagnostic logs | ✅ | ✅ | ✅ | Automatic rotation |

## Development

You need stable Rust, Node 22 and, on Linux, the libraries listed in [ci.yml](.github/workflows/ci.yml).

```
npm ci
npm run dev            app in development mode
npm test               interface tests
npm run test:rust      Rust tests (core, OS layer, app, installer)
npm run measure:cps    real timer precision
npm run check:cross    checks the OS layer for Linux and macOS from any machine
npm run package:win    Windows installer and portable zip, in release/
npm run build          DMG (macOS) or AppImage, .deb, .rpm (Linux)
```

How the code is organised:

- `crates/core`: settings, scheduling, hotkeys, failsafes, statistics. No system calls, fully tested.
- `crates/platform`: one implementation per system behind the same traits (`InputInjector`, `HotkeyListener`, `PreciseTimer`, `CursorInfo`, `ForegroundProcess`, `ScreenInfo`).
- `src-tauri`: the app. `src`: the React interface.
- `installer`: the Windows installer (WebView2 window, app compressed with Brotli).
- `packaging`: DMG background, desktop files, udev rule and Linux post-install script.
- `website`: the project's web page, published by [static.yml](.github/workflows/static.yml). Its download buttons find the latest published RustClicker version by themselves.

**Renaming the app**: change `name` in [brand.json](brand.json), then run `npm run brand`. Windows, notification area, installers, folders and identifiers follow.

## Releasing

Anyone with write access to the repository can publish a version. Nothing has to be installed on their computer, because GitHub builds the installers for the three systems.

1. Set the new `version` in [brand.json](brand.json), run `npm run brand`, then commit and push.
2. Wait for the green tick of the CI run in the **Actions** tab.
3. Push a tag with the same number: `git tag v3.0.1`, then `git push origin v3.0.1`.
4. [release.yml](.github/workflows/release.yml) builds everything and prepares a **draft** in the **Releases** tab. If one system fails to build, no draft is created.
5. Open the draft, check the files and the notes, then click **Publish release**.

To try the packages without publishing, open **Actions › Release › Run workflow** and pick a system. The files are attached to the run.

Keys are stored in the GitHub secrets (Settings › Secrets and variables › Actions), never in the repository. Each one is optional: without it, that step is skipped.

| Secret or variable | Used for |
| --- | --- |
| `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Signing updates. Create the pair with `npx tauri signer generate -w rustclicker.key` (keep this file out of the repository) |
| Variable `UPDATER_PUBKEY` | The matching public key. Turns built-in updates on |
| `WINDOWS_CERTIFICATE` (.pfx in base64), `WINDOWS_CERTIFICATE_PASSWORD` | Authenticode signature (helps against the SmartScreen warning) |
| `APPLE_CERTIFICATE` (.p12 in base64), `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY` | Developer ID signature |
| `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` | Notarization |

## Licence

[MIT](LICENSE)
