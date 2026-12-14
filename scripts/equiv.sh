#!/usr/bin/env bash
# Checks that two kernels behave alike: builds `sim --bin dump` (this tree's crates/sim) against each tree's
# crates/kernel, dumps seeded worlds at sizes from tens up to max-size with both, and compares the dumps byte
# for byte. Each dump also says whether the orders it admitted the world in agreed.
#
#   scripts/equiv.sh <old-tree> <new-tree> [seeds] [max-size]
#
# Seeds run from 1. Sizes double from 20 up to max-size, seed by seed, with some jitter. EQUIV_JOBS sets how
# many seeds run at once (every core by default), EQUIV_WORK where dumps and results go (a new temporary
# directory by default), EQUIV_CACHE where the builds stay between runs (~/.cache/ratchet/equiv by default)
# and EQUIV_TARGET the cargo target directory (one in EQUIV_CACHE by default). Dumps that agree are deleted,
# and the dumpers too when all agree; the rest are kept and named. Exits 1 if any dump differs or any orders
# disagree.
set -euo pipefail

if [ "${1:-}" = "--one" ]; then
    # One seed, for the parallel runner: --one <seed> <size>.
    seed=$2 size=$3 out=$EQUIV_WORK/out
    old_rc=0 new_rc=0
    "$EQUIV_WORK/dump-old" "$seed" "$size" --features "$out/features-$seed.txt" \
        >"$out/old-$seed.txt" 2>"$out/old-$seed.err" || old_rc=$?
    "$EQUIV_WORK/dump-new" "$seed" "$size" >"$out/new-$seed.txt" 2>"$out/new-$seed.err" || new_rc=$?
    for side in old new; do
        rc=$old_rc
        [ $side = new ] && rc=$new_rc
        case $rc in
            0) ;;
            3) echo "orders $seed $size $side" ;;
            *) echo "failed $seed $size $side $rc" ;;
        esac
    done
    if cmp -s "$out/old-$seed.txt" "$out/new-$seed.txt"; then
        echo "same $seed $size"
        rm -f "$out/old-$seed.txt" "$out/new-$seed.txt" "$out/old-$seed.err" "$out/new-$seed.err"
    else
        line=$({ cmp "$out/old-$seed.txt" "$out/new-$seed.txt" 2>/dev/null || true; } |
            sed -n 's/.* line \([0-9]*\).*/\1/p')
        echo "differ $seed $size ${line:-1}"
    fi
    exit 0
fi

if [ $# -lt 2 ]; then
    echo "usage: scripts/equiv.sh <old-tree> <new-tree> [seeds] [max-size]" >&2
    exit 2
fi
old=$(cd "$1" && pwd)
new=$(cd "$2" && pwd)
seeds=${3:-100}
max=${4:-2000}
here=$(cd "$(dirname "$0")/.." && pwd)
export EQUIV_WORK=${EQUIV_WORK:-$(mktemp -d "${TMPDIR:-/tmp}/equiv.XXXXXX")}
jobs=${EQUIV_JOBS:-$(sysctl -n hw.ncpu 2>/dev/null || nproc)}
# The builds stay between runs, at the same paths each time, so a run rebuilds only the two kernels and the
# sim, not their dependencies, and leaves nothing new behind. Two runs at once need EQUIV_CACHE apart.
cache=${EQUIV_CACHE:-${XDG_CACHE_HOME:-$HOME/.cache}/ratchet/equiv}
target=${EQUIV_TARGET:-$cache/target}
mkdir -p "$EQUIV_WORK/out"
rm -f "$EQUIV_WORK"/out/*

# A workspace of the tree's own manifest, lock file and kernel, and this tree's sim.
build() {
    local tree=$1 name=$2 dir=$cache/build-$2
    rm -rf "$dir"
    mkdir -p "$dir/crates/sim"
    cp "$tree/Cargo.toml" "$dir/Cargo.toml"
    for file in Cargo.lock rust-toolchain.toml; do
        if [ -f "$tree/$file" ]; then cp "$tree/$file" "$dir/$file"; fi
    done
    cp -R "$tree/crates/kernel" "$dir/crates/kernel"
    cp -R "$here/crates/sim/Cargo.toml" "$here/crates/sim/src" "$dir/crates/sim/"
    perl -0pi -e 's/members\s*=\s*\[[^\]]*\]/members = ["crates\/kernel", "crates\/sim"]/s' "$dir/Cargo.toml"
    echo "building the dumper against $tree/crates/kernel" >&2
    (cd "$dir" && cargo build --release --quiet -p sim --bin dump --target-dir "$target")
    cp "$target/release/dump" "$EQUIV_WORK/dump-$name"
}
build "$old" old
build "$new" new

ladder=""
s=20
while [ $s -lt "$max" ]; do
    ladder="$ladder $s"
    s=$((s * 2))
done
ladder="$ladder $max"
set -- $ladder
rungs=$#

start=$SECONDS
n=1
while [ $n -le "$seeds" ]; do
    eval "rung=\${$(((n - 1) % rungs + 1))}"
    jitter=$(((n * 7919) % (rung / 4 + 1)))
    size=$((rung - jitter))
    echo "$n $size"
    n=$((n + 1))
done | sort -k2,2nr | xargs -P "$jobs" -n 2 bash "$0" --one >"$EQUIV_WORK/results.txt" || true
elapsed=$((SECONDS - start))

results=$EQUIV_WORK/results.txt
same=$(grep -c '^same' "$results" || true)
differ=$(grep -c '^differ' "$results" || true)
echo "$seeds seeds, sizes up to $max, in ${elapsed}s on $jobs jobs: $same the same, $differ different"
features=$EQUIV_WORK/coverage.txt
cat "$EQUIV_WORK"/out/features-*.txt 2>/dev/null | sort | uniq -c | sort -k2 >"$features" || true
echo "coverage, as worlds that reached each feature under the old kernel: $features"
status=0
if grep -q '^failed' "$results"; then
    grep '^failed' "$results" | sort -k2,2n | while read -r _ seed size side rc; do
        echo "the $side dumper failed (exit $rc) on seed $seed, size $size: $EQUIV_WORK/out/$side-$seed.err"
    done
    status=1
fi
if grep -q '^orders' "$results"; then
    grep '^orders' "$results" | sort -k2,2n | while read -r _ seed size side; do
        echo "orders disagree under the $side kernel: seed $seed, size $size ($EQUIV_WORK/out/$side-$seed.txt)"
    done
    status=1
fi
if [ "$differ" -gt 0 ]; then
    grep '^differ' "$results" | sort -k2,2n | while read -r _ seed size line; do
        echo "differs: seed $seed, size $size, from line $line"
    done
    read -r _ seed size line < <(grep '^differ' "$results" | sort -k2,2n | head -1)
    echo "first difference, seed $seed size $size line $line:"
    echo "  old: $(sed -n "${line}p" "$EQUIV_WORK/out/old-$seed.txt")"
    echo "  new: $(sed -n "${line}p" "$EQUIV_WORK/out/new-$seed.txt")"
    if sed -n "${line}p" "$EQUIV_WORK/out/old-$seed.txt" | grep -q '^made '; then
        echo "  the worlds themselves differ: the generator asks the kernel what a member sees, and the two"
        echo "  answered differently just before that wire; the rest of each dump says how"
    fi
    echo "dumps: $EQUIV_WORK/out/old-$seed.txt $EQUIV_WORK/out/new-$seed.txt"
    status=1
fi
# Agreeing, the dumpers have nothing left to show; the results and the coverage stay.
if [ $status -eq 0 ]; then rm -f "$EQUIV_WORK/dump-old" "$EQUIV_WORK/dump-new"; fi
exit $status
