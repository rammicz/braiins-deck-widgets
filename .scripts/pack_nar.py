#!/usr/bin/env python3
"""Package a Braiins Deck WASM widget into a Nix Archive (.nar) and optionally upload it.

Follows the exact layout and launcher template validated by `bmc-upgrade/src/widget_package.rs`:
    lib/bmc-widgets/<maintainer>/<widget-name>/
      manifest.json
      bin/<widget-name>              (executable, exact SDK launcher script)
      lib/wasm/<widget-name>.wasm    (WASM binary)
      assets/<icon>                  (optional icon referenced by manifest.json)
"""

from __future__ import annotations

import argparse
import io
import json
import re
import struct
import sys
import urllib.error
import urllib.request
from dataclasses import dataclass
from pathlib import Path
from typing import Dict, Union

WASM_MAGIC = b"\x00asm\x01\x00\x00\x00"
NAME_PATTERN = re.compile(r"^[a-z0-9][a-z0-9-]{0,63}$")

LAUNCHER_TEMPLATE = (
    "#!/bin/sh\n"
    "exec /run/current-profile/bin/bmc-wasm-thin-v{protocol_major} \\\n"
    '    --wasm "${{0%/*}}/../lib/wasm/{name}.wasm" \\\n'
    '    --asset-root "${{0%/*}}/../lib/assets" \\\n'
    '    "$@"\n'
)


@dataclass(frozen=True)
class RegularFile:
    contents: bytes
    executable: bool = False


@dataclass(frozen=True)
class Directory:
    entries: Dict[str, "NarNode"]


NarNode = Union[RegularFile, Directory]


class NarWriter:
    """Deterministic Nix Archive (NAR v1) binary serializer."""

    def __init__(self) -> None:
        self._buf = io.BytesIO()

    def write_bytes(self, data: bytes) -> None:
        length = len(data)
        self._buf.write(struct.pack("<Q", length))
        self._buf.write(data)
        pad = (8 - (length % 8)) % 8
        if pad:
            self._buf.write(b"\x00" * pad)

    def write_str(self, text: str) -> None:
        self.write_bytes(text.encode("utf-8"))

    def write_node(self, node: NarNode) -> None:
        self.write_str("(")
        if isinstance(node, RegularFile):
            self.write_str("type")
            self.write_str("regular")
            if node.executable:
                self.write_str("executable")
                self.write_str("")
            self.write_str("contents")
            self.write_bytes(node.contents)
        elif isinstance(node, Directory):
            self.write_str("type")
            self.write_str("directory")
            for name in sorted(node.entries.keys(), key=lambda s: s.encode("utf-8")):
                self.write_str("entry")
                self.write_str("(")
                self.write_str("name")
                self.write_str(name)
                self.write_str("node")
                self.write_node(node.entries[name])
                self.write_str(")")
        else:
            raise TypeError(f"Unsupported NAR node: {type(node)!r}")
        self.write_str(")")

    def encode(self, root: NarNode) -> bytes:
        self.write_str("nix-archive-1")
        self.write_node(root)
        return self._buf.getvalue()


def validate_folder_name(label: str, value: str) -> None:
    if not NAME_PATTERN.match(value):
        raise ValueError(
            f"Invalid {label} '{value}': must match ^[a-z0-9][a-z0-9-]{{0,63}}$"
        )


def build_widget_tree(
    maintainer: str,
    widget_name: str,
    manifest_path: Path,
    wasm_path: Path,
    icon_path: Path | None,
    protocol_major: int,
) -> NarNode:
    validate_folder_name("maintainer", maintainer)
    validate_folder_name("widget name", widget_name)

    manifest_bytes = manifest_path.read_bytes()
    manifest = json.loads(manifest_bytes.decode("utf-8"))
    expected_binary = f"bin/{widget_name}"
    if manifest.get("binary") != expected_binary:
        raise ValueError(
            f"manifest.json binary='{manifest.get('binary')}' does not match '{expected_binary}'"
        )

    wasm_bytes = wasm_path.read_bytes()
    if not wasm_bytes.startswith(WASM_MAGIC):
        raise ValueError(f"{wasm_path} does not start with WASM magic header")

    wrapper_bytes = LAUNCHER_TEMPLATE.format(
        protocol_major=protocol_major, name=widget_name
    ).encode("utf-8")

    widget_entries: Dict[str, NarNode] = {
        "manifest.json": RegularFile(manifest_bytes, executable=False),
        "bin": Directory({widget_name: RegularFile(wrapper_bytes, executable=True)}),
        "lib": Directory(
            {
                "wasm": Directory(
                    {f"{widget_name}.wasm": RegularFile(wasm_bytes, executable=False)}
                )
            }
        ),
    }

    if icon_path is not None:
        icon_rel = manifest.get("icon")
        if not icon_rel or not icon_rel.startswith("assets/"):
            raise ValueError(
                f"manifest.json icon must live under assets/, got: {icon_rel!r}"
            )
        icon_name = Path(icon_rel).name
        widget_entries["assets"] = Directory(
            {icon_name: RegularFile(icon_path.read_bytes(), executable=False)}
        )

    return Directory(
        {
            "lib": Directory(
                {
                    "bmc-widgets": Directory(
                        {
                            maintainer: Directory(
                                {widget_name: Directory(widget_entries)}
                            )
                        }
                    )
                }
            )
        }
    )


def upload_nar(deck_url: str, nar_bytes: bytes) -> str:
    endpoint = deck_url.rstrip("/") + "/api/install_widget_package"
    req = urllib.request.Request(
        endpoint,
        data=nar_bytes,
        method="POST",
        headers={
            "Content-Type": "application/x-nix-archive",
            "Content-Length": str(len(nar_bytes)),
        },
    )
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            return f"HTTP {resp.status}: {resp.read().decode('utf-8', errors='replace')}"
    except urllib.error.HTTPError as exc:
        body = exc.read().decode("utf-8", errors="replace")
        raise RuntimeError(f"Upload failed with HTTP {exc.code}: {body}") from exc


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Package a Braiins Deck WASM widget into a .nar archive."
    )
    parser.add_argument("--maintainer", required=True, help="Maintainer folder name")
    parser.add_argument("--name", required=True, help="Widget folder and binary name")
    parser.add_argument("--manifest", type=Path, required=True, help="Path to manifest.json")
    parser.add_argument("--wasm", type=Path, required=True, help="Path to compiled .wasm")
    parser.add_argument("--icon", type=Path, default=None, help="Optional path to icon asset")
    parser.add_argument("--protocol-major", type=int, default=0, help="WASM protocol major (default: 0)")
    parser.add_argument("--output", type=Path, required=True, help="Output .nar path")
    parser.add_argument("--upload", type=str, default=None, help="Optional Braiins Deck base URL to install onto")

    args = parser.parse_args(argv)
    tree = build_widget_tree(
        maintainer=args.maintainer,
        widget_name=args.name,
        manifest_path=args.manifest,
        wasm_path=args.wasm,
        icon_path=args.icon,
        protocol_major=args.protocol_major,
    )
    nar_bytes = NarWriter().encode(tree)
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_bytes(nar_bytes)
    print(f"Wrote {args.output} ({len(nar_bytes):,} bytes)")

    if args.upload:
        result = upload_nar(args.upload, nar_bytes)
        print(f"Uploaded to {args.upload}: {result}")

    return 0


if __name__ == "__main__":
    sys.exit(main())
