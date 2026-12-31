#!/bin/sh
# Measure locally. --publish only refreshes the tracked tables and figures in this checkout.
set -eu
cd "$(dirname "$0")"
rounds=${ROUNDS:-5}
case "$rounds" in *[!0-9]*|0*) echo "ROUNDS must be a positive integer" >&2; exit 2 ;; esac
cli=${RGB_CLI:-rgb}
unset PYTHONPATH PYTHONHOME RGB_PARTS
export PYTHONDONTWRITEBYTECODE=1
"$cli" verify
"$cli" gen
"$cli" gen --check
"$cli" build
sh build-native.sh
export RGB_PARTS="$PWD/build/parts" RGB_LIMIT_MS=60000
mkdir -p results
work=$(mktemp -d results/run.XXXXXXXX)
trap 'rm -rf "$work"' EXIT
cpu=$(python3 -c 'import os; print(min(os.sched_getaffinity(0)) if hasattr(os,"sched_getaffinity") else "")')
pinned=no
if [ -n "$cpu" ] && command -v taskset >/dev/null && taskset -c "$cpu" true; then pinned=yes; fi
round=1
while [ "$round" -le "$rounds" ]; do
    echo "Round $round of $rounds" >&2
    if [ $((round % 2)) -eq 0 ]; then export RGB_PYTHON_FIRST=1; else unset RGB_PYTHON_FIRST; fi
    export RGB_ROUND="$round"
    export RGB_BENCH_DIR="$work/$round"
    mkdir "$RGB_BENCH_DIR"
    if [ "$pinned" = yes ]; then
        taskset -c "$cpu" ./build/bench call > "$RGB_BENCH_DIR/call.json"
    else
        echo '{"blood":null,"python":null}' > "$RGB_BENCH_DIR/call.json"
    fi
    ./build/bench > "$RGB_BENCH_DIR/round.json"
    round=$((round+1))
done
python3 - "$work" "$rounds" > "$work/latest.json" <<'PY'
import json, pathlib, sys
dirs = [pathlib.Path(sys.argv[1]) / str(i+1) for i in range(int(sys.argv[2]))]
print(json.dumps([json.loads((d / "round.json").read_text()) |
                  {"one_processor": json.loads((d / "call.json").read_text())} for d in dirs]))
PY
mv "$work/latest.json" results/latest.json
python3 python/page.py "$@"
