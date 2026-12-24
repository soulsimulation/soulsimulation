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
fn n26_a_move_of_it_is_undone_after_it_drove_on() {
    let l = seeded("n26-line", &ALL);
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
    assert!(back && said.iter().all(|(_, kind)| *kind == 1), "{said:#?}");
}

/// Taken away and that taken back, it drives on; its removal is done again.
#[test]
fn n26_a_removal_of_it_is_done_again_after_it_drove_on() {
    let l = seeded("n26-line-r", &ALL);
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
fn n26_a_colour_of_it_is_undone_after_it_drove_on() {
    let l = seeded("n26-line-p", &ALL);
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
