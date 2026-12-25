//! Changing support under a live load, through the creator and crew commands.
use super::super::member_bay;
use super::*;
#[path = "lowering_retirement.rs"]
mod retirement;
use retirement::FinalRest;
pub(super) use retirement::retirement_answers;

struct Lowering {
    y: Yard,
    stock: Id,
    crew: Id,
    author: (Id, Actor),
    socket: PathBuf,
    pile: Op,
    other: Option<Id>,
    neighbour: Option<Id>,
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

fn setup(tag: &str, kind: &str, station: i64, order: ChangeAt) -> Lowering {
    let d = scratch(tag);
    // Load both families of parts. The ground itself has no plan or slots.
    let _ = super::super::shade::shade_world(&d, false);
    let stranger = matches!(
        order,
        ChangeAt::Retire(
            FinalRest::Stranger { .. } | FinalRest::LateWall | FinalRest::Observed { .. }
        )
    );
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
    let ids = member_bay::place(&w, &socket, author, &parts);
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

    Lowering {
        y,
        stock,
        crew,
        author,
        socket,
        pile,
        other,
        neighbour: ids.get(&2).copied(),
    }
}

fn during_lowering(tag: &str, kind: &str, station: i64, order: ChangeAt) {
    let pending = matches!(order, ChangeAt::Pending(_));
    let order = if let ChangeAt::Pending(last) = order {
        ChangeAt::Retire(last)
    } else {
        order
    };

    let test = setup(tag, kind, station, order);
    if let ChangeAt::Retire(last) = order {
        return retirement::run(test, last, pending);
    }
    let Lowering {
        mut y,
        stock,
        crew,
        pile,
        socket,
        author,
        other,
        neighbour,
    } = test;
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
                where_is(&y.w, neighbour.unwrap()),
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
            member_bay::edit_from(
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
            let got = member_bay::try_edit_from(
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
            member_bay::edit_from(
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
