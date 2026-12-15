# HealthPopup

A tiny Windows tray app that nudges you to stand up and walk every 30 minutes, and to do a short posture exercise every 20 minutes. Each reminder is a small popup in the top-right corner, with a friendly mascot called Pip, that slides away on its own after about ten seconds. It never takes keyboard focus.

Built natively in Rust with [Slint](https://slint.dev) so it stays light on RAM and CPU while it runs all day.

> These reminders are general wellbeing prompts, not medical advice. Stop any movement that hurts, or causes numbness or tingling.

## Download

[![Download HealthPopup for Windows](https://img.shields.io/badge/Download-HealthPopup%20for%20Windows-0E7C7B?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/TechnologicTEC/HealthPopup/releases/latest/download/HealthPopup-Setup.exe)

1. Click the button above to download `HealthPopup-Setup.exe` (about 6 MB).
2. Run it. It installs just for you, so it doesn't need admin rights.
3. Leave "Start HealthPopup when I sign in to Windows" ticked if you want it to start by itself every day.

HealthPopup then runs in the tray, near the clock. Right-click Pip's head there for Settings, Pause or Quit. To uninstall, go to Settings → Apps → Installed apps.

**"Windows protected your PC":** the installer isn't code-signed, so Windows SmartScreen may show this warning. Click **More info**, then **Run anyway**.

Every version is on the [Releases page](https://github.com/TechnologicTEC/HealthPopup/releases). Made for Windows 11, 64-bit.

## Footprint

Release build, Windows 11, 1920 × 1080 at 125%. "RAM" is the private working set, the figure Task Manager shows in its Memory column.

| State | RAM | CPU |
|---|---|---|
| Idle, tray icon only | **1.1–1.6 MB** | **0%** (48 ms of CPU time in a 10-minute idle run, nearly all of it at startup) |
| Popup on screen | 2.6–2.9 MB | about 3% of one core averaged over the popup's 10 s; up to about 10% during the entrance |
| Idle again after popups | 2.3 MB | 0% |

The targets were under 10 MB idle and about 0% CPU. Counting the Windows libraries it shares with other programs, the working set is about 14 MB idle and 20 MB with a popup showing. The exe is 10 MB, and the installer is 6 MB.

What keeps it small:
- It uses Slint's software renderer, so it never loads a GPU driver.
- Each popup window is destroyed after it leaves.
- Nothing loops forever. A 40 ms timer runs only while a popup is on screen. At other times, the only work is a check every 20 seconds for idle time and the clock.

## Using it

- **Tray menu:**
  - the next reminder ("Next: stand up in 12 min")
  - Show an exercise now
  - Pause for 1 hour / Resume reminders
  - Settings
  - Quit
- **Popup:** Done closes it. Snooze brings the same reminder back in 10 minutes. Hovering pauses the timer line along the bottom.
- **It stays quiet:**
  - while a full-screen app, game, video or presentation is running (it shows once that ends)
  - while the screen is locked
  - outside working hours, if you turn that on
  - after you have been away from the keyboard and mouse for 5 minutes or more: both timers restart when you come back
- **When both fall due together:** the stand-up shows, and the exercise moves back 5 minutes.
- **Settings:** saved as you change them to `%APPDATA%\HealthPopup\settings.json`. To change a working-hours time, click it for 30 minutes later, right-click it for earlier, or use the mouse wheel.
- **Animation effects:** with Windows "Animation effects" turned off, popups only fade and Pip stays still. The timer line still drains. To try this without changing the Windows setting, set `HEALTHPOPUP_REDUCED_MOTION=1` before starting the app.

## Building

You need Rust (stable, MSVC) and the Visual Studio 2022 Build Tools with the C++ workload.

```powershell
cargo test                       # scheduler, settings and motion tests
cargo run --release -- --demo    # intervals in seconds: an exercise at 20 s, a stand-up at 30 s
cargo run --release -- --settings
```

`--demo` turns every minute of the schedule into a second. The idle reset stays at a real 5 minutes.

### Installer

To build the installer yourself (most people should use the [Download](#download) button instead):

```powershell
winget install JRSoftware.InnoSetup
.\installer\build.ps1
```

This writes `installer\Output\HealthPopup-Setup-0.1.0.exe`. It is a per-user install, so it needs no admin rights:
- It installs to `%LOCALAPPDATA%\Programs\HealthPopup`.
- It adds Start menu shortcuts, and can optionally add the HKCU Run entry that starts the app with Windows.
- Uninstalling stops the app, removes its Run entry and deletes its settings.

To publish a new version, raise the version in `Cargo.toml`, `AppVersion` in `installer/healthpopup.iss` and `VERSION` in `src/main.rs` (shown in Settings), build, then attach the installer to a GitHub release under the name `HealthPopup-Setup.exe`. Keeping that name means the Download button always points at the newest release:

```powershell
Copy-Item installer\Output\HealthPopup-Setup-0.2.0.exe HealthPopup-Setup.exe
gh release create v0.2.0 HealthPopup-Setup.exe --title "HealthPopup 0.2.0" --notes "What changed"
```

## How it is put together

| Path | What it is |
|---|---|
| `src/scheduler.rs` | When to show what. Pure logic on an injectable clock, unit-tested. |
| `src/popup.rs` | Shows a popup or the snoozed toast, drives the timer line and Pip's pose loop, and destroys the window afterwards. |
| `src/winapi.rs` | Idle time, the full-screen check, focus-free popup windows, the work area and DPI, the Run key, and the single-instance lock. |
| `src/settings.rs` | The settings file. |
| `src/main.rs` | The tray, the check timer and the settings window. |
| `ui/*.slint` | The popup, the toast and the settings window, built from `docs/design-spec.md`. |
| `ui/mascot/` | Pip's parts as SVG files, generated by `tools/gen_mascot.py` from `design/preview.html`. |
| `ui/fonts/` | Jost (SIL Open Font License, see `OFL.txt`), embedded in the exe. |
| `assets/exercises.json` | The eight exercises and their copy. |
| `installer/` | The Inno Setup script and its build script. |

Slint's software renderer can move and fade parts, but it can't rotate or scale them. That affects two things:
- **Pip's movements:** the waving arm and the rocking torso are short flipbooks of pre-rotated frames, generated alongside the parts.
- **Button press:** instead of the design's 0.97 scale, the pill draws in by 1 px on each side.

## Credits

- UI toolkit: [Slint](https://slint.dev) (Royalty-free licence; "Made with Slint" appears in Settings).
- Typeface: [Jost](https://github.com/indestructible-type/Jost) by indestructible type*, under the SIL Open Font License 1.1.
