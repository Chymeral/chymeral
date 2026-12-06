"""Measure ring press to host present for four set_node requests versus one scene_batch."""
import argparse
import ctypes
import json
import math
import os
from pathlib import Path
import platform
import re
import shutil
import statistics
import subprocess
import tarfile
import tempfile
import time

HERE = Path(__file__).resolve().parent
WINDOWS = os.name == "nt"
HITS = ["Background received the click", "Updated the ring and curve", "Curve received the click"]


def read(path):
    return path.read_text(encoding="utf-8", errors="replace") if path.exists() else ""


def wait_for(predicate, process, label, timeout):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if predicate():
            return
        if process.poll() is not None:
            raise RuntimeError(f"El host terminó antes de {label} ({process.returncode})")
        time.sleep(0.012)
    raise TimeoutError(f"Tiempo agotado esperando {label}")


def window_clicker(pid):
    if not WINDOWS:
        bundled = HERE / "bin" / "xdotool"
        tool = str(bundled) if bundled.is_file() else shutil.which("xdotool")
        xenv = os.environ.copy()
        if bundled.is_file():
            library = str(HERE / "lib")
            previous = xenv.get("LD_LIBRARY_PATH")
            xenv["LD_LIBRARY_PATH"] = library if not previous else library + ":" + previous
        if not tool:
            raise RuntimeError("Instala xdotool o usa --manual.")
        wins = subprocess.check_output([tool, "search", "--all", "--pid", str(pid),
                                        "--name", "^Chymeral"], text=True, env=xenv).splitlines()
        if len(wins) != 1:
            raise RuntimeError(f"No se identificó una única ventana X11 para el PID {pid}")
        subprocess.run([tool, "windowraise", wins[0]], check=True, env=xenv)

        def click(x, y):
            subprocess.run([tool, "mousemove", "--window", wins[0], str(x), str(y),
                            "click", "1"], check=True, env=xenv)
        return click

    from ctypes import wintypes
    user = ctypes.WinDLL("user32", use_last_error=True)
    callback = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    handles = []

    def visit(hwnd, _):
        owner = wintypes.DWORD()
        hwnd = wintypes.HWND(hwnd)
        user.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and user.IsWindowVisible(hwnd):
            title = ctypes.create_unicode_buffer(256)
            user.GetWindowTextW(hwnd, title, len(title))
            if title.value.startswith("Chymeral"):
                handles.append(hwnd)
        return True

    user.EnumWindows(callback(visit), 0)
    if len(handles) != 1:
        raise RuntimeError(f"No se identificó una única ventana Win32 para el PID {pid}")
    hwnd = handles[0]
    scale = user.GetDpiForWindow(hwnd) / 96

    def click(x, y):
        point = (round(y * scale) << 16) | round(x * scale)
        for message, button in [(0x0200, 0), (0x0201, 1), (0x0202, 0)]:
            if not user.PostMessageW(hwnd, message, button, point):
                raise ctypes.WinError(ctypes.get_last_error())
    return click


def run_trial(args, folder, trial, sdk, variant):
    prefix = folder / f"{trial:02}-{sdk}-{variant}"
    hostlog = prefix.with_suffix(".host.log")
    clientlog = prefix.with_suffix(".client.log")
    command = [str(args.rust)] if sdk == "rust" else [str(args.node), str(args.js)]
    if variant == "batch":
        command.append("--scene-batch")
    env = dict(os.environ, CHYMERAL_CONFIG=os.devnull, CHYMERAL_SHELL=str(args.node),
               CHYMERAL_SCENE_TIMING="1", M27_COMMAND=json.dumps(command),
               M27_CLIENT_LOG=str(clientlog), NODE_OPTIONS=f'--require="{(HERE / "probe-shell.cjs").as_posix()}"')
    if not WINDOWS:
        env.update(CHYMERAL_FORCE_X11="1", WINIT_X11_SCALE_FACTOR="1")
    final = 4 if variant == "batch" else 7
    timeout = 120 if args.manual else 25
    with hostlog.open("wb") as log:
        process = subprocess.Popen([str(args.host)], env=env, stdout=log, stderr=log,
                                   creationflags=subprocess.CREATE_NO_WINDOW if WINDOWS else 0)
        try:
            wait_for(lambda: "scene_frame mutations=3 " in read(hostlog), process, "la escena inicial", timeout)
            if args.manual:
                print(f"{sdk} / {variant}: pulsa hueco, banda y curva azul.", flush=True)
            else:
                click = window_clicker(process.pid)
                click(140, 140)
                wait_for(lambda: HITS[0] in read(clientlog), process, "el fondo", timeout)
                time.sleep(0.12 + (trial * 7 % 17) / 1000)
                click(190, 140)
                wait_for(lambda: f"scene_frame mutations={final} " in read(hostlog) and
                         HITS[1] in read(clientlog), process, "la escena actualizada", timeout)
                click(325, 175)
            if process.wait(timeout=timeout) != 0:
                raise RuntimeError("El host terminó con error")
        finally:
            if process.poll() is None:
                process.terminate()
                process.wait(timeout=10)
    if read(Path(str(clientlog) + ".exit")) != "0":
        raise RuntimeError(f"El cliente terminó con error: {clientlog}")
    if [line for line in read(clientlog).splitlines() if line in HITS] != HITS:
        raise RuntimeError(f"Secuencia de destinos inesperada: {clientlog}")
    log = read(hostlog)
    presses = [int(s) for s in re.findall(r"^scene_primary_press elapsed_us=(\d+) target=", log, re.M)]
    frames = [(int(n), int(t)) for n, t in re.findall(r"^scene_frame mutations=(\d+) elapsed_us=(\d+)", log, re.M)]
    updates = [(n, t) for n, t in frames if n > 3]
    if (len(presses) != 3 or not updates or updates[-1][0] != final or
            not presses[1] <= updates[0][1] <= updates[-1][1] <= presses[2]):
        raise RuntimeError(f"No se pudo correlacionar el clic con el estado final: {hostlog}")
    return dict(trial=trial, sdk=sdk, variant=variant, frames=len(updates),
                first_ms=(updates[0][1]-presses[1])/1000, complete_ms=(updates[-1][1]-presses[1])/1000)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key, filename in [("host", "chymeral"), ("rust", "rust-probe"), ("node", "node"), ("js", "node-probe.mjs")]:
        parser.add_argument("--" + key, type=Path, default=HERE / "bin" / filename)
    parser.add_argument("--pairs", type=int, default=20)
    parser.add_argument("--manual", action="store_true", help="El operador hace los tres clics de cada pasada")
    parser.add_argument("--out", type=Path, default=HERE / "resultados")
    args = parser.parse_args()
    if args.pairs < 1:
        parser.error("--pairs debe ser positivo")
    for key in ("host", "rust", "node", "js"):
        setattr(args, key, getattr(args, key).resolve(strict=True))
    if not WINDOWS and not os.environ.get("DISPLAY"):
        parser.error("Abre una terminal en la sesión X11")
    args.out.mkdir(exist_ok=True, parents=True)
    folder = Path(tempfile.mkdtemp(prefix="m27-latencia-", dir=args.out)).resolve()
    records = []
    meta = dict(system=platform.platform(), backend="Win32" if WINDOWS else "X11",
                display=os.environ.get("DISPLAY"), manual=args.manual, pairs=args.pairs)
    if (HERE / "BUILD.txt").is_file():
        shutil.copyfile(HERE / "BUILD.txt", folder / "BUILD.txt")
    try:
        for trial in range(1, args.pairs + 1):
            sdks = ["rust", "node"] if trial % 2 else ["node", "rust"]
            for sdk in sdks:
                variants = ["sequential", "batch"] if (trial % 2 == 1) == (sdk == "rust") else ["batch", "sequential"]
                for variant in variants:
                    row = run_trial(args, folder, trial, sdk, variant)
                    records.append(row)
                    print(f"{trial}/{args.pairs} {sdk} {variant}: {row['complete_ms']:.3f} ms", flush=True)
        stats = []
        for sdk in ("rust", "node"):
            for variant in ("sequential", "batch"):
                values = sorted(r["complete_ms"] for r in records if r["sdk"] == sdk and r["variant"] == variant)
                stats.append(dict(sdk=sdk, variant=variant, samples=len(values), median_ms=statistics.median(values),
                                  p95_ms=values[math.ceil(0.95*len(values))-1]))
        meta.update(status="OK", statistics=stats)
        print(json.dumps(stats, indent=2))
    except BaseException as err:
        meta.update(status="INCOMPLETA", error=str(err))
        raise
    finally:
        (folder / "comparacion.json").write_text(json.dumps(dict(**meta, samples=records), indent=2)+"\n")
        archive = Path(str(folder) + ".tar.gz")
        with tarfile.open(archive, "w:gz") as tar:
            tar.add(folder, arcname=folder.name)
        print(f"Informe para devolver: {archive}", flush=True)


if __name__ == "__main__":
    main()
