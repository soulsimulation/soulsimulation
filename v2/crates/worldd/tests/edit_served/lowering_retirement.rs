//! Immediate last retirement at different points in the descent.
//! Replay the stock and crew before checking the three possible replies.
use super::*;
use replica::effects::{Body, TransferRec};
use sim::activity::carry::grips::{GRIPS, Holds, RELEASED};

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(super) enum FinalRest {
    Clear,
    LateWall,
    Observed { walk: bool, reverse: bool },
    Added,
    Removed,
    Edge,
    Pen,
    Stranger { walls: bool },
    Commit { when: i64, reverse: bool },
}

// Count terminal records by the exact actor and sequence, including
// those without any motion in their part of the log.
pub(in super::super) fn retirement_answers(w: &Seeded, hand: &Hand) -> Vec<Got> {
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

pub(super) fn run(test: Lowering, last: FinalRest, pending: bool) {
    let Lowering {
        mut y,
        stock,
        crew,
        pile,
        author,
        socket,
        ..
    } = test;
    let (x, z) = (y.x, y.z);
    let (_, rules) = served_copy(&y.w);
    let create = |seq| {
        member_bay::edit_from(
            &y.w,
            &socket,
            author,
            seq,
            std::slice::from_ref(&pile),
            true,
        )[&1]
    };

    let old = matches!(
        last,
        FinalRest::Removed | FinalRest::LateWall | FinalRest::Observed { .. }
    )
    .then(|| create(100));
    let reverse = matches!(
        last,
        FinalRest::Commit { reverse: true, .. } | FinalRest::Observed { reverse: true, .. }
    );
    let first_index = usize::from(reverse);
    let second = 1 - first_index;
    let (mut view, _) = served_copy(&y.w);
    let index = logged_all(&y.w).len();
    let request = pending.then(|| {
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
        FinalRest::Stranger { .. } | FinalRest::LateWall => {
            let walls = last != FinalRest::Stranger { walls: false };
            // A 204 mm stack would cut the pen's only opening.
            // A loose 102 mm beam on the floor is stepped over.
            let mut ops = if last == FinalRest::LateWall {
                Vec::new()
            } else {
                vec![pile.clone()]
            };
            if walls {
                // Leave the second carrier clear of the end post.
                let (centre, side) = if last == FinalRest::LateWall {
                    (0, 1450)
                } else {
                    (600, 1200)
                };
                for (kind, dx, dz) in [
                    ("yard:side", side, centre - 1550),
                    ("yard:side", side, centre + 1550),
                    ("yard:back", side + 1150, centre),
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
            member_bay::edit_from(&y.w, &socket, author, 200, &ops, true);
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
            member_bay::edit_from(&y.w, &socket, author, 200, &ops, true);
        }
        FinalRest::Removed => {
            member_bay::edit_from(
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
            let track = logged_all(&y.w)
                .into_iter()
                .flat_map(|p| p.effects)
                .flat_map(|e| e.events.into_iter().flatten())
                .find(|ev| {
                    ev.name.as_str() == "souls:carry-track"
                        && ev.fields[&1] == crew.to_value()
                        && ev.fields[&3] == Value::Text(Name::new("souls:set-down").unwrap())
                })
                .unwrap();
            let Value::Uint(until) = track.fields[&5] else {
                panic!("missing end")
            };
            let n = until as i64 / TICK_US - 1 + when - world_tick(&y.w);
            assert!(n > 0);
            pass(&y.w, Duration::from_micros((n * TICK_US) as u64));
        }
        FinalRest::Observed { walk: true, .. } => {
            y.walk(&[(2, (-3200, 200))], "the third person moves");
        }
        FinalRest::Clear | FinalRest::Observed { walk: false, .. } => {}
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
    let frame =
        sim::ground::scene::xform_to(t, t.handle(parent).unwrap(), t.handle(y.w.ground).unwrap())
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
    // #9493: left in the air with nobody at it, the load comes down by itself a moment later.
    while last == FinalRest::Pen && where_is(&y.w, stock).2.y > 0 {
        let since = world_since(&y.w, end);
        assert!(since < Duration::from_secs(20), "it stays up: {since:?}");
        pass(&y.w, Duration::from_millis(100));
    }
    let mut transfers = 0;
    let mut removed = 0;
    let mut waits = 0;
    let mut let_go = 0;
    let t = view.tree();
    let in_slot = t.node(t.handle(stock).unwrap()).unwrap().place().unwrap();
    let (mut motion, mut left) = (None, None);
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
                if event.name.as_str() == GRIPS && event.fields.get(&1) == Some(&crew.to_value()) {
                    let h = Holds::read(&Value::Map(event.fields.clone())).unwrap();
                    assert_eq!(h.load, stock);
                    if h.phase == RELEASED {
                        assert_eq!((transfers, removed), (1, 0));
                        let_go += 1;
                    }
                }
                if event.name.as_str() == "souls:set-down-waiting" {
                    let rule = if matches!(
                        last,
                        FinalRest::LateWall | FinalRest::Observed { walk: true, .. }
                    ) {
                        "carry.landing-unjudged"
                    } else if last == FinalRest::Pen {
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
                    if let replica::effects::Change::Motion(m) = &c.change
                        && m.node == crew
                    {
                        assert_eq!(transfers, 0, "no crew motion after release");
                        assert_eq!(m.pose.frame.node, y.w.ground);
                        motion = Some(m.pose);
                    }
                    if let replica::effects::Change::Remove { node } = &c.change {
                        assert_ne!(*node, stock);
                        if *node == crew {
                            assert_eq!(transfers, 1);
                            removed += 1;
                        }
                    }
                }
            }
            if let Body::Transfer(TransferRec::Leave { node, pose, .. }) = &effect.body
                && *node == stock
            {
                let frame = motion.expect("the final held pose");
                let p = frame
                    .position
                    .plus(frame.orientation.rotate(in_slot.position).unwrap())
                    .unwrap();
                assert_eq!(p, pose.position, "the release matches the held stock");
                assert_eq!(
                    frame.orientation.then(in_slot.orientation).unwrap(),
                    pose.orientation
                );
                transfers += 1;
                left = Some(pose.position);
            }
        }
    }
    assert_eq!((transfers, removed, let_go), (1, 1, 1));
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
        FinalRest::Observed { walk, .. } => {
            if walk {
                assert_ne!(held.x, at.x);
                assert_eq!(at.y, 0);
            } else {
                assert_eq!(at, Vec3::new(held.x, 102_000, held.z));
            }
        }
        FinalRest::Added | FinalRest::Edge => assert_eq!(
            at,
            Vec3::new(
                held.x,
                102_000,
                held.z + if last == FinalRest::Edge { 600_000 } else { 0 }
            )
        ),
        FinalRest::Stranger { .. } | FinalRest::LateWall => {
            let who = body_of(&y.w, y.w.souls[2]);
            let pos = last_row_in(&logged_all(&y.w), who).unwrap().0;
            let d = pos.minus(y.at(-3200, 0)).unwrap();
            assert!(d.x.abs() < 20_000 && d.z.abs() < 20_000);
            y.walk(&[(2, (-6500, 0))], "still able to walk through the opening");
            // The straight stack needs just one step east. Over
            // the crossed stock east would hit the person, so go west.
            let dx = if last == FinalRest::LateWall {
                100_000
            } else {
                -1_400_000
            };
            assert_eq!(at, Vec3::new(held.x + dx, 0, held.z));
        }
        FinalRest::Pen => {
            assert!(
                y._s.line("worldd: carry.no-clear-ground:", 10)
                    .contains("unsupported")
            );
            assert!(held.y > 102_000);
            // The last carrier reaches 0.7 m, and there is no clear ground that near: it is let go where it is held.
            assert_eq!(left, Some(held));
            // With nobody at it, it goes 0.8 m along: just past the pile, between two of the posts.
            assert_eq!(at, Vec3::new(held.x, 0, held.z - 800_000));
        }
    }
    assert_eq!(
        waits,
        usize::from(matches!(
            last,
            FinalRest::Pen
                | FinalRest::Edge
                | FinalRest::Stranger { .. }
                | FinalRest::LateWall
                | FinalRest::Observed { walk: true, .. }
        ))
    );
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
        }),
    )
}

#[test]
fn i9357_last_retire_requested() {
    during_lowering(
        "last-retire-requested",
        "mars:deck_beam",
        1885,
        ChangeAt::Pending(FinalRest::Commit {
            when: 0,
            reverse: false,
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

#[test]
fn i9351_unchanged_height_after_new_walls() {
    during_lowering(
        "later-walls",
        "mars:deck_beam",
        1885,
        ChangeAt::Retire(FinalRest::LateWall),
    )
}

#[test]
fn i9357_first_member_retires_on_the_transfer_tick() {
    let Lowering {
        mut y,
        stock,
        crew,
        socket,
        ..
    } = setup("first-to-retire", "mars:deck_beam", 1885, ChangeAt::Clear);
    let gone = body_of(&y.w, y.w.souls[0]);
    let kept = body_of(&y.w, y.w.souls[1]);
    let mut hand = Hand::new(&socket, &y.w, y.hands[1].soul);
    hand.sequence = y.hands[1].sequence;
    hand.send("carry:set-down", crew, BTreeMap::new());
    track_said(&y.w, crew, "souls:set-down");
    let track = logged_all(&y.w)
        .into_iter()
        .flat_map(|p| p.effects)
        .flat_map(|e| e.events.into_iter().flatten())
        .find(|ev| {
            ev.name.as_str() == "souls:carry-track"
                && ev.fields[&1] == crew.to_value()
                && ev.fields[&3] == Value::Text(Name::new("souls:set-down").unwrap())
        })
        .unwrap();
    let Value::Uint(until) = track.fields[&5] else {
        panic!("missing end")
    };
    let n = until as i64 / TICK_US - 1 - world_tick(&y.w);
    assert!(n > 0);
    pass(&y.w, Duration::from_micros((n * TICK_US) as u64));
    assert_eq!(where_is(&y.w, stock).0, Some(crew));
    let index = logged_all(&y.w).len();
    y.hands[0].send_to(answers::LEAVE, None, BTreeMap::new());
    assert_eq!(socket_end(&mut y.hands[0].s).kind, 1);
    assert_eq!(world_tick(&y.w), until as i64 / TICK_US);
    pass(&y.w, Duration::from_secs(2));
    let replies = retirement_answers(&y.w, &hand);
    assert_eq!(replies.len(), 1);
    assert_eq!(replies[0].kind, 1);
    let mut releases = 0;
    let mut dropped = false;
    for e in logged_all(&y.w)[index..]
        .iter()
        .flat_map(|p| &p.effects)
        .flat_map(|e| e.events.iter().flatten())
    {
        if e.name.as_str() == GRIPS && e.fields[&1] == crew.to_value() {
            let h = Holds::read(&Value::Map(e.fields.clone())).unwrap();
            let ids: Vec<_> = h.holds.iter().map(|a| a.body).collect();
            println!(
                "first gone={gone:?} kept={kept:?} phase={:?} grips={ids:?}",
                h.phase
            );
            if h.phase == RELEASED {
                releases += 1;
                assert!(dropped);
                assert_eq!(ids, vec![kept]);
            } else if ids == vec![kept] {
                dropped = true;
            }
        }
    }
    assert_eq!(releases, 1);
    assert_eq!(
        where_is(&y.w, stock),
        (Some(y.w.ground), None, y.at(-4000, 0))
    );
}

#[test]
fn i9351_unchanged_bystander_and_height_either_order() {
    for reverse in [false, true] {
        during_lowering(
            if reverse {
                "before-other"
            } else {
                "before-usual"
            },
            "mars:deck_beam",
            1885,
            ChangeAt::Retire(FinalRest::Observed {
                walk: false,
                reverse,
            }),
        );
    }
}
#[test]
fn i9351_bystander_moves_after_the_probe() {
    during_lowering(
        "later-walk",
        "mars:deck_beam",
        1885,
        ChangeAt::Retire(FinalRest::Observed {
            walk: true,
            reverse: false,
        }),
    );
}

#[test]
fn i9351_unchanged_bystander_during_an_explicit_landing_either_order() {
    for reverse in [false, true] {
        during_lowering(
            if reverse {
                "during-other"
            } else {
                "during-usual"
            },
            "mars:deck_beam",
            1885,
            ChangeAt::Pending(FinalRest::Observed {
                walk: false,
                reverse,
            }),
        );
    }
}
