#!/usr/bin/env bash
# Disposable build directories and verified upstream archives. No host installs.
set -euo pipefail
umask 077
root=$(mktemp -d "${RUNNER_TEMP:-/tmp}/rgb.XXXXXXXX")
trap 'rm -rf -- "$root"' EXIT
export HOME="$root/home" TMPDIR="$root/tmp" CARGO_HOME="$root/cargo"
export CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 CARGO_PROFILE_DEV_DEBUG=0
export CARGO_INCREMENTAL=0 CARGO_NET_RETRY=3
mkdir -p "$HOME" "$TMPDIR" "$root/src" "$root/bin"
git archive --format=tar HEAD | tar -xf - -C "$root/src"
cd "$root/src"

download() {
  curl --silent --show-error --fail --location --retry 3 --max-time 480 \
    --proto '=https' --proto-redir '=https' "$1" -o "$root/$2"
  echo "$3  $root/$2" | sha256sum -c -
}
echo '::group::Compiler setup'
rust=rust-1.91.1-x86_64-unknown-linux-gnu
download "https://static.rust-lang.org/dist/$rust.tar.gz" rust.tgz \
  1c955c040dd087e4751d15588ddec288b4208bea16f8ec5046c164877e55fff7
tar -xzf "$root/rust.tgz" -C "$root"
"$root/$rust/install.sh" --prefix="$root/rust" --disable-ldconfig \
  --components=rustc,rust-std-x86_64-unknown-linux-gnu,cargo,rustfmt-preview,clippy-preview
rm -rf -- "$root/$rust" "$root/rust.tgz"
export PATH="$root/bin:$root/rust/bin:$PATH"
rustc --version
cargo --version
echo '::endgroup::'
echo '::group::Archived benchmark checks'
python3 -IB examples/bench/python/page.py --verify
python3 -IB examples/bench/python/verify_showcase.py
echo '::endgroup::'
echo '::group::Rust checks'
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
# Run this one kernel test unchanged in the guest below.
cargo test --locked --workspace -- --skip the_sandbox_holds
# Ask Cargo for the executable. Its path varies across Rust releases.
part_test=$(cargo test --locked -p rusty-goose-blood --test part --no-run --message-format=json |
  python3 -c 'import json, sys
paths = [m["executable"] for m in map(json.loads, sys.stdin)
         if m.get("reason") == "compiler-artifact" and m.get("executable")
         and m["target"]["name"] == "part" and "test" in m["target"]["kind"]]
if len(paths) != 1:
    sys.exit("Expected one part test executable")
print(paths[0])')
test -x "$part_test"
sandbox=0
bash ci/guest.sh "$root/guest" "$part_test" || sandbox=$?
if ((sandbox)); then echo "::error::The required Landlock test failed ($sandbox)"; fi
cargo build --locked -p rgb-cli
export PATH="$PWD/target/debug:$PATH"
echo '::endgroup::'

echo '::group::Language tools'
if ! command -v clang >/dev/null || ! command -v ld.lld >/dev/null; then
  # On a minimal Debian runner, unpack the required packages in this job only.
  (
    cd "$root"
    mkdir llvm
    mapfile -t packages < <(LC_ALL=C apt-get -s --no-install-recommends install clang lld | awk '/^Inst / {print $2}')
    (("${#packages[@]}" > 0))
    apt-get download "${packages[@]}"
    for deb in ./*.deb; do dpkg-deb -x "$deb" llvm; done
  )
  export PATH="$root/llvm/usr/bin:$PATH"
  export LD_LIBRARY_PATH="$root/llvm/usr/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
fi
clang --version
ld.lld --version
download https://github.com/aardappel/goose/releases/download/v2026.8/goose-v2026.8-linux-x64.tar.gz goose.tgz \
  6c80b17f02a2c9ce77cd67b611f5c4963c56cd6a2cf59100b3b21342faf299a2
download https://github.com/anomalyco/blood/releases/download/v0.0.28/blood-0.0.28-linux-x86_64.tar.gz blood.tgz \
  6722f48ec0407017595c0539682077132385607710f1657e3766884a6483365b
mkdir "$root/goose" "$root/blood"
tar -xzf "$root/goose.tgz" -C "$root/goose"
tar -xzf "$root/blood.tgz" -C "$root/blood"
RGB_GOOSE=$(find "$root/goose" -type f -name goose -print -quit)
export RGB_GOOSE RGB_BLOOD="$root/blood/blood"
"$RGB_GOOSE" version | grep -F 'goose v2026.8 '
"$RGB_BLOOD" --version | grep -F 'blood 0.0.28'
rgb verify
echo '::endgroup::'
echo '::group::Cross-language tests'
cargo test --locked --workspace -- --ignored
cd examples/watch
rgb gen --check
rgb check
rgb test
rgb build
echo '::endgroup::'
test "$sandbox" -eq 0
echo 'Verified the sandbox, all three languages and the watch example'
