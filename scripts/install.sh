#!/bin/sh
# Installs couqs (chyls and chyls-lsp) from the latest GitHub release.
# Linux, macOS and Android (Termux).
set -e

REPO="MISYI-qh/couqs"
os="$(uname -s)"
arch="$(uname -m)"
termux=0
if [ "$(uname -o 2>/dev/null)" = "Android" ]; then termux=1; fi

case "$os-$arch" in
  Linux-x86_64)  target="x86_64-unknown-linux-gnu" ;;
  Linux-aarch64)
    if [ "$termux" = "1" ]; then
      target="aarch64-linux-android"
    else
      echo "No ready-made build for Linux on ARM yet. Build from source:"
      echo "  cargo install --git https://github.com/$REPO --bins"
      exit 1
    fi ;;
  Darwin-arm64)  target="aarch64-apple-darwin" ;;
  Darwin-x86_64) target="x86_64-apple-darwin" ;;
  *)
    echo "Unsupported system: $os $arch"
    echo "Build from source: cargo install --git https://github.com/$REPO --bins"
    exit 1 ;;
esac

if [ "$termux" = "1" ]; then
  dest="${PREFIX:-/data/data/com.termux/files/usr}/bin"
else
  dest="${COUQS_INSTALL_DIR:-$HOME/.local/bin}"
fi
mkdir -p "$dest"

url="https://github.com/$REPO/releases/latest/download/couqs-$target.tar.gz"
tmp="$(mktemp -d)"
echo "Downloading $url"
curl -fsSL "$url" -o "$tmp/couqs.tar.gz"
tar -xzf "$tmp/couqs.tar.gz" -C "$tmp"
cp "$tmp/chyls" "$tmp/chyls-lsp" "$dest/"
chmod +x "$dest/chyls" "$dest/chyls-lsp"
rm -rf "$tmp"

echo "Installed chyls and chyls-lsp to $dest"
case ":$PATH:" in
  *":$dest:"*) ;;
  *) echo "Add $dest to your PATH to use them." ;;
esac
echo "Try it: chyls --version"
