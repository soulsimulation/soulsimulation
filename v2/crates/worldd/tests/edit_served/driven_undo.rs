//! A creator changes something, then moves what a Soul drives away afterwards. What the creator did before to something
//! else is taken back all the same.
use super::*;

fn undone(tag: &str, paint: bool) {
    let y = seeded(tag);
    let server = y.serve();
    let mut ada = Hand::new(&y.socket, &y.w, y.w.souls[0]);
    let stood = where_is(&y.w, y.box_).2;
    let got = y.put(1, "the box, before", [45_000, -80_000]);
    assert_eq!(got.kind, 1, "{got:?}");
    let node = Ref::Node(y.bicycle);
    let op = if paint {
        let part = Value::Text(Name::new(replica::tint::WHOLE).unwrap());
        Op::Set {
            node,
            field: replica::tint::F_TINT,
            to: Value::Array(vec![Value::Array(vec![part, Value::Uint(0xff_0000)])]),
        }
    } else {
        let at = Spot {
            slot: None,
            position: v3(START[0] * 1_000, 0, (START[1] - 2_000) * 1_000),
            orientation: Quat::from_yaw_mdeg(180_000).unwrap(),
            support: Support::Surface {
                surface: y.w.ground,
                height: 0,
            },
        };
        Op::Move { node, at }
    };
    let got = member_bay::try_edit_from(&y.w, &y.socket, y.author, 30, &[op], true);
    assert_eq!(got.kind, 1, "{got:?}");
    rides_to(&y, &mut ada, [20_000, -10_000]);
    pass(&y.w, Duration::from_secs(2));
    y.until(&server, None);
    let got = ada.act("eden:stand", body_of(&y.w, ada.soul), BTreeMap::new());
    assert_eq!(got.kind, 1, "off it: {got:?}");
    pass(&y.w, Duration::from_secs(2));
    // Moved, it stays where they left it, and the answer names it; painted, the paint goes and nothing else does.
    let said = [60, 90].map(|seq| member_bay::undo_from(&y.w, &y.socket, y.author, seq));
    let left = |got: &Got| -> Vec<(Id, String)> {
        let left = got.left.iter();
        left.map(|(node, fact, ..)| (*node, fact.clone())).collect()
    };
    let place = (!paint).then(|| (y.bicycle, "place".to_owned()));
    assert_eq!(left(&said[0]), Vec::from_iter(place), "{said:#?}");
    let free = where_is(&y.w, y.box_).2 == stood;
    println!("DRIVEN paint {paint}: the older edit is taken back: {free}; {said:#?}");
    assert!(free && said[1].left.is_empty(), "{said:#?}");
}

#[test]
fn i10401_moved_and_driven_since() {
    undone("i10401-driven", false);
}

#[test]
fn i10401_painted_and_driven_since() {
    undone("i10401-driven-p", true);
}
