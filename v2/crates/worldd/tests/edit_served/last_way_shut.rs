//! #9127: a god's wall across the one flight to a floor where a Soul stands. With the whole-body room check on
//! (`sim::links::WHOLE_BODY`) the flight has no room beside the wall and stays offered only as that floor's last way
//! (`sim::links::last_way`), so the edit is refused for the Soul up there as one that takes the way out of a room is.
//! With the check off nobody sees the wall in the flight, and the edit commits. A floor with nobody on it may be shut
//! off so, but not one with a free place somebody could have taken (#8544). What an edit leaves open with no room is on
//! the world's list of such crossings soon after it, and off it once it is mended, without a restart.

use super::deck::body_on;
use super::*;

/// The middle of the building's stair in the world `text`: along the building, and on the open ground, µm.
fn stair_middle(text: &str, im: &import_eden::Import) -> (i64, Vec3) {
    let facts = json::parse(text).unwrap();
    let things = facts.get("things").unwrap().arr().unwrap();
    let named = |v: &&json::Value| v.get("id").unwrap().str() == Some("building");
    let ways = things.iter().find(named).unwrap().get("stairs").unwrap();
    let stair = &ways.arr().unwrap()[0];
    assert_eq!(stair.get("kind").unwrap().str(), Some("stairs"));
    let x = |v: &json::Value| match v.arr().unwrap()[0] {
        json::Value::Int(n) => i64::try_from(n).unwrap(),
        _ => panic!("a stair's path"),
    };
    let path = stair.get("path").unwrap().arr().unwrap();
    let half = (x(&path[0]) + x(&path[1])) * 500;
    let t = &im.tree;
    let on_ground = sim::ground::scene::xform_to(
        t,
        t.handle(im.nodes["building"]).unwrap(),
        t.handle(im.nodes["ground"]).unwrap(),
    )
    .unwrap();
    (half, on_ground.point(v3(half, 0, 0)).unwrap())
}

/// Waits until the world's list of the crossings with no room (`crossings.kept`) is there, or is not.
async fn listed(w: &Seeded, there: bool) -> Option<String> {
    let path = w.dir.join("crossings.kept");
    for _ in 0..200 {
        if path.exists() == there {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    std::fs::read_to_string(path).ok()
}

#[tokio::test(flavor = "multi_thread")]
async fn i9127_a_wall_across_the_one_flight_to_a_soul_is_refused_until_it_is_down() {
    let text = testworld::generate(1, 0).unwrap().text;
    let im = import_eden::load(&text).unwrap();
    let up = im.nodes["building/floor-1"];
    let (_, mid) = stair_middle(&text, &im);

    let d = scratch("i9127-shut");
    let (x, z) = (-60, 12);
    let w = seed(&d, &text, 1, (x, z));
    let (c, creator) = creator(0xc7);
    static_creator(&w, c);
    let socket = d.join("s");
    let server = serve_with(&w, &socket, None);
    server.line("listening ", 120);
    let mut hand = Hand::new(&socket, &w, w.souls[0]);
    hand.walk_to(up, v3(0, 0, 0));
    let got = socket_end(&mut hand.s);
    assert_eq!(got.kind, 1, "the Soul goes up: {got:?}");
    assert_eq!(body_on(&w, body_of(&w, w.souls[0])).0, up);

    let (url, tokens) = gateway(&socket, &[creator]).await;
    let mut ws = sign_in(&url, &tokens[0]).await;
    let across = || wall(&w, mid.x, mid.z);
    let (got, _) = send(&mut ws, edit_intent(&w, creator, 1, 0, across())).await;
    if !sim::links::WHOLE_BODY {
        assert_eq!(got.kind, 1, "unseen with the check off: {got:?}");
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(listed(&w, false).await, None, "nor listed");
        return;
    }
    let refused = (got.kind, got.reason.as_str());
    assert_eq!(refused, (2, "edit.would-cut-off"), "{got:?}");
    let named = "the edit's place 1 would stand in the only way out for Soul";
    assert!(got.detail.contains(named), "it names the wall: {got:?}");
    assert_eq!(listed(&w, false).await, None, "every crossing has room");
    hand.walk_to(w.ground, v3(x * M, 0, z * M));
    let down = socket_end(&mut hand.s);
    assert_eq!(down.kind, 1, "the Soul comes down: {down:?}");
    let (got, _) = send(&mut ws, edit_intent(&w, creator, 2, got.version, across())).await;
    assert_eq!(got.kind, 1, "nobody is up there now: {got:?}");
    let list = listed(&w, true).await.expect("the list, renewed");
    assert!(list.contains("link-no-room-kept: Stairs"), "{list}");
    let down = Op::Remove {
        node: Ref::Node(got.names[&1]),
    };
    let (got, _) = send(&mut ws, edit_intent(&w, creator, 3, got.version, down)).await;
    assert_eq!(got.kind, 1, "the wall comes down: {got:?}");
    assert_eq!(listed(&w, false).await, None, "nothing is left on it");
}

#[tokio::test(flavor = "multi_thread")]
async fn i9127_a_floor_with_a_free_chair_is_not_shut_off_until_the_chair_is_gone() {
    let (text, chair) = seat_world();
    let im = import_eden::load(&text).unwrap();
    let up = im.nodes["building/floor-1"];
    let (along, mid) = stair_middle(&text, &im);
    let chair = im.tree.node(im.tree.handle(im.nodes[chair]).unwrap());
    let chair = chair.unwrap();

    let d = scratch("i9127-free");
    let entries = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let w = seed_entries(&d, &text, 1, (-60, 12), Some(&entries));
    let (c, creator) = creator(0xc8);
    static_creator(&w, c);
    let socket = d.join("s");
    let server = serve_with(&w, &socket, None);
    server.line("listening ", 120);
    let (url, tokens) = gateway(&socket, &[creator]).await;
    let mut ws = sign_in(&url, &tokens[0]).await;

    // A chair beside the stairwell, 1.7 m off the stair's line, its back to it.
    let set = Op::Place {
        name: 1,
        kind: chair.kind().clone(),
        parent: Ref::Node(up),
        at: Spot {
            slot: None,
            position: v3(along, 0, 1_700_000),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: up,
                height: 0,
            },
        },
        audience: Audience::Everyone,
        fields: chair.fields().clone(),
    };
    let (set, _) = send(&mut ws, edit_intent(&w, creator, 1, 0, set)).await;
    assert_eq!(set.kind, 1, "a chair upstairs: {set:?}");
    let across = || wall(&w, mid.x, mid.z);
    let (got, _) = send(&mut ws, edit_intent(&w, creator, 2, set.version, across())).await;
    if !sim::links::WHOLE_BODY {
        assert_eq!(got.kind, 1, "unseen with the check off: {got:?}");
        return;
    }
    let refused = (got.kind, got.reason.as_str());
    assert_eq!(refused, (2, "edit.free-place-blocked"), "{got:?}");
    let gone = Op::Remove {
        node: Ref::Node(set.names[&1]),
    };
    let both = edit_batch_intent(&w, creator, 3, set.version, vec![gone, across()]);
    let (got, _) = send(&mut ws, both).await;
    assert_eq!(got.kind, 1, "no place is left up there: {got:?}");
}
