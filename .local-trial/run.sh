set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE "^test .*FAILED|test result|panicked|called|the part|left:|right:|^error|^warning|^ +-->|problem|runs back|crates/|^[+-]" | tail -90 | cut -c1-900; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "i10251" cargo test -p worldd --locked --test acts -- i10251
part "acts" cargo test -p worldd --locked --test acts
part "sky, loose" cargo test -p worldd --locked --test heard_sky --test loose
part "worldd lib" cargo test -p worldd --locked --lib
part "Clippy" cargo clippy -p worldd --all-targets --locked -- -D warnings
echo "green so far: rc $rc"
python3 - <<'P'
p='crates/worldd/src/answers.rs'; s=open(p).read()
a='        })?;\n        self.never_back(&mut effects);\n'
assert s.count(a)==1
open(p,'w').write(s.replace(a,'        })?;\n'))
P
part "without the line in commit_forms (the refused act's test must fail, the other pass)" cargo test -p worldd --locked --test acts -- i10251
exit 0
