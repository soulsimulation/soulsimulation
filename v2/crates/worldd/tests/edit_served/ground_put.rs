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
