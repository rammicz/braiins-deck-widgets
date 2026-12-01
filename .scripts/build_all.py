#!/usr/bin/env python3
"""Build and package all (or selected) Braiins Deck WASM widgets into dist/*.nar.

Usage:
    python .scripts/build_all.py
    python .scripts/build_all.py --widget openrouter-top-model --upload http://192.168.1.50
    python .scripts/build_all.py --skip-build   # only repackage already-built .wasm binaries
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

from pack_nar import NarWriter, build_widget_tree, upload_nar

ROOT = Path(__file__).resolve().parent.parent
WIDGETS_DIR = ROOT / "widgets"
DIST_DIR = ROOT / "dist"
WASM_TARGET_DIR = ROOT / "target" / "wasm32-unknown-unknown" / "release"
DEFAULT_MAINTAINER = "rammicz"


def discover_widgets(selected: list[str] | None) -> list[Path]:
    dirs = sorted(
        p for p in WIDGETS_DIR.iterdir() if p.is_dir() and (p / "manifest.json").is_file()
    )
    if not selected:
        return dirs
    wanted = set(selected)
    found = [d for d in dirs if d.name in wanted]
    missing = wanted - {d.name for d in found}
    if missing:
        raise ValueError(f"Unknown widget(s): {', '.join(sorted(missing))}")
    return found


def validate_unique_uids(widget_dirs: list[Path]) -> None:
    seen: dict[str, str] = {}
    for wdir in widget_dirs:
        manifest = json.loads((wdir / "manifest.json").read_text(encoding="utf-8"))
        uid = manifest.get("uid", "")
        if not uid:
            raise ValueError(f"{wdir.name}/manifest.json is missing uid")
        if uid in seen:
            raise ValueError(f"Duplicate widget uid {uid} in {seen[uid]} and {wdir.name}")
        seen[uid] = wdir.name


def run_cargo_build(widget_names: list[str]) -> None:
    cmd = ["cargo", "build", "--target", "wasm32-unknown-unknown", "--release"]
    for name in widget_names:
        cmd.extend(["-p", name])
    print("+", " ".join(cmd))
    subprocess.run(cmd, cwd=ROOT, check=True)


def package_widget(
    wdir: Path,
    maintainer: str,
    protocol_major: int,
    upload_url: str | None,
) -> Path:
    name = wdir.name
    crate_stem = name.replace("-", "_")
    manifest_path = wdir / "manifest.json"
    wasm_path = WASM_TARGET_DIR / f"{crate_stem}.wasm"
    icon_path = wdir / "assets" / "icon.svg"
    if not icon_path.is_file():
        icon_path = None

    tree = build_widget_tree(
        maintainer=maintainer,
        widget_name=name,
        manifest_path=manifest_path,
        wasm_path=wasm_path,
        icon_path=icon_path,
        protocol_major=protocol_major,
    )
    nar_bytes = NarWriter().encode(tree)
    output_path = DIST_DIR / f"{name}.nar"
    output_path.parent.mkdir(parents=True, exist_ok=True)
    output_path.write_bytes(nar_bytes)
    print(f"Packed {output_path.relative_to(ROOT)} ({len(nar_bytes):,} bytes)")

    if upload_url:
        res = upload_nar(upload_url, nar_bytes)
        print(f"Uploaded {name} to {upload_url}: {res}")

    return output_path


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Build and package Braiins Deck widgets into .nar archives."
    )
    parser.add_argument(
        "--widget",
        action="append",
        default=None,
        help="Widget folder name to build (repeatable; defaults to all widgets)",
    )
    parser.add_argument(
        "--maintainer",
        default=DEFAULT_MAINTAINER,
        help=f"Maintainer namespace inside .nar (default: {DEFAULT_MAINTAINER})",
    )
    parser.add_argument(
        "--protocol-major",
        type=int,
        default=0,
        help="Braiins Deck WASM protocol major version (default: 0)",
    )
    parser.add_argument(
        "--skip-build",
        action="store_true",
        help="Skip cargo build and package existing release .wasm files",
    )
    parser.add_argument(
        "--upload",
        type=str,
        default=None,
        help="Optional Braiins Deck URL (e.g. http://192.168.1.50) to install built widgets onto",
    )

    args = parser.parse_args(argv)
    all_widgets = discover_widgets(None)
    validate_unique_uids(all_widgets)

    targets = discover_widgets(args.widget)
    if not targets:
        print("No widgets found under widgets/", file=sys.stderr)
        return 1

    if not args.skip_build:
        run_cargo_build([w.name for w in targets])

    for wdir in targets:
        package_widget(wdir, args.maintainer, args.protocol_major, args.upload)

    return 0


if __name__ == "__main__":
    sys.exit(main())
