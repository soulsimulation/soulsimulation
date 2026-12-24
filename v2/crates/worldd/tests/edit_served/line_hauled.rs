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

fn seeded(tag: &str) -> Line {
    seeded_long(tag, &CARS, 0)
}

/// TRIAL: with these wagons, among `small` things in the town, and a hundred beside the rails where there are any.
fn seeded_long(tag: &str, cars: &[&str], small: usize) -> Line {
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
    let mut x = if cars.len() > 2 { -35_000 } else { -41_000 };
    add(
        "engine",
        "locomotive",
        [x, -100_000],
        90_000,
        solid(FIRST, 3_200),
    );
    let beside = (0..50).map(|k| [-79_000 + 2_000 * k, -96_000]);
    let beside = beside.chain((0..43).map(|k| [56_000, -145_000 - 2_000 * k]));
    for (k, at) in beside.enumerate().filter(|_| small > 0) {
        add(&format!("b{k}"), "plinth", at, 0, "[0,0,600,600,0,0,1000,0,0]".into());
    }
    for (id, apart) in cars.iter().zip([APART[0], APART[1], APART[1], APART[1]]) {
        x -= apart;
        add(id, "rail-wagon", [x, -100_000], 90_000, solid(CAR, 1_450));
    }
    let shelter = "[880,0,20,1400,0,0,2500,0,0]";
    add("near", "tram-stop", NEAR, 90_000, shelter.into());
    add("far", "tram-stop", FAR, 0, shelter.into());
    let kinds = [
        ("railway", "path"),
        ("locomotive", "point"),
        ("rail-wagon", "point"),
        ("tram-stop", "point"),
        ("plinth", "point"),
    ];
    let entries = ["locomotive", "rail_wagon", "tram_stop"].map(|k| format!("vehicles/{k}.json"));
    let entries: Vec<&str> = entries.iter().map(String::as_str).collect();
    let mut ids = vec!["way", "engine", "near", "far"];
    ids.extend(cars);
    made(
        tag,
        &entries,
        &kinds,
        &things,
        &ids,
        "engine",
        ((-48, -108), small),
    )
}

/// Every one of its things, the first one first.
fn all(l: &Line) -> [Id; 3] {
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

/// One of those behind it is a Soul's own, which not everybody may be told of: the others go without it, it stands where
/// it did, on the rails, and on the way back they stop before it and do not say for whom.
#[test]
fn i10182_one_that_not_everybody_may_be_told_of_is_not_hauled() {
    let l = seeded("line-own");
    // Served once, until what it wrote can be read: its log's first part, and the header its views' thread writes later.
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

/// TRIAL: what a whole train costs, engine and wagons, with somebody aboard.
#[test]
#[ignore = "a measurement"]
fn i10182_measures_a_whole_train() {
    for cars in [&["car_1"][..], &["car_1", "car_2", "car_3", "car_4"][..]] {
        let l = seeded_long(&format!("line-cost-{}", cars.len()), cars, 10_000);
        let path = l.w.dir.join("mark");
        let said = path.to_str().unwrap();
        let (server, _) = l.serve_in(&[], &[("WORLDD_TEST_CLOCK", "1"), ("WORLDD_TRIAL_MARK", said)]);
        let mark = |what: &str| {
            let new = path.with_extension("new");
            std::fs::write(&new, format!("{} behind, {what}", cars.len())).unwrap();
            std::fs::rename(&new, &path).unwrap();
            while path.exists() {
                pass(&l.w, Duration::from_millis(50));
            }
            pass(&l.w, Duration::from_millis(200));
            for line in server.lines.try_iter().filter(|l| l.contains("TRIAL cost")) {
                println!("{line}");
            }
        };
        let mut ada = Hand::new(&l.socket, &l.w, l.w.souls[0]);
        let a = goes(&l, &mut ada, [-45_000, -103_000]);
        l.at("near");
        boards_on(&l, l.ids["car_1"], &mut ada, a);
        mark("before");
        l.between(0);
        l.at("far");
        l.between(0);
        l.at("near");
        pass(&l.w, Duration::from_secs(5));
        mark("a lap with one aboard and one by the near stop");
        for id in cars.iter().map(|c| l.ids[*c]) {
            assert!(l.field_of(id, F_COURSE).is_some(), "it is hauled");
        }
        println!("#10182 there and back takes {} s", l.table().period / M);
        drop(server);
    }
}
