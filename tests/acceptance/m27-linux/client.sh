#!/usr/bin/env bash
# Chymeral starts this script in its own PTY with the session's CLP environment.
set -u
kit=$(cd -- "$(dirname -- "$0")" && pwd)
case "$M27_SDK" in
    rust) command=("$kit/bin/rust-probe") ;;
    node) command=("$kit/bin/node" "$kit/bin/node-probe.mjs") ;;
    *) exit 2 ;;
esac
case "$M27_MODE" in
    visual) ;;
    overlap|stroke-styles) command+=("--$M27_MODE") ;;
    *) exit 2 ;;
esac
(
    if [[ $M27_MODE == visual ]]; then printf '%s\n' "$BASHPID" >"$M27_LOG.client.pid"; fi
    exec "${command[@]}"
) >"$M27_LOG.client.log" 2>&1
status=$?
printf '%s\n' "$status" >"$M27_LOG.exit"
exit "$status"
