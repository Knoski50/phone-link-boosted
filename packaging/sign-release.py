"""Create GitHub Release metadata; never copy the signing key into the output."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("version")
parser.add_argument("notes", type=Path)
parser.add_argument("installer", type=Path)
parser.add_argument("key", type=Path)
args = parser.parse_args()
if not re.fullmatch(r"(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)", args.version, re.ASCII):
    parser.error("version must be a stable SemVer without the v prefix")
if args.installer.name != "MobSync-windows-x64-setup.exe":
    parser.error("unexpected installer name")
notes = args.notes.read_text(encoding="utf-8")
if len(notes.encode()) > 12_000:
    parser.error("release notes exceed 12,000 UTF-8 bytes")
size = args.installer.stat().st_size
if not 0 < size <= 128 * 1024 * 1024:
    parser.error("invalid installer size")
with args.installer.open("rb") as file:
    digest = hashlib.file_digest(file, "sha256").hexdigest()
manifest = args.installer.with_name("MobSync-windows-x64-manifest.json")
signature = args.installer.with_name("MobSync-windows-x64-manifest.sig")
manifest.write_bytes(json.dumps({
    "schema": 1, "version": args.version, "target": "windows-x64", "size": size,
    "sha256": digest, "notes": notes,
}, ensure_ascii=False, separators=(",", ":")).encode())
subprocess.run(
    ["openssl", "pkeyutl", "-sign", "-rawin", "-inkey", str(args.key), "-in", str(manifest), "-out", str(signature)],
    check=True,
)
if signature.stat().st_size != 64:
    signature.unlink()
    parser.error("release signing requires an Ed25519 key")
