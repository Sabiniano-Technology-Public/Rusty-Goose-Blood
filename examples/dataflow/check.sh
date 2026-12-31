#!/bin/sh
# Records before.yml, proves that dataflow.yml does the same, and that a mistake would be noticed.
set -eu
cd "$(dirname "$0")"
PATH=$PWD/../../dora/target/release:$HOME/.rgb/dora:$PATH
export PATH
rgb check
rgb test
mkdir -p out
rgb-dora record before.yml out/golden.drec

echo "── The new nodes, with room for another order of adding"
rgb-dora parity out/golden.drec dataflow.yml --tolerance 1e-14

echo "── The old nodes, exactly"
rgb-dora parity out/golden.drec before.yml --node average
rgb-dora parity out/golden.drec before.yml --node alarm

echo "── A wrong limit must be noticed"
sed 's/ARG_LIMIT: 80/ARG_LIMIT: 81/' dataflow.yml > wrong.yml
status=0
rgb-dora parity out/golden.drec wrong.yml --tolerance 1e-14 || status=$?
[ "$status" = 1 ] || { echo "It ended with $status instead of 1."; exit 1; }

echo "── With a far too small queue, a recording is complete or refused, but never short"
for _ in 1 2 3 4 5; do
  if said=$(rgb-dora record before.yml out/few.drec --queue-size 1 2>&1); then
    [ "$said" = "recorded all 694 messages in out/few.drec" ] || { echo "$said"; exit 1; }
    echo "complete"
  else
    case $said in *"the recording isn't complete"*) echo "refused" ;; *) echo "$said"; exit 1 ;; esac
  fi
done

echo "── The whole dataflow"
dora run before.yml 2>&1 | grep -o "[0-9]* notices.*" > out/before.txt
dora run dataflow.yml 2>&1 | grep -o "[0-9]* notices.*" > out/after.txt
cat out/after.txt
cmp out/before.txt out/after.txt
echo "All is well."
