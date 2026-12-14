---
version: 1
slug: "ui-popup-slint"
primary_target: "ui/popup.slint"
related_targets: ["ui/settings.slint"]
---

Scope: the reminder popup family (stand-up, exercise, combined, hover, snoozed), the settings window and the tray menu. Visitor mode: persuade. The popup's one job is to get the user out of the chair, or into one small move, within a glance.

Audience: a desk worker who is mid-task when the popup lands. The action is to stand and walk, or to do one exercise, then press Done or ignore the popup. Proof is the mascot acting out the move. Constraints:
- native Slint, with parts-based animation
- no focus steal
- about 10 s on screen
- no medical claims

## Direction contract

THESIS: A 1950s public-information cartoon card that pops up beside your work and leaves on its own. It refuses the category default: a white toast with an icon, a title and a progress ring.

OWN-WORLD: A flat committed colour field per reminder. Signal mustard means stand up; seafoam means exercise. The two print inks are warm press-black and teal. Pip, a round paper-white bean with a teal sprout, is printed slightly off-register: the teal fill sits a few px off the black linework. Jost is set in sentence case. A single ink rule is the timer.

STORY: At a glance the user sees Pip doing the move and reads one line. They either get up or hover to Done or Snooze. Nothing scolds them.

FIRST VIEWPORT: A 360x148 card in the top-right corner, 14px radius, on its colour field. Pip sits at 112px on the left, mid-pose. On the right are a 22px headline, one to two lines of cue, and a reps chip on exercises. A 3px ink rule along the bottom edge shortens as the auto-hide timer. On hover, a paper strip slides out underneath with Snooze 10 min and Done.

FORM: Public-information cartoon, my top-ranked grounded candidate, chosen as the pick card. seed:cffe26011b98ca91. Signature interaction: Pip bounces in on a short overshoot and then loops one move from the pose; the rule drains; on hover the rule stops and the strip opens.

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
