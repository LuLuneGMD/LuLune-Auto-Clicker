#!/usr/bin/env bash
# Starts a packaged build on a test machine, checks that its window opens and
# that it quits cleanly. On Linux (X11) it also presses the hotkey and counts
# the clicks the X server really receives.
#
#   scripts/smoke.sh <executable> <output folder>
#
# Meant for CI runners: it writes a settings file in the user's profile, sends
# real input, and refuses to run if the app has already been used there.
set -uo pipefail

exe=$1
out=$2
name=$(node -p "require('./brand.json').name")
slug=$(printf '%s' "$name" | tr '[:upper:]' '[:lower:]')
mkdir -p "$out"

case "$(uname -s)" in
  Darwin)
    config="$HOME/Library/Application Support/$name"
    logs="$HOME/Library/Logs/$name"
    ;;
  *)
    config="${XDG_CONFIG_HOME:-$HOME/.config}/$slug"
    logs="${XDG_STATE_HOME:-$HOME/.local/state}/$slug/logs"
    ;;
esac

app=
clicks=
finish() {
  # Only what this script started.
  [ -n "$clicks" ] && kill "$clicks" 2>/dev/null
  [ -n "$app" ] && kill "$app" 2>/dev/null
  cat "$logs"/*.log > "$out/app.log" 2>/dev/null
  echo "--- app log"
  cat "$out/app.log" 2>/dev/null
  echo "--- app output"
  cat "$out/output.txt" 2>/dev/null
}
trap finish EXIT
fail() {
  echo "SMOKE TEST FAILED: $*"
  exit 1
}

[ -e "$config/settings.json" ] && fail "$config/settings.json already exists"
mkdir -p "$config"
# The test presses the hotkey with synthetic input, which is ignored by default.
echo '{"version":1,"hotkeys":{"ignoreSynthetic":false},"behavior":{"onboardingDone":true}}' > "$config/settings.json"

"$exe" --page advanced > "$out/output.txt" 2>&1 &
app=$!
for _ in $(seq 1 60); do
  kill -0 "$app" 2>/dev/null || fail "the app stopped by itself"
  cat "$logs"/*.log 2>/dev/null | grep -q "interface ready" && break
  sleep 1
done
shot() {
  if [ "$(uname -s)" = Darwin ]; then
    screencapture -x "$out/$1.png" || echo "no screenshot on this machine"
  else
    import -window root "$out/$1.png" || fail "no screenshot"
  fi
}
sleep 4
shot 1-start
cat "$logs"/*.log | grep -q "interface ready" || fail "the interface did not load"
cat "$logs"/*.log | grep -q "did not report ready" && echo "note: the window needed more than 4 s to show"

# Sets x, y, width and height from a visible window's title.
size_of() {
  local id
  id=$(xdotool search --onlyvisible --name "^$1\$" | head -1)
  [ -n "$id" ] || fail "no visible window named $1"
  eval "$(xdotool getwindowgeometry --shell "$id" | grep -E '^(X|Y|WIDTH|HEIGHT)=[0-9-]+$' | tr '[:upper:]' '[:lower:]')"
  echo "window $1: ${width}x${height} at $x,$y"
}

# page_size <width> <least height> <most height>: the window has the size of its page.
page_size() {
  size_of "$name"
  [ "$width" -eq "$1" ] && [ "$height" -ge "$2" ] && [ "$height" -le "$3" ] || fail "expected $1 by $2 to $3"
}

[ "$(uname -s)" = Darwin ] || page_size 1100 600 700
# A low page, so that the clicks below land outside the window.
"$exe" --page simple
sleep 2

if [ "$(uname -s)" != Darwin ]; then
  page_size 940 150 200
  # Away from the window and from the corner and edge safety stops.
  xdotool mousemove 120 400
  xinput test-xi2 --root > "$out/events.txt" 2>&1 &
  clicks=$!
  sleep 1
  xdotool key ctrl+y
  sleep 2
  shot 2-clicking
  size_of indicator
  [ "$width" -le 400 ] && [ "$height" -le 200 ] || fail "the floating indicator covers the screen"
  sleep 1
  xdotool key ctrl+y
  sleep 1
  kill "$clicks" 2>/dev/null
  clicks=
  received=$(grep -c RawButtonPress "$out/events.txt")
  echo "clicks received by the X server in about 3 s at 25 per second: $received"
  [ "$received" -ge 60 ] && [ "$received" -le 110 ] || fail "expected about 80 clicks"
fi

if [ "$(uname -s)" = Darwin ]; then
  # Control+Y through the system's own events. Needs the Accessibility and
  # Input Monitoring permissions, which GitHub's machines give to scripts.
  press_hotkey() {
    osascript -l JavaScript -e '
      ObjC.import("CoreGraphics");
      $.CGWarpMouseCursorPosition($.CGPointMake(60, 400));
      const send = (code, down, flags) => {
        const event = $.CGEventCreateKeyboardEvent($(), code, down);
        $.CGEventSetFlags(event, flags);
        $.CGEventPost(0, event);
        delay(0.05);
      };
      send(59, true, 0x40000);
      send(16, true, 0x40000);
      send(16, false, 0x40000);
      send(59, false, 0);
    ' > /dev/null
  }
  press_hotkey
  sleep 2
  shot 2-clicking
  sleep 1
  press_hotkey
  sleep 1
  ended=$(cat "$logs"/*.log | sed -n 's/.*run ended after \([0-9.]*\)s, \([0-9]*\) clicks.*/\1 \2/p' | tail -1)
  if [ -z "$ended" ]; then
    echo "note: clicking was not tried, the hotkey did not start it"
  else
    echo "macOS run: ${ended% *} s, ${ended#* } clicks at 25 per second"
    awk -v s="${ended% *}" -v n="${ended#* }" 'BEGIN { r = n / s; exit !(s > 2 && r > 22 && r < 28) }' || fail "wrong click rate"
  fi
fi

if [ "$(uname -s)" != Darwin ]; then
  # "Draw a zone", top right of the zones page, must cover the whole screen.
  "$exe" --page zones
  sleep 2
  open_drawing() {
    page_size 940 280 350
    xdotool mousemove $((x + width - 81)) $((y + 78)) click 1
    sleep 3
  }
  open_drawing
  shot 4-draw-zone
  read -r screen_w screen_h < <(xdotool getdisplaygeometry)
  size_of overlay
  [ "$width" -ge "$screen_w" ] && [ "$height" -ge "$screen_h" ] || fail "the drawing screen is too small"
  echo "keyboard goes to: $(xdotool getwindowfocus getwindowname)"
  xdotool key Escape
  sleep 1
  xdotool search --onlyvisible --name '^overlay$' > /dev/null && fail "Escape did not close the drawing screen"

  open_drawing
  xdotool mousemove 200 300 sleep 0.3 mousedown 1 sleep 0.3 mousemove 350 400 sleep 0.3 mousemove 500 450 sleep 0.3 mouseup 1
  sleep 2
  shot 5-zone-drawn
  # The app then shows the new zone for a moment; that preview closes by itself.
  for _ in $(seq 1 10); do
    xdotool search --onlyvisible --name '^overlay$' > /dev/null || break
    sleep 1
  done
  xdotool search --onlyvisible --name '^overlay$' > /dev/null && fail "the preview stayed on screen"
  node -e '
    const { zones } = JSON.parse(require("fs").readFileSync(process.argv[1], "utf8"));
    const [z] = zones.list;
    console.log("zone saved:", z && `${z.width}x${z.height} at ${z.x},${z.y}`);
    const near = (a, b) => Math.abs(a - b) <= 2;
    process.exit(z && near(z.x, 200) && near(z.y, 300) && near(z.width, 300) && near(z.height, 150) ? 0 : 1);
  ' "$config/settings.json" || fail "the drawn zone was not saved as drawn"
fi

if [ "$(uname -s)" != Darwin ]; then
  # The window must get smaller again for the simple page.
  "$exe" --page points
  sleep 2
  shot 7-points
  "$exe" --page simple
  sleep 2
  shot 6-simple
  page_size 940 150 200
fi

# A second launch must reach the running copy and change its page.
"$exe" --page settings
sleep 3
shot 3-settings
kill -0 "$app" 2>/dev/null || fail "the app stopped by itself"

"$exe" --quit
for _ in $(seq 1 20); do
  if ! kill -0 "$app" 2>/dev/null; then
    app=
    echo "SMOKE TEST OK"
    exit 0
  fi
  sleep 0.5
done
fail "the app did not quit when asked"
