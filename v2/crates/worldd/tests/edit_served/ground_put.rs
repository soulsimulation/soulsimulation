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
    NearEnd,
    AtCommit,
    Retire(FinalRest),
    Pending(FinalRest),
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum FinalRest {
    Clear,
    Added,
    Removed,
    Edge,
    Pen,
    Stranger {
        walls: bool,
    },
    Commit {
        when: i64,
        reverse: bool,
        requested: bool,
    },
}

// Count terminal records by the exact actor and sequence, including
// those without any motion in their part of the log.
fn retirement_answers(w: &Seeded, hand: &Hand) -> Vec<Got> {
    let actor = Value::Map(BTreeMap::from([
        (1, Value::Uint(1)),
        (2, hand.soul.to_value()),
    ]));
    let key = Value::Bytes(encode(&actor).unwrap());
    logged_all(w)
        .iter()
        .flat_map(|p| match p.rest.get(&answers::ANSWERED) {
            Some(Value::Array(rows)) => rows.as_slice(),
            _ => &[],
        })
        .filter_map(|row| {
            let Value::Map(row) = row else {
                return None;
            };
            if row.get(&1) != Some(&key) || row.get(&2) != Some(&Value::Uint(hand.sequence)) {
                return None;
            }
            let Value::Bytes(frame) = row.get(&4)? else {
                panic!("missing reply")
            };
            (!answers::is_progress(frame)).then(|| read_answer(&decode(frame).unwrap().value))
        })
        .collect()
}

fn during_lowering(tag: &str, kind: &str, station: i64, order: ChangeAt) {
    let pending = matches!(order, ChangeAt::Pending(_));
    let order = if let ChangeAt::Pending(last) = order {
        ChangeAt::Retire(last)
    } else {
        order
    };
    let d = scratch(tag);
    // Load both families of parts. The ground itself has no plan or slots.
    let _ = super::super::shade::shade_world(&d, false);
    let stranger = matches!(order, ChangeAt::Retire(FinalRest::Stranger { .. }));
    if stranger {
        for (kind, width) in [("side", 2200), ("back", 3200)] {
            let entry = format!(
                r#"{{"format":"souls-entry/1","kind":"yard:{kind}","owner":"thing",
              "geometry":{{"bounds_mm":[{width},2400,100]}},
              "motion":{{"how":"fixed"}},"loose":{{"ever":true}},"text":{{"card":"card"}},"card":{{"text":"card"}}}}"#
            );
            std::fs::write(d.join(format!("entries/yard_{kind}.json")), entry).unwrap();
        }
    }
    if order == ChangeAt::Retire(FinalRest::Pen) {
        std::fs::write(d.join("entries/yard_post.json"),r#"{"format": "souls-entry/1", "kind": "yard:post", "owner": "thing",
          "geometry": {"bounds_mm": [200, 2400, 200]},
          "motion": {"how": "fixed"}, "loose": {"ever": true}, "text": {"card": "card"}, "card": {"text": "card"}}"#).unwrap();
    }
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let w = seed_entries(
        &d,
        &testworld::generate(1, 0).unwrap().text,
        if order == ChangeAt::Wait {
            4
        } else if stranger {
            3
        } else {
            2
        },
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

    let mut pile = on_ground(&y.w, &rules, kind, ((x - 4000) * 1000, z * 1000));
    if matches!(
        order,
        ChangeAt::Wait
            | ChangeAt::Retire(FinalRest::Edge | FinalRest::Pen | FinalRest::Stranger { .. })
    ) {
        let Op::Place { at, .. } = &mut pile else {
            unreachable!()
        };
        at.position.z += 600_000;
        at.orientation = Quat::from_yaw_mdeg(90_000).unwrap();
    }
    if stranger {
        y.walk(&[(2, (-3200, 0))], "stand on the way to the east");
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

    if let ChangeAt::Retire(last) = order {
        let old = (last == FinalRest::Removed).then(|| create(100));
        let reverse = matches!(last, FinalRest::Commit { reverse: true, .. });
        let first_index = usize::from(reverse);
        let second = 1 - first_index;
        let (mut view, _) = served_copy(&y.w);
        let index = logged_all(&y.w).len();
        let request = (pending
            || matches!(
                last,
                FinalRest::Commit {
                    requested: true,
                    ..
                }
            ))
        .then(|| {
            let mut hand = Hand::new(&socket, &y.w, y.hands[second].soul);
            hand.sequence = y.hands[second].sequence;
            hand.send("carry:set-down", crew, BTreeMap::new());
            y.hands[second].sequence = hand.sequence;
            track_said(&y.w, crew, "souls:set-down");
            assert!(retirement_answers(&y.w, &hand).is_empty());
            hand
        });
        y.hands[first_index].send_to(answers::LEAVE, None, BTreeMap::new());
        let first = socket_end(&mut y.hands[first_index].s);
        assert_eq!(first.kind, 1, "{first:?}");
        track_said(&y.w, crew, "souls:set-down");
        let start = world_tick(&y.w);
        pass(&y.w, Duration::from_millis(300));
        match last {
            FinalRest::Added | FinalRest::Edge => {
                create(200);
            }
            FinalRest::Stranger { walls } => {
                // A 204 mm stack would cut the pen's only opening.
                // A loose 102 mm beam on the floor is stepped over.
                let mut ops = vec![pile.clone()];
                if walls {
                    for (kind, dx, dz) in [
                        ("yard:side", 1200, -950),
                        ("yard:side", 1200, 2150),
                        ("yard:back", 2350, 600),
                    ] {
                        let mut wall = on_ground(
                            &y.w,
                            &rules,
                            kind,
                            ((x - 4000 + dx) * 1000, (z + dz) * 1000),
                        );
                        if let Op::Place { name, at, .. } = &mut wall {
                            *name = ops.len() as u64 + 1;
                            if kind == "yard:back" {
                                at.orientation = Quat::from_yaw_mdeg(90_000).unwrap();
                            }
                        }
                        ops.push(wall);
                    }
                }
                super::super::member_bay::edit_from(&y.w, &socket, author, 200, &ops, true);
            }
            FinalRest::Pen => {
                let mut ops = vec![pile.clone()];
                for (dx, dz) in [(-175, -600), (175, -600), (0, 1550)] {
                    let mut post = on_ground(
                        &y.w,
                        &rules,
                        "yard:post",
                        ((x - 4000 + dx) * 1000, (z + dz) * 1000),
                    );
                    if let Op::Place { name, .. } = &mut post {
                        *name = ops.len() as u64 + 1;
                    }
                    ops.push(post);
                }
                super::super::member_bay::edit_from(&y.w, &socket, author, 200, &ops, true);
            }
            FinalRest::Removed => {
                super::super::member_bay::edit_from(
                    &y.w,
                    &socket,
                    author,
                    200,
                    &[Op::Remove {
                        node: Ref::Node(old.unwrap()),
                    }],
                    true,
                );
            }
            FinalRest::Commit { when, .. } => {
                let track=logged_all(&y.w).into_iter().flat_map(|p|p.effects).flat_map(|e|e.events.into_iter().flatten())
                    .find(|ev|ev.name.as_str()=="souls:carry-track" && ev.fields[&1]==crew.to_value() && matches!(&ev.fields[&3],Value::Text(phase) if phase.as_str()=="souls:set-down")).unwrap();
                let Value::Uint(until) = track.fields[&5] else {
                    panic!("missing end")
                };
                let n = until as i64 / TICK_US - 1 + when - world_tick(&y.w);
                assert!(n > 0);
                pass(&y.w, Duration::from_micros((n * TICK_US) as u64));
            }
            FinalRest::Clear => {}
        }
        let (copy, _) = served_copy(&y.w);
        let t = copy.tree();
        let member =
            replica::activity::Node::from_fields(t.node(t.handle(crew).unwrap()).unwrap().fields())
                .unwrap()
                .members;
        assert_eq!(member.len(), 1);
        let part = t.node(t.handle(stock).unwrap()).unwrap();
        let after = matches!(last, FinalRest::Commit { when: 1.., .. });
        let parent = if after { y.w.ground } else { crew };
        assert_eq!(part.parent(), Some(parent));
        let frame = sim::ground::scene::xform_to(
            t,
            t.handle(parent).unwrap(),
            t.handle(y.w.ground).unwrap(),
        )
        .unwrap();
        let held = frame.point(part.place().unwrap().position).unwrap();
        let asked = world_tick(&y.w);
        if let Some(hand) = &request {
            assert!(retirement_answers(&y.w, hand).is_empty());
        }
        y.hands[second].send_to(answers::LEAVE, None, BTreeMap::new());
        let got = socket_end(&mut y.hands[second].s);
        assert_eq!(got.kind, 1, "{got:?}");
        let end = world_tick(&y.w);
        assert_eq!(end, asked + 1);
        pass(&y.w, Duration::from_secs(2));
        let mut transfers = 0;
        let mut removed = 0;
        let mut waits = 0;
        for hand in y.hands.iter().take(2) {
            let replies = retirement_answers(&y.w, hand);
            assert_eq!(replies.len(), 1, "one terminal reply");
            assert_eq!(replies[0].kind, 1);
        }
        for row in &logged_all(&y.w)[index..] {
            if !row.effects.is_empty() {
                view.apply(row).unwrap();
            }
            assert!(view.tree().handle(stock).is_some());
            for effect in &row.effects {
                for event in effect.events.iter().flatten() {
                    if event.name.as_str() == "souls:set-down-waiting" {
                        let rule = if last == FinalRest::Pen {
                            "carry.no-clear-ground"
                        } else {
                            sim::activity::carry::UNBALANCED
                        };
                        assert_eq!(event.fields[&3], Value::Bytes(rule.as_bytes().to_vec()));
                        waits += 1;
                    }
                }
                if let Body::Changes(cs) = &effect.body {
                    for c in cs {
                        if let replica::effects::Change::Remove { node } = &c.change {
                            assert_ne!(*node, stock);
                            if *node == crew {
                                assert_eq!(transfers, 1);
                                removed += 1;
                            }
                        }
                    }
                }
                if let Body::Transfer(TransferRec::Leave { node, .. }) = &effect.body
                    && *node == stock
                {
                    transfers += 1;
                }
            }
        }
        assert_eq!((transfers, removed), (1, 1));
        assert_eq!(
            waits,
            usize::from(matches!(
                last,
                FinalRest::Pen | FinalRest::Edge | FinalRest::Stranger { .. }
            ))
        );
        let t = view.tree();
        assert!(t.handle(crew).is_none());
        let replayed = t.node(t.handle(stock).unwrap()).unwrap();
        assert_eq!(replayed.parent(), Some(y.w.ground));
        assert_eq!(
            track_phases(&y.w, crew)
                .iter()
                .filter(|p| p.as_str() == "souls:released")
                .count(),
            usize::from(last != FinalRest::Pen)
        );
        let (on, slot, at) = where_is(&y.w, stock);
        println!(
            "retire9351 {last:?} track={start} asked={asked} end={end} held={held:?} placed={at:?} phases={:?}",
            track_phases(&y.w, crew)
        );
        assert_eq!((on, slot), (Some(y.w.ground), None));
        assert_eq!(replayed.place().unwrap().position, at);
        match last {
            FinalRest::Clear | FinalRest::Removed | FinalRest::Commit { .. } => {
                assert_eq!(at, y.at(-4000, 0))
            }
            FinalRest::Added | FinalRest::Edge => assert_eq!(
                at,
                Vec3::new(
                    held.x,
                    102_000,
                    held.z + if last == FinalRest::Edge { 600_000 } else { 0 }
                )
            ),
            FinalRest::Stranger { .. } => {
                // The eastward slide would cross this person. The
                // equally near westward one clears both them and the stock.
                assert_eq!(at, Vec3::new(held.x - 1_400_000, 0, held.z));
                let who = body_of(&y.w, y.w.souls[2]);
                let pos = last_row_in(&logged_all(&y.w), who).unwrap().0;
                let d = pos.minus(y.at(-3200, 0)).unwrap();
                assert!(d.x.abs() < 20_000 && d.z.abs() < 20_000);
                y.walk(&[(2, (-6500, 0))], "still able to walk through the opening");
            }
            FinalRest::Pen => {
                assert!(
                    y._s.line("worldd: carry.no-clear-ground:", 10)
                        .contains("unsupported")
                );
                assert!(held.y > 102_000);
                assert_eq!(at, held)
            }
        }
        if let Some(hand) = &request {
            let replies = retirement_answers(&y.w, hand);
            assert_eq!(replies.len(), 1, "one terminal request answer");
            let got = &replies[0];
            println!("explicit {last:?} {got:?}");
            if matches!(last, FinalRest::Edge | FinalRest::Pen) {
                assert_eq!((got.kind, got.reason.as_str()), (2, "act.interrupted"));
                let outcome = if last == FinalRest::Pen {
                    "unsupported"
                } else {
                    "another place"
                };
                assert!(got.detail.contains(outcome));
            } else {
                assert_eq!(got.kind, 1);
            }
        }
        return;
    }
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
fn i9351_last_retire_clear() {
    during_lowering(
        "last-retire-clear",
        "mars:deck_beam",
        1885,
        ChangeAt::Retire(FinalRest::Clear),
    )
}

#[test]
fn i9351_last_retire_added() {
    during_lowering(
        "last-retire-added",
        "mars:deck_beam",
        1885,
        ChangeAt::Retire(FinalRest::Added),
    )
}

#[test]
fn i9351_last_retire_removed() {
    during_lowering(
        "last-retire-removed",
        "mars:deck_beam",
        1885,
        ChangeAt::Retire(FinalRest::Removed),
    )
}

#[test]
fn i9351_last_retire_edge() {
    during_lowering(
        "last-retire-edge",
        "mars:deck_beam",
        1885,
        ChangeAt::Retire(FinalRest::Edge),
    )
}

#[test]
fn i9351_last_retire_pen() {
    during_lowering(
        "last-retire-pen",
        "mars:deck_beam",
        1885,
        ChangeAt::Retire(FinalRest::Pen),
    )
}

#[test]
fn i9357_last_retire_previous() {
    during_lowering(
        "last-retire-previous",
        "mars:deck_beam",
        1885,
        ChangeAt::Retire(FinalRest::Commit {
            when: -1,
            reverse: false,
            requested: false,
        }),
    )
}

#[test]
fn i9357_last_retire_at() {
    during_lowering(
        "last-retire-at",
        "mars:deck_beam",
        1885,
        ChangeAt::Retire(FinalRest::Commit {
            when: 0,
            reverse: false,
            requested: false,
        }),
    )
}

#[test]
fn i9357_last_retire_other_order() {
    during_lowering(
        "last-retire-other_order",
        "mars:deck_beam",
        1885,
        ChangeAt::Retire(FinalRest::Commit {
            when: 0,
            reverse: true,
            requested: false,
        }),
    )
}

#[test]
fn i9357_last_retire_after() {
    during_lowering(
        "last-retire-after",
        "mars:deck_beam",
        1885,
        ChangeAt::Retire(FinalRest::Commit {
            when: 3,
            reverse: true,
            requested: false,
        }),
    )
}

#[test]
fn i9357_last_retire_rail() {
    during_lowering(
        "last-retire-rail",
        "mars:timber_rail",
        2000,
        ChangeAt::Retire(FinalRest::Commit {
            when: 0,
            reverse: true,
            requested: false,
        }),
    )
}

#[test]
fn i9357_last_retire_requested() {
    during_lowering(
        "last-retire-requested",
        "mars:deck_beam",
        1885,
        ChangeAt::Retire(FinalRest::Commit {
            when: 0,
            reverse: false,
            requested: true,
        }),
    )
}

#[test]
fn i9351_last_retire_beside_another_body() {
    during_lowering(
        "last-retire-beside",
        "mars:deck_beam",
        1885,
        ChangeAt::Retire(FinalRest::Stranger { walls: false }),
    )
}
#[test]
fn i9351_last_retire_keeps_the_pen_open() {
    during_lowering(
        "last-retire-pen-open",
        "mars:deck_beam",
        1885,
        ChangeAt::Retire(FinalRest::Stranger { walls: true }),
    )
}

#[test]
fn i9357_pending_last_retire_added() {
    during_lowering(
        "last-pending-added",
        "mars:deck_beam",
        1885,
        ChangeAt::Pending(FinalRest::Added),
    )
}

#[test]
fn i9357_pending_last_retire_removed() {
    during_lowering(
        "last-pending-removed",
        "mars:deck_beam",
        1885,
        ChangeAt::Pending(FinalRest::Removed),
    )
}

#[test]
fn i9357_pending_last_retire_edge() {
    during_lowering(
        "last-pending-edge",
        "mars:deck_beam",
        1885,
        ChangeAt::Pending(FinalRest::Edge),
    )
}

#[test]
fn i9357_pending_last_retire_pen() {
    during_lowering(
        "last-pending-pen",
        "mars:deck_beam",
        1885,
        ChangeAt::Pending(FinalRest::Pen),
    )
}
