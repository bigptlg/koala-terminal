#!/usr/bin/env bash
# Instalação no ZorinOS 18 (base Ubuntu 24.04). Correr como utilizador normal.
set -euo pipefail
cd "$(dirname "$0")"

[ "$(id -u)" -ne 0 ] || { echo "Não corra este script com sudo."; exit 1; }

sudo apt update
sudo apt install -y build-essential pkg-config libgtk-4-dev libvte-2.91-gtk4-dev

if ! command -v cargo >/dev/null; then
  echo "Falta o Rust. Instale-o em https://rustup.rs e volte a correr este script."
  exit 1
fi

./instalar-bwrap.sh

cargo build --release
install -Dm755 target/release/koala "$HOME/.local/bin/koala"

mkdir -p "$HOME/.local/share/applications"
cat > "$HOME/.local/share/applications/ao.koala.Terminal.desktop" <<FIM
[Desktop Entry]
Type=Application
Name=Koala
Comment=Terminal com contentores
Exec="$HOME/.local/bin/koala"
Icon=utilities-terminal
Categories=System;TerminalEmulator;
StartupWMClass=ao.koala.Terminal
FIM

echo "Pronto. Abra «Koala» no menu de aplicações."
