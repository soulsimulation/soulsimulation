//! #9512: a world going back to an older build gets back the entries that build cannot read. `worldd entries back`, by
//! the build being left, asks the old build on a scratch copy, takes only the kinds it leaves out from
//! `entries.before` (else the old release's library) where the world's state fits them, tries the mix once and stages
//! it whole as `entries.back`; the rollback swaps it in. The old build here is this one behind a script that leaves
//! out, as a build from before a release does and in its words, every entry with a section it does not know (`from`).

use super::*;

type Files = BTreeMap<String, Vec<u8>>;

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

/// All of a world's folder that the put-back may touch.
fn touched(dir: &Path) -> [Option<Files>; 5] {
    [
        "entries",
        "entries.next",
        "entries.before",
        "entries.back",
        ".entries.back.new",
    ]
    .map(|n| files(dir, n))
}

/// An old build at `at`: this one, which says of every entry whose `from` section is a newer release's what a build
/// that does not read a section says at its start, and has no `entries unread`. With `serves` false its start never serves.
pub(super) fn old_build(at: &Path, serves: bool) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let exe = env!("CARGO_BIN_EXE_worldd").replace('\'', "'\\''");
    let serve = match serves {
        true => format!("exec '{exe}' \"$@\""),
        false => "exec sleep 20".to_owned(),
    };
    let text = format!(
        "#!/bin/sh\n\
         if [ \"$1\" = entries ]; then echo 'usage: worldd entries plan|stage|take' >&2; exit 2; fi\n\
         if [ \"$1\" = serve ]; then\n\
           for f in \"$3\"/entries/*.json; do\n\
             if grep -q 'a newer release' \"$f\"; then\n\
               k=$(grep -o '\"kind\": *\"[^\"]*\"' \"$f\" | head -1 | sed 's/.*: *\"//; s/\"$//')\n\
               echo \"worldd: entry $k is left out of the kinds acts read their fields from: entry-section-not-read: from\" >&2\n\
             fi\n\
           done\n\
         fi\n\
         {serve}\n"
    );
    std::fs::write(at, text).unwrap();
    std::fs::set_permissions(at, std::fs::Permissions::from_mode(0o755)).unwrap();
    at.to_owned()
}

/// The hashes of the old build and of the one that replaced it, as a deploy's record of the kept set names them.
pub(super) const OLD: &[u8] = b"the old build";
pub(super) const NEW: &[u8] = b"the build being left";

pub(super) fn back(dir: &Path, old: &Path, scratch: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_worldd"));
    c.args(["entries", "back", "--dir"])
        .arg(dir)
        .arg("--old")
        .arg(old)
        .arg("--scratch")
        .arg(scratch)
        .args(["--old-hash", &replica::encode::to_hex(OLD)])
        .env_remove("WORLDS_ROOT");
    c
}

pub(super) fn done(mut c: Command) -> (i32, String) {
    let out = c.output().expect("worldd entries back runs");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    println!("exit {:?}\n{said}", out.status.code());
    (out.status.code().unwrap_or(-1), said)
}

/// The file of `kind`'s entry in `dir`'s `entries`, by its name there.
fn file_of(dir: &Path, kind: &str) -> String {
    let all = files(dir, "entries").expect("entries");
    let want = format!("\"{kind}\"");
    let found = all.iter().find(|(_, bytes)| {
        let text = String::from_utf8_lossy(bytes);
        let first = text.find("\"kind\"").map(|at| &text[at..]);
        first.is_some_and(|t| t[6..].trim_start_matches([':', ' ']).starts_with(&want))
    });
    found
        .unwrap_or_else(|| panic!("no entry of {kind}"))
        .0
        .clone()
}

/// The world's entries as a release with a new section leaves them: `kinds`' entries each given the section, the
/// entries from before kept as `entries.before` when `kept`.
fn released(dir: &Path, kinds: &[&str], kept: bool) {
    released_with(dir, kinds, kept, "a newer release");
}

/// [`released`], the section holding `text`: the old build names only a newer release's.
fn released_with(dir: &Path, kinds: &[&str], kept: bool, text: &str) {
    let live = dir.join("entries");
    if kept {
        let before = dir.join("entries.before");
        let _ = std::fs::remove_dir_all(&before);
        std::fs::create_dir_all(&before).unwrap();
        for (name, bytes) in files(dir, "entries").unwrap() {
            std::fs::write(before.join(name), bytes).unwrap();
        }
        // As the deploy's swap records it: the old build served the set kept.
        supervisor::deploy::note_kept(dir, OLD, NEW).unwrap();
    }
    for kind in kinds {
        let at = live.join(file_of(dir, kind));
        let entry = std::fs::read_to_string(&at).unwrap();
        assert!(
            !entry.contains("\"from\""),
            "{kind} has the section already"
        );
        let newer = entry.replacen('{', &format!("{{\"from\": \"{text}\", "), 1);
        std::fs::write(&at, newer).unwrap();
    }
}

/// What the old build leaves out of the world at `dir`, asked as the rollback asks it.
fn asked(dir: &Path, old: &Path, scratch: &Path) -> Vec<String> {
    let within = Duration::from_secs(120);
    let left = supervisor::deploy::left_out(old, dir, scratch, None, within).expect("asked");
    let _ = std::fs::remove_dir_all(scratch);
    left.into_keys().collect()
}

#[test]
fn i9512_a_world_going_back_gets_the_entries_its_old_build_reads() {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let d = scratch("eb");
    let start = d.join("start");
    std::fs::create_dir_all(&start).unwrap();
    for f in ["body/humanoid.json", "seating/bench.json"] {
        let from = content.join(f);
        std::fs::copy(&from, start.join(from.file_name().unwrap())).unwrap();
    }
    let facts = testworld::generate(1, 0).expect("the test world").text;
    let world = |name: &str| {
        std::fs::create_dir_all(d.join(name)).unwrap();
        seed_entries(&d.join(name), &facts, 1, (-40, 30), Some(&start)).dir
    };
    let (old, never) = (
        old_build(&d.join("old"), true),
        old_build(&d.join("never"), false),
    );
    let room = d.join("r");
    let (bench, body) = ("eden:bench", "eden:humanoid");

    // A world moved to a release whose bench has a section the old build does not read, and back by the code alone, as
    // a rollback left it until now: the old build leaves the bench out.
    let a = world("a");
    let seeded = files(&a, "entries").unwrap();
    let bench_file = file_of(&a, bench);
    assert_eq!(
        asked(&a, &old, &room),
        Vec::<String>::new(),
        "before the release"
    );
    released(&a, &[bench], true);
    let moved = touched(&a);
    assert_eq!(asked(&a, &old, &room), [bench], "the release's entries");

    // The check that never comes back within its limit puts nothing back and changes nothing; so does one killed midway.
    let began = Instant::now();
    let mut c = back(&a, &never, &room);
    c.args(["--within-s", "2"]);
    let (code, said) = done(c);
    assert_eq!(code, 3, "{said}");
    assert!(
        said.contains("entries: w: not put back: entries.unasked: "),
        "{said}"
    );
    assert!(
        began.elapsed() < Duration::from_secs(60),
        "{:?}",
        began.elapsed()
    );
    assert_eq!(touched(&a), moved);
    {
        let mut child = back(&a, &never, &room)
            .stdout(Stdio::null())
            .spawn()
            .expect("worldd entries back runs");
        std::thread::sleep(Duration::from_millis(1500));
        child.kill().unwrap();
        child.wait().unwrap();
        assert_eq!(touched(&a), moved, "killed as it asked");
    }

    // The put-back: only the bench, from `entries.before`, which its record says the old build served (whatever build
    // is being left: one release later, or a second one that brought this world no entries); staged whole, the
    // world's own folders as they were.
    let (code, said) = done(back(&a, &old, &room));
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("entries: w: put back eden:bench "), "{said}");
    assert!(said.contains("(from entries.before)"), "{said}");
    assert!(
        said.contains("entries: w: 1 put back for the old build, 0 kept"),
        "{said}"
    );
    let now = touched(&a);
    assert_eq!(
        now[..3],
        moved[..3],
        "entries, entries.next and entries.before"
    );
    assert_eq!(
        now[3].as_ref(),
        Some(&seeded),
        "the mix: the entries the old build read"
    );
    assert!(now[4].is_none());
    // The rollback's swap, in one step; then the old build leaves nothing out.
    std::fs::remove_dir_all(a.join("entries.before")).unwrap();
    std::fs::rename(a.join("entries.back"), a.join("entries.before")).unwrap();
    supervisor::deploy::swap_entries(&a, false).unwrap();
    assert_eq!(files(&a, "entries").as_ref(), Some(&seeded));
    assert_eq!(
        files(&a, "entries.next"),
        moved[0],
        "the release's set kept"
    );
    assert_eq!(
        asked(&a, &old, &room),
        Vec::<String>::new(),
        "after the put-back"
    );
    let (code, said) = done(back(&a, &old, &room));
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains("the old build reads every entry: nothing to put back"),
        "{said}"
    );

    // A kind whose earlier entry the world's state may not fit is held by name and keeps the release's entry; the
    // other is put back beside it.
    let b = world("b");
    let body_file = file_of(&b, body);
    released(&b, &[bench, body], true);
    let earlier = b.join("entries.before").join(&body_file);
    let text = std::fs::read_to_string(&earlier).unwrap();
    let owned = text.replacen("\"family\"", "\"thing\"", 1);
    assert_ne!(owned, text, "another owner");
    std::fs::write(&earlier, owned).unwrap();
    supervisor::deploy::note_kept(&b, OLD, NEW).unwrap();
    let moved = touched(&b);
    let (code, said) = done(back(&b, &old, &room));
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("entries: w: put back eden:bench "), "{said}");
    assert!(
        said.contains("kept: entries.owner-changed: w: eden:humanoid: "),
        "{said}"
    );
    assert!(
        said.contains("entries: w: 1 put back for the old build, 1 kept"),
        "{said}"
    );
    let mix = files(&b, "entries.back").expect("the mix");
    let release = moved[0].as_ref().unwrap();
    assert_eq!(mix[&body_file], release[&body_file], "held: the release's");
    assert_eq!(mix[&bench_file], seeded[&bench_file], "put back");
    assert_eq!(touched(&b)[..3], moved[..3]);

    // A world born on the release has no `entries.before`: the old release's library gives the earlier entry, and
    // without one the kind is named with the number of its things, and nothing is staged.
    let c = world("c");
    released(&c, &[bench], false);
    let moved = touched(&c);
    let (code, said) = done(back(&c, &old, &room));
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains("kept: entries.no-earlier: w: eden:bench: "),
        "{said}"
    );
    assert!(said.contains("0 things of it are in the world"), "{said}");
    assert!(said.contains("entries: w: nothing put back"), "{said}");
    assert_eq!(touched(&c), moved);
    let mut with = back(&c, &old, &room);
    with.arg("--kinds").arg(&start);
    let (code, said) = done(with);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("entries: w: put back eden:bench "), "{said}");
    assert!(said.contains("(from the old release's library)"), "{said}");
    let mix = files(&c, "entries.back").expect("the mix");
    assert!(!String::from_utf8_lossy(&mix[&bench_file]).contains("\"from\""));
    assert_eq!(mix.len(), seeded.len());
    assert_eq!(touched(&c)[..3], moved[..3]);

    // A kind the old build names nothing of, whose earlier entry lacks a key the release's has: put back too.
    let e = world("e");
    released(&e, &[bench], true);
    released_with(&e, &[body], false, "quiet");
    assert!(e.join("entries.before").is_dir());
    assert_eq!(asked(&e, &old, &room), [bench], "the body is not named");
    let (code, said) = done(back(&e, &old, &room));
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("entries: w: put back eden:bench "), "{said}");
    assert!(
        said.contains("entries: w: put back eden:humanoid "),
        "{said}"
    );
    assert!(
        said.contains("the old build does not name it, and its earlier entry has no from)"),
        "{said}"
    );
    assert!(
        said.contains("entries: w: 2 put back for the old build, 0 kept"),
        "{said}"
    );
    assert_eq!(files(&e, "entries.back").as_ref(), Some(&seeded));

    // The old build's own release gave the entries the world has, and the build being left brought this world none:
    // `entries.before` is what the old build's deploy replaced, older than the old build. Nothing of it goes back,
    // with the old release's library (its entries are the world's) or without.
    let f = world("f");
    released_with(&f, &[body], true, "quiet");
    supervisor::deploy::note_kept(&f, b"the build before the old one", OLD).unwrap();
    let given = d.join("given");
    std::fs::create_dir_all(&given).unwrap();
    for (name, bytes) in files(&f, "entries").unwrap() {
        std::fs::write(given.join(name), bytes).unwrap();
    }
    let moved = touched(&f);
    for kinds in [None, Some(&given)] {
        let mut c = back(&f, &old, &room);
        if let Some(k) = kinds {
            c.arg("--kinds").arg(k);
        }
        let (code, said) = done(c);
        assert_eq!(code, 0, "{said}");
        assert!(
            said.contains("the old build reads every entry: nothing to put back"),
            "{said}"
        );
        assert_eq!(touched(&f), moved);
    }

    // A set kept with no record (by a deploy from before the record): not known to be what the old build served, so
    // the old release's library is asked, and without it the kind is named and stays.
    let g = world("g");
    released(&g, &[bench], true);
    std::fs::remove_file(g.join("entries.before.served")).unwrap();
    let moved = touched(&g);
    let (code, said) = done(back(&g, &old, &room));
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains("kept: entries.no-earlier: w: eden:bench: "),
        "{said}"
    );
    assert!(
        said.contains("the set kept from before has no record of it"),
        "{said}"
    );
    assert_eq!(touched(&g), moved);
    let mut with = back(&g, &old, &room);
    with.arg("--kinds").arg(&start);
    let (code, said) = done(with);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("entries: w: put back eden:bench "), "{said}");
    assert!(said.contains("(from the old release's library)"), "{said}");

    // This build answers by its command, with no start: it reads the section, and names what it does not.
    let out = Command::new(env!("CARGO_BIN_EXE_worldd"))
        .args(["entries", "unread", "--dir"])
        .arg(&c)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        out.status.success() && said.contains("entries-unread "),
        "{said}"
    );
    assert!(!said.contains("unread eden:bench"), "{said}");
    let _ = std::fs::remove_dir_all(&d);
}

/// A kind the old build reads as it is keeps the release's entry while the world uses what only that entry has: here a
/// form that takes a tile off a mosaic board, which the earlier entry lacks. With no tile on a board it goes back.
#[tokio::test(flavor = "multi_thread")]
async fn i9512_a_thing_only_the_release_can_take_out_keeps_its_entry() {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let d = scratch("eu");
    let start = d.join("start");
    std::fs::create_dir_all(&start).unwrap();
    for f in ["art/mosaic_board.json", "art/mosaic_tile.json"] {
        let from = content.join(f);
        std::fs::copy(&from, start.join(from.file_name().unwrap())).unwrap();
    }
    let facts = testworld::generate(1, 0).expect("the test world").text;
    let w = seed_entries(&d, &facts, 1, (-40, 30), Some(&start));
    let (old, room) = (old_build(&d.join("old"), true), d.join("r"));
    // The set from before the release: the same board, with no way to take a tile off.
    released(&w.dir, &[], true);
    let before = w
        .dir
        .join("entries.before")
        .join(file_of(&w.dir, "eden:mosaic_board"));
    let json::Value::Obj(mut entry) =
        json::parse(&std::fs::read_to_string(&before).unwrap()).unwrap()
    else {
        panic!("an entry")
    };
    entry.retain(|(k, _)| k != "howtos");
    let forms = entry.iter_mut().find(|(k, _)| k == "forms");
    let Some((_, json::Value::Obj(forms))) = forms else {
        panic!("forms")
    };
    forms.retain(|(k, _)| k != "take_off");
    std::fs::write(&before, json::Value::Obj(entry).to_json()).unwrap();
    supervisor::deploy::note_kept(&w.dir, OLD, NEW).unwrap();

    let (code, said) = done(back(&w.dir, &old, &room));
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains("entries: w: put back eden:mosaic_board "),
        "no board, no tile: {said}"
    );
    std::fs::remove_dir_all(w.dir.join("entries.back")).unwrap();

    let bucket = d.join("bucket");
    let (c, creator) = creator(0xd1);
    record(&bucket, &w, c);
    let socket = d.join("s");
    let s = serve(&w, &socket, &bucket);
    s.line("listening ", 60);
    let (_, rules) = served_copy(&w);
    let pinned = |plain: &str| {
        let full = |k: &&String| replica::world_model::plain(k) == plain;
        rules.kinds.keys().find(full).expect("pinned").clone()
    };
    let (board, tile) = (pinned("eden:mosaic_board"), pinned("eden:mosaic_tile"));
    let cell = *rules.kinds[&board].slots.keys().next().expect("its slot");
    let place = |kind: &str, parent: Id, slot: Option<u64>| Op::Place {
        name: 1,
        kind: Name::new(kind).unwrap(),
        parent: Ref::Node(parent),
        at: Spot {
            slot,
            position: slot.map_or(Vec3::new(-30 * M, 0, 30 * M), |_| Vec3::ZERO),
            orientation: Quat::IDENTITY,
            support: slot.map_or(
                Support::Surface {
                    surface: parent,
                    height: 0,
                },
                |_| Support::Slot,
            ),
        },
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let (url, tokens) = gateway(&socket, &[creator]).await;
    let mut ws = sign_in(&url, &tokens[0]).await;
    let op = place(&board, w.ground, None);
    let (got, _) = send(&mut ws, edit_intent(&w, creator, 1, 0, op)).await;
    assert_eq!(got.kind, 1, "a board on the ground: {got:?}");
    let op = place(&tile, got.names[&1], Some(cell));
    let (got, _) = send(&mut ws, edit_intent(&w, creator, 2, got.version, op)).await;
    assert_eq!(got.kind, 1, "a tile on it: {got:?}");
    drop(ws);
    drop(s);

    let release = files(&w.dir, "entries");
    let (code, said) = done(back(&w.dir, &old, &room));
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains("kept: entries.slot-unopened: w: eden:mosaic_board: "),
        "{said}"
    );
    assert!(said.contains("things are in it: 1"), "{said}");
    assert!(
        said.contains("entries: w: nothing put back: 1 kinds"),
        "{said}"
    );
    assert_eq!(files(&w.dir, "entries"), release);
    assert!(!w.dir.join("entries.back").exists());

    // The same use, of an entry the old build does not read: it goes back, since nothing of the kind could be used
    // otherwise, and the use is said.
    released(&w.dir, &["eden:mosaic_board"], false);
    let (code, said) = done(back(&w.dir, &old, &room));
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains("entries: w: put back eden:mosaic_board "),
        "{said}"
    );
    assert!(
        said.contains(
            "unserved: entries.slot-unopened: w: eden:mosaic_board: put back all the same: "
        ),
        "{said}"
    );
    let _ = std::fs::remove_dir_all(&d);
}
