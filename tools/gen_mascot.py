"""Export Pip's parts as SVG files for the Slint build.

A port of the pose generator in design/preview.html (same paths, same numbers).
Writes:
  ui/mascot/<pose>/<part>.svg      one file per named part, all in the 120 x 130 art box
  ui/mascot/<pose>/<part>-<n>.svg  flipbook frames for the parts that rotate
  ui/mascot/tray-active.svg, tray-paused.svg   Pip's head for the tray icon
  ui/mascot/pip.slint              the Pip component that stacks the parts

The software renderer in Slint cannot rotate, so a rotating part (the waving arm,
the rocking torso) is drawn at a few angles and the app flips between them.

Run from the repo root:  python tools/gen_mascot.py
"""
from pathlib import Path

INK, TEAL, PAPER, CHEEK = "#1F1A17", "#0E7C7B", "#FFFDF6", "#E2492F"
OUT = Path(__file__).resolve().parent.parent / "ui" / "mascot"


def st(w=4):
    return f'stroke="{INK}" stroke-width="{w}" stroke-linecap="round" stroke-linejoin="round" fill="none"'


def foot(x, y):
    return f'<ellipse cx="{x}" cy="{y}" rx="7" ry="4" fill="{INK}"/>'


EYES = {
    "open": f'<ellipse cx="50" cy="50" rx="3" ry="4" fill="{INK}"/><ellipse cx="66" cy="50" rx="3" ry="4" fill="{INK}"/>',
    "happy": f'<path d="M46 51 Q50 45 54 51" {st(2.5)}/><path d="M62 51 Q66 45 70 51" {st(2.5)}/>',
    "closed": f'<path d="M46 49 Q50 53 54 49" {st(2.5)}/><path d="M62 49 Q66 53 70 49" {st(2.5)}/>',
    "up": f'<ellipse cx="50" cy="46" rx="3" ry="4" fill="{INK}"/><ellipse cx="66" cy="46" rx="3" ry="4" fill="{INK}"/>',
}
MOUTHS = {
    "smile": f'<path d="M51 63 Q58 70 65 63" {st(2.5)}/>',
    "o": f'<ellipse cx="58" cy="65" rx="3" ry="3.5" fill="{INK}"/>',
    "flat": f'<path d="M53 65 L63 65" {st(2.5)}/>',
}
CHEEKS = (f'<ellipse cx="43" cy="59" rx="4" ry="2.5" fill="{CHEEK}" opacity="0.85"/>'
          f'<ellipse cx="73" cy="59" rx="4" ry="2.5" fill="{CHEEK}" opacity="0.85"/>')
SPROUT = (f'<path d="M58 26 Q56 17 60 11" {st(2.5)}/>'
          f'<path d="M60 12 Q66 2 77 6 Q71 16 60 12 Z" fill="{TEAL}" stroke="{INK}" stroke-width="2" stroke-linejoin="round"/>')

LEGS = {
    "leg-left": f'<path d="M50 90 L47 111" {st()}/>{foot(44, 113)}',
    "leg-right": f'<path d="M66 90 L69 111" {st()}/>{foot(72, 113)}',
}
ARM_LEFT_DOWN = f'<path d="M33 66 Q25 76 24 88" {st()}/>'
ARM_RIGHT_DOWN = f'<path d="M83 66 Q91 76 92 88" {st()}/>'


def curl(cx, cy):
    return (f'<path d="M{cx - 8} {cy + 2} A8 8 0 1 1 {cx + 6} {cy + 5}" {st(2.5)}/>'
            f'<path d="M{cx + 1} {cy + 6} L{cx + 6} {cy + 5} L{cx + 5} {cy}" {st(2.5)}/>')


# Each pose: legs, arms (name -> (svg, "back" | "front")), eyes, mouth, tilt, motion marks.
POSES = {
    "wave": dict(
        arms={"arm-left": (ARM_LEFT_DOWN, "back"),
              "arm-right": (f'<path d="M83 62 Q98 50 100 32" {st()}/><circle cx="100" cy="29" r="4" fill="{INK}"/>', "back")},
        eyes="happy", mouth="smile", tilt=0,
        motion=f'<path d="M106 20 Q112 26 110 34" {st(2)}/><path d="M92 18 Q90 12 94 8" {st(2)}/>'),
    "walk": dict(
        legs={"leg-left": f'<path d="M50 90 L40 109" {st()}/>{foot(37, 111)}',
              "leg-right": f'<path d="M66 90 L77 108" {st()}/>{foot(80, 110)}'},
        arms={"arm-left": (f'<path d="M33 66 Q24 72 22 84" {st()}/>', "back"),
              "arm-right": (f'<path d="M83 66 Q94 74 100 82" {st()}/>', "back")},
        eyes="open", mouth="smile", tilt=5,
        motion=f'<path d="M12 100 L22 100" {st(2)}/><path d="M8 92 L18 92" {st(2)}/>'),
    "chin-tuck": dict(
        arms={"arm-left": (ARM_LEFT_DOWN, "back"),
              "arm-right": (f'<path d="M84 68 Q86 80 66 74" {st()}/><circle cx="64" cy="73" r="3.5" fill="{INK}"/>', "front")},
        eyes="open", mouth="flat", tilt=-5),
    "shoulder-squeeze": dict(
        arms={"arm-left": (f'<path d="M33 66 L19 74 L27 86" {st()}/>', "back"),
              "arm-right": (f'<path d="M83 66 L97 74 L89 86" {st()}/>', "back")},
        eyes="closed", mouth="o", tilt=0,
        motion=f'<path d="M20 58 Q14 64 16 70" {st(2)}/><path d="M96 58 Q102 64 100 70" {st(2)}/>'),
    "back-extension": dict(
        arms={"arm-left": (f'<path d="M34 60 L18 44 L36 29" {st()}/>', "back"),
              "arm-right": (f'<path d="M82 60 L98 44 L80 29" {st()}/>', "back")},
        eyes="up", mouth="smile", tilt=-8),
    "chest-opener": dict(
        arms={"arm-left": (f'<path d="M33 66 Q18 76 30 96" {st()}/>', "back"),
              "arm-right": (f'<path d="M83 66 Q98 76 86 96" {st()}/>', "back")},
        eyes="up", mouth="o", tilt=0,
        motion=f'<path d="M14 66 L6 62" {st(2)}/><path d="M102 66 L110 62" {st(2)}/>'),
    "neck-stretch": dict(
        arms={"arm-left": (ARM_LEFT_DOWN, "back"),
              "arm-right": (f'<path d="M84 64 Q100 38 74 30" {st()}/><circle cx="72" cy="30" r="3.5" fill="{INK}"/>', "front")},
        eyes="closed", mouth="smile", tilt=14),
    "shoulder-rolls": dict(
        arms={"arm-left": (ARM_LEFT_DOWN, "back"), "arm-right": (ARM_RIGHT_DOWN, "back")},
        eyes="open", mouth="smile", tilt=0, motion=curl(22, 44) + curl(94, 44)),
    "seated-twist": dict(
        arms={"arm-right": (f'<path d="M83 66 Q96 70 99 82" {st()}/>', "back"),
              "arm-left": (f'<path d="M34 70 Q50 84 72 76" {st()}/><circle cx="74" cy="75" r="3.5" fill="{INK}"/>', "front")},
        eyes="closed", mouth="flat", tilt=-3,
        motion=f'<path d="M24 98 Q58 118 94 98" {st(2.5)}/><path d="M88 96 L94 98 L91 104" {st(2.5)}/>'),
    "hip-flexor": dict(
        legs={"leg-left": f'<path d="M50 90 L36 98 L35 111" {st()}/>{foot(32, 113)}',
              "leg-right": f'<path d="M66 90 L86 104 L98 110" {st()}/>{foot(101, 112)}'},
        arms={"arm-left": (f'<path d="M33 66 L22 76 L34 86" {st()}/>', "back"),
              "arm-right": (f'<path d="M83 66 L94 76 L82 86" {st()}/>', "back")},
        eyes="open", mouth="smile", tilt=0),
    "snooze": dict(
        arms={"arm-left": (ARM_LEFT_DOWN, "back"), "arm-right": (ARM_RIGHT_DOWN, "back")},
        eyes="closed", mouth="flat", tilt=-4,
        motion=f'<path d="M92 22 L100 22 L92 30 L100 30" {st(2.2)}/><path d="M104 8 L110 8 L104 14 L110 14" {st(2)}/>'),
}

# Flipbook frames. Frame 0 is the drawn pose; the others add a rotation (degrees,
# clockwise, as in the preview's CSS) around a pivot.
WAVE_FRAMES = [4, 8, 12, 16]           # arm-right around the shoulder (83, 62)
ROCK_FRAMES = [-4, -2, 2, 4]           # torso (and the hand on it) around the hips (58, 90)
ROCKING = {"neck-stretch": "arm-right", "seated-twist": "arm-left"}


def svg(inner, view="0 0 120 130", size=(120, 130)):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{view}" width="{size[0]}" height="{size[1]}">'
            f'{inner}</svg>\n')


def torso(p, extra=0):
    # Parts named as in design-spec.md: misprint, body, face, sprout.
    return (f'<g id="torso" transform="rotate({p["tilt"] + extra} 58 90)">'
            f'<ellipse id="misprint" cx="62" cy="62" rx="28" ry="34" fill="{TEAL}"/>'
            f'<ellipse id="body" cx="58" cy="59" rx="28" ry="34" fill="{PAPER}" stroke="{INK}" stroke-width="3"/>'
            f'<g id="face">{EYES[p["eyes"]]}{MOUTHS[p["mouth"]]}{CHEEKS}</g>'
            f'<g id="sprout">{SPROUT}</g></g>')


def rotated(inner, deg, cx, cy):
    return f'<g transform="rotate({deg} {cx} {cy})">{inner}</g>'


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8", newline="\n")


def main():
    files = {}  # pose -> {part: [frame files]}
    for name, p in POSES.items():
        d = OUT / name
        parts = {}
        legs = p.get("legs", LEGS)
        for leg, s in legs.items():
            write(d / f"{leg}.svg", svg(f'<g id="{leg}">{s}</g>'))
            parts[leg] = [f"{leg}.svg"]
        write(d / "torso.svg", svg(torso(p)))
        parts["torso"] = ["torso.svg"]
        for arm, (s, layer) in p["arms"].items():
            write(d / f"{arm}.svg", svg(f'<g id="{arm}">{s}</g>'))
            parts[arm] = [f"{arm}.svg"]
        if "motion" in p:
            write(d / "motion.svg", svg(f'<g id="motion">{p["motion"]}</g>'))
            parts["motion"] = ["motion.svg"]

        if name == "wave":
            s = p["arms"]["arm-right"][0]
            for k, deg in enumerate(WAVE_FRAMES, 1):
                write(d / f"arm-right-{k}.svg", svg(f'<g id="arm-right">{rotated(s, deg, 83, 62)}</g>'))
                parts["arm-right"].append(f"arm-right-{k}.svg")
        if name in ROCKING:
            arm = ROCKING[name]
            s = p["arms"][arm][0]
            for k, deg in enumerate(ROCK_FRAMES, 1):
                write(d / f"torso-{k}.svg", svg(torso(p, deg)))
                parts["torso"].append(f"torso-{k}.svg")
                write(d / f"{arm}-{k}.svg", svg(f'<g id="{arm}">{rotated(s, deg, 58, 90)}</g>'))
                parts[arm].append(f"{arm}-{k}.svg")
        files[name] = (parts, {a: layer for a, (_, layer) in p["arms"].items()})

    write_tray()
    write_slint(files)


def write_tray():
    """Pip's head for the tray: heavier lines so it reads at 16 px."""
    head = (f'<ellipse cx="58" cy="59" rx="28" ry="34" fill="{PAPER}" stroke="{INK}" stroke-width="6"/>'
            f'<path d="M58 24 Q56 15 60 9" {st(5)}/>'
            f'<path d="M60 10 Q67 -1 80 4 Q73 15 60 10 Z" fill="{TEAL}" stroke="{INK}" stroke-width="4" stroke-linejoin="round"/>')
    active = (f'<ellipse cx="48" cy="54" rx="4.5" ry="6" fill="{INK}"/><ellipse cx="68" cy="54" rx="4.5" ry="6" fill="{INK}"/>'
              f'<path d="M48 69 Q58 79 68 69" {st(5)}/>')
    paused = (f'<path d="M42 53 Q48 59 54 53" {st(5)}/><path d="M62 53 Q68 59 74 53" {st(5)}/>'
              f'<path d="M51 71 L65 71" {st(5)}/>')
    view = "12 2 94 94"
    write(OUT / "tray-active.svg", svg(head + active, view, (32, 32)))
    write(OUT / "tray-paused.svg", svg(head + paused, view, (32, 32)))


SLOTS = [  # stacking order, back to front
    ("leg-left", None), ("leg-right", None),
    ("arm-left", "back"), ("arm-right", "back"),
    ("torso", None),
    ("arm-left", "front"), ("arm-right", "front"),
    ("motion", None),
]
POSE_NAMES = list(POSES)


def write_slint(files):
    def source(part, layer):
        """A ternary chain over poses (and frames) giving the image for one slot."""
        expr = '@image-url("")'
        for name in reversed(POSE_NAMES):
            parts, layers = files[name]
            if part not in parts or (layer is not None and layers.get(part) != layer):
                continue
            frames = parts[part]
            img = f'@image-url("{name}/{frames[0]}")'
            for k in range(len(frames) - 1, 0, -1):
                img = f'(root.frame == {k} ? @image-url("{name}/{frames[k]}") : {img})'
            expr = f"root.pose == Pose.{name} ? {img}\n            : {expr}"
        return expr

    lines = [
        "// Generated by tools/gen_mascot.py from design/preview.html. Do not edit by hand.",
        "",
        "export enum Pose { " + ", ".join(POSE_NAMES) + " }",
        "",
        "// Pip, drawn in a 120 x 130 box and scaled to the element's size.",
        "// `frame` picks a flipbook frame for the part that moves in this pose:",
        "//   wave: arm-right 0..4 (0 = rest, 4 = 16 degrees out);",
        "//   neck-stretch, seated-twist: torso and hand 0..4 (0 = rest, 1..4 = -4, -2, +2, +4 degrees).",
        "// `bob` moves the torso and arms down; `arms-x` spreads the arms; `arms-y` lifts them.",
        "export component Pip {",
        "    in property <Pose> pose;",
        "    in property <int> frame: 0;",
        "    in property <length> bob: 0;",
        "    in property <length> arms-x: 0;",
        "    in property <length> arms-y: 0;",
        "    property <float> unit: self.width / 120px;",
        "",
    ]
    for part, layer in SLOTS:
        dx = {"arm-left": "-root.arms-x", "arm-right": "root.arms-x"}.get(part, "0")
        moves_with_torso = part.startswith("arm") or part == "torso"
        y = "root.bob" if part == "torso" else ("root.bob - root.arms-y" if moves_with_torso else "0")
        lines += [
            f"    // {part}{' (' + layer + ')' if layer else ''}",
            "    Image {",
            f"        x: {dx} * root.unit;" if dx != "0" else "        x: 0;",
            f"        y: ({y}) * root.unit;" if y != "0" else "        y: 0;",
            "        width: root.width;",
            "        height: root.height;",
            "        image-fit: fill;",
            f"        source: {source(part, layer)};",
            "    }",
        ]
    lines.append("}")
    write(OUT / "pip.slint", "\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
