//! #7412: a state field a release's entry no longer has holds that entry only in a world where an entry the world keeps
//! reads it. A thing that carries a value of it, wherever it is (here shut in a chest), does not (#12205): the value stays
//! where it is, and the plan names both.

use super::*;

/// The number of the field the old entries have and the release's do not.
const GONE: u64 = 62;

/// Two folders of entries under `d`: the shipped ones of `kinds` each with the field more, and as they ship. With the
/// body's in both.
fn folders(d: &Path, kinds: &[&str]) -> (PathBuf, PathBuf) {
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let (old, release) = (d.join("entries"), d.join("release"));
    for f in [&old, &release] {
        std::fs::create_dir_all(f).unwrap();
    }
    std::fs::copy(
        content.join("body/humanoid.json"),
        old.join("humanoid.json"),
    )
    .unwrap();
    std::fs::copy(
        content.join("body/humanoid.json"),
        release.join("humanoid.json"),
    )
    .unwrap();
    for f in kinds {
        let text = std::fs::read_to_string(content.join(format!("{f}.json"))).unwrap();
        let name = format!("{}.json", f.rsplit('/').next().unwrap());
        std::fs::write(release.join(&name), &text).unwrap();
        let mut e = json::parse(&text).unwrap();
        let json::Value::Obj(o) = &mut e else {
            panic!("an entry")
        };
        if !o.iter().any(|(k, _)| k == "state") {
            o.push(("state".into(), json::Value::Obj(Vec::new())));
        }
        let state = &mut o.iter_mut().find(|(k, _)| k == "state").unwrap().1;
        let json::Value::Obj(state) = state else {
            panic!("a state")
        };
        let field = r#"{"n": 62, "type": "int", "unit": "mm", "default": 850, "audience": {"rule": "everyone"}}"#;
        state.push(("gone_mm".into(), json::parse(field).unwrap()));
        std::fs::write(old.join(&name), e.to_json()).unwrap();
    }
    (old, release)
}

#[tokio::test(flavor = "multi_thread")]
async fn i7412_a_field_that_is_gone_holds_an_entry_only_where_another_reads_it() {
    let d = scratch("gone-field");
    let (old, release) = folders(&d, &["storage/chest", "food/coffee_mug", "seating/bench"]);
    let facts = testworld::generate(1, 0).expect("the test world").text;
    let w = seed_entries(&d, &facts, 1, (-40, 30), Some(&old));
    let (maker, actor) = creator(0xc7);
    static_creator(&w, maker);
    let name = w.dir.file_name().unwrap().to_str().unwrap().to_owned();
    let kept = |kind: &str, why: &str| {
        format!(
            "kept: entries.state-removed: {name}: {kind}: state field gone_mm is gone, and {why}"
        )
    };
    let plan = || {
        let (code, said) = entries_cmd("plan", &w.dir, &release);
        println!("plan: {said}");
        assert_eq!(code, 0, "{said}");
        said
    };

    // While it runs: a bench and a chest that carry nothing of it, and in the chest a mug that does.
    let socket = d.join("s1");
    let served = serve_with(&w, &socket, None);
    served.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let pinned = |plain: &str| {
        let full = |k: &&String| replica::world_model::plain(k) == plain;
        Name::new(rules.kinds.keys().find(full).expect("pinned")).unwrap()
    };
    let (bench, chest) = (pinned("eden:bench"), pinned("eden:chest"));
    let mug = pinned("eden:coffee_mug");
    let on_the_ground = |x: i64| Spot {
        slot: None,
        position: Vec3::new(x * M, 0, 30 * M),
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: w.ground,
            height: 0,
        },
    };
    let op = |name: u64, kind: &Name, parent: Ref, at: Spot, fields: BTreeMap<u64, Value>| {
        let (kind, audience) = (kind.clone(), Audience::Everyone);
        Op::Place {
            name,
            kind,
            parent,
            at,
            audience,
            fields,
        }
    };
    let ground = Ref::Node(w.ground);
    let (url, tokens) = gateway(&socket, &[actor]).await;
    let mut ws = sign_in(&url, &tokens[0]).await;
    let ops = vec![
        op(1, &bench, ground, on_the_ground(-26), BTreeMap::new()),
        op(2, &chest, ground, on_the_ground(-30), BTreeMap::new()),
    ];
    let (got, _) = send(&mut ws, edit_batch_intent(&w, actor, 1, 0, ops)).await;
    assert_eq!(got.kind, 1, "a bench and a chest: {got:?}");
    let shut_in = Spot {
        slot: Some(*rules.kinds[chest.as_str()].slots.keys().next().unwrap()),
        position: Vec3::ZERO,
        orientation: Quat::IDENTITY,
        support: Support::Slot,
    };
    let carried = BTreeMap::from([(GONE, int(7))]);
    let put = op(1, &mug, Ref::Node(got.names[&2]), shut_in, carried);
    let (got, _) = send(&mut ws, edit_intent(&w, actor, 2, got.version, put)).await;
    assert_eq!(got.kind, 1, "a mug in the chest: {got:?}");
    let said = plan();
    let left = |kind: &str, thing: Id| {
        let thing = replica::world_model::show(thing);
        format!(
            "state field gone, its value stays in 1 thing and nobody reads it any more ({thing}): {kind}: gone_mm\n"
        )
    };
    let in_the_mug = left("eden:coffee_mug", got.names[&1]);
    assert!(said.contains(&in_the_mug), "{said}");
    assert!(!said.contains("kept: "), "{said}");
    assert!(said.contains("3 would change"), "{said}");
    for free in ["eden:bench", "eden:chest"] {
        assert!(
            said.contains(&format!("entries: {name}: change {free} ")),
            "{said}"
        );
        assert!(said.contains(&format!(": {free}: gone_mm\n")), "{said}");
    }
    // The mug gone, nothing has the field.
    let node = Ref::Node(got.names[&1]);
    let gone = edit_intent(&w, actor, 3, got.version, Op::Remove { node });
    let (got, _) = send(&mut ws, gone).await;
    assert_eq!(got.kind, 1, "the mug is gone: {got:?}");
    let said = plan();
    assert!(!said.contains("kept: "), "{said}");
    assert!(said.contains("3 would change"), "{said}");

    // An entry of the world's own that says the field's name.
    let own = w.dir.join("entries/yard.tap.json");
    std::fs::write(
        &own,
        r#"{"format": "souls-entry/1", "kind": "yard:tap", "owner": "thing", "forms": {"fill": {"effects": [
            {"change": "transfer", "field": "water", "into_field": "gone_mm"}]}}}"#,
    )
    .unwrap();
    let said = plan();
    let tap = "yard:tap, which the world keeps, may read it";
    for kind in ["eden:bench", "eden:chest", "eden:coffee_mug"] {
        assert!(said.contains(&kept(kind, tap)), "{said}");
    }
    std::fs::remove_file(&own).unwrap();

    // All three staged; then, before the restart, a second bench is given the field.
    let (code, said) = entries_cmd("stage", &w.dir, &release);
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("3 changed and 0 added staged"), "{said}");
    let late = BTreeMap::from([(GONE, int(9))]);
    let put = op(1, &bench, ground, on_the_ground(-22), late);
    let (got, _) = send(&mut ws, edit_intent(&w, actor, 4, got.version, put)).await;
    assert_eq!(got.kind, 1, "a bench that has it: {got:?}");
    let late = got.names[&1];
    drop((ws, served));
    let past = log_records(&w);

    // One record more, 200 bytes long, of which the first 20 are written, as a world that is writing has it: read up
    // to the last whole one.
    let at = w.dir.join("log");
    let mut log = std::fs::read(&at).unwrap();
    let last = sim::log::recover(&log).unwrap().last_crc;
    log.extend(200u32.to_le_bytes());
    log.extend(last.to_le_bytes());
    log.extend([7; 24]);
    std::fs::write(&at, log).unwrap();
    let said = plan();
    assert!(said.contains(&left("eden:bench", late)), "{said}");
    assert!(said.contains("3 would change"), "{said}");

    // The world starts on the entries without the field: what stood stands, the late value stays on its thing, unread,
    // and the past is as it was.
    supervisor::deploy::swap_entries(&w.dir, true).unwrap();
    let served = serve_with(&w, &d.join("s2"), None);
    served.line("listening ", 120);
    let (now, _) = served_copy(&w);
    let state = now.tree().to_state();
    let stand = |kind: &Name| state.nodes.values().filter(|n| n.kind == *kind).count();
    assert_eq!((stand(&bench), stand(&chest)), (2, 1));
    assert_eq!(state.nodes[&late].fields.get(&GONE), Some(&int(9)));
    drop(served);
    assert!(log_records(&w).starts_with(&past));
    let _ = std::fs::remove_dir_all(&d);
}

/// A world that keeps an old entry says so in its health, with why, until it has the release's.
#[test]
fn i7412_a_world_on_an_old_entry_says_so_in_its_health() {
    let d = scratch("held-health");
    let (old, release) = folders(&d, &["seating/bench"]);
    let facts = testworld::generate(1, 0).expect("the test world").text;
    let w = seed_entries(&d, &facts, 1, (-40, 30), Some(&old));
    let own = w.dir.join("entries/yard.tap.json");
    std::fs::write(
        &own,
        r#"{"format": "souls-entry/1", "kind": "yard:tap", "owner": "thing", "forms": {"fill": {"effects": [
            {"change": "transfer", "field": "water", "into_field": "gone_mm"}]}}}"#,
    )
    .unwrap();
    let health = |tag: &str| {
        let _ = std::fs::remove_file(w.dir.join("health.json"));
        let served = serve_with(&w, &d.join(tag), None);
        served.line("listening ", 120);
        for _ in 0..150 {
            let text = std::fs::read_to_string(w.dir.join("health.json")).unwrap_or_default();
            if let Ok(v) = json::parse(&text) {
                return v;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        panic!("no health.json");
    };
    let (code, said) = entries_cmd("stage", &w.dir, &release);
    assert_eq!(code, 0, "{said}");
    let said = health("s1");
    let rows = said.get("entries_held").and_then(json::Value::arr);
    let rows = rows.expect("entries_held");
    assert_eq!(rows.len(), 1, "{rows:?}");
    let word = |k: &str| rows[0].get(k).and_then(json::Value::str).unwrap();
    assert_eq!(word("kind"), "eden:bench");
    let why = "entries.state-removed: state field gone_mm is gone, and yard:tap, which the world keeps, may read it";
    assert_eq!(word("why"), why);

    // #9512: a rollback that put the world's entries back ends the list of the release it left (the supervisor, after
    // its swap); the next start shows none, and the next stage lists anew.
    let said = supervisor::deploy::end_held(&w.dir).expect("the stage's list");
    assert!(said.contains("entries.held removed"), "{said}");
    assert!(health("s1b").get("entries_held").is_none());
    let (code, said) = entries_cmd("stage", &w.dir, &release);
    assert_eq!(code, 0, "{said}");
    assert!(w.dir.join(supervisor::deploy::ENTRIES_HELD).is_file());

    std::fs::remove_file(&own).unwrap();
    let (code, said) = entries_cmd("stage", &w.dir, &release);
    assert_eq!(code, 0, "{said}");
    supervisor::deploy::swap_entries(&w.dir, true).unwrap();
    assert!(health("s2").get("entries_held").is_none());
    let _ = std::fs::remove_dir_all(&d);
}
