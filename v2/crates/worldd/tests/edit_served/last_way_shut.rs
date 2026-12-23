//! #9127: a god's wall across the one flight to a floor where a Soul stands. With the whole-body room check on
//! (`sim::links::WHOLE_BODY`) the flight has no room beside the wall and stays offered only as that floor's last way
//! (`sim::links::last_way`), so the edit is refused for the Soul up there as one that takes the way out of a room is.
//! With the check off nobody sees the wall in the flight, and the edit commits.

use super::deck::body_on;
use super::*;

#[tokio::test(flavor = "multi_thread")]
async fn i9127_a_wall_across_the_one_flight_to_a_soul_is_refused_until_it_is_down() {
    let text = testworld::generate(1, 0).unwrap().text;
    let im = import_eden::load(&text).unwrap();
    let (building, up) = (im.nodes["building"], im.nodes["building/floor-1"]);
    // The middle of the building's stair, on the open ground.
    let facts = json::parse(&text).unwrap();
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
        t.handle(building).unwrap(),
        t.handle(im.nodes["ground"]).unwrap(),
    )
    .unwrap();
    let mid = on_ground.point(v3(half, 0, 0)).unwrap();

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
        return;
    }
    let refused = (got.kind, got.reason.as_str());
    assert_eq!(refused, (2, "edit.would-cut-off"), "{got:?}");
    hand.walk_to(w.ground, v3(x * M, 0, z * M));
    let down = socket_end(&mut hand.s);
    assert_eq!(down.kind, 1, "the Soul comes down: {down:?}");
    let (got, _) = send(&mut ws, edit_intent(&w, creator, 2, got.version, across())).await;
    assert_eq!(got.kind, 1, "nobody is up there now: {got:?}");
}
