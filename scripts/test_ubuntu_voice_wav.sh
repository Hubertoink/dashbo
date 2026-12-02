#!/usr/bin/env bash
# Run against the built desktop frontend, in an isolated Ubuntu user session.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
if [[ ${1:-} != --session ]]; then
  for mode in native no-mime missing; do
    (
      profile=$(mktemp -d)
      trap 'rm -rf -- "$profile"' EXIT
      export HOME="$profile" XDG_RUNTIME_DIR="$profile/run" XDG_CONFIG_HOME="$profile/config"
      export XDG_DATA_HOME="$profile/data" XDG_CACHE_HOME="$profile/cache"
      install -d -m 700 "$XDG_RUNTIME_DIR" "$XDG_CONFIG_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME"
      dbus-run-session -- xvfb-run -a bash "$0" --session "$mode"
    )
  done
  exit
fi

# No default PulseAudio modules or physical devices. Output and simulated
# microphone use separate sinks so echo cancellation cannot remove the test tone.
export PULSE_SERVER="unix:$XDG_RUNTIME_DIR/dashbo-pulse.sock"
pulseaudio --daemonize=no --use-pid-file=no --exit-idle-time=-1 -n \
  --load="module-native-protocol-unix socket=$XDG_RUNTIME_DIR/dashbo-pulse.sock" \
  --load="module-null-sink sink_name=dashbo_output" \
  --load="module-null-sink sink_name=dashbo_input" \
  --load="module-remap-source source_name=dashbo_fixture master=dashbo_input.monitor" \
  --load="module-sine sink=dashbo_input frequency=440" >"$HOME/pulse.log" 2>&1 &
pulse=$!
trap 'kill "$pulse" 2>/dev/null || true; wait "$pulse" 2>/dev/null || true' EXIT
for ((i=0;i<60;i++)); do
  if pactl info >/dev/null 2>&1; then break; fi
  sleep 0.1
done
pactl set-default-sink dashbo_output
pactl set-default-source dashbo_fixture
export GDK_BACKEND=x11 LIBGL_ALWAYS_SOFTWARE=1 WEBKIT_DISABLE_DMABUF_RENDERER=1
/usr/bin/python3 "$root/scripts/test_ubuntu_voice_wav.py" "$root/frontend/build" "$2"
