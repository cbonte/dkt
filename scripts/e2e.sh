#!/bin/sh
# Browser tests of the scenes player: builds the site, serves it and runs the tests in tests/e2e.
# The first run needs `npm install` in tests/e2e, and a Chromium: DKT_CHROME names one, else Playwright's.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
cargo build --quiet
port=${DKT_E2E_PORT:-18999}
out=tests/e2e/.out
rm -rf "$out"
./target/debug/dkt site dkt.toml --no-lint -o "$out" --base-url "http://127.0.0.1:$port" >/dev/null
python3 -m http.server "$port" --bind 127.0.0.1 --directory "$out" >/dev/null 2>&1 &
server=$!
trap 'kill $server 2>/dev/null' EXIT INT TERM
sleep 1
cd tests/e2e
DKT_E2E_URL="http://127.0.0.1:$port" npm test
