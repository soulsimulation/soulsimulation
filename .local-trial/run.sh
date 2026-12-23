set -uo pipefail
git fetch -q --deepen 30 origin; export V2_QUICK_BASE=9398718689e15a030d609b9df34cfc28efde2256
cd v2
bad=""
CASE=a_fork_with_kinds_its_creator_defined
echo "== the case"
cargo test -p worldd --release --locked --test serve -- --nocapture $CASE > t.txt 2>&1 || bad="$bad case"
grep -q "test $CASE.* ok" t.txt || bad="$bad case-did-not-run"
grep -E "^test |test result|panicked|the last" t.txt | cut -c1-400
echo "== the same world copied by worldd fork (this trial alone)"
python3 - <<'PY' || bad="$bad arm-not-made"
p='crates/worldd/tests/serve.rs'; s=open(p).read()
a='    assert_eq!(of_its_creator(&dir), (one.clone(), 2));\n'
assert s.count(a)==1
b=a+'''    {
        let x = d.join("x");
        let made = worldd()
            .args(["fork", "--from"]).arg(dir.join("checkpoints"))
            .arg("--to").arg(&x)
            .args(["--through", &format!("{}:1", "ab".repeat(16)), "--scope", &"cd".repeat(16)])
            .output().unwrap();
        println!("ARM fork: {:?} {}{}", made.status, String::from_utf8_lossy(&made.stdout), String::from_utf8_lossy(&made.stderr));
        std::fs::rename(x.join("ckpt"), x.join("checkpoints")).unwrap();
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            if !x.join(e.file_name()).exists() && !e.file_name().to_string_lossy().contains("lock") {
                println!("ARM copied {:?}", e.file_name());
                Command::new("cp").arg("-R").arg(e.path()).arg(x.join(e.file_name())).status().unwrap();
            }
        }
        let err = std::fs::File::create(d.join("x.err")).unwrap();
        let mut c = worldd().args(["serve", "--dir"]).arg(&x).arg("--socket").arg(d.join("xs")).stderr(err).spawn().unwrap();
        let mut ended = None;
        for _ in 0..200 {
            ended = c.try_wait().unwrap();
            if ended.is_some() || d.join("xs").exists() { break; }
            std::thread::sleep(Duration::from_millis(100));
        }
        println!("ARM serves: {}; ended {ended:?}", d.join("xs").exists());
        let _ = c.kill();
        let _ = c.wait();
        let said = std::fs::read_to_string(d.join("x.err")).unwrap();
        for l in said.lines().rev().take(12) { println!("ARM said: {l}"); }
    }
'''
open(p,'w').write(s.replace(a,b))
PY
cargo test -p worldd --release --locked --test serve -- --nocapture $CASE > t.txt 2>&1 || bad="$bad after-the-arm"
grep -E "^ARM|^error|^test |test result|panicked" -A3 t.txt | cut -c1-900 | head -60
grep -q "ARM serves: false" t.txt || bad="$bad the-fork-was-not-refused"
echo "== wrong:${bad:- nothing}"
[ -z "$bad" ]
