#!/bin/sh
# Builds the web client into web/app/dist. The build of chaoz-server puts dist into its binary.
#   ./build.sh           the client
#   ./build.sh --bench   also core/pkg-bench: the core with the benchmarks of principle 1
# Needs Node.js, clang, and Rust with the target wasm32-unknown-unknown and an llvm-ar: with
# rustup, the component llvm-tools.
set -eu
cd "$(dirname "$0")"
# The cargo of rustup, not of Homebrew: only rustup has the WebAssembly target.
PATH="$HOME/.cargo/bin:$PATH"
export PATH
host=$(rustc -vV | sed -n 's/^host: //p')
# The ar of Xcode writes no symbol table for WebAssembly objects: use the llvm-ar of rustup, or
# the one of the system.
ar="$(rustc --print sysroot)/lib/rustlib/$host/bin/llvm-ar"
[ -x "$ar" ] || ar=$(command -v llvm-ar || true)
if [ -n "$ar" ]; then
    AR_wasm32_unknown_unknown=$ar
    export AR_wasm32_unknown_unknown
fi

cd core
version=$(sed -n '/^name = "wasm-bindgen"$/{n;s/version = "\(.*\)"/\1/p;}' Cargo.lock)
if [ "$(target/tools/bin/wasm-bindgen --version 2>/dev/null)" != "wasm-bindgen $version" ]; then
    cargo install --locked wasm-bindgen-cli --version "$version" --root target/tools
fi
wasm=target/wasm32-unknown-unknown/release/chaoz_web_core.wasm
if [ "${1:-}" = "--bench" ]; then
    cargo build --release --locked --features bench
    target/tools/bin/wasm-bindgen --target web --out-dir pkg-bench "$wasm"
fi
cargo build --release --locked
target/tools/bin/wasm-bindgen --target web --out-dir pkg "$wasm"
cd ..

[ -d node_modules ] || npm ci
npm run build
