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
    let d = scratch(tag);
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
            if order == ChangeAt::AtCommit {
                pass(&y.w, Duration::from_millis(750));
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
        ChangeAt::AtCommit => assert_eq!(changed - started, 19),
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

#[test]
fn i9382_observe_edit() {
    let tag="loaded-post";

    let station=1885;
    let case=std::env::var("PROBE").unwrap();
    let real=case.starts_with("wall");
    let busy=case.starts_with("busy");
    let count=case.trim_start_matches("busy").parse::<i64>().unwrap_or(1);
    let restart=case=="resumed";
    let moving=matches!(case.as_str(),"moving"|"leading"|"trailing"|"ahead");
    let bent=case.starts_with("bent");
    let kind=if bent{"mars:timber_bent"}else{"mars:deck_beam"};
    let leave=restart || case.ends_with("wait");
    let lower=case=="lower";
    let prep=case=="prep";
    let d = scratch(tag);
    // Load both families of parts. The ground itself has no plan or slots.
    let _ = super::super::shade::shade_world(&d, false);
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let w = seed_entries(
        &d,
        &testworld::generate(1, 0).unwrap().text,
        if busy{40}else{3},
        ((x - 4000) / 1000, (z - 5000) / 1000),
        Some(&d.join("entries")),
    );
    let author = creator(0xe3);
    static_creator(&w, author.0);
    let socket = d.join("s");
    if leave{short_walker(&w);}
    let server = if real {serve_env(&w,&socket,None,&[])}else{serve_clocked(&w, &socket)};
    server.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let stock = on_ground(&w, &rules, kind, ((x - 4000) * 1000, z * 1000));
    let mut parts = vec![stock];
    if busy{
        for i in 1..count{
            let mut other=on_ground(&w,&rules,kind,((x-4000+4000*i)*1000,z*1000));
            let Op::Place{name,..}=&mut other else{unreachable!()};
            *name=(1+i) as _;
            parts.push(other);
        }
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
    let history=matches!(case.as_str(),"undo"|"redo"|"check");
    let mut history_id=None;
    let mut original=wall(&y.w,(x-4000)*1000,(z+650)*1000);
    let Op::Place{fields,..}=&mut original else{unreachable!()};
    fields.insert(import_eden::F_SOLIDS,Value::Array(vec![Value::Array([0,0,50,50,0,1049,1051,5,0].map(int).to_vec())]));
    if history && case!="check"{
        let got=super::super::member_bay::try_edit_from(&y.w,&socket,author,100,&[original.clone()],true);
        println!("SEED {case} {got:?}");
        let id=got.names[&1];
        let remove=if case=="undo"{Asked::Batch(vec![Op::Remove{node:Ref::Node(id)}],None)}else{Asked::Undo};
        let reply=ask_history(&y.w,&socket,author,130,&remove,false);
        assert_eq!(reply.kind,1,"{reply:?}");
        history_id=Some(id);
    }
    let mut materials=vec![stock];
    if busy{
        for i in 1..count{
            let px=-4000+4000*i;
            let a=2*i as usize;
            y.walk(&[(a,(px,1885)),(a+1,(px,-1885))],"two ends");
            let c=y.crew(a,&[a+1]);
            let j=ids[&((1+i) as u64)];
            y.ok(a,"part:take",c,Yard::part(j),"the other load");
            materials.push(j);
        }
    }
    let stations=if bent{[(0,(-2650,0)),(1,(-5350,0))]}else{[(0,(-4000,station)),(1,(-4000,-station))]};
    y.walk(&stations,"at the ends");
    let crew=y.crew(0,&[1]);
    y.ok(0,"part:take",crew,Yard::part(stock),"take");
    pass(&y.w,Duration::from_secs(2));
    assert_eq!(where_is(&y.w,stock).0,Some(crew));

    let boxes=|t:&replica::tree::Tree,id:Id| {
        let n=t.node(t.handle(id).unwrap()).unwrap();
        let p=n.place().unwrap();
        let frame=sim::ground::scene::xform_to(t,t.handle(n.parent().unwrap()).unwrap(),t.handle(y.w.ground).unwrap()).unwrap();
        replica::kinds::solid::now(n.fields(),frame.point(p.position).unwrap(),frame.rot.then(p.orientation).unwrap()).unwrap()
    };
    let cursor=0;
    let (mut view,_)=served_copy(&y.w);
    let before=boxes(view.tree(),stock)[0].clone();
    if case=="tilt"{
        let [w,_,x,_]=Quat::from_yaw_mdeg(45000).unwrap().parts();
        let turn=Quat::new(w,x,0,0).unwrap();
        let base=Vec3::new(0,2_000_000,0);
        let t=view.tree();
        let node=t.node(t.handle(stock).unwrap()).unwrap();
        let tilted=replica::kinds::solid::now(node.fields(),base,turn).unwrap()[0].clone();
        let bottom=base.plus(turn.rotate(Vec3::new(0,0,1_371_000)).unwrap()).unwrap();
        let high=base.plus(turn.rotate(Vec3::new(0,0,-1_371_000)).unwrap()).unwrap();
        println!("TILT {tilted:?} low {bottom:?} high {high:?}");
        for (z,diff,projected) in [(bottom.z,-1,false),(bottom.z,0,false),(bottom.z,1,true),(high.z,1,true)]{
            let foot=[[-50000,z-50000],[50000,z-50000],[50000,z+50000],[-50000,z+50000]];
            let hit=tilted.y0<bottom.y+diff && sim::activity::carry::overlap(&foot,&tilted.ring);
            println!("CORNER {z} {diff} {hit} min_clearance_to_raised_end={}",high.y-50001-bottom.y-diff);
            assert_eq!(hit,projected);
        }
        return;
    }
    println!("BEFORE {case} {:?} {} {}",before.ring,before.y0,before.y1);
    if leave {
        let goal=y.at(-4000,-700);
        y.hands[2].walk_to(y.w.ground,goal);
        let r=socket_end(&mut y.hands[2].s);
        println!("ENTER {case} {r:?} {:?}",last_row_in(&logged_all(&y.w),body_of(&y.w,y.w.souls[2])));
        assert_eq!(r.kind,1);
        y.hands[0].send("activity:leave",crew,BTreeMap::new());
        pass(&y.w,Duration::from_millis(500));
        let words=logged_all(&y.w).iter().skip(cursor).flat_map(|p|&p.effects).flat_map(|e|e.events.iter().flatten()).map(|e|e.name.as_str().to_owned()).collect::<Vec<_>>();
        println!("WORDS {case} {words:?}");
        assert!(words.iter().any(|e|e=="souls:set-down-waiting"));
    }
    if moving{
        for (i,(_,z)) in stations{
            let goal=y.at(-4000,z+1800);
            y.hands[i].crew=Some(crew);
            y.hands[i].walk_to(y.w.ground,goal);
        }
        pass(&y.w,Duration::from_millis(350));
    }
    if restart{
        let tick=world_tick(&y.w);
        y.hands.clear();
        y._s.child.kill().unwrap();
        y._s.child.wait().unwrap();
        CLOCKS.lock().unwrap().remove(&y.w.dir);
        let file=y.w.dir.with_file_name("offset");
        let epoch=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_micros() as i64;
        std::fs::write(&file,((tick+1)*TICK_US-epoch).to_string()).unwrap();
        y._s=serve_env(&y.w,&socket,None,&[("WORLDD_TEST_CLOCK_STEP",file.to_str().unwrap())]);
        y._s.line("listening ",15);
        y.hands=y.w.souls.iter().map(|s|{let mut h=Hand::new(&socket,&y.w,*s); h.sequence=500;h}).collect();
        let rows=logged_all(&y.w);
        println!("START {tick} {:?}",rows.iter().filter_map(|r|r.rest.get(&answers::TICK)).filter(|v|matches!(v,Value::Uint(t) if *t>tick as u64)).next());
    }
    if lower||prep{
        y.hands[0].send("carry:set-down",crew,BTreeMap::new());
        track_said(&y.w,crew,"souls:set-down");
        println!("TRACK {case} {}",world_tick(&y.w));
        pass(&y.w,Duration::from_millis(if prep{950}else{500}));
    }
    let diff=if case.ends_with("gap"){-1}else if case.ends_with("touch"){0}else{1};
    assert_eq!(before.y0%1000,0);
    let top=before.y0/1000+diff;
    let p=if case=="leading"{y.at(-4000,1920)}else if case=="trailing"{y.at(-4000,-930)}else if case=="ahead"{y.at(-4000,1980)}else if case.starts_with("odd"){
        let edge=if case=="oddgap"{1371501}else if case=="oddcontact"{1371500}else{1371250};
        let mut p=y.at(-4000,0);p.z+=edge+50000;p
    }else if restart{y.at(-4300,650)}
    else if busy || case=="far"{y.at(-9000,5000)}else if case=="bent-opening"{y.at(-4000,0)}else if bent{
        let target=before.ring;
        let mean=|k:usize|target.iter().map(|r|r[k]).sum::<i64>()/4;
        Vec3::new(mean(0),0,mean(1))
    }else{y.at(-4000,650)};
    println!("GEOMETRY {case} {:?}",boxes(view.tree(),stock));
    let mut post=wall(&y.w,p.x,p.z);
    let Op::Place{fields,..}=&mut post else{unreachable!()};
    fields.insert(import_eden::F_SOLIDS,Value::Array(vec![Value::Array([0,0,50,50,0,0,top,5,0].map(int).to_vec())]));
    let t=world_tick(&y.w);
    let request=match case.as_str(){"undo"=>Asked::Undo,"redo"=>Asked::Redo,_=>Asked::Batch(vec![original],None)};
    let got=if matches!(case.as_str(),"ancestor"|"remove") {
        let mut root=wall(&y.w,p.x-3000000,p.z);
        let Op::Place{fields,..}=&mut root else{unreachable!()};
        fields.insert(import_eden::F_SOLIDS,Value::Array(vec![]));
        let mut child=post.clone();
        let Op::Place{name,parent,at,..}=&mut child else{unreachable!()};
        *name=2;*parent=Ref::New(1);at.position=Vec3::ZERO;at.support=Support::None;
        let got=super::super::member_bay::try_edit_from(&y.w,&socket,author,150,&[root,child],true);
        println!("NEST {case} {got:?}");
        let id=got.names[&1];
        let Op::Place{at,..}=post else{unreachable!()};
        let action=if case=="remove"{Op::Remove{node:Ref::Node(id)}}else{Op::Move{node:Ref::Node(id),at}};
        super::super::member_bay::try_edit_from(&y.w,&socket,author,200,&[action],true)
    }else if history{ask_history(&y.w,&socket,author,200,&request,case=="check")}else{super::super::member_bay::try_edit_from(&y.w,&socket,author,200,&[post],true)};
    println!("ANSWER {case} {} {} {got:?}",t,world_tick(&y.w));
    if history {
        let (snapshot,_)=served_copy(&y.w);
        if let Some(id)=history_id{assert!(snapshot.tree().handle(id).is_none());}
    }
    let post=got.names.get(&1).copied();
    if busy {assert_eq!(got.kind,1);
        let removed=super::super::member_bay::try_edit_from(&y.w,&socket,author,300,&[Op::Remove{node:Ref::Node(got.names[&1])}],true); assert_eq!(removed.kind,1);return;}
    if !lower && !prep && let Some(id)=post{
        let rm=super::super::member_bay::try_edit_from(&y.w,&socket,author,300,&[Op::Remove{node:Ref::Node(id)}],true);
        println!("CLEAR {case} {rm:?}");
    }
    if moving{
        for i in [0,1]{println!("WALK {case} {i} {:?}",socket_end(&mut y.hands[i].s));}
    }
    if leave{
        let goal=y.at(-2500,-700);
        y.hands[2].walk_to(y.w.ground,goal);
        let r=socket_end(&mut y.hands[2].s);
        println!("EXIT {case} {r:?}");
    }else if !lower && !prep{
        y.hands[0].send("carry:set-down",crew,BTreeMap::new());
    }
    pass(&y.w,Duration::from_secs(3));
    let mut first=None;
    let mut seen=false;
    let mut transferred=false;
    if !restart{
        let reply=socket_end(&mut y.hands[0].s);
        println!("END {case} {reply:?}");
        assert_eq!(reply.kind,1,"{reply:?}");
    }
    let rows=logged_all(&y.w);
    let mut previous=None;
    for (index,row) in rows.iter().enumerate().skip(cursor){
        if row.effects.first().is_none_or(|e|e.envelope.sequence<view.tree().next()){continue;}
        view.apply(row).unwrap();
        let t=view.tree();
        let tick=row.rest.get(&answers::TICK);
        let b=boxes(t,stock)[0].clone();
        if moving && matches!(tick,Some(Value::Uint(158..=159))){println!("ENDPOINT {case} {tick:?} {b:?}");}
        if restart && matches!(tick,Some(Value::Uint(228..=231))){
            println!("RECOVERY {tick:?} {b:?}");
        }
        let held=t.node(t.handle(stock).unwrap()).unwrap().parent()==Some(crew);
        if let Some(id)=post && t.handle(id).is_some(){
            let q=boxes(t,id)[0].clone();
            let overlap=sim::activity::carry::overlap(&q.ring,&b.ring);
            if !seen && case.starts_with("odd"){
                let stock_edge=b.ring.iter().map(|r|r[1]).max().unwrap();
                let post_edge=q.ring.iter().map(|r|r[1]).min().unwrap();
                println!("ODD {case} solid={stock_edge} material={} post={post_edge} penetration={} overlap={overlap}",stock_edge+500,stock_edge+500-post_edge);
            }
            if busy && !seen{
                for load in &materials{
                    let node=t.node(t.handle(*load).unwrap()).unwrap();
                    assert_eq!(node.slot(),Some(sim::activity::carry::SLOT));
                }
                for count in [1,4,8]{
                    let mut times=Vec::new();
                    for _ in 0..1000{
                        let start=std::time::Instant::now();
                        let changed=sim::ground::scene::solids_under(t,t.handle(id).unwrap(),t.handle(y.w.ground).unwrap()).unwrap();
                        for load in &materials[..count]{
                            let hit=boxes(t,*load).iter().any(|s|changed.iter().any(|u|u.y0<s.y1&&u.y1>s.y0&&sim::activity::carry::overlap(&s.ring,&u.ring)));
                            assert!(!std::hint::black_box(hit));
                        }
                        times.push(start.elapsed().as_nanos());
                    }
                    times.sort();
                    println!("COST souls={} {count} p50={} p95={} max={}", y.w.souls.len(),times[500],times[950],times[999]);
                }
            }
            if !seen{println!("PREVIOUS {case} {previous:?} feet={:?}",last_row_in(&rows[..=index],body_of(&y.w,y.w.souls[0])));
            println!("WRITE {case} {tick:?} held={held} stock={:?} [{} {}] base={:?} [{} {}] overlap={overlap}",b.ring,b.y0,b.y1,q.ring,q.y0,q.y1);seen=true;}
            if overlap&&q.y1>b.y0 && q.y0<b.y1{first.get_or_insert((tick.cloned(),q.y1-b.y0));}
        }
        previous=Some((tick.cloned(),b.ring));
        if !held&&!transferred{transferred=true;println!("TRANSFER {case} {tick:?} {:?}",b.ring);}
    }
    let after=where_is(&y.w,stock);
    println!("OUTCOME {case} first={first:?} seen={seen} landed={transferred} {after:?}");
    assert_eq!(after.0,Some(y.w.ground));

    assert!(first.is_none());
    if history {
        let retry=ask_history(&y.w,&socket,author,400,&request,false);
        println!("RETRY {case} {retry:?}");
        assert_eq!(retry.kind,1);
        if let Some(id)=history_id{assert!(served_copy(&y.w).0.tree().handle(id).is_some());}
    }
    if case=="ahead" {assert_eq!(got.reason,"edit.would-bury");}else if prep||lower||restart{assert_eq!(got.reason,"carry.lowering-occupied");}
    else if matches!(case.as_str(),"far"|"busy1"|"busy4"|"busy8"|"remove"|"ahead"|"gap"|"touch"|"oddgap"|"oddcontact"|"busy"|"bent-opening"){assert_eq!(got.kind,1);}
    else {assert_eq!(got.reason,"carry.occupied");}
}

fn ask_history(w:&Seeded,socket:&Path,author:(Id,Actor),first:u64,request:&Asked,check:bool)->Got{
    let mut maker=connect_socket(socket);
    let mut version=served_copy(w).0.version();
    for seq in first..first+10 {
        let i=Intent{actor:author.1,verb:Name::new(VERB).unwrap(),target:None,parameters:replica::edit::wire::with_check(parameters_of(request),check),sequence:seq,basis:basis(w.root.scope(),version),expiry:i64::MAX,resources:Vec::new(),fallbacks:Vec::new(),replaces:None,body:None,reflex:false};
        let bytes=encode(&i.to_value()).unwrap();
        maker.write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes()).unwrap();
        maker.write_all(&bytes).unwrap();
        clock_sent(&maker,clock_of(&w.dir).as_ref(),author.0,seq);
        let r=socket_end(&mut maker);
        if r.reason!="edit.stale"{return r;}
        version=r.version;
    }
    panic!("no timely answer")
}

fn short_walker(w: &Seeded) {
    use replica::rules::json;
    const SHORT_MM:i64=700;
    let bodies = format!(
        r#"{{"format":"souls/bodies/1","bodies":[{{"preset":"short","hash":"{}","size":"standard","height":{SHORT_MM},"hover":0}}]}}"#,
        "31".repeat(32)
    );
    std::fs::write(w.dir.join("bodies.json"), bodies).unwrap();
    let file = w.dir.join("world.json");
    let mut meta = json::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let json::Value::Obj(top) = &mut meta else {
        panic!("world")
    };
    let (_, json::Value::Arr(rows)) = top.iter_mut().find(|(k, _)| k == "souls").unwrap() else {
        panic!("souls")
    };
    let json::Value::Arr(third) = &mut rows[2] else {
        panic!("third walker")
    };
    assert_eq!(third.len(), 3);
    third.push(json::Value::s("short"));
    std::fs::write(file, meta.to_json()).unwrap();
}
