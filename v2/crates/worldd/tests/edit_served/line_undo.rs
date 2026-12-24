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

/// All three are moved on along their rails in one edit, well clear of where they stand, and that is undone once they have
/// been at the other end: each stands where it stood, none is named, and they run a whole lap together.
#[test]
fn i10401_three_that_were_moved_together_go_on_together_when_it_is_undone() {
    let l = hauled::seeded("i10401-hauls-all");
    let (_server, _) = l.serve(&[]);
    l.at("near");
    let all = hauled::all(&l);
    let stood = all.map(|id| at(&l, id));
    let ops = [0, 1, 2].map(|k| {
        let [x, z] = [stood[k].x, stood[k].z].map(|p| p / 1000);
        let (node, at) = (Ref::Node(all[k]), spot(&l, [x + 51_000, z], 90_000));
        Op::Move { node, at }
    });
    member_bay::edit_from(&l.w, &l.socket, l.author, 1, &ops, true);
    l.at("far");
    l.between(1_000);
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

/// A line is never in its own way. At a stop, with somebody standing by, one of those it hauls is put half a metre back and
/// all three together a metre on; the first is undone as they stand there, the second as they drive. They go on, all three.
#[test]
fn i4932_a_line_is_never_in_its_own_way() {
    let l = hauled::seeded("line-own-way");
    let (_server, _) = l.serve(&[]);
    l.until("it is laid", |c| !c.calls.is_empty());
    let mut ada = Hand::new(&l.socket, &l.w, l.w.souls[0]);
    goes(&l, &mut ada, [-45_000, -103_000]);
    l.at("near");
    let all = hauled::all(&l);
    let by = |id: Id, x: i64| {
        let p = at(&l, id);
        let to = spot(&l, [p.x / 1000 + x, p.z / 1000], 90_000);
        let node = Ref::Node(id);
        Op::Move { node, at: to }
    };
    let stands = || l.until("it stands", |c| c.at.is_some()).at;
    let mut said = Vec::new();
    let mut heard = |what: &str, got: Got| {
        let now = all.map(|id| at(&l, id).x / 1000);
        println!("OWN {what}: {} {} {now:?}", got.kind, got.reason);
        said.push((what.to_owned(), got.kind, got.reason));
    };
    let put =
        |seq: u64, ops: &[Op]| member_bay::try_edit_from(&l.w, &l.socket, l.author, seq, ops, true);
    heard("one half a metre back", put(1, &[by(all[2], -500)]));
    stands();
    heard("that undone", asks(&l, 30, &Asked::Undo));
    l.at("near");
    heard("all a metre on", put(60, &all.map(|id| by(id, 1_000))));
    l.between(3_000);
    heard("that undone as they drive", asks(&l, 90, &Asked::Undo));
    assert!(said.iter().all(|(_, kind, _)| *kind == 1), "{said:#?}");
    runs_a_lap(&l);
    let own = l.field_of(all[2], F_CALLS);
    let behind = own.as_ref().and_then(Calls::read).and_then(|c| c.behind);
    assert_eq!(behind, Some(l.bus), "all three");
}

/// One of another line, which stands at a stop of its own, is refused before a line that goes, as anything else is.
#[test]
fn i4932_another_line_is_in_its_way() {
    let edges = [-30_000, 30_000, -250_000, -190_000];
    let more = [
        ("other_way", road("other_way", &way(edges))),
        ("other", thing("other", [9_000, edges[3]], 90_000)),
        ("other_1", stop("other_1", [edges[1] + ASIDE, -215_000], 0)),
        (
            "other_2",
            stop("other_2", [edges[0] - ASIDE, -215_000], 180_000),
        ),
    ];
    let l = seeded_with("line-other", &ALL, &more);
    let (_server, _) = l.serve(&[]);
    let other = l.ids["other"];
    let calls = || {
        let own = l.field_of(other, F_CALLS);
        own.as_ref().and_then(Calls::read).unwrap_or_default()
    };
    // Along a straight side of its way, 3 m between the two; the other one stands at a stop of its own meanwhile.
    let before = || {
        let said = l.says();
        if said.at.is_some() || said.next.is_none() || calls().at.is_none() {
            return None;
        }
        let (here, v) = l.table().at(l.now()).ok()?;
        let ahead = |v: i64| v.signum() * (2 * HALF[1] / 1_000 + 3_000);
        let to = [here.x / 1_000 + ahead(v.x), here.z / 1_000 + ahead(v.z)];
        let round = [38_000, 18_000];
        let straight = |k: usize| (to[k] - BOX[k]).abs() < round[k];
        match (v.x.abs() > 2 * M, v.z.abs() > 2 * M) {
            (true, false) if v.z.abs() < M / 100 && straight(0) => Some((to, 90_000)),
            (false, true) if v.x.abs() < M / 100 && straight(1) => Some((to, 0)),
            _ => None,
        }
    };
    let from = l.now();
    let (to, yaw) = loop {
        if let Some(found) = before() {
            break found;
        }
        assert!(l.now() - from < 250 * M, "SETUP: one goes, one stands");
        pass(&l.w, Duration::from_millis(100));
    };
    let to = spot(&l, to, yaw);
    let node = Ref::Node(other);
    let ops = [Op::Move { node, at: to }];
    let got = member_bay::try_edit_from(&l.w, &l.socket, l.author, 1, &ops, true);
    println!("OWN another: {} {} {}", got.kind, got.reason, got.detail);
    assert_eq!((got.kind, got.reason.as_str()), (2, "ground-in-use"));
}
