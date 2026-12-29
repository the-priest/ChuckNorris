#!/bin/sh
# benchmark/inferno-benchmark.zip: the benchmark as one file to hand on (Windows, or somebody without git).
# With --check: is what lies there the benchmark as it is now?
cd "$(dirname "$0")/.." || exit 1
python3 - "$1" <<'P'
import os, sys, zipfile
out, skip = "benchmark/inferno-benchmark.zip", ("results", "__pycache__")
with zipfile.ZipFile(out + ".new", "w", zipfile.ZIP_DEFLATED) as z:
    files = [("LICENSE", "LICENSE")]
    for at, dirs, names in os.walk("benchmark"):
        dirs[:] = sorted(d for d in dirs if d not in skip)
        files += [(os.path.join(at, n), os.path.relpath(os.path.join(at, n), "benchmark")) for n in sorted(names) if not n.startswith("inferno-benchmark.zip") and n not in (".gitignore", "harbor_chuck.py")]
    for p, n in sorted(files, key=lambda x: x[1]):
        # (always the same bytes for the same files)
        i = zipfile.ZipInfo("inferno-benchmark/" + n.replace(os.sep, "/"), (2026, 1, 1, 0, 0, 0)); i.compress_type = zipfile.ZIP_DEFLATED; i.external_attr = (0o755 if n.endswith(".sh") else 0o644) << 16
        z.writestr(i, open(p, "rb").read())
if sys.argv[1] == "--check":
    a, b = ({n: z.read(n) for n in z.namelist()} for z in (zipfile.ZipFile(out), zipfile.ZipFile(out + ".new"))); os.remove(out + ".new")
    sys.exit("" if a == b else f"{out} is old: tools/benchmark-zip.sh ({', '.join(sorted(n for n in set(a) | set(b) if a.get(n) != b.get(n))[:5])})")
os.replace(out + ".new", out); print(out, os.path.getsize(out) // 1024, "KB")
P
