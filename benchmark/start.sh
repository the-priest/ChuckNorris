#!/bin/sh
# Opens the benchmark in your browser.
cd "$(dirname "$0")" || exit 1
for p in python3 python; do
  if "$p" -c 'import sys; sys.exit(sys.version_info < (3, 9))' 2>/dev/null; then exec "$p" bench.py "$@"; fi
done
echo "Python 3.9 or newer is needed." >&2; exit 1
