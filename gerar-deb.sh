#!/usr/bin/env bash
# Gera o koala_<versão>_<arquitetura>.deb. Compilar na distribuição mais antiga
# que se quer servir (Ubuntu 24.04), porque o binário exige essa glibc ou mais.
set -euo pipefail
cd "$(dirname "$0")"
cargo build --release --locked
versao=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
arq=$(dpkg --print-architecture)
raiz=$(mktemp -d)
trap 'rm -rf "$raiz"' EXIT
chmod 755 "$raiz"
install -Dm755 target/release/koala "$raiz/usr/bin/koala"
install -Dm644 pacote/ao.koala.Terminal.desktop "$raiz/usr/share/applications/ao.koala.Terminal.desktop"
install -Dm644 assets/logo.svg "$raiz/usr/share/icons/hicolor/scalable/apps/ao.koala.Terminal.svg"
mkdir "$raiz/DEBIAN"
cat > "$raiz/DEBIAN/control" <<FIM
Package: koala
Version: $versao
Architecture: $arq
Maintainer: Pedro de Oliveira <https://github.com/bigptlg/koala-terminal/issues>
Depends: libc6 (>= 2.39), libgtk-4-1 (>= 4.12), libvte-2.91-gtk4-0 (>= 0.76), bubblewrap, python3, sudo
Recommends: python3-nautilus, pkexec
Section: x11
Priority: optional
Description: Terminal com contentores, ao estilo do Firefox
 Os mesmos ficheiros, contas diferentes em cada separador.
FIM
dpkg-deb --root-owner-group --build "$raiz" "koala_${versao}_${arq}.deb"
