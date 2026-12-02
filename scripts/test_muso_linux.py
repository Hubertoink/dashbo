"""Verify the bundled Linux Muso under Xvfb with a fresh library and no playback."""
import json
import os
from pathlib import Path
import re
import signal
import socket
import subprocess
import sys
import tempfile
import time


def command(address, action, query=None):
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as peer:
        peer.settimeout(20)
        peer.connect(str(address))
        peer.sendall(json.dumps({"version": 1, "action": action, "value": None, "query": query}).encode() + b"\n")
        with peer.makefile("rb") as stream:
            response = json.loads(stream.readline(65536))
        peer.sendall(b"\x01")
        if response.get("version") != 1 or "data" not in response:
            raise RuntimeError(f"Muso {action}: {response}")
        return response["data"]


def verify(executable):
    with tempfile.TemporaryDirectory(prefix="muso-", dir="/tmp") as tmp:
        profile = Path(tmp)
        env = os.environ.copy()
        env.pop("APPIMAGE", None)
        for key in ["HOME", "XDG_DATA_HOME", "XDG_CONFIG_HOME", "XDG_CACHE_HOME", "XDG_RUNTIME_DIR", "TMPDIR"]:
            folder = profile / key
            folder.mkdir(mode=0o700)
            env[key] = str(folder)
        env.update({"LIBGL_ALWAYS_SOFTWARE": "1", "WEBKIT_DISABLE_COMPOSITING_MODE": "1"})
        announcement = Path(env["XDG_DATA_HOME"]) / "app.muso.player/desktop-control-v1"
        with (profile / "muso.log").open("w+b") as log:
            process = subprocess.Popen([executable], env=env, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
            try:
                deadline = time.monotonic() + 60
                while not announcement.exists():
                    if process.poll() is not None or time.monotonic() >= deadline:
                        raise RuntimeError("Muso did not announce its Unix socket")
                    time.sleep(0.15)
                instance = announcement.read_text()
                if not re.fullmatch(r"[a-fA-F0-9]{32}", instance):
                    raise ValueError("Invalid Muso instance ID")
                address = Path(env["TMPDIR"]) / f"muso-v1-{instance}/socket"
                status = command(address, "status")
                if status.get("playback") != "stopped" or status.get("hasRecord") is not False:
                    raise RuntimeError(f"Unexpected playback in the fresh library: {status}")
                if not isinstance(command(address, "listCrates"), list):
                    raise RuntimeError("Muso returned invalid crate data")
                if command(address, "findMusic", {"genre": "Ambient", "year": 2025}) != []:
                    raise RuntimeError("Unexpected search result in the fresh library")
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
        print(f"Muso Unix socket, playback status, crate listing and genre/year search passed: {executable}")


if __name__ == "__main__":
    verify(Path(sys.argv[1]).resolve(strict=True))
