//! #12050: a thing that borrows another kind's entry offers only the uses it has a place for. A bowl that borrows
//! `test:sofa` and has none of its seats is not sat in, in any of that entry's words, while its other form works; a stool
//! with the first seat alone never has the second named; and a ride whose seat the world gave it is sat in as before.
use super::*;

/// A thing that borrows the sofa's entry, `x` µm west of the sofa, with the seats `own` of its own.
fn like_a_sofa(n: u64, x: i64, own: &[(u64, i64)]) -> (Id, Change) {
    let at = Vec3::new(sofa_at().x - x, 0, sofa_at().z);
    let rows = own.iter().map(|(slot, dx)| {
        let row = [*slot as i64, *dx, 450, 100, 0, 1];
        Value::Array(row.into_iter().map(int).collect())
    });
    let own = Value::Array(rows.collect());
    let slots = [(sim::ground::scene::F_SLOTS, own)];
    borrowing(create(id(n), CAN, ground(), at), SOFA, &slots)
}

fn int(n: i64) -> Value {
    match u64::try_from(n) {
        Ok(n) => Value::Uint(n),
        Err(_) => Value::Nint(n.unsigned_abs() - 1),
    }
}

fn seat(named: &str) -> BTreeMap<u64, Value> {
    p(&[(
        1,
        Value::Array(vec![Value::Array(vec![
            Value::Bytes(b"seat".to_vec()),
            Value::Bytes(named.as_bytes().to_vec()),
        ])]),
    )])
}

#[test]
fn i12050_a_thing_offers_no_place_it_does_not_have() {
    let (bowl, stool, ride) = (id(12_050), id(12_051), id(12_052));
    let near = id(12_053);
    let mut all = built();
    all.extend([
        like_a_sofa(12_050, 4_000_000, &[]),
        like_a_sofa(12_051, 8_000_000, &[(1, -500)]),
        like_a_sofa(12_052, 12_000_000, &[]),
        like_a_sofa(12_053, sofa_at().x - at1().x - 1_000_000, &[]),
    ]);
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.bodies = Some(Box::new(move |_: &worldd::bodies::Placed| {
        let mut b = bodies()?;
        // The world gives the ride its seat, as it does a balloon's, though it lists none of its own.
        let mut place = sofa_places(ground()).swap_remove(0);
        (place.thing, place.point.x) = (ride, place.point.x - 12_000_000);
        b.add_place(place)?;
        Ok(b)
    }));
    let made = world_of(zone_place(), all);
    let store = Mem::with(Vec::new());
    let (run, mut a, _) = serve_world("i12050", made, entries(), cfg, store);

    let mut asked = vec![
        ("test:sit", BTreeMap::new()),
        ("test:flop", BTreeMap::new()),
    ];
    asked.extend([
        ("test:sit_first", BTreeMap::new()),
        ("test:sit", seat("seat_1")),
    ]);
    for (form, args) in asked {
        let sat = a.act(form, Some(bowl), args);
        let words = a.detail().unwrap_or_default();
        println!("#12050 {form} at the bowl: {sat:?}: {words}");
        assert_eq!(sat, Err("form-not-offered".to_owned()), "{form}: {words}");
        assert!(
            !words.contains("seat_"),
            "no place it lacks is named: {words}"
        );
    }
    a.act("test:switch", Some(bowl), BTreeMap::new())
        .expect("what needs no place works as before");

    // One of the two seats: the other is never named to whoever left the seat out.
    let sat = a.act("test:sit", Some(stool), BTreeMap::new());
    let words = a.detail().unwrap_or_default();
    println!("#12050 the stool: {sat:?}: {words}");
    assert_ne!(sat, Err("form-not-offered".to_owned()));
    assert!(!words.contains("seat_2"), "{words}");

    // By the word alone: a bowl beside the walker is passed over.
    let sat = a.act("test:sit", None, BTreeMap::new());
    let words = a.detail().unwrap_or_default();
    println!("#12050 sit alone, a bowl beside it: {sat:?}: {words}");
    assert_ne!(sat, Err("form-not-offered".to_owned()));
    assert!(
        !words.contains(&replica::world_model::show(near)),
        "{words}"
    );

    a.act("test:sit", Some(ride), BTreeMap::new())
        .expect("the ride's seat is the world's");
    run.stop();
}
