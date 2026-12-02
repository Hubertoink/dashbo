"""Verify the bundled Linux Muso under Xvfb with a fresh library and no playback."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import signal
import socket
import struct
import subprocess
import sys
import tempfile
import time


def command(address, action, query=None, verify_peer=None):
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as peer:
        peer.settimeout(20)
        peer.connect(str(address))
        if verify_peer:
            pid, _, _ = struct.unpack("3i", peer.getsockopt(socket.SOL_SOCKET, socket.SO_PEERCRED, 12))
            verify_peer(pid)
        peer.sendall(json.dumps({"version": 1, "action": action, "value": None, "query": query}).encode() + b"\n")
        with peer.makefile("rb") as stream:
            response = json.loads(stream.readline(65536))
        peer.sendall(b"\x01")
        if response.get("version") != 1 or "data" not in response:
            raise RuntimeError(f"Muso {action}: {response}")
        return response["data"]


def read_process_env(pid):
    variables = Path(f"/proc/{pid}/environ").read_bytes().split(b"\0")
    return dict(item.decode(errors="surrogateescape").split("=", 1) for item in variables if b"=" in item)


def verify_peer_process(pid, dashboard_pid):
    bundled = Path(f"/proc/{dashboard_pid}/exe").resolve(strict=True).with_name("dashbo-muso")
    peer = Path(f"/proc/{pid}/exe").resolve(strict=True)
    if peer.name != bundled.name or not bundled.is_file():
        raise RuntimeError(f"Unexpected Muso executable: {peer}, dashboard sidecar: {bundled}")
    if not bundled.samefile(peer):
        # Extract-and-run keeps Muso in a second extraction of the same AppImage.
        with peer.open("rb") as actual, bundled.open("rb") as expected:
            if hashlib.file_digest(actual, "sha256").digest() != hashlib.file_digest(expected, "sha256").digest():
                raise RuntimeError(f"Socket peer does not match the shipped Muso: {peer}")
    ancestor = pid
    while ancestor > 1 and ancestor != dashboard_pid:
        status = Path(f"/proc/{ancestor}/status").read_text()
        ancestor = int(next(line.split()[1] for line in status.splitlines() if line.startswith("PPid:")))
    if ancestor != dashboard_pid:
        raise RuntimeError(f"Muso pid {pid} is not a child of dashboard pid {dashboard_pid}")
    print(f"Dashboard {dashboard_pid} opened packaged Muso {pid}: {peer}", flush=True)


def verify_ipc(env, process=None, dashboard_pid=None):
    announcement = Path(env["XDG_DATA_HOME"]) / "app.muso.player/desktop-control-v1"
    deadline = time.monotonic() + 60
    while not announcement.exists():
        if (process and process.poll() is not None) or time.monotonic() >= deadline:
            raise RuntimeError("Muso did not announce its Unix socket")
        time.sleep(0.15)
    instance = announcement.read_text()
    if not re.fullmatch(r"[a-fA-F0-9]{32}", instance):
        raise ValueError("Invalid Muso instance ID")
    address = Path(env.get("TMPDIR", "/tmp")) / f"muso-v1-{instance}/socket"
    check = (lambda pid: verify_peer_process(pid, dashboard_pid)) if dashboard_pid else None
    status = command(address, "status", verify_peer=check)
    if status.get("playback") != "stopped" or status.get("hasRecord") is not False:
        raise RuntimeError(f"Unexpected playback in the fresh library: {status}")
    if not isinstance(command(address, "listCrates"), list):
        raise RuntimeError("Muso returned invalid crate data")
    if command(address, "findMusic", {"genre": "Ambient", "year": 2025}) != []:
        raise RuntimeError("Unexpected search result in the fresh library")
    print("Muso Unix socket, playback status, crate listing and genre/year search passed", flush=True)
    return address


def verify(executable):
    with tempfile.TemporaryDirectory(prefix="muso-", dir="/tmp") as tmp:
        profile = Path(tmp)
        env = os.environ.copy()
        env.pop("APPIMAGE", None)
        env.pop("APPDIR", None)
        for key in ["HOME", "XDG_DATA_HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME", "XDG_RUNTIME_DIR", "TMPDIR"]:
            folder = profile / key
            folder.mkdir(mode=0o700)
            env[key] = str(folder)
        env.update({"LIBGL_ALWAYS_SOFTWARE": "1", "WEBKIT_DISABLE_COMPOSITING_MODE": "1", "DASHBO_MUSO_BACKGROUND": "1"})
        focused_window = subprocess.check_output(["xdotool", "getwindowfocus", "-f"]).strip()
        with (profile / "muso.log").open("w+b") as log:
            process = subprocess.Popen([executable, "--open-muso"], env=env, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
            try:
                address = verify_ipc(env, process=process)
                if subprocess.run(["xdotool", "search", "--onlyvisible", "--name", "^Muso$"], capture_output=True).returncode == 0:
                    raise RuntimeError("Cold library commands made the Muso window visible")
                if subprocess.check_output(["xdotool", "getwindowfocus", "-f"]).strip() != focused_window:
                    raise RuntimeError("Cold Muso launch moved focus away from the dashboard")
                owners = []
                command(address, "status", verify_peer=owners.append)
                owner = owners[0]
                # The standalone shortcut must reuse the hidden owner's window
                # and leave its queue/socket intact. Use its own AppRun environment.
                direct_env = read_process_env(owner)
                direct_env.pop("DASHBO_MUSO_BACKGROUND", None)
                subprocess.run([Path(f"/proc/{owner}/exe").resolve(strict=True)], env=direct_env,
                               cwd=Path(f"/proc/{owner}/cwd").resolve(strict=True), timeout=30, check=True)
                subprocess.run(["xdotool", "search", "--sync", "--onlyvisible", "--name", "^Muso$"],
                               timeout=15, check=True, stdout=subprocess.DEVNULL)
                subprocess.run(["xdotool", "windowfocus", "--sync", focused_window], check=True)
                command(address, "listCrates")
                if subprocess.check_output(["xdotool", "getwindowfocus", "-f"]).strip() != focused_window:
                    raise RuntimeError("Warm library command focused the visible Muso window")
                print("Background cold start, standalone shortcut and foreground ownership on a warm command passed", flush=True)
            except Exception:
                log.seek(0)
                print(log.read()[-6000:].decode(errors="replace"), file=sys.stderr)
                raise
            finally:
                if process.poll() is None:
                    os.killpg(process.pid, signal.SIGTERM)
                    try:
                        process.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        os.killpg(process.pid, signal.SIGKILL)
                        process.wait()


if __name__ == "__main__":
    args = argparse.ArgumentParser(description=__doc__)
    source = args.add_mutually_exclusive_group(required=True)
    source.add_argument("--running", metavar="DASHBOARD_PID", type=int)
    source.add_argument("executable", type=Path, nargs="?")
    opts = args.parse_args()
    if opts.running:
        env = read_process_env(opts.running)
        if not env.get("XDG_DATA_HOME") or env["XDG_DATA_HOME"] != os.environ.get("XDG_DATA_HOME"):
            raise RuntimeError("Dashboard and CI session must share an explicit isolated XDG_DATA_HOME")
        verify_ipc(env, dashboard_pid=opts.running)
    else:
        verify(opts.executable.resolve(strict=True))
