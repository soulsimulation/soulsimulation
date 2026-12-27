//! #11232: a creator turns a thing that goes from stop to stop by itself, where it stands: it is read anew, as one that is
//! moved. Turned round it has its stops on the side nobody gets off to, and says why it runs no line; turned back, or that
//! undone, it goes on. Before, only where it stood was looked at, and it kept its line, or its refusal, from before.
use super::*;

/// The creator turns `thing` to `yaw`, mdeg, where it stands.
fn turns(l: &Line, seq: u64, thing: Id, yaw: i64) {
    let at = Spot {
        slot: None,
        position: where_is(&l.w, thing).2,
        orientation: Quat::from_yaw_mdeg(yaw).unwrap(),
        support: Support::Surface {
            surface: l.w.ground,
            height: 0,
        },
    };
    let node = Ref::Node(thing);
    l.edit(seq, Op::Move { node, at });
}

/// What the line says a while after an edit, and whether it is on a course. One that is turned off its way is left so for
/// 5 s, and looked at once a second.
fn then(l: &Line, what: &str) -> (Option<String>, bool) {
    pass(&l.w, Duration::from_secs(8));
    let fault = l.says().fault.map(|(name, _)| name.as_str().to_owned());
    let goes = l.course().is_some();
    println!("#11232 {what}: {fault:?}, on a course: {goes}");
    (fault, goes)
}

#[test]
fn i11232_one_turned_where_it_stands_is_read_anew() {
    let l = seeded("i11232-line", &ALL);
    let (_server, _) = l.serve(&[]);
    l.at("stop_1");
    let refused = (Some("line-few-stops".to_owned()), false);
    // At its first stop it faces along its way, 180 degrees.
    turns(&l, 1, l.bus, 0);
    let round = then(&l, "turned round");
    let got = member_bay::undo_from(&l.w, &l.socket, l.author, 30);
    assert_eq!(got.kind, 1, "its turn undone: {got:?}");
    let undone = then(&l, "its turn undone");
    l.at("stop_2");
    l.at("stop_1");
    turns(&l, 60, l.bus, 0);
    let again = then(&l, "turned round again");
    turns(&l, 90, l.bus, 180_000);
    let back = then(&l, "turned back");
    assert_eq!(
        [round, undone, again, back],
        [refused.clone(), (None, true), refused, (None, true)],
        "turned round, that undone, turned round again and turned back"
    );
    l.at("stop_2");
}

/// Set across its road it is drawn back onto its way and goes on, whether it was moved there so or turned there.
#[test]
fn i11232_one_turned_across_its_road_does_what_one_moved_there_does() {
    let l = seeded("i11232-line-across", &ALL);
    let (_server, _) = l.serve(&[]);
    l.at("stop_1");
    let node = Ref::Node(l.bus);
    let to = |yaw: i64| Spot {
        slot: None,
        position: v3(EDGES[1] * 1_000, 0, -84_000_000),
        orientation: Quat::from_yaw_mdeg(yaw).unwrap(),
        support: Support::Surface {
            surface: l.w.ground,
            height: 0,
        },
    };
    let at = to(90_000);
    l.edit(1, Op::Move { node, at });
    let moved = then(&l, "moved, across its road");
    l.at("stop_1");
    let at = to(180_000);
    l.edit(30, Op::Move { node, at });
    turns(&l, 60, l.bus, 90_000);
    let turned = then(&l, "turned across its road");
    assert_eq!([&moved, &turned], [&(None, true); 2]);
    l.at("stop_1");
}

/// Which way `thing` faces in the world's tree, in whole steps of 15 degrees.
fn faces(l: &Line, thing: Id) -> i64 {
    let (served, _) = served_copy(&l.w);
    let n = served.tree().node(served.tree().handle(thing).unwrap());
    let has = n.unwrap().place().unwrap().orientation;
    let step = |k: &i64| Quat::from_yaw_mdeg(k * 15_000).unwrap() == has;
    (0..24).find(step).expect("a whole step") * 15
}

/// Turns it `steps` times by 15 degrees, as the page does: each click from where the world has it by then.
fn clicks(l: &Line, seq: u64, thing: Id, steps: u64) -> Vec<i64> {
    let turned = (0..steps).map(|k| {
        turns(l, seq + 25 * k, thing, (faces(l, thing) + 15) * 1_000);
        pass(&l.w, Duration::from_millis(700));
        faces(l, thing)
    });
    turned.collect()
}

/// A creator turns it round with the page's button, a step at a time, where it has room, and round again; the first click
/// finds it on its way. Turned by one step and left so, it is drawn back onto its way and goes on.
#[test]
fn i11232_one_is_turned_round_step_by_step() {
    let l = seeded("i11232-line-steps", &ALL);
    let (_server, _) = l.serve(&[]);
    l.at("stop_1");
    // Beside a stop it would swing into the shelter, which the world refuses.
    let at = Spot {
        slot: None,
        position: v3(EDGES[1] * 1_000, 0, -84_000_000),
        orientation: Quat::from_yaw_mdeg(180_000).unwrap(),
        support: Support::Surface {
            surface: l.w.ground,
            height: 0,
        },
    };
    let node = Ref::Node(l.bus);
    l.edit(1, Op::Move { node, at });
    l.between(300);
    let stood = where_is(&l.w, l.bus).2;
    let round = clicks(&l, 50, l.bus, 12);
    println!("#11232 clicked: {round:?}");
    let (fault, goes) = then(&l, "clicked round");
    let want: Vec<i64> = (1..=12).map(|k| (180 + 15 * k) % 360).collect();
    assert_eq!(round, want);
    assert_eq!((fault.as_deref(), goes), (Some("line-few-stops"), false));
    assert_eq!(where_is(&l.w, l.bus).2, stood, "where it stood");
    let back = clicks(&l, 450, l.bus, 12);
    println!("#11232 clicked on: {back:?}");
    assert_eq!(back.last(), Some(&180));
    assert_eq!(then(&l, "clicked round again"), (None, true));
    l.at("stop_2");
    l.at("stop_1");
    let once = clicks(&l, 850, l.bus, 1);
    assert_eq!(once, [195], "one step");
    let back = (0..100).any(|_| {
        pass(&l.w, Duration::from_millis(100));
        l.course().is_some()
    });
    assert!(back && faces(&l, l.bus) == 180, "back on its way");
    l.at("stop_2");
}

/// Something else in the world is moved while the line stands at a stop, and while it is between two: nothing is written on
/// the thing for that.
#[test]
fn i11232_one_that_nobody_touched_is_not_read_anew() {
    let l = seeded("i11232-line-left", &ALL);
    let (_server, _) = l.serve(&[]);
    let node = Ref::Node(l.ids["box"]);
    let mut seen = Vec::new();
    l.at("stop_1");
    for (seq, x) in [(1, 10_000), (30, -10_000)] {
        let from = logged_all(&l.w).len();
        let at = Spot {
            slot: None,
            position: v3(x * 1_000, 0, -95_000_000),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: l.w.ground,
                height: 0,
            },
        };
        l.edit(seq, Op::Move { node, at });
        pass(&l.w, Duration::from_secs(1));
        seen.push(l.entries(from).len());
        l.between(3_000);
    }
    assert_eq!(seen, [0, 0], "at its stop, and between two");
}

/// One that another hauls is turned across the rails where it stands: it is let go, left so for a while, and then drawn
/// back along the rails and hauled again.
#[test]
fn i11232_one_that_is_hauled_is_let_go_and_drawn_back_when_it_is_turned() {
    let l = hauled::seeded("i11232-hauls");
    let (_server, _) = l.serve(&[]);
    l.at("near");
    let [_, _, last] = hauled::all(&l);
    let behind = || {
        let own = l.field_of(last, F_CALLS);
        own.as_ref().and_then(Calls::read).and_then(|c| c.behind)
    };
    let soon = |on: Option<Id>| {
        let t = (0..120).find(|_| {
            pass(&l.w, Duration::from_millis(100));
            behind() == on
        });
        println!(
            "#11232 behind {on:?} after {t:?} times 100 ms, facing {}",
            faces(&l, last)
        );
        t.expect("behind it, or not")
    };
    assert_eq!((behind(), faces(&l, last)), (Some(l.bus), 90));
    turns(&l, 1, last, 0);
    soon(None);
    pass(&l.w, Duration::from_secs(3));
    assert_eq!(
        (behind(), faces(&l, last)),
        (None, 0),
        "left as it was turned"
    );
    soon(Some(l.bus));
    assert_eq!(faces(&l, last), 90, "along the rails");
    l.at("far");
    assert_eq!(behind(), Some(l.bus), "hauled on");
}

/// With somebody in it, it is turned as little as it is moved.
#[test]
fn i11232_one_with_a_rider_is_not_turned() {
    let l = seeded("i11232-line-in", &ALL);
    let (_server, _) = l.serve(&[]);
    let mut ada = Hand::new(&l.socket, &l.w, l.w.souls[0]);
    let a = goes(&l, &mut ada, [EDGES[1] + 6_000, -98_000]);
    l.at("stop_1");
    boards(&l, &mut ada, a);
    let stood = where_is(&l.w, l.bus).2;
    let tries = |seq: u64, by: i64, yaw: i64| {
        let at = Spot {
            slot: None,
            position: Vec3::new(stood.x, stood.y, stood.z + by),
            orientation: Quat::from_yaw_mdeg(yaw).unwrap(),
            support: Support::Surface {
                surface: l.w.ground,
                height: 0,
            },
        };
        let node = Ref::Node(l.bus);
        let ops = [Op::Move { node, at }];
        let got = member_bay::try_edit_from(&l.w, &l.socket, l.author, seq, &ops, true);
        println!(
            "#11232 a rider in it: {} {} {}",
            got.kind, got.reason, got.detail
        );
        (got.kind, got.reason)
    };
    let moved = tries(1, 1_000_000, 180_000);
    let turned = tries(30, 0, 0);
    assert_eq!(moved, (2, "edit.in-use".to_owned()));
    assert_eq!(turned, moved);
}
