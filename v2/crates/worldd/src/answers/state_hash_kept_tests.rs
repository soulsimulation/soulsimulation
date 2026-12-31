use super::*;

fn pose(ground: Id, x: i64) -> Pose {
    Pose {
        frame: Frame {
            node: ground,
            slot: None,
        },
        position: Vec3::new(x, 0, -x),
        orientation: Quat::IDENTITY,
        support: Support::Surface {
            surface: ground,
            height: 0,
        },
    }
}

/// The kept rows give the same state hash as the whole encoding, tick after tick, as bodies move, arrive and
/// leave, with one audience or two.
#[test]
fn kept_rows_hash_as_the_whole() {
    let id = |n| Id::new(Scope([0x5b; 16]), n).unwrap();
    let ground = id(1);
    let mut kept = PoseRows::new();
    let mut bodies: Vec<(Id, Pose)> = (10..30).map(|n| (id(n), pose(ground, n as i64))).collect();
    let tree = [
        (Audience::Everyone, Hash::of(Purpose::Fixture, b"a")),
        (Audience::Of(id(2)), Hash::of(Purpose::Fixture, b"b")),
    ];
    for tick in 0..8i64 {
        match tick {
            2 => bodies[3].1 = pose(ground, 900),
            3 => bodies.push((id(40), pose(ground, 40))),
            4 => {
                bodies.remove(0);
                bodies.remove(5);
            }
            5 => bodies.iter_mut().for_each(|b| b.1.position.x += 1),
            6 => bodies.clear(),
            7 => bodies.push((id(11), pose(ground, 11))),
            _ => {}
        }
        let t = if tick % 2 == 0 { &tree[..1] } else { &tree[..] };
        assert_eq!(
            state_hash_kept(t, &bodies, &mut kept),
            state_hash(t, &bodies),
            "tick {tick}"
        );
        assert!(kept.len() <= bodies.len().max(20) + 1);
    }
}
