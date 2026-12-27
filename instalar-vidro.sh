#!/usr/bin/env bash
# Extensão do GNOME Shell que faz o desfoque do tema Vidro. Sem sudo.
#   ./instalar-vidro.sh            copia a extensão (depois termine a sessão)
#   ./instalar-vidro.sh ativar     ativa-a
#   ./instalar-vidro.sh remover
set -euo pipefail
cd "$(dirname "$0")"
uuid=koala-vidro@local
destino="${XDG_DATA_HOME:-$HOME/.local/share}/gnome-shell/extensions/$uuid"
case "${1:-instalar}" in
  instalar)
    gnome-shell --version | grep -Eq ' 46([.]|$)' || { echo "Esta extensão é para o GNOME 46."; exit 1; }
    gnome-extensions disable caixas-vidro@local 2>/dev/null || true
    rm -rf "$(dirname "$destino")/caixas-vidro@local"  # nome antigo
    mkdir -p "$destino"
    install -m 644 extensao/$uuid/* "$destino/"
    echo "Termine a sessão, volte a entrar e corra: ./instalar-vidro.sh ativar" ;;
  ativar) gnome-extensions enable "$uuid"; gnome-extensions info "$uuid" ;;
  remover) gnome-extensions disable "$uuid" || true; rm -rf "$destino" ;;
  *) echo "Uso: $0 [instalar|ativar|remover]"; exit 2 ;;
esac
