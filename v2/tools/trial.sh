#!/bin/bash
# TRIAL BRANCH ONLY, never merged (#9226): the cost of the index of named ids, main and the branch in turn on one runner.
main=6004b8a1d970af0e534ebc6acfc367dedb994b7d
export CARGO_TERM_COLOR=never
O="$RUNNER_TEMP/eden.json"; S="$RUNNER_TEMP/l10_cost.rs"; cp tools/l10_cost.rs "$S"
(cd .. && node v2/tools/import-eden/export/export.ts --template worlds/templates/eden-2026.json --map content/worlds/eden/map.json --out "$O") | tail -2
ls -la "$O" || exit 1
made() { # name, the named call, the closed argument, the refusal's words
  sed "s/NAMED/$2/; s/SHOWN/$3/; s/UNSAID/$4/; s/CONTAINERS/$5/" "$S" > crates/worldd/src/view_out/l10_cost.rs
  printf '\n#[cfg(test)]\nmod l10_cost;\n' >> crates/worldd/src/view_out/mod.rs
  python3 - <<'P'
p='crates/worldd/tests/acts/crowd_gate.rs'; s=open(p).read()
a="    m.tick_p99_ms = tick_ns["; assert s.count(a)==1
s=s.replace(a,'    let ms = |k: usize| tick_ns[k.min(tick_ns.len() - 1)] as f64 / 1e6;\n    let n = tick_ns.len();\n    println!("TICKS seed {seed} n {n} p50 {:.3} p99 {:.3} p99.9 {:.3} slowest five {:.2} {:.2} {:.2} {:.2} {:.2} ms", ms(n / 2), ms(n * 99 / 100), ms(n * 999 / 1000), ms(n - 5), ms(n - 4), ms(n - 3), ms(n - 2), ms(n - 1));\n'+a)
open(p,'w').write(s)
P
  cargo test -p worldd --locked --release --lib --test acts --no-run > "$RUNNER_TEMP/build.log" 2>&1 || { grep -E '^error' -A12 "$RUNNER_TEMP/build.log" | head -60; exit 1; }
  cp "$(grep -o 'target/release/deps/worldd-[0-9a-f]*' "$RUNNER_TEMP/build.log" | tail -1)" "$RUNNER_TEMP/$1-lib" || exit 1
  cp "$(grep -o 'target/release/deps/acts-[0-9a-f]*' "$RUNNER_TEMP/build.log" | tail -1)" "$RUNNER_TEMP/$1-acts" || exit 1
  git checkout -q HEAD -- crates; rm -f crates/worldd/src/view_out/l10_cost.rs
}
made branch 'inside.named(e, \&about)' 'Some((\&closed, true))' 'crate::closed::unsaid(\&tree, \&kept, \&said, \&|id| closed.hides(\&tree, id))' 'crate::closed::Containers::of(\&closed, \&tree)'
git checkout -q $main -- crates ../content || exit 1; git rm -q --cached crates/replica/src/unnamed.rs 2>/dev/null
made main '\&about' 'Some(\&closed)' '{ let _ = \&said; None }' '()'
cd crates/worldd; nproc; uptime
for i in 1 2 3; do for w in main branch; do
  echo "##### $w $i"
  EDEN_FACTS=$O "$RUNNER_TEMP/$w-lib" l10_cost --ignored --nocapture 2>&1 | grep -E "^COST|panicked|test result"
  EDEN_FACTS=$O CROWD_GATE_SEEDS=1 CROWD_GATE_SCENES=gather-50 CROWD_GATE_OUT=$RUNNER_TEMP "$RUNNER_TEMP/$w-acts" crowd_gate::crowd_gate --ignored --nocapture --exact 2>&1 | grep -E "^TICKS|panicked|digest"
done; done
uptime
