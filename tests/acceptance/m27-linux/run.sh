#!/usr/bin/env bash
set -euo pipefail
kit=$(cd -- "$(dirname -- "$0")" && pwd)
cd -- "$kit"
sdks=(rust node)
modes=(visual overlap stroke-styles)
stage_label=''
if (( $# )); then
    if [[ $# != 1 || $1 != --rust-visual ]]; then echo 'Uso: ./run.sh [--rust-visual]' >&2; exit 2; fi
    sdks=(rust)
    modes=(visual)
    stage_label=' (rust / visual)'
fi
if [[ $(uname -s) != Linux ]]; then echo 'Ejecuta la prueba en Linux.' >&2; exit 1; fi
if [[ $(uname -m) != "$(cat ARCH)" ]]; then
    echo "Este kit es para $(cat ARCH); este equipo es $(uname -m)." >&2; exit 1
fi
sha256sum --check --quiet SHA256SUMS
mkdir -p resultados
report=$(mktemp -d "$kit/resultados/m27-$(date -u +%Y%m%dT%H%M%SZ)-XXXXXX")
summary="$report/resultado.txt"
record() { printf '%s\n' "$*" | tee -a "$summary"; }
finish() {
    status=$?
    trap - EXIT
    if ((status != 0)); then record "Resultado: INCOMPLETA. Consulta los registros de la etapa indicada."; fi
    tar -C "$report" -czf "$report.tar.gz" .
    printf '\nInforme para devolver: %s.tar.gz\n' "$report"
    exit "$status"
}
trap finish EXIT
trap 'exit 130' INT
cp BUILD.txt "$report/"
record "Inicio UTC: $(date -u +%FT%TZ)"
record "Sistema: $(uname -srm); $(getconf GNU_LIBC_VERSION)"
if [[ -r /etc/os-release ]]; then grep '^PRETTY_NAME=' /etc/os-release >>"$summary"; fi
record "Escritorio: ${XDG_CURRENT_DESKTOP:-desconocido}; sesión: ${XDG_SESSION_TYPE:-desconocida}"
scope=NATIVA
if grep -Eiq 'microsoft|wsl' /proc/sys/kernel/osrelease || [[ -n ${WSL_DISTRO_NAME:-} ]]; then
    scope=ENSAYO_WSL
elif [[ -n ${SSH_CONNECTION:-} || -n ${SSH_TTY:-} ]]; then
    scope=ENSAYO_REMOTO
fi
record "Entorno: $scope"
if [[ -n $stage_label ]]; then record "Alcance: solo rust / visual"; fi
# Select one window backend explicitly so that the evidence identifies it.
if [[ ${XDG_SESSION_TYPE:-} == x11 && -n ${DISPLAY:-} ]]; then backend=X11
elif [[ -n ${WAYLAND_DISPLAY:-} ]]; then backend=Wayland
elif [[ -n ${DISPLAY:-} ]]; then backend=X11
else record 'Falta una sesión gráfica. Abre una terminal en el escritorio.'; exit 1; fi
if [[ $backend == X11 ]]; then export CHYMERAL_FORCE_X11=1; else unset DISPLAY CHYMERAL_FORCE_X11; fi
record "Backend de la prueba: $backend"
node_version=$("$kit/bin/node" --version)
record "Runtime Node incluido: $node_version"
export CHYMERAL_CONFIG=/dev/null CHYMERAL_SHELL="$kit/client.sh"

incomplete=0
for sdk in "${sdks[@]}"; do
    for mode in "${modes[@]}"; do
        export M27_SDK="$sdk" M27_MODE="$mode" M27_LOG="$report/$sdk-$mode"
        record "Ejecutando $sdk / $mode"
        if [[ $mode == visual ]]; then
            printf '%s\n' 'Con las dos figuras visibles, deja el equipo quieto hasta el aviso «Puedes hacer los clics».' \
              'Después haz tres clics con el botón principal:' \
              '  1. En el centro del anillo turquesa, sobre el fondo oscuro.' \
              '  2. En la banda turquesa. El anillo se mueve a la derecha, pasa a coral y su hueco se estrecha.' \
              '  3. En la curva, ahora azul, más baja y más gruesa. La ventana se cierra.'
            if ! "$kit/bin/node" "$kit/measure.mjs" | tee -a "$summary"; then
                record "INCOMPLETA $sdk / $mode. Consulta las mediciones y los registros de esta etapa."
                incomplete=1
                continue
            fi
        else
            if ! timeout 90s "$kit/bin/chymeral" >"$M27_LOG.host.log" 2>&1; then
                record "INCOMPLETA $sdk / $mode. El host no completó esta etapa."
                incomplete=1
                continue
            fi
        fi
        if [[ ! -f $M27_LOG.exit || $(<"$M27_LOG.exit") != 0 ]]; then
            record "INCOMPLETA $sdk / $mode. El cliente no terminó correctamente."
            incomplete=1
            continue
        fi
        case "$mode" in
            visual)
                if ! awk '
                    /^Background received the click$/ && step == 0 { step=1; next }
                    /^Updated the ring and curve$/ && step == 1 { step=2; next }
                    /^Curve received the click$/ && step == 2 { step=3 }
                    END { exit (step != 3) }
                ' "$M27_LOG.client.log"; then
                    record "INCOMPLETA $sdk / $mode. Falta la secuencia de clics fondo → anillo → curva."
                    incomplete=1
                    continue
                fi
                printf '¿Viste el hueco, el cambio del anillo y la curva azul en la nueva posición? [s/n] '
                read -r answer
                if [[ $answer != [sS] ]]; then
                    record "INCOMPLETA $sdk / $mode. La comprobación visual no fue confirmada."
                    incomplete=1
                    continue
                fi
                ;;
            overlap|stroke-styles)
                expected='Precise path, rectangle and alpha-image overlaps passed'
                if [[ $mode == stroke-styles ]]; then expected='Open curve caps, corner joins and miter cutoff passed'; fi
                if ! grep -Fxq "$expected" "$M27_LOG.client.log"; then
                    record "INCOMPLETA $sdk / $mode. Falta la confirmación del cliente."
                    incomplete=1
                    continue
                fi ;;
        esac
        record "OK $sdk / $mode"
    done
done
if ((incomplete)); then exit 1; fi
if [[ $scope == NATIVA ]]; then
    printf '¿Hiciste la prueba en la sesión gráfica local del equipo Linux que quieres validar? [s/n] '
    read -r answer
    if [[ $answer != [sS] ]]; then scope=ENSAYO; fi
fi
record "Resultado: $scope OK$stage_label"
