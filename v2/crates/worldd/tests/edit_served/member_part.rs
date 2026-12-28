use super::super::{
    creator_bay::{BUILT, plan_world},
    member_steps::{set, work},
};
use super::*;
use replica::activity::Node;
use replica::effects::Cause;
use sim::activity::carry::grips;
use worldd::assembly::in_slot;

fn prepared(
    tag: &str,
    target: &str,
    dx: i64,
    dz: i64,
    workers: usize,
    offset: Option<i128>,
    private: bool,
) -> (Yard, Id, Id, Vec<Id>) {
    prepare_in(
        tag,
        target,
        (dx, dz),
        workers,
        offset,
        private,
        Layout::Current,
    )
}

#[derive(Clone, Copy, PartialEq)]
enum Layout {
    Current,
    TwoPosts,
    /// The same, in a world whose crews are sent straight, their ways not judged first (a debug build's switch).
    SentStraight,
    Neighbour,
    /// The plan's other upright is of a length nobody has here: the loose one has one place to go, and no other.
    OnePlace,
    /// Its fourth joist and its second sheet are not there yet, and a body has an act of its own that takes a while.
    JoistLater,
    /// Its stair stands already, so the loose part is the plan's last.
    LastPart,
    /// The same as now, in a world whose crews give up so many of a lift's ways aside at their first step (a debug
    /// build's switch).
    AsidesUp(&'static str),
}

/// The act of [`Layout::JoistLater`], and how long it takes, s of world time.
const LONG_ACT: (&str, usize) = ("eden:busy", 120);

fn prepare_in(
    tag: &str,
    target: &str,
    (dx, dz): (i64, i64),
    workers: usize,
    offset: Option<i128>,
    private: bool,
    layout: Layout,
) -> (Yard, Id, Id, Vec<Id>) {
    let d = scratch(tag);
    let (facts, slots) = plan_world(&d, true);
    let entries = d.join("entries");
    for name in ["carry", "deck_bay"] {
        let path = entries.join(format!("{name}.json"));
        let mut e = json::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
        if name == "carry" {
            work(&mut e, "assembly");
        } else {
            let child = r#"{"build":{"kind":"mars:carry_activity","most":1}}"#;
            set(&mut e, "children", json::parse(child).unwrap());
            if layout == Layout::OnePlace {
                let mut places = e.get("slots").unwrap().clone();
                let mut other = places.get("upright_b").unwrap().clone();
                let longer = json::parse(r#"["mars:rack_upright_6m"]"#).unwrap();
                set(&mut other, "kinds", longer);
                set(&mut places, "upright_b", other);
                set(&mut e, "slots", places);
            }
        }
        std::fs::write(path, e.to_json()).unwrap();
    }
    if let Some(mm) = offset {
        let file = entries.join("rack_upright_12ft.json");
        let mut e = json::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
        let mut state = e.get("state").unwrap().clone();
        let mut foot = state.get("member_raise_foot_mm").unwrap().clone();
        set(&mut foot, "default", json::Value::Int(mm));
        set(&mut state, "member_raise_foot_mm", foot);
        set(&mut e, "state", state);
        std::fs::write(file, e.to_json()).unwrap();
    }
    if layout == Layout::JoistLater {
        let file = entries.join("humanoid.json");
        let mut e = json::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
        let mut forms = e.get("forms").unwrap().clone();
        let waits = vec![r#"{"step":"wait","us":10000000}"#; LONG_ACT.1 / 10].join(",");
        let busy = format!(
            r#"{{"who":"anyone","starts":"act","needs":[],"steps":[{waits}],"effects":[]}}"#
        );
        set(&mut forms, "busy", json::parse(&busy).unwrap());
        set(&mut e, "forms", forms);
        std::fs::write(file, e.to_json()).unwrap();
    }
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    // Retain the old walk between two posts as a separate obstruction control.
    if matches!(layout, Layout::TwoPosts | Layout::SentStraight) {
        let path = entries.join("rack_upright_12ft.json");
        let mut entry = json::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let mut geometry = entry.get("geometry").unwrap().clone();
        let rows = json::parse("[[-572,0,38,38,0,0,3658],[572,0,38,38,0,0,3658]]").unwrap();
        set(&mut geometry, "solids_mm", rows);
        set(&mut entry, "geometry", geometry);
        std::fs::write(path, entry.to_json()).unwrap();
    }
    let facts = if layout == Layout::Neighbour {
        let mut f = json::parse(&facts).unwrap();
        let json::Value::Obj(ref mut top) = f else {
            panic!()
        };
        let json::Value::Arr(things) = &mut top.iter_mut().find(|(k, _)| k == "things").unwrap().1
        else {
            panic!()
        };
        let mut next = things
            .iter()
            .find(|r| r.get("id").and_then(json::Value::str) == Some("deck-bay"))
            .unwrap()
            .clone();
        set(&mut next, "id", json::Value::s("next"));
        set(
            &mut next,
            "pose",
            json::parse(&format!("[{},0,{z},0]", x + 5000)).unwrap(),
        );
        things.push(next);
        f.to_json()
    } else {
        facts
    };
    let nodes = served_nodes(&d, &facts);
    let site = nodes["deck-bay"];
    let start = if target == "upright_a" {
        (x - 6_000, z - 7_000)
    } else {
        (x + 6_000, z - 5_000)
    };
    let w = seed_entries(
        &d,
        &facts,
        workers as u64 + 1,
        (start.0 / 1000, start.1 / 1000),
        Some(&entries),
    );
    let (maker_id, actor) = creator(0xe3);
    static_creator(&w, maker_id);
    let socket = d.join("s");
    let switches = match layout {
        Layout::SentStraight => vec![("WORLDD_TEST_NO_ROUTES", "1")],
        Layout::AsidesUp(n) => vec![("WORLDD_TEST_ASIDES_UP", n)],
        _ => Vec::new(),
    };
    let server = serve_clocked_env(&w, &socket, &switches);
    server.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let mut ops = Vec::new();
    let mark = || BTreeMap::from([(replica::who_may::F_ACCESS, Value::Uint(2))]);
    let (count, expected): (usize, &[&str]) = match target {
        "upright_a" => (1, &[]),
        "j1" => (11, &["beam_high_l", "beam_high_r"]),
        "s1" => (13, &["j1", "j2", "j3"]),
        "s2" => (13, &["j3", "j4", "j5"]),
        _ => panic!("unknown target"),
    };
    let count = count + usize::from(layout == Layout::LastPart);
    let there = |name: &str| layout != Layout::JoistLater || !matches!(name, "j4" | "s2");
    for &(kind, name) in BUILT[..count].iter().filter(|(_, n)| there(n)) {
        let loose = name == target;
        let part = rules
            .kinds
            .keys()
            .find(|k| replica::world_model::plain(k) == kind)
            .unwrap();
        let parent = if loose { w.ground } else { site };
        let mut at = Spot {
            slot: Some(slots[name]),
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::Slot,
        };
        if loose {
            at.slot = None;
            at.position = v3((x + dx) * 1000, 0, (z + dz) * 1000);
            at.support = Support::Surface {
                surface: w.ground,
                height: 0,
            };
            if target == "upright_a" {
                at.position.y = 38_000;
                at.orientation = Quat::new(759_250_125, -759_250_125, 0, 0).unwrap();
            }
        }
        ops.push(Op::Place {
            name: slots[name],
            kind: Name::new(part).unwrap(),
            parent: Ref::Node(parent),
            at,
            audience: Audience::Everyone,
            fields: if private && loose {
                mark()
            } else {
                BTreeMap::new()
            },
        });
    }
    // Both frames and all four braces, seated by the same ordinary edit.
    if layout == Layout::Neighbour {
        let mut braces = ops[..6].to_vec();
        for part in &mut braces {
            let Op::Place { name, parent, .. } = part else {
                panic!()
            };
            *name += 100;
            *parent = Ref::Node(nodes["next"]);
        }
        ops.extend(braces);
    }
    // A nearer, private frame must not hide the usable one.
    if target == "upright_a" && !private {
        let mut rival = ops[0].clone();
        let Op::Place {
            name, at, fields, ..
        } = &mut rival
        else {
            panic!()
        };
        *name = slots["upright_b"];
        at.position.x = (x - 7000) * 1000;
        *fields = mark();
        ops.push(rival);
    }
    // Creator setup only, using the normal edit, support and default joint rules.
    let mut maker = connect_socket(&socket);
    maker
        .set_read_timeout(Some(Duration::from_secs(60)))
        .unwrap();
    let mut basis = 0;
    let placed = (1..=20)
        .find_map(|seq| {
            let bytes = edit_batch_intent(&w, actor, seq, basis, ops.clone());
            maker
                .write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
                .unwrap();
            maker.write_all(&bytes).unwrap();
            clock_sent(&maker, clock_of(&w.dir).as_ref(), maker_id, seq);
            let got = socket_answer(&mut maker);
            basis = got.version;
            if got.reason == "edit.stale" {
                return None;
            }
            assert_eq!(got.kind, 1, "static supports and loose part {got:?}");
            Some(got.names)
        })
        .unwrap();
    let hands = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    let y = Yard {
        w,
        _s: server,
        hands,
        slots,
        nodes,
        x,
        z,
    };
    let stock = placed[&y.slots[target]];
    let (copy, _) = served_copy(&y.w);
    for &(_, name) in BUILT[..count].iter().filter(|(_, n)| there(n)) {
        let slot = y.slots[name];
        let at = in_slot(copy.tree(), site, slot);
        assert_eq!(at, (name != target).then_some(placed[&slot]));
    }
    assert_eq!(where_is(&y.w, stock).0, Some(y.w.ground));
    let mut joints: Vec<_> = expected
        .iter()
        .map(|name| placed[&y.slots[*name]])
        .collect();
    joints.sort();
    (y, site, stock, joints)
}

pub(super) fn join(y: &mut Yard, site: Id, workers: &[usize], opener: usize) -> Id {
    join_receipt(y, site, workers, opener).0
}

fn join_receipt(y: &mut Yard, site: Id, workers: &[usize], opener: usize) -> (Id, Vec<u64>) {
    let kind = pinned_activity(&y.w, "mars:carry_activity");
    let proposed = y.hands[opener].act("activity:propose", site, BTreeMap::from([(1, kind)]));
    assert_eq!(proposed.kind, 1, "{proposed:?}");
    let parent = created_by(&y.w, &proposed.entries, "mars:carry_activity@");
    for &i in workers {
        let before = y.hands[i].sequence;
        y.ok(i, "activity:join", parent, BTreeMap::new(), "join once");
        assert_eq!(y.hands[i].sequence, before + 1);
    }
    (parent, proposed.entries)
}

/// How many times `part` was lifted.
fn lifted(w: &Seeded, part: Id) -> usize {
    (logged(w).iter().flat_map(|p| &p.effects))
        .flat_map(|e| e.events.iter().flatten())
        .filter(|ev| {
            ev.name.as_str() == "souls:carry-track"
                && ev.fields[&2] == part.to_value()
                && matches!(&ev.fields[&3], Value::Text(t) if t.as_str() == "souls:lifted")
        })
        .count()
}

pub(super) fn phase(w: &Seeded, part: Id, name: &str) -> bool {
    logged(w)
        .iter()
        .flat_map(|p| &p.effects)
        .flat_map(|e| e.events.iter().flatten())
        .any(|ev| {
            ev.name.as_str() == "souls:carry-track"
                && ev.fields[&2] == part.to_value()
                && matches!(&ev.fields[&3], Value::Text(t) if t.as_str() == name)
        })
}

/// The carry that said `name` of `part`.
fn where_carried(w: &Seeded, part: Id, name: &str) -> Id {
    logged(w)
        .iter()
        .flat_map(|p| &p.effects)
        .flat_map(|e| e.events.iter().flatten())
        .find(|ev| {
            ev.name.as_str() == "souls:carry-track"
                && ev.fields[&2] == part.to_value()
                && matches!(&ev.fields[&3], Value::Text(t) if t.as_str() == name)
        })
        .map(|ev| replica::effects::read_id(&ev.fields[&1]).unwrap())
        .expect("the carry said it")
}

pub(super) fn until(w: &Seeded, done: impl Fn() -> bool) {
    let from = world_tick(w);
    while !done() {
        assert!(world_since(w, from) < Duration::from_secs(60));
        pass(w, Duration::from_secs(1));
    }
}

// Use the same audit after the joined beam and rail fixtures. Check physical events and every walk cause.
pub(super) fn check(
    y: &Yard,
    (parent, site, stock, slot): (Id, Id, Id, u64),
    workers: &[(usize, u64)],
    expected: &[Id],
    fits: usize,
    from: usize,
) {
    let w = &y.w;
    let done = || in_slot(served_copy(w).0.tree(), site, slot);
    until(w, || done() == Some(stock));
    let (copy, _) = served_copy(w);
    let tree = copy.tree();
    let ms = Node::from_fields(tree.node(tree.handle(parent).unwrap()).unwrap().fields())
        .unwrap()
        .members;
    assert_eq!(ms.len(), workers.len());
    // The first two workers in the check carried the part. A holder may have joined the parent earlier.
    let ms: Vec<_> = workers
        .iter()
        .map(|&(i, sequence)| {
            let h = &y.hands[i];
            let m = ms.iter().find(|m| m.soul == h.soul).unwrap();
            assert_eq!((m.body, h.sequence), (body_of(w, h.soul), sequence));
            m
        })
        .collect();
    assert_ne!(ms[0].intent, ms[1].intent);
    assert_eq!(y.joined(stock), expected);
    let by = (Actor::Soul(ms[0].soul), Cause::Intent(ms[0].intent));
    let (done, fit_crew) = super::super::member_steps::tracks(w, stock, by);
    let mut contacts = false;
    for e in logged(w)[from..].iter().flat_map(|p| &p.effects) {
        for v in e.events.iter().flatten() {
            let cause = |m: &replica::activity::Member| {
                assert_eq!(e.envelope.cause, Cause::Intent(m.intent), "{v:?}");
                assert_eq!(e.envelope.actor, Actor::Soul(m.soul));
            };
            if v.name.as_str() == "souls:member-step" {
                let by = ms.iter().find(|m| m.body.to_value() == v.fields[&2]);
                cause(by.unwrap());
            }
            if v.name.as_str() == grips::GRIPS {
                let hands = grips::Holds::read(&Value::Map(v.fields.clone())).unwrap();
                if hands.load == stock && hands.phase == grips::RETURN {
                    cause(ms[0]);
                    assert!(ms[..2].iter().all(|m| hands.of(m.body).is_some()));
                }
                if hands.load == stock && hands.phase == grips::LIFT {
                    assert_eq!(hands.holds.len(), 2);
                    assert!(ms[..2].iter().all(|m| hands.of(m.body).is_some()));
                    contacts = true;
                }
            }
        }
    }
    assert!(contacts);
    if fits == 0 {
        let expected = [
            "souls:lift",
            "souls:set-down",
            "souls:raise",
            "souls:raised",
        ];
        assert_eq!(done, expected);
        assert_eq!(crews_on(w, stock), (1, 0));
    } else {
        let mut wanted = vec!["souls:lift"];
        wanted.extend(vec!["souls:fit"; fits]);
        wanted.push("souls:fitted");
        assert_eq!(done, wanted);
        assert_eq!(crews_on(w, stock), (0, 0));
        if expected.len() == 3 || y.slots.get("j1") == Some(&slot) {
            super::super::two_bays::Row::fed_over(w, fit_crew, "one-piece feed");
        }
    }
}

fn run(tag: &str, target: &str, dx: i64, dz: i64, workers: usize) {
    let (mut y, site, stock, joints) = prepared(tag, target, dx, dz, workers, None, false);
    let ids: Vec<_> = (0..workers).collect();
    let (parent, receipt) = join_receipt(&mut y, site, &ids, workers);
    let expected = ids.iter().map(|&i| (i, 1)).collect::<Vec<_>>();
    let fits = usize::from(target != "upright_a");
    let job = (parent, site, stock, y.slots[target]);
    check(&y, job, &expected, &joints, fits, 0);
    if target == "s2" {
        use super::super::member_bay::proposal;
        use replica::effects::{Body, Change, Effect};

        // #8233. Match the two proposals to the real opener and the crew that fitted this sheet.
        let (copy, _) = served_copy(&y.w);
        let t = copy.tree();
        let n = t.node(t.handle(parent).unwrap()).unwrap();
        let members = Node::from_fields(n.fields()).unwrap().members;
        let m = &members[0];
        let by = (Actor::Soul(m.soul), Cause::Intent(m.intent));
        let (_, child) = super::super::member_steps::tracks(&y.w, stock, by);
        let proposals = logged(&y.w)
            .into_iter()
            .flat_map(|p| p.effects)
            .filter(|e| {
                e.events
                    .iter()
                    .flatten()
                    .any(|v| v.name.as_str() == "souls:activity-proposed")
            })
            .collect::<Vec<_>>();
        let [opening, working] = proposals.as_slice() else {
            panic!("one parent, one child")
        };
        let ids = (site, parent, y.w.ground);
        let audit = |e: &Effect, opener, entries: &[u64]| {
            proposal(e, n.kind(), ids, (opener, entries), &members)
        };
        let opener = y.hands[workers].soul;
        assert_eq!(audit(opening, opener, &receipt).unwrap().0, parent);
        assert_eq!(audit(working, opener, &receipt), Some((child, m.intent)));
        assert!(audit(opening, m.soul, &receipt).is_none());
        assert!(audit(opening, opener, &[]).is_none());
        let mut wrong = working.clone();
        wrong.envelope.cause = Cause::Intent(members[1].intent);
        assert!(audit(&wrong, opener, &receipt).is_none());
        let mut wrong = working.clone();
        wrong.envelope.actor = Actor::Soul(opener);
        assert!(audit(&wrong, opener, &receipt).is_none());
        let mut wrong = opening.clone();
        wrong.envelope.node = parent;
        assert!(audit(&wrong, opener, &receipt).is_none());
        let mut wrong = working.clone();
        let Body::Changes(changes) = &mut wrong.body else {
            panic!()
        };
        let Change::Create { node, .. } = &mut changes[0].change else {
            panic!()
        };
        *node = parent;
        assert!(audit(&wrong, opener, &receipt).is_none());
    }
}

#[test]
fn member_two_by_four() {
    run("ms-j1", "j1", 4_700, J1_Z, 2);
}

#[test]
fn member_sheet() {
    run("ms-s1", "s1", 4_700, S1_Z, 2);
}

#[test]
fn member_bay_final_sheet_with_four_joins() {
    run("ms-s2", "s2", 7_500, 2_707, 4);
}

#[test]
fn member_frame_laid_then_raised() {
    run("ms-raise", "upright_a", -3_200, -1_508, 2);
}

#[test]
fn member_frame_restarts_after_the_lay_without_another_join() {
    let (mut y, site, stock, joints) =
        prepared("ms-lay-resume", "upright_a", -3_200, -1_508, 2, None, false);
    let parent = join(&mut y, site, &[0, 1], 2);
    until(&y.w, || {
        phase(&y.w, stock, "souls:set-down") && where_is(&y.w, stock).0 == Some(y.w.ground)
    });
    assert!(!phase(&y.w, stock, "souls:raise"));
    let at = where_is(&y.w, stock);
    assert_eq!((at.0, at.1), (Some(y.w.ground), None));
    assert!(super::super::member_unloaded::flat(at.2, y.at(0, -1_508)) <= skills::route::AT_SPOT);
    let tick = world_tick(&y.w);
    y._s.child.kill().unwrap();
    y._s.child.wait().unwrap();
    // What the restart starts from: the stopped world's log, with the frame laid.
    let (mut copy, _) = served_copy(&y.w);
    let stopped = logged(&y.w).len();
    assert_eq!(place_in(copy.tree(), y.w.ground, stock), at);
    // A restarted test clock has already passed tick zero. As in the held-crew
    // restart control, exercise ordinary startup, with no new commands.
    y._s = restart_on_time(&y.w, tick);
    y._s.line("listening ", 120);
    // The restarted world runs on from here (#8268): until it is stopped again, read only what stays true once it is.
    let start = Instant::now();
    while !phase(&y.w, stock, "souls:raised") {
        assert!(start.elapsed() < Duration::from_secs(60));
        std::thread::sleep(Duration::from_millis(100));
    }
    y._s.child.kill().unwrap();
    y._s.child.wait().unwrap();
    // It found the frame where it was laid: the first move its log gives the frame is into its crew's hands.
    let moved = logged(&y.w)[stopped..]
        .iter()
        .find_map(|part| {
            copy.apply(part).unwrap();
            let now = place_in(copy.tree(), y.w.ground, stock);
            (now != at).then_some(now)
        })
        .expect("the frame is taken up");
    let t = copy.tree();
    let crew = t.node(t.handle(moved.0.unwrap()).unwrap()).unwrap();
    assert!(crew.kind().as_str().starts_with("mars:carry_activity@"));
    assert_eq!(where_is(&y.w, stock).0, Some(site));
    let job = (parent, site, stock, y.slots["upright_a"]);
    check(&y, job, &[(0, 1), (1, 1)], &joints, 0, 0);
}

/// #8268: world `w`, stopped on the test clock at `tick`, served again on the machine's clock as a prompt restart
/// finds it: the clock reads the end of that tick, so the world catches up only its own start-up. The test clock's
/// world time is real time from the epoch; on the machine's clock as it is, the world would find itself decades
/// behind and run its ticks back to back, which a world's off-clock work (a part's maps) does not keep up with
/// (#8305). A debug build's world reads the step (`WORLDD_TEST_CLOCK_STEP`).
pub(crate) fn restart_on_time(w: &Seeded, tick: i64) -> Served {
    restart_on_time_as(w, tick, &[])
}

/// [`restart_on_time`] with more of its environment set.
pub(crate) fn restart_on_time_as(w: &Seeded, tick: i64, envs: &[(&str, &str)]) -> Served {
    let step = w.dir.with_file_name("clock-step");
    let real = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    let real = i64::try_from(real.as_micros()).unwrap();
    std::fs::write(&step, ((tick + 1) * TICK_US - real).to_string()).unwrap();
    let mut env = envs.to_vec();
    env.push(("WORLDD_TEST_CLOCK_STEP", step.to_str().unwrap()));
    serve_env(w, &w.dir.with_file_name("r"), None, &env)
}

pub(crate) fn reason(w: &Seeded, name: &str) -> Option<(Id, String)> {
    logged(w).iter().flat_map(|p| &p.effects).find_map(|e| {
        let v = e.events.iter().flatten().find(|v| {
            v.name.as_str() == "souls:member-waiting"
                && v.fields[&2] == Value::Bytes(name.as_bytes().to_vec())
        })?;
        assert_eq!(
            (e.envelope.actor, e.envelope.cause),
            (Actor::World, Cause::World)
        );
        let Value::Bytes(bytes) = &v.fields[&3] else {
            panic!()
        };
        Some((
            replica::effects::read_id(&v.fields[&1]).unwrap(),
            String::from_utf8(bytes.clone()).unwrap(),
        ))
    })
}

#[test]
fn signed_foot_outside_the_native_raise_waits_before_walking() {
    let (mut y, site, stock, _) =
        prepared("ms-foot", "upright_a", -3200, -1508, 2, Some(-300), false);
    let parent = join(&mut y, site, &[0, 1], 2);
    let why = || reason(&y.w, "raise.not-at-slot");
    until(&y.w, || why().is_some());
    assert_eq!(why().unwrap().0, parent);
    assert!(phase(&y.w, stock, "souls:lift"));
    assert!(!phase(&y.w, stock, "souls:set-down"));
}

/// #9306: these two obstructed routes both stop with just 11.5 mm of the
/// sheet over the edge of the low beam. It must move clear before descending.
fn sheet_down_clear(w: &Seeded, stock: Id) {
    use replica::effects::{Body, Change};
    let crew = where_carried(w, stock, "souls:set-down");
    let start = Vec3::new(
        (testworld::SITE_X + 1500) * 1000,
        0,
        (testworld::YARD_Z + 607) * 1000,
    );
    let edge = testworld::SITE_X * 1000 + 597_000;
    let west = |p: Vec3| p.x - 914_500;
    assert_eq!(edge - west(start), 11_500);
    let (_, _, end) = where_is(w, stock);
    assert!(west(end) > edge && end.y == 0, "landed {end:?}");
    assert!(
        i128::from(end.x - start.x).pow(2) + i128::from(end.z - start.z).pow(2)
            <= 100_000_i128.pow(2)
    );
    let mut lowering = false;
    let mut path = Vec::new();
    for p in logged(w) {
        for e in p.effects {
            lowering |= e.events.iter().flatten().any(|ev| {
                ev.name.as_str() == "souls:carry-track"
                    && ev.fields[&2] == stock.to_value()
                    && matches!(&ev.fields[&3],Value::Text(t) if t.as_str()=="souls:set-down")
            });
            if lowering && let Body::Changes(cs) = e.body {
                for c in cs {
                    if let Change::Motion(m) = c.change
                        && m.node == crew
                    {
                        path.push(m.pose.position);
                    }
                }
            }
        }
    }
    println!("sheet {start:?} to {end:?}, {} samples", path.len());
    assert!(path.len() >= 12, "a lowering track");
    let mut prev = Vec3::new(start.x, 1_050_500, start.z);
    for p in path {
        assert!(p.y <= prev.y && p.y >= 0);
        assert!(
            i128::from(p.x - prev.x).pow(2)
                + i128::from(p.z - prev.z).pow(2)
                + i128::from(p.y - prev.y).pow(2)
                <= 60_000_i128.pow(2),
            "{prev:?} to {p:?}"
        );
        if p.y < 1_050_500 {
            assert_eq!((p.x, p.z), (end.x, end.z), "down before clear");
        }
        prev = p;
    }
    assert_eq!(prev, end);
}

#[test]
fn a_seated_beam_blocks_the_rear_sheet_worker() {
    by_themselves();
    let (mut y, site, stock, _) = prepare_in(
        "ms-held",
        "s2",
        (1500, 607),
        4,
        None,
        false,
        Layout::TwoPosts,
    );
    closing::frames(&y, site, 2);
    let parent = join(&mut y, site, &[0, 1, 2, 3], 4);
    let w = &y.w;
    // #6034: its way is asked before it walks: with no room for the rear worker past the seated beam it is not sent
    // there. It sets the sheet down where it was lifted, says who and what, and does not lift it again for that place.
    let blocked = || reason(w, "carry-load-blocked");
    until(w, || {
        blocked().is_some() && phase(w, stock, "souls:set-down")
    });
    let (_, detail) = blocked().unwrap();
    let beam = in_slot(served_copy(w).0.tree(), site, y.slots["beam_low_r"]).unwrap();
    let rear = body_of(w, y.hands[1].soul);
    let said = replica::world_model::show;
    let said = format!(
        "{} would walk into {}, seated in {}",
        said(rear),
        said(beam),
        said(site)
    );
    assert!(detail.contains(&said), "{detail}");
    assert!(reason(w, "souls:crew-held-up").is_none());
    until(w, || where_is(w, stock).0 == Some(w.ground));
    let lifts = || lifted(w, stock);
    let before = lifts();
    pass(w, Duration::from_secs(90));
    assert_eq!(lifts(), before, "it is not lifted again for that place");
    assert!(!phase(w, stock, "souls:fit"));
    sheet_down_clear(w, stock);
    y.leave(1, parent);
    assert_eq!(tree_members(&y.w, parent), Some(3));
    let t = served_copy(&y.w).0;
    assert_eq!(in_slot(t.tree(), site, y.slots["s2"]), None);
}

/// #9201: a joined crew that is on its way when a seated part holds it up gives that walk up, sets its part down and has
/// the place passed over; a member may leave. A crew's way is judged before it sets off (#6034), so none is sent into a
/// seated part any more: this world sends its crews straight, as one whose way thread has ended does.
#[test]
fn a_walk_held_up_by_a_seated_beam_is_given_up() {
    let (mut y, site, stock, _) = prepare_in(
        "ms-held-straight",
        "s2",
        (1500, 607),
        4,
        None,
        false,
        Layout::SentStraight,
    );
    closing::frames(&y, site, 2);
    let parent = join(&mut y, site, &[0, 1, 2, 3], 4);
    let w = &y.w;
    let blocked = || reason(w, "souls:crew-held-up");
    until(w, || blocked().is_some());
    let (child, detail) = blocked().unwrap();
    let beam = in_slot(served_copy(w).0.tree(), site, y.slots["beam_low_r"]).unwrap();
    let ms = [0, 1].map(|i| body_of(w, y.hands[i].soul));
    for id in [ms[1], beam] {
        assert!(detail.contains(&replica::world_model::show(id)), "{detail}");
    }
    let feet = ms.map(|id| body_at(w, id));
    pass(w, Duration::from_secs(1));
    assert_eq!(feet, ms.map(|id| body_at(w, id)));
    // #9201: a walk held up by a seated part is given up, not held without an end. Nobody commands a joined crew
    // round it, so the world sets the sheet down where the crew stands and passes its place over, saying the same
    // member and beam; the sheet is never fitted through the beam.
    assert_eq!(child, where_carried(w, stock, "souls:lift"));
    assert!(phase(w, stock, "souls:set-down"));
    // Its set-down has begun: it lies there once that is over, however the second above fell in it.
    let from = world_tick(w);
    let longest = sim::activity::carry::HOIST_TICK * sim::activity::carry::HOIST_MOST;
    while where_is(w, stock).0 != Some(w.ground) {
        let lowered = world_since(w, from);
        assert!(
            lowered <= Duration::from_micros(longest as u64),
            "{lowered:?}"
        );
        pass(w, Duration::from_millis(50));
    }
    println!(
        "held up: down {:?} later than looked for",
        world_since(w, from)
    );
    let over = passed_over(w, "souls:crew-held-up").expect("the place is passed over");
    for id in [ms[1], beam] {
        assert!(over.contains(&replica::world_model::show(id)), "{over}");
    }
    assert!(!phase(w, stock, "souls:fit"));
    sheet_down_clear(w, stock);
    y.leave(1, parent);
    assert_eq!(tree_members(&y.w, parent), Some(3));
    let t = served_copy(&y.w).0;
    assert_eq!(in_slot(t.tree(), site, y.slots["s2"]), None);
}

#[test]
fn private_stock_is_not_assigned() {
    let (mut y, site, stock, _) = prepared("ms-private", "upright_a", -3200, -1508, 2, None, true);
    let parent = join(&mut y, site, &[0, 1], 2);
    until(&y.w, || reason(&y.w, "object.private").is_some());
    let why = reason(&y.w, "object.private");
    assert_eq!(why, Some((parent, String::new())));
    assert_eq!(where_is(&y.w, stock).0, Some(y.w.ground));
    assert!(!phase(&y.w, stock, "souls:lift"));
}

/// Up to four minutes of the world's time until `stock` is seated in `slot`: whether it is.
fn seated_in(y: &Yard, site: Id, slot: u64, stock: Id) -> bool {
    let seated = || in_slot(served_copy(&y.w).0.tree(), site, slot) == Some(stock);
    for _ in 0..48 {
        if seated() {
            return true;
        }
        pass(&y.w, Duration::from_secs(5));
    }
    seated()
}

/// The last thing a build said under `name` of a place it passes over.
pub(super) fn passed_over(w: &Seeded, name: &str) -> Option<String> {
    let parts = logged(w);
    let events = parts.iter().flat_map(|p| &p.effects);
    events
        .flat_map(|e| e.events.iter().flatten())
        .filter(|v| {
            v.name.as_str() == "souls:member-waiting"
                && v.fields[&2] == Value::Bytes(name.as_bytes().to_vec())
        })
        .filter_map(|v| match &v.fields[&3] {
            Value::Bytes(b) => String::from_utf8(b.clone()).ok(),
            _ => None,
        })
        .rfind(|words| words.contains("is passed over"))
}

/// Whether log parts `parts` have build `parent` say it waits for something.
fn waits_said(parts: &[replica::effects::Part], parent: Id) -> bool {
    let events = parts.iter().flat_map(|p| &p.effects);
    events.flat_map(|e| e.events.iter().flatten()).any(|v| {
        v.name.as_str() == "souls:member-waiting"
            && v.fields[&1] == parent.to_value()
            && v.fields[&2] != Value::Bytes(Vec::new())
    })
}

/// `workers` Souls have joined the build of a bay that lacks its second sheet alone, `dancer` among them, who dances
/// from then on: the sheet comes into its place. The yard, the bay, the build, its members' bodies and where they stood
/// then.
fn last_sheet_in(
    tag: &str,
    workers: usize,
    dancer: Option<usize>,
) -> (Yard, Id, Id, Vec<Id>, Vec<Vec3>) {
    let loose = (7_500, 2_707);
    let (mut y, site, stock, _) =
        prepare_in(tag, "s2", loose, workers, None, false, Layout::LastPart);
    let all: Vec<usize> = (0..workers).collect();
    let parent = join(&mut y, site, &all, workers);
    let bodies: Vec<Id> = all
        .iter()
        .map(|&i| body_of(&y.w, y.hands[i].soul))
        .collect();
    if let Some(i) = dancer {
        y.hands[i].send("eden:dance", bodies[i], BTreeMap::new());
    }
    let from = world_tick(&y.w);
    while in_slot(served_copy(&y.w).0.tree(), site, y.slots["s2"]) != Some(stock) {
        assert!(world_since(&y.w, from) < Duration::from_secs(90));
        pass(&y.w, Duration::from_millis(250));
    }
    let stood = bodies.iter().map(|b| body_at(&y.w, *b)).collect();
    (y, site, parent, bodies, stood)
}

/// Lets the world go on until `body` is 200 mm from where it `stood`, 5 s at most.
fn until_off(w: &Seeded, body: Id, stood: Vec3) {
    let from = world_tick(w);
    while super::super::member_unloaded::flat(body_at(w, body), stood) < 200_000
        && world_since(w, from) < Duration::from_secs(5)
    {
        pass(w, Duration::from_millis(50));
    }
}

/// #6499: a build whose last place is filled is finished: it waits for nobody, also when a member has left it and after
/// a restart. Its members stand back from it, one who leaves on the way too; one who is given something else to do does
/// that and is not fetched back. A restart sends nobody anywhere.
#[test]
fn i6499_a_finished_build_waits_for_nobody_and_its_members_stand_back_once() {
    let (mut y, site, parent, four, stood) = last_sheet_in("i6499-end", 4, None);
    let seated = logged(&y.w).len();
    until_off(&y.w, four[1], stood[1]);
    y.leave(1, parent);
    y.walk(&[(2, (5_000, 5_000))], "Soul 3 to a place of its own");
    pass(&y.w, Duration::from_secs(10));
    let waits = |w: &Seeded| {
        let (copy, _) = served_copy(w);
        let t = copy.tree();
        let n = t.node(t.handle(parent).unwrap()).unwrap();
        assert_eq!(Node::from_fields(n.fields()).unwrap().members.len(), 3);
        let wait = n.fields().get(&sim::activity::F_MEMBER_WAIT);
        wait.is_some_and(|v| !matches!(v, Value::Map(m) if m.is_empty()))
    };
    assert!(
        !waits(&y.w) && !waits_said(&logged(&y.w)[seated..], parent),
        "the finished build says it waits"
    );
    super::super::member_bay::stood_back(&y.w, site, &[four[0], four[1], four[3]]);
    let far = |a, b| super::super::member_unloaded::flat(a, b);
    for i in [0, 1] {
        let now = body_at(&y.w, four[i]);
        assert!(far(stood[i], now) > 500_000, "{:?} {now:?}", stood[i]);
    }
    let own = body_at(&y.w, four[2]);
    assert!(far(own, y.at(5_000, 5_000)) <= skills::route::AT_SPOT);
    let places = |w: &Seeded| -> Vec<Vec3> { four.iter().map(|b| body_at(w, *b)).collect() };
    let (tick, before) = (world_tick(&y.w), places(&y.w));
    y._s.child.kill().unwrap();
    y._s.child.wait().unwrap();
    let stopped = logged(&y.w).len();
    y._s = restart_on_time(&y.w, tick);
    y._s.line("listening ", 120);
    std::thread::sleep(Duration::from_secs(5));
    y._s.child.kill().unwrap();
    y._s.child.wait().unwrap();
    assert!(!waits(&y.w) && !waits_said(&logged(&y.w)[stopped..], parent));
    assert_eq!(before, places(&y.w), "nobody is sent on");
}

/// #6499: an act of its Soul's own ends a member's step back from a finished build and is not ended by it: a bow made on
/// the way, and a dance held since before.
#[test]
fn i6499_a_step_back_gives_way_to_an_act_of_its_souls_own() {
    let (mut y, site, _, three, stood) = last_sheet_in("i6499-act", 3, Some(2));
    let far = |a, b| super::super::member_unloaded::flat(a, b);
    until_off(&y.w, three[0], stood[0]);
    let bow = y.hands[0].act("eden:bow", three[0], BTreeMap::new());
    assert_eq!(bow.kind, 1, "the bow is made: {bow:?}");
    let bowed = body_at(&y.w, three[0]);
    let off = far(stood[0], bowed);
    assert!((200_000..1_200_000).contains(&off), "on the way: {off}");
    pass(&y.w, Duration::from_secs(10));
    super::super::member_bay::stood_back(&y.w, site, &three[1..2]);
    // The dance goes on until its Soul's next act.
    y.hands[2].send("eden:wave", three[2], BTreeMap::new());
    let dance = socket_end(&mut y.hands[2].s);
    let walked_on = body_at(&y.w, three[0]) != bowed;
    assert_eq!((walked_on, dance.reason.as_str()), (false, "left"));
}

/// #9201: a body that is not of the crew stands beside where the crew's walk ends, so that the leader comes no nearer.
/// The crew says so after 10 s with its sheet held; after 30 s the world sets the sheet down once and passes its place
/// over until the body named has moved, which nobody makes it do: it is asked to make room and says that it stays, and the
/// build says that too (#11082). (That the sheet is seated afterwards is not asserted.)
#[test]
fn i9201_a_body_by_the_end_of_a_crews_walk_is_named_and_its_place_passed_over() {
    let (mut y, site, stock, _) = prepared("i9201-end", "s1", 4_700, S1_Z, 2, None, false);
    y.walk(&[(2, (2_369, -1_112))], "Soul 3 beside where the walk ends");
    let three = body_of(&y.w, y.w.souls[2]);
    let stood = body_at(&y.w, three);
    let build = join(&mut y, site, &[0, 1], 2);
    until(&y.w, || reason(&y.w, "member.crew-held-up").is_some());
    let (_, said) = reason(&y.w, "member.crew-held-up").unwrap();
    assert!(said.contains("has come no nearer for 10 s"), "{said}");
    let who = replica::world_model::show(three);
    let asked = format!("{who} was asked to make room");
    assert!(said.contains(&asked), "{said}");
    assert!(!phase(&y.w, stock, "souls:set-down"), "still held");
    super::super::member_wait::says_it_stays(&mut y.hands[2], build, "i9201-end");
    until(&y.w, || passed_over(&y.w, "member.crew-held-up").is_some());
    let words = passed_over(&y.w, "member.crew-held-up").unwrap();
    assert!(
        words.contains(&format!("is passed over until {who} has moved")),
        "{words}"
    );
    assert!(words.contains("has come no nearer for 30 s"), "{words}");
    let stays = format!("{who} says that it stays.");
    assert!(words.contains(&stays), "{words}");
    assert!(phase(&y.w, stock, "souls:set-down"));
    until(&y.w, || where_is(&y.w, stock).0 == Some(y.w.ground));
    assert_eq!(body_at(&y.w, three), stood, "nobody moves it");
}

/// #8774: a joined member who idles on the loose sheet its build is about to take is walked off it, with no command of
/// its own, and the build takes the sheet and seats it. The take alone is refused `part.stood-on`: the build would
/// wait for one who was told to decide nothing.
#[test]
fn i8774_an_idle_member_on_the_sheet_its_build_takes_is_walked_off_it() {
    let (mut y, site, stock, _) = prepared("i8774-idle", "s1", 4_700, S1_Z, 3, None, false);
    y.walk(
        &[(2, (4_700, S1_Z))],
        "Soul 3 to the ground under the sheet",
    );
    let three = body_of(&y.w, y.w.souls[2]);
    let stood = body_at(&y.w, three);
    let _ = join(&mut y, site, &[0, 1, 2], 3);
    let asked = y.hands[2].sequence;
    let seated = seated_in(&y, site, y.slots["s1"], stock);
    let (end, why) = (body_at(&y.w, three), reason(&y.w, "part.stood-on"));
    println!("#8774 idle member: seated {seated}, from {stood:?} to {end:?}, said {why:?}");
    assert!(seated, "the sheet is seated");
    let off = super::super::member_unloaded::flat(end, stood);
    assert!(off > 600_000, "it walked off: {end:?}");
    assert_eq!(y.hands[2].sequence, asked, "with no command of its own");
    assert!(phase(&y.w, stock, "souls:lift"), "the sheet was lifted");
    assert_eq!(why, None, "the build never waited for it");
}

/// #8774: somebody who did not join stands on the sheet: the build says who and passes the place over, the sheet stays,
/// and once that one has walked off the build takes the sheet and seats it.
#[test]
fn i8774_a_stranger_on_the_sheet_is_named_and_the_build_goes_on_once_it_is_off() {
    let (mut y, site, stock, _) = prepared("i8774-stranger", "s1", 4_700, S1_Z, 2, None, false);
    y.walk(
        &[(2, (4_700, S1_Z))],
        "Soul 3 to the ground under the sheet",
    );
    let three = body_of(&y.w, y.w.souls[2]);
    let stood = body_at(&y.w, three);
    let parent = join(&mut y, site, &[0, 1], 2);
    until(&y.w, || passed_over(&y.w, "part.stood-on").is_some());
    pass(&y.w, Duration::from_secs(10));
    let (on, first) = reason(&y.w, "part.stood-on").unwrap();
    let words = passed_over(&y.w, "part.stood-on").unwrap();
    println!("#8774 stranger: first {first}; then {words}");
    assert!(
        !first.contains("passed over"),
        "given time to go by: {first}"
    );
    assert!(!words.contains("next: "), "nobody is asked: {words}");
    assert_eq!(on, parent, "said on the build");
    let who = replica::world_model::show(three);
    assert!(
        words.contains(&format!("is passed over until {who} has moved")),
        "{words}"
    );
    assert!(words.contains(&format!("{who} is on ")), "{words}");
    assert_eq!(where_is(&y.w, stock).0, Some(y.w.ground), "the sheet stays");
    assert_eq!(body_at(&y.w, three), stood, "nobody moves the stranger");
    y.walk(&[(2, (4_700, S1_Z - 4_000))], "Soul 3 off the sheet");
    assert!(
        seated_in(&y, site, y.slots["s1"], stock),
        "seated once it is off"
    );
}

/// #9201: a body that is not of the crew stands in the way of a joined crew's walk. The crew holds its sheet and says
/// who is in its way; nothing is set down. The body goes by 5 s later, the crew walks on with no join or command, and
/// the sheet is seated, never having been set down.
#[test]
fn i9201_a_crew_held_up_by_a_passer_by_holds_and_goes_on_once_it_has_gone_by() {
    let (mut y, site, stock, _) = prepared("i9201-passer", "s1", 4_700, S1_Z, 2, None, false);
    y.walk(&[(2, (2_400, S1_Z))], "Soul 3 into the crew's way");
    let three = body_of(&y.w, y.w.souls[2]);
    let stood = body_at(&y.w, three);
    let parent = join(&mut y, site, &[0, 1], 2);
    until(&y.w, || reason(&y.w, "souls:crew-held-up").is_some());
    let (child, said) = reason(&y.w, "souls:crew-held-up").unwrap();
    println!("#9201 passer-by: {said}");
    let who = replica::world_model::show(three);
    assert!(said.contains(&format!("in its way: {who}")), "{said}");
    assert_ne!(child, parent, "said on the crew that carries");
    pass(&y.w, Duration::from_secs(5));
    assert_eq!(body_at(&y.w, three), stood, "nobody moves the passer-by");
    assert_eq!(where_is(&y.w, stock).0, Some(child), "still carried");
    assert!(!phase(&y.w, stock, "souls:set-down"));
    let asked = [0, 1].map(|i| y.hands[i].sequence);
    y.walk(&[(2, (2_400, S1_Z - 4_000))], "Soul 3 goes by");
    assert!(
        seated_in(&y, site, y.slots["s1"], stock),
        "seated once it has gone by"
    );
    assert!(!phase(&y.w, stock, "souls:set-down"), "never set down");
    assert!(passed_over(&y.w, "souls:crew-held-up").is_none());
    assert_eq!(
        [0, 1].map(|i| y.hands[i].sequence),
        asked,
        "with no command"
    );
}

/// The #9201 walk given up with a loose joist under just one edge of the sheet.
/// Its crew waits by name, keeps holding and can set down when the joist goes.
#[test]
fn i9306_a_stopped_walk_waits_for_support_and_tries_again_when_the_joist_goes() {
    let (mut y, site, stock, _) = prepared("i9306-stays", "s1", 4_700, S1_Z, 2, None, false);
    y.walk(&[(2, (2_400, S1_Z))], "Soul 3 into the crew's way");
    let parent = join(&mut y, site, &[0, 1], 2);
    until(&y.w, || reason(&y.w, "souls:crew-held-up").is_some());
    let (crew, _) = reason(&y.w, "souls:crew-held-up").unwrap();
    let [a, b] = [0, 1].map(|i| body_at(&y.w, body_of(&y.w, y.w.souls[i])));
    let spot = Vec3::new((a.x + b.x) / 2, 0, (a.z + b.z) / 2 + 300_000);
    let (_, rules) = served_copy(&y.w);
    let kind = rules
        .kinds
        .keys()
        .find(|k| replica::world_model::plain(k) == "mars:two_by_four")
        .unwrap();
    let place = Op::Place {
        name: 1,
        kind: Name::new(kind).unwrap(),
        parent: Ref::Node(y.w.ground),
        at: Spot {
            slot: None,
            position: spot,
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: y.w.ground,
                height: 0,
            },
        },
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let socket = y.w.dir.with_file_name("s");
    let edit = |op| super::super::member_wait::edit_more(&y.w, &socket, creator(0xe3), &[op]);
    edit(place);
    let (copy, _) = served_copy(&y.w);
    let t = copy.tree();
    let joist = t
        .children(t.handle(y.w.ground).unwrap())
        .unwrap()
        .iter()
        .filter_map(|h| t.node(*h))
        .find(|n| n.kind().as_str() == kind && where_is(&y.w, n.id()).2 == spot)
        .unwrap()
        .id();
    pass(&y.w, Duration::from_secs(14));
    let why = reason(&y.w, "carry.unbalanced");
    println!(
        "#9306 sides {a:?} {b:?}, joist {spot:?}, build {parent:?}, crew {crew:?}, held {:?}, refusal {why:?}",
        where_is(&y.w, stock)
    );
    let (on, detail) = why.unwrap();
    assert_eq!(on, parent);
    assert!(
        detail.contains("will try again") && !detail.contains("next: "),
        "{detail}"
    );
    assert_eq!(where_is(&y.w, stock).0, Some(crew));
    assert!(!phase(&y.w, stock, "souls:set-down"));
    edit(Op::Remove {
        node: Ref::Node(joist),
    });
    until(&y.w, || where_is(&y.w, stock).0 == Some(y.w.ground));
    assert!(phase(&y.w, stock, "souls:set-down"));
    assert!(passed_over(&y.w, "souls:crew-held-up").is_some());
}

/// #9242: what the builds of the yard have said they wait for, in order.
fn build_words(y: &Yard) -> Vec<String> {
    let log = logged(&y.w);
    let events = (log.iter().flat_map(|p| &p.effects))
        .flat_map(|e| e.events.iter().flatten())
        .filter(|ev| ev.name.as_str() == "souls:member-waiting");
    events
        .filter_map(|ev| match (ev.fields.get(&2), ev.fields.get(&3)) {
            (Some(Value::Bytes(n)), Some(Value::Bytes(w))) => {
                let [n, w] = [n, w].map(|v| String::from_utf8_lossy(v).into_owned());
                Some(format!("{n}: {w}"))
            }
            _ => None,
        })
        .collect()
}

/// #9242: two hold a frame that cannot go on, for somebody stands in its way, and that would tip if it were put down, for
/// a stud lies under one end of it. `up` of their ways aside are given up at their first step. Whoever stands in the way
/// stays until `done`, and says so once it is asked to make room (#11082). The yard, the site, the frame, and what the
/// build said meanwhile, in order.
fn held_over_a_stud(
    tag: &str,
    up: &'static str,
    done: impl Fn(&Yard, Id, &[String]) -> bool,
) -> (Yard, Id, Id, Vec<String>) {
    let layout = Layout::AsidesUp(up);
    let from = (-3_200, -1_508);
    let (mut y, site, stock, _) = prepare_in(tag, "upright_a", from, 3, None, false, layout);
    // The frame lies 3,658 mm along z from its foot, held at both ends, and is carried 3.2 m along x.
    y.walk(
        &[(2, (-1_600, -1_500)), (3, (-1_600, -5_150))],
        "two into the frame's way",
    );
    let build = join(&mut y, site, &[0, 1], 2);
    until(&y.w, || reason(&y.w, "member.crew-held-up").is_some());
    let [a, b] = [0, 1].map(|i| body_at(&y.w, body_of(&y.w, y.w.souls[i])));
    let (_, rules) = served_copy(&y.w);
    let spot = (
        (a.x + b.x) / 2_000,
        (a.z + b.z) / 2_000 + if a.z > b.z { 900 } else { -900 },
    );
    println!("#9242 {tag}: the crew stands at {a:?} and {b:?}, the stud goes to {spot:?} mm");
    let at = (spot.0 * 1000, spot.1 * 1000);
    let stud = on_ground(&y.w, &rules, "mars:two_by_four", at);
    let socket = y.w.dir.with_file_name("s");
    super::super::member_wait::edit_more(&y.w, &socket, creator(0xe3), &[stud]);
    let held = world_tick(&y.w);
    let mut said = 0;
    loop {
        let words = build_words(&y);
        for line in &words[said..] {
            println!("#9242 {tag}: {:?}: {line}", world_since(&y.w, held));
        }
        said = words.len();
        if done(&y, stock, &words) {
            return (y, site, stock, words);
        }
        for k in [2, 3] {
            let who = replica::world_model::show(body_of(&y.w, y.w.souls[k]));
            let asked = format!("{who} was asked to make room and");
            if words.last().is_some_and(|w| w.contains(&asked)) {
                super::super::member_wait::says_it_stays(&mut y.hands[k], build, tag);
            }
        }
        assert!(
            world_since(&y.w, held) < Duration::from_secs(150),
            "{tag}: {words:#?}"
        );
        pass(&y.w, Duration::from_secs(1));
    }
}

/// Where the two of [`held_over_a_stud`] go in the end.
const CLEAR: [(usize, (i64, i64)); 2] = [(2, (-1_600, 2_000)), (3, (-1_600, -7_400))];

/// How often a build has said that its part is carried aside.
fn asides(words: &[String]) -> usize {
    let aside = |w: &&String| w.contains(" mm aside and sets it down there");
    words.iter().filter(aside).count()
}

/// #9242: a way aside that is given up is not the last: the crew takes another, puts its frame down there and has its
/// hands free. Once whoever was in the way has gone, the frame is seated.
#[test]
fn i9242_a_way_aside_that_is_given_up_is_followed_by_another() {
    let down = |y: &Yard, stock: Id, _: &[String]| phase(&y.w, stock, "souls:released");
    let (mut y, site, stock, words) = held_over_a_stud("i9242-up-1", "1", down);
    assert!(asides(&words) >= 2, "{words:#?}");
    y.walk(&CLEAR, "the two go");
    assert!(seated_in(&y, site, y.slots["upright_a"], stock), "seated");
}

/// #9242: four ways aside are the most of one lift, so nobody is led to and fro for good. The crew then holds, as with
/// none, and once whoever was in the way has gone it walks on with its frame, never having put it down.
#[test]
fn i9242_a_crew_whose_ways_aside_are_used_up_walks_on_once_its_way_is_clear() {
    let used_up = |_: &Yard, _: Id, words: &[String]| asides(words) == 4;
    let (mut y, site, stock, _) = held_over_a_stud("i9242-up-4", "9", used_up);
    let count = |y: &Yard, what: &str| {
        let words = track_words(&y.w, 0, stock);
        words.iter().filter(|w| w.0 == what).count()
    };
    pass(&y.w, Duration::from_secs(20));
    let words = build_words(&y);
    println!("#9242 held on, saying {:?}", words.last());
    assert_eq!(asides(&words), 4, "no fifth way: {words:#?}");
    assert!(!phase(&y.w, stock, "souls:set-down"), "still held");
    y.walk(&CLEAR, "the two go");
    let seated = seated_in(&y, site, y.slots["upright_a"], stock);
    let words = build_words(&y);
    for line in &words[words.len().saturating_sub(6)..] {
        println!("#9242 once their way is clear: {line}");
    }
    assert!(seated, "held for good: {:?}", words.last());
    assert_eq!(count(&y, "souls:lifted"), 1, "never taken up again");
}

/// #9278. Only the bystander moves on request. The original crew lifts the same
/// part a second time and fits it without another set-down or a new command.
pub(super) fn recover_after(
    y: &mut Yard,
    (site, stock, slot): (Id, Id, u64),
    members: &[usize],
    away: (usize, (i64, i64)),
) {
    let orders = |y: &Yard| {
        members
            .iter()
            .map(|&i| y.hands[i].sequence)
            .collect::<Vec<_>>()
    };
    let asked = orders(y);
    assert!(phase(&y.w, stock, "souls:lifted"));
    assert!(phase(&y.w, stock, "souls:set-down"));
    assert!(!phase(&y.w, stock, "souls:fitted"));
    y.walk(&[away], "the bystander walks clear");
    let gone = world_tick(&y.w);
    let seated = seated_in(y, site, slot, stock);
    let log = logged(&y.w);
    let phases: Vec<_> = log
        .iter()
        .flat_map(|p| &p.effects)
        .flat_map(|e| e.events.iter().flatten())
        .filter(|ev| ev.name.as_str() == "souls:carry-track" && ev.fields[&2] == stock.to_value())
        .filter_map(|ev| match &ev.fields[&3] {
            Value::Text(t) => Some(t.as_str()),
            _ => None,
        })
        .collect();
    println!(
        "#9278 seated {seated} by {:?} after departure, {phases:?}",
        world_since(&y.w, gone)
    );
    assert!(seated, "the part is seated after the bystander leaves");
    let count = |name: &str| phases.iter().filter(|&&p| p == name).count();
    assert_eq!(count("souls:lifted"), 2);
    assert_eq!(count("souls:set-down"), 1);
    assert_eq!(count("souls:fitted"), 1);
    assert_eq!(orders(y), asked, "with no command or rejoin");
}

/// #9201: the same body stays. The crew holds for it 10 s and no longer: then the world sets the sheet down where the
/// crew stands and passes its place over, naming the body. Once the body leaves, the crew seats the sheet (#9278).
#[test]
fn i9201_a_body_that_stays_in_a_crews_way_has_the_sheet_set_down_after_10_s() {
    let (mut y, site, stock, _) = prepared("i9201-stays", "s1", 4_700, S1_Z, 2, None, false);
    y.walk(&[(2, (2_400, S1_Z))], "Soul 3 into the crew's way");
    let three = body_of(&y.w, y.w.souls[2]);
    let stood = body_at(&y.w, three);
    join(&mut y, site, &[0, 1], 2);
    until(&y.w, || reason(&y.w, "souls:crew-held-up").is_some());
    assert_eq!(
        in_slot(served_copy(&y.w).0.tree(), site, y.slots["s1"]),
        None
    );
    let held = world_tick(&y.w);
    pass(&y.w, Duration::from_secs(8));
    assert!(!phase(&y.w, stock, "souls:set-down"), "held for 8 s");
    until(&y.w, || phase(&y.w, stock, "souls:set-down"));
    let after = world_since(&y.w, held);
    println!("#9201 a body that stays: set down {after:?} after the walk was held up");
    assert!(after <= Duration::from_secs(12), "{after:?}");
    until(&y.w, || passed_over(&y.w, "souls:crew-held-up").is_some());
    let words = passed_over(&y.w, "souls:crew-held-up").unwrap();
    let who = replica::world_model::show(three);
    assert!(words.contains(&format!("in its way: {who}")), "{words}");
    assert_eq!(body_at(&y.w, three), stood, "nobody moves it");
    let slot = y.slots["s1"];
    recover_after(
        &mut y,
        (site, stock, slot),
        &[0, 1],
        (2, (2_400, S1_Z - 4_000)),
    );
}

/// #9242: a body of no build stands where the sheet's second carrier has to come, or half a metre to either side of
/// it, and stays. The leader is at its place, so no walk of its own is counted; the build still says within 10 s that
/// it waits and names who stands there. Soon after a minute the sheet is down or in its place: where the body stands under
/// it, its crew has carried it aside. The body is never moved, and once it has gone the sheet is seated.
#[test]
fn i9242_a_body_where_the_other_carrier_has_to_come_is_named_and_the_sheet_is_not_held_for_ever() {
    for (tag, dz) in [("there", 0), ("south", 500), ("north", -500)] {
        let tag = format!("i9242-{tag}");
        let (mut y, site, stock, _) = prepared(&tag, "s1", 4_700, S1_Z, 2, None, false);
        y.walk(&[(2, (1_105, -612 + dz))], "Soul 3 to where the walk ends");
        let who = replica::world_model::show(body_of(&y.w, y.w.souls[2]));
        join(&mut y, site, &[0, 1], 2);
        until(&y.w, || phase(&y.w, stock, "souls:lifted"));
        let lifted = world_tick(&y.w);
        let over = |y: &Yard| {
            phase(&y.w, stock, "souls:set-down")
                || in_slot(served_copy(&y.w).0.tree(), site, y.slots["s1"]) == Some(stock)
        };
        // All the build says from the lift on, each once, in order.
        let mut words: Vec<String> = Vec::new();
        let mut hear = |y: &Yard| {
            for ev in logged(&y.w)
                .iter()
                .flat_map(|p| &p.effects)
                .flat_map(|e| e.events.iter().flatten())
                .filter(|ev| ev.name.as_str() == "souls:member-waiting")
            {
                if let (Value::Bytes(n), Value::Bytes(w)) = (&ev.fields[&2], &ev.fields[&3]) {
                    let line = [n, w].map(|v| String::from_utf8_lossy(v).into_owned());
                    let line = line.join(": ");
                    if !words.contains(&line) {
                        println!("#9242 {tag}: {:?}: {line}", world_since(&y.w, lifted));
                        words.push(line);
                    }
                }
            }
            words.clone()
        };
        let stood = body_at(&y.w, body_of(&y.w, y.w.souls[2]));
        let (mut said, mut down) = (None, None);
        while down.is_none() {
            let since = world_since(&y.w, lifted);
            assert!(since <= Duration::from_secs(75), "{tag}: still held");
            if said.is_none() && hear(&y).iter().any(|w| w.contains(&who)) {
                said = Some(since);
            }
            if over(&y) {
                down = Some(since);
            }
            pass(&y.w, Duration::from_secs(1));
        }
        println!("#9242 {tag}: named {said:?}, over {down:?}");
        assert!(
            said.is_some_and(|t| t <= Duration::from_secs(12)),
            "{tag}: named {said:?}"
        );
        assert_eq!(body_at(&y.w, body_of(&y.w, y.w.souls[2])), stood);
        y.walk(&[(2, (1_105, -6_000))], "Soul 3 goes");
        let seated = seated_in(&y, site, y.slots["s1"], stock);
        hear(&y);
        assert!(seated, "{tag}: seated once Soul 3 has gone");
    }
}

/// #8774: a member of the build is on the sheet it is about to take and has an act of its own to finish, so it is not
/// walked off. The build does not wait for it: it says who is there, passes the place over for a minute and seats a
/// joist that has come meanwhile. Once the act is over the member is walked off and the sheet is seated.
#[test]
fn i8774_a_member_with_an_act_of_its_own_on_the_sheet_does_not_hold_up_the_other_places() {
    by_themselves();
    let (mut y, site, stock, _) = prepare_in(
        "i8774-busy",
        "s1",
        (4_700, S1_Z),
        3,
        None,
        false,
        Layout::JoistLater,
    );
    y.walk(
        &[(2, (4_700, S1_Z))],
        "Soul 3 to the ground under the sheet",
    );
    let three = body_of(&y.w, y.w.souls[2]);
    let stood = body_at(&y.w, three);
    let _ = join(&mut y, site, &[0, 1, 2], 3);
    y.hands[2].send(LONG_ACT.0, three, BTreeMap::new());
    let from = world_tick(&y.w);
    until(&y.w, || passed_over(&y.w, "part.stood-on").is_some());
    let words = passed_over(&y.w, "part.stood-on").unwrap();
    println!("#8774 busy member: {words}");
    let who = replica::world_model::show(three);
    assert!(
        words.contains("is passed over until a minute has passed"),
        "{words}"
    );
    assert!(words.contains(&format!("{who} is on ")), "{words}");
    // The joist comes.
    let (_, rules) = served_copy(&y.w);
    let kind = rules
        .kinds
        .keys()
        .find(|k| replica::world_model::plain(k) == "mars:two_by_four")
        .unwrap();
    let place = Op::Place {
        name: 1,
        kind: Name::new(kind).unwrap(),
        parent: Ref::Node(y.w.ground),
        at: Spot {
            slot: None,
            position: v3((y.x + 4_700) * 1000, 0, (y.z + 3_000) * 1000),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: y.w.ground,
                height: 0,
            },
        },
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let socket = y.w.dir.with_file_name("s");
    super::super::member_wait::edit_more(&y.w, &socket, creator(0xe3), &[place]);
    let joist = || in_slot(served_copy(&y.w).0.tree(), site, y.slots["j4"]);
    while joist().is_none() {
        assert!(
            world_since(&y.w, from) < Duration::from_secs(LONG_ACT.1 as u64),
            "the joist is seated while the act goes on"
        );
        pass(&y.w, Duration::from_secs(1));
    }
    assert_eq!(body_at(&y.w, three), stood, "it is not moved in its act");
    assert_eq!(where_is(&y.w, stock).0, Some(y.w.ground), "the sheet stays");
    let asked = y.hands[2].sequence;
    assert!(
        seated_in(&y, site, y.slots["s1"], stock),
        "the sheet is seated once its act is over"
    );
    let off = super::super::member_unloaded::flat(body_at(&y.w, three), stood);
    assert!(off > 600_000, "it walked off");
    assert_eq!(y.hands[2].sequence, asked, "with no command of its own");
}

/// #8143: somebody who did not join stands on the loose sheet nearest to its place. The build takes the other, on the far
/// side of the bay, no place is passed over for it, and the one who stands there is not moved.
#[test]
fn i8143_a_sheet_somebody_stands_on_is_left_for_another() {
    let (mut y, site, stock, _) = prepared("i8143-on", "s1", 4_700, S1_Z, 2, None, false);
    let (copy, _) = served_copy(&y.w);
    let loose = || {
        let (copy, _) = served_copy(&y.w);
        let t = copy.tree();
        let kind = t.node(t.handle(stock).unwrap()).unwrap().kind().clone();
        let on = t.children(t.handle(y.w.ground).unwrap()).unwrap();
        on.iter()
            .filter_map(|h| t.node(*h))
            .filter(|n| n.slot().is_none() && n.kind() == &kind)
            .map(|n| n.id())
            .collect::<Vec<_>>()
    };
    assert_eq!(loose(), [stock]);
    let t = copy.tree();
    let sheet = Op::Place {
        name: 1,
        kind: t.node(t.handle(stock).unwrap()).unwrap().kind().clone(),
        parent: Ref::Node(y.w.ground),
        at: Spot {
            slot: None,
            position: y.at(-4_900, S1_Z),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: y.w.ground,
                height: 0,
            },
        },
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let socket = y.w.dir.parent().unwrap().join("s");
    super::super::member_wait::edit_more(&y.w, &socket, creator(0xe3), &[sheet]);
    let other = loose().into_iter().find(|id| *id != stock).unwrap();
    y.walk(&[(2, (4_700, S1_Z))], "Soul 3 onto the nearer sheet");
    let three = body_of(&y.w, y.w.souls[2]);
    let stood = body_at(&y.w, three);
    join(&mut y, site, &[0, 1], 2);
    let slot = y.slots["s1"];
    until(&y.w, || {
        in_slot(served_copy(&y.w).0.tree(), site, slot).is_some()
    });
    let (copy, _) = served_copy(&y.w);
    assert_eq!(in_slot(copy.tree(), site, slot), Some(other));
    assert_eq!(where_is(&y.w, stock).0, Some(y.w.ground), "the sheet stays");
    assert_eq!(body_at(&y.w, three), stood, "nobody moves the one on it");
    for name in ["member.part-blocked", "part.stood-on"] {
        assert_eq!(reason(&y.w, name), None);
    }
}

mod closing {
    use super::super::super::member_unloaded::step_points;
    use super::*;

    pub(super) fn frames(y: &Yard, site: Id, rows: usize) {
        let (copy, _) = served_copy(&y.w);
        let tree = copy.tree();
        for slot in ["upright_a", "upright_b"] {
            let id = in_slot(tree, site, y.slots[slot]).unwrap();
            let frame = tree.node(tree.handle(id).unwrap()).unwrap();
            let Value::Array(solids) = &frame.fields()[&sim::ground::scene::F_SOLIDS] else {
                panic!()
            };
            assert_eq!(solids.len(), rows);
            if rows == 3 {
                assert_eq!(
                    solids[2],
                    Value::Array([0, 0, 534, 19, 0, 0, 3658].map(Value::Uint).to_vec())
                );
            }
        }
    }

    #[test]
    fn the_web_closes_the_original_sheet_pickup_before_lift() {
        let (mut y, site, stock, _) = prepared("ms-closed", "s2", 1500, 607, 4, None, false);
        frames(&y, site, 3);
        let parent = join(&mut y, site, &[0, 1, 2, 3], 4);
        let w = &y.w;
        let loose = where_is(w, stock);
        let refused = || reason(w, "member.place-unreachable");
        until(w, || refused().is_some() || phase(w, stock, "souls:lift"));
        assert_eq!(refused().unwrap().0, parent);
        let rear = body_of(w, y.hands[1].soul);
        assert!(step_points(w, rear).contains(&v3((y.x + 236) * 1000, 0, (y.z + 607) * 1000)));
        pass(w, Duration::from_secs(1));
        assert_eq!(where_is(w, stock), loose);
        assert!(!phase(w, stock, "souls:lift"));
        assert!(!phase(w, stock, "souls:fit"));
        assert!(reason(w, "souls:crew-held-up").is_none());
        assert_eq!(in_slot(served_copy(w).0.tree(), site, y.slots["s2"]), None);
    }

    /// #6034: straight to its place the rear worker would walk into the next bay's low beam. The way round it is found
    /// before anyone sets off: nobody is held up on the way and the sheet is seated.
    #[test]
    fn a_rear_worker_is_led_round_the_next_low_beam() {
        led_round("ms-neighbour", false);
    }

    /// The same, the world stopped with the crew on its way and served again. A load found riding at a restart is set
    /// down where it is, as ever; it is lifted once more, its way searched again from there, and seated with no further
    /// join.
    #[test]
    fn a_crew_led_round_a_beam_goes_on_after_a_restart() {
        led_round("ms-neighbour-restart", true);
    }

    fn led_round(tag: &str, restart: bool) {
        // Stock east of the second bay. Both pickup points are outside,
        // with the rear worker 379 mm clear of its right low beam.
        let at = (7240, 607);
        let (mut y, site, stock, _) = prepare_in(tag, "s2", at, 4, None, false, Layout::Neighbour);
        let next = y.nodes["next"];
        frames(&y, site, 3);
        frames(&y, next, 3);
        join(&mut y, site, &[0, 1, 2, 3], 4);
        let place = y.slots["s2"];
        if restart {
            until(&y.w, || phase(&y.w, stock, "souls:lifted"));
            pass(&y.w, Duration::from_secs(2));
            assert!(!phase(&y.w, stock, "souls:fit"), "on its way");
            let tick = world_tick(&y.w);
            y._s.child.kill().unwrap();
            y._s.child.wait().unwrap();
            y._s = restart_on_time(&y.w, tick);
            y._s.line("listening ", 120);
            let start = Instant::now();
            while in_slot(served_copy(&y.w).0.tree(), site, place) != Some(stock) {
                assert!(start.elapsed() < Duration::from_secs(90), "not seated");
                std::thread::sleep(Duration::from_millis(100));
            }
        } else {
            assert!(seated_in(&y, site, place, stock), "the sheet is seated");
        }
        let w = &y.w;
        assert_eq!(reason(w, "souls:crew-held-up"), None);
        assert_eq!(reason(w, "carry-load-blocked"), None);
        assert!(reason(w, "member.place-unreachable").is_none());
        let lifts = if restart { 2 } else { 1 };
        assert_eq!(
            lifted(w, stock),
            lifts,
            "lifted once in each run of the world"
        );
        let steps = step_points(w, body_of(w, y.hands[0].soul)).len();
        assert!(
            steps > 2,
            "its leader walks by more than one place: {steps}"
        );
    }
}

/// #8305: a yard whose crew of two has laid a frame at its foot, stopped there on the test clock and served again on
/// the machine's clock, stepped so that the world is `behind` behind it (the test clock's world time is real time from
/// the epoch, rate one: the machine's clock is set to the last tick's end plus `behind`), with an edit checker that
/// takes `delay_ms` for a seating's maps (`WORLDD_TEST_SEAT_DELAY_MS`). The yard, its site, the build and the frame, how
/// many parts the log held at the stop, and the tick it stopped at.
fn laid_then_restarted(tag: &str, behind: Duration, delay_ms: &str) -> (Yard, [Id; 3], usize, i64) {
    let (mut y, site, stock, _) = prepared(tag, "upright_a", -3_200, -1_508, 2, None, false);
    let build = join(&mut y, site, &[0, 1], 2);
    until(&y.w, || {
        phase(&y.w, stock, "souls:set-down") && where_is(&y.w, stock).0 == Some(y.w.ground)
    });
    assert!(!phase(&y.w, stock, "souls:raise"));
    let from = logged(&y.w).len();
    let tick = world_tick(&y.w);
    y._s.child.kill().unwrap();
    y._s.child.wait().unwrap();
    let step = y.w.dir.with_file_name("clock-step");
    let real = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    let wanted = (tick + 1) * TICK_US + i64::try_from(behind.as_micros()).unwrap();
    std::fs::write(
        &step,
        (wanted - i64::try_from(real.as_micros()).unwrap()).to_string(),
    )
    .unwrap();
    let again = y.w.dir.with_file_name("r");
    let env = [
        ("WORLDD_TEST_CLOCK_STEP", step.to_str().unwrap()),
        ("WORLDD_TEST_SEAT_DELAY_MS", delay_ms),
    ];
    y._s = serve_env(&y.w, &again, None, &env);
    y._s.line("listening ", 120);
    (y, [site, build, stock], from, tick)
}

/// What the world said of `stock`'s track in the log's parts from `from` on (`souls:carry-track`), each word with the
/// tick of its part.
fn track_words(w: &Seeded, from: usize, stock: Id) -> Vec<(String, u64)> {
    logged(w)[from..]
        .iter()
        .flat_map(|p| {
            let tick = match p.rest.get(&answers::TICK) {
                Some(Value::Uint(n)) => *n,
                _ => 0,
            };
            p.effects
                .iter()
                .flat_map(|e| e.events.iter().flatten())
                .filter(|v| {
                    v.name.as_str() == "souls:carry-track" && v.fields[&2] == stock.to_value()
                })
                .map(move |v| match &v.fields[&3] {
                    Value::Text(t) => (t.as_str().to_owned(), tick),
                    _ => panic!(),
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The recorder's `Late` inputs in the world's log after tick `after`: each tick that counted a wait or an act's open
/// time from past its own start, and the world time it counted from.
fn late_after(w: &Seeded, after: i64) -> Vec<(u64, u64)> {
    let records = sim::log::recover(&std::fs::read(w.dir.join("log")).unwrap())
        .unwrap()
        .records;
    sim::recorder::inputs(&records)
        .unwrap()
        .into_iter()
        .filter(|(tick, _)| *tick > after as u64)
        .flat_map(|(tick, inputs)| {
            inputs.into_iter().filter_map(move |i| match i {
                sim::recorder::Input::Late { due } => Some((tick, due)),
                _ => None,
            })
        })
        .collect()
}

/// The world's stall gauge (`stalled` in its `health.json`): how long it is stalled now, ms, and how many stalls ended.
fn stalls(w: &Seeded) -> (i128, i128) {
    let end = Instant::now() + Duration::from_secs(30);
    loop {
        let h = std::fs::read_to_string(w.dir.join("health.json"))
            .ok()
            .and_then(|t| json::parse(&t).ok());
        if let Some(s) = h.as_ref().and_then(|h| h.get("stalled"))
            && let (Some(json::Value::Int(now)), Some(json::Value::Int(ended))) =
                (s.get("now_ms"), s.get("ended"))
        {
            return (*now, *ended);
        }
        assert!(Instant::now() < end, "health.json's stalled");
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// #8305: a world restarted behind its clock runs every owed tick back to back until it has caught up. A frame laid
/// at its foot just before the stop is raised once by the same crew after the restart, and is never turned back and
/// raised again while the world catches up, with an edit checker that takes 1 s for a seating's maps, as a busy one
/// may: a wait counted in ticks from each tick's own past start is over long before. The wait is counted from where
/// the clock had got to, which the recorder is told (`Late`), so a replay counts from there too. The stall gauge
/// stays at none through the slow checker.
fn raised_once_while_catching_up(tag: &str, behind: Duration) {
    let (mut y, [site, _, stock], from, tick) = laid_then_restarted(tag, behind, "1000");
    let start = Instant::now();
    while !phase(&y.w, stock, "souls:raised") {
        assert!(start.elapsed() < Duration::from_secs(120), "never raised");
        std::thread::sleep(Duration::from_millis(100));
    }
    let stalled = stalls(&y.w);
    y._s.child.kill().unwrap();
    y._s.child.wait().unwrap();
    let words: Vec<String> = track_words(&y.w, from, stock)
        .into_iter()
        .map(|w| w.0)
        .collect();
    assert_eq!(words, ["souls:raise", "souls:raised"], "behind {behind:?}");
    assert_eq!(where_is(&y.w, stock).0, Some(site));
    let late = late_after(&y.w, tick);
    println!("#8305 behind {behind:?}: Late inputs {late:?}");
    assert!(
        late.iter().all(|(tick, due)| *due > tick * TICK_US as u64),
        "each counted from past its tick's start"
    );
    assert!(
        !late.is_empty(),
        "a wait begun behind the clock is recorded"
    );
    assert_eq!(stalled, (0, 0), "never stalled");
}

/// The same Soul's end of the world as `from`, served again at `socket`, on the machine's clock.
fn hand_again(w: &Seeded, socket: &str, from: &Hand) -> Hand {
    let mut hand = Hand::new(&w.dir.with_file_name(socket), w, from.soul);
    hand.sequence = from.sequence;
    hand.clock = None;
    hand
}

/// `hand` asks to leave `build` while its crew's part is with the checker: it is told that this waits, and the world
/// keeps it.
fn asks_to_leave(w: &Seeded, hand: &mut Hand, build: Id) {
    let leave = "activity:leave";
    hand.send_for(leave, Some(build), BTreeMap::new(), 600_000_000);
    let told = socket_answer(&mut hand.s);
    assert_eq!(told.kind, 3, "it waits: {told:?}");
    assert_eq!(leaves_kept(w), 1);
}

/// How many leaves the world keeps until their crew's part is down or in its place.
fn leaves_kept(w: &Seeded) -> usize {
    let copy = served_copy(w).0;
    worldd::engine::steps::pending_member_leave_answers(copy.tree()).len()
}

/// `hand`, out of its crew, walks clear of the yard.
fn walks_away(y: &Yard, hand: &mut Hand) {
    let away = v3(y.x * 1000 - 3_200_000, 0, y.z * 1000 - 4_000_000);
    hand.walk_to(y.w.ground, away);
    let got = socket_end(&mut hand.s);
    assert_eq!(got.kind, 1, "free to walk: {got:?}");
    let at = body_at(&y.w, body_of(&y.w, hand.soul));
    assert!(
        super::super::member_unloaded::flat(at, away) < M,
        "where it asked to go: {at:?}"
    );
}

/// #9242: an edit checker that never answers. The stood-up frame's seating is not given up: past the world's own minute
/// for a build that stands still, the frame is the one its crew holds, raised once and said nothing more of, neither
/// seated nor laid down, lost nor doubled. The world goes on for others: another Soul's waves are answered all the
/// while, and the world never stalls. One of the crew asks to leave: it is told that this waits, and stays in the crew
/// for as long as the checker is silent (a known limit). Its leave is not lost: once the world has started again with a
/// checker that answers, it is out of the crew and walks away.
#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "the clock step and the seat delay are a debug build's only"
)]
fn a_raise_whose_checker_never_answers_stays_held_and_a_leave_waits_for_a_restart() {
    let (mut y, [site, build, stock], from, _) =
        laid_then_restarted("ms-dead", Duration::ZERO, "3600000");
    // The Soul that proposed the build is no member of its crew.
    let mut other = hand_again(&y.w, "r", &y.hands[2]);
    let body = body_of(&y.w, other.soul);
    let mut waves = 0;
    let mut waves_on = |long: Duration| {
        let start = Instant::now();
        while start.elapsed() < long {
            let got = other.act("eden:wave", body, BTreeMap::new());
            assert_eq!(got.kind, 1, "a wave beside a dead checker: {got:?}");
            waves += 1;
            std::thread::sleep(Duration::from_millis(200));
        }
    };
    let start = Instant::now();
    while !phase(&y.w, stock, "souls:raise") {
        assert!(start.elapsed() < Duration::from_secs(60), "never raised");
        waves_on(Duration::from_millis(1));
    }
    let held_once = || {
        let words = track_words(&y.w, from, stock);
        let said: Vec<&str> = words.iter().map(|w| w.0.as_str()).collect();
        assert_eq!(said, ["souls:raise"], "raised once, and not given up");
        let by = where_is(&y.w, stock).0;
        assert!(
            by.is_some_and(|by| by != y.w.ground && by != site),
            "its crew's still: {by:?}"
        );
        assert_eq!(tree_members(&y.w, build), Some(2));
        by
    };
    waves_on(Duration::from_secs(90));
    let by = held_once();
    let mut goes = hand_again(&y.w, "r", &y.hands[1]);
    asks_to_leave(&y.w, &mut goes, build);
    waves_on(Duration::from_secs(30));
    assert_eq!(leaves_kept(&y.w), 1, "its leave is kept");
    assert_eq!(held_once(), by, "in the same hands");
    let stalled = stalls(&y.w);
    println!("#9242 {waves} waves answered; stalled {stalled:?}");
    assert_eq!(stalled, (0, 0), "never stalled");
    y._s.child.kill().unwrap();
    y._s.child.wait().unwrap();
    // The world's time is the machine's with the same step: it goes on from now.
    let step = y.w.dir.with_file_name("clock-step");
    let env = [("WORLDD_TEST_CLOCK_STEP", step.to_str().unwrap())];
    y._s = serve_env(&y.w, &y.w.dir.with_file_name("r2"), None, &env);
    y._s.line("listening ", 120);
    let start = Instant::now();
    while tree_members(&y.w, build) != Some(1) {
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "still in the crew: {:?}",
            track_words(&y.w, from, stock)
        );
        std::thread::sleep(Duration::from_millis(200));
    }
    println!(
        "#9242 out of the crew {:?} after the restart: {:?}",
        start.elapsed(),
        track_words(&y.w, from, stock)
    );
    assert_eq!(leaves_kept(&y.w), 0);
    let mut goes = hand_again(&y.w, "r2", &goes);
    walks_away(&y, &mut goes);
    assert!(where_is(&y.w, stock).0.is_some(), "the frame is there");
}

/// #9242: one of the crew asks to leave while the seating of the frame they stood up is checked, which takes 30 s here.
/// It is told that this waits. Once the check is back the frame is set in, once, and it is let go and walks away.
#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "the clock step and the seat delay are a debug build's only"
)]
fn a_leave_asked_while_a_seating_is_checked_is_done_once_the_check_is_back() {
    let (y, [site, build, stock], from, _) =
        laid_then_restarted("ms-late-leave", Duration::ZERO, "30000");
    let start = Instant::now();
    while !phase(&y.w, stock, "souls:raise") {
        assert!(start.elapsed() < Duration::from_secs(60), "never raised");
        std::thread::sleep(Duration::from_millis(100));
    }
    let mut goes = hand_again(&y.w, "r", &y.hands[1]);
    let asked = Instant::now();
    asks_to_leave(&y.w, &mut goes, build);
    std::thread::sleep(Duration::from_secs(20));
    assert_eq!(leaves_kept(&y.w), 1, "its leave is kept");
    let left = socket_end(&mut goes.s);
    let words = track_words(&y.w, from, stock);
    println!(
        "#9242 left {:?} after it asked: {left:?}; {words:?}",
        asked.elapsed()
    );
    assert_eq!(left.kind, 1, "let go: {left:?}");
    assert_eq!(leaves_kept(&y.w), 0);
    assert_eq!(tree_members(&y.w, build), Some(1), "out of the crew");
    let said: Vec<&str> = words.iter().map(|w| w.0.as_str()).collect();
    assert_eq!(said, ["souls:raise", "souls:raised"]);
    walks_away(&y, &mut goes);
    let slot = y.slots["upright_a"];
    let at = in_slot(served_copy(&y.w).0.tree(), site, slot);
    assert_eq!(at, Some(stock), "the frame stays in its place");
}

/// #9242: an edit checker that takes 15 s for a seating's maps, longer than a raise once waited (200 ticks). The frame is
/// raised once and set in its place once the check is back: said once, never given up or laid down, its place held by it
/// alone, joined to each neighbour once, and nothing more is written of it afterwards.
#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "the clock step and the seat delay are a debug build's only"
)]
fn a_seating_checked_for_15_s_is_written_once_and_its_raise_not_given_up() {
    let (mut y, [site, _, stock], from, _) =
        laid_then_restarted("ms-late-seat", Duration::ZERO, "15000");
    let start = Instant::now();
    while !phase(&y.w, stock, "souls:raised") {
        assert!(start.elapsed() < Duration::from_secs(120), "never raised");
        std::thread::sleep(Duration::from_millis(100));
    }
    let slot = y.slots["upright_a"];
    let seated = || in_slot(served_copy(&y.w).0.tree(), site, slot) == Some(stock);
    assert!(seated(), "in its place as it is said raised");
    // Longer than another check would take.
    std::thread::sleep(Duration::from_secs(20));
    assert!(seated(), "in its place still");
    let stalled = stalls(&y.w);
    y._s.child.kill().unwrap();
    y._s.child.wait().unwrap();
    let words = track_words(&y.w, from, stock);
    println!(
        "#9242 a check of 15 s: {words:?}, joined to {:?}",
        y.joined(stock)
    );
    let said: Vec<&str> = words.iter().map(|w| w.0.as_str()).collect();
    assert_eq!(said, ["souls:raise", "souls:raised"]);
    assert!(
        words[1].1 - words[0].1 > 300,
        "set in after its check of 15 s"
    );
    let mut joined = y.joined(stock);
    let joints = joined.len();
    joined.sort();
    joined.dedup();
    assert_eq!(joined.len(), joints, "joined to each neighbour once");
    assert_eq!(stalled, (0, 0), "never stalled");
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "the clock step and the seat delay are a debug build's only"
)]
fn a_frame_raised_while_the_world_catches_up_30_s_is_raised_once() {
    raised_once_while_catching_up("ms-catch30", Duration::from_secs(30));
}

#[test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "the clock step and the seat delay are a debug build's only"
)]
fn a_frame_raised_while_the_world_catches_up_10_min_is_raised_once() {
    raised_once_while_catching_up("ms-catch600", Duration::from_secs(600));
}

/// #8500: somebody who is no member of a build stands close behind the foot of the frame its crew raises, where the
/// frame passes only as it comes to stand, and stays. The build says it waits, naming that body; its wait over, the
/// frame is laid down again, once: it is not taken up again while that body stands there, the build saying its place is
/// passed over and for whom. Asked to make room, that one says that it stays (#11082). It gone, the frame is raised and
/// seated.
#[test]
fn i8500_a_build_does_not_raise_again_under_a_body_that_stays() {
    let (mut y, site, stock, _) = prepare_in(
        "i8500-stays",
        "upright_a",
        (-3_200, -1_508),
        2,
        None,
        false,
        Layout::OnePlace,
    );
    let build = join(&mut y, site, &[0, 1], 2);
    until(&y.w, || phase(&y.w, stock, "souls:set-down"));
    let (stranger, ground) = (body_of(&y.w, y.hands[2].soul), y.w.ground);
    // The frame as it lies at its place: its foot, and the way its top lies from there.
    until(&y.w, || where_is(&y.w, stock).0 == Some(ground));
    let lies = served_copy(&y.w).0;
    let lies = lies
        .tree()
        .node(lies.tree().handle(stock).unwrap())
        .unwrap()
        .place()
        .unwrap();
    let along = lies.orientation.rotate(v3(0, M, 0)).unwrap();
    assert!(along.y.abs() < M / 10, "it lies: {along:?}");
    let behind = |mm: i64| {
        v3(
            lies.position.x - along.x * mm / 1000,
            0,
            lies.position.z - along.z * mm / 1000,
        )
    };
    y.hands[2].walk_to(ground, behind(1_200));
    let t0 = world_tick(&y.w);
    while !phase(&y.w, stock, "souls:raise") {
        pass(&y.w, Duration::from_millis(100));
        assert!(
            world_since(&y.w, t0) < Duration::from_secs(60),
            "never raised"
        );
    }
    let got = socket_end(&mut y.hands[2].s);
    assert_eq!(got.kind, 1, "behind the frame's foot: {got:?}");
    // A standard body's radius is 280 mm and half the frame's thickness 38 mm: here it is clear of the frame lying
    // down and in the way of it standing up.
    y.hands[2].walk_to(ground, behind(300));
    let words = |y: &Yard| -> Vec<String> {
        track_words(&y.w, 0, stock)
            .into_iter()
            .map(|w| w.0)
            .skip_while(|w| w != "souls:raise")
            .collect()
    };
    until(&y.w, || phase(&y.w, stock, "souls:raise-waits"));
    pass(&y.w, Duration::from_secs(1));
    // What the build's node says now: its reason, its words and the body it names.
    let said = |y: &Yard| -> Option<(String, String, Option<Id>)> {
        let live = served_copy(&y.w).0;
        let node = live.tree().node(live.tree().handle(build)?)?;
        let Some(Value::Map(f)) = node.fields().get(&sim::activity::F_MEMBER_WAIT) else {
            return None;
        };
        let text = |k: u64| match f.get(&k) {
            Some(Value::Bytes(b)) => String::from_utf8(b.clone()).unwrap(),
            _ => String::new(),
        };
        let body = f.get(&5).map(|v| replica::effects::read_id(v).unwrap());
        (!f.is_empty()).then(|| (text(2), text(3), body))
    };
    let first = said(&y).expect("the build says why it waits");
    println!("#8500 the build waits: {first:?}");
    assert_eq!(
        (first.0.as_str(), first.2),
        ("raise.arc-blocked", Some(stranger))
    );
    let t0 = world_tick(&y.w);
    while !phase(&y.w, stock, "souls:lowered") {
        pass(&y.w, Duration::from_millis(500));
        assert!(
            world_since(&y.w, t0) < Duration::from_secs(60),
            "never laid down: {:?}, the build says {:?}",
            words(&y),
            said(&y)
        );
    }
    let who = replica::world_model::show(stranger);
    let hears = |words: &str| said(&y).is_some_and(|w| w.1.contains(&format!("{who} {words}")));
    until(&y.w, || hears("was asked to make room"));
    let got = socket_end(&mut y.hands[2].s);
    assert_eq!(got.kind, 1, "where the frame turns through: {got:?}");
    super::super::member_wait::says_it_stays(&mut y.hands[2], build, "i8500-stays");
    pass(&y.w, Duration::from_secs(5));
    let from = logged_all(&y.w).len();
    pass(&y.w, Duration::from_secs(40));
    // While nothing changes the build writes nothing: its wait was said when its part lay.
    let again = logged_all(&y.w)[from..]
        .iter()
        .flat_map(|p| &p.effects)
        .flat_map(|e| e.events.iter().flatten())
        .filter(|v| v.name.as_str() == "souls:member-waiting")
        .count();
    assert_eq!(again, 0, "a wait written again though nothing changed");
    let once = words(&y);
    let passed = said(&y).expect("the build says why it goes no further");
    println!("#8500 45 s on: {once:?}; the build says {passed:?}");
    assert_eq!(
        once,
        [
            "souls:raise",
            "souls:raise-waits",
            "souls:lower",
            "souls:lowered"
        ],
        "raised and laid down once"
    );
    assert_eq!(
        (passed.0.as_str(), passed.2),
        ("raise.arc-blocked", Some(stranger))
    );
    assert!(passed.1.contains("is passed over until"), "{passed:?}");
    let stays = format!("{who} says that it stays.");
    assert!(passed.1.contains(&stays), "{passed:?}");
    y.hands[2].walk_to(ground, behind(3_000));
    let t0 = world_tick(&y.w);
    while where_is(&y.w, stock).0 != Some(site) {
        pass(&y.w, Duration::from_millis(500));
        assert!(
            world_since(&y.w, t0) < Duration::from_secs(60),
            "never seated: {:?}, the build says {:?}",
            words(&y),
            said(&y)
        );
    }
    assert!(phase(&y.w, stock, "souls:raised"));
}

/// #9242: a frame turned back on its way up comes down over somebody who has come to stand under it meanwhile and stays:
/// it leans there, held. Whoever stopped it on its way up goes: the build stands it up again and seats it, and the one
/// under it has not moved.
#[test]
fn i9242_a_frame_held_leaning_over_somebody_who_stays_is_stood_up_again() {
    let (mut y, site, stock, _) = prepare_in(
        "i9242-leans",
        "upright_a",
        (-3_200, -1_508),
        3,
        None,
        false,
        Layout::OnePlace,
    );
    join(&mut y, site, &[0, 1], 2);
    until(&y.w, || phase(&y.w, stock, "souls:set-down"));
    let ground = y.w.ground;
    until(&y.w, || where_is(&y.w, stock).0 == Some(ground));
    let lies = served_copy(&y.w).0;
    let lies = lies
        .tree()
        .node(lies.tree().handle(stock).unwrap())
        .unwrap()
        .place()
        .unwrap();
    let along = lies.orientation.rotate(v3(0, M, 0)).unwrap();
    let off = |mm: i64| {
        v3(
            lies.position.x + along.x * mm / 1000,
            0,
            lies.position.z + along.z * mm / 1000,
        )
    };
    let said = |y: &Yard| -> Vec<String> {
        let words = track_words(&y.w, 0, stock).into_iter().map(|w| w.0);
        words.skip_while(|w| w != "souls:raise").collect()
    };
    let wait = |y: &Yard, what: &str| {
        let t0 = world_tick(&y.w);
        while !phase(&y.w, stock, what) {
            pass(&y.w, Duration::from_millis(100));
            assert!(
                world_since(&y.w, t0) < Duration::from_secs(60),
                "never {what}: {:?}",
                said(y)
            );
        }
    };
    y.hands[2].walk_to(ground, off(-1_200));
    wait(&y, "souls:raise");
    let got = socket_end(&mut y.hands[2].s);
    assert_eq!(got.kind, 1, "behind the frame's foot: {got:?}");
    y.hands[2].walk_to(ground, off(-300));
    wait(&y, "souls:raise-waits");
    // Under it, from the side, where it leans high enough for a body.
    y.hands[3].walk_to(ground, off(1_300));
    wait(&y, "souls:raise-held");
    let under = body_of(&y.w, y.hands[3].soul);
    let stood = body_at(&y.w, under);
    println!(
        "#9242 held over somebody at {stood:?}, {} mm from its foot: {:?}",
        super::super::member_unloaded::flat(stood, lies.position) / 1000,
        said(&y)
    );
    y.hands[2].walk_to(ground, off(-3_000));
    let t0 = world_tick(&y.w);
    while where_is(&y.w, stock).0 != Some(site) {
        pass(&y.w, Duration::from_millis(500));
        assert!(
            world_since(&y.w, t0) < Duration::from_secs(60),
            "never stood up again: {:?}",
            said(&y)
        );
    }
    println!(
        "#9242 seated {:?} on: {:?}",
        world_since(&y.w, t0),
        said(&y)
    );
    assert_eq!(body_at(&y.w, under), stood, "nobody moved the one under it");
    assert!(!phase(&y.w, stock, "souls:lowered"), "never laid down");
}
