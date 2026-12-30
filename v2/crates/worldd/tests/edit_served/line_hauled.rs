//! #10182, served: a line of several things one behind the other. On rails across open ground, with a bend in them and a
//! stop by each end, the first one hauls the two that stand coupled behind it, there and back without turning round.
use super::*;

/// The rails, m: straight, round two bends of 45 degrees, and straight again; and how far beside them a stop stands, mm.
const RAILS: [[i64; 2]; 4] = [[-80, -100], [20, -100], [60, -140], [60, -230]];
const BESIDE: i64 = 3_200;
const NEAR: [i64; 2] = [-48_000, -100_000 - BESIDE];
const FAR: [i64; 2] = [60_000 + BESIDE, -200_000];
/// Half the width and length of the first one and of each behind it, µm, and how far apart their middles are, mm.
const FIRST: [i64; 2] = [1_120_000, 4_025_000];
const CAR: [i64; 2] = [830_000, 2_020_000];
const APART: [i64; 2] = [6_345, 4_340];
const CARS: [&str; 2] = ["car_1", "car_2"];

pub(super) fn seeded(tag: &str) -> Line {
    seeded_long(tag, &CARS, 2)
}

/// The same with `cars` behind the first one, and `souls` Souls.
fn seeded_long(tag: &str, cars: &[&str], souls: u64) -> Line {
    seeded_as(tag, cars, souls, (APART, false))
}

/// The same with their middles so far `apart`, and those behind put into the world before the `first` one where that is last.
fn seeded_as(tag: &str, cars: &[&str], souls: u64, how: ([i64; 2], bool)) -> Line {
    seeded_among(tag, cars, souls, how, None)
}

/// The same with a flat load for two at `load`, along the rails.
fn seeded_among(
    tag: &str,
    cars: &[&str],
    souls: u64,
    (apart, last): ([i64; 2], bool),
    load: Option<[i64; 2]>,
) -> Line {
    let rails: Vec<String> = RAILS
        .iter()
        .map(|[x, z]| format!("[{x}000,{z}000]"))
        .collect();
    let mut things = vec![format!(
        r#"{{"id":"way","def":"core-railway@1","ref":"core-railway@1","parent":null,"pose":[0,0,0,0],"scale_ppm":1000000,"name":"way","shape":{{"path":[{}],"width":2800}}}}"#,
        rails.join(",")
    )];
    let mut add = |id: &str, kind: &str, [x, z]: [i64; 2], yaw: i64, solid: String| {
        things.push(format!(
            r#"{{"id":"{id}","def":"core-{kind}@1","ref":"core-{kind}@1","parent":null,"pose":[{x},0,{z},{yaw}],"scale_ppm":1000000,"name":"{id}","solids":[{solid}]}}"#
        ));
    };
    let solid = |[x, z]: [i64; 2], y: i64| format!("[0,0,{},{},0,0,{y},0,0]", x / 1000, z / 1000);
    // A hand's breadth from where it stands at the near stop, with the doors of them all abreast of it.
    let at = if cars.len() > 2 { -35_000 } else { -41_000 };
    let mut all = vec![("engine", "locomotive", at, solid(FIRST, 3_200))];
    let mut x = at;
    for (k, id) in cars.iter().enumerate() {
        x -= apart[k.min(1)];
        all.push((id, "rail-wagon", x, solid(CAR, 1_450)));
    }
    if last {
        all.rotate_left(1);
    }
    for (id, kind, x, solid) in all {
        add(id, kind, [x, -100_000], 90_000, solid);
    }
    let shelter = "[880,0,20,1400,0,0,2500,0,0]";
    add("near", "tram-stop", NEAR, 90_000, shelter.into());
    add("far", "tram-stop", FAR, 0, shelter.into());
    if let Some(at) = load {
        add(
            "load",
            "load",
            at,
            90_000,
            "[0,0,500,550,0,0,300,5,0]".into(),
        );
    }
    let mut kinds = vec![
        ("railway", "path"),
        ("locomotive", "point"),
        ("rail-wagon", "point"),
        ("tram-stop", "point"),
    ];
    let entries = ["locomotive", "rail_wagon", "tram_stop"].map(|k| format!("vehicles/{k}.json"));
    let mut entries = entries.to_vec();
    let mut ids: Vec<&str> = (["way", "engine", "near", "far"].iter().chain(cars))
        .copied()
        .collect();
    if load.is_some() {
        kinds.push(("load", "point"));
        ids.push("load");
        entries.push("construction/carry.json".into());
        // An entry of this test's own, by its whole path.
        let own = scratch(&format!("{tag}-load")).join("load.json");
        let text = super::super::driven_ground::load_entry().to_json();
        std::fs::write(&own, text.replace("test:load", "eden:load")).unwrap();
        entries.push(own.to_str().expect("a path").to_owned());
    }
    let entries: Vec<&str> = entries.iter().map(String::as_str).collect();
    made(
        tag,
        &entries,
        &kinds,
        &things,
        &ids,
        "engine",
        ((-48, -108), souls, 0),
    )
}

/// Every one of its things, the first one first.
pub(super) fn all(l: &Line) -> [Id; 3] {
    [l.bus, l.ids[CARS[0]], l.ids[CARS[1]]]
}

/// The course and the calls of each of its things.
fn goes_on(l: &Line) -> Vec<(Option<Value>, Option<Value>)> {
    let of = |id: Id| (l.field_of(id, F_COURSE), l.field_of(id, F_CALLS));
    all(l).map(of).to_vec()
}

fn tables(l: &Line) -> [Table; 3] {
    all(l).map(|id| {
        let c = l.field_of(id, F_COURSE).as_ref().and_then(Course::read);
        c.expect("a course").load().expect("it loads")
    })
}

/// How far `body` stands on the ground from (x, z), mm, once it has stepped down from its place.
fn off(l: &Line, body: Id, [x, z]: [i64; 2]) -> i64 {
    pass(&l.w, Duration::from_secs(3));
    let (on, slot, p) = l.seat(body);
    assert_eq!((on, slot), (l.w.ground, None), "on the ground");
    let [dx, dz] = [p.x / 1000 - x, p.z / 1000 - z];
    (dx * dx + dz * dz).isqrt()
}

/// Two Souls get on behind the first one, each on another of those it hauls. The world is served again half way; one gets
/// off at the other end, and one rides back to where they got on, the same way round.
#[test]
fn i10182_what_a_line_hauls_takes_its_riders_there_and_back() {
    let l = seeded("line-hauls");
    let (server, _) = l.serve(&[]);
    let said = l.until("it is laid", |c| !c.calls.is_empty());
    let named: Vec<Id> = said.calls.iter().map(|c| c.stop).collect();
    assert_eq!(named[..2], [l.ids["near"], l.ids["far"]], "{said:?}");
    for id in &all(&l)[1..] {
        let own = l.field_of(*id, F_CALLS).as_ref().and_then(Calls::read);
        let own = own.expect("each says the line's calls");
        assert_eq!(own.behind, Some(l.bus), "and behind what it goes");
        assert_eq!(own.next, said.next);
    }
    // Each keeps its place behind the one before it, all the way round and back.
    let on = tables(&l);
    let (from, lap) = (l.now(), on[0].period);
    println!("#10182 there and back takes {} s", lap / M);
    let mut apart = [[i64::MAX, 0]; 2];
    for t in (from..from + lap).step_by(100_000) {
        let at = [0, 1, 2].map(|k| on[k].at(t).expect("where it is").0);
        for (k, far) in apart.iter_mut().enumerate() {
            let [dx, dz] = [at[k].x - at[k + 1].x, at[k].z - at[k + 1].z].map(|d| d / 1000);
            let d = (dx * dx + dz * dz).isqrt();
            *far = [far[0].min(d), far[1].max(d)];
        }
    }
    println!("#10182 their middles are {apart:?} mm apart");
    for (far, is) in apart.iter().zip(APART) {
        assert!(far[0] >= is - 100 && far[1] <= is + 100, "{far:?} for {is}");
    }

    let [mut ada, mut bea] = [0, 1].map(|k| Hand::new(&l.socket, &l.w, l.w.souls[k]));
    let a = goes(&l, &mut ada, [-45_000, -103_000]);
    let b = goes(&l, &mut bea, [-52_000, -103_000]);
    let [car_1, car_2] = CARS.map(|c| l.ids[c]);
    l.at("near");
    let yaw = |l: &Line| l.table().yaw(l.now()).expect("its turn").expect("headed");
    let faced = yaw(&l);
    let ada_in = boards_on(&l, car_1, &mut ada, a);
    let bea_in = boards_on(&l, car_2, &mut bea, b);
    // The ground all three have left is open with both aboard.
    maps(&server);
    l.between(4_000);
    opens(&l, &server);
    let rose = alone(&mut ada, "eden:rise");
    println!(
        "#10182 a rise between two stops: {} {}",
        rose.reason, rose.detail
    );
    assert_eq!(
        (rose.kind, rose.reason.as_str()),
        (2, "boarding-frame-away")
    );

    let was = goes_on(&l);
    drop(server);
    let (_server, start) = l.serve(&[]);
    println!("#10182 served again: {start}");
    assert_eq!(goes_on(&l), was, "all three go on as they were");
    let [mut ada, mut bea] = [&ada, &bea].map(|s| {
        let mut again = Hand::new(&l.socket, &l.w, s.soul);
        again.sequence = s.sequence;
        again
    });
    l.at("far");
    let rose = alone(&mut ada, "eden:rise");
    assert_eq!(rose.kind, 1, "Ada gets off: {rose:?}");
    let far = off(&l, a, FAR);
    println!("#10182 Ada stands {far} mm from the far stop");
    assert!(far < 6_000, "by the stop");
    l.at("near");
    assert_eq!(yaw(&l), faced, "it came back without turning round");
    let rose = alone(&mut bea, "eden:rise");
    assert_eq!(rose.kind, 1, "Bea gets off: {rose:?}");
    let far = off(&l, b, NEAR);
    println!("#10182 Bea stands {far} mm from the near stop");
    assert!(far < 8_000, "by the stop");
    for (body, car, slot, who) in [(a, car_1, ada_in, "Ada"), (b, car_2, bea_in, "Bea")] {
        let rows = l.rows(body);
        let aboard = |r: &(Id, Option<u64>, Vec3)| r.0 == car;
        let first = rows.iter().position(aboard).expect("aboard");
        let last = rows.iter().rposition(aboard).expect("aboard");
        for r in &rows[first..=last] {
            assert_eq!((r.0, r.1), (car, Some(slot)), "{who} in one place");
        }
    }
    let faults: Vec<Calls> = l.said().into_iter().filter(|c| c.fault.is_some()).collect();
    assert_eq!(faults, Vec::<Calls>::new());
}

/// Four go behind the first one, with somebody in each. All of them ride there and back, over a restart at half of the
/// round; each rider keeps the one place they took, and each of the four its distance to the one before it. Back where
/// they got on all get off at once, each on ground of their own.
#[test]
fn i10182_somebody_in_each_of_four_rides_there_and_back() {
    const FOUR: [&str; 4] = ["car_1", "car_2", "car_3", "car_4"];
    let l = seeded_long("line-four", &FOUR, 4);
    let (server, _) = l.serve(&[]);
    l.until("it is laid", |c| !c.calls.is_empty());
    let cars = FOUR.map(|c| l.ids[c]);
    let things: Vec<Id> = std::iter::once(l.bus).chain(cars).collect();
    let kept = |l: &Line| -> Vec<(Option<Value>, Option<Value>)> {
        let of = |&id: &Id| (l.field_of(id, F_COURSE), l.field_of(id, F_CALLS));
        things.iter().map(of).collect()
    };
    // Each waits abreast of the one they get on, and all ask at once.
    let mut souls = [0, 1, 2, 3].map(|k| Hand::new(&l.socket, &l.w, l.w.souls[k]));
    let mut bodies = Vec::new();
    for (soul, x) in souls.iter_mut().zip([-41_500, -45_500, -50_500, -54_500]) {
        bodies.push(goes(&l, soul, [x, -103_000]));
    }
    l.at("near");
    for (soul, car) in souls.iter_mut().zip(cars) {
        soul.send("eden:board", car, BTreeMap::new());
    }
    let mut seats = Vec::new();
    for ((soul, &body), car) in souls.iter_mut().zip(&bodies).zip(cars) {
        let got = socket_end(&mut soul.s);
        assert_eq!(got.kind, 1, "aboard: {got:?}");
        let (on, slot, _) = l.seat(body);
        assert_eq!(on, car, "in the one they asked for");
        seats.push(slot.expect("in a seat"));
    }
    l.between(3_000);
    let tables: Vec<Table> = (kept(&l).iter())
        .map(|(c, _)| c.as_ref().and_then(Course::read).expect("a course"))
        .map(|c| c.load().expect("it loads"))
        .collect();
    let (from, lap) = (l.now(), tables[0].period);
    for t in (from..from + lap).step_by(100_000) {
        let at: Vec<Vec3> = tables.iter().map(|on| on.at(t).expect("where").0).collect();
        for (k, two) in at.windows(2).enumerate() {
            let [dx, dz] = [two[0].x - two[1].x, two[0].z - two[1].z].map(|d| d / 1000);
            let far = (dx * dx + dz * dz).isqrt() - APART[k.min(1)];
            assert!(far.abs() <= 100, "{k} is {far} mm out of its place");
        }
    }
    println!(
        "#10182 with four behind it, there and back takes {} s",
        lap / M
    );

    l.at("far");
    l.between(4_000);
    let was = kept(&l);
    drop(server);
    let (_server, _) = l.serve(&[]);
    assert_eq!(kept(&l), was, "all five go on as they were");
    let mut souls = souls.each_ref().map(|s| again(&l, s));
    l.at("near");
    for soul in &mut souls {
        soul.send_to("eden:rise", None, BTreeMap::new());
    }
    for soul in &mut souls {
        let rose = socket_end(&mut soul.s);
        assert_eq!(rose.kind, 1, "gets off: {rose:?}");
    }
    let far: Vec<i64> = bodies.iter().map(|&b| off(&l, b, NEAR)).collect();
    println!("#10182 they stand {far:?} mm from the near stop");
    assert!(far.iter().all(|&f| f < 12_000), "beside it: {far:?}");
    let stand: Vec<Vec3> = bodies.iter().map(|&b| l.seat(b).2).collect();
    for (k, p) in stand.iter().enumerate() {
        for q in &stand[..k] {
            let [dx, dz] = [p.x - q.x, p.z - q.z].map(|d| d / 1000);
            let gap = (dx * dx + dz * dz).isqrt();
            assert!(gap >= 500, "two of them {gap} mm from each other");
        }
    }
    for ((&body, car), slot) in bodies.iter().zip(cars).zip(seats) {
        let rows = l.rows(body);
        let aboard = |r: &(Id, Option<u64>, Vec3)| r.0 == car;
        let first = rows.iter().position(aboard).expect("aboard");
        let last = rows.iter().rposition(aboard).expect("aboard");
        for r in &rows[first..=last] {
            assert_eq!((r.0, r.1), (car, Some(slot)), "in one place all the way");
        }
    }
    assert!(l.said().iter().all(|c| c.fault.is_none()), "no fault");
}

/// Somebody stands on the rails before the first one, and on the way back before the last: it stands before her both
/// times, whichever of them comes to her first, and touches her with none.
#[test]
fn i10182_whichever_comes_first_stops_before_who_is_on_the_rails() {
    let l = seeded("line-rails");
    let (_server, _) = l.serve(&[]);
    let mut bea = Hand::new(&l.socket, &l.w, l.w.souls[1]);
    let on = [0, -100_000];
    goes(&l, &mut bea, [0, -108_000]);
    l.at("near");
    let holds =
        |who: Id| move |c: &Calls| c.at.is_none() && c.waits.is_some_and(|(w, _)| w == Some(who));
    let mut stands = |to_far: bool| {
        let b = goes(&l, &mut bea, on);
        let stood = l.seat(b);
        l.until("it waits for her", holds(b));
        pass(&l.w, Duration::from_secs(8));
        assert_eq!(l.seat(b), stood, "nobody moved her");
        let near = all(&l).map(|id| {
            let half = if id == l.bus { FIRST } else { CAR };
            l.near_of(id, half, b)
        });
        assert!(
            near.iter().all(|&n| n >= 280_000),
            "none touched her: {near:?}"
        );
        // Where each stands before her now, along the rails, straight there.
        let now = l.now();
        let gaps = [0, 1, 2].map(|k| {
            let at = tables(&l)[k].at(now).expect("where it is").0;
            at.x.abs() - if k == 0 { FIRST[1] } else { CAR[1] }
        });
        println!("#10182 before her, there {to_far}: {gaps:?} um; ever: {near:?} um");
        goes(&l, &mut bea, [0, -108_000]);
        l.until("it goes on", |c| c.waits.is_none());
        gaps
    };
    // It comes up to her: as near as the second of its way that it keeps free before it, and what it brakes gently.
    let there = stands(true);
    assert!(
        there[0] < 10 * M && there[0] < there[1] && there[1] < there[2],
        "the first one stands before her: {there:?}"
    );
    l.at("far");
    l.between(1_000);
    let back = stands(false);
    assert!(
        back[2] < 10 * M && back[2] < back[1] && back[1] < back[0],
        "the last one stands before her: {back:?}"
    );
    l.at("near");
}

/// Somebody crosses the rails as it comes: she stands until the last of them has gone by, and has said until when from the
/// start.
#[test]
fn i4932_whoever_lets_it_by_waits_for_the_last_of_them() {
    let l = seeded("line-lets-all-by");
    let (_server, _) = l.serve(&[]);
    let mut bea = Hand::new(&l.socket, &l.w, l.w.souls[1]);
    let b = goes(&l, &mut bea, [0, -97_400]);
    l.at("near");
    l.between(0);
    let on = tables(&l);
    let x = |k: usize, t: i64| on[k].at(t).expect("where it is").0.x;
    let from = l.now();
    while x(0, l.now()) < -16 * M {
        assert!(l.now() - from < 60 * M, "it comes");
        pass(&l.w, Duration::from_millis(100));
    }
    goes(&l, &mut bea, [0, -104_000]);
    let [at, until, gone] = lets_by(&l, b);
    let [first, last] = [(0, FIRST[1]), (2, CAR[1])].map(|(k, half)| {
        let by = (at..at + 60 * M).step_by(50_000).find(|&t| x(k, t) > half);
        by.expect("it goes by")
    });
    println!(
        "#4932 the first has gone by after {} ms, the last after {}",
        (first - at) / 1000,
        (last - at) / 1000
    );
    assert!(first < last && last <= until, "until then: {until}");
    assert!(gone >= last - M, "not before: {gone}");
    let near = all(&l).map(|id| l.near_of(id, if id == l.bus { FIRST } else { CAR }, b));
    println!("#4932 they went by {near:?} um from her");
    assert!(
        near.iter().all(|&n| n >= 280_000),
        "none touched her: {near:?}"
    );
}

/// #12047: on the way back the narrow ones come first and the wide one last. Whoever lets them by stands clear of the wide
/// one from the start: it goes by without a stop, and she walks on.
#[test]
fn i12047_whoever_lets_the_narrow_ones_by_is_not_in_the_way_of_the_wide_one() {
    let l = seeded("line-wide-last");
    let (_server, _) = l.serve(&[]);
    let mut bea = Hand::new(&l.socket, &l.w, l.w.souls[1]);
    let b = goes(&l, &mut bea, [0, -97_400]);
    l.at("far");
    l.between(0);
    let on = tables(&l);
    let x = |k: usize, t: i64| on[k].at(t).expect("where it is").0.x;
    let from = l.now();
    while x(2, l.now()) > 16 * M {
        assert!(l.now() - from < 90 * M, "it comes back");
        pass(&l.w, Duration::from_millis(100));
    }
    assert!(x(0, l.now()) > x(2, l.now()), "the wide one is the last");
    goes(&l, &mut bea, [0, -104_000]);
    let [at, _, gone] = lets_by(&l, b);
    println!("#12047 she let them by for {} ms", (gone - at) / 1000);
    let near = all(&l).map(|id| l.near_of(id, if id == l.bus { FIRST } else { CAR }, b));
    println!("#12047 they went by {near:?} um from her");
    assert!(
        near.iter().all(|&n| n >= 280_000),
        "none touched her: {near:?}"
    );
}

/// #12047: she walks along the rails straight towards it as it comes, and it stands before her: neither can go on before the
/// other does. She steps back beside the rails, it goes by, and she comes to where she was going. Without that each waits
/// for the other until her walk gives up and goes round, 43 s in all.
#[test]
fn i12047_whoever_walks_towards_one_that_comes_steps_back_and_goes_on() {
    let l = seeded("line-head-on");
    let (_server, _) = l.serve(&[]);
    let mut bea = Hand::new(&l.socket, &l.w, l.w.souls[1]);
    goes(&l, &mut bea, [0, -108_000]);
    l.at("near");
    let b = goes(&l, &mut bea, [0, -100_000]);
    l.between(0);
    let first = l.table();
    let from = l.now();
    while first.at(l.now()).expect("where it is").0.x < -14 * M {
        assert!(l.now() - from < 60 * M, "it comes");
        pass(&l.w, Duration::from_millis(100));
    }
    let from = l.now();
    goes(&l, &mut bea, [-25_000, -100_000]);
    let took = l.now() - from;
    println!("#12047 she is there after {} ms", took / 1000);
    l.until("it has gone on", |c| c.waits.is_none());
    let near = all(&l).map(|id| l.near_of(id, if id == l.bus { FIRST } else { CAR }, b));
    println!("#12047 they went by {near:?} um from her");
    assert!(
        near.iter().all(|&n| n >= 280_000),
        "none touched her: {near:?}"
    );
    assert!(took < 33 * M, "each waited for the other: {took} us");
}

/// A creator takes the first one away while it is under way with a rider behind it: those it hauled stand where they are,
/// say nothing of a line any more, their rider gets off, and walkers go round them where they stand.
#[test]
fn i10182_what_loses_its_first_stands_and_locks_nobody_in() {
    let l = seeded("line-lost");
    let (server, _) = l.serve(&[]);
    let [mut ada, mut bea] = [0, 1].map(|k| Hand::new(&l.socket, &l.w, l.w.souls[k]));
    let a = goes(&l, &mut ada, [-45_000, -103_000]);
    let car = l.ids[CARS[0]];
    l.at("near");
    boards_on(&l, car, &mut ada, a);
    l.between(6_000);
    let node = Ref::Node(l.bus);
    l.edit(1, Op::Remove { node });
    pass(&l.w, Duration::from_secs(2));
    for id in &all(&l)[1..] {
        let said = l.field_of(*id, F_CALLS).as_ref().and_then(Calls::read);
        assert_eq!(said.unwrap_or_default(), Calls::default(), "on no line");
    }
    let stood = CARS.map(|c| where_is(&l.w, l.ids[c]));
    println!("#10182 without the first they stand at {stood:?}");
    let rose = alone(&mut ada, "eden:rise");
    assert_eq!(rose.kind, 1, "she gets off where it stands: {rose:?}");
    assert_eq!(l.seat(a).0, l.w.ground);
    // Bea goes from one side of the rails to the other, right through where they stand now.
    let x = stood[0].2.x / 1000;
    goes(&l, &mut bea, [x, -106_000]);
    goes(&l, &mut bea, [x, -94_000]);
    assert_eq!(CARS.map(|c| where_is(&l.w, l.ids[c])), stood);
    maps(&server);
}

/// The same with two riders in one of those it hauled, who both ask to get off all the while, and somebody at the stop
/// they got on at who asks to get on it: nobody is anywhere but where they are.
#[test]
fn i4932_whoever_asks_all_the_while_as_it_loses_its_first_gets_off_where_it_stands() {
    let l = seeded_long("line-lost-asks", &CARS, 3);
    let (_server, _) = l.serve(&[]);
    let [mut ada, mut bea, mut cid] = [0, 1, 2].map(|k| Hand::new(&l.socket, &l.w, l.w.souls[k]));
    let a = goes(&l, &mut ada, [-45_000, -103_000]);
    let b = goes(&l, &mut bea, [-46_000, -103_000]);
    let c = goes(&l, &mut cid, [-44_000, -103_000]);
    let car = l.ids[CARS[0]];
    l.at("near");
    boards_on(&l, car, &mut ada, a);
    boards_on(&l, car, &mut bea, b);
    l.between(6_000);
    let riders = vec![(&mut ada, a), (&mut bea, b)];
    asks_all_the_while(&l, l.bus, (car, CAR), riders, (&mut cid, c));
}

/// While they stand at a stop, and somebody at that stop with them, a creator puts a crate onto the first one and onto one
/// it hauls. They go on with both, and then none is put before them on the rails.
#[test]
fn i4932_what_a_line_hauls_is_loaded_at_a_stop_as_its_first_is() {
    let l = seeded("line-loads");
    let (_server, _) = l.serve(&[]);
    l.until("it is laid", |c| !c.calls.is_empty());
    let put = |seq: u64, on: Id, [x, y, z]: [i64; 3]| {
        let solid = [0, 0, 200, 200, 0, 0, 400, 0, 0].map(int).to_vec();
        let op = Op::Place {
            name: 1,
            kind: l.w.wall.clone(),
            parent: Ref::Node(on),
            at: Spot {
                slot: None,
                position: v3(x, y, z),
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: on,
                    height: y,
                },
            },
            audience: Audience::Everyone,
            fields: BTreeMap::from([(
                import_eden::F_SOLIDS,
                Value::Array(vec![Value::Array(solid)]),
            )]),
        };
        let got = member_bay::try_edit_from(&l.w, &l.socket, l.author, seq, &[op], true);
        println!(
            "#4932 put on {on:?}: {} {} {}",
            got.kind, got.reason, got.detail
        );
        got
    };
    let car = l.ids[CARS[0]];
    let mut ada = Hand::new(&l.socket, &l.w, l.w.souls[0]);
    goes(&l, &mut ada, [-45_000, -103_000]);
    l.at("near");
    for (k, on) in [l.bus, car].into_iter().enumerate() {
        let got = put(1 + 30 * k as u64, on, [0, 600_000, 0]);
        assert_eq!(got.kind, 1, "{got:?}");
    }
    l.between(4_000);
    let (at, _) = l.table().at(l.now()).expect("where it is");
    let got = put(61, l.w.ground, [at.x + FIRST[1] + 3 * M, 0, at.z]);
    assert_eq!((got.kind, got.reason.as_str()), (2, "ground-in-use"));
    l.at("far");
    let faults: Vec<Calls> = l.said().into_iter().filter(|c| c.fault.is_some()).collect();
    assert_eq!(faults, Vec::<Calls>::new());
}

/// Two carry a load to the side of the last one it hauls, as near as they can come with it, and set it down while the line
/// stands there. What a crew sets down lies on the floor its carriers stand on, so it is beside that one and not on it:
/// it lies there at once, and the line goes on, there and back past it.
#[test]
fn i4932_a_crew_sets_its_load_down_beside_a_line_at_its_stop() {
    // Beside where the last one stands at the near stop, clear of the stop's own wall.
    const X: i64 = -51_685;
    // Its side is at -100,830 mm: nearer than this no crew gets with it.
    const Z: i64 = -101_700;
    let how = (APART, false);
    let l = seeded_among("line-crew", &CARS, 2, how, Some([X, -106_500]));
    let (_server, _) = l.serve(&[]);
    l.until("it is laid", |c| !c.calls.is_empty());
    let load = l.ids["load"];
    let mut hands = [0, 1].map(|k| Hand::new(&l.socket, &l.w, l.w.souls[k]));
    let ends = sim::activity::carry::Load::of(&super::super::driven_ground::load_entry()).unwrap();
    let [back, front] = ends.places().map(|z| z / 1_000);
    for (hand, x) in hands.iter_mut().zip([front, back]) {
        goes(&l, hand, [X + x, -109_000]);
        goes(&l, hand, [X + x, -106_500]);
    }
    let other = body_of(&l.w, l.w.souls[1]).to_value();
    let offer = BTreeMap::from([
        (1, pinned_activity(&l.w, "mars:carry_activity")),
        (2, Value::Text(Name::new("mars:front").unwrap())),
        (3, Value::Array(vec![other])),
    ]);
    let got = hands[0].act("activity:offer", l.w.ground, offer);
    assert_eq!(got.kind, 1, "offered: {got:?}");
    let crew = created_by(&l.w, &got.entries, "mars:carry_activity@");
    let got = hands[1].act("activity:accept", crew, BTreeMap::new());
    assert_eq!(got.kind, 1, "accepted: {got:?}");
    let what = BTreeMap::from([(1, load.to_value())]);
    let got = hands[0].act("carry:lift", crew, what);
    assert_eq!(got.kind, 1, "lifted: {got:?}");
    pass(&l.w, Duration::from_secs(3));
    let mut walks = |z: i64| {
        let at = |x: i64| v3((X + x) * 1_000, 0, z * 1_000);
        hands[0].send("eden:walk", l.w.ground, heading_walk(at(front), at(back)));
        let got = socket_end(&mut hands[0].s);
        assert_eq!(got.kind, 1, "they carry it to {z}: {got:?}");
    };
    walks(-103_000);
    let near = l.at("near").at;
    walks(Z);
    assert_eq!(l.says().at, near, "SETUP: it still stands there");
    let from = l.now();
    let got = hands[0].act("carry:set-down", crew, BTreeMap::new());
    println!(
        "#4932 set down in {} ms: {} {} {}",
        (l.now() - from) / 1_000,
        got.kind,
        got.reason,
        got.detail
    );
    assert_eq!(got.kind, 1, "{got:?}");
    assert_eq!(l.says().at, near, "while it stands there");
    let (on, slot, at) = where_is(&l.w, load);
    assert_eq!((on, slot), (Some(l.w.ground), None));
    let off = [at.x / 1_000 - X, at.z / 1_000 - Z];
    assert!(off.iter().all(|v| v.abs() < 100), "{off:?} mm from it");
    for stop in ["far", "near", "far"] {
        assert!(l.at(stop).fault.is_none());
    }
    assert_eq!(where_is(&l.w, load).2, at, "it lies there still");
}

/// One of those behind it is a Soul's own, which not everybody may be told of: the others go without it, it stands where
/// it did, on the rails, and on the way back they stop before it and do not say for whom.
#[test]
fn i10182_one_that_not_everybody_may_be_told_of_is_not_hauled() {
    let l = seeded("line-own");
    // Served once, until what it wrote can be read: its log's first part.
    let (first, _) = l.serve(&[]);
    l.until("it is laid", |c| !c.calls.is_empty());
    drop(first);
    let [car_1, car_2] = CARS.map(|c| l.ids[c]);
    let soul = l.w.souls[1].to_value();
    plant(&l.w, &[car_2], replica::who_may::F_ACCESS, Value::Uint(2));
    plant(&l.w, &[car_2], replica::who_may::F_OWNER, soul);
    let (server, _) = l.serve(&[]);
    let stood = where_is(&l.w, car_2);
    let said = |id: Id| l.field_of(id, F_CALLS).as_ref().and_then(Calls::read);
    l.until("they go", |c| c.at.is_none() && c.next == Some(1));
    let course = |id: Id| l.field_of(id, F_COURSE).as_ref().and_then(Course::read);
    assert!(course(car_1).is_some(), "the other goes");
    assert_eq!(said(car_1).and_then(|c| c.behind), Some(l.bus));
    assert!(course(car_2).is_none(), "on no course");
    assert_eq!(said(car_2).unwrap_or_default(), Calls::default());

    // Two laps long, or until they wait on the way back: how near the last of those that go comes to it, middle to
    // middle, mm.
    let place = |id: Id| match course(id) {
        Some(c) => {
            c.load()
                .expect("it loads")
                .at(l.now())
                .expect("where it is")
                .0
        }
        None => where_is(&l.w, id).2,
    };
    let (from, lap) = (l.now(), l.table().period);
    let (mut least, mut held) = (i64::MAX, None);
    while l.now() < from + 2 * lap && held.is_none() {
        let [a, b] = [car_1, car_2].map(place);
        let [dx, dz] = [(a.x - b.x) / 1000, (a.z - b.z) / 1000];
        let apart = (dx * dx + dz * dz).isqrt();
        least = least.min(apart);
        held = l.says().waits.filter(|_| l.says().next == Some(0));
        pass(&l.w, Duration::from_millis(250));
    }
    println!("#10182 they came to {least} mm of it, middle to middle; {held:?}");
    assert!(least >= 2 * CAR[1] / 1000, "through nothing: {least} mm");
    assert_eq!(held.expect("they wait for it").0, None, "not for whom");
    pass(&l.w, Duration::from_secs(30));
    assert_eq!(where_is(&l.w, car_2), stood, "it stands");
    maps(&server);
}

/// The rails are moved a metre towards where a Soul stands beside the last one, with nobody in any of them: none is drawn
/// onto them while she stands there, not even those that have free ground, and all are once she has gone.
#[test]
fn i10182_none_of_them_is_drawn_onto_its_way_over_somebody() {
    let l = seeded("line-draws");
    let (_server, _) = l.serve(&[]);
    l.at("near");
    let stand = || all(&l).map(|id| where_is(&l.w, id));
    let was = stand();
    let last = was[2].2.x / 1_000;
    let mut bea = Hand::new(&l.socket, &l.w, l.w.souls[1]);
    let b = goes(&l, &mut bea, [last, -101_400]);
    // It stands at the stop with her beside it, or has come back to it.
    if l.says().at.is_none() {
        l.at("near");
    }
    let row = l.seat(b);
    let at = Spot {
        slot: None,
        position: v3(0, 0, -M),
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: l.w.ground,
            height: 0,
        },
    };
    let node = Ref::Node(l.ids["way"]);
    l.edit(1, Op::Move { node, at });
    let says = |c: &Calls| {
        c.fault
            .as_ref()
            .is_some_and(|(_, why)| why.contains("in between"))
    };
    let said = l.until("it says who is in between", says);
    let (_, why) = said.fault.expect("why it stands");
    println!("#10182 {why}");
    let [who, by] = [l.ids[CARS[1]], b].map(replica::world_model::show);
    assert!(why.starts_with(&who) && why.contains(&by), "{why}");
    let stood = stand();
    pass(&l.w, Duration::from_secs(8));
    assert_eq!(stand(), stood, "none was drawn");
    assert_eq!(l.seat(b), row, "nobody moved her");
    goes(&l, &mut bea, [last, -108_000]);
    l.until("they go on", |c| c.next.is_some());
    let drawn = stand();
    for (was, is) in stood.iter().zip(&drawn) {
        let by = [is.2.x - was.2.x, is.2.z - was.2.z];
        assert!(
            by[0].abs() < 200_000 && (by[1] + M).abs() < 100_000,
            "all at once: {by:?}"
        );
    }
}

/// The rails of a ring, m, once round with eight bends, and its two stops: the second is most of a lap behind the first.
const RING: [[i64; 2]; 10] = [
    [-10, -80],
    [40, -80],
    [60, -100],
    [60, -200],
    [40, -220],
    [-60, -220],
    [-80, -200],
    [-80, -100],
    [-60, -80],
    [-10, -80],
];
const HERE: [i64; 2] = [20_000, -80_000 - BESIDE];
const THERE: [i64; 2] = [-10_000, -220_000 + BESIDE];

/// Two of them on one ring, one close behind the other: `engine` with its two, and before it, at the stop, `other` with
/// its own; and something small in the middle that a creator can move.
fn ring(tag: &str) -> Line {
    let rails: Vec<String> = RING
        .iter()
        .map(|[x, z]| format!("[{x}000,{z}000]"))
        .collect();
    let mut things = vec![format!(
        r#"{{"id":"way","def":"core-railway@1","ref":"core-railway@1","parent":null,"pose":[0,0,0,0],"scale_ppm":1000000,"name":"way","shape":{{"path":[{}],"width":2800}}}}"#,
        rails.join(",")
    )];
    let mut add = |id: &str, kind: &str, [x, z]: [i64; 2], yaw: i64, solid: &str| {
        things.push(format!(
            r#"{{"id":"{id}","def":"core-{kind}@1","ref":"core-{kind}@1","parent":null,"pose":[{x},0,{z},{yaw}],"scale_ppm":1000000,"name":"{id}","solids":[{solid}]}}"#
        ));
    };
    // The other first: whoever took what stands nearest, the first of them where they stand alike, would take its.
    for (engine, cars, mut x) in [
        ("other", ["other_1", "other_2"], 27_000),
        ("engine", CARS, -13_000),
    ] {
        let first = "[0,0,1120,4025,0,0,3200,0,0]";
        add(engine, "locomotive", [x, -80_000], 90_000, first);
        for (id, apart) in cars.iter().zip(APART) {
            x -= apart;
            let car = "[0,0,830,2020,0,0,1450,0,0]";
            add(id, "rail-wagon", [x, -80_000], 90_000, car);
        }
    }
    let shelter = "[880,0,20,1400,0,0,2500,0,0]";
    add("near", "tram-stop", HERE, 90_000, shelter);
    add("far", "tram-stop", THERE, 270_000, shelter);
    let plinth = "[0,0,300,300,0,0,1000,0,0]";
    add("box", "plinth", [-10_000, -150_000], 0, plinth);
    let kinds = [
        ("railway", "path"),
        ("locomotive", "point"),
        ("rail-wagon", "point"),
        ("tram-stop", "point"),
        ("plinth", "point"),
    ];
    let entries = ["locomotive", "rail_wagon", "tram_stop"].map(|k| format!("vehicles/{k}.json"));
    let entries: Vec<&str> = entries.iter().map(String::as_str).collect();
    let ids = [
        "way", "engine", "car_1", "car_2", "other", "other_1", "other_2", "near", "far", "box",
    ];
    made(
        tag,
        &entries,
        &kinds,
        &things,
        &ids,
        "engine",
        ((20, -88), 2, 0),
    )
}

/// Two go round one ring, one behind the other. The one before has left the stop with a rider in one of those it hauls;
/// the other stands at that stop now, where they stood; and a creator moves something far off. Each hauls its own, none
/// is taken by both, the one that goes goes on as it was, and nothing on the rails jumps. After a restart too.
#[test]
fn i10182_two_on_one_ring_never_take_each_others() {
    let l = ring("line-ring");
    let (server, _) = l.serve(&[]);
    let said = |id: Id| {
        let said = l.field_of(id, F_CALLS).as_ref().and_then(Calls::read);
        said.unwrap_or_default()
    };
    let course = |id: Id| l.field_of(id, F_COURSE).as_ref().and_then(Course::read);
    let of = |names: [&str; 3]| names.map(|n| l.ids[n]);
    let (one, other) = (
        of(["engine", "car_1", "car_2"]),
        of(["other", "other_1", "other_2"]),
    );
    let own = |when: &str| {
        for all in [one, other] {
            for id in &all[1..] {
                assert_eq!(said(*id).behind, Some(all[0]), "{when}: each has its own");
            }
        }
    };
    let mut ada = Hand::new(&l.socket, &l.w, l.w.souls[0]);
    let a = goes(&l, &mut ada, [HERE[0], HERE[1] - 3_000]);
    // Until the one before stands at the stop, which it may have left while she came.
    let waits = |what: &str, so: &dyn Fn() -> bool| {
        for _ in 0..1_200 {
            if so() {
                return;
            }
            pass(&l.w, Duration::from_millis(250));
        }
        panic!("{what}: {:?} and {:?}", said(one[0]), said(other[0]));
    };
    let here = |id: Id| {
        let c = said(id);
        c.at.is_some_and(|k| c.calls[k].stop == l.ids["near"])
    };
    waits("the one before is at the stop", &|| here(other[0]));
    own("at first");
    boards_on(&l, other[1], &mut ada, a);
    let place = |id: Id| match course(id) {
        Some(c) => c.load().unwrap().at(l.now()).expect("where it is").0,
        None => where_is(&l.w, id).2,
    };
    // How far the one of them that went farthest between two looks went more than it can, mm.
    let looks = |ms: u64| {
        let mut most = i64::MIN;
        let all: Vec<Id> = one.into_iter().chain(other).collect();
        let mut was: Vec<Vec3> = all.iter().map(|id| place(*id)).collect();
        let mut then = l.now();
        for _ in 0..ms / 250 {
            pass(&l.w, Duration::from_millis(250));
            let (is, now) = (
                all.iter().map(|id| place(*id)).collect::<Vec<Vec3>>(),
                l.now(),
            );
            for (a, b) in was.iter().zip(&is) {
                let [dx, dz] = [(a.x - b.x) / 1000, (a.z - b.z) / 1000];
                let can = 6 * (now - then) / 1000;
                most = most.max((dx * dx + dz * dz).isqrt() - can);
            }
            (was, then) = (is, now);
        }
        most
    };
    let move_box = |seq: u64, x: i64| {
        let at = Spot {
            slot: None,
            position: v3(x * 1_000, 0, -150 * M),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: l.w.ground,
                height: 0,
            },
        };
        let node = Ref::Node(l.ids["box"]);
        l.edit(seq, Op::Move { node, at });
    };
    let gone = || said(other[0]).at.is_none();
    waits("one has left and the other come", &|| {
        gone() && here(one[0])
    });
    let was = other.map(course);
    move_box(1, -14_000);
    let most = looks(6_000);
    println!("#10182 the farthest went {most} mm more than it can");
    assert!(most < 300, "none jumped");
    assert!(gone(), "all of it while it was under way");
    assert_eq!(other.map(course), was, "it goes on as it was");
    own("after the edit");
    drop(server);
    let (_server, _) = l.serve(&[]);
    move_box(2, -10_000);
    assert!(looks(3_000) < 300, "none jumped after the restart");
    own("after the restart");
    assert_eq!(l.seat(a).0, other[1], "she sits where she sat");
    let mut ada = again(&l, &ada);
    let there = || {
        let c = said(other[0]);
        c.at.is_some_and(|k| c.calls[k].stop == l.ids["far"])
    };
    waits("it comes to the other stop", &there);
    let rose = alone(&mut ada, "eden:rise");
    assert_eq!(rose.kind, 1, "she gets off there: {rose:?}");
    assert!(off(&l, a, THERE) < 8_000, "by the stop");
}

/// Somebody stands between two of them as they stand at a stop, coupled with room for one: none of them starts while she
/// is there, none touches her, and they go on once she has gone.
#[test]
fn i10182_somebody_between_two_of_them_is_never_touched() {
    let l = seeded_as("line-between", &CARS, 2, ([APART[0], 5_000], false));
    let (_server, _) = l.serve(&[]);
    let mut bea = Hand::new(&l.socket, &l.w, l.w.souls[1]);
    goes(&l, &mut bea, [-52_000, -104_000]);
    l.at("near");
    let now = l.now();
    let [_, one, two] = tables(&l).map(|on| on.at(now).expect("where it is").0.x / 1000);
    let b = goes(&l, &mut bea, [(one + two) / 2, -100_000]);
    let stood = l.seat(b);
    let hers = |c: &Calls| c.waits.is_some_and(|(w, _)| w == Some(b));
    l.until("it waits for her", hers);
    pass(&l.w, Duration::from_secs(25));
    assert!(hers(&l.says()), "still: {:?}", l.says());
    assert_eq!(l.seat(b), stood, "nobody moved her");
    let near = all(&l).map(|id| l.near_of(id, if id == l.bus { FIRST } else { CAR }, b));
    println!("#10182 between two of them: {near:?} um");
    assert!(
        near.iter().all(|&n| n >= 280_000),
        "none touched her: {near:?}"
    );
    goes(&l, &mut bea, [-52_000, -106_000]);
    l.until("it goes on", |c| c.at.is_none() && c.waits.is_none());
}

/// The entry of the first one says no line any more when the world is served again, and those behind it came into the world
/// before it: all of them come to a stand together, each put down once and in its place behind the other.
#[test]
fn i10182_those_behind_one_whose_entry_lost_its_line_stand_with_it() {
    let l = seeded_as("line-behind-no-entry", &CARS, 2, (APART, true));
    let (server, _) = l.serve(&[]);
    let mut ada = Hand::new(&l.socket, &l.w, l.w.souls[0]);
    let a = goes(&l, &mut ada, [-45_000, -103_000]);
    l.at("near");
    boards_on(&l, l.ids[CARS[0]], &mut ada, a);
    l.between(3_000);
    drop(server);
    loses_its_line(&l, "locomotive");
    let from = logged_all(&l.w).len();
    let (_server, _) = l.serve(&[]);
    l.until("it runs no line", |c| *c == Calls::default());
    pass(&l.w, Duration::from_secs(3));
    for id in all(&l) {
        let changes = l.entries_of(id, from).into_iter().flatten();
        let ends = changes.filter(|c| match c {
            Change::Set { field, to, .. } => *field == F_COURSE && Course::read(to).is_none(),
            _ => false,
        });
        assert_eq!(ends.count(), 1, "put down once: {id:?}");
    }
    let stand = all(&l).map(|id| where_is(&l.w, id).2);
    println!("#10182 without a line they stand at {stand:?}");
    for (two, is) in stand.windows(2).zip(APART) {
        let far = (two[0].x - two[1].x) / 1000 - is;
        assert!(far.abs() <= 100, "{far} mm out of its place");
    }
    let mut ada = again(&l, &ada);
    let rose = alone(&mut ada, "eden:rise");
    assert_eq!(rose.kind, 1, "she gets off where it stands: {rose:?}");
}
