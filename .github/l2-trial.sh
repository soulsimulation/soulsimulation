cat > $RUNNER_TEMP/one.sh <<'ONE_ENDS'
R=$PWD; T=$R/v2/target; K=$RUNNER_TEMP/walk; mkdir -p $K; export CARGO_TARGET_DIR=$T
q() { "$@" > $K/q.log 2>&1 || { tail -60 $K/q.log; echo "RED $*"; exit 1; }; }
rustup target add wasm32-unknown-unknown >/dev/null 2>&1; cd v2
rustup component add rustfmt clippy >/dev/null 2>&1; if V2_QUICK_BASE=98d1e98338 tools/ci.sh quick > $K/quick.log 2>&1; then echo 'INFO the quick check is green'; else grep -v 'Compiling\|Checking' $K/quick.log | tail -40; echo 'RED quick (the walk goes on)'; fi
q cargo build --release --locked -p worldd -p gatewayd -p directoryd -p testworld; q cargo build --release --locked -p assets --bin assets-check
q cargo install wasm-bindgen-cli --locked --root $T/tools --quiet --version "$(sed -n '/^name = "wasm-bindgen"$/{n;s/^version = "\(.*\)"$/\1/p;}' Cargo.lock)"
q cargo build -p replica --release --target wasm32-unknown-unknown --locked --features vectors; q $T/tools/bin/wasm-bindgen --target web --out-dir $T/wasm-load/pkg $T/wasm32-unknown-unknown/release/replica.wasm
q git clone -q https://github.com/soulsimulation/soul $K/soul; cd $K/soul; q git fetch -q origin trial/l2-h-left-open-6; q git checkout -q 90faa2532ac7b2efe85a4587c4f05486a8c02246; q npm ci --silent; q node tools/kit.mjs fetch; sed -i "s|'tools/entry/format.mjs', |'tools/entry/format.mjs', 'tools/entry/own-moves.mjs', 'content/own-moves.json', |" tools/carry.mjs; q node tools/carry.mjs --from $R
q node served/build.mjs --out $K/client --version 0.6.99 --pkg $T/wasm-load/pkg; cat kit.pin.json | grep '"version"'
cd $R; q git fetch -q --depth 1 origin fd82eb49c3b980eb9dc2f8b1d8097f08e51cc83b; q git worktree add -q $K/r200 fd82eb49c3b980eb9dc2f8b1d8097f08e51cc83b
cd $K; OLD_R=$K/r200 CI=1 PORT=7810 V2_BIN=$T/release V2_REPLICA_PKG=$T/wasm-load/pkg OLD_BIN=$K/soul/kit/bin/linux-x64 OLD_PKG=$K/soul/kit/lib CLIENT=$K/client timeout 2100 node $R/.github/l2-walk.mjs $R > $K/walk.log 2>&1; E=$?
grep "^INFO\|^status\|^OK\|^WRONG\|^walk\|^place\|^----\|^set\|WRONG$\|^all\|^define\|^undo\|^raise\|^remove\|^worldd: " $K/walk.log | cut -c1-900; echo "result $E"; exit $E
ONE_ENDS
cat > $RUNNER_TEMP/two.sh <<'TWO_ENDS'
R=$PWD; node v2/tools/import-eden/export/export.ts --out $RUNNER_TEMP/eden.json --map content/worlds/eden/map.json 2>&1 | tail -3; ls -la $RUNNER_TEMP/eden.json; export FACTS=$RUNNER_TEMP/eden.json ENTRIES=$RUNNER_TEMP/entries.json
python3 - <<'P'
import glob,json,os
out={}
for f in glob.glob('content/kinds/**/*.json',recursive=True):
    d=json.load(open(f))
    if isinstance(d,dict) and d.get('format')=='souls-entry/1': out[d['kind']]=d
json.dump(out,open(os.environ['ENTRIES'],'w')); print('INFO entries',len(out))
P
cat >> v2/crates/worldd/src/decks/tests/borders.rs <<'T'

#[test]
fn trial_how_long_a_start_looks() {
    let text = std::fs::read_to_string(std::env::var("FACTS").unwrap()).unwrap();
    let mut w = W::on(&text);
    let entries = std::fs::read_to_string(std::env::var("ENTRIES").unwrap()).unwrap();
    w.entries = Arc::new(parse(&entries).expect("the entries"));
    let mut ops = Vec::new();
    for k in 0..120i64 {
        let (x, z) = (-110_000 + (k % 12) * 19_000, -90_000 + (k / 12) * 19_000);
        let pts = [[x, z], [x + 10_000, z], [x + 10_000, z + 8_000]];
        let mut op = w.lay(&w.hedged, &pts);
        if let Op::Place { name, .. } = &mut op {
            *name = k as u64 + 1;
        }
        ops.push(op);
    }
    w.edit_with(ops, false).unwrap();
    let (tree, header) = (w.live.tree(), w.live.header());
    let nodes = tree.to_state().nodes.len();
    let t = std::time::Instant::now();
    let _town = w.town();
    println!("TIME nodes {nodes}: the town cut whole once: {:?}", t.elapsed());
    let ground = crate::buildsafe::ground_in(tree).unwrap();
    let t = std::time::Instant::now();
    let bare = sim::borders::bare(tree, ground, &of_kinds(&w.entries, tree, stands));
    println!("TIME boxes worked out for {} things: {:?}", bare.len(), t.elapsed());
    let t = std::time::Instant::now();
    println!("TIME homes asked for: {}: {:?}", homes(tree, &w.entries).len(), t.elapsed());
    let mut second = stands_at(&w, [0, 17_500]);
    second.body = Id::new(Scope([0x77; 16]), 2).unwrap();
    let mut third = second.clone();
    third.body = Id::new(Scope([0x77; 16]), 3).unwrap();
    let all = [stands_at(&w, [3_500, 19_500]), second.clone(), third.clone()];
    let sizes = BTreeMap::from([(second.body, Size::Giant), (third.body, Size::Medium)]);
    for (n, sizes) in [(0, &BTreeMap::new()), (1, &BTreeMap::new()), (3, &BTreeMap::new()), (3, &sizes)] {
        let mut open = Vec::new();
        let t = std::time::Instant::now();
        let given = given_boxes((tree, header), &w.entries, (&all[..n], sizes), &mut open);
        let given = given.map(|g| (g.0.len(), g.1.len()));
        println!("TIME {n} bodies, {} sizes: given, left {given:?}: {:?}", 1 + sizes.len(), t.elapsed());
        for l in open.iter().take(6) {
            println!("INFO {l}");
        }
    }
}
T
python3 - <<'P'
p='v2/crates/worldd/src/decks/tests.rs'; s=open(p).read()
a="    fn new() -> W {\n        let im = import_eden::load(&facts()).expect(\"the world loads\");"
assert a in s
s=s.replace(a,"    fn new() -> W {\n        W::on(&facts())\n    }\n\n    fn on(text: &str) -> W {\n        let im = import_eden::load(text).expect(\"the world loads\");")
open(p,'w').write(s)
P
cd v2; E=0; cargo test --release -p worldd --lib -- trial_how_long --nocapture 2>&1 | grep -v "Compiling\|Downloaded" | tail -60; [ "${PIPESTATUS[0]}" = 0 ] || { echo "RED the start's time"; E=1; }
sed -i 's/unwrap_or(h)$/unwrap_or(h); h/' crates/sim/src/setdown/mod.rs; grep -n "unwrap_or(h); h" crates/sim/src/setdown/mod.rs
cargo test -p sim --lib -- i11261 2>&1 | tail -15 | tee old.txt; if grep -q "1 failed" old.txt; then echo "INFO without the mend #11261's test is red, as it must be"; else E=1; echo "RED #11261's test passes without the mend, or did not run"; fi
echo "result $E"; exit $E
TWO_ENDS
A=0; B=0; bash $RUNNER_TEMP/one.sh || A=1; export CARGO_TARGET_DIR=$PWD/v2/target; bash $RUNNER_TEMP/two.sh || B=1; echo "result walk $A, times and red proof $B"; exit $((A+B))
