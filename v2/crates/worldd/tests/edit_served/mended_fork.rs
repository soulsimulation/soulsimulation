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
fn files(at: &Path) -> BTreeMap<String, Vec<u8>> {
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
    // The release before: a rack with a place 300 mm wide, a crate, a cup, a stool and a stand of one place.
    let stand = rack(700, 400, "stand").replace("eden:trial_rack", "eden:trial_stand");
    let two = stand.replace(
        "\"stand\": \"front\" } }",
        "\"stand\": \"front\" }, \"high\": { \"admits\": \"thing\", \"most\": 1, \"at_mm\": [300, 700, 200] } }",
    );
    assert_ne!(two, stand);
    let old = library(
        &d.join("old"),
        &[
            ("rack.json", rack(700, 300, "rack")),
            ("crate.json", cube("crate", 350)),
            ("cup.json", cube("cup", 80)),
            ("stool.json", cube("stool", 450)),
            ("stand.json", stand),
        ],
    );
    // The release: the rack's place is 50 mm higher and 400 mm wide, and the rack says another name; the stand has a
    // place more; the stool is wider.
    let release = library(
        &d.join("release"),
        &[
            ("rack.json", rack(750, 400, "wide rack")),
            ("crate.json", cube("crate", 350)),
            ("cup.json", cube("cup", 80)),
            ("stool.json", cube("stool", 500)),
            ("stand.json", two),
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
    let (rack_pin, crate_pin, cup_pin) = (
        pin("eden:trial_rack"),
        pin("eden:trial_crate"),
        pin("eden:trial_cup"),
    );
    let w = Seeded {
        dir: dir.clone(),
        souls: Vec::new(),
        root: Id::new(Scope([0xcd; 16]), 0).unwrap(),
        zone: head.zone,
        ground,
        wall: rack_pin.clone(),
    };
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
                fields: BTreeMap::new(),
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

    // Lived in on the release before: a rack, a cup in it.
    let s = starts(&w, "s1");
    let mut world = connect_socket(&d.join("s1"));
    let rack_id = place(&mut world, &rack_pin, Ok(5)).names[&1];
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
    for line in ["change eden:trial_rack ", "change eden:trial_stool "] {
        assert!(said.contains(&format!("entries: w: {line}")), "{said}");
    }
    assert!(
        said.contains("kept: entries.pin-changed: w: eden:trial_stand: ")
            && said.contains("2 would change, 0 would be added"),
        "{said}"
    );
    assert!(!dir.join("entries.made").exists(), "a plan writes nothing");
    // Killed between its stage and its swap: a start is on the entries it had, and nothing is put back.
    let (code, said) = entries_cmd("stage", &dir, &release);
    assert_eq!(code, 0, "{said}");
    let made = files(&dir.join("entries.made"));
    assert_eq!(made["eden.trial_rack.json"], seeded["eden.trial_rack.json"]);
    assert_eq!(made.len(), 3, "two entries and the list: {:?}", made.keys());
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
    checkpoint_holds(&dir, &[rack_id, cup, crate_id]);
    drop(world);
    stops(s);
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
    // kept history shows each moment of it as it did.
    let now = log_records(&w);
    assert!(now.len() > past.len() && now.starts_with(&past));
    let is_state = state_after(&dir, &kept.join("checkpoints"), past.len());
    assert_eq!(is_state, was_state);
    println!("{} moments looked back at", moments.len());
    for (t, was) in moments.iter().zip(&was_shown) {
        assert_eq!(*was, shows(*t), "the world at {t} µs");
    }
    assert_eq!(shows(cup_came).nodes[&cup], cup_was);
    // One history, on through the mend.
    let now = shows(crate_came);
    assert!(crate_came > cup_came && now.nodes.contains_key(&cup));

    // The same release again has nothing to give; the next one mends its own mend, and the first entry stays kept.
    let (_, said) = entries_cmd("stage", &dir, &release);
    assert!(said.contains("(nothing to stage)"), "{said}");
    std::fs::write(release.join("rack.json"), rack(750, 400, "rack again")).unwrap();
    let (code, said) = entries_cmd("stage", &dir, &release);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("1 changed and 0 added staged"), "{said}");
    supervisor::deploy::swap_entries(&dir, true).unwrap();
    assert_eq!(
        files(&dir.join("entries.made"))["eden.trial_rack.json"],
        seeded["eden.trial_rack.json"]
    );

    // Back to an older build: the entries the world was made with, whatever that build says; the crate stays in the
    // place that is too small for it again, and the world starts.
    let out = Command::new(env!("CARGO_BIN_EXE_worldd"))
        .args(["entries", "back", "--dir"])
        .arg(&dir)
        .arg("--old")
        .arg(env!("CARGO_BIN_EXE_worldd"))
        .arg("--scratch")
        .arg(d.join("room"))
        .env_remove("WORLDS_ROOT")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    println!("back:\n{said}");
    assert!(out.status.success(), "{said}");
    for kind in ["eden:trial_rack", "eden:trial_stool"] {
        assert!(
            said.contains(&format!("entries: w: put back {kind} ")),
            "{said}"
        );
    }
    assert!(
        said.contains("(from what the world was made with)"),
        "{said}"
    );
    assert_eq!(files(&dir.join("entries.back")), seeded);
    std::fs::remove_dir_all(dir.join("entries.before")).unwrap();
    std::fs::rename(dir.join("entries.back"), dir.join("entries.before")).unwrap();
    supervisor::deploy::swap_entries(&dir, false).unwrap();
    // As a build that knows no list finds it.
    std::fs::rename(dir.join("entries.made"), d.join("list")).unwrap();
    worldd::boot::fork_fits(&dir).expect("what the world was made with");
    drop(starts(&w, "s4"));
    assert_eq!(fork_node(&dir, crate_id).0, crate_pin.as_str());
    let _ = std::fs::remove_dir_all(&d);
}

/// The world at `dir` as one made from a template with the entries it has: its `boot` names each by its hash.
fn as_made_from_a_template(dir: &Path) {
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
