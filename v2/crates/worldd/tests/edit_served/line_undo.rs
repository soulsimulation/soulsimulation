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

/// Somebody rides it: the undo of its move is refused for as long as they do, in words that say what to do, and goes
/// through once they got off. Nothing older is shut for longer.
#[test]
fn i10401_a_move_of_it_is_not_undone_under_a_rider() {
    let l = seeded("i10401-line-in", &ALL);
    let (_server, _) = l.serve(&[]);
    let mut ada = Hand::new(&l.socket, &l.w, l.w.souls[0]);
    let a = goes(&l, &mut ada, [EDGES[1] + 6_000, -98_000]);
    let to = spot(&l, [EDGES[1], -82_000], 180_000);
    let node = Ref::Node(l.bus);
    l.edit(1, Op::Move { node, at: to });
    l.at("stop_1");
    boards(&l, &mut ada, a);
    for (seq, when) in [(30, "as it stands"), (60, "on its way")] {
        let got = asks(&l, seq, &Asked::Undo);
        println!("LINE its move under a rider, {when}: {} {} {}", got.kind, got.reason, got.detail);
        assert_eq!((got.kind, got.reason.as_str()), (2, "edit.in-use"), "{got:?}");
        assert!(got.detail.contains("; next: "), "{got:?}");
        l.between(1_000);
    }
    l.at("stop_2");
    let got = alone(&mut ada, "eden:rise");
    assert_eq!(got.kind, 1, "off it: {got:?}");
    pass(&l.w, Duration::from_secs(3));
    let got = asks(&l, 90, &Asked::Undo);
    println!("LINE its move, nobody in it: {} {} {}", got.kind, got.reason, got.detail);
    assert_eq!((got.kind, got.left.len()), (1, 0), "{got:?}");
    l.until("it goes on", |c| c.at.is_none() && c.next.is_some());
}

/// A line of three, one behind the other: moved on a little in one edit and off on its way, each is put back where it
/// stood, and they go on together.
#[test]
fn i10401_a_move_of_a_whole_line_is_undone_after_it_drove_on() {
    let l = hauled::seeded("i10401-hauls");
    let (_server, _) = l.serve(&[]);
    let paints = |node: Id| {
        let part = Value::Text(Name::new(replica::tint::WHOLE).unwrap());
        let to = Value::Array(vec![Value::Array(vec![part, Value::Uint(0xff_0000)])]);
        let (node, field) = (Ref::Node(node), replica::tint::F_TINT);
        Op::Set { node, field, to }
    };
    l.edit(1, paints(l.ids["far"]));
    l.at("near");
    let all = hauled::all(&l);
    let stood = all.map(|id| at(&l, id));
    let on = |id: Id| {
        let (parent, slot, p) = where_is(&l.w, id);
        assert_eq!((parent, slot), (Some(l.w.ground), None));
        let at = spot(&l, [p.x / 1000 + 1_500, p.z / 1000], 90_000);
        Op::Move { node: Ref::Node(id), at }
    };
    let ops = all.map(on);
    member_bay::edit_from(&l.w, &l.socket, l.author, 30, &ops, true);
    l.between(3_000);
    let got = asks(&l, 60, &Asked::Undo);
    println!("LINE the move of all three undone: {} {} {}", got.kind, got.reason, got.detail);
    assert_eq!((got.kind, got.left.len()), (1, 0), "{got:?}");
    println!("LINE they stand at {:?}, stood at {stood:?}", all.map(|id| at(&l, id)));
    l.between(3_000);
    let behind = |id: &Id| {
        let own = l.field_of(*id, F_CALLS);
        own.as_ref().and_then(Calls::read).expect("its line's calls").behind
    };
    assert_eq!([behind(&all[1]), behind(&all[2])], [Some(l.bus); 2]);
    let got = asks(&l, 90, &Asked::Undo);
    assert_eq!((got.kind, got.left.len()), (1, 0), "and the colour before it: {got:?}");
    for (seq, what) in [(120, "the colour"), (150, "the move")] {
        let got = asks(&l, seq, &Asked::Redo);
        assert_eq!((got.kind, got.left.len()), (1, 0), "{what} done again: {got:?}");
    }
}
