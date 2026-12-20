# Product

<!-- impeccable:product-schema 1 -->

## Platform

adaptive

Native desktop app, Windows first (Windows 11). Slint can also target macOS if the app is shared there later. It is not a web page. The UI follows desktop conventions: a tray icon, a small borderless popup and one settings window.

## Stack

Rust + Slint (native UI, no browser engine). Chosen because the app runs all day in the background and must use as little RAM and CPU as possible. Designs are made in Figma first, then rebuilt in Slint.

## Users

The primary user is the person building it: a desk worker who sits for most of the day, forgets to get up, and is worried that hunching over a desk will make their posture worse over the years. They are usually mid-task (typing, reading, in a call) when a reminder arrives. Later, the app may be shared with friends or colleagues in the same situation.

## Product Purpose

The app interrupts long sitting stretches gently.
- Every 30 minutes it reminds the user to stand up and walk around.
- Every 20 minutes it suggests one small posture exercise that can be done in the chair or in a small space.

Success means the user actually gets up and does the exercises across a working day, without the reminders feeling like nagging or breaking their focus.

## Positioning

It is a small, friendly companion rather than a productivity or health dashboard. There are no streaks, scores or guilt. A recurring cartoon mascot acts out each nudge, so a glance is enough to know what to do, and the popup then gets out of the way by itself.

## Operating Context

- **Placement:** the popup appears in the top-right corner of the screen, over whatever the user is working on.
- **Visible for ~10 s:** it shows for about ten seconds, then hides itself. Hovering keeps it open, and it has small Done and Snooze buttons.
- **Focus:** it must never steal keyboard focus.
- **When it stays quiet:**
  - while a full-screen app or a presentation is running
  - after the user has been away (idle for 5 minutes or more resets the timers)
- **When both fall due together** (every 60 minutes with the default intervals): the stand-up reminder shows, and the exercise is pushed back 5 minutes so the two never stack. There is no combined popup.
- **Tray menu:** pause for an hour, show an exercise now, settings, quit.

## Capabilities and Constraints

- **Stand/walk reminder:** default every 30 min, adjustable.
- **Posture exercise:** default every 20 min, adjustable.
- **The eight exercises rotate in a shuffled order:** each one shows once before any repeats, every round is in a new random order, and the same exercise never shows twice in a row (a snoozed one still comes back as itself).
  1. Chin tuck
  2. Shoulder-blade squeeze
  3. Seated back extension over the chair
  4. Chest opener
  5. Neck side stretch
  6. Shoulder rolls
  7. Seated twist
  8. Standing hip-flexor stretch
- **Settings:**
  - the intervals
  - how long the popup stays
  - working hours
  - start with Windows
  - turning individual exercises on or off
  - an About section, which must carry the "Made with Slint" credit (licence requirement)
- **Animation constraint:** Slint can only animate position, rotation, scale and opacity of parts. So the mascot must be drawn as separate parts (head, body, arms, legs) that can each be moved.
- **Footprint:** idle footprint target is under 10 MB RAM and ~0% CPU.

## Brand Commitments

- **Name:** HealthPopup (working name; "Posture Pal" also floated, undecided).
- **Mascot:** one recurring cartoon mascot across every popup, chosen by the user. It does not have to demonstrate the exercise literally; its job is to lift the mood.
- **Never AI-slop:** the user explicitly does not want the design to look generic or AI-generated.

## Evidence on Hand

- **Research behind the timing and exercise list** is in `docs/PLAN.md`, with links.
- **Medical claims:** the evidence that breaks help is moderate, and the evidence that stretching adds anything beyond the break itself is weak. So the copy must not make medical claims.
- **Nothing to invent:** there are no testimonials, user counts or other proof, and none may be invented.

## Product Principles

1. **A glance is enough:** the mascot and one line tell you what to do.
2. **Never trap the user:** the popup leaves on its own and never steals focus.
3. **Kind, not clinical:** encouraging copy, no guilt and no streak pressure.
4. **Light as air:** every design choice must be cheap to render natively.

## Accessibility & Inclusion

- The text must be readable at a glance on a small popup: comfortable size and strong contrast.
- The app respects the Windows "animation effects off" setting.
- Every exercise needs a seated or small-space option.
