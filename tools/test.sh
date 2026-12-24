#!/usr/bin/env bash
# Every test, a few test programs side by side: the same ones `cargo test --workspace` runs one after the other,
# in a third of the time. What a program says is shown when it fails.
#   tools/test.sh                  all of them
#   tools/test.sh -p chuck-tools   what cargo test takes
#   SIDE=2 tools/test.sh           so many at once (4, or one for each processor if there are fewer)
# The window's tests need a screen: with none, each gets one of its own from xvfb-run.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
[ $# -gt 0 ] || set -- --workspace
said="$(mktemp -d)"
trap 'chmod -R u+rwX "$said" 2>/dev/null; rm -rf -- "$said"' EXIT
cargo test --locked "$@" --no-run --message-format=json-render-diagnostics > "$said/built"
jq -r 'select(.executable != null and .profile.test) | "\(.manifest_path | rtrimstr("/Cargo.toml"))\t\(.executable)"' "$said/built" > "$said/programs"
[ -s "$said/programs" ] || { echo "no tests here" >&2; exit 1; }

one() {
  IFS=$'\t' read -r dir program <<< "$1"
  name="$(basename "$program")" screen=() began=$SECONDS code=0
  if [ -z "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ] && command -v xvfb-run >/dev/null; then
    case "$dir" in */chuck-ui) screen=(xvfb-run -a) ;; esac
  fi
  (cd "$dir" && CARGO_MANIFEST_DIR="$dir" timeout -k 10 600 "${screen[@]}" "$program") > "$said/$name.out" 2>&1 || code=$?
  passed="$(sed -n 's/^test result: .* \([0-9]*\) passed.*/\1/p' "$said/$name.out" | tail -1)"
  echo "${passed:-0}" >> "$said/passed"
  if [ "$code" = 0 ]; then
    printf 'ok      %4ss  %s (%s)\n' "$((SECONDS - began))" "${name%-*}" "${passed:-0}"
  else
    # (in one piece, whoever else is talking)
    { printf 'FAILED  %4ss  %s: %s\n' "$((SECONDS - began))" "${name%-*}" "$([ "$code" = 124 ] && echo "it hangs" || echo "exit $code")"; cat "$said/$name.out"; } > "$said/$name.why"
    cat "$said/$name.why"
    echo "${name%-*}" >> "$said/failed"
  fi
}
# (they need no internet, and get none: what one says never depends on how somebody's server feels today)
unset HTTP_PROXY http_proxy https_proxy ALL_PROXY all_proxy no_proxy
export HTTPS_PROXY=http://127.0.0.1:9 NO_PROXY=127.0.0.1,localhost
# (git tidies up by itself after a commit, in the background, and takes files away while a test counts them)
export GIT_CONFIG_COUNT=2 GIT_CONFIG_KEY_0=gc.auto GIT_CONFIG_VALUE_0=0 GIT_CONFIG_KEY_1=maintenance.auto GIT_CONFIG_VALUE_1=false
# (what they leave lying goes with it at the end)
mkdir "$said/t"
export TMPDIR="$said/t"
export -f one
export said
side="${SIDE:-$(nproc)}"
[ -n "${SIDE:-}" ] || [ "$side" -le 4 ] || side=4
tr '\n' '\0' < "$said/programs" | xargs -0 -P "$side" -n 1 bash -c 'one "$1"' _
echo "$(awk '{s += $1} END {print s}' "$said/passed") tests passed, in $(wc -l < "$said/programs") programs"
if [ -s "$said/failed" ]; then echo "FAILED: $(sort "$said/failed" | tr '\n' ' ')"; exit 1; fi
