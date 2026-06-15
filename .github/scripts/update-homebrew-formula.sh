#!/usr/bin/env bash
#
# Rewrites a Homebrew formula in place for a new wiremock-tui release:
# updates `version`, the source `url`/`sha256`, and the per-platform prebuilt
# resource `sha256` values.
#
# `brew bump-formula-pr` only updates the stable spec (source url/sha/version);
# it does not recompute the `resource "prebuilt"` checksums, which would leave
# them pointing at the previous release's binaries. This script handles all of
# them so an auto-opened bump PR is internally consistent.
#
# Usage: update-homebrew-formula.sh <tag> <formula-path>
#   <tag>          release tag, e.g. v0.1.0
#   <formula-path> path to the formula .rb file to rewrite in place
#
# Requires: gh (authenticated against the source repo), curl, shasum, sed.
# Env: SOURCE_REPO (owner/repo of wiremock-tui), defaults to vplme/wiremock-tui.

set -euo pipefail

TAG="${1:?usage: update-homebrew-formula.sh <tag> <formula-path>}"
FORMULA="${2:?usage: update-homebrew-formula.sh <tag> <formula-path>}"
SOURCE_REPO="${SOURCE_REPO:-vplme/wiremock-tui}"
VERSION="${TAG#v}"

[ -f "$FORMULA" ] || { echo "error: formula not found: $FORMULA" >&2; exit 1; }

# Binary asset suffixes -> the URL substring used to locate each sha256 line in
# the formula. The release publishes a tarball per target with these suffixes.
BIN_TARGETS=(
  "aarch64-apple-darwin"
  "x86_64-apple-darwin"
  "x86_64-unknown-linux-gnu"
)

echo "Updating $FORMULA to $TAG (version $VERSION)"

# --- source tarball: download and hash (not a release asset, so no API digest)
SRC_URL="https://github.com/${SOURCE_REPO}/archive/refs/tags/${TAG}.tar.gz"
echo "Hashing source tarball: $SRC_URL"
SRC_SHA="$(curl -fsSL "$SRC_URL" | shasum -a 256 | cut -d' ' -f1)"
[ -n "$SRC_SHA" ] || { echo "error: failed to hash source tarball" >&2; exit 1; }

# --- prebuilt binaries: read sha256 digests straight from the release metadata
# (associative arrays aren't in bash 3.x, so look each digest up on demand)
ASSETS_TSV="$(gh release view "$TAG" -R "$SOURCE_REPO" \
                --json assets --jq '.assets[] | [.name, .digest] | @tsv')"

bin_sha_for() {
  local target="$1" sha
  sha="$(printf '%s\n' "$ASSETS_TSV" \
           | awk -F'\t' -v suffix="-${target}.tar.gz" \
               'index($1, suffix) && substr($1, length($1)-length(suffix)+1) == suffix { print $2; exit }')"
  printf '%s' "${sha#sha256:}"
}

# --- rewrite the formula ----------------------------------------------------
# Replace the sha256 line that follows a url line containing the given marker.
# Works because each url is unique and its sha256 is the next sha256 line.
replace_sha_after() {
  local marker="$1" newsha="$2"
  # awk: when we pass a url line matching the marker, arm a flag; rewrite the
  # next sha256 line we see, then disarm.
  awk -v marker="$marker" -v newsha="$newsha" '
    index($0, marker) && $0 ~ /url / { armed = 1 }
    armed && $0 ~ /sha256 / {
      sub(/sha256 "[0-9a-f]*"/, "sha256 \"" newsha "\"")
      armed = 0
    }
    { print }
  ' "$FORMULA" > "$FORMULA.tmp" && mv "$FORMULA.tmp" "$FORMULA"
}

# version
sed -i.bak -E "s|^(  version \")[^\"]*(\")|\1${VERSION}\2|" "$FORMULA" && rm -f "$FORMULA.bak"

# source url + its sha256
sed -i.bak -E "s|(archive/refs/tags/)v[^\"]*(\.tar\.gz)|\1${TAG}\2|" "$FORMULA" && rm -f "$FORMULA.bak"
replace_sha_after "archive/refs/tags/" "$SRC_SHA"

# prebuilt resource shas
for target in "${BIN_TARGETS[@]}"; do
  sha="$(bin_sha_for "$target")"
  [ -n "$sha" ] || {
    echo "error: no release asset / digest for target $target in $TAG" >&2
    exit 1
  }
  replace_sha_after "-${target}.tar.gz" "$sha"
done

echo "Done. Updated shas:"
echo "  source                    $SRC_SHA"
for target in "${BIN_TARGETS[@]}"; do
  echo "  $target  $(bin_sha_for "$target")"
done
