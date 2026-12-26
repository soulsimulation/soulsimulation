//! #8641: a served world's own paces, from `worldd pace` to its root: they count from the next start, the world writes
//! them once and no edit does, a start whose `world.json` names none and a fork go on at them, and cleared they are the
//! engine's own again. How fast a body then goes is `serve`'s own test (`s10c_lockstep::paces_tests`).

use super::*;
use replica::paces::{F_PACES, REFUSED};

/// What a start says of the paces [`FAST`].
const SAID: &str = "worldd: its own paces: walk 2.8, jog 3.2, run 4 m/s";
const FAST: [u64; 3] = [2_800, 3_200, 4_000];

/// `worldd pace` on the world of `dir`: its line, or why it refused.
fn pace(dir: &Path, args: &[&str]) -> Result<String, String> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_worldd"));
    let o = command.args(["pace", "--dir"]).arg(dir).args(args).output();
    let o = o.expect("worldd runs");
    let text = |b: &[u8]| String::from_utf8_lossy(b).trim().to_owned();
    if o.status.success() {
        Ok(text(&o.stdout))
    } else {
        Err(text(&o.stderr))
    }
}

/// The paces the log of `dir` sets on its root, in order.
fn written(dir: &Path) -> Vec<[u64; 3]> {
    let log = sim::log::recover(&std::fs::read(dir.join("log")).unwrap()).unwrap();
    let parts = (log.records.iter())
        .filter(|r| !sim::recorder::is_input(r))
        .filter_map(|r| replica::effects::Part::read(r).ok());
    let mut out = Vec::new();
    for e in parts.flat_map(|p| p.effects) {
        let replica::effects::Body::Changes(changes) = e.body else {
            continue;
        };
        for c in changes {
            if let replica::effects::Change::Set { field, to, .. } = c.change
                && field == F_PACES
            {
                let paces = replica::paces::read(&BTreeMap::from([(field, to)]));
                out.push(paces.unwrap().expect("three paces"));
            }
        }
    }
    out
}

/// The creator tries to set the paces of `w` by an edit: refused, ticks having run by then.
fn no_edit_sets_them(w: &Seeded, socket: &Path, creator: Actor, sequence: u64) {
    let mut world = connect_socket(socket);
    let set = Op::Set {
        node: Ref::Node(w.root),
        field: F_PACES,
        to: replica::paces::value([1_400, 2_500, 4_000], 0),
    };
    let bytes = edit_intent(w, creator, sequence, 0, set);
    let length = u32::try_from(bytes.len()).unwrap().to_be_bytes();
    world.write_all(&length).unwrap();
    world.write_all(&bytes).unwrap();
    let got = socket_answer(&mut world);
    assert_eq!((got.kind, got.reason.as_str()), (2, REFUSED), "{got:?}");
}

#[test]
fn a_worlds_own_paces_are_written_once_kept_by_a_fork_and_cleared() {
    let d = scratch("paces8641");
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    std::fs::copy(
        content.join("body/humanoid.json"),
        entries.join("humanoid.json"),
    )
    .unwrap();
    // With no Soul, as a world others are made from is: only such a one has a `boot`.
    let text = testworld::generate(1, 0).expect("the test world").text;
    let mut w = seed_entries(&d, &text, 0, (-40, 30), Some(&entries));
    let (c, by) = creator(0xab);
    static_creator(&w, c);
    let meta = w.dir.join("world.json");
    let plain = std::fs::read_to_string(&meta).unwrap();

    // Each bound, by name; the world's file is left as it was.
    for ([walk, jog, run], why) in [
        (["0.6", "2.5", "4"], "paces.walk-slow"),
        (["2.8", "3.1", "4"], "paces.jog-near"),
        (["1.4", "2.5", "4.1"], "paces.too-fast"),
        (["1.4", "2.5", "2.4"], "paces.run-slow"),
    ] {
        let e = pace(&w.dir, &["--walk", walk, "--jog", jog, "--run", run]).unwrap_err();
        println!("{e}");
        assert!(e.contains(why), "{e}");
    }
    pace(&w.dir, &["--walk", "2.8"]).expect_err("all three or none");
    assert_eq!(std::fs::read_to_string(&meta).unwrap(), plain);

    let socket = d.join("s");
    let mut sequence = 0;
    let mut start = |w: &Seeded, store: Option<&str>, said: bool| {
        let s = serve_args(w, &socket, store, &["--checkpoint-every", "1"], &[]);
        let mut lines = Vec::new();
        while !(lines.last()).is_some_and(|l: &String| l.starts_with("listening ")) {
            let next = s.lines.recv_timeout(Duration::from_secs(300));
            lines.push(next.expect("it starts"));
        }
        sequence += 1;
        no_edit_sets_them(w, &socket, by, sequence);
        lines.extend(s.lines.try_iter());
        assert_eq!(lines.iter().any(|l| l == SAID), said, "{lines:#?}");
        s
    };
    let set = ["--walk", "2.8", "--jog", "3.2", "--run", "4"];
    println!("{}", pace(&w.dir, &set).unwrap());
    drop(start(&w, None, true));
    assert_eq!(written(&w.dir), [FAST], "written at the first tick");
    drop(start(&w, None, true));
    assert_eq!(written(&w.dir), [FAST], "the same again writes nothing");

    // The root is what holds: a folder whose file names no paces goes on at them.
    std::fs::write(&meta, &plain).unwrap();
    let s = start(&w, None, true);
    assert_eq!(written(&w.dir), [FAST]);
    let end = Instant::now() + Duration::from_secs(60);
    let kept = || sim::checkpoint::restore(&w.dir.join("checkpoints")).unwrap();
    while !kept().is_some_and(|r| worldd::paces::held(&r.tree).mm() == FAST) {
        assert!(Instant::now() < end, "no checkpoint holds the paces");
        std::thread::sleep(Duration::from_millis(100));
    }
    drop(s);

    // A fork of it, whose `world.json` names none either.
    let (parent, dir) = (d.join("p"), d.join("f"));
    std::fs::rename(&w.dir, &parent).unwrap();
    std::fs::rename(parent.join("checkpoints"), parent.join("ckpt")).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_worldd"))
        .args(["fork", "--from"])
        .arg(parent.join("ckpt"))
        .arg("--template")
        .arg(&parent)
        .arg("--to")
        .arg(&dir)
        .args(["--through", &format!("{}:1", "ab".repeat(16))])
        .args(["--scope", &"cd".repeat(16)])
        .output()
        .expect("worldd runs");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    w = Seeded {
        dir,
        root: Id::new(Scope([0xcd; 16]), 0).unwrap(),
        ..w
    };
    let bucket = d.join("store");
    record(&bucket, &w, c);
    let store = format!("folder:{}", bucket.display());
    drop(start(&w, Some(&store), true));
    assert_eq!(written(&w.dir), [[0; 3]; 0], "it had them already");

    // Cleared: the engine's own again, recorded as such, and nothing said of paces of its own.
    println!("{}", pace(&w.dir, &["--clear"]).unwrap());
    drop(start(&w, Some(&store), false));
    assert_eq!(written(&w.dir), [[1_400, 2_500, 4_000]]);
    let _ = std::fs::remove_dir_all(&d);
}
