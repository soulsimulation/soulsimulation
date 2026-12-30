//! #11452: a Soul names a place of the very thing it asks, by its name or by the thing's id and the place's number (what
//! the look lists as `<id>/upper`): it gets the same either way, refusals too. It lies in a bed, a bunk and a tent, sits
//! on a bench, takes its place at a pool table, sits down to a shared meal in the role that place belongs to, and parks
//! a bicycle. Before, by number, it was held sitting in each bed, the pool table was refused `effect-malformed`, the
//! meal's place `bad_input`, and a tent's second sleeper `place-taken` with room left. A place of another thing is
//! refused and says whose it is. The library's own kinds, placed by a creator. A tennis court: `court_spots.rs`.
use super::*;

/// The act's arguments, each given as its value.
fn given(all: &[(&str, Value)]) -> BTreeMap<u64, Value> {
    let pair =
        |(k, v): &(&str, Value)| Value::Array(vec![Value::Bytes(k.as_bytes().to_vec()), v.clone()]);
    BTreeMap::from([(1, Value::Array(all.iter().map(pair).collect()))])
}

/// Place `slot` of `on`, as the wire names it by its thing.
fn of(on: Id, slot: u64) -> Value {
    Value::Array(vec![on.to_value(), Value::Uint(slot)])
}

fn named(place: &str) -> Value {
    Value::Bytes(place.as_bytes().to_vec())
}

/// The names of the moves that took `body` into a place or out of one, in order, as viewers get them.
fn seat_moves(w: &Seeded, body: Id) -> Vec<String> {
    let of = |ev: &replica::effects::Event| {
        let Value::Map(m) = ev.fields.get(&3)? else {
            return None;
        };
        match (m.get(&1), m.get(&2)) {
            (Some(b), Some(Value::Bytes(n))) if *b == body.to_value() => {
                String::from_utf8(n.clone()).ok()
            }
            _ => None,
        }
    };
    logged(w)
        .iter()
        .flat_map(|p| p.effects.iter())
        .flat_map(|e| e.events.iter().flatten())
        .filter(|ev| ev.name.as_str() == "souls:form-move")
        .filter_map(of)
        .filter(|n| ["souls:sit", "souls:lie"].contains(&n.as_str()))
        .collect()
}

/// The place of `on` that `id` is in.
fn place_in(w: &Seeded, id: Id, on: Id) -> Option<u64> {
    let copy = served_copy(w).0;
    let node = copy.tree().node(copy.tree().handle(id)?)?;
    (node.parent() == Some(on)).then(|| node.slot()).flatten()
}

/// What an act came to: its answer's kind, reason and words, the place its body is in then and the seat moves it made.
type Came = (u64, String, String, Option<u64>, Vec<String>);

fn takes(w: &Seeded, hand: &mut Hand, verb: &str, on: Id, args: &[(&str, Value)]) -> Came {
    let body = body_of(w, hand.soul);
    let before = seat_moves(w, body).len();
    let got = hand.act(verb, on, given(args));
    let moves = seat_moves(w, body).split_off(before);
    let place = place_in(w, body, on);
    (got.kind, got.reason, got.detail, place, moves)
}

#[test]
fn a_place_of_the_asked_thing_is_the_same_by_its_number_as_by_its_name() {
    let d = scratch("own-slot");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    for file in [
        "rest/bunk",
        "rest/bed",
        "containers/tent",
        "seating/bench",
        "play/pool_table",
        "play/pool_cue",
        "food/shared_meal",
        "food/spoon",
        "vehicles/bike_rack",
        "vehicles/bicycle",
    ] {
        let name = file.split_once('/').unwrap().1;
        std::fs::copy(
            content.join(format!("{file}.json")),
            entries.join(format!("{name}.json")),
        )
        .unwrap();
    }
    let facts = testworld::generate(1, 0).unwrap().text;
    let w = seed_entries(&d, &facts, 2, (-40, 30), Some(&entries));
    let (id, actor) = creator(0xc7);
    static_creator(&w, id);
    let socket = d.join("s");
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let kind = |plain: &str| {
        let start = format!("eden:{plain}@");
        let pinned = rules.kinds.keys().find(|k| k.starts_with(&start));
        pinned.expect("a kind of the library").clone()
    };
    // Each with where it stands, mm.
    let all = [
        ("bunk", -46_000, 36_000),
        ("bed", -40_000, 36_000),
        ("tent", -34_000, 36_000),
        ("bench", -28_000, 36_000),
        ("shared_meal", -22_000, 36_000),
        ("pool_table", -16_000, 24_000),
        ("bike_rack", -40_000, 24_000),
        ("bicycle", -42_000, 25_200),
        ("bicycle", -38_000, 25_200),
    ];
    let things = (1..)
        .zip(all)
        .map(|(n, (k, x, z))| on_ground(&w, n, &kind(k), x, z, BTreeMap::new()))
        .collect();
    let mut world = connect_socket(&socket);
    let (mut sequence, mut planned) = (0, 0);
    let got = edit(&w, &mut world, actor, &mut sequence, &mut planned, things);
    assert_eq!(got.kind, 1, "placed: {got:?}");
    let [bunk, bed, tent, bench, meal, pool, rack, bike_1, bike_2] =
        [1, 2, 3, 4, 5, 6, 7, 8, 9].map(|n| got.names[&n]);

    let [mut ada, mut bea] = [0, 1].map(|k| Hand::new(&socket, &w, w.souls[k]));
    // A Soul's first act gives it its body.
    for (hand, x) in [(&mut ada, -40_000_000), (&mut bea, -36_000_000)] {
        hand.walk_to(w.ground, v3(x, 0, 31_000_000));
        let got = socket_end(&mut hand.s);
        assert_eq!(got.kind, 1, "walks: {got:?}");
    }
    let gets_up = |hand: &mut Hand, by: Option<(&str, Id)>| {
        match by {
            Some((verb, on)) => hand.send(verb, on, BTreeMap::new()),
            None => hand.send_to("eden:rise", None, BTreeMap::new()),
        }
        let got = socket_end(&mut hand.s);
        println!("up again: {} {} {}", got.kind, got.reason, got.detail);
    };
    let mut seen = Vec::new();
    let mut wanted = Vec::new();
    let done = |slot: u64, moves: &[&str]| {
        let moves = moves.iter().map(|m| m.to_string()).collect();
        (1, String::new(), String::new(), Some(slot), moves)
    };
    let (lies, sits): (&[&str], &[&str]) = (&["souls:lie"], &["souls:sit"]);
    for (what, on, verb, key, places, moves, up) in [
        (
            "bunk",
            bunk,
            "eden:lie",
            "berth",
            [(1, "lower"), (2, "upper")],
            lies,
            None,
        ),
        (
            "bunk",
            bunk,
            "eden:sleep",
            "berth",
            [(1, "lower"), (2, "upper")],
            lies,
            None,
        ),
        (
            "bed",
            bed,
            "eden:lie",
            "side",
            [(1, "left"), (2, "right")],
            lies,
            None,
        ),
        (
            "bench",
            bench,
            "eden:sit",
            "seat",
            [(1, "left"), (2, "right")],
            sits,
            None,
        ),
        // Its form lists the places of its role.
        (
            "meal",
            meal,
            "eden:join_diner",
            "place",
            [(3, "west_2"), (6, "east_2")],
            sits,
            Some("eden:leave_diner"),
        ),
        // Held standing, by no move of a seat.
        (
            "pool table",
            pool,
            "eden:play",
            "place",
            [(1, "break_end"), (2, "side")],
            &[],
            Some("eden:leave"),
        ),
    ] {
        for (n, name) in places {
            for (how, place) in [("name", named(name)), ("number", of(on, n))] {
                let case = format!("{verb} {what} {name} by {how}");
                seen.push((case.clone(), takes(&w, &mut ada, verb, on, &[(key, place)])));
                wanted.push((case, done(n, moves)));
                gets_up(&mut ada, up.map(|v| (v, on)));
            }
        }
    }
    // A thing's place: each bicycle into the stand named.
    let mut parked = Vec::new();
    for (bike, stand, at) in [(bike_1, named("stand_1"), 1), (bike_2, of(rack, 3), 3)] {
        let args = [("bike", bike.to_value()), ("stand", stand)];
        let got = ada.act("eden:park", rack, given(&args));
        println!("park {at}: {} {} {}", got.kind, got.reason, got.detail);
        parked.push((got.kind, place_in(&w, bike, rack), at));
    }
    // One already held, by either spelling; and none named: the free one.
    let case = "bunk, the upper held".to_owned();
    seen.push((
        case.clone(),
        takes(&w, &mut ada, "eden:lie", bunk, &[("berth", of(bunk, 2))]),
    ));
    wanted.push((case, done(2, lies)));
    let no = |reason: &str, words: String| (2, reason.to_owned(), words, None, Vec::new());
    for (how, place) in [("name", named("upper")), ("number", of(bunk, 2))] {
        let case = format!("bunk, asked for the held one by {how}");
        seen.push((
            case.clone(),
            takes(&w, &mut bea, "eden:lie", bunk, &[("berth", place)]),
        ));
        wanted.push((case, no("place-taken", "upper".into())));
    }
    let case = "bunk, none named".to_owned();
    seen.push((case.clone(), takes(&w, &mut bea, "eden:lie", bunk, &[])));
    wanted.push((case, done(1, lies)));
    gets_up(&mut ada, None);
    gets_up(&mut bea, None);
    // A place of another thing, one of a thing that never was, and one of a thing taken away.
    let show = replica::world_model::show;
    let whose = |key: &str, name: &str, on: Id, asked: Id| {
        let (on, asked) = (show(on), show(asked));
        format!(
            "{key}: {name} is a place of {on}, not of {asked}; next: ask {on} itself, or name a place of {asked}"
        )
    };
    let never = Id::new(bunk.scope(), 9_999_999).unwrap();
    let gone = "slot-unknown";
    for (case, verb, asked, key, place, words) in [
        (
            "another's side",
            "eden:lie",
            bunk,
            "berth",
            of(bed, 2),
            whose("berth", "right", bed, bunk),
        ),
        (
            "another's bench",
            "eden:play",
            pool,
            "place",
            of(bench, 1),
            whose("place", "left", bench, pool),
        ),
        (
            "another's stand",
            "eden:park",
            rack,
            "stand",
            of(bunk, 1),
            whose("stand", "lower", bunk, rack),
        ),
        (
            "a thing that never was",
            "eden:lie",
            bunk,
            "berth",
            of(never, 1),
            "berth: slot 1".into(),
        ),
        (
            "a number it has no place for",
            "eden:lie",
            bunk,
            "berth",
            of(bunk, 3),
            "berth: slot 3".into(),
        ),
    ] {
        seen.push((
            case.into(),
            takes(&w, &mut ada, verb, asked, &[(key, place)]),
        ));
        wanted.push((case.into(), no(gone, words)));
    }
    let away = vec![Op::Remove {
        node: Ref::Node(bench),
    }];
    let got = edit(&w, &mut world, actor, &mut sequence, &mut planned, away);
    assert_eq!(got.kind, 1, "taken away: {got:?}");
    let case = "a place of a thing taken away".to_owned();
    seen.push((
        case.clone(),
        takes(&w, &mut ada, "eden:lie", bunk, &[("berth", of(bench, 1))]),
    ));
    wanted.push((case, no(gone, "berth: slot 1".into())));
    // Two sleep in a tent, in one place with room for both.
    let got = ada.act("eden:open", tent, BTreeMap::new());
    assert_eq!(got.kind, 1, "opens the tent: {got:?}");
    for (who, hand) in [("first", &mut ada), ("second", &mut bea)] {
        let case = format!("tent, the {who}, by number");
        seen.push((
            case.clone(),
            takes(&w, hand, "eden:lie", tent, &[("place", of(tent, 1))]),
        ));
        wanted.push((case, done(1, lies)));
    }
    drop(s);
    for (seen, wanted) in seen.iter().zip(&wanted) {
        println!("{} {seen:?}", if seen == wanted { "same" } else { "OFF " });
    }
    println!("parked {parked:?}");
    assert_eq!(seen, wanted);
    assert!(
        parked
            .iter()
            .all(|(kind, at, to)| (*kind, *at) == (1, Some(*to))),
        "{parked:?}"
    );
}
