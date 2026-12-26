#!/usr/bin/env bash
# The build of 0.200 and the weather rule's build run the same worlds; every file they write is compared.
set -uo pipefail
root=$(git rev-parse --show-toplevel) all=/tmp/two; mkdir -p $all
export CARGO_TARGET_DIR=$all/target
build() { # <name> <commit>
  git -C "$root" worktree add -q --detach $all/$1 "$2" || exit 1
  mkdir -p $all/$1/v2/crates/worldd/tests/heard_sky; cp "$root/trial-two/two_builds.rs" $all/$1/v2/crates/worldd/tests/heard_sky/
  printf '\n#[path = "heard_sky/two_builds.rs"]\nmod two_builds;\n' >> $all/$1/v2/crates/worldd/tests/heard_sky.rs
  (cd $all/$1/v2 && cargo test -p worldd --locked --test heard_sky --no-run 2>&1 | tee $all/$1.build | grep -E "^error|^warning: unused|Executable" -A6)
  local bin; bin=$(sed -n 's/.*Executable.*(\(.*\))$/\1/p' $all/$1.build | tail -1); case $bin in /*) ;; *) bin=$all/$1/v2/$bin ;; esac
  cp "$bin" $all/$1.bin || exit 1; echo "$1 is $2: $(sha256sum $all/$1.bin | cut -c1-12)"
}
go() { # <build> <out> [<from>]
  mkdir -p $all/$2; echo "--- $1 runs into $2${3:+, going on from $3}"
  (cd $all/$1/v2/crates/worldd && TWO_OUT=$all/$2 ${3:+env TWO_FROM=$all/$3} $all/$1.bin --nocapture --test-threads=4 two_builds > $all/$2.said 2>&1); echo "exit $?"
  grep -E "^(lamps|souls)-|panicked at|^test result" $all/$2.said | sort
}
same() { local n=0 f; for f in lamps-3369 lamps-8250 souls-3369 souls-8250 souls-7; do for x in $f $f.txt; do if cmp $all/$1/$x $all/$2/$x; then n=$((n+1)); else diff $all/$1/$f.txt $all/$2/$f.txt | cut -c1-600 | head -20; fi; done; done; echo "SAME $n of 10 files: $1 and $2"; [ $n = 10 ]; }
build old fd82eb49c3; build new 8b3538d14f
go old a; go new b
go old a-on a; go new b-on a
go old a-again
echo; for f in lamps-3369 lamps-8250 souls-3369 souls-8250 souls-7; do echo "== $f"; cut -c1-1500 $all/a/$f.txt; done
echo; ok=0
same a a-again || echo "the old build does not repeat itself"
same a b || ok=1
same a-on b-on || ok=1
exit $ok
