#!/usr/bin/env bash
set -euo pipefail

repo=$(cd "$(dirname "$0")/.." && pwd)
run=$(mktemp -d)
export XDG_DATA_HOME="$run/data" XDG_CACHE_HOME="$run/cache" XDG_CONFIG_HOME="$run/config"
export PYTHONDONTWRITEBYTECODE=1
export GSETTINGS_BACKEND=memory WEBKIT_DISABLE_DMABUF_RENDERER=1 TAURI_WEBVIEW_AUTOMATION=true
export NOTEHELENA_BINARY="${NOTEHELENA_BINARY:-$repo/src-tauri/target/debug/notehelena}"
export NOTEHELENA_DRIVER_PORT
NOTEHELENA_DRIVER_PORT=$(python3 - <<'PYTHON'
import os
import socket

with socket.socket() as listener:
    listener.bind(("127.0.0.1", int(os.environ.get("NOTEHELENA_DRIVER_PORT") or "0")))
    print(listener.getsockname()[1])
PYTHON
)
mkdir -p "$XDG_DATA_HOME" "$XDG_CACHE_HOME" "$XDG_CONFIG_HOME"

Xvfb -displayfd 3 -screen 0 1280x900x24 -nolisten tcp 3>"$run/display" >"$run/xvfb.log" 2>&1 &
display_pid=$!
driver_pid=
cleanup() {
  if [[ -n "$driver_pid" ]]; then kill "$driver_pid" 2>/dev/null || true; fi
  kill "$display_pid" 2>/dev/null || true
  rm -rf -- "$run"
}
trap cleanup EXIT

for attempt in {1..30}; do
  if [[ -s "$run/display" ]]; then break; fi
  sleep .2
done
export DISPLAY=":$(cat "$run/display")"
WebKitWebDriver --host=127.0.0.1 --port="$NOTEHELENA_DRIVER_PORT" >"$run/driver.log" 2>&1 &
driver_pid=$!
for attempt in {1..30}; do
  kill -0 "$driver_pid" || { cat "$run/driver.log"; exit 1; }
  if curl -fsS "http://127.0.0.1:$NOTEHELENA_DRIVER_PORT/status" >/dev/null 2>&1; then break; fi
  sleep .2
done
curl -fsS "http://127.0.0.1:$NOTEHELENA_DRIVER_PORT/status" >/dev/null
python3 "$repo/tests/${1:?Specify a desktop test file}"
