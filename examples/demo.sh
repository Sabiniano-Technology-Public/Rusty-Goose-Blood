#!/bin/sh
# Called by rgb demo from the root of a trusted, version-matched checkout.
set -eu
: "${RGB_CLI:?Run rgb demo}"
which=$1
repeats=$2
unset RGB_PARTS PYTHONPATH PYTHONHOME RGB_BENCH_DIR RGB_PYTHON_FIRST RGB_ROUND
export PYTHONDONTWRITEBYTECODE=1
python3 -c 'import sys; sys.exit(0 if sys.version_info >= (3, 10) else "Use Python 3.10 or newer")'
if [ "$which" = all ] || [ "$which" = accelerate ]; then
    python3 -c 'import numpy' || { echo "Run sh examples/showcase.sh for isolated NumPy setup." >&2; exit 1; }
fi
prepare() (
    cd "examples/$1"
    "$RGB_CLI" gen
    "$RGB_CLI" gen --check
    "$RGB_CLI" build
)
case "$which" in all|agent) prepare agent ;; esac
case "$which" in all|migrate|accelerate) prepare bench ;; esac
case "$which" in all|accelerate) (cd examples/bench && sh build-native.sh) ;; esac
round=1
while [ "$round" -le "$repeats" ]; do
    printf '\nRGB demo %s of %s | local synthetic data\n' "$round" "$repeats"
    case "$which" in all|agent)
        printf '\nA. Recover a lost agent reply\n'
        (cd examples/agent && python3 check.py --demo)
        ;;
    esac
    case "$which" in all|accelerate)
        printf '\nB. Measure acceleration in Python\n'
        (cd examples/bench && python3 python/accelerate.py)
        ;;
    esac
    case "$which" in all|migrate)
        printf '\nC. Shadow, switch and roll back a workflow\n'
        (cd examples/bench && RGB_PARTS="$PWD/build/parts" ./build/bench migrate)
        ;;
    esac
    round=$((round+1))
done
printf '\nPASS | %s | %s complete run(s). Timings may vary.\n' "$which" "$repeats"
