#!/bin/sh
# Builds the WebAssembly module of spike F046 into core-wasm/pkg.
# Needs rustup with the target wasm32-unknown-unknown and the component llvm-tools.
set -eu
cd "$(dirname "$0")/core-wasm"
# The cargo of rustup, not of Homebrew: only rustup has the WebAssembly target.
PATH="$HOME/.cargo/bin:$PATH"
export PATH
host=$(rustc -vV | sed -n 's/^host: //p')
# The ar of Xcode writes no symbol table for WebAssembly objects.
AR_wasm32_unknown_unknown="$(rustc --print sysroot)/lib/rustlib/$host/bin/llvm-ar"
export AR_wasm32_unknown_unknown
version=$(sed -n '/^name = "wasm-bindgen"$/{n;s/version = "\(.*\)"/\1/p;}' Cargo.lock)
if [ ! -x target/tools/bin/wasm-bindgen ]; then
    cargo install wasm-bindgen-cli --version "$version" --root target/tools
fi
cargo build --release
target/tools/bin/wasm-bindgen --target web --out-dir pkg target/wasm32-unknown-unknown/release/chaoz_spike_core_wasm.wasm
ls -l pkg/*.wasm
