#!/usr/bin/env bash
# Download the pinned PDFium build into vendor/pdfium/ (Git-ignored).
# To update: change TAG and SHA256 together, from the release's published digest.
set -euo pipefail

TAG="chromium/8244"
SHA256="10b05c6add7e0cdc5d675321b794215356c3ec48bff410c673d62a83538b798b"
URL="https://github.com/bblanchon/pdfium-binaries/releases/download/${TAG/\//%2F}/pdfium-win-x64.tgz"

root="$(cd "$(dirname "$0")/.." && pwd)"
dest="$root/vendor/pdfium"
if [ -f "$dest/pdfium.dll" ] && [ "$(cat "$dest/.tag" 2>/dev/null)" = "$TAG" ]; then
  echo "PDFium $TAG already present in vendor/pdfium"
  exit 0
fi

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
curl -fsSL --connect-timeout 20 --max-time 300 --retry 3 --retry-connrefused -o "$tmp/pdfium.tgz" "$URL" || { echo "ERROR: could not download $URL" >&2; exit 1; }
echo "$SHA256  $tmp/pdfium.tgz" | sha256sum -c --quiet || { echo "ERROR: checksum mismatch, nothing installed" >&2; exit 1; }

mkdir "$tmp/out"
tar -xzf "$tmp/pdfium.tgz" -C "$tmp/out"
mkdir -p "$dest"
rm -rf "$dest/.tag" "$dest/licenses"
cp "$tmp/out/bin/pdfium.dll" "$tmp/out/LICENSE" "$dest/"
[ -d "$tmp/out/licenses" ] && cp -r "$tmp/out/licenses" "$dest/"
echo "$TAG" > "$dest/.tag"
echo "PDFium $TAG installed in vendor/pdfium"
