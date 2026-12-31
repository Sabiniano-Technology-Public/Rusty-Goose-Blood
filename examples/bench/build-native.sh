#!/bin/sh
# Build for the same interpreter that will load the extension.
set -eu
cd "$(dirname "$0")"
export PYO3_PYTHON="$(command -v python3)"
cargo build -q --locked --release --manifest-path native/Cargo.toml --target-dir native/target
case "$(uname -s)" in
    Darwin) suffix=dylib ;;
    Linux) suffix=so ;;
    *) echo "Unsupported extension platform" >&2; exit 2 ;;
esac
mkdir -p build
copy=$(mktemp build/native.XXXXXXXX)
trap 'rm -f "$copy"' EXIT
cp "native/target/release/libnative.$suffix" "$copy"
mv -f "$copy" build/native.so
