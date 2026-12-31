#!/bin/sh
# Installs the Blood and Goose compilers, and Dora if WITH_DORA is set, that Rusty Goose Blood was tested with, below your home folder.
# Needs: curl, git, cmake, a C++ compiler, and clang and lld for Blood.
set -eu
case "$HOME" in /|"") echo "Set HOME to a user directory." >&2; exit 1 ;; esac
BLOOD_VERSION=${BLOOD_VERSION:?}
GOOSE_VERSION=${GOOSE_VERSION:?}
for tool in curl git cmake c++ clang; do
  command -v "$tool" >/dev/null || { echo "Please install $tool first. On Ubuntu: sudo apt-get install -y curl git cmake g++ clang lld" >&2; exit 1; }
done

if [ "$("$HOME/.blood/bin/blood" --version 2>/dev/null | cut -d' ' -f2)" = "$BLOOD_VERSION" ]; then
  echo "Blood $BLOOD_VERSION is there."
else
  # Blood's own installer, from the tag of the same version. It checks the SHA-256 of what it downloads.
  script=$(mktemp)
  curl -fsSL "https://raw.githubusercontent.com/anomalyco/blood/v$BLOOD_VERSION/tools/install/install.sh" -o "$script"
  sh "$script" --version "$BLOOD_VERSION"
  rm -f "$script"
fi

goose=$HOME/.rgb/goose
if [ "$("$goose/build/goose" version 2>/dev/null | cut -d' ' -f2)" = "$GOOSE_VERSION" ]; then
  echo "Goose $GOOSE_VERSION is there."
else
  echo "Building Goose $GOOSE_VERSION from source. This takes about three minutes."
  mkdir -p "$HOME/.rgb"
  work=$(mktemp -d "$HOME/.rgb/goose-upgrade.XXXXXXXX")
  next=$work/next
  # Until a verified build is ready, leave the last working installation in place.
  trap 'rm -rf "$next"; rmdir "$work" 2>/dev/null || true' EXIT
  git -c advice.detachedHead=false clone -q --depth 1 --branch "$GOOSE_VERSION" https://github.com/aardappel/goose "$next"
  cmake -S "$next" -B "$next/build" -DCMAKE_BUILD_TYPE=Release -DCMAKE_C_FLAGS=-w -DCMAKE_CXX_FLAGS=-w >/dev/null
  cmake --build "$next/build" -j"$(getconf _NPROCESSORS_ONLN)" >/dev/null
  version=$("$next/build/goose" version)
  case "$version" in "goose $GOOSE_VERSION (runtime "*) ;; *) echo "Unexpected Goose build" >&2; exit 1 ;; esac
  if [ -e "$goose" ] || [ -L "$goose" ]; then
    mv "$goose" "$work/previous"
    echo "Previous installation retained in $work/previous"
  fi
  if ! mv "$next" "$goose"; then
    if [ -e "$work/previous" ] || [ -L "$work/previous" ]; then mv "$work/previous" "$goose"; fi
    exit 1
  fi
  trap - EXIT
  rmdir "$work" 2>/dev/null || true
fi
"$goose/build/goose" version

[ "${WITH_DORA:-}" ] || exit 0
dora=$HOME/.rgb/dora
if [ "$("$dora/dora" --version 2>/dev/null)" = "dora-cli $DORA_VERSION" ]; then
  echo "Dora $DORA_VERSION is there."
elif [ "$(uname -sm)" = "Linux x86_64" ]; then
  # Dora publishes no checksums, so this one is of the file that this framework was tested with.
  archive=$(mktemp)
  curl -fsSL "https://github.com/dora-rs/dora/releases/download/v$DORA_VERSION/dora-cli-x86_64-unknown-linux-gnu.tar.gz" -o "$archive"
  echo "$DORA_SHA256  $archive" | sha256sum -c - >/dev/null || { echo "The download of Dora isn't the tested file." >&2; exit 1; }
  mkdir -p "$dora"
  tar xzf "$archive" -C "$dora" --strip-components 1
  rm -f "$archive"
else
  echo "Please install Dora $DORA_VERSION with its own installer: https://github.com/dora-rs/dora/releases/tag/v$DORA_VERSION" >&2
  exit 1
fi
"$dora/dora" --version
echo "Add it to your PATH: export PATH=\"$dora:\$PATH\""
echo "Python nodes also need: pip install dora-rs==$DORA_VERSION"
