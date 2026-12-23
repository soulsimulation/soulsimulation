//! #9462: whoever runs a world's programs takes one library entry into their own world with one command,
//! `worldd entries take`, while it runs: staged, rehearsed as a release's deploy rehearses, put in place, served from the
//! world's next start. What does not fit, a rehearsal that fails, or a kill leaves the world its own entries whole.

use super::*;

#[path = "../end_group/mod.rs"]
mod end_group;

type Files = BTreeMap<String, Vec<u8>>;

/// The files of `dir`'s folder `name`, by their path in it: none when there is no such folder.
fn files(dir: &Path, name: &str) -> Option<Files> {
    fn walk(at: &Path, under: &Path, out: &mut Files) {
        for e in std::fs::read_dir(at).unwrap().flatten() {
            if e.path().is_dir() {
                walk(&e.path(), under, out);
            } else {
                let name = e.path().strip_prefix(under).unwrap().display().to_string();
                out.insert(name, std::fs::read(e.path()).unwrap());
            }
        }
    }
    let at = dir.join(name);
    at.is_dir().then(|| {
        let mut out = Files::new();
        walk(&at, &at, &mut out);
        out
    })
}

/// All of a world's folder that a taking may touch.
fn touched(w: &Seeded) -> [Option<Files>; 5] {
    [
        "entries",
        "entries.next",
        "entries.before",
        ".entries.before.new",
        "hatches",
    ]
    .map(|n| files(&w.dir, n))
}

fn take(w: &Seeded, kinds: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_worldd"));
    c.args(["entries", "take", "--dir"])
        .arg(&w.dir)
        .arg("--kinds")
        .arg(kinds)
        .env_remove("WORLDS_ROOT");
    c
}

fn done(mut c: Command) -> (i32, String) {
    let out = c.output().expect("worldd entries take runs");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    println!("exit {:?}\n{said}", out.status.code());
    (out.status.code().unwrap_or(-1), said)
}

#[tokio::test(flavor = "multi_thread")]
async fn i9462_a_world_s_operator_takes_one_library_entry_into_it() {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let d = scratch("take");
    let folder = |name: &str, of: &[&str]| {
        let at = d.join(name);
        std::fs::create_dir_all(&at).unwrap();
        for f in of {
            let from = content.join(f);
            std::fs::copy(&from, at.join(from.file_name().unwrap())).unwrap();
        }
        at
    };
    let start = folder("start", &["body/humanoid.json"]);
    let bench = folder("bench", &["seating/bench.json"]);
    let (maker, actor) = creator(0xc4);
    let facts = testworld::generate(1, 0).expect("the test world").text;
    let world = |name: &str| {
        std::fs::create_dir_all(d.join(name)).unwrap();
        let w = seed_entries(&d.join(name), &facts, 1, (-40, 30), Some(&start));
        static_creator(&w, maker);
        w
    };
    let (a, b) = (world("a"), world("b"));
    let (sock_a, sock_b) = (d.join("as"), d.join("bs"));
    let served_a = serve_with(&a, &sock_a, None);
    let served_b = serve_with(&b, &sock_b, None);
    served_a.line("listening ", 120);
    served_b.line("listening ", 120);
    let (url, tokens) = gateway(&sock_a, &[actor]).await;
    let mut in_a = sign_in(&url, &tokens[0]).await;
    let (url, tokens) = gateway(&sock_b, &[actor]).await;
    let mut in_b = sign_in(&url, &tokens[0]).await;
    let (walled, _) = send(
        &mut in_a,
        edit_intent(&a, actor, 1, 0, wall(&a, -30 * M, 30 * M)),
    )
    .await;
    assert_eq!(walled.kind, 1, "world a runs: {walled:?}");
    let (own_a, own_b) = (touched(&a), touched(&b));
    assert!(own_a[1].is_none() && own_a[2].is_none(), "a fresh world");

    // A hosting machine's world is its deploy's.
    let mut c = take(&a, &bench);
    c.env("WORLDS_ROOT", &d);
    let (code, said) = done(c);
    assert_eq!(code, 3, "{said}");
    assert!(said.contains("refused: entries.hosted: w: "), "{said}");
    assert_eq!(touched(&a), own_a);

    // A change the world's state may not fit is held by name, and there is nothing else to take.
    let other = folder("other", &[]);
    let body = std::fs::read_to_string(content.join("body/humanoid.json")).unwrap();
    let owned = body.replacen("\"owner\": \"family\"", "\"owner\": \"thing\"", 1);
    assert_ne!(owned, body, "another owner");
    std::fs::write(other.join("humanoid.json"), owned).unwrap();
    let (code, said) = done(take(&a, &other));
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("kept: entries.owner-changed: w: "), "{said}");
    assert!(said.contains("nothing to take"), "{said}");
    assert_eq!(touched(&a), own_a);

    // A copy that does not serve (its socket's path is too long to bind) is refused by the rehearsal's name; what was
    // staged for it, the entry and its hatch, is gone again.
    let chess = folder(
        "chess",
        &["games/chess_table.json", "games/chess_move.wasm"],
    );
    let long = d.join("l".repeat(100));
    std::fs::create_dir_all(&long).unwrap();
    let mut c = take(&a, &chess);
    c.env("TMPDIR", &long).args(["--start-within-s", "3"]);
    let (code, said) = done(c);
    assert_eq!(code, 3, "{said}");
    assert!(said.contains("1 hatch modules installed"), "{said}");
    assert!(said.contains("refused: rehearsal.no-start: w: "), "{said}");
    assert!(
        said.contains("not taken: the world keeps its own"),
        "{said}"
    );
    assert_eq!(touched(&a), own_a);
    assert_eq!(std::fs::read_dir(&long).unwrap().count(), 0, "no copy left");

    // Killed as it rehearses, then as it puts the entries in place: `entries/` is the old set or the new, whole.
    let old = own_a[0].clone().expect("the world's entries");
    let run_until = |kinds: &Path, ready: &dyn Fn(&str) -> bool| {
        use std::os::unix::process::CommandExt;
        let mut child = take(&a, kinds)
            .stdout(Stdio::piped())
            .process_group(0)
            .spawn_world()
            .expect("worldd entries take runs");
        let out = child.stdout.take().unwrap();
        let heard = Arc::new(std::sync::Mutex::new(String::new()));
        let hears = Arc::clone(&heard);
        std::thread::spawn(move || {
            for l in BufReader::new(out).lines().map_while(Result::ok) {
                hears.lock().unwrap().push_str(&l);
            }
        });
        let end = Instant::now() + Duration::from_secs(300);
        while !ready(&heard.lock().unwrap()) {
            assert!(Instant::now() < end, "never came so far");
            assert!(child.try_wait().unwrap().is_none(), "ended too soon");
            std::thread::sleep(Duration::from_micros(200));
        }
        child
    };
    let kill_when = |ready: &dyn Fn(&str) -> bool| {
        let mut child = run_until(&bench, ready);
        // It and the copy it rehearses on.
        end_group::end_group(child.id()).unwrap();
        child.wait().unwrap();
    };
    kill_when(&|said| said.contains("rehearsing on a copy"));
    assert_eq!(files(&a.dir, "entries").as_ref(), Some(&old));
    let before = a.dir.join("entries.before");
    kill_when(&|_| before.exists());
    let left = files(&a.dir, "entries").expect("never without entries");
    println!("killed as it put them in place: {} entries", left.len());
    if left != old {
        assert!(left.contains_key("eden.bench.json"));
        assert_eq!(left.len(), old.len() + 1);
    }
    assert_eq!(files(&a.dir, "entries.before").as_ref(), Some(&old));

    // The same command again finishes, while the world runs on.
    let (code, said) = done(take(&a, &bench));
    assert_eq!(code, 0, "{said}");
    let benched = files(&a.dir, "entries").unwrap();
    let mut own = benched.clone();
    assert!(own.remove("eden.bench.json").is_some(), "the bench");
    assert_eq!(own, old, "beside the world's own");
    // Two at once, each with its own temporary folder, the first held as it rehearses: the second is refused and changes
    // nothing, not the entries kept before nor a hatch; the first then takes its entry.
    let chair = folder("chair", &["seating/chair.json"]);
    let mut first = run_until(&chair, &|said| said.contains("rehearsing on a copy"));
    let group = rustix::process::Pid::from_child(&first);
    rustix::process::kill_process_group(group, rustix::process::Signal::STOP).unwrap();
    let held = touched(&a);
    let mut c = take(&a, &chess);
    c.env("TMPDIR", folder("other-tmp", &[]));
    let (code, said) = done(c);
    let after = touched(&a);
    rustix::process::kill_process_group(group, rustix::process::Signal::CONT).unwrap();
    assert_eq!(code, 3, "{said}");
    assert!(said.contains("refused: entries.busy: w: "), "{said}");
    assert!(held[1].is_some(), "the first's entries are staged");
    assert_eq!(after, held);
    assert_eq!(first.wait().unwrap().code(), Some(0), "the first takes it");
    let now = touched(&a);
    let mut own = now[0].clone().unwrap();
    assert!(own.remove("eden.chair.json").is_some(), "the chair");
    assert_eq!(own, benched, "beside all it had");
    assert_eq!(now[1], None, "nothing left staged");
    assert_eq!(now[2].as_ref(), Some(&benched), "what it had is kept");
    assert_eq!((&now[3], &now[4]), (&None, &own_a[4]));
    let (still, _) = send(
        &mut in_a,
        edit_intent(&a, actor, 2, walled.version, wall(&a, -26 * M, 30 * M)),
    )
    .await;
    assert_eq!(still.kind, 1, "world a ran through it: {still:?}");

    // Its operator stops it and starts it again: a bench can be placed in it.
    drop((in_a, served_a));
    let sock_a = d.join("as2");
    let served_a = serve_with(&a, &sock_a, None);
    let line = served_a.line("kinds defined: ", 120);
    let pin = line
        .split(['[', ',', ']', ' '])
        .find(|p| p.starts_with("eden:bench@"))
        .unwrap_or_else(|| panic!("a bench defined: {line}"));
    let place = |w: &Seeded| {
        let Op::Place {
            name,
            parent,
            at,
            audience,
            ..
        } = wall(w, -22 * M, 30 * M)
        else {
            unreachable!()
        };
        Op::Place {
            name,
            kind: Name::new(pin).unwrap(),
            parent,
            at,
            audience,
            fields: BTreeMap::new(),
        }
    };
    let (url, tokens) = gateway(&sock_a, &[actor]).await;
    let mut in_a = sign_in(&url, &tokens[0]).await;
    let (placed, _) = send(
        &mut in_a,
        edit_intent(&a, actor, 3, still.version, place(&a)),
    )
    .await;
    assert_eq!(placed.kind, 1, "a bench stands in world a: {placed:?}");

    // The world whose operator did not run it: nothing of it changed, and it knows no bench.
    let (unknown, _) = send(&mut in_b, edit_intent(&b, actor, 1, 0, place(&b))).await;
    println!("world b: {unknown:?}");
    assert_eq!(
        (unknown.kind, unknown.reason.as_str()),
        (2, "edit.kind-unknown")
    );
    assert_eq!(touched(&b), own_b);
    let _ = std::fs::remove_dir_all(&d);
}
