//! A creator changes something, then moves a thing that goes from stop to stop by itself, and it drives on. Both changes
//! are taken back and done again: that it drove on is nobody's change of what the creator did.
use super::*;

fn spot(l: &Line, [x, z]: [i64; 2], yaw: i64) -> Spot {
    Spot {
        slot: None,
        position: v3(x * 1000, 0, z * 1000),
        orientation: Quat::from_yaw_mdeg(yaw).unwrap(),
        support: Support::Surface {
            surface: l.w.ground,
            height: 0,
        },
    }
}

/// Asks for `asked` from intent `first` on.
fn asks(l: &Line, first: u64, asked: &Asked) -> Got {
    let mut maker = connect_socket(&l.socket);
    maker
        .set_read_timeout(Some(Duration::from_secs(60)))
        .unwrap();
    let mut basis = 0;
    for seq in first..first + 20 {
        let bytes = asked_intent(&l.w, l.author.1, seq, basis, asked);
        maker
            .write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
            .unwrap();
        maker.write_all(&bytes).unwrap();
        clock_sent(&maker, clock_of(&l.w.dir).as_ref(), l.author.0, seq);
        let got = socket_end(&mut maker);
        if got.reason == "edit.stale" || got.reason == "edit.body-stale" {
            basis = got.version;
            continue;
        }
        return got;
    }
    panic!("the world went on at each")
}

/// The thing's own place and turn, µm: where it was put down last.
fn at(l: &Line, thing: Id) -> Vec3 {
    where_is(&l.w, thing).2
}

#[test]
fn i10401_a_move_of_it_is_undone_after_it_drove_on() {
    let l = seeded("i10401-line", &ALL);
    let (_server, _) = l.serve(&[]);
    let mut said = Vec::new();
    let mut ask = |first: u64, what: &str, asked: &Asked| {
        let got = asks(&l, first, asked);
        println!("LINE {what}: {} {} {}", got.kind, got.reason, got.detail);
        said.push((what.to_owned(), got.kind));
    };
    l.at("stop_1");
    let (stood, box_) = (at(&l, l.bus), at(&l, l.ids["box"]));
    let to = spot(&l, [10_000, -95_000], 0);
    let node = Ref::Node(l.ids["box"]);
    l.edit(1, Op::Move { node, at: to });
    // On along its way, in front of its first corner.
    let to = spot(&l, [EDGES[1], -108_000], 180_000);
    let node = Ref::Node(l.bus);
    l.edit(30, Op::Move { node, at: to });
    l.between(3_000);
    l.at("stop_2");
    l.between(3_000);
    ask(60, "its move undone", &Asked::Undo);
    println!("LINE it stands at {:?}, stood at {stood:?}", at(&l, l.bus));
    ask(90, "the box's move undone", &Asked::Undo);
    let back = at(&l, l.ids["box"]) == box_;
    ask(120, "the box's move done again", &Asked::Redo);
    l.between(3_000);
    ask(150, "its move done again", &Asked::Redo);
    l.between(1_000);
    assert!(back && said.iter().all(|(_, kind)| *kind == 1), "{said:#?}");
}

/// Taken away and that taken back, it drives on; its removal is done again.
#[test]
fn i10401_a_removal_of_it_is_done_again_after_it_drove_on() {
    let l = seeded("i10401-line-r", &ALL);
    let (_server, _) = l.serve(&[]);
    l.at("stop_1");
    let node = Ref::Node(l.bus);
    l.edit(1, Op::Remove { node });
    let got = asks(&l, 30, &Asked::Undo);
    assert_eq!(got.kind, 1, "its removal undone: {got:?}");
    l.between(3_000);
    let got = asks(&l, 60, &Asked::Redo);
    println!(
        "LINE its removal done again: {} {} {}",
        got.kind, got.reason, got.detail
    );
    assert_eq!(got.kind, 1, "{got:?}");
}

/// Painted, it drives on, and the paint is taken back.
#[test]
fn i10401_a_colour_of_it_is_undone_after_it_drove_on() {
    let l = seeded("i10401-line-p", &ALL);
    let (_server, _) = l.serve(&[]);
    l.at("stop_1");
    let part = Value::Text(Name::new(replica::tint::WHOLE).unwrap());
    let to = Value::Array(vec![Value::Array(vec![part, Value::Uint(0xff_0000)])]);
    let (node, field) = (Ref::Node(l.bus), replica::tint::F_TINT);
    l.edit(1, Op::Set { node, field, to });
    l.between(3_000);
    let got = asks(&l, 30, &Asked::Undo);
    println!(
        "LINE its colour undone: {} {} {}",
        got.kind, got.reason, got.detail
    );
    assert_eq!(got.kind, 1, "{got:?}");
}

/// Somebody gets on it, and rides it: the undo of its move is refused for as long as that lasts, in words that say what
/// to do, and goes through once they got off.
#[test]
fn i10401_a_move_of_it_is_not_undone_under_a_rider() {
    let l = seeded("i10401-line-in", &ALL);
    let (_server, _) = l.serve(&[]);
    let mut ada = Hand::new(&l.socket, &l.w, l.w.souls[0]);
    let a = goes(&l, &mut ada, [EDGES[1] + 6_000, -98_000]);
    let to = spot(&l, [EDGES[1], -82_000], 180_000);
    let node = Ref::Node(l.bus);
    l.edit(1, Op::Move { node, at: to });
    let refused = |seq: u64, when: &str| {
        let got = asks(&l, seq, &Asked::Undo);
        println!(
            "LINE its move, {when}: {} {} {}",
            got.kind, got.reason, got.detail
        );
        assert_eq!(
            (got.kind, got.reason.as_str()),
            (2, "edit.in-use"),
            "{when}: {got:?}"
        );
        got.detail
    };
    l.at("stop_1");
    ada.send("eden:board", l.bus, BTreeMap::new());
    // On her way to it she is no reason to refuse, as with a move by hand; sitting down in it she is.
    let soon = |on: Id| {
        let t = (0..150).find(|_| {
            pass(&l.w, Duration::from_millis(50));
            l.seat(a).0 == on
        });
        println!("LINE in {on:?} after {t:?} times 50 ms, {:?}", l.seat(a).2);
        assert!(t.is_some(), "in {on:?}");
    };
    soon(l.bus);
    refused(30, "as she gets on");
    let got = socket_end(&mut ada.s);
    assert_eq!((got.kind, l.seat(a).0), (1, l.bus), "aboard: {got:?}");
    assert!(refused(60, "as it stands").contains("; next: "));
    l.between(1_000);
    refused(90, "on its way");
    l.at("stop_2");
    ada.send_to("eden:rise", None, BTreeMap::new());
    pass(&l.w, Duration::from_millis(100));
    refused(120, "as she gets off");
    soon(l.w.ground);
    let got = socket_end(&mut ada.s);
    assert_eq!(got.kind, 1, "off it: {got:?}");
    pass(&l.w, Duration::from_secs(3));
    let got = asks(&l, 150, &Asked::Undo);
    println!(
        "LINE its move, nobody in it: {} {} {}",
        got.kind, got.reason, got.detail
    );
    assert_eq!((got.kind, got.left.len()), (1, 0), "{got:?}");
    l.between(1_000);
}

/// Whether an undo or a redo says of `thing` that what it went behind has gone on, and what to do.
fn gone_on(got: &Got, thing: Id) -> bool {
    let mut said = got.left.iter();
    said.any(|(id, _, _, why, _)| *id == thing && why == "gone-on")
        && got.detail.contains("; next: ")
}

/// It goes on, one whole lap from here.
fn runs_a_lap(l: &Line) {
    for stop in ["near", "far", "near"] {
        l.at(stop);
    }
}

/// The last of three that go one behind the other is moved off the rails, and they drive on without it: put back while
/// they are away it would stand on the rails by itself, where they come round to it and wait for ever. It stays, and
/// the undo says so; they go on. Asked for at once, while they stand there, it goes with them again or is named.
#[test]
fn i10401_what_is_hauled_is_not_put_back_in_the_way_of_the_others() {
    for away in [true, false] {
        let l = hauled::seeded(&format!("i10401-hauls-{away}"));
        let (_server, _) = l.serve(&[]);
        l.at("near");
        let [_, _, last] = hauled::all(&l);
        let behind = || {
            let own = l.field_of(last, F_CALLS);
            own.as_ref().and_then(Calls::read).and_then(|c| c.behind)
        };
        assert_eq!(behind(), Some(l.bus), "it is hauled");
        let stood = at(&l, last);
        let [x, z] = [stood.x, stood.z].map(|p| p / 1000);
        let (node, to) = (Ref::Node(last), spot(&l, [x, z + 6_000], 90_000));
        let off = to.position;
        l.edit(1, Op::Move { node, at: to });
        if away {
            l.between(3_000);
        }
        let got = asks(&l, 30, &Asked::Undo);
        let (named, now) = (gone_on(&got, last), at(&l, last));
        println!(
            "LINE away {away}: {} {} {}, named {named}",
            got.kind, got.reason, got.detail
        );
        assert_eq!(got.kind, 1, "{got:?}");
        runs_a_lap(&l);
        assert!(named || !away, "away it is named: {got:?}");
        assert_eq!(now, if named { off } else { stood }, "{got:?}");
        assert_eq!(behind() == Some(l.bus), !named, "with them, or named");
    }
}

/// Taken away, and that undone while they are away: it is back where it stood, and the undo says that it goes with them
/// no more, and what to do.
#[test]
fn i10401_what_was_hauled_is_back_and_named_when_its_removal_is_undone() {
    let l = hauled::seeded("i10401-hauls-gone");
    let (_server, _) = l.serve(&[]);
    l.at("near");
    let [_, _, last] = hauled::all(&l);
    let stood = at(&l, last);
    let node = Ref::Node(last);
    l.edit(1, Op::Remove { node });
    l.between(3_000);
    let got = asks(&l, 30, &Asked::Undo);
    println!(
        "LINE its removal undone: {} {} {}",
        got.kind, got.reason, got.detail
    );
    assert_eq!(got.kind, 1, "{got:?}");
    assert!(gone_on(&got, last), "{got:?}");
    assert_eq!(at(&l, last), stood);
    // Done again and undone once more, after the world has seen it stand by itself: it says so again.
    pass(&l.w, Duration::from_secs(1));
    let redone = asks(&l, 60, &Asked::Redo);
    assert_eq!((redone.kind, redone.left.len()), (1, 0), "{redone:?}");
    let got = asks(&l, 90, &Asked::Undo);
    println!("LINE its removal undone again: {}", got.detail);
    assert!(got.kind == 1 && gone_on(&got, last), "{got:?}");
    assert!(got.detail.contains("stops before it"), "{got:?}");
}

/// The last of three is moved by half a metre along their rails, so it goes with them again, and they drive on: the undo
/// leaves it with them, and says that it goes behind the first, not that it was left. They go on.
#[test]
fn i10401_what_was_moved_a_little_goes_with_the_others_again_and_is_said_to() {
    let l = hauled::seeded("i10401-hauls-near");
    let (_server, _) = l.serve(&[]);
    l.at("near");
    let [_, _, last] = hauled::all(&l);
    let behind = || {
        let own = l.field_of(last, F_CALLS);
        own.as_ref().and_then(Calls::read).and_then(|c| c.behind)
    };
    let [x, z] = [at(&l, last).x, at(&l, last).z].map(|p| p / 1000);
    let (node, to) = (Ref::Node(last), spot(&l, [x - 500, z], 90_000));
    l.edit(1, Op::Move { node, at: to });
    l.between(3_000);
    assert_eq!(behind(), Some(l.bus), "it goes with them again");
    let got = asks(&l, 30, &Asked::Undo);
    println!("LINE moved a little, undone: {} {}", got.kind, got.detail);
    let said: Vec<_> = got.left.iter().map(|s| (s.0, s.3.as_str(), s.4)).collect();
    assert_eq!((got.kind, said), (1, vec![(last, "behind", Some(l.bus))]));
    runs_a_lap(&l);
    assert_eq!(behind(), Some(l.bus), "it goes with them still");
}

/// All three are moved along their rails in one edit, and that is undone while they are away: each stands where it stood,
/// none is named, and they run a whole lap together.
#[test]
fn i10401_three_that_were_moved_together_go_on_together_when_it_is_undone() {
    let l = hauled::seeded("i10401-hauls-all");
    let (_server, _) = l.serve(&[]);
    l.at("near");
    let all = hauled::all(&l);
    let stood = all.map(|id| at(&l, id));
    let ops = [0, 1, 2].map(|k| {
        let [x, z] = [stood[k].x, stood[k].z].map(|p| p / 1000);
        let (node, at) = (Ref::Node(all[k]), spot(&l, [x + 4_000, z], 90_000));
        Op::Move { node, at }
    });
    member_bay::edit_from(&l.w, &l.socket, l.author, 1, &ops, true);
    l.between(3_000);
    let got = asks(&l, 30, &Asked::Undo);
    let now = all.map(|id| at(&l, id));
    println!("LINE all three undone: {got:?}, at {now:?}, stood at {stood:?}");
    assert_eq!((got.kind, got.left.len()), (1, 0), "{got:?}");
    let off = |k: usize| {
        (now[k].x - stood[k].x)
            .abs()
            .max((now[k].z - stood[k].z).abs())
    };
    assert!((0..3).all(|k| off(k) < 1_000_000), "{now:?}");
    runs_a_lap(&l);
    for id in &all[1..] {
        let own = l.field_of(*id, F_CALLS).as_ref().and_then(Calls::read);
        assert_eq!(own.and_then(|c| c.behind), Some(l.bus), "with the others");
    }
}

/// The last of three that go one behind the other is moved off the rails and put back behind them, and drives on with
/// them. Both moves are undone, wherever it has come to, and done again: after each it goes with them, stands beside the
/// rails, or is named as one that they have gone on without. Then they go on.
#[test]
fn i10401_a_move_of_what_is_hauled_is_undone_after_it_drove_on() {
    let l = hauled::seeded("i10401-hauls");
    let (_server, _) = l.serve(&[]);
    l.at("near");
    let [_, before, last] = hauled::all(&l);
    let behind = || {
        let own = l.field_of(last, F_CALLS);
        own.as_ref().and_then(Calls::read).and_then(|c| c.behind)
    };
    assert_eq!(behind(), Some(l.bus), "it is hauled");
    let stood = at(&l, last);
    let [x, z] = [stood.x, stood.z].map(|p| p / 1000);
    let apart = x - at(&l, before).x / 1000;
    let (node, aside) = (Ref::Node(last), spot(&l, [x, z + 6_000], 90_000));
    let off = aside.position;
    l.edit(1, Op::Move { node, at: aside });
    let let_go = (0..30).any(|_| {
        pass(&l.w, Duration::from_millis(100));
        behind().is_none()
    });
    assert!(let_go, "it is hauled no more");
    assert_eq!(at(&l, last), off, "it stands beside the rails");
    // Back at that stop without it, the others stand elsewhere there: it is put behind them.
    l.at("near");
    let x = at(&l, before).x / 1000 + apart;
    let node = Ref::Node(last);
    let back = spot(&l, [x, z], 90_000);
    let on = back.position;
    l.edit(30, Op::Move { node, at: back });
    l.between(3_000);
    assert_eq!(behind(), Some(l.bus), "it is hauled again");
    let asked = [
        (60, "put back, undone", Asked::Undo, off),
        (90, "moved off, undone", Asked::Undo, stood),
        (120, "moved off, done again", Asked::Redo, off),
        (150, "put back, done again", Asked::Redo, on),
    ];
    let mut alone = false;
    for (seq, what, asked, to) in asked {
        let got = asks(&l, seq, &asked);
        println!("LINE {what}: {} {} {}", got.kind, got.reason, got.detail);
        let named = gone_on(&got, last);
        assert_eq!(
            (got.kind, got.left.len()),
            (1, usize::from(named)),
            "{what}: {got:?}"
        );
        // On the rails a train that stands before it takes it along again at once.
        let (now, hauled) = (at(&l, last), behind() == Some(l.bus));
        println!("LINE {what}: at {now:?}, put to {to:?}, hauled {hauled}, named {named}");
        let there = now == to || to != off && hauled;
        assert!(if named { now == off } else { there }, "{what}: {now:?}");
        alone = named || to == off;
    }
    runs_a_lap(&l);
    assert_eq!(
        behind() == Some(l.bus),
        !alone,
        "it is hauled at the end, or named"
    );
}
