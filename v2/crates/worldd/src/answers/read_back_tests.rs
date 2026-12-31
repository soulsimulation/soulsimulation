use super::*;
use replica::ids::Scope;
use replica::pose::{Frame, Quat, Support};

/// FOR-FABLE 8: a restart reads no body row on a link. A body's row on the ground, then its rows up a stair (one
/// well formed, one not), stand it where the ground row has it.
#[test]
fn a_restart_stands_a_body_where_its_last_row_off_a_link_has_it() {
    let id = |n| Id::new(Scope([7; 16]), n).unwrap();
    let (body, link, ground) = (id(1), id(2), id(3));
    let foot = Pose {
        frame: Frame {
            node: ground,
            slot: None,
        },
        position: Vec3::new(1_000_000, 0, 2_000_000),
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: ground,
            height: 0,
        },
    };
    let up = Pose {
        position: Vec3::new(1_500_000, 400_000, 2_000_000),
        ..foot
    };
    let bad = Value::Array(vec![
        body.to_value(),
        up.to_value(),
        Value::Array(vec![Value::Uint(1)]),
    ]);
    let rows = vec![
        bodies::row(body, &foot, None),
        bodies::row_on(body, &up, (link, 250_000)),
        bad,
    ];
    assert_eq!(bodies::read_link(&rows[1]), Some((link, 250_000)));
    let v = Value::Map(BTreeMap::from([
        (1, {
            let mut h = vec![replica::ids::SHA2_256, 32];
            h.extend([0; 32]);
            Value::Bytes(h)
        }),
        (2, Value::Array(Vec::new())),
        (BODIES, Value::Array(rows)),
        (TICK, Value::Uint(9)),
    ]));
    let bytes = replica::encode::encode(&v).unwrap();
    let part = Part::read(&bytes).unwrap();
    // #9986: a log that holds the world's import alone has no tick yet.
    let Value::Map(mut fields) = v else {
        panic!("a map")
    };
    fields.remove(&TICK);
    let import = replica::encode::encode(&Value::Map(fields)).unwrap();
    assert!(!ticked(std::slice::from_ref(&import)));
    assert!(ticked(&[import, bytes]));
    let (mut placed, mut last) = (Placed::new(), None);
    read_back(&part, &mut placed, &mut HeldFrom::new(), &mut last);
    assert_eq!(
        placed.get(&body),
        Some(&(foot, None)),
        "stood at its row off the link"
    );
    assert_eq!(last, Some(9));
}
