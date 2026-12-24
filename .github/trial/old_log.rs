//! Trial only: a log written before the mend, in which somebody was put far from where they rode to, is served as it is.
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use replica::effects::{Body, Change};

mod body_steps;
use body_steps::{Row, flat, jumps, parts, rows};
mod world_child;
use world_child::SpawnWorld;

fn serve(dir: &Path, args: &[&str]) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_worldd"))
        .args(["serve", "--dir"])
        .arg(dir)
        .args(args)
        .stdout(Stdio::piped())
        .spawn_world()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    while out.read_line(&mut line).unwrap() > 0 && !line.contains("listening ") {
        print!("start: {line}");
        line.clear();
    }
    assert!(line.contains("listening "), "it does not start");
    std::thread::spawn(move || for _ in out.lines().map_while(Result::ok) {});
    std::thread::sleep(Duration::from_secs(6));
    child.kill().unwrap();
    child.wait().unwrap();
}

#[test]
fn a_log_with_such_a_step_in_it_reads_as_it_is() {
    let dir = PathBuf::from(std::env::var_os("OLD_LOG").expect("OLD_LOG"));
    let text = std::fs::read_to_string(dir.parent().unwrap().join("facts.json")).unwrap();
    let im = import_eden::load(&text).unwrap();
    let bicycle = im.nodes["bicycle"];
    let mut body = None;
    for e in parts(&dir).into_iter().flat_map(|p| p.effects) {
        let Body::Changes(cs) = e.body else { continue };
        for c in cs {
            if let Change::Create { node, kind, .. } = c.change
                && kind.as_str().contains("body")
            {
                body = Some(node);
            }
        }
    }
    let body = body.expect("a body");
    let read = || rows(&dir, &im.tree, &[bicycle], body);
    let (was, bytes) = (read(), std::fs::read(dir.join("log")).unwrap());
    let far = jumps(&was);
    println!("before: {} rows, {} bytes, steps too long: {:?}", was.len(), bytes.len(), far.0);
    assert!(!far.0.is_empty(), "SETUP: the old one made no such step");
    let key = |r: &Row| (r.tick, r.at, r.seat);
    for args in [&[][..], &["--checkpoint-every", "1"][..], &[][..]] {
        serve(&dir, args);
        let now = read();
        assert!(now.len() >= was.len());
        assert!(was.iter().zip(&now).all(|(a, b)| key(a) == key(b)), "the same rows");
        let log = std::fs::read(dir.join("log")).unwrap();
        assert!(log.starts_with(&bytes), "its bytes stay");
        let last = was.last().unwrap().at;
        let moved = now[was.len()..].iter().map(|r| flat(r.at, last)).max().unwrap_or(0);
        println!("{args:?}: {} rows more, the body moved {moved} µm", now.len() - was.len());
        assert!(moved < 50_000, "it stands where the log has it");
        assert_eq!(jumps(&now).0.len(), far.0.len(), "no new one");
    }
}
