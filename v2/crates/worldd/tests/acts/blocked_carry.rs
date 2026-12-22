//! #6300: the real world clock must admit body and held-load movement together.
//! Minimal generic-panel analogue, not an exact replay of the preserved historical beam journal.
use super::*;
use sim::activity::carry::{self, Load, grips};
use std::sync::mpsc::{Receiver, channel};

fn origin() -> Vec3 {
    Vec3::new(-40_000_000, 0, 30_000_000)
}

fn positions() -> [(Id, Vec3); 2] {
    [
        (w1(), Vec3::new(origin().x + 1_050_000, 0, origin().z)),
        (w2(), Vec3::new(origin().x - 1_050_000, 0, origin().z)),
    ]
}

fn panel() -> Json {
    parse(
        r#"{ "format": "souls-entry/1", "kind": "test:plank", "owner": "thing",
      "points": {
        "end_a": { "role": "grip", "at_mm": [-700,300,0],
          "hand_offsets_mm": [[-200,0,400],[200,0,-400]] },
        "end_b": { "role": "grip", "at_mm": [700,300,0],
          "hand_offsets_mm": [[-200,0,400],[200,0,-400]] } },
      "geometry": { "bounds_mm": [1400,600,1000] } }"#,
    )
    .unwrap()
}

fn fixture(blocked: bool) -> Replica {
    built(blocked, true)
}

/// #9097: the Soul seated on the sofa 5 m west of the load, in its first seat: a place the sofa's node lists no point
/// for, which only its entry gives.
fn sitter() -> Id {
    id(96)
}

/// The world, with the sofa and the Soul by it when `seated`.
fn fixture_with(blocked: bool, seated: bool) -> Replica {
    if !seated {
        return fixture(blocked);
    }
    built_with(blocked, true, Some((sitter(), sitter_from())))
}

/// Where the Soul stands before it sits: in front of the sofa's first seat.
fn sitter_from() -> Vec3 {
    Vec3::new(sofa_at().x - 500_000, 0, sofa_at().z + 900_000)
}

/// #9224: the Soul that sits down under the held load, and where it stands before it does.
fn comer() -> Id {
    id(97)
}
fn comer_from() -> Vec3 {
    Vec3::new(origin().x, 0, origin().z + 2_000_000)
}

/// Where the sofa stands for it: its first seat 450 mm from the load's middle, inside the load's outline.
fn sofa_by_the_load() -> Vec3 {
    Vec3::new(origin().x + 500_000, 0, origin().z + 350_000)
}

/// The fixed geometry the load is swept against: the fixture without the load itself.
fn fixed(blocked: bool) -> carry::Fixed {
    carry::Fixed::of(built(blocked, false).tree(), ground()).unwrap()
}

fn built(blocked: bool, load: bool) -> Replica {
    built_with(blocked, load, None)
}
fn built_with(blocked: bool, load: bool, stranger: Option<(Id, Vec3)>) -> Replica {
    let g = ground();
    let (_, mut floor) = create(g, OPEN_GROUND, zone_place(), Vec3::ZERO);
    if let Change::Create { fields, .. } = &mut floor {
        // The reduced world has no imported scene to bound its open ground. Give the actual Town
        // four explicit flat tiles covering both carriers, their full paths and the load sweep.
        fields.insert(sim::ground::scene::F_TILE_SIZE, Value::Uint(10_000));
        let mut tiles = Vec::new();
        for x in [-5_i64, -4] {
            for z in [2_u64, 3] {
                tiles.push(Value::Array(vec![
                    Value::Nint(x.unsigned_abs() - 1),
                    Value::Uint(z),
                    Value::Bytes(vec![0; 16]),
                    Value::Bytes(vec![0]),
                ]));
            }
        }
        fields.insert(sim::ground::scene::F_TILES, Value::Array(tiles));
    }
    let mut changes = vec![(zone_place(), floor)];
    for (body, p) in positions() {
        changes.push(create(body, WALKER, g, p));
    }
    if let Some((body, at)) = stranger {
        if body == sitter() {
            // #9097: the Soul seated in the sofa's first seat, as the log last had it.
            changes.push(create(sofa(), SOFA, g, sofa_at()));
            let (_, mut seated) = create(body, WALKER, sofa(), Vec3::ZERO);
            if let Change::Create { pose, .. } = &mut seated {
                pose.frame.slot = Some(1);
                pose.support = Support::Slot;
            }
            changes.push((sofa(), seated));
        } else {
            if body == comer() {
                changes.push(create(sofa(), SOFA, g, sofa_by_the_load()));
            }
            changes.push(create(body, WALKER, g, at));
        }
    }
    // A created load carries its canonical resting solids, as a creator's edit records them. Left unrecorded, the
    // world writes them at startup before its first tick, and a lockstep clock waits for that unpublished part.
    if load {
        let (on, mut plank) = create(plank(), PLANK, g, origin());
        if let Change::Create { fields, .. } = &mut plank {
            let solids = sim::ground::scene::solids_for_entry(&panel())
                .unwrap()
                .expect("the panel has resting geometry");
            fields.insert(sim::ground::scene::F_SOLIDS, solids);
        }
        changes.push((on, plank));
    }
    if blocked {
        let (on, mut post) = create(id(91), WALLS, g, origin());
        if let Change::Create { fields, .. } = &mut post {
            // A 50 mm square post, 25 mm beyond the panel's south edge. The carriers pass either side.
            fields.insert(
                sim::ground::scene::F_SOLIDS,
                Value::Array(vec![Value::Array(vec![
                    Value::Uint(0),
                    Value::Nint(549),
                    Value::Uint(25),
                    Value::Uint(25),
                    Value::Uint(0),
                    Value::Uint(0),
                    Value::Uint(2400),
                ])]),
            );
        }
        changes.push((on, post));
    }
    world_of(zone_place(), changes)
}

/// The bodies; with `seated`, the Soul in the sofa's first seat too, seated there as a restart seats one.
fn native_bodies_with(blocked: bool, seated: bool) -> Result<Bodies, replica::effects::Refusal> {
    let r = fixture_with(blocked, seated);
    let g = ground();
    let town = Town::new(
        r.tree().frozen(),
        g,
        Doors::new(r.header().clone(), tree_rules(), r.tree().to_state().next),
    )
    .unwrap();
    let frame = Frame {
        node: g,
        slot: None,
    };
    let placed: Vec<_> = positions()
        .into_iter()
        .map(|(body, p)| {
            town.surfaces[&g]
                .place(body, frame, p, Quat::IDENTITY)
                .unwrap()
        })
        .collect();
    for body in &placed {
        let to = Vec3::new(body.pose.position.x, 0, body.pose.position.z - 2_000_000);
        assert!(
            town.walks_straight(body, to),
            "the actual carrier controller path is clear"
        );
    }
    let sits = seated.then(|| {
        town.surfaces[&g]
            .place(sitter(), frame, sitter_from(), Quat::IDENTITY)
            .unwrap()
    });
    let mut b = Bodies::new(town, 50_000)?;
    for body in placed {
        b.add_body(humanoid(), body)?;
    }
    let held = worldd::bodies::Placed::from([(
        sitter(),
        (
            Pose {
                frame: Frame {
                    node: sofa(),
                    slot: Some(1),
                },
                position: Vec3::ZERO,
                orientation: Quat::IDENTITY,
                support: Support::Slot,
            },
            Some(sim::controller::Stance::Sit),
        ),
    )]);
    if let Some(body) = sits {
        b.add_body_at(humanoid(), body, &held)?;
    }
    if seated {
        for p in sofa_places(g) {
            b.add_place(p)?;
        }
        let refused = b.seat_placed(&held, &Default::default(), 0);
        assert!(refused.is_empty(), "seated: {refused:?}");
    }
    Ok(b)
}

struct Clock {
    run: Run,
    sequences: BTreeMap<Id, u64>,
    seated: bool,
}

impl Clock {
    fn new(blocked: bool, tick_us: u64) -> Self {
        Self::with(blocked, tick_us, false)
    }

    fn with(blocked: bool, tick_us: u64, seated: bool) -> Self {
        Self::resume(
            blocked,
            tick_us,
            seated,
            Mem::default(),
            worldd::away::GONE_AFTER,
        )
    }

    fn resume(blocked: bool, tick_us: u64, seated: bool, store: Mem, after: i64) -> Self {
        Self::from_store(blocked, tick_us, seated, store, after, None)
    }
    fn from_store(
        blocked: bool,
        tick_us: u64,
        seated: bool,
        store: Mem,
        after: i64,
        owners: Option<[Id; 2]>,
    ) -> Self {
        let mut cfg = Config::new(LINEAGE, 1);
        cfg.gone_after = after;
        cfg.lockstep = true;
        cfg.measures = false;
        cfg.tick = Duration::from_micros(tick_us);
        cfg.bodies = Some(Box::new(move |_| native_bodies_with(blocked, seated)));
        let mut ruleset = tree_rules();
        let mut built = fixture_with(blocked, seated);
        if let Some(souls) = owners {
            ruleset.souls.extend(souls);
            add_owners(&mut built, souls);
            cfg.join = Some(answers::Join {
                entry: (ground(), origin()),
                family: humanoid(),
                kind: name(&fullname(WALKER)),
                per_tick: 8,
            });
        }
        cfg.engine = Some((ruleset, vec![activity(CARRY, ["test:front", "test:back"])]));
        let Json::Obj(mut kinds) = entries() else {
            unreachable!()
        };
        kinds.iter_mut().find(|(k, _)| k == PLANK).unwrap().1 = panel();
        assert!(kinds.iter().any(|(k, _)| k == SOFA), "the sofa's entry");
        let rules = Rules {
            kinds: Json::Obj(kinds).into(),
            moves: Json::Obj(Vec::new()),
        };
        let world = answers::start(built, rules, store.clone(), cfg).unwrap();
        Self {
            run: Run {
                world,
                store,
                path: std::path::PathBuf::new(),
            },
            sequences: BTreeMap::new(),
            seated,
        }
    }

    fn to(&self, tick: i64) {
        let (done, ran) = channel();
        self.run
            .world
            .events
            .send(answers::Event::RunTo { tick, done })
            .unwrap();
        ran.recv_timeout(Duration::from_secs(20))
            .expect("the native clock finishes");
    }

    fn ask(
        &mut self,
        tick: i64,
        soul: Id,
        verb: &str,
        target: impl Into<Option<Id>>,
        parameters: BTreeMap<u64, Value>,
    ) -> Receiver<Vec<u8>> {
        let sequence = self.sequences.entry(soul).or_default();
        *sequence += 1;
        let bytes = intent_bytes(soul, *sequence, verb, target.into(), parameters);
        let (reply, rx) = channel();
        self.run
            .world
            .events
            .send(answers::Event::ArrivalAt { tick, bytes, reply })
            .unwrap();
        rx
    }

    fn act(
        &mut self,
        tick: i64,
        soul: Id,
        verb: &str,
        target: Id,
        parameters: BTreeMap<u64, Value>,
    ) -> Vec<u64> {
        let rx = self.ask(tick, soul, verb, target, parameters);
        self.to(tick + 1);
        terminal(&rx).unwrap_or_else(|why| panic!("{verb}: {why}"))
    }
}

fn terminal(rx: &Receiver<Vec<u8>>) -> Result<Vec<u64>, String> {
    rx.try_iter()
        .find(|f| answers::progress_of(f).is_none())
        .map(|f| answer_in(&f).1)
        .expect("an actual terminal answer")
}

/// The material's actual pose on the ground. Ground geometry reads F_SLOTS only; a carried rider's published frame
/// is its activity's F_RIDES point (observer as in `held_unstuck.rs`, #5635).
fn material_xform(tree: &replica::tree::Tree) -> sim::ground::scene::Xform {
    let gh = tree.handle(ground()).unwrap();
    let node = tree.node(tree.handle(plank()).unwrap()).unwrap();
    let Some(slot) = node.slot() else {
        return sim::ground::scene::xform_to(tree, tree.handle(plank()).unwrap(), gh).unwrap();
    };
    let parent = tree.handle(node.parent().unwrap()).unwrap();
    let local = node.place().unwrap();
    let Some(Value::Array(rows)) = tree
        .node(parent)
        .unwrap()
        .fields()
        .get(&replica::activity::F_RIDES)
    else {
        panic!("a carried rider's published points");
    };
    let mm = |v: &Value| match v {
        Value::Uint(n) => i64::try_from(*n).unwrap() * 1000,
        Value::Nint(n) => -(i64::try_from(*n).unwrap() + 1) * 1000,
        _ => panic!("a rider coordinate"),
    };
    let offsets: Vec<_> = rows
        .iter()
        .filter_map(|row| match row {
            Value::Array(r) if matches!(r.first(), Some(Value::Uint(n)) if *n == slot) => {
                Some(Vec3::new(mm(&r[1]), mm(&r[2]), mm(&r[3])))
            }
            _ => None,
        })
        .collect();
    assert_eq!(offsets.len(), 1, "one published rider point for the slot");
    let frame = sim::ground::scene::xform_to(tree, parent, gh).unwrap();
    sim::ground::scene::Xform {
        pos: frame
            .point(offsets[0].plus(local.position).unwrap())
            .unwrap(),
        rot: frame.rot.then(local.orientation).unwrap(),
    }
}

struct Audit {
    violations: Vec<String>,
    legal_carried: usize,
    released: bool,
    blocked: bool,
    end: BTreeMap<Id, Vec3>,
}

fn audit(clock: &Clock, blocked: bool, activity: Id) -> Audit {
    let mut r = fixture_with(blocked, clock.seated);
    let mut feet: BTreeMap<Id, Pose> = positions()
        .into_iter()
        .map(|(body, p)| {
            (
                body,
                Pose {
                    frame: Frame {
                        node: ground(),
                        slot: None,
                    },
                    position: p,
                    orientation: Quat::IDENTITY,
                    support: Support::Surface {
                        surface: ground(),
                        height: 0,
                    },
                },
            )
        })
        .collect();
    let mut out = Audit {
        violations: Vec::new(),
        legal_carried: 0,
        released: false,
        blocked: false,
        end: BTreeMap::new(),
    };
    let mut original_holds = None;
    let mut original_members = None;
    let fixed = fixed(blocked);
    let load = Load::of(&panel()).unwrap();
    let mut last_material = None;
    let bytes = clock.run.store.0.lock().unwrap().bytes.clone();
    for (index, record) in recover(&bytes).unwrap().records.into_iter().enumerate() {
        if sim::recorder::is_input(&record) {
            continue;
        }
        let part = Part::read(&record).unwrap();
        if let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) {
            for (body, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                if feet.contains_key(&body) {
                    feet.insert(body, pose);
                }
            }
        }
        for event in part.effects.iter().flat_map(|e| e.events.iter().flatten()) {
            if event.name.as_str() == "souls:carry-set-down" {
                out.blocked |= event
                    .fields
                    .values()
                    .any(|v| matches!(v, Value::Text(t) if t.as_str() == "souls:carry-blocked"));
            }
        }
        r.apply(&part).expect("each native Part replays");
        let tree = r.tree();
        if clock.seated {
            let n = tree.handle(sitter()).and_then(|h| tree.node(h));
            assert_eq!(
                n.map(|n| (n.parent(), n.slot())),
                Some((Some(sofa()), Some(1))),
                "part {index}: she stays seated in the sofa's first seat"
            );
        }
        let Some(holds) = worldd::engine::holds_on(tree, activity) else {
            assert!(
                original_holds.is_none() || out.released,
                "contacts cannot disappear before a genuine release"
            );
            continue;
        };
        let material = material_xform(tree);
        let material_pose = (material.pos, material.rot);
        assert_eq!(
            holds.load,
            plank(),
            "the original material remains authoritative"
        );
        assert_eq!(holds.holds.len(), 2, "no invented or dropped holder");
        let identity: Vec<_> = holds
            .holds
            .iter()
            .map(|h| (h.body, h.grip.clone(), h.hands))
            .collect();
        match &original_holds {
            None => original_holds = Some(identity),
            Some(original) => {
                assert_eq!(&identity, original, "original joins keep the same contacts")
            }
        }
        for pose in feet.values() {
            assert_eq!(
                pose.support,
                Support::Surface {
                    surface: ground(),
                    height: 0
                }
            );
        }
        if holds.phase == grips::RELEASED {
            if let Some(previous) = last_material {
                let material_load = load.held_at(Vec3::ZERO, Quat::IDENTITY).unwrap();
                carry::node_way(&fixed, &material_load, 0, previous, material_pose)
                    .expect("actual release transfer preserves the last safe material sweep");
            }
            last_material = Some(material_pose);
            out.released = true;
            assert_eq!(
                parent(&r, plank()),
                (Some(ground()), None),
                "real transfer to the ground"
            );
            assert!(
                matches!(tree.node(tree.handle(plank()).unwrap()).unwrap().place().unwrap().support,
                Support::Surface { surface, .. } if surface == ground())
            );
            continue;
        }
        assert_eq!(
            parent(&r, plank()),
            (Some(activity), Some(carry::SLOT)),
            "only the original carry owns the held material"
        );
        let members = replica::activity::Node::from_fields(
            tree.node(tree.handle(activity).unwrap()).unwrap().fields(),
        )
        .unwrap()
        .members;
        assert_eq!(
            members.iter().map(|m| m.body).collect::<Vec<_>>(),
            vec![w1(), w2()]
        );
        match &original_members {
            None => original_members = Some(members.clone()),
            Some(original) => assert_eq!(
                &members, original,
                "original join intents and links stay authoritative"
            ),
        }
        for member in &members {
            let (ty, ends, owner, _) = tree
                .link(member.link)
                .expect("the actual membership link remains");
            assert_eq!(ty.as_str(), replica::activity::MEMBER);
            assert_eq!(ends, [member.body, activity]);
            assert_eq!(owner, replica::world_model::End::Second);
        }
        // Sweep the actual material poses, including any change of its local slot pose.
        let material_load = load.held_at(Vec3::ZERO, Quat::IDENTITY).unwrap();
        carry::node_way(
            &fixed,
            &material_load,
            0,
            last_material.unwrap_or(material_pose),
            material_pose,
        )
        .expect("the actual load sweep between every held sample clears fixed geometry");
        last_material = Some(material_pose);
        let x = material_xform(tree);
        let mut legal = true;
        for hold in &holds.holds {
            let body = feet.get(&hold.body).expect("a real original carrier");
            for hand in hold.hands {
                let hand = x.pos.plus(x.rot.rotate(hand).unwrap()).unwrap();
                let dx = i128::from(hand.x - body.position.x);
                let dz = i128::from(hand.z - body.position.z);
                let horizontal = (dx * dx + dz * dz).isqrt();
                let above = hand.y - body.position.y;
                if horizontal > i128::from(carry::GRIP_REACH) || above > 2_060_000 {
                    legal = false;
                    out.violations.push(format!(
                        "Part {index}, {:?}: hand {horizontal} um, height {above} um",
                        part.rest.get(&answers::TICK)
                    ));
                }
            }
        }
        if legal && holds.phase == grips::CARRY {
            out.legal_carried += 1;
        }
    }
    out.end = feet.into_iter().map(|(id, p)| (id, p.position)).collect();
    out
}

fn run_case(blocked: bool, tick_us: u64) -> Audit {
    run_case_with(blocked, tick_us, false)
}

fn run_case_with(blocked: bool, tick_us: u64, seated: bool) -> Audit {
    let fixed = fixed(blocked);
    let load = Load::of(&panel()).unwrap();
    assert_eq!(load.places(), [-1_050_000, 1_050_000]);
    let [(front, f), (back, b)] = positions();
    let ends = ([f.x, f.z], [b.x, b.z]);
    carry::way(&fixed, &load, ends, ends, &[]).expect("last safe pose admitted");
    let proposed = ([f.x, f.z - 70_000], [b.x, b.z - 70_000]);
    let checked = carry::way(&fixed, &load, ends, proposed, &[]);
    if blocked {
        assert_eq!(checked.unwrap_err().name, "carry-load-blocked");
    } else {
        checked.expect("same carry step is clear without the post");
    }
    let mut clock = Clock::with(blocked, tick_us, seated);
    let entries = clock.act(
        1,
        front,
        "activity:propose",
        ground(),
        p(&[(1, Value::Text(name(&fullname(CARRY))))]),
    );
    let activity = clock.run.created(&entries, CARRY);
    clock.act(
        3,
        front,
        "activity:join",
        activity,
        p(&[(1, Value::Text(name("test:front")))]),
    );
    clock.act(
        5,
        back,
        "activity:join",
        activity,
        p(&[(1, Value::Text(name("test:back")))]),
    );
    clock.act(7, front, "activity:start", activity, BTreeMap::new());
    clock.act(
        9,
        front,
        "carry:lift",
        activity,
        p(&[(1, plank().to_value())]),
    );
    clock.to(40);
    let ready = audit(&clock, blocked, activity);
    assert!(
        ready.legal_carried > 0 && ready.violations.is_empty(),
        "a genuinely admitted, reachable carried sample precedes movement: {:?}",
        ready.violations
    );
    // Ordinary input drives the leader; native activity-owned follow drives the other carrier.
    let mut destination = point(Vec3::new(f.x, 0, f.z - 2_000_000));
    destination.insert(4, activity.to_value());
    let walked = clock.ask(41, front, "eden:walk", ground(), destination);
    // One RunTo catches up many world ticks; a 100 ms world tick also runs two 50 ms controller sub-ticks.
    // The oracle observes resulting Parts, not each private intermediate controller candidate.
    clock.to(100);
    if blocked {
        assert_eq!(terminal(&walked), Err("souls:carry-blocked".into()));
    } else {
        terminal(&walked).expect("unobstructed crew arrives");
        let down = clock.ask(102, front, "carry:set-down", activity, BTreeMap::new());
        clock.to(140);
        terminal(&down).expect("native lowering completes");
    }
    let out = audit(&clock, blocked, activity);
    clock.run.world.stop();
    assert!(
        out.released,
        "audit continues through native lowering and genuine release"
    );
    out
}

#[test]
fn i6300_blocked_load_holds_real_controllers_until_genuine_release() {
    let out = run_case(true, 50_000);
    assert!(out.blocked, "the existing named blocked-lowering path runs");
    assert!(
        out.violations.is_empty(),
        "active held hands stay within 700000 um in every Part: {:?}",
        out.violations
    );
}

#[test]
fn i6300_catch_up_world_tick_keeps_resulting_parts_reachable() {
    let out = run_case(true, 100_000);
    assert!(out.blocked);
    assert!(
        out.violations.is_empty(),
        "catch-up resulting Parts must keep active hands reachable: {:?}",
        out.violations
    );
}

#[test]
fn i6300_unobstructed_ordinary_leader_and_activity_follower_advance() {
    let out = run_case(false, 50_000);
    assert!(!out.blocked);
    assert!(
        out.violations.is_empty(),
        "unobstructed contacts remain reachable: {:?}",
        out.violations
    );
    for (body, start) in positions() {
        assert!(
            out.end[&body].z < start.z - 1_000_000,
            "both real controllers advance normally"
        );
    }
}

/// #9097: a Soul seated in a place its thing lists no point for (the sofa's first seat, which only its entry gives),
/// 5 m from a crew, holds no step of the crew: the crew carries its load 2 m and sets it down, as with nobody seated.
/// On main the carry room could not place her, so it held every crew's step until the carry was blocked.
#[test]
fn i9097_a_soul_seated_by_its_entry_holds_no_crew() {
    let out = run_case_with(false, 50_000, true);
    assert!(!out.blocked, "never blocked");
    for (body, start) in positions() {
        assert!(
            out.end[&body].z < start.z - 1_000_000,
            "the crew advances past where it would have been held"
        );
    }
}

/// #9224: a Soul sits down, in a seat only the sofa's entry gives a point for, under a load two others hold. A set-down
/// asked then is refused as over anybody (`edit.would-bury`) and names it, and the crew goes on holding the load; a turn
/// that brings the load against it is refused. Once it is up and gone, the load is set down. Read by the point the sofa
/// lists (none), it was under no load, and the set-down was refused only by where it could walk out to.
#[test]
fn i9224_a_soul_seated_by_its_entry_under_a_load_is_named() {
    let g = ground();
    let fixture = || built_with(false, true, Some((comer(), comer_from())));
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.lockstep = true;
    cfg.measures = false;
    cfg.tick = Duration::from_micros(50_000);
    cfg.bodies = Some(Box::new(move |_| {
        let r = fixture();
        let town = Town::new(
            r.tree().frozen(),
            g,
            Doors::new(r.header().clone(), tree_rules(), r.tree().to_state().next),
        )
        .unwrap();
        let frame = Frame {
            node: g,
            slot: None,
        };
        let placed: Vec<_> = positions()
            .into_iter()
            .chain([(comer(), comer_from())])
            .map(|(body, p)| {
                town.surfaces[&g]
                    .place(body, frame, p, Quat::IDENTITY)
                    .unwrap()
            })
            .collect();
        let mut b = Bodies::new(town, 50_000)?;
        for body in placed {
            b.add_body(humanoid(), body)?;
        }
        for mut p in sofa_places(g) {
            let off = sofa_by_the_load().minus(sofa_at()).unwrap();
            p.point = p.point.plus(off).unwrap();
            b.add_place(p)?;
        }
        Ok(b)
    }));
    cfg.engine = Some((
        tree_rules(),
        vec![activity(CARRY, ["test:front", "test:back"])],
    ));
    let Json::Obj(mut kinds) = entries() else {
        unreachable!()
    };
    kinds.iter_mut().find(|(k, _)| k == PLANK).unwrap().1 = panel();
    let rules = Rules {
        kinds: Json::Obj(kinds).into(),
        moves: Json::Obj(Vec::new()),
    };
    let store = Mem::default();
    let world = answers::start(fixture(), rules, store.clone(), cfg).unwrap();
    let mut clock = Clock {
        run: Run {
            world,
            store,
            path: std::path::PathBuf::new(),
        },
        sequences: BTreeMap::new(),
        seated: false,
    };
    let [(front, _), (back, _)] = positions();
    let carry = Value::Text(name(&fullname(CARRY)));
    let made = clock.act(1, front, "activity:propose", g, p(&[(1, carry)]));
    let crew = clock.run.created(&made, CARRY);
    for (tick, body, role) in [(3, front, "test:front"), (5, back, "test:back")] {
        let role = p(&[(1, Value::Text(name(role)))]);
        clock.act(tick, body, "activity:join", crew, role);
    }
    clock.act(7, front, "activity:start", crew, BTreeMap::new());
    let part = p(&[(1, plank().to_value())]);
    clock.act(9, front, "carry:lift", crew, part);
    clock.to(40);
    let sat = clock.ask(41, comer(), "test:sit_first", sofa(), BTreeMap::new());
    clock.to(140);
    terminal(&sat).expect("seated under the load");
    let held = |clock: &Clock| {
        let bytes = clock.run.store.0.lock().unwrap().bytes.clone();
        let mut r = built_with(false, true, Some((comer(), comer_from())));
        for record in recover(&bytes).unwrap().records {
            if !sim::recorder::is_input(&record) {
                r.apply(&Part::read(&record).unwrap()).unwrap();
            }
        }
        (parent(&r, plank()), parent(&r, comer()))
    };
    let holding = (Some(crew), Some(carry::SLOT));
    assert_eq!(held(&clock), (holding, (Some(sofa()), Some(1))));

    let who = replica::world_model::show(comer());
    let refused = |rx: &Receiver<Vec<u8>>| {
        let f = rx
            .try_iter()
            .find(|f| answers::progress_of(f).is_none())
            .expect("a terminal answer");
        (
            answer_in(&f).1.expect_err("refused"),
            arm_reach::words_in(&f),
        )
    };
    let down = clock.ask(141, front, "carry:set-down", crew, BTreeMap::new());
    clock.to(143);
    let (rule, words) = refused(&down);
    assert_eq!(rule, replica::edit::BURIES, "{words}");
    assert!(words.contains(&who), "names who sits there: {words}");
    let heading = p(&[(
        3,
        Value::Array(vec![Value::Uint(0), Value::Uint(0), Value::Uint(20_000)]),
    )]);
    let turn = clock.ask(144, front, "carry:turn", crew, heading);
    clock.to(146);
    let (rule, words) = refused(&turn);
    assert_eq!(rule, "carry-turn-way-occupied", "{words}");
    assert_eq!(held(&clock).0, holding, "the crew holds the load still");

    let up = clock.ask(147, comer(), "eden:rise", None, BTreeMap::new());
    clock.to(260);
    terminal(&up).expect("up");
    let away = point(Vec3::new(comer_from().x, 0, comer_from().z + 1_000_000));
    let gone = clock.ask(261, comer(), "eden:walk", g, away);
    clock.to(360);
    terminal(&gone).expect("away");
    let down = clock.ask(361, front, "carry:set-down", crew, BTreeMap::new());
    clock.to(420);
    terminal(&down).expect("set down once nobody is under it");
    assert_eq!(held(&clock).0, (Some(g), None), "on the ground");
    clock.run.world.stop();
}

#[path = "crew_tick.rs"]
mod crew_tick;

fn panel_in_hand(clock: &mut Clock, [front, back]: [Id; 2]) -> Id {
    let made = clock.act(
        1,
        front,
        "activity:propose",
        ground(),
        p(&[(1, Value::Text(name(&fullname(CARRY))))]),
    );
    let crew = clock.run.created(&made, CARRY);
    for (tick, body, role) in [(3, front, "test:front"), (5, back, "test:back")] {
        clock.act(
            tick,
            body,
            "activity:join",
            crew,
            p(&[(1, Value::Text(name(role)))]),
        );
    }
    clock.act(7, front, "activity:start", crew, BTreeMap::new());
    clock.act(9, front, "carry:lift", crew, p(&[(1, plank().to_value())]));
    clock.to(40);
    crew
}

// Replay the real record through every departure, including a last
// member whose crew is gone by the time the notice is written.
fn check_release(
    store: &Mem,
    crew: Id,
    owners: Option<[Id; 2]>,
    retired: &[usize],
    reconnect: bool,
) {
    let mut r = fixture(false);
    if let Some(souls) = owners {
        add_owners(&mut r, souls);
    }
    let bodies = positions().map(|p| p.0);
    let clients = owners.unwrap_or(bodies);
    let mut seen = [false; 2];
    let mut lifted = false;
    let mut transfers = Vec::new();
    let bytes = store.0.lock().unwrap().bytes.clone();
    for record in recover(&bytes).unwrap().records {
        if sim::recorder::is_input(&record) {
            continue;
        }
        let part = Part::read(&record).unwrap();
        for e in &part.effects {
            for ev in e
                .events
                .iter()
                .flatten()
                .filter(|ev| ev.name.as_str() == replica::activity::MEMBER_GONE)
            {
                assert_eq!(e.envelope.at, 3_050_000);
                assert_eq!(ev.fields[&1], crew.to_value());
                let i = bodies
                    .iter()
                    .position(|b| b.to_value() == ev.fields[&2])
                    .unwrap();
                assert_eq!(ev.fields[&3], clients[i].to_value());
                assert_eq!(ev.fields[&4], Value::Uint(2_050_000));
                assert!(!seen[i]);
                seen[i] = true;
            }
            if let Body::Transfer(replica::effects::TransferRec::Leave { node, pose, .. }) = &e.body
                && *node == plank()
            {
                if pose.frame.node == crew {
                    assert!(!lifted);
                    assert_eq!(pose.frame.slot, Some(carry::SLOT));
                    assert_eq!(pose.support, Support::Slot);
                    lifted = true;
                    continue;
                }
                assert!(lifted);
                assert_eq!(
                    pose.frame,
                    Frame {
                        node: ground(),
                        slot: None
                    }
                );
                assert_eq!(
                    pose.support,
                    Support::Surface {
                        surface: ground(),
                        height: 0
                    }
                );
                assert_eq!(pose.position, origin());
                transfers.push(e.envelope.at);
            }
        }
        r.apply(&part).unwrap();
    }
    let t = r.tree();
    let n = t.node(t.handle(plank()).unwrap()).unwrap();
    assert_eq!((n.parent(), n.slot()), (Some(ground()), None));
    assert_eq!(n.place().unwrap().position, origin());
    assert_eq!(t.handle(crew).is_some(), reconnect);
    for (i, b) in bodies.into_iter().enumerate() {
        assert_eq!(t.handle(b).is_none(), retired.contains(&i));
        assert_eq!(seen[i], !reconnect && !retired.contains(&i));
    }
    assert_eq!(transfers.len(), 1);
    if reconnect {
        assert!(transfers[0] > 3_050_000);
    } else {
        assert_eq!(transfers, [3_050_000]);
    }
}

#[test]
fn i9372_both_clients_due_on_the_first_clock_tick() {
    for (restart, reconnect) in [(false, false), (true, false), (true, true)] {
        let store = Mem::default();
        let run = || Clock::resume(false, 50_000, false, store.clone(), 1_000_000);
        let mut clock = run();
        let [(front, _), (back, _)] = positions();
        clock
            .run
            .world
            .events
            .send(answers::Event::Presence(
                1,
                vec![(front, true), (back, true)],
                true,
            ))
            .unwrap();
        let crew = panel_in_hand(&mut clock, [front, back]);
        let ready = audit(&clock, false, crew);
        assert!(ready.legal_carried > 0 && ready.violations.is_empty());
        clock
            .run
            .world
            .events
            .send(answers::Event::PresenceEnded(1))
            .unwrap();
        clock.to(59);
        // A logged word immediately before the deadline ensures replay
        // knows the exact last tick, even when everyone stands still.
        clock
            .run
            .world
            .events
            .send(answers::Event::Presence(
                2,
                vec![(front, false), (back, false)],
                true,
            ))
            .unwrap();
        clock.to(60);
        if restart {
            clock.run.world.stop();
            clock = run();
        }
        if reconnect {
            // A fresh gateway word on the deadline keeps both clients
            // present. The ordinary restart release still runs.
            clock
                .run
                .world
                .events
                .send(answers::Event::Presence(
                    3,
                    vec![(front, true), (back, true)],
                    true,
                ))
                .unwrap();
        }
        clock.to(100);
        clock.run.world.stop();
        if restart {
            let replay = run();
            replay.to(120);
            replay.run.world.stop();
        }
        check_release(&store, crew, None, &[], reconnect);
    }
}

// Use ordinary body-of links so the clock adopts the same physical
// bodies for real life:leave intents after restoring the log.
fn add_owners(r: &mut Replica, souls: [Id; 2]) {
    let effects = positions()
        .into_iter()
        .zip(souls)
        .enumerate()
        .map(|(i, ((body, _), soul))| Effect {
            envelope: Envelope {
                sequence: r.version() + i as u64,
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node: body,
            },
            body: Body::Changes(vec![ChangeRec {
                change: Change::Link {
                    link: id(110 + i as u64),
                    ty: name("souls:body-of"),
                    ends: [body, soul],
                    owner: replica::world_model::End::First,
                    audience: Audience::Everyone,
                },
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        })
        .collect();
    let part = Part::of_effects(r.header().hash().to_bytes(), effects).unwrap();
    r.apply(&part).unwrap();
}

#[test]
fn i9372_a_retire_and_an_expiry_share_one_release() {
    for retiring in [vec![0], vec![1], vec![0, 1], vec![1, 0]] {
        let owners = [id(101), id(102)];
        let [front, back] = owners;
        let store = Mem::default();
        let start =
            || Clock::from_store(false, 50_000, false, store.clone(), 1_000_000, Some(owners));
        let mut clock = start();
        clock
            .run
            .world
            .events
            .send(answers::Event::Presence(
                1,
                vec![(front, true), (back, true)],
                true,
            ))
            .unwrap();
        let crew = panel_in_hand(&mut clock, owners);
        let report = owners
            .into_iter()
            .enumerate()
            .map(|(i, s)| (s, retiring.contains(&i)))
            .collect::<Vec<_>>();
        clock
            .run
            .world
            .events
            .send(answers::Event::Presence(1, report.clone(), true))
            .unwrap();
        clock.to(59);
        clock
            .run
            .world
            .events
            .send(answers::Event::Presence(1, report, true))
            .unwrap();
        clock.to(60);
        let seq = clock.sequences.clone();
        clock.run.world.stop();
        clock = start();
        clock.sequences = seq;
        let replies = retiring
            .iter()
            .map(|&i| clock.ask(61, owners[i], "life:leave", None, BTreeMap::new()))
            .collect::<Vec<_>>();
        clock.to(61);
        for (index, rx) in retiring.iter().zip(replies) {
            let frames = rx
                .try_iter()
                .filter(|f| answers::progress_of(f).is_none())
                .collect::<Vec<_>>();
            assert_eq!(frames.len(), 1);
            let (seq, answer) = answer_in(&frames[0]);
            assert_eq!(seq, clock.sequences[&owners[*index]]);
            answer.expect("retired at the first tick");
        }
        clock.to(100);
        clock.run.world.stop();
        check_release(&store, crew, Some(owners), &retiring, false);
    }
}

#[test]
fn i9372_seated_by_the_load_before_expiry() {
    for restart in [false, true] {
        let store = Mem::default();
        let g = ground();
        let fixture = || built_with(false, true, Some((comer(), comer_from())));
        let run = || {
            let g = ground();
            let fixture = || built_with(false, true, Some((comer(), comer_from())));
            let mut cfg = Config::new(LINEAGE, 1);
            cfg.lockstep = true;
            cfg.gone_after = 1_000_000;
            cfg.measures = false;
            cfg.tick = Duration::from_micros(50_000);
            cfg.bodies = Some(Box::new(move |_| {
                let r = fixture();
                let town = Town::new(
                    r.tree().frozen(),
                    g,
                    Doors::new(r.header().clone(), tree_rules(), r.tree().to_state().next),
                )
                .unwrap();
                let frame = Frame {
                    node: g,
                    slot: None,
                };
                let placed: Vec<_> = positions()
                    .into_iter()
                    .chain([(comer(), comer_from())])
                    .map(|(body, p)| {
                        town.surfaces[&g]
                            .place(body, frame, p, Quat::IDENTITY)
                            .unwrap()
                    })
                    .collect();
                let mut b = Bodies::new(town, 50_000)?;
                for body in placed {
                    b.add_body(humanoid(), body)?;
                }
                for mut p in sofa_places(g) {
                    let off = sofa_by_the_load().minus(sofa_at()).unwrap();
                    p.point = p.point.plus(off).unwrap();
                    b.add_place(p)?;
                }
                Ok(b)
            }));
            cfg.engine = Some((
                tree_rules(),
                vec![activity(CARRY, ["test:front", "test:back"])],
            ));
            let Json::Obj(mut kinds) = entries() else {
                unreachable!()
            };
            kinds.iter_mut().find(|(k, _)| k == PLANK).unwrap().1 = panel();
            let rules = Rules {
                kinds: Json::Obj(kinds).into(),
                moves: Json::Obj(Vec::new()),
            };

            let world = answers::start(fixture(), rules, store.clone(), cfg).unwrap();
            Clock {
                run: Run {
                    world,
                    store: store.clone(),
                    path: std::path::PathBuf::new(),
                },
                sequences: BTreeMap::new(),
                seated: false,
            }
        };
        let mut clock = run();
        let [(front, _), (back, _)] = positions();
        clock
            .run
            .world
            .events
            .send(answers::Event::Presence(
                1,
                vec![(front, true), (back, true)],
                true,
            ))
            .unwrap();
        let carry = Value::Text(name(&fullname(CARRY)));
        let made = clock.act(1, front, "activity:propose", g, p(&[(1, carry)]));
        let crew = clock.run.created(&made, CARRY);
        for (tick, body, role) in [(3, front, "test:front"), (5, back, "test:back")] {
            let role = p(&[(1, Value::Text(name(role)))]);
            clock.act(tick, body, "activity:join", crew, role);
        }
        clock.act(7, front, "activity:start", crew, BTreeMap::new());
        let part = p(&[(1, plank().to_value())]);
        clock.act(9, front, "carry:lift", crew, part);
        clock.to(40);
        let sat = clock.ask(41, comer(), "test:sit_first", sofa(), BTreeMap::new());
        clock.to(140);
        terminal(&sat).expect("seated under the load");
        let held = |clock: &Clock| {
            let bytes = clock.run.store.0.lock().unwrap().bytes.clone();
            let mut r = built_with(false, true, Some((comer(), comer_from())));
            for record in recover(&bytes).unwrap().records {
                if !sim::recorder::is_input(&record) {
                    r.apply(&Part::read(&record).unwrap()).unwrap();
                }
            }
            (parent(&r, plank()), parent(&r, comer()))
        };
        let holding = (Some(crew), Some(carry::SLOT));
        assert_eq!(held(&clock), (holding, (Some(sofa()), Some(1))));

        let who = replica::world_model::show(comer());
        let refused = |rx: &Receiver<Vec<u8>>| {
            let f = rx
                .try_iter()
                .find(|f| answers::progress_of(f).is_none())
                .expect("a terminal answer");
            (
                answer_in(&f).1.expect_err("refused"),
                arm_reach::words_in(&f),
            )
        };
        let down = clock.ask(141, front, "carry:set-down", crew, BTreeMap::new());
        clock.to(143);
        let (rule, words) = refused(&down);
        assert_eq!(rule, replica::edit::BURIES, "{words}");
        assert!(words.contains(&who), "names who sits there: {words}");
        let heading = p(&[(
            3,
            Value::Array(vec![Value::Uint(0), Value::Uint(0), Value::Uint(20_000)]),
        )]);
        let turn = clock.ask(144, front, "carry:turn", crew, heading);
        clock.to(146);
        let (rule, words) = refused(&turn);
        assert_eq!(rule, "carry-turn-way-occupied", "{words}");
        assert_eq!(held(&clock).0, holding, "the crew holds the load still");

        clock
            .run
            .world
            .events
            .send(answers::Event::PresenceEnded(1))
            .unwrap();
        clock.to(165);
        clock
            .run
            .world
            .events
            .send(answers::Event::Presence(
                2,
                vec![(front, false), (back, false)],
                true,
            ))
            .unwrap();
        let down = clock.ask(166, front, "carry:set-down", crew, BTreeMap::new());
        clock.to(166);
        let (rule, words) = refused(&down);
        assert_eq!(rule, replica::edit::BURIES, "{words}");
        assert!(words.contains(&who));
        assert_eq!(held(&clock), (holding, (Some(sofa()), Some(1))));
        if restart {
            clock.run.world.stop();
            clock = run();
        }
        clock.to(210);
        assert_eq!(held(&clock).1, (Some(sofa()), Some(1)));
        clock.run.world.stop();
        let replay = run();
        replay.to(230);
        replay.run.world.stop();
        let bytes = store.0.lock().unwrap().bytes.clone();
        let mut r = fixture();
        let mut transfers = 0;
        let mut at_166 = None;
        let mut samples = 0;
        let mut waits = 0;
        for record in recover(&bytes).unwrap().records {
            if sim::recorder::is_input(&record) {
                continue;
            }
            let part = Part::read(&record).unwrap();
            for e in &part.effects {
                if let Body::Transfer(replica::effects::TransferRec::Leave { node, pose, .. }) =
                    &e.body
                    && *node == plank()
                    && pose.frame.node == g
                {
                    eprintln!(
                        "CLOCK restart {restart} at {} released {:?}",
                        e.envelope.at, pose.position
                    );
                    assert_eq!(e.envelope.at, 8_350_000);
                    assert_eq!(parent(&r, plank()), holding);
                    let x = material_xform(r.tree());
                    let held = (x.pos, x.rot);
                    eprintln!("PUBLISHED before transfer {held:?}");
                    at_166 = Some(held);
                    assert_eq!((pose.position, pose.orientation), held);
                    transfers += 1;
                }
                if e.envelope.at > 7_200_000 {
                    for ev in e.events.iter().flatten() {
                        if ev.name.as_str() == "souls:set-down-waiting" {
                            waits += 1;
                            eprintln!("WAIT event {}", e.envelope.at);
                        }
                    }
                }
            }
            r.apply(&part).unwrap();
            let at = part.effects.last().map_or(0, |e| e.envelope.at);
            if at >= 8_350_000 {
                let x = material_xform(r.tree());
                let pose = (x.pos, x.rot);
                let kept = at_166.get_or_insert(pose);
                assert_eq!(pose, *kept);
                samples += 1;
                eprintln!("PUBLISHED {at} material {pose:?}");
            }
        }
        assert!(samples >= 1);
        assert!(waits > 0);
        let t = r.tree();
        let n = t.node(t.handle(plank()).unwrap()).unwrap();
        eprintln!(
            "CLOCK final restart {restart} {:?} crew remains {} transfers {transfers}",
            n.place().unwrap().position,
            t.handle(crew).is_some()
        );
        assert_eq!(transfers, 1);
    }
}
