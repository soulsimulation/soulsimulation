//! #9142: a joined build uses the crew size for the current step. One member
//! fewer joins at first so the build must say where it needs another.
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

/// `kind` (its entry `text`) lies `from` mm (x, z) from its place in a plan, turned `yaw`.
fn by_crew(
    tag: &str,
    [kind, on]: [&str; 2],
    file: &str,
    text: &str,
    (from, yaw): ((i64, i64), i64),
    [carry, raise]: [usize; 2],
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
    let total = carry.max(raise);
    let joined = total - 1;
    for h in &mut hands[..joined] {
        let got = h.act("activity:join", build, BTreeMap::new());
        assert_eq!(got.kind, 1, "{got:?}");
    }
    if raise > carry {
        // Enough to carry. Wait until they have laid it down at its foot.
        let start = world_tick(&w);
        while !said(&w, part).0.iter().any(|p| p == "souls:released") {
            assert!(
                world_since(&w, start) < Duration::from_secs(90),
                "{tag}: {:?}",
                waits_for(&w, build)
            );
            pass(&w, Duration::from_secs(1));
        }
    }
    pass(&w, Duration::from_secs(4));
    let short = waits_for(&w, build).expect("the build says who is missing");
    println!("{tag}: {joined} say {short:?}");
    assert_eq!(
        short,
        (
            "member.crew-missing".to_owned(),
            format!(
                "{} takes {total} together; this build has {joined}; next: 1 more join this build",
                replica::world_model::show(part)
            )
        )
    );
    // #10180: the number is a field too, beside no other fact.
    let (copy, _) = served_copy(&w);
    let node = copy.tree().node(copy.tree().handle(build).unwrap());
    let Some(Value::Map(wait)) = node.unwrap().fields().get(&F_MEMBER_WAIT) else {
        panic!("{tag}: no wait on the build")
    };
    assert_eq!(wait.keys().copied().collect::<Vec<_>>(), [2, 3, 10]);
    assert_eq!(wait[&10], Value::Uint(1));
    if carry > joined {
        assert_eq!(where_is(&w, part), lay, "nobody takes it up");
    } else {
        assert!(!said(&w, part).0.iter().any(|p| p == "souls:raise"));
    }

    let got = hands[joined].act("activity:join", build, BTreeMap::new());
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
    for (phase, count) in [("souls:carry", carry), ("souls:raise", raise)] {
        let mut seen = holds.iter().filter(|h| h.0 == phase).peekable();
        assert!(seen.peek().is_some(), "{tag}: missing {phase}: {holds:?}");
        assert!(
            seen.all(|h| h.1 == count),
            "{tag}: {phase} takes {count}: {holds:?}"
        );
    }
    assert!(tracks.iter().any(|t| t == "souls:raised"), "{tracks:?}");
    assert!(
        hands[..total].iter().all(|h| h.sequence == 1),
        "each sent its one join"
    );
}

/// #10180: while too few are in a build for it to begin, how many more it needs is said once and not again as the one
/// who is in walks about, whichever part lies nearest; and it is taken back when others have put the last part in.
#[test]
fn i10180_before_a_build_begins_the_number_is_said_once_and_goes_with_its_reason() {
    let (w, _server, site, socket) = super::member_join::staged(
        "10180-shade",
        "carpentry/shade_site",
        "0ce3c7fc5d626e057225dfc611ae974be32f98092a1d3c855c226ca6ea032444",
        2,
    );
    let mut hands = [0, 1].map(|n| Hand::new(&socket, &w, w.souls[n]));
    let pin = pinned_activity(&w, "mars:carry_activity");
    let got = hands[1].act("activity:propose", site, BTreeMap::from([(1, pin)]));
    assert_eq!(got.kind, 1, "{got:?}");
    let build = created_by(&w, &got.entries, "mars:carry_activity@");
    let got = hands[0].act("activity:join", build, BTreeMap::new());
    assert_eq!(got.kind, 1, "{got:?}");
    let more = || {
        let (copy, _) = served_copy(&w);
        let node = copy.tree().node(copy.tree().handle(build).unwrap());
        match node.unwrap().fields().get(&F_MEMBER_WAIT) {
            Some(Value::Map(wait)) => wait.get(&10).cloned(),
            _ => None,
        }
    };
    let said = || {
        let log = logged(&w);
        let all = log.iter().flat_map(|p| &p.effects);
        all.filter(|e| e.envelope.node == build)
            .flat_map(|e| e.events.iter().flatten())
            .filter(|v| v.name.as_str() == "souls:member-waiting")
            .count()
    };
    pass(&w, Duration::from_secs(2));
    let number = more();
    println!("alone it needs {number:?} more: {:?}", waits_for(&w, build));
    assert!(matches!(number, Some(Value::Uint(1..))), "{number:?}");
    assert_eq!(said(), 1);

    // From beside the one frame to beside the other, and back.
    let (x, z) = (testworld::SITE_X * 1000, testworld::YARD_Z * 1000);
    for dz in [-4_000_000, 4_000_000, -4_000_000] {
        hands[0].walk_to(w.ground, v3(x - 2_500_000, 0, z + dz));
        let got = socket_end(&mut hands[0].s);
        assert_eq!(got.kind, 1, "{got:?}");
        pass(&w, Duration::from_secs(2));
        assert_eq!((more(), said()), (number.clone(), 1));
    }

    // A creator takes the loose parts away and puts the shade up whole.
    let (copy, rules) = served_copy(&w);
    let t = copy.tree();
    let plan = t.node(t.handle(site).unwrap()).unwrap().kind().clone();
    let takes = &rules.kinds[plan.as_str()].slots;
    let plain = replica::world_model::plain;
    let mut ops: Vec<Op> = (t.children(t.handle(w.ground).unwrap()).unwrap().iter())
        .map(|h| t.node(*h).unwrap())
        .filter(|n| {
            let kind = plain(n.kind().as_str());
            n.slot().is_none() && takes.values().any(|k| k.contains(kind))
        })
        .map(|n| Op::Remove {
            node: Ref::Node(n.id()),
        })
        .collect();
    assert_eq!(ops.len(), takes.len());
    for (slot, kinds) in takes {
        let kind = plain(kinds.iter().next().unwrap().as_str()).to_owned();
        let mut op = on_ground(&w, &rules, &kind, (x, z));
        let Op::Place {
            name, parent, at, ..
        } = &mut op
        else {
            unreachable!()
        };
        *name = *slot;
        *parent = Ref::Node(site);
        *at = Spot {
            slot: Some(*slot),
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::Slot,
        };
        ops.push(op);
    }
    super::member_wait::edit_more(&w, &socket, creator(0xe3), &ops);
    pass(&w, Duration::from_secs(2));
    assert_eq!(tree_members(&w, build), Some(1));
    assert_eq!((more(), waits_for(&w, build)), (None, None));
    assert_eq!(said(), 2, "said once and taken back once");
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
    by_crew(
        "i9142-frame",
        ["mars:rack_upright_6m", "mars:test_tie"],
        "rack_upright_6m.json",
        &text,
        ((0, -5760), 90_000),
        [4, 4],
    );
}

/// A timber bent of a shade, its entry here saying that four carry and raise it: a foot to raise it about, and four
/// grips for the four.
#[test]
fn i9142_a_build_carries_and_raises_a_bent_of_four_with_four() {
    bent("i9142-bent", [4, 4]);
}

#[test]
fn i9142_two_carry_a_bent_then_wait_for_a_third_to_raise_it() {
    bent("i9142-more", [2, 3]);
}

#[test]
fn i9142_four_carry_a_bent_and_two_raise_it() {
    bent("i9142-fewer", [4, 2]);
}

/// The timber bent's entry, saying that `carry` carry it and `raise` raise it and lower it: a foot to turn it about, and
/// four grips.
pub(super) fn bent_of([carry, raise]: [usize; 2]) -> String {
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
        ("carry_crew".into(), count(29, carry as u64)),
        ("raise_crew".into(), count(30, raise as u64)),
    ];
    set(&mut e, "state", J::Obj(state));
    e.to_json()
}

fn bent(tag: &str, crew: [usize; 2]) {
    by_crew(
        tag,
        ["mars:timber_bent", "mars:timber_rail"],
        "timber_bent.json",
        &bent_of(crew),
        ((0, -4000), 90_000),
        crew,
    );
}
