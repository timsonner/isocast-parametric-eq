#!/bin/sh
set -eu
root="$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)"
exec python3 "$(CDPATH= cd -- "$(dirname "$0")" && pwd)/check-hygiene.py" "$root"