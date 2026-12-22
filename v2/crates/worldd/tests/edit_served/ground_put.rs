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
}
fn late9327(tag: &str, kind: &str, station: i64, order: ChangeAt) {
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
    let stock = super::super::member_bay::place(&w, &socket, author, &[stock])[&1];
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

    let pile = on_ground(&y.w, &rules, kind, ((x - 4000) * 1000, z * 1000));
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
    let mut obstacle = if matches!(order, ChangeAt::Before | ChangeAt::Remove) {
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
        ChangeAt::Remove => {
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
    println!(
        "9327 {tag} request {at} track {started} edit {changed} crew {:?} part {:?} obstacle {obstacle:?}",
        where_is(&y.w, crew),
        where_is(&y.w, stock)
    );
    pass(&y.w, Duration::from_secs(4));
    let end = where_is(&y.w, stock);
    let mut first = None;
    let mut last = None;
    for row in &logged_all(&y.w)[cursor..] {
        if !row.effects.is_empty() {
            view.apply(row).unwrap();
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
            assert_eq!(h.holds.len(), 2);
        }
        let tick = row.rest.get(&answers::TICK).cloned();
        let boxes = replica::kinds::solid::now(part.fields(), pos, rot).unwrap();
        let bottom = boxes[0].y0;
        if last != Some((bottom, below, parent)) {
            println!(
                "9327 {tag} {tick:?} bottom {bottom} below {below} crew {} pos {pos:?}",
                parent == crew
            );
            last = Some((bottom, below, parent));
        }
        if bottom < below || (parent == y.w.ground && bottom != below) {
            first.get_or_insert((tick, bottom, below));
        }
    }
    assert_eq!(end.0, Some(y.w.ground));
    let reply = socket_end(&mut y.hands[0].s);
    println!("9327 {tag} reply {reply:?}, end {end:?}, bad {first:?}");
    assert_eq!(reply.kind, 1);
    assert!(first.is_none(), "{tag} {first:?}");
}
#[test]
fn i9327_beam_clear() {
    late9327("late-beam_clear", "mars:deck_beam", 1885, ChangeAt::Clear)
}
#[test]
fn i9327_beam_before() {
    late9327("late-beam_before", "mars:deck_beam", 1885, ChangeAt::Before)
}
#[test]
fn i9327_beam_after() {
    late9327("late-beam_after", "mars:deck_beam", 1885, ChangeAt::After)
}
#[test]
fn i9327_beam_remove() {
    late9327("late-beam_remove", "mars:deck_beam", 1885, ChangeAt::Remove)
}
#[test]
fn i9327_rail_clear() {
    late9327("late-rail_clear", "mars:timber_rail", 2000, ChangeAt::Clear)
}
#[test]
fn i9327_rail_before() {
    late9327(
        "late-rail_before",
        "mars:timber_rail",
        2000,
        ChangeAt::Before,
    )
}
#[test]
fn i9327_rail_after() {
    late9327("late-rail_after", "mars:timber_rail", 2000, ChangeAt::After)
}
#[test]
fn i9327_rail_remove() {
    late9327(
        "late-rail_remove",
        "mars:timber_rail",
        2000,
        ChangeAt::Remove,
    )
}
