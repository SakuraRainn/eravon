#!/bin/bash
# packaging-release
# Build the headless command line `eravon` for Linux servers: one static (musl) program for x86_64 and one for
# aarch64, without the window or any of its libraries (`-p app --no-default-features`), each in a .tar.gz with
# the product's licence files and the third-party notices of what it links.
#
# Usage: packaging/linux/build-server.sh [x86_64|aarch64 ...]   (both when none is named)
#
# Needs: zig, cargo-zigbuild (`cargo install --locked cargo-zigbuild`), python3. Runs on Linux or macOS.
#
# Output goes to dist/: eravon-<version>-linux-<arch>-musl.tar.gz, and SHA256SUMS-server-linux.txt naming each.
# The archives are the same bytes from the same commit wherever the same zig, cargo-zigbuild and zlib build them
# (SOURCE_DATE_EPOCH, the mapped paths, the zeroed `.comment`), so their SHA-256 can be pinned by an installer.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
VERSION="$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)"
ARCHES=("$@")
[ ${#ARCHES[@]} -gt 0 ] || ARCHES=(x86_64 aarch64)
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
DIST="$ROOT/dist"
export CARGO_TARGET_DIR="$TARGET_DIR"
WORK="$DIST/server-work"
PACK="$TARGET_DIR/release/eravon-pack"
# Every date the archives record: the moment of the commit being built, unless SOURCE_DATE_EPOCH says another.
export SOURCE_DATE_EPOCH="${SOURCE_DATE_EPOCH:-$(git log -1 --format=%ct 2>/dev/null || echo 0)}"

# Keep local paths (home directory, checkout, build directory) out of the shipped binaries: the packaging tool
# is built first and gives the flags, from the one table of path mappings (`eravon-pack rustflags`).
cargo build --release --locked -p eravon-pack
CARGO_ENCODED_RUSTFLAGS="$("$PACK" rustflags --target-dir "$TARGET_DIR")"
export CARGO_ENCODED_RUSTFLAGS

rm -rf "$WORK"
mkdir -p "$WORK" "$DIST"
for ARCH in "${ARCHES[@]}"; do
  case "$ARCH" in
    x86_64|aarch64) ;;
    *) echo "build-server.sh: no server build for $ARCH (x86_64 or aarch64)" >&2; exit 2 ;;
  esac
  TRIPLE="$ARCH-unknown-linux-musl"
  rustup target add "$TRIPLE" >/dev/null
  cargo zigbuild --release --locked --target "$TRIPLE" -p app --no-default-features --bin eravon
  BIN="$TARGET_DIR/$TRIPLE/release/eravon"
  # No path of this machine, and no library to load: the program stands alone on any Linux of its architecture.
  "$PACK" no-paths "$BIN"
  "$PACK" elf-static "$BIN"
  STAGE="$WORK/$ARCH"
  mkdir -p "$STAGE"
  cp "$BIN" "$STAGE/eravon"
  # The toolchain words in the binary's `.comment` (not loaded at run time) zeroed in the staged copy.
  "$PACK" elf-comment "$STAGE/eravon"
  # The notices for exactly what this build links: the command line without the window's libraries, with the
  # licence of each font whose bytes are in the program (`eravon-pack fonts-in`).
  FONTS="$("$PACK" fonts-in "$STAGE/eravon")"
  WITH=(--with packaging/licences/BIP39-english-wordlist.txt)
  while IFS= read -r LICENCE; do
    [ -n "$LICENCE" ] && WITH+=(--with "$LICENCE")
  done <<< "$FONTS"
  "$PACK" notices --target "$TRIPLE" --root app --root eravon-cli --no-default-features ${WITH[@]+"${WITH[@]}"} --out "$STAGE/THIRD-PARTY-LICENSES.txt"
  # The product's own licence files, laid by the same function as in the other packages.
  "$PACK" own-licences --into "$STAGE"
  SPECS=("755:eravon=$STAGE/eravon")
  for F in "$STAGE"/LICENSE*; do
    SPECS+=("644:$(basename "$F")=$F")
  done
  SPECS+=("644:THIRD-PARTY-LICENSES.txt=""$STAGE/THIRD-PARTY-LICENSES.txt")
  NAME="eravon-$VERSION-linux-$ARCH-musl"
  python3 packaging/linux/make_tgz.py "$DIST/$NAME.tar.gz" "$NAME" "${SPECS[@]}"
done

if command -v sha256sum >/dev/null; then SUM=(sha256sum); else SUM=(shasum -a 256); fi
( cd "$DIST" && "${SUM[@]}" eravon-"$VERSION"-linux-*-musl.tar.gz > "SHA256SUMS-server-linux.txt" )
rm -rf "$WORK"
cat "$DIST/SHA256SUMS-server-linux.txt"
