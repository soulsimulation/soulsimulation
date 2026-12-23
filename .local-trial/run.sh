set -uo pipefail
git fetch -q --deepen 30 origin; export V2_QUICK_BASE=3a9f25d5d41aff84abb512905b60185c5e80054d
cd v2
bad=""
step() { # step <name> <lines> <command...>: what matters of its output, and its name kept when it fails
  local n=$1 k=$2; shift 2; echo "== $n"
  "$@" > out.txt 2>&1 || bad="$bad [$n]"
  grep -E "^test .*FAILED|test result|panicked|^error|left:|right:|took|v2: worldd-edit" -A2 out.txt | cut -c1-600 | tail -n "$k"
}
L=crates/sim/src/links/last_way.rs; T=a_crossing_through_its_own_thing_that_nothing_holds_it_against_is_listed
arm() { # arm <name> <what is taken out> <what stands in its place>: the test must fail without it
  echo "== without: $1"
  grep -qF -- "$2" $L || { bad="$bad [arm not made: $1]"; return; }
  python3 - "$2" "$3" <<'PY'
import sys
p='crates/sim/src/links/last_way.rs'; s=open(p).read(); assert s.count(sys.argv[1])==1
open(p,'w').write(s.replace(sys.argv[1],sys.argv[2]))
PY
  cargo test -p sim --release --locked --test rack_crossings -- $T > out.txt 2>&1 && bad="$bad [passes without: $1]"
  grep -E "^error|panicked|left:|right:|test result" -A1 out.txt | cut -c1-300 | head -12
  git checkout -q -- $L
}
step quick 20 bash tools/ci.sh quick
step "sim: racks, last ways, edits" 60 cargo test -p sim --release --locked --no-fail-fast --test rack_crossings --test last_way --test about_crossings --test deck_floor --test edit_edges --test edit_track_landing --test ordinary_geometry
arm "a kept way is not listed twice" " && l.kept.is_none();" ";"
arm "a joined flight is looked at" "floor.is_none() || b.loose.iter().any(|s| s.link == l.id)" "floor.is_none() && l.id == l.id"
step "the whole of edit_served, first half" 40 bash tools/ci.sh worldd-edit-0
step "the whole of edit_served, second half" 40 bash tools/ci.sh worldd-edit-1
echo "== wrong:${bad:- nothing}"
[ -z "$bad" ]
