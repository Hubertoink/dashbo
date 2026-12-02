#!/usr/bin/env bash
# Run on an expendable Ubuntu build runner. This installs the freshly built .deb.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

if [[ ${1:-} == --session ]]; then
  app=$2
  profile=$3
  export HOME="$profile" XDG_RUNTIME_DIR="$profile/runtime" XDG_DATA_HOME="$profile/data"
  export XDG_CONFIG_HOME="$profile/config" XDG_CACHE_HOME="$profile/cache" DASHBO_DATA_DIR="$profile/dashboard"
  export TMPDIR="$profile/tmp"
  install -d -m 700 "$HOME" "$XDG_RUNTIME_DIR" "$XDG_DATA_HOME" "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME" "$TMPDIR"
  export GDK_BACKEND=x11 LIBGL_ALWAYS_SOFTWARE=1 WEBKIT_DISABLE_DMABUF_RENDERER=1 NO_AT_BRIDGE=0
  # D-Bus starts before Xvfb and this private home. Its activated accessibility
  # and settings services must share the same display and throwaway profile.
  dbus-update-activation-environment DISPLAY XAUTHORITY HOME XDG_RUNTIME_DIR XDG_DATA_HOME XDG_CONFIG_HOME XDG_CACHE_HOME TMPDIR
  gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus \
    --method org.freedesktop.DBus.Properties.Set org.a11y.Status IsEnabled '<true>' >/dev/null
  printf '%s' 'ephemeral-ci' | gnome-keyring-daemon --unlock --components=secrets > /dev/null
  "$app" --init-data-dir "$DASHBO_DATA_DIR"
  db="$DASHBO_DATA_DIR/dashbo.sqlite3"
  test -s "$db"
  test "$(sqlite3 "$db" 'PRAGMA integrity_check')" = ok
  test "$(sqlite3 "$db" "SELECT COUNT(*) FROM pragma_table_info('events') WHERE name='recurrence_time_zone'")" = 1
  /usr/bin/python3 "$root/scripts/test_ubuntu_renderer.py" --seed

  "$app" > "$profile/dashboard.log" 2>&1 &
  gui_pid=$!
  dashboard_pid=
  finish_session() {
    result=$?
    if (( result != 0 )); then
      tail -n 60 "$profile/dashboard.log" >&2
      if [[ -n $dashboard_pid && -r /proc/$dashboard_pid/environ ]]; then
        readlink -f "/proc/$dashboard_pid/exe" "/proc/$dashboard_pid/cwd" >&2 || true
        tr '\0' '\n' < "/proc/$dashboard_pid/environ" | grep -E '^(APPDIR|APPIMAGE|LD_LIBRARY_PATH|WEBKIT_EXEC_PATH)=' >&2 || true
      fi
    fi
    if [[ -n $dashboard_pid ]]; then kill "$dashboard_pid" 2>/dev/null || true; fi
    kill "$gui_pid" 2>/dev/null || true
    wait "$gui_pid" 2>/dev/null || true
    return "$result"
  }
  trap finish_session EXIT
  windows=$(timeout 60 xdotool search --sync --onlyvisible --name '^Dashbohub$')
  window=${windows%%$'\n'*}
  dashboard_pid=$(xdotool getwindowpid "$window")
  dashboard_exe=$(readlink -f "/proc/$dashboard_pid/exe")
  if [[ $app == *.AppImage ]]; then
    test "$dashboard_exe" != /usr/bin/dashbohub
    test -x "$(dirname "$dashboard_exe")/dashbo-muso"
  else
    test "$dashboard_exe" = /usr/bin/dashbohub
  fi
  xdotool windowfocus --sync "$window"
  /usr/bin/python3 "$root/scripts/test_muso_linux.py" "$app"
  xdotool windowfocus --sync "$window"
  /usr/bin/python3 "$root/scripts/test_ubuntu_renderer.py" --open-muso
  /usr/bin/python3 "$root/scripts/test_muso_linux.py" --running "$dashboard_pid"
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
dbus-run-session -- xvfb-run -a bash "$0" --session /usr/bin/dashbohub "$work/deb-home"

chmod +x "$appimage"
# Hosted runners do not always provide /dev/fuse. This uses the AppImage's
# actual runtime and AppRun to launch the same payload from a temporary mount.
(cd "$work" && "$appimage" --appimage-extract > /dev/null)
test -n "$(find "$work/squashfs-root" -path '*/licenses/Muso-LICENSE' -type f -print -quit)"
test -x "$work/squashfs-root/usr/bin/dashbo-muso"
if ! APPIMAGE_EXTRACT_AND_RUN=1 dbus-run-session -- xvfb-run -a bash "$0" --session "$appimage" "$work/appimage-home"; then
  (cd "$work/squashfs-root" &&
    file AppRun &&
    find . \( -name AppRun -o -name WebKitWebProcess -o -name WebKitNetworkProcess -o -name dashbohub -o -name dashbo-muso \) -printf '%M %p -> %l\n' &&
    { grep -IaEn 'APPDIR|LD_LIBRARY|WEBKIT|exec |cd ' AppRun | head -n 24 || true; }
  ) >&2
  exit 1
fi

mkdir -p ubuntu-packages
cp "$deb" "$appimage" ubuntu-packages/
(cd ubuntu-packages && sha256sum -- *.deb *.AppImage > SHA256SUMS && sha256sum --check SHA256SUMS)
