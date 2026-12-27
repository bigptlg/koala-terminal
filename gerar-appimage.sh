#!/usr/bin/env bash
# Gera o Koala-x86_64.AppImage. Correr no Ubuntu 24.04 / Zorin 18.
# Precisa de: cargo, libgtk-4-dev, libvte-2.91-gtk4-dev, curl, file
set -euo pipefail
cd "$(dirname "$0")"
# Dentro de um terminal que é um AppImage, estas variáveis são herdadas e o
# appimagetool passa a procurar a AppDir na pasta errada (OWD).
unset OWD APPIMAGE APPDIR ARGV0
cargo build --release
mkdir -p ferramentas
L=ferramentas/linuxdeploy-x86_64.AppImage
[ -x "$L" ] || { curl -fL -o "$L" \
  https://github.com/linuxdeploy/linuxdeploy/releases/download/continuous/linuxdeploy-x86_64.AppImage
  chmod +x "$L"; }
rm -rf AppDir
# O seu logo, se existir; senão o ícone antigo.
logo=assets/logo.svg
[ -f "$logo" ] || { logo=pacote/ao.koala.Terminal.svg; echo "Sem assets/logo.svg: a usar o ícone antigo."; }
# O ícone do ficheiro AppImage tem de ser PNG: convertemos o SVG para 256x256.
# O nome tem de ser igual ao Icon= do .desktop.
temp=$(mktemp -d)
trap 'rm -rf "$temp"' EXIT
png="$temp/ao.koala.Terminal.png"
# Um Python de pyenv/conda não vê o «gi» do sistema: procurar um que veja.
PYTHON=
for p in /usr/bin/python3 python3 /usr/bin/python3.12; do
  if "$p" -I -c 'import gi; gi.require_version("GdkPixbuf", "2.0"); from gi.repository import GdkPixbuf' 2>/dev/null; then
    PYTHON=$p; break
  fi
done
[ -n "$PYTHON" ] || { echo "Falta o python3-gi: sudo apt install python3-gi gir1.2-gdkpixbuf-2.0"; exit 1; }
"$PYTHON" -I - "$logo" "$png" <<'PY'
import sys, gi
gi.require_version('GdkPixbuf', '2.0')
from gi.repository import GdkPixbuf
logo = GdkPixbuf.Pixbuf.new_from_file_at_scale(sys.argv[1], 256, 256, True)
# Um logo que não seja quadrado fica centrado sobre fundo transparente.
tela = GdkPixbuf.Pixbuf.new(GdkPixbuf.Colorspace.RGB, True, 8, 256, 256)
tela.fill(0)
l, a = logo.get_width(), logo.get_height()
logo.copy_area(0, 0, l, a, tela, (256 - l) // 2, (256 - a) // 2)
tela.savev(sys.argv[2], 'png', [], [])
PY
export APPIMAGE_EXTRACT_AND_RUN=1
"$L" --appdir AppDir \
  --executable target/release/koala \
  --desktop-file pacote/ao.koala.Terminal.desktop \
  --icon-file "$png"

# O Portix só extrai o .desktop da raiz: tem de ser um ficheiro, não um atalho.
# Sem isto mostra o nome do ficheiro e a dock não reconhece a janela.
cp --remove-destination AppDir/usr/share/applications/ao.koala.Terminal.desktop \
  AppDir/ao.koala.Terminal.desktop

# Ícones em todos os sítios onde um instalador os possa procurar, como
# ficheiros verdadeiros (há extratores que não seguem atalhos).
install -Dm644 "$logo" AppDir/usr/share/icons/hicolor/scalable/apps/ao.koala.Terminal.svg
cp --remove-destination "$png" AppDir/ao.koala.Terminal.png
cp --remove-destination "$png" AppDir/.DirIcon

# Empacotar à parte: o linuxdeploy voltaria a criar o atalho.
(cd "$temp" && "$OLDPWD/$L" --appimage-extract >/dev/null)
LDAI_OUTPUT=Koala-x86_64.AppImage \
  "$temp/squashfs-root/usr/bin/linuxdeploy-plugin-appimage" --appdir AppDir
