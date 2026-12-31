#!/bin/sh
# One trusted checkout, one isolated Python environment. No global pip install.
set -eu
cd "$(dirname "$0")/.."
case "$(uname -sm)" in "Linux x86_64") ;; *) echo "This rehearsal targets Linux x86-64." >&2; exit 1 ;; esac
root=$(pwd -P)
export CARGO_TARGET_DIR="$root/target"
cargo build --release --locked -p rgb-cli
cli=$root/target/release/rgb
"$cli" setup
"$cli" verify
unset PYTHONHOME PYTHONPATH
venv=$root/target/rgb-demo-py312
if [ ! -x "$venv/bin/python3" ]; then
    python3.12 -m venv "$venv"
fi
unset CARGO_TARGET_DIR
export PATH="$venv/bin:$PATH"
if ! python3 -I -c 'import numpy as np, sys; sys.exit(np.__version__ != "2.3.5")' 2>/dev/null; then
    python3 -m pip install --only-binary=:all: 'numpy==2.3.5'
fi
exec "$cli" demo "$@"
