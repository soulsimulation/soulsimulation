//! #9320: an ordinary two-person crew asks to put a part directly onto loose stock.
use super::*;
use replica::effects::{Body, TransferRec};

#[derive(PartialEq, Eq)]
enum Outcome {
    Allowed,
    ClearAndRetry,
    Leave,
}

fn ground_put(tag: &str, kind: &str, other: &str, station: i64, shift: i64, outcome: Outcome) {
    let d = scratch(tag);
    // Load both families of parts. The ground itself has no plan or slots.
    let _ = super::super::shade::shade_world(&d, false);
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let w = seed_entries(
        &d,
        &testworld::generate(1, 0).unwrap().text,
        2,
        ((x - 4000) / 1000, (z - 5000) / 1000),
        Some(&d.join("entries")),
    );
    let author = creator(0xe3);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let server = serve_clocked(&w, &socket);
    server.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let stock = on_ground(&w, &rules, kind, ((x - 4000) * 1000, z * 1000));
    let mut pile = on_ground(&w, &rules, other, ((x - 3800) * 1000, z * 1000));
    let Op::Place { name, fields, .. } = &mut pile else {
        unreachable!()
    };
    *name = 2;
    fields.insert(replica::who_may::F_ACCESS, Value::Uint(2));
    let ids = super::super::member_bay::place(&w, &socket, author, &[stock, pile]);
    let (stock, pile) = (ids[&1], ids[&2]);
    assert!(replica::who_may::private_to(served_copy(&w).0.tree(), pile, w.souls[0]).is_some());
    let hands = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    let mut y = Yard {
        w,
        _s: server,
        hands,
        slots: BTreeMap::new(),
        nodes: BTreeMap::new(),
        x,
        z,
    };
    y.walk(
        &[(0, (-4000, station)), (1, (-4000, -station))],
        "at the ends",
    );
    let crew = y.crew(0, &[1]);
    y.ok(0, "part:take", crew, Yard::part(stock), "the loose part");
    pass(&y.w, Duration::from_secs(2));
    assert_eq!(where_is(&y.w, stock).0, Some(crew));
    let before = logged_all(&y.w).len();
    let target = -3800 - shift;
    let got = y.act(
        0,
        "part:put",
        crew,
        y.ground_at(target, 0),
        "put on the ground",
    );
    let ground = y.w.ground;
    let placed = |dx| (Some(ground), None, y.at(dx, 0));
    assert_eq!(where_is(&y.w, pile), placed(-3800));
    if outcome == Outcome::Allowed {
        assert_eq!(got.kind, 1, "{got:?}");
        assert_eq!(where_is(&y.w, stock), placed(target));
        return;
    }
    assert_eq!(
        (got.kind, got.reason.as_str()),
        (2, "edit.overlaps-thing"),
        "{got:?}"
    );
    assert!(!got.detail.contains(&replica::world_model::show(pile)));
    pass(&y.w, Duration::from_secs(5));
    assert_eq!(where_is(&y.w, stock).0, Some(crew));
    let log = logged_all(&y.w);
    let moved = log[before..].iter().flat_map(|p| &p.effects).any(
        |e| matches!(&e.body, Body::Transfer(TransferRec::Leave { node, .. }) if *node == stock),
    );
    assert!(!moved, "a refused put must not transfer the held part");
    if outcome == Outcome::ClearAndRetry {
        super::super::member_wait::edit_more(
            &y.w,
            &socket,
            author,
            &[Op::Remove {
                node: Ref::Node(pile),
            }],
        );
        y.ok(
            0,
            "part:put",
            crew,
            y.ground_at(target, 0),
            "retry after the pile clears",
        );
        assert_eq!(where_is(&y.w, stock), (Some(ground), None, y.at(target, 0)));
    }
    y.leave(0, crew);
    y.leave(1, crew);
    if outcome == Outcome::Leave {
        pass(&y.w, Duration::from_secs(3));
        assert_eq!(where_is(&y.w, pile), (Some(ground), None, y.at(-3800, 0)));
        let (on, slot, p) = where_is(&y.w, stock);
        assert_eq!((on, slot, p.y), (Some(ground), None, 0));
        let (copy, _) = served_copy(&y.w);
        let outlines = [stock, pile].map(|id| {
            let t = copy.tree();
            let n = t.node(t.handle(id).unwrap()).unwrap();
            let at = n.place().unwrap();
            let boxes =
                replica::kinds::solid::now(n.fields(), at.position, at.orientation).unwrap();
            assert_eq!(boxes.len(), 1);
            boxes[0].ring
        });
        assert!(
            !sim::activity::carry::overlap(&outlines[0], &outlines[1]),
            "{outlines:?}"
        );
    }
}

#[test]
fn i9320_no_beam_through_a_private_beam() {
    ground_put(
        "no-overlap-beam",
        "mars:deck_beam",
        "mars:deck_beam",
        1885,
        0,
        Outcome::ClearAndRetry,
    );
}

#[test]
fn i9320_no_shade_rail_through_another() {
    ground_put(
        "no-overlap-rail",
        "mars:timber_rail",
        "mars:timber_rail",
        2000,
        0,
        Outcome::ClearAndRetry,
    );
}

#[test]
fn i9320_a_beam_can_touch_the_one_beside_it() {
    ground_put(
        "touch-beam",
        "mars:deck_beam",
        "mars:deck_beam",
        1885,
        50,
        Outcome::Allowed,
    );
}

#[test]
fn i9320_a_flat_sheet_stays_below_the_threshold() {
    ground_put(
        "low-sheet",
        "mars:deck_beam",
        "mars:plywood_sheet",
        1885,
        0,
        Outcome::Allowed,
    );
}

#[test]
fn i9320_both_carriers_leave_while_the_pile_is_taken() {
    ground_put(
        "leave-taken",
        "mars:deck_beam",
        "mars:deck_beam",
        1885,
        0,
        Outcome::Leave,
    );
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum ChangeAt {
    Clear,
    Before,
    After,
    Remove,
    Wait,
    Occupied,
    Held,
    Moving,
    NearEnd,
    AtCommit,
}
fn during_lowering(tag: &str, kind: &str, station: i64, order: ChangeAt) {
    // A folder of its own: `lowering.rs`, in this same program, has tests with these tags.
    let d = scratch(&format!("ground-{tag}"));
    // Load both families of parts. The ground itself has no plan or slots.
    let _ = super::super::shade::shade_world(&d, false);
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let w = seed_entries(
        &d,
        &testworld::generate(1, 0).unwrap().text,
        if order == ChangeAt::Wait { 4 } else { 2 },
        ((x - 4000) / 1000, (z - 5000) / 1000),
        Some(&d.join("entries")),
    );
    let author = creator(0xe3);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let server = serve_clocked(&w, &socket);
    server.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let stock = on_ground(&w, &rules, kind, ((x - 4000) * 1000, z * 1000));
    let mut parts = vec![stock];
    if order == ChangeAt::Wait {
        let mut other = on_ground(&w, &rules, kind, ((x - 7000) * 1000, z * 1000));
        let Op::Place { name, .. } = &mut other else {
            unreachable!()
        };
        *name = 2;
        parts.push(other);
    }
    let ids = super::super::member_bay::place(&w, &socket, author, &parts);
    let stock = ids[&1];
    let hands = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    let mut y = Yard {
        w,
        _s: server,
        hands,
        slots: BTreeMap::new(),
        nodes: BTreeMap::new(),
        x,
        z,
    };
    let other = (order == ChangeAt::Wait).then(|| {
        y.walk(
            &[(2, (-7000, station)), (3, (-7000, -station))],
            "to a separate beam",
        );
        let crew = y.crew(2, &[3]);
        y.ok(
            2,
            "part:take",
            crew,
            Yard::part(ids[&2]),
            "the independent crew",
        );
        crew
    });
    y.walk(
        &[(0, (-4000, station)), (1, (-4000, -station))],
        "at the ends",
    );
    let crew = y.crew(0, &[1]);
    y.ok(0, "part:take", crew, Yard::part(stock), "the loose part");
    pass(&y.w, Duration::from_secs(2));
    assert_eq!(where_is(&y.w, stock).0, Some(crew));

    if matches!(order, ChangeAt::Held | ChangeAt::Moving) {
        let post = |dz: i64, top: u64| {
            let mut post = wall(&y.w, (x - 4000) * 1000, z * 1000 + dz);
            let Op::Place { fields, .. } = &mut post else {
                unreachable!()
            };
            fields.insert(
                import_eden::F_SOLIDS,
                Value::Array(vec![Value::Array(
                    [0, 0, 50, 50, 0, 0, top, 5, 0].map(Value::Uint).to_vec(),
                )]),
            );
            post
        };
        let edit = |seq, op| {
            super::super::member_bay::try_edit_from(&y.w, &socket, author, seq, &[op], true)
        };
        if order == ChangeAt::Moving {
            for (i, offset) in [(0, station), (1, -station)] {
                let goal = y.at(-4000, offset + 1800);
                y.hands[i].crew = Some(crew);
                y.hands[i].walk_to(y.w.ground, goal);
            }
            pass(&y.w, Duration::from_millis(350));
            let answer = edit(200, post(1_920_000, 1051));
            assert_eq!(answer.reason, "carry.occupied", "{answer:?}");
            for h in &mut y.hands {
                let walked = socket_end(&mut h.s);
                assert_eq!(walked.kind, 1, "{walked:?}");
            }
        } else {
            // The loose row ends at 1371 mm. The held beam ends
            // half a millimetre farther on, at 1371.5 mm.
            for (seq, dz, top) in [(100, 650_000, 1051), (130, 1_421_250, 1051)] {
                let answer = edit(seq, post(dz, top));
                assert_eq!(answer.reason, "carry.occupied", "{answer:?}");
                assert!(answer.names.is_empty());
            }
            for (seq, dz, top) in [(160, 650_000, 1050), (220, 1_421_500, 1051)] {
                let answer = edit(seq, post(dz, top));
                assert_eq!(answer.kind, 1, "{answer:?}");
                let removed = edit(
                    seq + 30,
                    Op::Remove {
                        node: Ref::Node(answer.names[&1]),
                    },
                );
                assert_eq!(removed.kind, 1, "{removed:?}");
            }
        }
        let end = y.hands[0].act("carry:set-down", crew, BTreeMap::new());
        assert_eq!(end.kind, 1, "{end:?}");
        // The answer can precede the last sample and the map transfer.
        for _ in 0..30 {
            if where_is(&y.w, stock).0 == Some(y.w.ground) {
                break;
            }
            pass(&y.w, Duration::from_millis(100));
        }
        assert_eq!(where_is(&y.w, stock).0, Some(y.w.ground));
        pass(&y.w, Duration::from_millis(100));
        let answers = super::lowering::retirement_answers(&y.w, &y.hands[0]);
        assert_eq!(answers.len(), 1);
        assert_eq!(answers[0].kind, 1);
        return;
    }

    let mut pile = on_ground(&y.w, &rules, kind, ((x - 4000) * 1000, z * 1000));
    if order == ChangeAt::Wait {
        let Op::Place { at, .. } = &mut pile else {
            unreachable!()
        };
        at.position.z += 600_000;
        at.orientation = Quat::from_yaw_mdeg(90_000).unwrap();
    }
    let create = |seq| {
        super::super::member_bay::edit_from(
            &y.w,
            &socket,
            author,
            seq,
            std::slice::from_ref(&pile),
            true,
        )[&1]
    };
    let mut obstacle = if matches!(
        order,
        ChangeAt::Before | ChangeAt::Remove | ChangeAt::NearEnd | ChangeAt::AtCommit
    ) {
        Some(create(100))
    } else {
        None
    };
    let (mut view, _) = served_copy(&y.w);
    let cursor = logged_all(&y.w).len();
    let at = world_tick(&y.w);
    y.hands[0].send("carry:set-down", crew, BTreeMap::new());
    track_said(&y.w, crew, "souls:set-down");
    let started = world_tick(&y.w);
    match order {
        ChangeAt::After => obstacle = Some(create(200)),
        ChangeAt::Wait => {
            let block = create(200);
            obstacle = Some(block);
            let held = where_is(&y.w, crew);
            // Another crew may place a beam nearby without freeing this
            // hold or being stalled by it.
            let goal = y.ground_at(-6800, 0);
            y.ok(
                2,
                "part:put",
                other.unwrap(),
                goal,
                "another crew puts its own beam down",
            );
            assert_eq!(
                where_is(&y.w, ids[&2]),
                (Some(y.w.ground), None, y.at(-6800, 0))
            );
            pass(&y.w, Duration::from_secs(3));
            assert_eq!(where_is(&y.w, crew), held);
            assert_eq!(where_is(&y.w, stock).0, Some(crew));
            let waits = logged(&y.w)
                .iter()
                .flat_map(|p| &p.effects)
                .flat_map(|e| e.events.iter().flatten())
                .filter(|e| {
                    e.name.as_str() == "souls:set-down-waiting"
                        && e.fields.get(&1) == Some(&crew.to_value())
                        && e.fields.get(&3)
                            == Some(&Value::Bytes(
                                sim::activity::carry::UNBALANCED.as_bytes().to_vec(),
                            ))
                })
                .count();
            assert_eq!(waits, 1, "one redacted reason during the hold");
            super::super::member_bay::edit_from(
                &y.w,
                &socket,
                author,
                300,
                &[Op::Remove {
                    node: Ref::Node(block),
                }],
                false,
            );
        }
        ChangeAt::Occupied => {
            // By this tick even the underside has entered the solid a
            // creator wants to add. The later write has to wait.
            pass(&y.w, Duration::from_millis(900));
            let got = super::super::member_bay::try_edit_from(
                &y.w,
                &socket,
                author,
                200,
                std::slice::from_ref(&pile),
                true,
            );
            assert_eq!(
                (got.kind, got.reason.as_str()),
                (2, "carry.lowering-occupied"),
                "{got:?}"
            );
        }
        ChangeAt::Remove | ChangeAt::NearEnd | ChangeAt::AtCommit => {
            if order == ChangeAt::NearEnd {
                pass(&y.w, Duration::from_millis(650));
            }
            // The last edit that the landing still meets: written in the tick the landing's own map is begun in. None is
            // written in the tick the landing is, since one map is made at a time (#10418).
            if order == ChangeAt::AtCommit {
                pass(&y.w, Duration::from_millis(700));
            }
            super::super::member_bay::edit_from(
                &y.w,
                &socket,
                author,
                200,
                &[Op::Remove {
                    node: Ref::Node(obstacle.unwrap()),
                }],
                true,
            );
        }
        _ => {}
    }
    let changed = world_tick(&y.w);
    match order {
        ChangeAt::NearEnd => assert_eq!(changed - started, 17),
        ChangeAt::AtCommit => assert_eq!(changed - started, 18),
        ChangeAt::Occupied => assert_eq!(changed - started, 20),
        _ => (),
    }
    println!("{tag} request {at} track {started} edit {changed}");
    pass(&y.w, Duration::from_secs(4));
    let end = where_is(&y.w, stock);
    let mut first = None;
    let mut last = None;
    let mut landed = None;
    let mut feet: BTreeMap<_, _> =
        y.w.souls
            .iter()
            .map(|s| {
                let id = body_of(&y.w, *s);
                (id, last_row_in(&logged_all(&y.w)[..cursor], id).unwrap().0)
            })
            .collect();
    let mut samples = 0;
    let mut previous = None;
    for row in &logged_all(&y.w)[cursor..] {
        if !row.effects.is_empty() {
            view.apply(row).unwrap();
        }
        if let Some(Value::Array(rows)) = row.rest.get(&answers::BODIES) {
            for (id, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                feet.insert(id, pose.position);
            }
        }
        let t = view.tree();
        let part = t.node(t.handle(stock).unwrap()).unwrap();
        let p = part.place().unwrap();
        let parent = part.parent().unwrap();
        let frame = sim::ground::scene::xform_to(
            t,
            t.handle(parent).unwrap(),
            t.handle(y.w.ground).unwrap(),
        )
        .unwrap();
        let pos = frame.point(p.position).unwrap();
        let rot = frame.rot.then(p.orientation).unwrap();
        let below = obstacle
            .and_then(|id| t.node(t.handle(id)?))
            .map_or(0, |n| {
                let p = n.place().unwrap();
                let boxes =
                    replica::kinds::solid::now(n.fields(), p.position, p.orientation).unwrap();
                boxes[0].y1
            });
        if parent == crew {
            let h = worldd::engine::holds_on(t, crew).unwrap();
            assert_eq!(h.load, stock);
            assert_eq!(h.holds.len(), 2);
            let n = t.node(t.handle(crew).unwrap()).unwrap();
            let members = replica::activity::Node::from_fields(n.fields())
                .unwrap()
                .members;
            assert_eq!(members.len(), 2);
            for m in members {
                let grip = h.of(m.body).unwrap().middle();
                let grip = pos.plus(rot.rotate(grip).unwrap()).unwrap();
                let d = grip.minus(feet[&m.body]).unwrap();
                assert!(
                    i128::from(d.x).pow(2) + i128::from(d.z).pow(2)
                        <= i128::from(sim::activity::carry::GRIP_REACH).pow(2),
                    "lost grip {d:?}"
                );
            }
            samples += 1;
        }
        let tick = row.rest.get(&answers::TICK).cloned();
        let boxes = replica::kinds::solid::now(part.fields(), pos, rot).unwrap();
        let bottom = boxes[0].y0;
        if let Some(was) = previous {
            assert!(
                was >= bottom && was - bottom <= 50_000,
                "{tag} lowered from {was} to {bottom}"
            );
        }
        previous = Some(bottom);
        if parent == y.w.ground && landed.is_none() {
            let Some(Value::Uint(t)) = tick else {
                panic!("missing tick");
            };
            landed = Some(t as i64);
        }
        last = Some((bottom, below));
        if bottom < below || (parent == y.w.ground && bottom != below) {
            first.get_or_insert((tick, bottom, below));
        }
    }
    assert_eq!(end.0, Some(y.w.ground));
    let reply = socket_end(&mut y.hands[0].s);
    let phases = track_phases(&y.w, crew);
    assert_eq!(
        phases.iter().filter(|s| *s == "souls:released").count(),
        1,
        "{tag}"
    );
    if order == ChangeAt::Wait {
        assert_eq!(
            phases.iter().filter(|s| *s == "souls:set-down").count(),
            2,
            "the hold is followed by a fresh track"
        );
    }
    println!("{tag} landed {landed:?} bad {first:?}");
    assert!(samples > 0);
    if matches!(order, ChangeAt::Before | ChangeAt::Clear) {
        assert_eq!(
            landed.unwrap() - started,
            if order == ChangeAt::Before { 19 } else { 21 }
        );
    }
    let height = if matches!(order, ChangeAt::Before | ChangeAt::After) {
        if kind == "mars:deck_beam" {
            102000
        } else {
            100000
        }
    } else {
        0
    };
    assert_eq!(last, Some((height, height)));
    assert_eq!(reply.kind, 1);
    assert!(first.is_none(), "{tag} {first:?}");
}
#[test]
fn i9351_beam_clear() {
    during_lowering("late-beam_clear", "mars:deck_beam", 1885, ChangeAt::Clear)
}
#[test]
fn i9351_beam_before() {
    during_lowering("late-beam_before", "mars:deck_beam", 1885, ChangeAt::Before)
}
#[test]
fn i9351_beam_after() {
    during_lowering("late-beam_after", "mars:deck_beam", 1885, ChangeAt::After)
}
#[test]
fn i9351_beam_remove() {
    during_lowering("late-beam_remove", "mars:deck_beam", 1885, ChangeAt::Remove)
}
#[test]
fn i9351_rail_clear() {
    during_lowering("late-rail_clear", "mars:timber_rail", 2000, ChangeAt::Clear)
}
#[test]
fn i9351_rail_before() {
    during_lowering(
        "late-rail_before",
        "mars:timber_rail",
        2000,
        ChangeAt::Before,
    )
}
#[test]
fn i9351_rail_after() {
    during_lowering("late-rail_after", "mars:timber_rail", 2000, ChangeAt::After)
}
#[test]
fn i9351_rail_remove() {
    during_lowering(
        "late-rail_remove",
        "mars:timber_rail",
        2000,
        ChangeAt::Remove,
    )
}

#[test]
fn i9351_an_offset_support_holds_the_descent_until_removed() {
    during_lowering("late-beam_wait", "mars:deck_beam", 1885, ChangeAt::Wait)
}

#[test]
fn i9351_no_placement_in_the_last_held_pose() {
    during_lowering(
        "late-beam_occupied",
        "mars:deck_beam",
        1885,
        ChangeAt::Occupied,
    )
}
#[test]
fn i9351_bearing_removed_near_the_end() {
    during_lowering("late-beam_near", "mars:deck_beam", 1885, ChangeAt::NearEnd)
}
#[test]
fn i9351_bearing_removed_at_commit() {
    during_lowering(
        "late-beam_commit",
        "mars:deck_beam",
        1885,
        ChangeAt::AtCommit,
    )
}

#[test]
fn i9386_a_creator_edit_must_clear_held_material_including_the_last_half_mm() {
    during_lowering("held-beam", "mars:deck_beam", 1885, ChangeAt::Held);
}

#[test]
fn i9386_a_crew_step_already_accepted_is_checked_before_a_material_write() {
    during_lowering("moving-beam", "mars:deck_beam", 1885, ChangeAt::Moving);
}

/// What a set-down over a thing lying under the held part ends as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rest {
    /// The part comes down and rests on the thing, its underside this high, µm.
    On(i64),
    /// The crew keeps the part: its rest there would not be level.
    Held,
}

/// #9320: a crew of two holds a part over the place it took it from, a creator lays another thing under it (`other`,
/// `dx` and `dz` mm from the part's own place, turned `yaw`), and the crew asks the ordinary set-down. Whatever the
/// In each of the eight placements below the two never share solid volume, before or after: the part rests on top of
/// the thing, or stays in its crew's hands as high as it was held. A set-down is lowered onto what is under it; it is
/// not a put at a named point.
fn set_down_over(
    tag: &str,
    kind: &str,
    other: &str,
    station: i64,
    (dx, dz, yaw): (i64, i64, i64),
    ends: Rest,
) {
    let d = scratch(tag);
    let _ = super::super::shade::shade_world(&d, false);
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let w = seed_entries(
        &d,
        &testworld::generate(1, 0).unwrap().text,
        2,
        ((x - 4000) / 1000, (z - 5000) / 1000),
        Some(&d.join("entries")),
    );
    let author = creator(0xe3);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let server = serve_clocked(&w, &socket);
    server.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let stock = on_ground(&w, &rules, kind, ((x - 4000) * 1000, z * 1000));
    let ids = super::super::member_bay::place(&w, &socket, author, &[stock]);
    let stock = ids[&1];
    let hands = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    let mut y = Yard {
        w,
        _s: server,
        hands,
        slots: BTreeMap::new(),
        nodes: BTreeMap::new(),
        x,
        z,
    };
    y.walk(
        &[(0, (-4000, station)), (1, (-4000, -station))],
        "at the ends",
    );
    let crew = y.crew(0, &[1]);
    y.ok(0, "part:take", crew, Yard::part(stock), "the loose part");
    pass(&y.w, Duration::from_secs(2));
    assert_eq!(where_is(&y.w, stock).0, Some(crew));
    let at = ((x - 4000 + dx) * 1000, (z + dz) * 1000);
    let mut under = on_ground(&y.w, &rules, other, at);
    let Op::Place { at, .. } = &mut under else {
        unreachable!()
    };
    at.orientation = Quat::from_yaw_mdeg(yaw).unwrap();
    let under = super::super::member_bay::edit_from(
        &y.w,
        &socket,
        author,
        100,
        std::slice::from_ref(&under),
        true,
    )[&1];
    let lay = where_is(&y.w, under);
    // Each one's solids in the ground's frame, wherever it is: on the ground or in its crew's slot.
    let boxes = |id: Id| {
        let (copy, _) = served_copy(&y.w);
        let t = copy.tree();
        let n = t.node(t.handle(id).unwrap()).unwrap();
        let at = n.place().unwrap();
        let from = t.handle(n.parent().unwrap()).unwrap();
        let frame = sim::ground::scene::xform_to(t, from, t.handle(y.w.ground).unwrap()).unwrap();
        let (p, q) = (
            frame.point(at.position).unwrap(),
            frame.rot.then(at.orientation).unwrap(),
        );
        replica::kinds::solid::now(n.fields(), p, q).unwrap()
    };
    let apart = |when: &str| {
        let (a, b) = (boxes(stock), boxes(under));
        assert!(!a.is_empty() && !b.is_empty(), "{tag}: both have solids");
        for i in &a {
            for j in &b {
                let band = i.y1.min(j.y1) - i.y0.max(j.y0);
                assert!(
                    band <= 0 || !sim::activity::carry::overlap(&i.ring, &j.ring),
                    "{tag} {when}: the two share {band} µm of height where their outlines cross: {i:?} {j:?}"
                );
            }
        }
        a[0].y0
    };
    let held_at = apart("before the set-down");
    y.hands[0].send("carry:set-down", crew, BTreeMap::new());
    pass(&y.w, Duration::from_secs(8));
    assert_eq!(where_is(&y.w, under), lay, "{tag}: the thing under moved");
    let (on, slot, p) = where_is(&y.w, stock);
    let underside = apart("after the set-down");
    if ends == Rest::Held {
        assert_eq!(on, Some(crew), "{tag}: the part left its crew, to {p:?}");
        let (copy, _) = served_copy(&y.w);
        let h = worldd::engine::holds_on(copy.tree(), crew).expect("the crew's holds");
        assert_eq!((h.load, h.holds.len()), (stock, 2), "{tag}");
        // Not part of the way down either: as high as it was held before the set-down was asked.
        assert_eq!(underside, held_at, "{tag}: the held part's underside");
        // What the set-down itself was answered, within the 8 s: never that it is done.
        y.hands[0]
            .s
            .set_read_timeout(Some(Duration::from_millis(500)))
            .unwrap();
        let mut answers = Vec::new();
        loop {
            let mut len = [0u8; 4];
            if y.hands[0].s.read_exact(&mut len).is_err() {
                break;
            }
            let mut frame = vec![0u8; u32::from_be_bytes(len) as usize];
            y.hands[0].s.read_exact(&mut frame).expect("a whole frame");
            let got = read_answer(&decode(&frame).expect("a frame").value);
            answers.push((got.kind, got.reason));
        }
        eprintln!("9320: {tag}: the set-down was answered {answers:?}");
        assert!(
            answers.iter().all(|(kind, _)| *kind != 1),
            "{tag}: {answers:?}"
        );
        assert_eq!(answers.last().map(|a| (a.0, a.1.as_str())), HELD, "{tag}");
        return;
    }
    assert_eq!((on, slot), (Some(y.w.ground), None), "{tag}: {p:?}");
    assert_eq!(Rest::On(underside), ends, "{tag}: the part's underside");
}

/// What a set-down that keeps the part in its crew's hands is last answered within 8 s.
const HELD: Option<(u64, &str)> = Some((2, "carry.unbalanced"));

const BEAM: &str = "mars:deck_beam";
const RAIL: &str = "mars:timber_rail";

#[test]
fn i9320_a_beam_set_down_over_a_rail_crossing_its_middle_rests_on_it() {
    let lies = (0, 0, 90_000);
    set_down_over(
        "down-beam-rail-across",
        BEAM,
        RAIL,
        1885,
        lies,
        Rest::On(100_000),
    );
}

#[test]
fn i9320_a_beam_set_down_over_a_rail_alongside_rests_on_it() {
    let lies = (30, 0, 0);
    set_down_over(
        "down-beam-rail-along",
        BEAM,
        RAIL,
        1885,
        lies,
        Rest::On(100_000),
    );
}

#[test]
fn i9320_a_beam_set_down_over_a_beam_crossing_its_middle_rests_on_it() {
    let lies = (0, 0, 90_000);
    set_down_over(
        "down-beam-beam-across",
        BEAM,
        BEAM,
        1885,
        lies,
        Rest::On(102_000),
    );
}

#[test]
fn i9320_a_beam_set_down_over_a_sheet_rests_on_it() {
    let lies = (0, 0, 0);
    let sheet = "mars:plywood_sheet";
    set_down_over("down-beam-sheet", BEAM, sheet, 1885, lies, Rest::On(19_000));
}

#[test]
fn i9320_a_beam_over_a_rail_crossing_off_its_middle_stays_held() {
    let lies = (0, 1000, 90_000);
    set_down_over("held-beam-rail-off", BEAM, RAIL, 1885, lies, Rest::Held);
}

#[test]
fn i9320_a_beam_over_a_beam_crossing_off_its_middle_stays_held() {
    let lies = (0, 1200, 90_000);
    set_down_over("held-beam-beam-off", BEAM, BEAM, 1885, lies, Rest::Held);
}

#[test]
fn i9320_a_beam_over_a_beam_alongside_half_under_it_stays_held() {
    let lies = (25, 0, 0);
    set_down_over("held-beam-beam-along", BEAM, BEAM, 1885, lies, Rest::Held);
}

#[test]
fn i9320_a_rail_over_a_beam_alongside_half_under_it_stays_held() {
    let lies = (25, 0, 0);
    set_down_over("held-rail-beam-along", RAIL, BEAM, 2000, lies, Rest::Held);
}
