#!/usr/bin/env bash
# Run on an expendable Ubuntu build runner. This installs the freshly built .deb.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

if [[ ${1:-} == --session ]]; then
  app=$2
  companion=$3
  profile=$4
  export HOME="$profile" XDG_RUNTIME_DIR="$profile/runtime" XDG_DATA_HOME="$profile/data"
  export XDG_CONFIG_HOME="$profile/config" XDG_CACHE_HOME="$profile/cache" DASHBO_DATA_DIR="$profile/dashboard"
  install -d -m 700 "$HOME" "$XDG_RUNTIME_DIR" "$XDG_DATA_HOME" "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME"
  export GDK_BACKEND=x11 LIBGL_ALWAYS_SOFTWARE=1 WEBKIT_DISABLE_DMABUF_RENDERER=1
  printf '%s' 'ephemeral-ci' | gnome-keyring-daemon --unlock --components=secrets > /dev/null
  "$app" --init-data-dir "$DASHBO_DATA_DIR"
  db="$DASHBO_DATA_DIR/dashbo.sqlite3"
  test -s "$db"
  test "$(sqlite3 "$db" 'PRAGMA integrity_check')" = ok
  test "$(sqlite3 "$db" "SELECT COUNT(*) FROM pragma_table_info('events') WHERE name='recurrence_time_zone'")" = 1

  "$app" > "$profile/dashboard.log" 2>&1 &
  gui_pid=$!
  trap 'kill "$gui_pid" 2>/dev/null || true' EXIT
  if ! timeout 50 xdotool search --sync --onlyvisible --name '^Dashbohub$' > /dev/null; then
    cat "$profile/dashboard.log"
    exit 1
  fi
  python3 "$root/scripts/test_muso_linux.py" "$companion"
  kill -0 "$gui_pid"
  exit 0
fi

shopt -s nullglob
bundle=src-tauri/target/release/bundle
debs=("$bundle"/deb/*.deb)
images=("$bundle"/appimage/*.AppImage)
test "${#debs[@]}" = 1 && test "${#images[@]}" = 1 || { echo "Expected one Debian package and one AppImage"; exit 1; }
deb=$(realpath "${debs[0]}")
appimage=$(realpath "${images[0]}")
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT

test "$(dpkg-deb -f "$deb" Architecture)" = amd64
test "$(dpkg-deb -f "$deb" Version)" = "$(node -p "require('./src-tauri/tauri.conf.json').version")"
sudo apt-get install -y --no-install-recommends "$deb"
pkg=$(dpkg-deb -f "$deb" Package)
dpkg-query -L "$pkg" > "$work/deb-files"
grep -qE '/licenses/Muso-LICENSE$' "$work/deb-files"
grep -qE '/applications/[^/]+\.desktop$' "$work/deb-files"
test -x /usr/bin/dashbohub && test -x /usr/bin/dashbo-muso
dbus-run-session -- xvfb-run -a bash "$0" --session /usr/bin/dashbohub /usr/bin/dashbo-muso "$work/deb-home"

chmod +x "$appimage"
# Hosted runners do not always provide /dev/fuse. This uses the AppImage's
# actual runtime and AppRun to launch the same payload from a temporary mount.
(cd "$work" && "$appimage" --appimage-extract > /dev/null)
test -n "$(find "$work/squashfs-root" -path '*/licenses/Muso-LICENSE' -type f -print -quit)"
test -x "$work/squashfs-root/usr/bin/dashbo-muso"
APPIMAGE_EXTRACT_AND_RUN=1 dbus-run-session -- xvfb-run -a bash "$0" --session "$appimage" "$work/squashfs-root/usr/bin/dashbo-muso" "$work/appimage-home"

mkdir -p ubuntu-packages
cp "$deb" "$appimage" ubuntu-packages/
(cd ubuntu-packages && sha256sum -- *.deb *.AppImage > SHA256SUMS && sha256sum --check SHA256SUMS)
