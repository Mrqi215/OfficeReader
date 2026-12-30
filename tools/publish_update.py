#!/usr/bin/env python3
"""Create a GitHub Release containing the portable EXE and its checksum manifest."""

import argparse
import hashlib
import json
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
TAURI_CONFIG = ROOT / "src-tauri" / "tauri.conf.json"
TAURI_MANIFEST = ROOT / "src-tauri" / "Cargo.toml"
REPOSITORY = "Mrqi215/OfficeReader"


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("portable_exe", type=Path, help="Path to the built single-file OfficeReader.exe")
    args = parser.parse_args()

    source = args.portable_exe.expanduser().resolve()
    if not source.is_file():
        parser.error(f"Windows EXE not found: {source}")
    with source.open("rb") as file:
        if file.read(2) != b"MZ":
            parser.error(f"Not a Windows EXE: {source}")

    config_version = json.loads(TAURI_CONFIG.read_text(encoding="utf-8"))["version"]
    package_section = TAURI_MANIFEST.read_text(encoding="utf-8").split("[package]", 1)[1].split("\n[", 1)[0]
    cargo_version = re.search(r'^version\s*=\s*"([^"]+)"', package_section, re.MULTILINE).group(1)
    frontend_version = json.loads((ROOT / "package.json").read_text(encoding="utf-8"))["version"]
    if config_version != cargo_version or config_version != frontend_version:
        parser.error(f"Version mismatch: tauri.conf.json={config_version}, Cargo.toml={cargo_version}, package.json={frontend_version}")

    digest = hashlib.sha256(source.read_bytes()).hexdigest()
    tag = f"v{config_version}"
    if shutil.which("gh") is None:
        parser.error("GitHub CLI is required. Install gh and authenticate with: gh auth login")

    check = subprocess.run(
        ["gh", "release", "view", tag, "--repo", REPOSITORY],
        check=False,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    if check.returncode == 0:
        parser.error(f"Release {tag} already exists; bump the application version before publishing")

    with tempfile.TemporaryDirectory(prefix="office-reader-release-") as temporary_dir:
        manifest_path = Path(temporary_dir) / "latest.json"
        manifest_path.write_text(
            json.dumps({"version": config_version, "sha256": digest}, indent=2) + "\n",
            encoding="utf-8",
        )
        command = [
            "gh", "release", "create", tag,
            str(source), str(manifest_path),
            "--repo", REPOSITORY,
            "--title", f"Office Reader v{config_version}",
            "--notes", f"Office Reader {config_version} release.",
        ]
        status = subprocess.run(command, check=False).returncode
    if status:
        return status

    print(f"Published v{config_version} to https://github.com/{REPOSITORY}/releases/tag/{tag}")
    print(f"Asset: OfficeReader.exe ({source.stat().st_size} bytes)")
    print(f"Manifest: latest.json (SHA-256 {digest})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
