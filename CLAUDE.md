# HealthPopup

A Windows 11 tray app (Rust + Slint) that reminds one desk worker to stand up every 30 min and do a small posture exercise every 20 min, via a small popup with the mascot Pip.

## Read before changing anything

- `PRODUCT.md`: behaviour rules, users, constraints. **Wins on behaviour.**
- `docs/design-spec.md`: colours, type, sizes, all copy, Pip's part names, motion values. **Wins on look, copy and motion.**
- `design/preview.html`: the visual reference; Pip's SVG pose generator (JS) is the source of the mascot art.
- `docs/PLAN.md`: original plan, research links and file layout. **Out of date** on popup size, the hover reveal strip, the combined popup and the "Stop if anything hurts" safety line. Where it disagrees with `PRODUCT.md` or `design-spec.md`, those two win.

## Hard rules

- Footprint: idle under 10 MB RAM and ~0% CPU (release build). Destroy the popup window after it hides; no polling loops, no looping animations.
- The popup never steals focus and leaves on its own.
- No medical claims, no invented proof, no streaks or guilt.
- Keep the "Made with Slint" credit in Settings (licence requirement).

## Commands

- `cargo test`: scheduler unit tests (fake clock).
- `cargo run --release -- --demo`: second-scale intervals for checking real popups.
