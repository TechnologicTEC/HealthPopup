# HealthPopup — desk break & posture reminder app — plan

## Context
You sit at your desk most of the day without getting up, and you're worried that hunching will make your posture worse over the years. The app is a small popup in the top-right corner that reminds you to stand and walk, and also to do short posture exercises. Each popup has a cartoon mascot to lift the mood, then disappears after a few seconds. The designs are made in Figma first, using your design skills (impeccable, frontend-design, emil-design-eng), and then built. The app has to be **as light on RAM and CPU as possible**, because it runs all day in the background. You want to share it later, so it ships as an installer.

**Your decisions:**
- **Stand/walk reminder every 30 min.**
- **Posture exercise every 20 min.**
- **Both intervals can be changed in settings.**
- **Popup behaviour:** auto-hides after about 10 s, hovering keeps it open, and it has small Done and Snooze buttons.
- **Mascot:** one recurring mascot across all popups.
- **Sharing:** packaged so you can share it later.
- **Repo:** lives in `C:\Users\tanee\Documents\HealthPopup\`, as a **private** GitHub repo.
- **GitHub connection:** through the GitHub CLI.

## Research behind the defaults and wording
- **Breaks every 30 min are best supported.** Walking about 5 min every 30 min worked best. Even 1 min every 30 min helped, and hourly walks showed no benefit ([Columbia](https://www.cuimc.columbia.edu/node/25711), [Western](https://news.westernu.ca/2023/09/study-finds-prescribed-work-breaks-can-counter-effects-of-sitting/)).
- **Taking the break matters more than the stretch.**
  - Break-prompting software helped recovery, but adding exercises gave no extra benefit ([PubMed 12718496](https://pubmed.ncbi.nlm.nih.gov/12718496/)).
  - A Cochrane review rated the evidence low-certainty ([Cochrane](https://www.cochrane.org/CD012886/OCCHEALTH_work-breaks-preventing-musculoskeletal-symptoms-and-disorders-healthy-workers)).
  - A Thai trial found active breaks cut new neck pain from 44% to 17% ([PMC9603092](https://pmc.ncbi.nlm.nih.gov/articles/PMC9603092)).
  - So the copy stays encouraging and never makes medical claims.
- **The exercises rotate**, drawn from these sources: [UTSA handout](https://www.utsa.edu/staffsenate/documents/Health-At-Your-Desk-handout.pdf), [Tom's Guide (PT)](https://www.tomsguide.com/wellness/workouts/a-physical-therapist-says-these-6-posture-exercises-are-essential-for-desk-workers-and-theyre-super-simple), [ACE](https://www.acefitness.org/resources/everyone/blog/7101/five-ways-to-improve-posture-and-mobility-at-the-office/?topicScope=article), [NASM](https://blog.nasm.org/ces/workday-boost-beat-desk-bound-posture-workout/):
  1. **Chin tuck:** slide your head straight back, chin level, hold 2 s ×10.
  2. **Shoulder-blade squeeze:** "hold a pencil between your shoulder blades," 3 s ×10.
  3. **Seated back extension:** hands behind your head, lean back over the top of the chair ×5.
  4. **Chest opener:** clasp your hands behind your back, lift and open the chest, 20 s.
  5. **Neck side stretch:** ear toward shoulder, 20 s each side.
  6. **Shoulder rolls:** 10 slow rolls backwards.
  7. **Seated twist:** 15 s each side.
  8. **Standing hip-flexor stretch:** small lunge beside the desk, 20 s each side.
  - Every popup has a quiet footer line: "Stop if anything hurts or tingles."

## Approach — native Rust + Slint (lowest RAM)
**I'm going past Tauri to a fully native app.** A Tauri popup is still a hidden Edge browser (WebView2). WebView2 starts several browser processes, at roughly 20–30 MB per window, and Tauri apps commonly sit at 30–80 MB idle ([Tauri #5889](https://github.com/tauri-apps/tauri/issues/5889), [Microsoft WebView2 perf](https://learn.microsoft.com/microsoft-edge/webview2/concepts/performance)).

**Chosen: Rust with [Slint](https://slint.dev)**, a native UI toolkit with no browser engine.
- **Idle:** just a tray icon and a sleeping timer, with no window open. **Target: under 10 MB of RAM and ~0% CPU.**
- **While a popup is showing:** a small extra amount for about 10 s, then it's freed again.
- **Build tools:** only Rust is needed (no Node).
- **Output:** a single small `.exe` (about 5–10 MB), and Slint can also build for macOS if you share it there.
- **Measured, not assumed:** no published benchmark compares Slint and Tauri head-to-head. So I measure it early (see Part 2, step 1), and if Slint misses the target I'll tell you before going further.

**Trade-off:** in Slint, animation moves image parts by position, rotation, scale and fade. It can't play arbitrary CSS keyframes. So the mascot is designed in Figma **as separate parts** (head, body, arms, legs), each exported as its own SVG, and animated by moving those parts. That works well for waves, bobs, stretches and walk cycles.

**Alternatives dropped:**
- **Tauri:** the browser engine costs RAM.
- **Electron:** ~100 MB+.
- **Python:** a runtime plus a browser.
- **C#/WPF:** the .NET runtime takes ~40 MB+.
- **Raw Win32 drawing:** about as light as Slint, but much more code for text, layout and animation, for a saving you'd never notice.

**Licence note:** Slint's free desktop licence requires a small "Made with Slint" credit, which goes in the Settings/About window. That's fine for sharing the app.

## Part 0 — Toolchain & repo
1. **Install the build tools.** These are needed on your PC only; people who install the app don't need them.
   - Rust with `winget install Rustlang.Rustup`
   - Visual Studio 2022 Build Tools with the C++ workload, which Rust needs on Windows. It takes about 3–5 GB of disk.
   - The GitHub CLI with `winget install GitHub.cli`.
   - Inno Setup, for the installer later.
2. **Set up the repo in `C:\Users\tanee\Documents\HealthPopup\`**, which is currently empty.
   - `git init` on `main`.
   - A Rust `.gitignore`, ignoring `target/`.
   - A README stub.
3. **Connect GitHub.**
   - **You** run `gh auth login` once (browser sign-in). I never handle your credentials.
   - Then I run `gh repo create HealthPopup --private --source . --remote origin --push`.
4. **Commit and push** after each finished part.

## Part 1 — Design in Figma (approval gate before any code)
1. **Check Figma access.** Your Figma account is connected but shows a **View seat on a Starter plan**. First I'll create a test file to confirm I can edit it. If I can't, you'd switch to an editable seat, or I'll work in your drafts.
2. **Create the file and a design direction.**
   - Load `figma:figma-create-new-file` and create the file "HealthPopup".
   - Load `impeccable` and `frontend-design` and write `docs/DESIGN.md` covering the palette, a characterful rounded typeface (to be embedded in the app), corner radius, shadow and motion rules.
   - It avoids the AI-slop look: no purple gradients, no glassmorphism, no emoji, no generic Inter-on-white card. My leaning is a warm paper-toned card, one confident accent colour, and a flat mascot with a little texture.
3. **Design the mascot.**
   - Start from `generate_vector_illustration`, then refine it with `use_figma` (loading the `figma:figma-use` skill first).
   - It's built from separate, named parts, ready for animating by part.
   - Poses: wave/stand-up, walking, and one per exercise (8), each loosely acting out the move.
4. **Design the frames** at about 360 px wide, anchored top-right:
   - **Stand-up popup**
   - **Exercise popup:** mascot, name, one-line cue, reps, and a thin countdown bar for the auto-hide timer.
   - **Combined popup:** for when both reminders fall due together.
   - **Hover state:** buttons visible, timer paused.
   - **Snoozed toast**
   - **Settings window**
   - **Tray menu**
5. **Design the motion.**
   - Load `figma:figma-use-motion` to animate the slide-in/out and a short part-based loop for each pose.
   - Load `emil-design-eng` to tune easing and timing so it feels calm and considered.
6. **Review and show you.**
   - Take screenshots and do a critique pass with `impeccable` and `design:design-critique`.
   - Then show you the frames. **No app code until you approve the designs.**

## Part 2 — Build (Rust + Slint)
1. **Memory spike first:** a throwaway build with just the tray icon and one Slint popup, checked in Task Manager and Resource Monitor for idle RAM and RAM while a popup shows. Then report the numbers to you.
2. **Then the real app:**

| File | Purpose |
|---|---|
| `Cargo.toml` | deps: `slint`, `tray-icon`, `windows` (Win32), `serde`/`serde_json`, `directories` |
| `src/scheduler.rs` | Pure timer logic with an injectable clock (unit-tested) |
| `src/main.rs` | Tray icon + menu, event loop, wiring |
| `src/winapi.rs` | Idle time (`GetLastInputInfo`), full-screen/presenting check (`SHQueryUserNotificationState`), no-focus-steal + always-on-top window style, top-right of the taskbar-safe work area with DPI scaling, Run-key autostart |
| `src/settings.rs` | JSON in `%APPDATA%\HealthPopup\settings.json` |
| `assets/exercises.json` | The 8 exercises: name, cue, reps, pose id (embedded at compile time) |
| `ui/popup.slint`, `ui/settings.slint` | UI + animations translated from the Figma motion (`figma:figma-implement-motion`) |
| `ui/mascot/*.svg`, `ui/fonts/*.ttf` | Exported from Figma, embedded in the exe |
| `installer/healthpopup.iss` | Inno Setup per-user installer, no admin needed |

**Behaviour rules:**
- **Two independent timers:** stand every 30 min, exercise every 20 min.
  - If both fall due within 2 min of each other (every hour), one **combined** popup shows instead.
- **Idle reset:** after 5 or more minutes without keyboard or mouse input, the app assumes you got up and restarts both timers.
- **Never interrupts:**
  - The popup doesn't steal keyboard focus.
  - It holds back during full-screen apps or presentations and shows once they end.
- **Popup behaviour:**
  - Shows for ~10 s (configurable). Hovering pauses the timer.
  - **Done** dismisses it.
  - **Snooze** brings it back in 10 min.
  - It respects Windows' "animation effects" off setting.
- **Freed after use:** the popup window is destroyed after it hides, so its memory is released. The timer thread sleeps until the next event, with no polling loop.
- **Tray menu:** Pause 1 h / Resume, "Exercise now", Settings, Quit.
- **Settings:**
  - Both intervals and how long the popup stays.
  - Working hours.
  - Start with Windows.
  - Turn individual exercises on or off.
  - The About section with the Slint credit.

## Verification
- **Unit tests** (`cargo test`) for the scheduler on a fake clock:
  - stand at 30 / exercise at 20
  - the 60-minute collision → one combined popup
  - idle reset
  - snooze
  - pause/resume
  - working hours
- **`--demo` flag** shrinks the intervals to seconds, so I can watch real popups.
- **Footprint check on the release build:** idle RAM after 1 h (target under 10 MB), RAM while a popup shows, and CPU while idle (target ~0%). The numbers go in the README.
- **Manual checks:**
  - top-right position, including with a moved taskbar
  - no focus steal (type in Notepad while a popup appears)
  - hover pauses the timer
  - no popup during a full-screen video
- **Side-by-side screenshot comparison** of the built popup against the Figma frames.
- **Installer test:** build, install, check that it starts with Windows, then uninstall cleanly. Then push to the private GitHub repo.
