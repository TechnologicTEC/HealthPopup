# HealthPopup design spec (from Figma)

Figma file: https://www.figma.com/design/e4fYayqZKZFRsv6u3M8oKI

> **Note (compact revision):** The popup was made shorter and Snooze/Done moved onto the card. This revision lives in `design/preview.html`, which is now the source of truth for the popup. The Figma file still shows the older, taller popup, because the Figma Starter plan's 20-calls-a-month MCP allowance ran out. Sync Figma to this spec when calls are available.

Direction: a 1950s public-information cartoon. A flat colour field per reminder, two print inks, and Pip the mascot printed slightly off-register.

## Colour (Figma variables: "HealthPopup colour")

| Token | Hex | Use |
|---|---|---|
| field/stand | #F3C12B | Stand-up and combined popups, settings header |
| field/exercise | #BFE3D3 | Exercise popups |
| ink/press | #1F1A17 | All text, linework, timer rule, primary button |
| ink/teal | #0E7C7B | Pip's off-register fill, sprout leaf, toggles on |
| paper | #FFFDF6 | Pip's body, chips, settings panels |
| accent/cheek | #E2492F | Pip's cheeks only |
| surface/settings | #F2F4F0 | Settings window background |
| line/subtle | #D9D2C2 | Settings panel borders and dividers, toggles off |

## Type

Jost throughout (OFL, embedded in the exe).

| Style | Weight | Size / line height |
|---|---|---|
| Popup/Headline | Bold | 18 / 22, -1% tracking |
| Popup/Body | Medium | 13 / 18 |
| Popup/Chip | SemiBold | 12 / 15 |
| Popup/Button | SemiBold | 12.5 / 16 |
| Popup/Fine | Regular | 11 / 14 (80% opacity) |
| Settings/Title | Bold | 20 / 24 |
| Settings/Section | SemiBold | 15 / 20 |
| Settings/Row | Regular | 14 / 20 |
| Settings/Value | Medium | 14 / 20 |

## Popup

- **Size and placement:** 380 px wide. Height is 107 px when the body fits on one line and 123 px when it wraps to two. All exercise popups are 123 px. It sits 16 px from the top and right edges of the work area of the monitor in use.
- **Card:** radius 14. The shadow is "Popup/Lift": 0 8 24 at 22% ink, plus 0 1 3 at 12% ink.
- **Content row:**
  - Padding is 12 top and bottom, 10 left, 16 right. Gap is 10 and items are vertically centred.
  - Pip sits at 0.62 scale (74 x 80).
- **Copy column (top to bottom):**
  - **Title row:** the headline, plus the reps chip on exercises (gap 8).
  - **Body:** 2 px below the title row, at most two lines.
  - **Actions row:** 8 px below the body, gap 6. It holds the safety line on exercises ("Stop if anything hurts or tingles.", which fills the free width), then **Snooze** (ghost pill, 1.5 px ink outline) and **Done** (ink pill, paper text). The buttons are always visible; there is no reveal. Button padding is 5/12. Snooze's tooltip reads "Remind me again in 10 minutes".
- **Timer:** a 3 px ink rule along the bottom edge. Its width is the remaining fraction of the display time. It drains linearly and pauses while hovered (35% opacity).
- **Buttons:** pressing scales them to 0.97 over 160 ms. Hover tints them with 8% ink.
- **Snoozed toast:** a mustard pill with sleeping Pip at 38 x 41 and "Back in 10 minutes." It shows for 2 s.

## Copy

| Popup | Headline | Body | Chip |
|---|---|---|---|
| Stand-up | Up you get. | Stand and walk around for two minutes. | (none) |
| Combined | Walk, then stretch. | Two minutes on your feet, then a few shoulder-blade squeezes. | ×10 |
| chin-tuck | Chin tuck | Slide your head straight back, chin level. Hold 2 seconds. | ×10 |
| shoulder-squeeze | Shoulder squeeze | Pull your shoulder blades together and hold 3 seconds. | ×10 |
| back-extension | Lean back | Hands behind your head, lean back over your chair, sit up tall. | ×5 |
| chest-opener | Chest opener | Clasp your hands behind you, lift your chest, look slightly up. | 20 s |
| neck-stretch | Neck stretch | Tip your ear towards your shoulder and let it hang. Swap sides. | 20 s each |
| shoulder-rolls | Shoulder rolls | Roll your shoulders up, back and down. Slowly. | ×10 |
| seated-twist | Seated twist | Sit tall and turn your chest to one side. Swap sides. | 15 s each |
| hip-flexor | Hip stretch | Step one foot back into a small lunge, tuck your hips under. | 20 s each |

## Pip (the mascot)

The Pip component set has 11 poses:
1. wave (stand-up)
2. walk (combined)
3–10. one per exercise
11. snooze

Each pose is built from named parts so Slint can animate each part on its own:
- `torso` (rotated as a unit) contains `misprint` (teal fill, offset +4,+3), `body`, `face` and `sprout`.
- The limbs are `arm-left`, `arm-right`, `leg-left` and `leg-right`.
- `motion` holds the small motion marks.

The art is drawn in a 120 x 130 box. Export each part as SVG for the Slint build.

## Motion

Reminders arrive every 20–30 minutes, so this is an occasional animation: one short moment, then stillness. Nothing loops forever, so the CPU stays at zero once the popup has settled.

| Moment | Values | Easing |
|---|---|---|
| Enter | translate-x 28 → 0 over 280 ms; opacity 0 → 1 over 200 ms | cubic-bezier(0.23, 1, 0.32, 1) |
| Pip pops in | translate-y 14 → 0, starts 80 ms after the card | spring, bounce 0.3, ~500 ms |
| Pip's pose loop | 2–3 cycles of one part, then hold still (wave: `arm-right` rotates 0 → -16°, pivot at the shoulder, 300 ms per half-swing) | cubic-bezier(0.45, 0, 0.55, 1) |
| Timer | width 100% → 0 over the display time (default 10 s); stops while hovered | linear |
| Exit | translate-x 0 → 16 and opacity 1 → 0 over 180 ms (faster than the enter) | ease-out |
| Reduced motion (Windows "Animation effects" off) | opacity fades only, no Pip loop; the timer still drains | n/a |

Pose loops by type:
- wave: arm swings
- walk: legs alternate ±12°
- shoulder squeeze and shoulder rolls: arms
- neck stretch and seated twist: the torso rocks ±4°
- the others: a gentle 2 px torso bob

A demo of the stand-up motion is the top-level frame "Motion · stand-up popup" in Figma, with the timer compressed to 4 s.

## Settings window

- **Size:** 460 wide; the window title bar is drawn by Windows.
- **Header:** a mustard band with waving Pip and the line "Changes save as you go."
- **Reminders group:**
  - three rows, each with a stepper control (− value +)
  - stand up 30 min, posture exercise 20 min, popup stays 10 s
- **When to remind me group:**
  - only during working hours (toggle)
  - working hours 09:00 to 18:00
  - stay quiet in full-screen apps (toggle)
  - start with Windows (toggle)
- **Exercises to include:** a two-column list of checkboxes.
- **Footer:** "HealthPopup 0.1" and "Made with Slint" (licence credit).

## Tray

- **Icon:** Pip's head at 16 and 32 px, in two states: active (eyes open) and paused (eyes shut).
- **Menu:** the native Windows menu, so only the wording was designed:
  1. "Next: stand up in 12 min" (disabled status line)
  2. separator
  3. "Show an exercise now"
  4. "Pause for 1 hour"
  5. separator
  6. "Settings"
  7. "Quit HealthPopup"
