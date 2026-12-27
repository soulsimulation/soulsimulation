//! #11250: a thing that goes from stop to stop is turned where it stands, and somebody is in it, or in one it goes with,
//! before it is put back along its way. Turned a step it is put back with them in their seats, once nothing is in
//! between; turned farther it says why it stands, and goes on when they are off. One that nobody is in is put back whoever
//! is in the others. Before, all of them stood until everybody had got off.
use super::*;

/// The creator turns `thing` where it stands to `yaw`, mdeg.
fn turns(l: &Line, seq: u64, thing: Id, yaw: i64) {
    let at = on_ground(l, where_is(&l.w, thing).2, yaw);
    let node = Ref::Node(thing);
    l.edit(seq, Op::Move { node, at });
    assert!(facing(l, thing, yaw), "turned to {yaw}");
}

fn on_ground(l: &Line, position: Vec3, yaw: i64) -> Spot {
    Spot {
        slot: None,
        position,
        orientation: Quat::from_yaw_mdeg(yaw).unwrap(),
        support: Support::Surface {
            surface: l.w.ground,
            height: 0,
        },
    }
}

/// Whether `thing` faces `yaw`, mdeg, to a tenth of a degree.
fn facing(l: &Line, thing: Id, yaw: i64) -> bool {
    let (served, _) = served_copy(&l.w);
    let n = served.tree().node(served.tree().handle(thing).unwrap());
    let is = n.unwrap().place().unwrap().orientation;
    let ahead = |q: Quat| q.rotate(v3(0, 0, M)).unwrap();
    let [a, b] = [is, Quat::from_yaw_mdeg(yaw).unwrap()].map(ahead);
    (a.x - b.x).abs() < 2_000 && (a.z - b.z).abs() < 2_000
}

/// How often `thing` was put down since part `from` of the log.
fn put_down(l: &Line, thing: Id, from: usize) -> usize {
    let changes = l.entries_of(thing, from).into_iter().flatten();
    changes
        .filter(|c| matches!(c, Change::Reparent { .. }))
        .count()
}

/// What was put down since part `from` of the log, and into what, in the log's order.
fn put_in_order(l: &Line, from: usize) -> Vec<(Id, Id)> {
    let log = logged_all(&l.w);
    let effects = log[from..].iter().flat_map(|p| &p.effects);
    let changes = effects.flat_map(|e| match &e.body {
        Body::Changes(cs) => cs.as_slice(),
        _ => &[],
    });
    let put = changes.filter_map(|c| match &c.change {
        Change::Reparent { node, pose, .. } => Some((*node, pose.frame.node)),
        _ => None,
    });
    put.collect()
}

/// Every place `body` has had since part `from` of the log.
fn places(l: &Line, body: Id, from: usize) -> BTreeSet<(Id, Option<u64>)> {
    let mut out = BTreeSet::from([(l.seat(body).0, l.seat(body).1)]);
    for p in &logged_all(&l.w)[from..] {
        for e in &p.effects {
            let Body::Changes(cs) = &e.body else { continue };
            for c in cs {
                if let Change::Reparent { node, pose, .. } = &c.change
                    && *node == body
                {
                    out.insert((pose.frame.node, pose.frame.slot));
                }
            }
        }
    }
    out
}

/// It stands at its first stop, facing 180 degrees, is turned by `by`, and Ada gets on while it stands so.
fn boarded_turned(l: &Line, ada: &mut Hand, by: i64) -> (Id, usize) {
    let a = goes(l, ada, [EDGES[1] + 6_000, -98_000]);
    l.at("stop_1");
    let from = logged_all(&l.w).len();
    turns(l, 1, l.bus, 180_000 + by);
    // It is looked at within the second, and left so for five.
    let stands = (0..25).any(|_| {
        pass(&l.w, Duration::from_millis(50));
        l.course().is_none()
    });
    assert!(stands, "it stands");
    boards(l, ada, a);
    let order = put_in_order(l, from);
    // The turn itself is the first of them.
    let mut then = order.iter().skip_while(|(n, _)| *n != l.bus).skip(1);
    let first = then.find(|(n, to)| *n == l.bus || (*n == a && *to == l.bus));
    assert_eq!(
        first.map(|(n, _)| *n),
        Some(a),
        "she was in it before anything put it back: {order:?}"
    );
    (a, from)
}

#[test]
fn i11250_one_boarded_after_a_step_s_turn_is_put_back_with_its_rider() {
    let l = seeded("i11250-line-step", &ALL);
    let (_server, _) = l.serve(&[]);
    let mut ada = Hand::new(&l.socket, &l.w, l.w.souls[0]);
    let (a, _) = boarded_turned(&l, &mut ada, 15_000);
    let (seat, aboard) = (l.seat(a), logged_all(&l.w).len());
    let from = l.now();
    l.until("it goes on", |c| c.next.is_some() && c.fault.is_none());
    println!("#11250 it goes on after {} ms", (l.now() - from) / 1_000);
    assert!(facing(&l, l.bus, 180_000), "along its way");
    assert_eq!(l.seat(a), seat, "in her seat, where she sat in it");
    l.at("stop_2");
    assert_eq!(places(&l, a, aboard).len(), 1, "never off her seat");
    let rose = alone(&mut ada, "eden:rise");
    assert_eq!(rose.kind, 1, "she gets off: {rose:?}");
    assert!(l.off_stop(a, "stop_2") < 6_000, "by the next stop");
}

#[test]
fn i11250_one_boarded_after_a_wide_turn_says_why_until_its_rider_is_off() {
    let l = seeded("i11250-line-wide", &ALL);
    let (_server, _) = l.serve(&[]);
    let mut ada = Hand::new(&l.socket, &l.w, l.w.souls[0]);
    let (a, _) = boarded_turned(&l, &mut ada, 30_000);
    let (seat, aboard) = (l.seat(a), logged_all(&l.w).len());
    pass(&l.w, Duration::from_secs(8));
    // What the one she is in says of itself: that is what she can read.
    let fault = l.says().fault.expect("why it stands");
    println!("#11250 {fault:?}");
    assert_eq!(fault.0.as_str(), "line-off-its-way");
    assert!(
        fault.1.contains("turned 30 degrees") && fault.1.contains("goes on once they have got off"),
        "{fault:?}"
    );
    assert!(facing(&l, l.bus, 210_000) && put_down(&l, l.bus, aboard) == 0);
    assert_eq!(l.seat(a), seat);
    let rose = alone(&mut ada, "eden:rise");
    assert_eq!(rose.kind, 1, "she gets off where it stands: {rose:?}");
    goes(&l, &mut ada, [EDGES[1] + 9_000, -98_000]);
    l.until("it goes on", |c| c.next.is_some() && c.fault.is_none());
    assert!(facing(&l, l.bus, 180_000), "along its way");
}

/// Something stands where it would swing over as it is put back.
#[test]
fn i11250_one_with_a_rider_is_put_back_through_nothing() {
    let l = seeded("i11250-line-between", &ALL);
    let (_server, _) = l.serve(&[]);
    let mut ada = Hand::new(&l.socket, &l.w, l.w.souls[0]);
    let a = goes(&l, &mut ada, [EDGES[1] + 6_000, -98_000]);
    l.at("stop_1");
    turns(&l, 1, l.bus, 195_000);
    // Its end has moved aside by more than a metre: the box, 1.2 m wide, on the ground it has left there.
    let bus = where_is(&l.w, l.bus).2;
    let aside = Quat::from_yaw_mdeg(15_000).unwrap();
    let side = aside.rotate(v3(0, 0, M)).unwrap().x.signum();
    let by = Quat::from_yaw_mdeg(180_000).unwrap();
    let by = by.rotate(v3(-side * 1_000_000, 0, 4_300_000)).unwrap();
    let node = Ref::Node(l.ids["box"]);
    let at = on_ground(&l, v3(bus.x + by.x, 0, bus.z + by.z), 0);
    l.edit(30, Op::Move { node, at });
    boards(&l, &mut ada, a);
    let (seat, aboard) = (l.seat(a), logged_all(&l.w).len());
    let between = |c: &Calls| {
        let why = c.fault.as_ref().map(|f| f.1.as_str());
        why.is_some_and(|w| w.contains("in between"))
    };
    let said = l.until("it says what is in between", between);
    println!("#11250 {:?}", said.fault);
    pass(&l.w, Duration::from_secs(4));
    assert!(facing(&l, l.bus, 195_000) && put_down(&l, l.bus, aboard) == 0);
    let node = Ref::Node(l.ids["box"]);
    let at = on_ground(&l, v3(BOX[0] * 1_000, 0, BOX[1] * 1_000), 0);
    l.edit(60, Op::Move { node, at });
    l.until("it goes on", |c| c.next.is_some() && c.fault.is_none());
    assert!(facing(&l, l.bus, 180_000), "along its way");
    assert_eq!(l.seat(a), seat, "in her seat");
}

/// The last of a train is turned across the rails with somebody in the one before it: it is put back as when nobody is in
/// any, and all go on.
#[test]
fn i11250_one_that_nobody_is_in_is_put_back_with_riders_in_the_others() {
    let l = hauled::seeded("i11250-hauls");
    let (_server, _) = l.serve(&[]);
    let mut ada = Hand::new(&l.socket, &l.w, l.w.souls[0]);
    let a = goes(&l, &mut ada, [-45_000, -103_000]);
    l.at("near");
    let [_, first, last] = hauled::all(&l);
    boards_on(&l, first, &mut ada, a);
    let (seat, aboard) = (l.seat(a), logged_all(&l.w).len());
    let stood = where_is(&l.w, first).2;
    turns(&l, 1, last, 0);
    let from = l.now();
    let behind = || {
        let own = l.field_of(last, F_CALLS);
        own.as_ref().and_then(Calls::read).and_then(|c| c.behind)
    };
    let back = (0..200).any(|_| {
        pass(&l.w, Duration::from_millis(100));
        behind() == Some(l.bus) && facing(&l, last, 90_000)
    });
    let after = (l.now() - from) / 1_000;
    println!("#11250 hauled again after {after} ms: {back}");
    assert!(back, "along the rails and hauled again: {:?}", l.says());
    assert!(after > 3_000, "left for a while as it was turned");
    let is = where_is(&l.w, first).2;
    let moved = [is.x - stood.x, is.z - stood.z];
    assert!(moved.iter().all(|d| d.abs() < 50_000), "hers: {moved:?}");
    assert_eq!(l.seat(a), seat, "in her seat");
    l.at("far");
    assert_eq!(places(&l, a, aboard).len(), 1, "never off her seat");
    let rose = alone(&mut ada, "eden:rise");
    assert_eq!(rose.kind, 1, "she gets off: {rose:?}");
}

/// The first of a train is turned a step with somebody in the last: it is put back once it is left so, and all go on.
#[test]
fn i11250_an_empty_first_is_put_back_with_riders_behind_it() {
    let l = hauled::seeded("i11250-first");
    let (_server, _) = l.serve(&[]);
    let mut ada = Hand::new(&l.socket, &l.w, l.w.souls[0]);
    let a = goes(&l, &mut ada, [-45_000, -103_000]);
    l.at("near");
    let last = hauled::all(&l)[2];
    boards_on(&l, last, &mut ada, a);
    let (seat, aboard) = (l.seat(a), logged_all(&l.w).len());
    let stood = where_is(&l.w, last).2;
    turns(&l, 1, l.bus, 105_000);
    let from = l.now();
    let back = (0..200).any(|_| {
        pass(&l.w, Duration::from_millis(100));
        facing(&l, l.bus, 90_000)
    });
    let after = (l.now() - from) / 1_000;
    println!("#11250 the first along the rails after {after} ms: {back}");
    assert!(back, "along the rails: {:?}", l.says());
    assert!(after > 3_000, "left for a while as it was turned");
    let is = where_is(&l.w, last).2;
    let moved = [is.x - stood.x, is.z - stood.z];
    assert!(moved.iter().all(|d| d.abs() < 50_000), "hers: {moved:?}");
    l.at("far");
    assert_eq!(l.seat(a), seat, "in her seat");
    assert_eq!(places(&l, a, aboard).len(), 1, "never off her seat");
}
