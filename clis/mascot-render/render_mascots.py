"""Render the Rendered mascot set with Blender and write its webp layers and the layer module the app imports."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

MASCOTS = ("pip", "bolt", "wisp", "brew", "sprout")
SKIN = Path("frontend/libraries/skin")
SCRIPT = SKIN / "blender/mascots.py"
ASSETS = SKIN / "assets/mascots/rendered"
MODULE = SKIN / "src/core/mascot/renderedLayers.ts"
BLENDER = "/Applications/Blender.app/Contents/MacOS/Blender"


def ident(mascot, layer):
    return f"{mascot}_{layer.replace('-', '_')}"


def layers(root):
    return {m: sorted(p.stem for p in (root / ASSETS / m).glob("*.webp")) for m in MASCOTS if (root / ASSETS / m).is_dir()}


def module(found):
    imports = [f"import {ident(m, l)} from '../../../assets/mascots/rendered/{m}/{l}.webp';" for m, ls in found.items() for l in ls]
    rows = ["  " + m + ": { " + ", ".join(f"'{l}': {ident(m, l)}" for l in ls) + " }," for m, ls in found.items()]
    return "\n".join([
        '/// <reference path="./webp.d.ts" />',
        "// Generated from blender/mascots.py's part renders: every layer fills the rig's 100 x 100 box.",
        "", *imports, "",
        "/** A bundled image: a module id on iOS and Android, a URL on web. */",
        "export type LayerSource = number | string;", "",
        "export const RENDERED_LAYERS: Record<string, Record<string, LayerSource>> = {", *rows, "};", ""])


def render(root, only, size):
    blender = os.getenv("WF_BLENDER", BLENDER)
    if not shutil.which(blender):
        raise SystemExit(json.dumps({"ok": False, "error": f"Blender not found at {blender}; set WF_BLENDER"}))
    picked = [only] if only else list(MASCOTS)
    with tempfile.TemporaryDirectory() as out:
        for mascot in picked:
            subprocess.run([blender, "-b", "--factory-startup", "-P", str(root / SCRIPT), "--", "--out", out,
                            "--parts", "--only", mascot, "--size", str(size)], check=True, stdout=sys.stderr)
            target = root / ASSETS / mascot
            target.mkdir(parents=True, exist_ok=True)
            for png in sorted((Path(out) / mascot).glob("*.png")):
                subprocess.run(["cwebp", "-quiet", "-q", "82", "-alpha_q", "90", str(png), "-o",
                                str(target / (png.stem + ".webp"))], check=True)
    return picked


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--only", choices=MASCOTS)
    parser.add_argument("--size", type=int, default=512)
    parser.add_argument("--check", action="store_true", help="compare the layer module with the layers on disk; renders nothing")
    args = parser.parse_args()
    root = args.root.resolve()
    rendered = [] if args.check else render(root, args.only, args.size)
    found = layers(root)
    text = module(found)
    current = (root / MODULE).read_text() if (root / MODULE).exists() else ""
    if args.check:
        ok = text == current
        print(json.dumps({"ok": ok, "module": str(MODULE), "layers": sum(map(len, found.values())),
                          **({} if ok else {"error": "renderedLayers.ts differs from the layers on disk: run wf content render-mascots"})}))
        return 0 if ok else 1
    (root / MODULE).parent.mkdir(parents=True, exist_ok=True)
    (root / MODULE).write_text(text)
    size = sum(p.stat().st_size for p in (root / ASSETS).rglob("*.webp"))
    print(json.dumps({"ok": True, "rendered": rendered, "layers": sum(map(len, found.values())), "bytes": size}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
