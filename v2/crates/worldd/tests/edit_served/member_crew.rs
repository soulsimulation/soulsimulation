//! #9142: a joined build gives a part the crew its entry names. A part four carry and four raise is carried and raised
//! by four of the build's members, each at its own place; with three members the build says how many it takes and how
//! many are to come. On the 6.1 m frame, and on a timber bent whose entry here says four, which is no part of a rack.
use super::member_bay::place;
use super::member_steps::set;
use super::*;
use replica::rules::json::Value as J;
use sim::activity::F_MEMBER_WAIT;
use sim::activity::carry::grips::{GRIPS, Holds};
use worldd::assembly::in_slot;

/// A plan of a place for `kind` and one for `on`, a part that lies on it and that the world has none of: a plan is what
/// takes both.
fn site(kind: &str, on: &str) -> String {
    format!(
        r#"{{"format": "souls-entry/1", "kind": "mars:test_site", "owner": "thing",
        "slots": {{"only": {{"admits": "thing", "kinds": ["{kind}"], "most": 1, "at_mm": [0, 0, 0]}},
                   "on": {{"admits": "thing", "kinds": ["{on}"], "most": 1, "at_mm": [0, 1900, 1550]}}}},
        "children": {{"build": {{"kind": "mars:carry_activity", "most": 1}}}},
        "geometry": {{"bounds_mm": [1900, 2030, 3100]}}, "motion": {{"how": "fixed"}}, "loose": {{"ever": true}},
        "text": {{"card": "card"}}, "card": {{"text": "card"}}}}"#
    )
}

/// What build `build` says it waits for: the reason's name and its words.
fn waits_for(w: &Seeded, build: Id) -> Option<(String, String)> {
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    let node = t.node(t.handle(build)?)?;
    let text = |f: &BTreeMap<u64, Value>, k| match f.get(&k) {
        Some(Value::Bytes(b)) => String::from_utf8(b.clone()).unwrap(),
        _ => String::new(),
    };
    match node.fields().get(&F_MEMBER_WAIT) {
        Some(Value::Map(f)) if !f.is_empty() => Some((text(f, 2), text(f, 3))),
        _ => None,
    }
}

/// `part`'s own words so far: each `souls:carry-track` phase, and the phase and holders of each `souls:carry-grips`.
fn said(w: &Seeded, part: Id) -> (Vec<String>, Vec<(String, usize)>) {
    let (mut tracks, mut holds) = (Vec::new(), Vec::new());
    for ev in logged(w)
        .iter()
        .flat_map(|p| p.effects.iter())
        .flat_map(|e| e.events.iter().flatten())
    {
        match ev.name.as_str() {
            "souls:carry-track" if ev.fields.get(&2) == Some(&part.to_value()) => {
                if let Some(Value::Text(n)) = ev.fields.get(&3) {
                    tracks.push(n.as_str().to_owned());
                }
            }
            GRIPS => {
                if let Some(h) = Holds::read(&Value::Map(ev.fields.clone()))
                    && h.load == part
                {
                    holds.push((h.phase, h.holds.len()));
                }
            }
            _ => {}
        }
    }
    holds.dedup();
    (tracks, holds)
}

/// `kind` (its entry `text`) lies `from` mm (x, z) from its place in a plan, turned `yaw`; three join, then a
/// fourth.
fn by_four(
    tag: &str,
    [kind, on]: [&str; 2],
    file: &str,
    text: &str,
    (from, yaw): ((i64, i64), i64),
) {
    let d = scratch(tag);
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entries = d.join("entries");
    std::fs::create_dir(&entries).unwrap();
    for group in ["construction", "carpentry"] {
        for f in std::fs::read_dir(kinds.join(group)).unwrap() {
            let f = f.unwrap();
            if f.path().extension().is_some_and(|x| x == "json") {
                std::fs::copy(f.path(), entries.join(f.file_name())).unwrap();
            }
        }
    }
    std::fs::copy(
        kinds.join("body/humanoid.json"),
        entries.join("humanoid.json"),
    )
    .unwrap();
    std::fs::write(entries.join(file), text).unwrap();
    std::fs::write(entries.join("test_tie.json"), super::two_bays::TIE_6M).unwrap();
    std::fs::write(entries.join("test_site.json"), site(kind, on)).unwrap();
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let w = seed_entries(
        &d,
        &testworld::generate(1, 0).unwrap().text,
        5,
        (x / 1000 - 4, z / 1000 - 5),
        Some(&entries),
    );
    // Set out 4 m north of the yard's middle. The test world has no terrain, so its open ground ends with the 16 m
    // square that its outermost thing reaches: a part lying alone past z = -32 m would take the ground from under its own
    // back carrier as it is taken up, and that take is refused `edit.would-bury` (#6290).
    let z = z + 4_000;
    let author = creator(0xe9);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let server = serve_clocked(&w, &socket);
    server.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let mut part = on_ground(&w, &rules, kind, ((x + from.0) * 1000, (z + from.1) * 1000));
    let Op::Place { name, at, .. } = &mut part else {
        unreachable!()
    };
    *name = 2;
    at.orientation = Quat::from_yaw_mdeg(yaw).unwrap();
    let plan = on_ground(&w, &rules, "mars:test_site", (x * 1000, z * 1000));
    let ids = place(&w, &socket, author, &[plan, part]);
    let (site, part) = (ids[&1], ids[&2]);
    let lay = where_is(&w, part);

    let mut opener = Hand::new(&socket, &w, w.souls[4]);
    let pin = pinned_activity(&w, "mars:carry_activity");
    let got = opener.act("activity:propose", site, BTreeMap::from([(1, pin)]));
    assert_eq!(got.kind, 1, "{got:?}");
    let build = created_by(&w, &got.entries, "mars:carry_activity@");
    let mut hands = [0, 1, 2, 3].map(|n| Hand::new(&socket, &w, w.souls[n]));
    for h in &mut hands[..3] {
        let got = h.act("activity:join", build, BTreeMap::new());
        assert_eq!(got.kind, 1, "{got:?}");
    }
    pass(&w, Duration::from_secs(4));
    let show = replica::world_model::show;
    let short = waits_for(&w, build)
        .unwrap_or_else(|| panic!("{tag}: three wait for a fourth and the build says nothing"));
    println!("{tag}: three say {short:?}");
    assert_eq!(
        short,
        (
            "member.crew-missing".to_owned(),
            format!(
                "{} takes 4 together; this build has 3; next: 1 more join this build",
                show(part)
            )
        )
    );
    assert_eq!(where_is(&w, part), lay, "nobody takes it up");

    let got = hands[3].act("activity:join", build, BTreeMap::new());
    assert_eq!(got.kind, 1, "{got:?}");
    let from = world_tick(&w);
    let mut last = None;
    loop {
        let (copy, _) = served_copy(&w);
        if in_slot(copy.tree(), site, 1) == Some(part) {
            break;
        }
        let now = waits_for(&w, build);
        if now != last {
            println!("{tag}: at {:?} waits {now:?}", world_since(&w, from));
            last = now;
        }
        assert!(
            world_since(&w, from) < Duration::from_secs(90),
            "{tag}: not seated: {last:?}; said {:?}; at {:?}",
            said(&w, part),
            where_is(&w, part)
        );
        pass(&w, Duration::from_millis(250));
    }
    let (tracks, holds) = said(&w, part);
    println!("{tag}: {tracks:?} {holds:?}");
    let raised = holds.iter().filter(|h| h.0 == "souls:raise").count();
    assert!(raised > 0, "{tag}: it is raised: {holds:?}");
    assert!(
        holds
            .iter()
            .filter(|h| ["souls:raise", "souls:carry"].contains(&h.0.as_str()))
            .all(|h| h.1 == 4),
        "{tag}: carried and raised by four: {holds:?}"
    );
    assert!(tracks.iter().any(|t| t == "souls:raised"), "{tracks:?}");
    assert!(
        hands.iter().all(|h| h.sequence == 1),
        "each sent its one join"
    );
}

fn entry(file: &str) -> String {
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    std::fs::read_to_string(kinds.join(file)).unwrap()
}

/// The shipped 6.1 m frame, with one join point of this test's own (a part is what another kind joins, and on main the
/// entry names no join point yet).
#[test]
fn i9142_a_build_carries_and_raises_a_frame_of_four_with_four() {
    let shipped = entry("construction/rack_upright_6m.json");
    let seat = r#""points": {"tie_seat": {"role": "joint", "connector": "tie_socket", "mates": "tie_end",
        "at_mm": [0, 3000, 38], "yaw_mdeg": 0},"#;
    let text = shipped.replacen("\"points\": {", seat, 1);
    assert_ne!(text, shipped, "its points were found");
    by_four(
        "i9142-frame",
        ["mars:rack_upright_6m", "mars:test_tie"],
        "rack_upright_6m.json",
        &text,
        ((0, -5760), 90_000),
    );
}

/// A timber bent of a shade, its entry here saying that four carry and raise it: a foot to raise it about, and four
/// grips for the four.
#[test]
fn i9142_a_build_carries_and_raises_a_bent_of_four_with_four() {
    let mut e = json::parse(&entry("carpentry/timber_bent.json")).unwrap();
    let mut points = e.get("points").unwrap().obj().unwrap().to_vec();
    for (name, role, y) in [
        ("foot", "contact", 0),
        ("grip_mid", "grip", 800),
        ("grip_mid_2", "grip", 1300),
    ] {
        let point = format!(r#"{{"role": "{role}", "at_mm": [0, {y}, 0]}}"#);
        points.push((name.into(), json::parse(&point).unwrap()));
    }
    set(&mut e, "points", J::Obj(points));
    let count = |n: u64, k: u64| {
        json::parse(&format!(
            r#"{{"n": {n}, "type": "int", "unit": "count", "default": {k}, "audience": {{"rule": "everyone"}}}}"#
        ))
        .unwrap()
    };
    let state = vec![
        ("hold_crew".into(), count(28, 1)),
        ("carry_crew".into(), count(29, 4)),
        ("raise_crew".into(), count(30, 4)),
    ];
    set(&mut e, "state", J::Obj(state));
    by_four(
        "i9142-bent",
        ["mars:timber_bent", "mars:timber_rail"],
        "timber_bent.json",
        &e.to_json(),
        ((0, -4000), 90_000),
    );
}
