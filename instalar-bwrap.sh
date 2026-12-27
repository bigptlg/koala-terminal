#!/usr/bin/env bash
# Única dependência do AppImage: o bubblewrap do sistema.
set -euo pipefail
sudo apt update
sudo apt install -y bubblewrap
# O Ubuntu 24.04 (base do Zorin 18) pode bloqueá-lo através do AppArmor.
if ! bwrap --ro-bind / / true 2>/dev/null; then
  sudo apt install -y apparmor-profiles apparmor-utils
  sudo install -m 0644 /usr/share/apparmor/extra-profiles/bwrap-userns-restrict \
    /etc/apparmor.d/bwrap-userns-restrict
  sudo apparmor_parser -r /etc/apparmor.d/bwrap-userns-restrict
  bwrap --ro-bind / / true
fi
echo "bubblewrap pronto."
