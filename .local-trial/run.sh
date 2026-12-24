set -uo pipefail
rc=0
cd v2
part() { local n=$1; shift; echo "== $n"; date -u +%T; "$@" 2>&1 | grep -aE "^\[|^named|^test .*FAILED|test result|panicked|called|left:|right:|one in the other|set down asked|Vec3 \{|reads among|lie there|choices|clear of|^error|^warning|^ +-->|^[0-9 ]+\|.*|= note|crates/|^[+-]" | tail -120 | cut -c1-700; [ ${PIPESTATUS[0]} = 0 ] || { rc=1; echo "== $n FAILED"; }; }
part "format" cargo fmt --all --check
part "Clippy" cargo clippy -p sim -p worldd --all-targets --locked -- -D warnings
part "same moment" cargo test -p worldd --locked --test acts -- same_moment --nocapture --test-threads=1
part "acts" cargo test -p worldd --locked --test acts
part "set-downs, served" cargo test -p worldd --locked --test edit_served -- place set_down down
part "sim set-down" cargo test -p sim --locked --lib -- setdown
echo "green so far: rc $rc"
git checkout -q -- crates
sed -i 's/false => self.landing(),/false => Vec::new(),/' crates/worldd/src/answers.rs; git diff --stat -- crates
part "what waits not counted (must fail)" cargo test -p worldd --locked --test acts -- in_the_tick_in_which --nocapture
git checkout -q -- crates
cat >> crates/sim/src/forms/amounts.rs <<'W'

#[cfg(test)]
mod worst_case {
    use super::*;
    #[test]
    fn worst() {
        let row = |x: u64| Value::Array([x, 0, 20, 20, 0, 0, 700].map(Value::Uint).to_vec());
        for (own, theirs, things) in [(7, 7, 20), (64, 64, 20), (64, 64, 200), (64, 64, 1000)] {
            let rows = |n: u64, off: u64| Value::Array((0..n).map(|k| row(off + k * 45)).collect());
            let own = BTreeMap::from([(crate::ground::scene::F_SOLIDS, rows(own, 0))]);
            let lying: Lying = (0..things)
                .map(|k| {
                    let f = BTreeMap::from([(crate::ground::scene::F_SOLIDS, rows(theirs, 22))]);
                    (Id::new(1, 1000 + k).unwrap(), stood(&f, Vec3::ZERO, Quat::IDENTITY))
                })
                .collect();
            let x = crate::ground::scene::Xform { pos: Vec3::ZERO, rot: Quat::IDENTITY };
            let loose = Loose { own, lies: vec![(x, lying)] };
            let t = std::time::Instant::now();
            let mut hit = 0;
            for p in 0..64 {
                let at = Vec3::new(0, 0, p * 100);
                hit += usize::from(loose.met(at, Quat::IDENTITY, &|_| false).is_some());
            }
            println!("[worst] own {} theirs {theirs} things {things}: 64 places {:?} hit {hit}", loose.own.len(), t.elapsed());
        }
    }
}
W
part "worst case, optimised" cargo test -p sim --release --locked --lib -- worst_case --nocapture
git checkout -q -- crates
echo "end rc $rc"
exit 0
