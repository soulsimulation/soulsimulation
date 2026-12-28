//! #11315: an act of walks, waits and moves that changes nothing in its thing holds only where on it it is done, on a
//! served world (lockstep, 50 ms a tick). Content's swings (a push) and its volleyball net (a game on each side), read
//! as written: others sit down there and use the thing meanwhile, nobody goes to the same place of it, and an act that
//! changes the thing holds it as before. `cargo test -p worldd --test acts other_side -- --nocapture`.
use super::table_leave::{Game, One, band, band_at, member};
use super::*;

const SWINGS: One = One {
    entry: include_str!("../../../../../content/kinds/play/swings.json"),
    kind: "eden:swings",
    swaps: &[],
    places: &[
        (1, [-700, 580, -60], [-700, 700]),
        (2, [700, 580, -60], [700, 700]),
    ],
};

const NET: One = One {
    entry: include_str!("../../../../../content/kinds/play/volleyball_net.json"),
    kind: "eden:volleyball_net",
    swaps: &[],
    places: &[],
};

/// The net with a state and five forms more: `warm_up` is a move beside it that needs it up, `lower` takes it down on
/// its posts, `paint` sets a field nobody's act needs, `write_on` does so after 5 s, `take_away` removes the net.
const STATED: One = One {
    swaps: &[(
        "\"forms\": {",
        r#""state": {
    "up": { "n": 28, "type": "bool", "default": true, "audience": { "rule": "everyone" } },
    "painted": { "n": 29, "type": "bool", "default": false, "audience": { "rule": "everyone" } }
  },
  "forms": {
    "warm_up": { "who": "anyone", "starts": "act", "needs": [{ "need": "state", "field": "up", "is": true }],
      "steps": [{ "step": "move", "move": "jump" }, { "step": "wait", "us": 5000000 }], "effects": [] },
    "lower": { "who": "anyone", "starts": "act", "needs": [], "steps": [],
      "effects": [{ "change": "set", "field": "up", "to": false, "event": "lowered" }] },
    "paint": { "who": "anyone", "starts": "act", "needs": [], "steps": [],
      "effects": [{ "change": "set", "field": "painted", "to": true, "event": "painted" }] },
    "write_on": { "who": "anyone", "starts": "act", "needs": [], "steps": [{ "step": "wait", "us": 5000000 }],
      "effects": [{ "change": "set", "field": "painted", "to": false, "event": "written" }] },
    "take_away": { "who": "anyone", "starts": "act", "needs": [], "steps": [],
      "effects": [{ "change": "remove", "what": "this", "event": "taken_away" }] },"#,
    )],
    ..NET
};

/// `x` and `z` metres off the thing.
fn off(x: i64, z: i64) -> Vec3 {
    let b = band_at();
    Vec3::new(b.x + x * 1_000_000, 0, b.z + z * 1_000_000)
}

type Answer = Vec<Result<(), String>>;

/// `k`'s act `verb` at the thing, sent now, the world then run `ticks` on.
fn asks(g: &mut Game, k: usize, verb: &str, ticks: i64) -> impl Fn() -> Answer + use<> {
    g.sent_to(k, verb, Some(band()), BTreeMap::new(), ticks)
}

/// `k`'s push of the swing in `slot`.
fn pushes(g: &mut Game, k: usize, slot: u64, ticks: i64) -> impl Fn() -> Answer + use<> {
    let swing = Value::Array(vec![Value::Bytes(b"swing".to_vec()), Value::Uint(slot)]);
    let args = BTreeMap::from([(1, Value::Array(vec![swing]))]);
    g.sent_to(k, "test:push", Some(band()), args, ticks)
}

/// The act is refused at once: `thing-reserved`, with who holds the thing and what to do next.
fn waits_for(what: &str, answer: Answer, holder: usize) {
    println!("#11315 {what}: {answer:?}");
    assert_eq!(answer.len(), 1, "{what}: answered at once");
    let why = answer[0].clone().expect_err(what);
    assert!(why.starts_with("thing-reserved: "), "{what}: {why}");
    let by = replica::world_model::show(member(holder));
    assert!(why.contains(&by), "{what}: held by {by}: {why}");
    assert!(why.contains("; next: "), "{what}: {why}");
}

/// The links of the acts under way at the thing, by who acts: `souls:reserves` of one that takes a place of it or all of
/// it, `souls:moves-at` of one that only moves there (#11327), which a client looking for a free place doesn't count.
fn links(g: &Game) -> BTreeMap<Id, String> {
    let r = g.now();
    let t = r.tree();
    let links = t.links_at(band()).iter();
    links
        .map(|e| (e.other, t.ty(e).as_str().to_owned()))
        .filter(|(_, ty)| sim::forms::uses(ty))
        .collect()
}

/// How many acts hold something of the thing.
fn held(g: &Game) -> usize {
    links(g).len()
}

fn place_of(r: &Replica, k: usize) -> Option<u64> {
    match parent(r, member(k)) {
        (Some(p), slot) if p == band() => slot,
        _ => None,
    }
}

/// While one pushes a friend on the first swing, another sits down on the second and one more pushes that; only a second
/// push of the first swing waits.
#[test]
fn i11315_the_other_swing_is_free_while_a_friend_is_pushed() {
    let mut g = Game::with_one(SWINGS, vec![off(-1, 3), off(-1, 9), off(1, 6), off(-3, 6)]);
    let friend = asks(&mut g, 0, "test:swing", 200);
    let told = friend();
    assert!(told.iter().all(Result::is_ok), "it swings: {told:?}");
    assert_eq!(place_of(&g.now(), 0), Some(1), "a friend on the first");

    let push = pushes(&mut g, 1, 1, 5);
    assert_eq!(push(), vec![], "on the way");
    let same = pushes(&mut g, 3, 1, 1);
    waits_for("a second push of the same swing", same(), 1);
    let sits = asks(&mut g, 2, "test:swing", 1);
    assert_eq!((push(), sits()), (vec![], vec![]), "both go on");
    let at = |k: usize| links(&g).remove(&member(k));
    assert_eq!(at(1).as_deref(), Some("souls:moves-at"), "takes no place");
    assert_eq!(at(2).as_deref(), Some("souls:reserves"), "takes the other");
    g.all(Vec::new(), 300);
    assert_eq!(push(), vec![Ok(())], "the push");
    assert_eq!(place_of(&g.now(), 2), Some(2), "and the other swing taken");

    let (first, second) = (pushes(&mut g, 1, 1, 1), pushes(&mut g, 3, 2, 1));
    assert_eq!((first(), second()), (vec![], vec![]), "each to its own");
    g.all(Vec::new(), 300);
    assert_eq!((first(), second()), (vec![Ok(())], vec![Ok(())]));
    g.all(Vec::new(), 300);
    assert_eq!(held(&g), 0, "nothing is held once all have swung");
    g.world.stop();
}

/// Both sides of the net are played at once, each by one; a second player on one side waits for the first. A restart in
/// the middle leaves nothing held.
#[test]
fn i11315_both_sides_of_a_net_are_played_at_once_and_a_restart_holds_nothing() {
    let starts = vec![off(0, -5), off(0, 5), off(2, -5), off(2, 5)];
    let mut g = Game::with_one(NET, starts);
    let near = asks(&mut g, 0, "test:play", 1);
    let far = asks(&mut g, 1, "test:play_far_side", 100);
    assert_eq!((near(), far()), (vec![], vec![]), "both play");
    assert_eq!(held(&g), 2);
    let third = asks(&mut g, 2, "test:play", 1);
    waits_for("a second player on the near side", third(), 0);
    let fourth = asks(&mut g, 3, "test:play_far_side", 1);
    waits_for("a second player on the far side", fourth(), 1);

    let mut g = g.reopen();
    let again = asks(&mut g, 2, "test:play", 1);
    assert_eq!(again(), vec![], "the near side is free after a restart");
    assert_eq!(held(&g), 1, "nothing of the acts before it is held");
    let far = asks(&mut g, 3, "test:play_far_side", 600);
    assert_eq!((again(), far()), (vec![Ok(())], vec![Ok(())]));
    assert_eq!(held(&g), 0, "nor of these once they are done");
    g.world.stop();
}

/// An act that changes something goes ahead beside one that only moves there, but when it takes the thing away or changes
/// what that act needs of it; and an act that changes something holds the whole thing, as before, against one that only
/// moves there.
#[test]
fn i11315_what_an_act_there_needs_stays_as_it_is_until_it_ends() {
    let mut g = Game::with_one(STATED, vec![off(0, -5), off(2, -5)]);
    let warm = asks(&mut g, 0, "test:warm_up", 10);
    assert_eq!(warm(), vec![], "in its move");
    waits_for("the net lowered", asks(&mut g, 1, "test:lower", 1)(), 0);
    waits_for("the net gone", asks(&mut g, 1, "test:take_away", 1)(), 0);
    let paint = asks(&mut g, 1, "test:paint", 2);
    assert_eq!(paint(), vec![Ok(())], "nobody's act needs the paint");
    assert_eq!(warm(), vec![], "still in it");
    g.all(Vec::new(), 150);
    assert_eq!(warm(), vec![Ok(())]);

    let writes = asks(&mut g, 1, "test:write_on", 5);
    waits_for(
        "a move beside a change",
        asks(&mut g, 0, "test:warm_up", 1)(),
        1,
    );
    g.all(Vec::new(), 150);
    assert_eq!(writes(), vec![Ok(())]);
    let lowered = asks(&mut g, 1, "test:lower", 2);
    assert_eq!(lowered(), vec![Ok(())], "with nobody there");
    g.world.stop();
}
