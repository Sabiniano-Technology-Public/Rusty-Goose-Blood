#!/bin/sh
# Installs the Blood and Goose compilers that Rusty Goose Blood was tested with, below your home folder.
# Needs: curl, git, cmake, a C++ compiler, and clang and lld for Blood.
set -eu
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
  # Goose is built from source, which takes a few minutes.
  rm -rf "$goose"
  mkdir -p "$HOME/.rgb"
  git -c advice.detachedHead=false clone -q --depth 1 --branch "$GOOSE_VERSION" https://github.com/aardappel/goose "$goose"
  cmake -S "$goose" -B "$goose/build" -DCMAKE_BUILD_TYPE=Release >/dev/null
  cmake --build "$goose/build" -j"$(getconf _NPROCESSORS_ONLN)" >/dev/null
fi
"$goose/build/goose" version
