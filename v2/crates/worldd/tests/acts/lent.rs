//! #12224: what a thing lends whoever takes part comes back to it however they go: by its own leave, by walking off, with
//! their client gone away and as their Soul leaves the world, on a served world (lockstep, 50 ms a tick) with content's
//! band. Its players take the guitars that stand beside it, by an act of the band's own; the stand is empty when all are
//! out, and what comes back is there for the next. `cargo test -p worldd --test acts lent -- --nocapture`.
use super::table_leave::{Game, One, band, band_at, member};
use super::*;

/// Content's band: its players' two places (1 and 2) and its leader's (3).
const BAND: One = One {
    entry: include_str!("../../../../../content/kinds/music/band.json"),
    kind: "eden:band",
    swaps: &[],
    places: &[
        (1, [-150, 0, 750], [-150, 750]),
        (2, [600, 0, 0], [600, 0]),
        (3, [0, 0, -500], [0, -500]),
    ],
};

/// How many guitars stand beside it.
const GUITARS: u64 = 30;

/// `x` and `z` metres off the band.
fn off(x: i64, z: i64) -> Vec3 {
    let b = band_at();
    Vec3::new(b.x + x * 1_000_000, 0, b.z + z * 1_000_000)
}

/// How many stand there, and of each of the three whether it plays and how many it holds.
fn seen(r: &Replica) -> (Option<Value>, [(bool, usize); 3]) {
    let t = r.tree();
    let node = t.handle(band()).and_then(|h| t.node(h)).expect("the band");
    let kind = fullname("eden:band_guitar");
    let of = |k: usize| {
        let held = t.handle(member(k)).and_then(|b| t.children(b));
        let held = held.unwrap_or(&[]).iter().filter_map(|c| t.node(*c));
        let plays = link_of(r, band(), ":player", member(k)).is_some();
        (plays, held.filter(|n| n.kind().as_str() == kind).count())
    };
    let left = node.fields().get(&GUITARS).cloned();
    (left, [of(0), of(1), of(2)])
}

fn does(g: &mut Game, k: usize, verb: &str, ticks: i64) -> Result<Vec<u64>, String> {
    let sent = vec![(k, verb, Some(band()), BTreeMap::new())];
    let a = g.all_said(sent, ticks).remove(0);
    println!("#12224 {k} {verb}: {a:?}");
    a
}

/// The band with its first two players, each with a guitar off the stand, and a third who stands by.
fn both_out() -> Game {
    let mut g = Game::with_one_of_souls(BAND, vec![off(0, 3), off(2, 2), off(4, 4)]);
    for k in [0, 1] {
        does(&mut g, k, "test:join_player", 200).expect("joined");
        does(&mut g, k, "test:take_a_guitar", 200).expect("took one");
    }
    let out = [(true, 1), (true, 1), (false, 0)];
    assert_eq!(seen(&g.now()), (Some(Value::Uint(0)), out), "both are out");
    g
}

/// Of two players with both guitars out one goes, each way there is: its guitar stands there again and is in nobody's hand,
/// the other keeps its own, and the next player takes the one that came back.
#[test]
fn i12224_a_guitar_is_back_however_its_player_goes() {
    for how in ["leaves", "walks off", "is away", "leaves the world"] {
        let mut g = both_out();
        match how {
            "leaves" => {
                does(&mut g, 0, "test:leave_player", 5).expect("a leave is always taken");
            }
            "walks off" => {
                g.rise(&[0]);
                let far = (0, "eden:walk", Some(ground()), point(off(0, 16)));
                let a = g.all(vec![far], 600);
                assert!(a[0].is_ok(), "{how}: {a:?}");
            }
            "is away" => g.away(0, 200),
            _ => {
                let a = g.all(vec![(0, answers::LEAVE, None, BTreeMap::new())], 40);
                assert!(a[0].is_ok(), "{how}: {a:?}");
            }
        }
        let back = [(false, 0), (true, 1), (false, 0)];
        assert_eq!(seen(&g.now()), (Some(Value::Uint(1)), back), "{how}");
        // Whoever leaves still stands in its place until it steps out.
        if how == "leaves" {
            g.rise(&[0]);
        }
        println!("#12224 {how}: back on the stand, the next one joins");
        does(&mut g, 2, "test:join_player", 300).expect("the next joins");
        does(&mut g, 2, "test:take_a_guitar", 200).expect("and takes it");
        let next = [(false, 0), (true, 1), (true, 1)];
        assert_eq!(seen(&g.now()), (Some(Value::Uint(0)), next), "{how}");
        g.world.stop();
    }
}

/// One leaves while another, 9 m off and still in the band, is on its way to take one: it is out at once with its guitar back
/// on the stand, and the other gets its own.
#[test]
fn i12224_a_player_leaves_while_another_is_on_its_way_to_a_guitar() {
    let mut g = Game::with_one_of_souls(BAND, vec![off(0, 3), off(2, 2), off(4, 4)]);
    for k in [0, 1] {
        does(&mut g, k, "test:join_player", 200).expect("joined");
    }
    does(&mut g, 0, "test:take_a_guitar", 200).expect("took one");
    g.rise(&[1]);
    let far = (1, "eden:walk", Some(ground()), point(off(0, 9)));
    let a = g.all(vec![far], 400);
    assert!(a[0].is_ok() && seen(&g.now()).1[1].0, "still in it: {a:?}");
    let walker = g.sent_to(1, "test:take_a_guitar", Some(band()), BTreeMap::new(), 20);
    does(&mut g, 0, "test:leave_player", 5).expect("out at once");
    let on_its_way = [(false, 0), (true, 0), (false, 0)];
    assert!(walker().is_empty(), "the other still walks");
    assert_eq!(seen(&g.now()), (Some(Value::Uint(2)), on_its_way));
    g.all_said(Vec::new(), 400);
    let has_it = [(false, 0), (true, 1), (false, 0)];
    assert_eq!(seen(&g.now()), (Some(Value::Uint(1)), has_it));
    g.world.stop();
}

/// Who holds something already is told so, and so is one who comes when both are out.
#[test]
fn i12224_nobody_takes_a_guitar_with_a_full_hand() {
    let mut g = both_out();
    let no = does(&mut g, 0, "test:take_a_guitar", 200).expect_err("it has one");
    assert!(no.contains("you hold something already"), "{no}");
    assert_eq!(seen(&g.now()).0, Some(Value::Uint(0)));
    g.world.stop();
}
