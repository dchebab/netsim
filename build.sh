#!/bin/bash
# Build the engine and copy it next to the web app. Output: web/ is the whole static site.
set -e
cd "$(dirname "$0")/core"
nice -n 19 ~/.cargo/bin/cargo build --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/netsim.wasm ../web/netsim.wasm
ls -l ../web/netsim.wasm
