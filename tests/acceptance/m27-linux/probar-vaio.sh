#!/usr/bin/env bash
# Ejecutar con bash desde la carpeta de la unidad USB.
set -eu
usb=$(cd -- "$(dirname -- "$0")" && pwd)
cd "$usb"
sha256sum --check m27-linux-x86_64.tar.gz.sha256
work=$(mktemp -d "${TMPDIR:-/tmp}/chymeral-latencia-XXXXXXXX")
tar -xzf m27-linux-x86_64.tar.gz -C "$work"
cd "$work/m27-linux-x86_64"
sha256sum --quiet --check SHA256SUMS
if [[ -z ${DISPLAY:-} || ${XDG_SESSION_TYPE:-x11} != x11 ]]; then
    echo 'Abre una terminal en el escritorio X11 del VAIO.' >&2
    exit 1
fi
echo 'Durante la prueba automática deja el ratón y el teclado quietos y las ventanas visibles.'
mkdir -p "$usb/resultados" "$work/informes"
status=0
python3 compare.py --out "$work/informes" "$@" || status=$?
shopt -s nullglob
for archive in "$work"/informes/*.tar.gz; do
    cp -- "$archive" "$usb/resultados/"
    cmp "$archive" "$usb/resultados/${archive##*/}"
    printf 'Informe copiado al USB: %s\n' "$usb/resultados/${archive##*/}"
done
exit "$status"
