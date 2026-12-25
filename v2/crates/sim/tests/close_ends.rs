//! Two links whose ends lie close together (a deck of short level pieces, each a step above the last: a body crosses
//! every seam by the seam's own step link, and on a piece about as long as a body is wide the ends of the steps on its
//! two sides lie nearer each other than two bodies' room). Two who walk over such a deck toward each other are carried
//! over two different links to one place: the second waits until the first has landed (`Controller::landing_met`), and
//! whoever stands where the other lands steps aside along the edge, for straight back the ground ends
//! (`skills::route`, `KEEP`). Before, the second hung over the first for the 2 s a landing waits, 8 to 128 mm off.
//! `cargo test -p sim --test close_ends -- --nocapture` prints each meeting.

mod common;

use common::{humanoid, id, route, town_of};
use replica::host::Progress;
use replica::ids::Id;
use replica::kinds::sizes::{Build, Size};
use replica::pose::{Frame, Quat, Vec3};
use sim::host::Runner;
use sim::walk::World;
use sim::walk::town::Town;

const SPEED: i64 = 1_400_000; // µm a second
const TICK: i64 = 50_000; // µs
const M: i64 = 1_000_000;
/// Two walkers' middles nearer than this are too near, µm (the crowd check's bar 5).
const TOO_NEAR: i64 = 300_000;

/// How many pieces the deck has: up a step at each of the first, level in the middle, down again.
const PIECES: i64 = 5;

/// A deck on the open ground from x = 0, 3.2 m wide about z = 0: [`PIECES`] pieces `piece` mm long, 120, 240, 360, 240
/// and 120 mm high.
fn deck(piece: i64) -> String {
    let pieces: Vec<String> = (0..PIECES)
        .map(|k| {
            let (a, b, y) = (k * piece, (k + 1) * piece, 120 * (1 + k.min(PIECES - 1 - k)));
            format!(
                r#"{{"level": 0, "y": {y}, "polygon": [[{a}, 1600], [{b}, 1600], [{b}, -1600], [{a}, -1600]], "tag": "deck", "abs": true}}"#
            )
        })
        .collect();
    let long = PIECES * piece;
    r#"{
  "format": "souls/import-eden/1",
  "kinds": [{"ref": "core-deck@1", "hash": "aa", "name": "core:deck", "form": "path", "layer": "surface", "door": false, "mesh": false, "slots": 0}],
  "things": [
    {"id": "e_deck", "def": "core-deck@1", "ref": "core-deck@1", "parent": null, "pose": [0, 0, 0, 0],
     "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "test-deck", "worldShape": true,
     "shape": {"path": [[0, 0], [LONG, 0]], "width": 3200}, "floors": [PIECES]}
  ],
  "doors": [],
  "places": [],
  "ground": {"tileM": 2, "tiles": [{"tx": 0, "tz": 0, "heights": "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA", "classes": "AAECAw=="}]},
  "bake": {"things": 1, "doors": 0, "rooms": 0, "floors": 1, "floor surfaces": 5, "solids": 0, "slots": 0, "windows": 0, "doorways": 0},
  "byRef": {"core-deck@1": 1}
}"#
    .replace("LONG", &long.to_string())
    .replace("PIECES", &pieces.join(", "))
}

/// Where `who` is, on the plan of the open ground (the deck lies where its origin is: one frame).
fn at(c: &Runner, who: Id) -> Vec3 {
    c.controller.body(who).expect("a walker").pose.position
}

fn apart(a: Vec3, b: Vec3) -> i64 {
    (i128::from(a.x - b.x).pow(2) + i128::from(a.z - b.z).pow(2)).isqrt() as i64
}

/// What one meeting gave.
#[derive(Debug)]
struct Met {
    /// The nearest the two came while one of them moved, µm, and when.
    nearest: (i64, i64),
    /// The longest both stood still nearer than [`TOO_NEAR`] before either had arrived, in ticks, and how far apart, µm.
    still: (u32, i64),
    ended: [Option<(i64, Progress)>; 2],
}

/// Two of `size` walk over the deck toward each other, each from 5 m before it to 5 m beyond, the second `lead` µm nearer.
fn meet(piece: i64, size: Size, lead: i64) -> Met {
    let (mut t, nodes) = town_of(
        import_eden::load(&deck(piece)).expect("loads"),
        b"souls/close-ends/1",
    );
    t.prepare_classes([size]).expect("the size's ground");
    let ground = nodes["ground"];
    let build = Build {
        size,
        ..Build::STANDARD
    };
    let long = PIECES * piece * 1000;
    let mut c = Runner::new(TICK);
    let put = |c: &mut Runner, t: &mut Town, who: Id, from: i64, to: i64| {
        t.set_class(who, size);
        let frame = Frame {
            node: ground,
            slot: None,
        };
        let body = t.surfaces_for(size).expect("its ground")[&ground]
            .place_built(who, frame, Vec3::new(from, 0, 0), Quat::IDENTITY, build)
            .unwrap_or_else(|e| panic!("{}: {}", e.name, e.detail));
        let legs = t
            .plan(&body, ground, Vec3::new(to, 0, 0))
            .unwrap_or_else(|e| panic!("no way over: {}: {}", e.name, e.detail));
        assert!(
            legs.iter().filter(|l| l.link.is_some()).count() as i64 > PIECES - 1,
            "over the deck, a step at each seam: {legs:?}"
        );
        c.controller
            .add_built(humanoid(), body, build)
            .expect("added");
        c.start(who, route(&legs, SPEED, TICK)).expect("walks");
    };
    put(&mut c, &mut t, id(1), -5 * M, long + 5 * M);
    put(&mut c, &mut t, id(2), long + 5 * M - lead, -5 * M);
    let mut was = (at(&c, id(1)), at(&c, id(2)));
    let mut met = Met {
        nearest: (i64::MAX, 0),
        still: (0, 0),
        ended: [None, None],
    };
    let mut still = 0;
    for tick in 0..1_200 {
        c.tick(&mut t)
            .unwrap_or_else(|e| panic!("refused: {}: {}", e.name, e.detail));
        let now = (at(&c, id(1)), at(&c, id(2)));
        let d = apart(now.0, now.1);
        let moved = now != was;
        if moved && d < met.nearest.0 {
            met.nearest = (d, tick);
        }
        still = if !moved && d < TOO_NEAR && c.ended.is_empty() {
            still + 1
        } else {
            0
        };
        if still > met.still.0 {
            met.still = (still, d);
        }
        was = now;
        if c.runs.is_empty() {
            break;
        }
    }
    met.ended = [id(1), id(2)].map(|w| c.ended.get(&w).map(|e| (e.0 / TICK, e.1.clone())));
    met
}

/// The size of body, and the pieces' length, mm, on which the ends of a piece's two steps lie nearer than two bodies'
/// room: 98 and 198 mm for a medium body, 78 for a large one.
#[test]
fn two_who_meet_on_a_deck_of_short_pieces_step_aside_and_never_stand_in_one_another() {
    for (piece, size) in [
        (1_000, Size::Medium),
        (1_100, Size::Medium),
        (1_200, Size::Large),
    ] {
        for lead in (-2_000..=2_000).step_by(250) {
            let m = meet(piece, size, lead * 1000);
            let what = format!(
                "pieces of {piece} mm, {}, lead {lead} mm: {m:?}",
                size.name()
            );
            println!("{what}");
            assert!(
                m.ended
                    .iter()
                    .all(|e| matches!(e, Some((_, Progress::Done)))),
                "both arrive: {what}"
            );
            assert!(m.still.0 < 5, "neither waits standing in the other: {what}");
            assert!(
                m.nearest.0 >= 200_000,
                "nor passes through the other: {what}"
            );
        }
    }
}
