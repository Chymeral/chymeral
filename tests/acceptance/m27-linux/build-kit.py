"""Build the desktop acceptance kit from three adjacent current-dev worktrees."""

import argparse
import hashlib
import os
import platform
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tempfile


def output(*args):
    return subprocess.check_output(args, text=True).strip()


def digest(path):
    with path.open("rb") as stream:
        result = hashlib.sha256()
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            result.update(chunk)
    return result


def snapshot(repo, inputs):
    result = hashlib.sha256()
    for name in inputs:
        path = repo / name
        for entry in sorted(path.rglob("*")) if path.is_dir() else [path]:
            if entry.is_file():
                result.update(entry.relative_to(repo).as_posix().encode() + b"\0")
                result.update(digest(entry).digest())
    return result.hexdigest()


def bundle_x11_input(kit, binaries, licenses):
    # Carry the input helper so a live Xfce session needs no package installation.
    xdotool = shutil.which("xdotool")
    if not xdotool:
        raise SystemExit("Install xdotool to build the X11 latency kit.")
    linked = re.search(r"libxdo\.so\.3 => (/\S+)", output("ldd", xdotool))
    if not linked:
        raise SystemExit("Could not locate the libxdo.so.3 used by xdotool.")
    (kit / "lib").mkdir()
    shutil.copy2(xdotool, binaries / "xdotool")
    shutil.copy2(linked[1], kit / "lib/libxdo.so.3")
    for package in ("xdotool", "libxdo3"):
        shutil.copyfile(Path("/usr/share/doc") / package / "copyright", licenses / package)


def build(output_dir, node_license, bundle_xdotool):
    here = Path(__file__).resolve().parent
    host = here.parents[2]
    rust = host.parent / "chymeral-rust-sdk"
    js = host.parent / "chymeral-node-sdk"
    node = Path(output("node", "-p", "process.execPath"))
    license_file = node_license or node.parent.parent / "LICENSE"
    if not license_file.is_file():
        raise SystemExit("Supply the license from this Node distribution with --node-license.")
    if platform.system() != "Linux":
        raise SystemExit("Build the kit with Linux toolchains.")
    arch = platform.machine()
    info = [f"Linux {arch}; {output('getconf', 'GNU_LIBC_VERSION')}",
            output("rustc", "-V"), f"Node {output(node, '--version')}", "Cargo profile: release (host and Rust probe)"]
    for repo, inputs in [
        (host, ["Cargo.toml", "Cargo.lock", "src", "branding"]),
        (rust, ["Cargo.toml", "Cargo.lock", "src", "examples/clp_vector_probe.rs"]),
        (js, ["package.json", "package-lock.json", "src", "examples/clp-vector-probe.ts"]),
    ]:
        if output("git", "-C", repo, "branch", "--show-current") != "current-dev":
            raise SystemExit(f"Expected current-dev in {repo}")
        info.append(f"{repo.name} current-dev {output('git', '-C', repo, 'rev-parse', 'HEAD')}"
                    f" (build inputs SHA-256 {snapshot(repo, inputs)})")

    subprocess.run(["cargo", "build", "--release", "--locked", "--bin", "chymeral", "--target-dir", host / "target"], cwd=host, check=True)
    subprocess.run(["cargo", "build", "--release", "--locked", "--example", "clp_vector_probe", "--target-dir", rust / "target"], cwd=rust, check=True)

    output_dir.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="m27-kit-") as tmp:
        kit = Path(tmp) / f"m27-linux-{arch}"
        binaries = kit / "bin"
        licenses = kit / "licenses"
        binaries.mkdir(parents=True)
        licenses.mkdir()
        for source, name in [(host / "target/release/chymeral", "chymeral"),
                             (rust / "target/release/examples/clp_vector_probe", "rust-probe")]:
            subprocess.run(["strip", "-o", binaries / name, source], check=True)
            (binaries / name).chmod(0o755)
        if bundle_xdotool:
            bundle_x11_input(kit, binaries, licenses)
        shutil.copy2(node, binaries / "node")
        subprocess.run([js / "node_modules/.bin/esbuild", "examples/clp-vector-probe.ts",
                        "--bundle", "--platform=node", "--format=esm", "--target=node22",
                        f"--outfile={binaries / 'node-probe.mjs'}"], cwd=js, check=True)
        for src, name in [(host / "LICENSE", "host"), (rust / "LICENSE", "rust-sdk"),
                          (js / "LICENSE", "node-sdk"), (license_file, "node-runtime")]:
            shutil.copyfile(src, licenses / name)
        for name in ["client.sh", "run.sh", "measure.mjs", "compare.py", "probe-shell.cjs", "README.md"]:
            shutil.copyfile(here / name, kit / name)
            if name.endswith(".sh"):
                (kit / name).chmod(0o755)
        glibc = []
        executables = [binaries / name for name in ("chymeral", "rust-probe", "node")]
        if bundle_xdotool:
            executables.extend([binaries / "xdotool", kit / "lib/libxdo.so.3"])
        for executable in executables:
            versions = re.findall(r"\bGLIBC_(\d+)\.(\d+)\b", output("readelf", "-V", executable))
            glibc.extend((int(major), int(minor)) for major, minor in versions)
        major, minor = max(glibc)
        info.append(f"Minimum GLIBC symbol version: {major}.{minor}")
        (kit / "BUILD.txt").write_text("\n".join(info) + "\n")
        (kit / "ARCH").write_text(arch + "\n")
        hashes = [f"{digest(p).hexdigest()}  {p.relative_to(kit)}\n"
                  for p in sorted(kit.rglob("*")) if p.is_file()]
        (kit / "SHA256SUMS").write_text("".join(hashes))
        archive = output_dir / (kit.name + ".tar.gz")
        # Finish writing before replacing an earlier build at the same destination.
        with tempfile.TemporaryDirectory(dir=output_dir) as staging:
            staged = Path(staging) / archive.name
            with tarfile.open(staged, "w:gz", compresslevel=5) as tar:
                tar.add(kit, arcname=kit.name)
            checksum = digest(staged).hexdigest()
            os.replace(staged, archive)
            manifest = Path(staging) / (archive.name + ".sha256")
            manifest.write_text(f"{checksum}  {archive.name}\n")
            os.replace(manifest, output_dir / manifest.name)
        print(f"{checksum}  {archive}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output_directory", type=Path)
    parser.add_argument("--node-license", type=Path)
    parser.add_argument("--bundle-xdotool", action="store_true", help="Include Ubuntu xdotool and libxdo for an offline X11 comparison")
    args = parser.parse_args()
    build(args.output_directory.resolve(), args.node_license, args.bundle_xdotool)
