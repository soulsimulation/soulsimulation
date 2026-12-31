use super::*;
use replica::encode::encode;
use replica::ids::Scope;

/// #3213: the input log's bytes written straight are T0's encoding of its record, for every shape of input.
#[test]
fn bytes_are_the_records_encoding() {
    let body = Id::new(Scope([0x9b; 16]), 70_000).expect("an id");
    let name = |n: &str| Name::new(n).expect("a name");
    let mut inputs = vec![Input::neutral(Quat::IDENTITY)];
    for (v, stance) in [
        (Vec3::new(1_400_000, 0, -23), Stance::Sit),
        (Vec3::new(-1, 24, -70_000_000_000), Stance::Lie),
        (Vec3::new(255, -256, 65_536), Stance::Stand),
    ] {
        let mut i = Input::neutral(Quat::IDENTITY);
        (i.velocity, i.stance) = (v, stance);
        inputs.push(i);
    }
    let mut held = Input::neutral(Quat::IDENTITY);
    held.moves
        .insert(name("souls:hand-left"), name("souls:wave"));
    held.moves
        .insert(name("souls:hand-right"), name("souls:hold"));
    inputs.push(held);
    for gaze in [
        Gaze::Point(Vec3::new(3_000_000, 1_600_000, 0)),
        Gaze::Node(body),
    ] {
        let mut i = Input::neutral(Quat::IDENTITY);
        i.gaze = gaze;
        inputs.push(i);
    }
    for at in [0, 23, 50_000, -7, 1 << 40] {
        for i in &inputs {
            let want = encode(&i.record(at, body)).expect("encodes");
            assert_eq!(i.bytes(at, body), want, "{i:?} at {at}");
        }
    }
}
