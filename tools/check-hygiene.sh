#!/bin/sh
set -eu
root="$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)"
cd "$root"
python3 - "$root" <<'PY'
import os
import subprocess
import sys

root = sys.argv[1]
os.chdir(root)

def tracked_files():
    try:
        out = subprocess.check_output(["git", "ls-files", "-z"], cwd=root)
    except (subprocess.CalledProcessError, FileNotFoundError):
        files = []
        for dirpath, dirnames, filenames in os.walk(root):
            dirnames[:] = [d for d in dirnames if d not in {".git", "target"}]
            for name in filenames:
                files.append(os.path.relpath(os.path.join(dirpath, name), root))
        return files
    return [p.decode() for p in out.split(b"\0") if p]

errors = []
text_ext = {
    ".rs", ".toml", ".sh", ".yml", ".yaml", ".md", ".py", ".wit", ".txt",
    ".gitignore",
}

for path in tracked_files():
    full = os.path.join(root, path)
    if not os.path.isfile(full):
        continue
    ext = os.path.splitext(path)[1]
    base = os.path.basename(path)
    if ext not in text_ext and base not in {"LICENSE-MIT", "LICENSE-APACHE", ".gitignore"}:
        continue
    with open(full, "rb") as fh:
        data = fh.read()
    if b"\xe2\x80\x94" in data or b"\xe2\x80\x93" in data:
        errors.append(f"{path}: contains U+2014 or U+2013")
    try:
        text = data.decode("utf-8")
    except UnicodeDecodeError:
        continue
    if ext == ".rs":
        for i, line in enumerate(text.splitlines(), 1):
            stripped = line.lstrip()
            if stripped.startswith("///") or stripped.startswith("//!") or stripped.startswith("// SAFETY:"):
                continue
            scan = line.replace("://", "")
            if "//" in scan:
                errors.append(f"{path}:{i}: inline // comment")
    if ext in {".sh", ".toml", ".yml", ".yaml"}:
        for i, line in enumerate(text.splitlines(), 1):
            stripped = line.lstrip()
            if not stripped:
                continue
            if stripped.startswith("#"):
                continue
            if "#" in line:
                errors.append(f"{path}:{i}: inline # comment")

if errors:
    sys.stderr.write("\n".join(errors) + "\n")
    sys.exit(1)
print("hygiene ok")
PY
