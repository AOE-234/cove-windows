#!/bin/zsh
# nasm.zsh OUT: puts NASM into the folder OUT. It assembles the parts of the photo and JPEG libraries written for
# Intel and AMD processors, and is not part of Cove.
set -e
version=2.16.03
sha=1412a1c760bbd05db026b6c0d1657affd6631cd0a63cddb6f73cc6d4aa616148

out="${1:?a folder for NASM}"
[[ "$("$out/nasm" -v 2>/dev/null)" == "NASM version $version "* ]] && exit 0
work="$(mktemp -d /private/tmp/cove-nasm.XXXXXX)"
trap 'result=$?; rm -rf "$work"; exit $result' EXIT
file="$work/nasm-$version.tar.xz"
curl -fsSL -o "$file" "https://www.nasm.us/pub/nasm/releasebuilds/$version/nasm-$version.tar.xz"
print "$sha  $file" | shasum -a 256 -c --quiet
tar -xf "$file" -C "$work"
(cd "$work/nasm-$version" && CC=/usr/bin/clang ./configure -q && make -s -j8 nasm)
mkdir -p "$out"
cp "$work/nasm-$version/nasm" "$out/nasm"
