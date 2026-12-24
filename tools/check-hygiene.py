#!/usr/bin/env python3
import os
import subprocess
import sys

TEXT_EXT = {
    ".rs",
    ".toml",
    ".sh",
    ".yml",
    ".yaml",
    ".md",
    ".py",
    ".wit",
    ".txt",
    ".gitignore",
}

HASH_EXT = {".sh", ".toml", ".yml", ".yaml"}


def tracked_files(root: str) -> list[str]:
    try:
        out = subprocess.check_output(["git", "ls-files", "-z"], cwd=root)
    except (subprocess.CalledProcessError, FileNotFoundError):
        files: list[str] = []
        for dirpath, dirnames, filenames in os.walk(root):
            dirnames[:] = [d for d in dirnames if d not in {".git", "target"}]
            for name in filenames:
                files.append(os.path.relpath(os.path.join(dirpath, name), root))
        return files
    return [p.decode() for p in out.split(b"\0") if p]


def advance_escaped(line: str, i: int) -> int:
    if line[i] == "\\" and i + 1 < len(line):
        return i + 2
    return i + 1


def hash_outside_quotes_sh(line: str) -> bool:
    i = 0
    n = len(line)
    while i < n:
        ch = line[i]
        if ch == "'":
            i += 1
            while i < n and line[i] != "'":
                i += 1
            if i < n:
                i += 1
        elif ch == '"':
            i += 1
            while i < n:
                if line[i] == "\\":
                    i = advance_escaped(line, i)
                elif line[i] == '"':
                    i += 1
                    break
                else:
                    i += 1
        elif ch == "#":
            return True
        else:
            i += 1
    return False


def hash_outside_quotes_toml(line: str) -> bool:
    i = 0
    n = len(line)
    while i < n:
        ch = line[i]
        if ch == '"' and i + 2 < n and line[i : i + 3] == '"""':
            i += 3
            while i < n:
                if line[i : i + 3] == '"""':
                    i += 3
                    break
                i += 1
        elif ch == "'" and i + 2 < n and line[i : i + 3] == "'''":
            i += 3
            while i < n:
                if line[i : i + 3] == "'''":
                    i += 3
                    break
                i += 1
        elif ch == '"':
            i += 1
            while i < n:
                if line[i] == "\\":
                    i = advance_escaped(line, i)
                elif line[i] == '"':
                    i += 1
                    break
                else:
                    i += 1
        elif ch == "'":
            i += 1
            while i < n and line[i] != "'":
                i += 1
            if i < n:
                i += 1
        elif ch == "#":
            return True
        else:
            i += 1
    return False


def hash_outside_quotes_yaml(line: str) -> bool:
    i = 0
    n = len(line)
    in_single = False
    in_double = False
    while i < n:
        ch = line[i]
        if not in_single and not in_double:
            if ch == "'":
                in_single = True
                i += 1
            elif ch == '"':
                in_double = True
                i += 1
            elif ch == "#":
                return True
            else:
                i += 1
        elif in_single:
            if ch == "'":
                in_single = False
            i += 1
        else:
            if ch == '"':
                in_double = False
            i += 1
    return False


def inline_hash_comment(line: str, ext: str) -> bool:
    stripped = line.lstrip()
    if not stripped:
        return False
    if stripped.startswith("#"):
        return False
    if ext == ".sh":
        return hash_outside_quotes_sh(line)
    if ext == ".toml":
        return hash_outside_quotes_toml(line)
    if ext in {".yml", ".yaml"}:
        return hash_outside_quotes_yaml(line)
    return False


def check_rs_line(line: str) -> bool:
    stripped = line.lstrip()
    if stripped.startswith("///") or stripped.startswith("//!"):
        return False
    if stripped.startswith("// SAFETY:"):
        return False
    scan = line.replace("://", "")
    return "//" in scan


def main() -> int:
    root = sys.argv[1] if len(sys.argv) > 1 else "."
    os.chdir(root)
    errors: list[str] = []

    for path in tracked_files(root):
        full = os.path.join(root, path)
        if not os.path.isfile(full):
            continue
        ext = os.path.splitext(path)[1]
        base = os.path.basename(path)
        if ext not in TEXT_EXT and base not in {
            "LICENSE-MIT",
            "LICENSE-APACHE",
            ".gitignore",
        }:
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
                if check_rs_line(line):
                    errors.append(f"{path}:{i}: inline // comment")
        if ext in HASH_EXT:
            for i, line in enumerate(text.splitlines(), 1):
                if inline_hash_comment(line, ext):
                    errors.append(f"{path}:{i}: inline # comment")

    if errors:
        sys.stderr.write("\n".join(errors) + "\n")
        return 1
    print("hygiene ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())