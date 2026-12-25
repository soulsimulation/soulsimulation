# T2's four shoulds: the new tests are green, and each goes red without what it is for.
cd v2; bad=0
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0
step() { local n=$1; shift; echo "=== $n"; "$@"; local c=$?; echo "=== $n: exit $c"; [ $c = 0 ] || bad=1; }
red() { local n=$1 want=$2; shift 2; echo "=== without $n"; "$@" > /tmp/red.txt 2>&1; local c=$?; grep -E "^test |panicked|assert|left:|right:|^error|could not compile|from a store" /tmp/red.txt | head -20
  if [ $c != 0 ] && grep -q "$want" /tmp/red.txt && ! grep -q "could not compile" /tmp/red.txt; then echo "=== without $n: red, as it must be"; else echo "=== without $n: NOT RED (exit $c)"; bad=1; fi; git checkout -q -- crates; }
step fmt cargo fmt --all --check
step clippy cargo clippy -q -p supervisor -p worldd --all-targets --locked -- -D warnings
step supervisor cargo test -p supervisor --lib
step turned cargo test -p worldd --test edit_served i10197 -- --nocapture --test-threads=3
D=crates/supervisor/src/deploy.rs; T=crates/supervisor/src/tiles.rs; W=crates/worldd/src/turning.rs
python3 - $D 'self.knows_turned(new)?;' '' <<'P' || bad=1
import sys
p,a,b=sys.argv[1:]; t=open(p).read(); assert t.count(a)==1,t.count(a); open(p,'w').write(t.replace(a,b))
P
red "the refusal of a deploy" "i10197_a_turned_world_is_not_deployed_onto_a_build_that_does_not_know_one ... FAILED" cargo test -p supervisor --lib i10197
python3 - $T 'taken_up(&state, self.canary.start_within, &mut || unit.exited())' 'Ok(())' <<'P' || bad=1
import sys
p,a,b=sys.argv[1:]; t=open(p).read(); assert t.count(a)==1,t.count(a); open(p,'w').write(t.replace(a,b))
P
red "the wait for the start" "i10197_deploy_tiles_waits_for_the_start_that_has_the_ask ... FAILED" cargo test -p supervisor --lib i10197
row="cargo test -p worldd --test edit_served i10197_a_turn_back_is_said_only -- --nocapture"
for b in 'None' '{ self.now(turned(Form::OnePiece), State::Turned, own); None }'; do
python3 - $W 'true => self.confirm(turned(Form::OnePiece)),' "true => $b," <<'P' || bad=1
import sys
p,a,b=sys.argv[1:]; t=open(p).read(); assert t.count(a)==1,t.count(a); open(p,'w').write(t.replace(a,b))
P
red "the word of a folder from a store ($b)" "from a store: " $row
done
exit $bad
