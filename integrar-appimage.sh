#!/usr/bin/env bash
# Põe o AppImage no menu de aplicações com o seu logo (e assim também na dock).
#   ./integrar-appimage.sh [caminho/do/Koala.AppImage]
#   ./integrar-appimage.sh remover
set -euo pipefail
dados="${XDG_DATA_HOME:-$HOME/.local/share}"
entrada="$dados/applications/ao.koala.Terminal.desktop"
icone="$dados/icons/hicolor/scalable/apps/ao.koala.Terminal.svg"

# Entrada deixada pelo nome antigo (Caixas).
rm -f "$dados/applications/ao.caixas.Terminal.desktop" \
  "$dados/icons/hicolor/scalable/apps/ao.caixas.Terminal.svg"

if [ "${1:-}" = remover ]; then
  rm -f "$entrada" "$icone"
  echo "Removido do menu."
  exit 0
fi

pasta="$(cd "$(dirname "$0")" && pwd)"
appimage="$(realpath "${1:-$pasta/Koala-x86_64.AppImage}")"
[ -f "$appimage" ] || { echo "Não encontrei o AppImage: $appimage"; exit 1; }
logo="$pasta/assets/logo.svg"
[ -f "$logo" ] || { logo="$pasta/pacote/ao.koala.Terminal.svg"; echo "Sem assets/logo.svg: a usar o ícone antigo."; }

# Instalado pelo Portix ou outro gestor: uma segunda entrada tapava o ícone dele.
if grep -ls '^X-AppImage-Version=' "$dados"/applications/*.desktop 2>/dev/null |
    xargs -r -d '\n' grep -qx 'StartupWMClass=ao.koala.Terminal'; then
  echo "O Koala já está no menu através de um gestor de AppImages; nada a fazer."
  exit 0
fi
chmod +x "$appimage"
install -Dm644 "$logo" "$icone"
touch "$dados/icons/hicolor"
mkdir -p "$dados/applications"
cat > "$entrada" <<FIM
[Desktop Entry]
Type=Application
Name=Koala
Comment=Terminal com contentores
Exec="$appimage"
Icon=$icone
Categories=System;TerminalEmulator;
StartupWMClass=ao.koala.Terminal
FIM
echo "Pronto. «Koala» está no menu. Se mudar o AppImage de sítio, corra este script de novo."
