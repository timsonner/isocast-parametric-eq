#!/usr/bin/env python3
import sys

MAGIC = bytes([0x00, 0x61, 0x73, 0x6D, 0x0D, 0x00, 0x01, 0x00])


def main() -> int:
    if len(sys.argv) != 2:
        sys.stderr.write("usage: check-wasm-component.py parametric_eq.wasm\n")
        return 2
    path = sys.argv[1]
    with open(path, "rb") as fh:
        data = fh.read()
    if len(data) < 8 or data[:8] != MAGIC:
        sys.stderr.write(f"{path}: missing component magic 00 61 73 6d 0d 00 01 00\n")
        return 1
    if b"wasi:" in data:
        sys.stderr.write(f"{path}: contains wasi: import string\n")
        return 1
    print(f"{path}: component magic ok, no wasi: imports")
    return 0


if __name__ == "__main__":
    sys.exit(main())
