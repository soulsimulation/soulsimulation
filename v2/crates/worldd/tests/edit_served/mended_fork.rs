//! #10234: a release mends an entry of a world made from a template (`worldd fork`), whose `boot` and header name for ever
//! what it was made with. The kind keeps its hash, so the world takes the entry and uses it; what stood stands, and the
//! past is what it was.

use super::*;

/// A made-up rack with one place: how high it is, the room it has, and what the rack is called.
fn rack(high: i64, room: i64, name: &str) -> String {
    format!(
        r#"{{ "format": "souls-entry/1", "kind": "eden:trial_rack", "owner": "thing", "text": {{ "name": "{name}" }},
  "slots": {{ "low": {{ "admits": "thing", "most": 2, "at_mm": [-300, {high}, 200], "fits_mm": [{room}, 400, 400],
    "stand": "front" }} }},
  "points": {{ "front": {{ "role": "stand", "at_mm": [0, 0, 700], "yaw_mdeg": 180000 }} }},
  "geometry": {{ "bounds_mm": [1000, 900, 600] }} }}"#
    )
}

/// The number of the state field [`counted`] gives a rack.
const TURN: u64 = 62;

/// `rack` with a state field more, as a release that gives a game its turns adds one.
fn counted(rack: &str) -> String {
    let field = format!(
        r#""state": {{ "turn": {{ "n": {TURN}, "type": "int", "unit": "count", "default": 0, "min": 0, "max": 9,
    "audience": {{ "rule": "everyone" }} }} }},
  "points":"#
    );
    rack.replacen("\"points\":", &field, 1)
}

/// A build from before a release could change an entry of a world made from a template, at `at`: it has no `entries
/// unread`, and a copy of a world to be tried it finds without the list, which it does not know.
pub(super) fn before_the_list(at: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt as _;
    let exe = env!("CARGO_BIN_EXE_worldd").replace('\'', "'\\''");
    let text = format!(
        "#!/bin/sh\n\
         if [ \"$1\" = entries ]; then echo usage >&2; exit 2; fi\n\
         if [ \"$1\" = serve ] && [ -n \"$WORLDD_REHEARSAL\" ]; then rm -rf \"$3/entries.made\"; fi\n\
         exec '{exe}' \"$@\"\n"
    );
    std::fs::write(at, text).unwrap();
    std::fs::set_permissions(at, std::fs::Permissions::from_mode(0o755)).unwrap();
    at.to_owned()
}

/// The set a rollback has ready takes the place of the world's entries, as the rollback puts it there.
pub(super) fn goes_back(dir: &Path) {
    let _ = std::fs::remove_dir_all(dir.join("entries.before"));
    std::fs::rename(dir.join("entries.back"), dir.join("entries.before")).unwrap();
    supervisor::deploy::swap_entries(dir, false).unwrap();
}

/// The world [`made_from_empty`] made at `dir`, as the served tests know one.
fn world_of(dir: &Path, ground: Id) -> Seeded {
    let header =
        replica::effects::Header::read(&std::fs::read(dir.join("header")).unwrap()).unwrap();
    Seeded {
        dir: dir.to_owned(),
        souls: Vec::new(),
        root: Id::new(Scope([0xcd; 16]), 0).unwrap(),
        zone: header.zone,
        ground,
        wall: header.kinds[0].clone(),
    }
}

/// A made-up thing, `side` mm each way.
fn cube(kind: &str, side: i64) -> String {
    format!(
        r#"{{ "format": "souls-entry/1", "kind": "eden:trial_{kind}", "owner": "thing", "motion": {{ "how": "one_hand" }},
  "geometry": {{ "bounds_mm": [{side}, {side}, {side}] }} }}"#
    )
}

/// The folder `at` with the body's entry and `more`, each `(file, text)`.
fn library(at: &Path, more: &[(&str, String)]) -> PathBuf {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    std::fs::create_dir_all(at).unwrap();
    std::fs::copy(content.join("body/humanoid.json"), at.join("humanoid.json")).unwrap();
    for (file, text) in more {
        std::fs::write(at.join(file), text).unwrap();
    }
    at.to_owned()
}

/// Every file under `at`, by its path there.
pub(super) fn files(at: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut folders = vec![at.to_owned()];
    while let Some(f) = folders.pop() {
        for e in std::fs::read_dir(&f).into_iter().flatten().flatten() {
            if e.path().is_dir() {
                folders.push(e.path());
            } else {
                let name = e.path().strip_prefix(at).unwrap().display().to_string();
                out.insert(name, std::fs::read(e.path()).unwrap());
            }
        }
    }
    out
}

/// The hash of the state after the first `end` records of the log in `dir`, from its newest checkpoint before that.
fn state_after(dir: &Path, checkpoints: &Path, end: usize) -> String {
    let header =
        replica::effects::Header::read(&std::fs::read(dir.join("header")).unwrap()).unwrap();
    let r = sim::checkpoint::restore(checkpoints)
        .unwrap()
        .expect("a checkpoint");
    let from = r.root.record;
    let mut copy = replica::apply::Replica::restored(header, r.tree, r.root.version.sequence);
    let found = sim::log::recover(&std::fs::read(dir.join("log")).unwrap()).unwrap();
    let count = end - usize::try_from(from).unwrap();
    for bytes in &found.after(from)[..count] {
        if !sim::recorder::is_input(bytes) {
            copy.apply(&replica::effects::Part::read(bytes).unwrap())
                .expect("the log applies");
        }
    }
    let hash = replica::hash::state_hash(copy.tree()).unwrap();
    replica::encode::to_hex(&hash.to_bytes())
}

/// The public state at world time `at`, read from the world's kept history in the store alone, as a page that looks back
/// reads it; else why the history has no such moment.
fn looked_back(bucket: &Path, dir: &Path, at: i64) -> Result<replica::effects::State, String> {
    let folder = |at: PathBuf| directoryd::directory::folder::Folder::new(at);
    let header =
        replica::effects::Header::read(&std::fs::read(dir.join("header")).unwrap()).unwrap();
    let keys = folder(bucket.to_owned()).list("h/").unwrap();
    let key = keys.iter().find(|k| k.contains("/bundles/"));
    let key = key.ok_or_else(|| format!("no history kept: {keys:?}"))?;
    // A fork's index names its bundles within the world's own part of the store.
    let own = folder(bucket.join(&key[..key.find("/bundles/").unwrap()]));
    let seeked = archive::seek(&own, "", &header, at);
    Ok(seeked
        .map_err(|e| format!("{}: {}", e.name, e.detail))?
        .state)
}

/// The first of the log's moments at which the kept history shows `thing`, and the moments before it that it has.
fn first_shown(bucket: &Path, dir: &Path, thing: Id) -> (Vec<i64>, i64) {
    let mut before = Vec::new();
    for at in times(dir) {
        match looked_back(bucket, dir, at) {
            Ok(s) if s.nodes.contains_key(&thing) => {
                before.retain(|t| *t < at);
                before.dedup();
                return (before, at);
            }
            Ok(s) => {
                println!("at {at} µs: {} things, not yet it", s.nodes.len());
                before.push(at);
            }
            Err(why) => println!("at {at} µs: {why}"),
        }
    }
    panic!("the history never shows {thing:?}");
}

/// The world told to stop, as its unit tells it: its history is written up to there.
fn stops(mut s: Served) {
    let pid = s.child.id().to_string();
    let told = Command::new("kill").args(["-TERM", &pid]).status();
    assert!(told.unwrap().success());
    s.child.wait().unwrap();
}

/// The world times of the log's changes, in order.
fn times(dir: &Path) -> Vec<i64> {
    let found = sim::log::recover(&std::fs::read(dir.join("log")).unwrap()).unwrap();
    let parts = found
        .records
        .iter()
        .filter(|r| !sim::recorder::is_input(r))
        .map(|r| replica::effects::Part::read(r).unwrap());
    parts
        .filter_map(|p| p.effects.iter().map(|e| e.envelope.at).max())
        .collect()
}

#[test]
fn a_world_made_from_a_template_gets_the_releases_mended_entry() {
    let d = scratch("fk10234");
    // The release before: a rack with a place 300 mm wide, a crate, a cup, a stool, a stand of one place and a box that
    // everyone sees into.
    let stand = rack(700, 400, "stand").replace("eden:trial_rack", "eden:trial_stand");
    let two = stand.replace(
        "\"stand\": \"front\" } }",
        "\"stand\": \"front\" }, \"high\": { \"admits\": \"thing\", \"most\": 1, \"at_mm\": [300, 700, 200] } }",
    );
    assert_ne!(two, stand);
    let open = rack(700, 400, "box").replace("eden:trial_rack", "eden:trial_box");
    let shut = r#""closed": { "audience": { "rule": "creator" }, "fields": [] }, "points":"#;
    let closed = open.replacen("\"points\":", shut, 1);
    assert_ne!(closed, open);
    let old = library(
        &d.join("old"),
        &[
            ("rack.json", rack(700, 300, "rack")),
            ("crate.json", cube("crate", 350)),
            ("cup.json", cube("cup", 80)),
            ("stool.json", cube("stool", 450)),
            ("stand.json", stand),
            ("box.json", open),
        ],
    );
    // The release: the rack's place is 50 mm higher and 400 mm wide, and the rack has a turn and says another name; the
    // stand has a place more; the stool is wider; only the world's creator sees into the box.
    let release = library(
        &d.join("release"),
        &[
            ("rack.json", counted(&rack(750, 400, "wide rack"))),
            ("crate.json", cube("crate", 350)),
            ("cup.json", cube("cup", 80)),
            ("stool.json", cube("stool", 500)),
            ("stand.json", two),
            ("box.json", closed),
        ],
    );
    let (dir, ground) = made_from_empty(&d, &old);
    let header = |dir: &Path| {
        replica::effects::Header::read(&std::fs::read(dir.join("header")).unwrap()).unwrap()
    };
    let head = header(&dir);
    let pin = |plain: &str| {
        let is = |k: &&Name| replica::world_model::plain(k.as_str()) == plain;
        head.kinds.iter().find(is).expect("pinned").clone()
    };
    let (rack_pin, crate_pin, cup_pin, box_pin) = (
        pin("eden:trial_rack"),
        pin("eden:trial_crate"),
        pin("eden:trial_cup"),
        pin("eden:trial_box"),
    );
    let w = world_of(&dir, ground);
    let (c, by) = creator(0xab);
    let bucket = d.join("store");
    record(&bucket, &w, c);
    let store = format!("folder:{}", bucket.display());
    let starts = |w: &Seeded, socket: &str| {
        let args = ["--checkpoint-every", "1"];
        let s = serve_args(w, &d.join(socket), Some(&store), &args, &[]);
        s.line("listening ", 300);
        s
    };
    let mut sequence = 0;
    let mut place = |world: &mut UnixStream, kind: &Name, at: Result<i64, Id>| {
        let mut planned = 0;
        loop {
            sequence += 1;
            let (parent, slot, x, support) = match at {
                Ok(x) => {
                    let surface = Support::Surface {
                        surface: ground,
                        height: 0,
                    };
                    (ground, None, x, surface)
                }
                Err(rack) => (rack, Some(1), 0, Support::Slot),
            };
            let op = Op::Place {
                name: 1,
                kind: kind.clone(),
                parent: Ref::Node(parent),
                at: Spot {
                    slot,
                    position: Vec3::new(x * M, 0, x * M),
                    orientation: Quat::IDENTITY,
                    support,
                },
                audience: Audience::Everyone,
                fields: match at {
                    Ok(20) => BTreeMap::from([(TURN, int(7))]),
                    _ => BTreeMap::new(),
                },
            };
            let bytes = edit_intent(&w, by, sequence, planned, op);
            world
                .write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
                .unwrap();
            world.write_all(&bytes).unwrap();
            let got = socket_answer(world);
            planned = planned.max(got.version);
            if got.reason != "edit.stale" {
                println!("place {}: {got:?}", kind.as_str());
                return got;
            }
        }
    };

    // Lived in on the release before: a rack, a box with a cup in it, a cup in the rack.
    let s = starts(&w, "s1");
    let mut world = connect_socket(&d.join("s1"));
    let rack_id = place(&mut world, &rack_pin, Ok(5)).names[&1];
    let box_id = place(&mut world, &box_pin, Ok(12)).names[&1];
    let inside = place(&mut world, &cup_pin, Err(box_id)).names[&1];
    let cup = place(&mut world, &cup_pin, Err(rack_id));
    assert_eq!(cup.kind, 1, "{cup:?}");
    let cup = cup.names[&1];
    checkpoint_holds(&dir, &[rack_id, cup]);
    archives(&dir);
    drop(world);
    stops(s);
    let (moments, cup_came) = first_shown(&bucket, &dir, cup);
    let past = log_records(&w);
    let kept = d.join("before");
    let cp = |from: &Path, to: &Path| {
        let done = Command::new("cp").arg("-R").arg(from).arg(to).status();
        assert!(done.unwrap().success());
    };
    cp(&dir, &kept);
    let shows = |at: i64| looked_back(&bucket, &dir, at).expect("a moment");
    let was_shown: Vec<_> = moments.iter().map(|t| shows(*t)).collect();
    let cup_was = shows(cup_came).nodes[&cup].clone();
    assert!(shows(cup_came).nodes.contains_key(&inside), "in the box");
    let was_state = state_after(&dir, &kept.join("checkpoints"), past.len());
    assert!(was_shown.last().unwrap().nodes.contains_key(&rack_id));

    // A copy whose creator changed its stool: the release's stool is not laid over it, and the rest goes.
    let own = d.join("own");
    cp(&dir, &own);
    let stool = own.join("entries/eden.trial_stool.json");
    std::fs::write(&stool, cube("stool", 460)).unwrap();
    let (code, said) = entries_cmd("stage", &own, &release);
    println!("the creator's stool:\n{said}");
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains(
            "kept: entries.changed-here: own: eden:trial_stool: eden.trial_stool.json is neither"
        ),
        "{said}"
    );
    assert!(
        said.contains("entries: own: change eden:trial_rack "),
        "{said}"
    );
    let staged = files(&own.join("entries.next"));
    assert_eq!(
        staged["eden.trial_stool.json"],
        cube("stool", 460).as_bytes()
    );

    // The release's move, as a person sees it before: what changes, and what is kept and why.
    let seeded = files(&dir.join("entries"));
    let (code, said) = entries_cmd("plan", &dir, &release);
    println!("plan:\n{said}");
    assert_eq!(code, 0, "{said}");
    for line in [
        "change eden:trial_rack ",
        "change eden:trial_stool ",
        "change eden:trial_box ",
        "who is told what is in eden:trial_box, of the past as well: was everyone, now {",
    ] {
        assert!(said.contains(&format!("entries: w: {line}")), "{said}");
    }
    assert!(
        said.contains("kept: entries.pin-changed: w: eden:trial_stand: ")
            && said.contains("3 would change, 0 would be added"),
        "{said}"
    );
    assert!(!dir.join("entries.made").exists(), "a plan writes nothing");
    // Killed between its stage and its swap: a start is on the entries it had, and nothing is put back.
    let (code, said) = entries_cmd("stage", &dir, &release);
    assert_eq!(code, 0, "{said}");
    let made = files(&dir.join("entries.made"));
    assert_eq!(made["eden.trial_rack.json"], seeded["eden.trial_rack.json"]);
    assert_eq!(
        made.len(),
        4,
        "three entries and the list: {:?}",
        made.keys()
    );
    drop(starts(&w, "s2"));
    assert_eq!(files(&dir.join("entries")), seeded);
    assert!(!dir.join("entries.damaged").exists());

    // Swapped in: the world starts on it, and goes on. What stood stands as it stood.
    let stood = fork_node(&dir, cup);
    supervisor::deploy::swap_entries(&dir, true).unwrap();
    let s = starts(&w, "s3");
    let mut world = connect_socket(&d.join("s3"));
    let got = place(&mut world, &crate_pin, Err(rack_id));
    assert_eq!(got.kind, 1, "{got:?}");
    let crate_id = got.names[&1];
    // A rack that has a value of the release's own field.
    let turned = place(&mut world, &rack_pin, Ok(20)).names[&1];
    checkpoint_holds(&dir, &[rack_id, cup, crate_id, turned]);
    drop(world);
    stops(s);
    let had = fork_node(&dir, turned);
    let (_, crate_came) = first_shown(&bucket, &dir, crate_id);
    for f in ["boot", "header"] {
        let now = std::fs::read(dir.join(f)).unwrap();
        assert_eq!(now, std::fs::read(kept.join(f)).unwrap(), "{f}");
    }
    assert_eq!(fork_node(&dir, rack_id).0, rack_pin.as_str());
    assert_eq!(fork_node(&dir, cup), stood, "the cup that stood in it");
    assert!(
        !dir.join("entries.damaged").exists(),
        "nothing was put back"
    );

    // The past: its records are the same bytes; from the checkpoint before the mend they give the same state; and the
    // kept history shows each moment of it as it did, but for what was in the box. Each start makes that history again from
    // the records and tells it by the entries the world has, and by these only the creator sees into it, then as well.
    let now = log_records(&w);
    assert!(now.len() > past.len() && now.starts_with(&past));
    let is_state = state_after(&dir, &kept.join("checkpoints"), past.len());
    assert_eq!(is_state, was_state);
    println!("{} moments looked back at", moments.len());
    let as_it_was_but_the_box = |when: &str| {
        for (t, was) in moments.iter().zip(&was_shown) {
            let (mut was, now) = (was.clone(), shows(*t));
            // `next` counts what was told: what went into the box is not.
            if was.nodes.remove(&inside).is_some() {
                assert!(now.next < was.next, "the world at {t} µs, {when}");
                was.next = now.next;
            }
            assert_eq!(was, now, "the world at {t} µs, {when}");
        }
    };
    as_it_was_but_the_box("after the mend");
    assert!(was_shown.last().unwrap().nodes.contains_key(&inside));
    assert_eq!(shows(cup_came).nodes[&cup], cup_was);
    // One history, on through the mend.
    let now = shows(crate_came);
    assert!(crate_came > cup_came && now.nodes.contains_key(&cup));
    assert!(!now.nodes.contains_key(&inside), "in the closed box");

    // The same release again has nothing to give; the next one mends its own mend, and the first entry stays kept.
    let (_, said) = entries_cmd("stage", &dir, &release);
    assert!(said.contains("(nothing to stage)"), "{said}");
    let again = counted(&rack(750, 400, "rack again"));
    std::fs::write(release.join("rack.json"), again).unwrap();
    let (code, said) = entries_cmd("stage", &dir, &release);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("1 changed and 0 added staged"), "{said}");
    supervisor::deploy::swap_entries(&dir, true).unwrap();
    assert_eq!(
        files(&dir.join("entries.made"))["eden.trial_rack.json"],
        seeded["eden.trial_rack.json"]
    );

    // Back to a build that starts with a release's entries, as this one does: they stay.
    let mended = files(&dir.join("entries"));
    let room = d.join("room");
    let this = Path::new(env!("CARGO_BIN_EXE_worldd"));
    let (code, said) = entries_back::done(entries_back::back(&dir, this, &room));
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains("the old build starts with the entries a release put there: they stay")
            && said.contains("nothing to put back"),
        "{said}"
    );
    assert_eq!(files(&dir.join("entries")), mended);
    assert!(!dir.join("entries.back").exists());

    // Back to one from before: it has no such question and does not start on the release's entries, which is seen as it
    // ends and not waited for. It gets the entries the world was made with, and what the world uses of the release's is
    // said; the crate stays in the place that is too small for it again, and the world starts.
    let old = before_the_list(&d.join("old-build"));
    // Where that set cannot be had ready, that build is not gone back to, and nothing is staged: no copy is left of an
    // entry the world was made with, or the set cannot be written. A build that starts with the release's does not need it.
    let (first, room_for) = (
        dir.join("entries.made/eden.trial_box.json"),
        dir.join(".entries.back.new"),
    );
    std::fs::rename(&first, d.join("first")).unwrap();
    for why in [
        "no copy is left of the entry eden:trial_box",
        "entries.back.new",
    ] {
        let (code, said) = entries_back::done(entries_back::back(&dir, &old, &room));
        assert_eq!(code, supervisor::deploy::ENTRIES_NOT_READY, "{said}");
        let refused = said.lines().find(|l| l.starts_with("refused: "));
        assert!(
            refused.is_some_and(|l| l.contains("entries.made-not-ready: w: ") && l.contains(why)),
            "{why}: {said}"
        );
        assert!(!dir.join("entries.back").exists());
        assert_eq!(files(&dir.join("entries")), mended);
        let (code, said) = entries_back::done(entries_back::back(&dir, this, &room));
        assert_eq!(code, 0, "{said}");
        if !first.exists() {
            std::fs::rename(d.join("first"), &first).unwrap();
            std::fs::write(&room_for, "no folder").unwrap();
        }
    }
    std::fs::remove_file(&room_for).unwrap();
    // Nor where the list of what a release changed does not read.
    let list = dir.join("entries.made/changes");
    std::fs::rename(&list, d.join("list")).unwrap();
    std::fs::create_dir(&list).unwrap();
    let (code, said) = entries_back::done(entries_back::back(&dir, &old, &room));
    assert_eq!(code, supervisor::deploy::ENTRIES_NOT_READY, "{said}");
    let refused = "refused: entries.made-not-ready: w: ";
    assert!(said.contains(refused), "{said}");
    assert!(!dir.join("entries.back").exists());
    std::fs::remove_dir(&list).unwrap();
    std::fs::rename(d.join("list"), &list).unwrap();
    let began = Instant::now();
    let (code, said) = entries_back::done(entries_back::back(&dir, &old, &room));
    let took = began.elapsed();
    println!("the way back took {} ms", took.as_millis());
    assert_eq!(code, 0, "{said}");
    assert!(
        took < Duration::from_secs(150),
        "{took:?}: not to its limit"
    );
    for kind in ["eden:trial_rack", "eden:trial_stool", "eden:trial_box"] {
        assert!(
            said.contains(&format!("entries: w: put back {kind} ")),
            "{said}"
        );
    }
    for line in [
        "(from what the world was made with)",
        "unserved: entries.state-removed: w: eden:trial_rack: put back all the same: state field turn is gone",
        "entries: w: who is told what is in eden:trial_box, of the past as well: was {",
        "entries: w: 3 put back for the old build, 0 kept",
    ] {
        assert!(said.contains(line), "{line}: {said}");
    }
    assert_eq!(files(&dir.join("entries.back")), seeded);
    goes_back(&dir);
    // As a build that knows no list finds it.
    let list = dir.join("entries.made");
    std::fs::rename(&list, d.join("list")).unwrap();
    worldd::boot::fork_fits(&dir).expect("what the world was made with");
    let last = *moments.last().unwrap();
    // The world is served until its kept history was made again: what is in the box is told there, or is not.
    let told_again = |s: Served, tells: bool| {
        let end = Instant::now() + Duration::from_secs(60);
        let told = || looked_back(&bucket, &dir, last).map(|s| s.nodes.contains_key(&inside));
        while told() != Ok(tells) {
            assert!(Instant::now() < end, "not told again: {:?}", told());
            std::thread::sleep(Duration::from_millis(100));
        }
        stops(s);
    };
    told_again(starts(&w, "s4"), true);
    assert_eq!(fork_node(&dir, crate_id).0, crate_pin.as_str());
    for (t, was) in moments.iter().zip(&was_shown) {
        assert_eq!(*was, shows(*t), "the world at {t} µs, by its first entries");
    }
    std::fs::rename(d.join("list"), &list).unwrap();

    // The next release mends them again: the value the one rack has is of the field the release gave it.
    let (code, said) = entries_cmd("stage", &dir, &release);
    println!("the next release:\n{said}");
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("3 changed and 0 added staged"), "{said}");
    assert!(!said.contains("entries.state-"), "{said}");
    supervisor::deploy::swap_entries(&dir, true).unwrap();
    told_again(starts(&w, "s5"), false);
    assert_eq!(files(&dir.join("entries")), mended);
    assert_eq!(fork_node(&dir, turned), had);
    as_it_was_but_the_box("in the end");

    // The box's file is damaged later. It comes back as the release put it there, from the copy the way back kept.
    let file = "eden.trial_box.json";
    let harm = || std::fs::write(dir.join("entries").join(file), "{ \"cut").unwrap();
    harm();
    drop(starts(&w, "s6"));
    assert_eq!(files(&dir.join("entries")), mended);
    // With no copy of that text it comes back as the world was made with it, and keeps the rule that stood: at that start
    // and at the next, which finds nothing to put back.
    std::fs::remove_file(dir.join("entries.made/left").join(file)).unwrap();
    harm();
    for (socket, x) in [("s7", 8), ("s8", 15)] {
        let s = starts(&w, socket);
        let mut world = connect_socket(&d.join(socket));
        let more = place(&mut world, &cup_pin, Ok(x)).names[&1];
        checkpoint_holds(&dir, &[more]);
        drop(world);
        stops(s);
        assert_eq!(files(&dir.join("entries"))[file], seeded[file]);
        let (_, came) = first_shown(&bucket, &dir, more);
        assert!(!shows(came).nodes.contains_key(&inside), "{socket}");
        as_it_was_but_the_box(socket);
    }
    // The next release gives it its text again.
    let (code, said) = entries_cmd("stage", &dir, &release);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("1 changed and 0 added staged"), "{said}");
    let _ = std::fs::remove_dir_all(&d);
}

/// A world made after the release, from a template of its own entries, goes back to the build before: none of them is
/// one a release changed, and the older library's would be refused by its start, so its entries stay, and it is said.
#[test]
fn a_world_made_after_the_release_keeps_its_own_entries_on_the_way_back() {
    let d = scratch("fk10234-after");
    let before = rack(700, 300, "rack");
    let newer = before.replacen('{', "{ \"from\": \"a newer release\",", 1);
    let old = library(&d.join("old"), &[("rack.json", before)]);
    let release = library(&d.join("release"), &[("rack.json", newer)]);
    let (dir, ground) = made_from_empty(&d, &release);
    let w = world_of(&dir, ground);
    let s = serve_with(&w, &d.join("s1"), None);
    s.line("listening ", 300);
    stops(s);
    let was = files(&dir);
    // It leaves out what has a section it does not know, and starts.
    let build = entries_back::old_build(&d.join("old-build"), true);
    let mut back = entries_back::back(&dir, &build, &d.join("room"));
    back.arg("--kinds").arg(&old);
    let (code, said) = entries_back::done(back);
    assert_eq!(code, 0, "{said}");
    assert!(
        said.contains("kept: entries.no-earlier: w: eden:trial_rack: the old build leaves it out")
            && said.contains("that a start of this world would take"),
        "{said}"
    );
    assert_eq!(files(&dir), was, "nothing is staged, nothing changed");
    worldd::boot::fork_fits(&dir).expect("as made");
    let _ = std::fs::remove_dir_all(&d);
}

/// The world at `dir` as one made from a template with the entries it has: its `boot` names each by its hash.
pub(super) fn as_made_from_a_template(dir: &Path) {
    let meta = std::fs::read_to_string(dir.join("world.json")).unwrap();
    let (fields, _) = meta.rsplit_once('}').unwrap();
    let meta = format!("{fields}, \"fork\": true}}");
    std::fs::write(dir.join("world.json"), meta).unwrap();
    let header =
        replica::effects::Header::read(&std::fs::read(dir.join("header")).unwrap()).unwrap();
    let names: Vec<String> = files(&dir.join("entries")).into_keys().collect();
    let boot = worldd::boot::boot_of(dir, &header.kinds, &names).unwrap();
    std::fs::write(dir.join("boot"), boot).unwrap();
    worldd::boot::fork_fits(dir).expect("as made");
}

/// The world uses the mended entry: a Soul with a crate is refused a place it is too high for, by the entry the world was
/// made with, and puts it there once the release's, whose place is higher, is the world's.
#[tokio::test(flavor = "multi_thread")]
async fn a_soul_puts_into_the_mended_place_what_had_no_room_there() {
    let rack = room_in_a_place::rack();
    let crate_ = room_in_a_place::thing("crate", [350, 350, 350]);
    let kinds = [("rack", rack.as_str()), ("crate", crate_.as_str())];
    let mut r = named_things::room_of(
        "fk10234-soul",
        &kinds,
        &[
            ("rack", "test:rack", named_things::At::Ground(-30, 27)),
            ("crate", "test:crate", named_things::At::Ground(-30, 31)),
        ],
    )
    .await;
    // Beside the crate first: from where it is made it walks 10 m, most of what an act may take.
    r.walk(0, -30, 30);
    r.again(as_made_from_a_template);
    r.done(0, "test:take", "crate", &[]);
    let no = "child-not-admitted";
    r.refused(
        "test:put_low",
        "rack",
        &[],
        no,
        "room for 400 wide, 300 high and 200 deep",
    );
    let mended = rack.replacen("[400, 300, 200]", "[400, 400, 400]", 1);
    assert_ne!(mended, rack);
    r.again(|dir| {
        let release = dir.with_file_name("release");
        std::fs::create_dir_all(&release).unwrap();
        std::fs::write(release.join("rack.json"), &mended).unwrap();
        let (code, said) = entries_cmd("stage", dir, &release);
        println!("{said}");
        assert_eq!(code, 0, "{said}");
        assert!(said.contains("1 changed and 0 added staged"), "{said}");
        supervisor::deploy::swap_entries(dir, true).unwrap();
    });
    r.holds(0, "crate");
    r.done(0, "test:put_low", "rack", &[]);
    let places = r.places();
    let at = (places["crate"].0, places["crate"].1);
    assert_eq!(at, (Some(r.made["rack"]), Some(1)));
}

/// The way back to a real older build from a world where the release's entries were used: the older build makes the world
/// and serves it, its things a chest and a petanque piste as its own release has them. The release mends what of them it
/// may, one Soul opens the chest and another throws for the thirteenth point at petanque, and the world stops at once,
/// with what the release's piste does 3 s after that still to come. The world goes back to the entries it was made with,
/// the older build starts on them, and the Souls go on there.
///
/// `OLDER_WORLDD=<its worldd> OLDER_KINDS=<its content/kinds> cargo test -p worldd --test edit_served an_older_build_opens
/// -- --ignored --nocapture`.
#[test]
#[ignore = "needs OLDER_WORLDD, a released build from before a release could mend a fork's entries, and OLDER_KINDS"]
fn an_older_build_opens_a_world_played_on_the_releases_entries() {
    let told =
        |name: &str| PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("{name}")));
    let (older, its) = (told("OLDER_WORLDD"), told("OLDER_KINDS"));
    let d = scratch("fk10234-played");
    let ours = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    for (from, to) in [(&its, d.join("entries")), (&ours, d.join("release"))] {
        std::fs::create_dir_all(&to).unwrap();
        for f in ["body/humanoid", "storage/chest", "play/petanque_piste"] {
            let file = format!("{f}.json");
            let name = Path::new(&file).file_name().unwrap();
            std::fs::copy(from.join(&file), to.join(name)).unwrap();
        }
    }
    let facts = testworld::generate(1, 0).expect("the test world").text;
    let w = seed_by(&older, &d, &facts, 2, (0, 6), Some(&d.join("entries")));
    let (maker, by) = creator(0xc7);
    static_creator(&w, maker);
    let serves = |build: &Path, tag: &str| {
        let s = serve_by(
            build,
            &w,
            &d.join(tag),
            None,
            &["--checkpoint-every", "1"],
            &[],
        );
        s.line("listening ", 120);
        s
    };
    let hands = |tag: &str, from: u64| {
        [0, 1].map(|n| {
            let mut h = Hand::new(&d.join(tag), &w, w.souls[n]);
            h.sequence = from;
            h
        })
    };
    let ok = |h: &mut Hand, verb: &str, thing: Id| {
        let got = h.act(verb, thing, BTreeMap::new());
        assert_eq!(got.kind, 1, "{verb}: {got:?}");
    };

    // Made and lived in on the older build, then a world made from a template to it as well.
    let s = serves(&older, "s0");
    let header =
        replica::effects::Header::read(&std::fs::read(w.dir.join("header")).unwrap()).unwrap();
    const SIDE_A_SCORE: u64 = 31;
    let twelve = BTreeMap::from([(SIDE_A_SCORE, Value::Uint(12))]);
    let things = [
        ("eden:chest", 0, 0, BTreeMap::new()),
        ("eden:petanque_piste", 8, -8, twelve),
    ];
    let ops = (1..).zip(things);
    let ops = ops.map(|(name, (plain, x, z, fields))| {
        let is = |k: &&Name| replica::world_model::plain(k.as_str()) == plain;
        Op::Place {
            name,
            kind: header.kinds.iter().find(is).expect("pinned").clone(),
            parent: Ref::Node(w.ground),
            at: Spot {
                slot: None,
                position: v3(x * M, 0, z * M),
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: w.ground,
                    height: 0,
                },
            },
            audience: Audience::Everyone,
            fields,
        }
    });
    let bytes = asked_intent(&w, by, 1, 0, &Asked::Batch(ops.collect(), None));
    let mut world = connect_socket(&d.join("s0"));
    let long = u32::try_from(bytes.len()).unwrap();
    world.write_all(&long.to_be_bytes()).unwrap();
    world.write_all(&bytes).unwrap();
    let got = socket_answer(&mut world);
    assert_eq!(got.kind, 1, "{got:?}");
    let (chest, piste) = (got.names[&1], got.names[&2]);
    let [mut one, mut two] = hands("s0", 20);
    for verb in ["eden:open", "eden:close"] {
        ok(&mut one, verb, chest);
    }
    ok(&mut two, "eden:join_side_a", piste);
    drop((world, one, two, s));
    as_made_from_a_template(&w.dir);
    let first = files(&w.dir.join("entries"));

    // The release's entries, and what is done on them.
    let (code, said) = entries_cmd("stage", &w.dir, &d.join("release"));
    println!("the release:\n{said}");
    assert_eq!(code, 0, "{said}");
    // Which of the two differ depends on the older build; one that another hash holds back stays as it was.
    let differs = |k: &&str| said.contains(&format!(": change {k} "));
    let mended: Vec<&str> = ["eden:chest", "eden:petanque_piste"]
        .into_iter()
        .filter(differs)
        .collect();
    println!("mended: {mended:?}");
    assert!(!mended.is_empty(), "{said}");
    supervisor::deploy::swap_entries(&w.dir, true).unwrap();
    let s = serves(this_build(), "s1");
    let [mut one, mut two] = hands("s1", 60);
    ok(&mut one, "eden:open", chest);
    ok(&mut two, "eden:score_side_a", piste);
    drop((one, two, s));
    let state = |id: Id| {
        served_copy(&w).0.tree().to_state().nodes[&id]
            .fields
            .clone()
    };
    let (opened, counted) = (state(chest), state(piste));
    println!("as it was left: the chest {opened:?}, the piste {counted:?}");
    // OLDER_KEEPS: the older build starts with the entries a release put there.
    let keeps = std::env::var_os("OLDER_KEEPS").is_some();
    let released = files(&w.dir.join("entries"));

    // Back: the entries it was made with, and the older build goes on from there.
    let (code, said) = entries_back::done(entries_back::back(&w.dir, &older, &d.join("room")));
    assert_eq!(code, 0, "{said}");
    if keeps {
        assert!(
            said.contains(
                "the old build starts with the entries a release put there: they stay"
            ),
            "{said}"
        );
        if w.dir.join("entries.back").is_dir() {
            goes_back(&w.dir);
        }
        let now = files(&w.dir.join("entries"));
        assert_eq!(now.len(), released.len());
        for (f, text) in &now {
            let back = *text != released[f];
            println!("{f}: {}", if back { "put back" } else { "stays" });
            assert!(!back || *text == first[f], "{f} is one of the two");
        }
    } else {
        for kind in &mended {
            assert!(said.contains(&format!(": put back {kind} ")), "{said}");
        }
        goes_back(&w.dir);
        assert_eq!(files(&w.dir.join("entries")), first);
    }
    let s = serves(&older, "s2");
    assert_eq!((state(chest), state(piste)), (opened, counted), "as left");
    assert_eq!(state(piste).get(&SIDE_A_SCORE), Some(&Value::Uint(13)));
    // Past the moment the release's piste would end the game.
    std::thread::sleep(Duration::from_secs(5));
    println!("the piste after it: {:?}", state(piste));
    let [mut one, mut two] = hands("s2", 100);
    ok(&mut one, "eden:close", chest);
    ok(&mut one, "eden:open", chest);
    ok(&mut two, "eden:new_game", piste);
    // Where the older build's sides take turns, it is the other's.
    let text = std::fs::read_to_string(its.join("play/petanque_piste.json")).unwrap();
    if text.contains("\"take_turn_side_a\"") {
        ok(&mut two, "eden:take_turn_side_a", piste);
    }
    ok(&mut two, "eden:score_side_a", piste);
    ok(&mut two, "eden:leave_side_a", piste);
    drop((one, two, s));

    // And the release once more, on what the older build left.
    let (code, said) = entries_cmd("stage", &w.dir, &d.join("release"));
    println!("the release again:\n{said}");
    assert_eq!(code, 0, "{said}");
    if !keeps || w.dir.join("entries.next").is_dir() {
        supervisor::deploy::swap_entries(&w.dir, true).unwrap();
    }
    assert_eq!(files(&w.dir.join("entries")), released);
    let s = serves(this_build(), "s3");
    let [mut one, _] = hands("s3", 140);
    ok(&mut one, "eden:close", chest);
    drop((one, s));
    let _ = std::fs::remove_dir_all(&d);
}
