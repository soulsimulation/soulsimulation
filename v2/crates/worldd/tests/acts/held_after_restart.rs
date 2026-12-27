//! 11331: no act outlives a restart, so none holds a thing after one, on a served world (lockstep, 50 ms a tick) that saves
//! itself: started again from a checkpoint, it reads only the log after it, and never the start of an act begun before.
//! `cargo test -p worldd --test acts held_after_restart -- --nocapture`.
use super::table_leave::{Game, One, band, band_at};
use super::*;

/// Content's volleyball net with an act more, which changes it after 55 s.
const NET: One = One {
    entry: include_str!("../../../../../content/kinds/play/volleyball_net.json"),
    kind: "eden:volleyball_net",
    swaps: &[(
        "\"forms\": {",
        r#""state": { "painted": { "n": 29, "type": "bool", "default": false, "audience": { "rule": "everyone" } } },
  "forms": {
    "paint": { "who": "anyone", "starts": "act", "needs": [], "steps": [{ "step": "wait", "us": 55000000 }],
      "effects": [{ "change": "set", "field": "painted", "to": true, "event": "painted" }] },"#,
    )],
    places: &[],
};

/// `x` and `z` metres off the net.
fn off(x: i64, z: i64) -> Vec3 {
    let b = band_at();
    Vec3::new(b.x + x * 1_000_000, 0, b.z + z * 1_000_000)
}

/// How many acts hold the net, by the links in the log.
fn held(g: &Game) -> usize {
    let r = g.now();
    let t = r.tree();
    let links = t.links_at(band());
    (links.iter())
        .filter(|e| t.ty(e).as_str() == "souls:reserves")
        .count()
}

/// Somebody paints the net while another walks about, until the world has saved itself since the painting began. Started
/// again from there, nothing holds the net: before, the painter's link stood for as long as the world did.
#[test]
fn i11331_a_start_from_a_checkpoint_holds_nothing_of_an_act_begun_before_it() {
    let dir = std::env::temp_dir().join(format!("i11331-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut g = Game::with_one_saved(NET, vec![off(0, -5), off(0, 9)], dir.clone());
    let paints = g.sent_to(0, "test:paint", Some(band()), BTreeMap::new(), 20);
    assert_eq!((paints(), held(&g)), (vec![], 1), "at it");
    let begun = g.saved().1;
    let mut to = [off(0, 20), off(0, 9)].into_iter().cycle();
    while g.saved().0 < begun {
        assert_eq!(paints(), vec![], "still at it, and no checkpoint yet");
        let there = point(to.next().unwrap());
        let _ = g.sent_to(1, "test:walk", Some(ground()), there, 20);
    }
    assert_eq!((paints(), held(&g)), (vec![], 1), "still at it");
    println!("#11331 begun by record {begun}, saved at {:?}", g.saved());

    let mut g = g.reopen();
    g.all(Vec::new(), 5);
    assert_eq!(held(&g), 0, "nothing holds the net");
    let next = g.sent_to(1, "test:paint", Some(band()), BTreeMap::new(), 5);
    assert_eq!((next(), held(&g)), (vec![], 1), "the next one may");
    let mut g = g.reopen();
    g.all(Vec::new(), 5);
    assert_eq!(held(&g), 0, "nor after a second start");
    g.world.stop();
    std::fs::remove_dir_all(&dir).unwrap();
}
