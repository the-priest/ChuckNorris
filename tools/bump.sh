#!/usr/bin/env bash
# The next version of Chuck, everywhere it is written:
#   tools/bump.sh            19.0.3 -> 19.0.4   (fixes)
#   tools/bump.sh minor      19.0.3 -> 19.1.0   (something new)
#   tools/bump.sh major      19.0.3 -> 20.0.0
# What the changelog has under "Unreleased" becomes that version's.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
old="$(grep -m1 '^version = ' Cargo.toml | cut -d'"' -f2)"
IFS=. read -r a b c <<< "$old"
case "${1:-patch}" in
  patch) new="$a.$b.$((c + 1))" ;;
  minor) new="$a.$((b + 1)).0" ;;
  major) new="$((a + 1)).0.0" ;;
  *) echo "tools/bump.sh [patch|minor|major]" >&2; exit 2 ;;
esac
sed -i "s/^version = \"$old\"/version = \"$new\"/" Cargo.toml
sed -i -E "s/^(chuck-[a-z]+ = \{ version = )\"$old\"/\1\"$new\"/" crates/*/Cargo.toml
sed -i -E "s/^## Unreleased( —.*)?$/## $new\1/" CHANGELOG.md
cargo update --quiet --workspace --offline
echo "$old -> $new"
