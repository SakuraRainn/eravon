#!/bin/bash
# packaging-release · family version 4
# Build the Linux packages: a .deb and an AppImage. Run on Linux (x86_64 or aarch64).
#
# Usage: packaging/linux/build.sh
#
# Needs: the build dependencies listed in README.md, dpkg-deb, mksquashfs, and for the AppImage the pinned
# AppImage runtime: network access to fetch it, or the file given as APPIMAGE_RUNTIME.
#
# Output goes to dist/: eravon-app_<version>_<arch>.deb and ERAVON-<version>-<arch>.AppImage, with
# SHA256SUMS-linux-<arch>.txt naming each package as it is made (a build that stops at the AppImage leaves the
# .deb with its sum, and exits non-zero).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$ROOT"
VERSION="$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)"
ARCH="$(uname -m)"
case "$ARCH" in
  x86_64) DEB_ARCH=amd64 ;;
  aarch64) DEB_ARCH=arm64 ;;
  *) echo "unsupported architecture: $ARCH" >&2; exit 2 ;;
esac
# One build of the binaries, with the system notifier (`real-notify`): no other build turns the notifier on.
FEATURES=app/real-notify
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
DIST="$ROOT/dist"
export CARGO_TARGET_DIR="$TARGET_DIR"
WORK="$DIST/linux-work"
PACK="$TARGET_DIR/release/eravon-pack"
NOTICE_TARGET="$(rustc -vV | sed -n 's/^host: //p')"
# Every date the packages record: the moment of the commit being built, unless SOURCE_DATE_EPOCH says another
# (dpkg-deb reads it for the archive's dates).
export SOURCE_DATE_EPOCH="${SOURCE_DATE_EPOCH:-$(git log -1 --format=%ct 2>/dev/null || echo 0)}"
# The AppImage is the AppImage runtime followed by a squashfs image of the AppDir, made here as in
# cross-build.sh: no other tool goes into it. The runtime is pinned by its bytes for each architecture
# (`eravon-pack appimage-runtime --arch`: x86_64 is type2-runtime 8f39b89, the one the shipped AppImages
# carry; an architecture with no pin is refused by name, after the .deb is built). The download below is the
# moving `continuous` build; when it is no longer that build the check stops here, and the pinned file is
# given as APPIMAGE_RUNTIME.
RUNTIME_URL="https://github.com/AppImage/type2-runtime/releases/download/continuous/runtime-$ARCH"

# Keep local paths (home directory, checkout, build directory) out of the shipped binaries: the packaging tool
# is built first and gives the flags, from the one table of path mappings (`eravon-pack rustflags`).
cargo build --release --locked -p eravon-pack
CARGO_ENCODED_RUSTFLAGS="$("$PACK" rustflags --target-dir "$TARGET_DIR")"
export CARGO_ENCODED_RUSTFLAGS
cargo build --release --locked --features "$FEATURES" -p app -p eravon-cli
# The built binaries carry no path of this machine (`eravon-pack no-paths`); no package is made if they do.
"$PACK" no-paths "$TARGET_DIR/release/eravon-app" "$TARGET_DIR/release/eravon"
# Each binary needs only the libraries its closed table names (`eravon-pack elf-needed`); no package is made if one needs another.
"$PACK" elf-needed "$TARGET_DIR/release/eravon-app" "$TARGET_DIR/release/eravon"

rm -rf "$WORK"
mkdir -p "$WORK" "$DIST"
# The notices for everything the packages install, with the licences of the three fonts this build embeds.
"$PACK" notices --target "$NOTICE_TARGET" --root app --root eravon-cli \
  --with packaging/licences/BIP39-english-wordlist.txt --with crates/eravon-ui/fonts/OFL-Inter.txt --with crates/eravon-ui/fonts/OFL-JetBrainsMono.txt \
  --with crates/eravon-ui/fonts/OFL-NotoSansSC.txt --out "$WORK/THIRD-PARTY-LICENSES.txt"
"$PACK" own-licences --page "$WORK/copyright"

# Lay out the files the way both packages install them under /usr.
stage() {
  local root="$1"
  install -Dm755 "$TARGET_DIR/release/eravon-app" "$root/usr/bin/eravon-app"
  install -Dm755 "$TARGET_DIR/release/eravon" "$root/usr/bin/eravon"
  # The toolchain words in each binary's `.comment` (not loaded at run time) zeroed in the staged copies.
  "$PACK" elf-comment "$root/usr/bin/eravon-app" "$root/usr/bin/eravon"
  install -Dm644 packaging/linux/eravon-app.desktop "$root/usr/share/applications/eravon-app.desktop"
  install -Dm644 packaging/linux/eravon-url.desktop "$root/usr/share/applications/eravon-url.desktop"
  for s in 16 24 32 48 64 128 256 512; do
    install -Dm644 "packaging/icon/hicolor/$s.png" "$root/usr/share/icons/hicolor/${s}x${s}/apps/eravon-app.png"
  done
  install -Dm644 packaging/icon/eravon.svg "$root/usr/share/icons/hicolor/scalable/apps/eravon-app.svg"
  install -Dm644 "$WORK/copyright" "$root/usr/share/doc/eravon-app/copyright"
  "$PACK" own-licences --into "$root/usr/share/doc/eravon-app"
  install -Dm644 "$WORK/THIRD-PARTY-LICENSES.txt" "$root/usr/share/doc/eravon-app/THIRD-PARTY-LICENSES.txt"
}

# .deb
DEB_ROOT="$WORK/deb"
stage "$DEB_ROOT"
mkdir -p "$DEB_ROOT/DEBIAN"
SIZE="$(du -sk "$DEB_ROOT/usr" | cut -f1)"
sed -e "s/@VERSION@/$VERSION/" -e "s/@ARCH@/$DEB_ARCH/" -e "s/@SIZE@/$SIZE/" packaging/linux/control > "$DEB_ROOT/DEBIAN/control"
DEB="$DIST/eravon-app_${VERSION}_${DEB_ARCH}.deb"
dpkg-deb --root-owner-group --build "$DEB_ROOT" "$DEB"
( cd "$DIST" && sha256sum "$(basename "$DEB")" > "SHA256SUMS-linux-$ARCH.txt" )

# AppImage
APPDIR="$WORK/ERAVON.AppDir"
stage "$APPDIR"
cp packaging/linux/eravon-app.desktop "$APPDIR/eravon-app.desktop"
cp packaging/icon/hicolor/256.png "$APPDIR/eravon-app.png"
cat > "$APPDIR/AppRun" <<'EOF'
#!/bin/sh
HERE="$(dirname "$(readlink -f "$0")")"
[ "$#" -eq 0 ] && set -- window
exec "$HERE/usr/bin/eravon-app" "$@"
EOF
chmod 755 "$APPDIR/AppRun"
ln -s eravon-app.png "$APPDIR/.DirIcon"
RUNTIME="${APPIMAGE_RUNTIME:-$WORK/runtime-$ARCH}"
[ -f "$RUNTIME" ] || curl -fsSL -o "$RUNTIME" "$RUNTIME_URL"
"$PACK" appimage-runtime "$RUNTIME" --arch "$ARCH"
mksquashfs "$APPDIR" "$WORK/image.squashfs" -root-owned -noappend -comp zstd -quiet -no-xattrs
APPIMAGE="$DIST/ERAVON-$VERSION-$ARCH.AppImage"
cat "$RUNTIME" "$WORK/image.squashfs" > "$APPIMAGE"
chmod 755 "$APPIMAGE"

rm -rf "$WORK"
( cd "$DIST" && sha256sum "$(basename "$DEB")" "$(basename "$APPIMAGE")" > "SHA256SUMS-linux-$ARCH.txt" )
echo "built: $DEB"
echo "built: $APPIMAGE"
