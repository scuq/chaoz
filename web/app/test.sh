#!/bin/sh
# Builds the web client and runs its tests in Chrome, Firefox, and WebKit.
#   ./test.sh           the tests of the client
#   ./test.sh --bench   also the benchmarks of principle 1 on the core of the client, on the
#                       generated store of bench/ (CHAOZ_BENCH_ITEMS, default 1000000)
# Needs what build.sh needs, Google Chrome, and the browsers of Playwright:
# npx playwright install firefox webkit
set -eu
cd "$(dirname "$0")"
if [ "${1:-}" = "--bench" ]; then
    ./build.sh --bench
else
    ./build.sh
fi
node --test test/gate.test.mjs test/styler.test.mjs test/commands.test.mjs test/outline.test.mjs test/export.test.mjs test/settings.test.mjs test/toc.test.mjs test/tagline.test.mjs test/donenote.test.mjs test/links.test.mjs test/cards.test.mjs test/gamedata.test.mjs
node test/e2e.mjs
# The editor and outline benchmarks of principle 1: a budget that breaks fails the tests.
node test/bench-editor.mjs
node test/bench-outline.mjs
# The sign-in and the sync against a real server, with the command-line tool as a second device.
# The test builds the server and the command-line tool.
node test/sync.mjs
if [ "${1:-}" = "--bench" ]; then
    cd ../spike/bench
    [ -d node_modules ] || npm ci
    node run.mjs --items "${CHAOZ_BENCH_ITEMS:-1000000}"
fi
