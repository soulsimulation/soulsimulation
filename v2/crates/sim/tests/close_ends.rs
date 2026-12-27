//! Two links whose ends lie close together (a deck of short level pieces, each a step above the last: a body crosses
//! every seam by the seam's own step link, and on a piece about as long as a body is wide the ends of the steps on its
//! two sides lie nearer each other than two bodies' room). Two who walk over such a deck toward each other are carried
//! over two different links to one place: the second waits until the first has landed (`Controller::landing_met`), and
//! whoever stands where the other lands steps aside along the edge, for straight back the ground ends
//! (`skills::route`, `KEEP`). Before, the second hung over the first for the 2 s a landing waits, 8 to 128 mm off.
//! A crowd from both sides gets over such a deck too: a step that has stood still is taken in turns by its walkers, a
//! turn not used passes on (`links::turns`, `STEP_HELD`), and those who wait keep out of both mouths and make room for
//! whoever has to come out of one. One left standing on it is stepped aside, whichever link the walker goes to
//! (`unstick`), and where nobody gets by at all every walk still ends by name.
//! `cargo test -p sim --test close_ends -- --nocapture` prints each meeting.

mod common;

use common::{humanoid, id, route, town_of};
use replica::encode::Name;
use replica::host::Progress;
use replica::ids::Id;
use replica::kinds::sizes::{Build, Size};
use replica::pose::{Frame, Quat, Vec3};
use sim::host::Runner;
use sim::unstick::Ladder;
use sim::walk::World;
use sim::walk::town::Town;

const SPEED: i64 = 1_400_000; // µm a second
const TICK: i64 = 50_000; // µs
const M: i64 = 1_000_000;
/// Two walkers' middles nearer than this are too near, µm (the crowd check's bar 5).
const TOO_NEAR: i64 = 300_000;

/// How many pieces the deck two meet on has, and how wide it is, mm.
const PIECES: i64 = 5;
const WIDE: i64 = 3_200;

/// A deck on the open ground from x = 0, `wide` mm wide about z = 0: `n` (odd) pieces `piece` mm long, the first and the
/// last 120 mm high, those between 240 and 360 mm by turns: a step up or down at every seam.
fn deck(n: i64, piece: i64, wide: i64) -> String {
    let high = |k: i64| {
        if k % (n - 1) == 0 {
            120
        } else {
            360 - 120 * (k % 2)
        }
    };
    let pieces: Vec<Piece> = (0..n)
        .map(|k| (high(k), k * piece, (k + 1) * piece, -wide / 2, wide / 2))
        .collect();
    land(&pieces, (0, n * piece), wide)
}

/// A deck in the shape of a plus about x = 0, z = 0: its middle `mid` mm square and 360 mm high, on each side an arm as
/// wide of two pieces `piece` mm long, 240 and 120 mm high.
fn plus(mid: i64, piece: i64) -> String {
    let h = mid / 2;
    let mut pieces = vec![(360, -h, h, -h, h)];
    for k in 0..2 {
        let (a, b, y) = (h + k * piece, h + (k + 1) * piece, 240 - 120 * k);
        pieces.extend([
            (y, a, b, -h, h),
            (y, -b, -a, -h, h),
            (y, -h, h, a, b),
            (y, -h, h, -b, -a),
        ]);
    }
    let far = h + 2 * piece;
    land(&pieces, (-far, far), 2 * far)
}

/// A level piece of a deck, mm: its height, from which x to which, from which z to which.
type Piece = (i64, i64, i64, i64, i64);

/// The open ground with a deck of `pieces` on it, its path along x from `from` to `to`, `wide` across, mm.
fn land(pieces: &[Piece], (from, to): (i64, i64), wide: i64) -> String {
    let floors: Vec<String> = pieces
        .iter()
        .map(|(y, a, b, c, d)| {
            format!(
                r#"{{"level": 0, "y": {y}, "polygon": [[{a}, {d}], [{b}, {d}], [{b}, {c}], [{a}, {c}]], "tag": "deck", "abs": true}}"#
            )
        })
        .collect();
    r#"{
  "format": "souls/import-eden/1",
  "kinds": [{"ref": "core-deck@1", "hash": "aa", "name": "core:deck", "form": "path", "layer": "surface", "door": false, "mesh": false, "slots": 0}],
  "things": [
    {"id": "e_deck", "def": "core-deck@1", "ref": "core-deck@1", "parent": null, "pose": [0, 0, 0, 0],
     "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "test-deck", "worldShape": true,
     "shape": {"path": [[FROM, 0], [TO, 0]], "width": WIDE}, "floors": [PIECES]}
  ],
  "doors": [],
  "places": [],
  "ground": {"tileM": 2, "tiles": [{"tx": 0, "tz": 0, "heights": "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA", "classes": "AAECAw=="}]},
  "bake": {"things": 1, "doors": 0, "rooms": 0, "floors": 1, "floor surfaces": COUNT, "solids": 0, "slots": 0, "windows": 0, "doorways": 0},
  "byRef": {"core-deck@1": 1}
}"#
    .replace("FROM", &from.to_string())
    .replace("TO", &to.to_string())
    .replace("WIDE", &wide.to_string())
    .replace("PIECES", &floors.join(", "))
    .replace("COUNT", &floors.len().to_string())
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
        import_eden::load(&deck(PIECES, piece, WIDE)).expect("loads"),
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

/// One walker of a crowd: its size, from where and to where, µm.
type Way = (Size, Vec3, Vec3);

/// The crowd of `ways` walks over the deck `land`, the world's ladder keeping every walk as it does in a world that runs.
/// `left`: at that tick the last one's order ends and it stays where it stands or lands, with no order to. `row`: people
/// stand by their own order all across the second of a deck's pieces, each that long, mm. How many arrived, how every
/// other walk ended and when, in ticks; one still going after 5 minutes is an error.
fn crowd(
    land: &str,
    ways: &[Way],
    left: Option<i64>,
    row: Option<i64>,
) -> (usize, Vec<(String, i64)>) {
    let (mut t, nodes) = town_of(
        import_eden::load(land).expect("loads"),
        b"souls/close-ends/2",
    );
    t.prepare_classes([Size::Medium, Size::Large])
        .expect("the sizes' ground");
    let ground = nodes["ground"];
    let mut c = Runner::new(TICK);
    let mut ladder = Ladder::new();
    let stand = |t: &mut Town, c: &mut Runner, who: Id, size: Size, node: Id, at: Vec3| {
        t.set_class(who, size);
        let build = Build {
            size,
            ..Build::STANDARD
        };
        let frame = Frame { node, slot: None };
        let body = t.surfaces_for(size).expect("its ground")[&node]
            .place_built(who, frame, at, Quat::IDENTITY, build)
            .unwrap_or_else(|e| panic!("{}: {}", e.name, e.detail));
        c.controller
            .add_built(humanoid(), body, build)
            .expect("added");
        body
    };
    let who = |k: usize| id(10 + k as u64);
    for (k, &(size, from, to)) in ways.iter().enumerate() {
        let body = stand(&mut t, &mut c, who(k), size, ground, from);
        let legs = t
            .plan(&body, ground, to)
            .unwrap_or_else(|e| panic!("no way over: {}: {}", e.name, e.detail));
        c.start(who(k), route(&legs, SPEED, TICK)).expect("walks");
        ladder.add(who(k), who(k), SPEED, ground, to, legs);
    }
    if let Some(piece) = row {
        let at = |k: i64| Vec3::new(piece * 1_500, 240_000, (k - 4) * 300_000);
        let floors = t.surfaces_for(Size::Standard).expect("their ground");
        let second = floors.iter().find(|(node, s)| {
            let frame = Frame {
                node: **node,
                slot: None,
            };
            s.place_built(id(100), frame, at(4), Quat::IDENTITY, Build::STANDARD)
                .is_ok_and(|b| b.pose.position == at(4))
        });
        let second = *second.expect("the second piece's floor").0;
        for k in 0..9 {
            let who = id(100 + k as u64);
            stand(&mut t, &mut c, who, Size::Standard, second, at(k));
            c.staying.insert(who);
        }
    }
    for tick in 0..6_000 {
        if ladder.done(&c) {
            break;
        }
        if left == Some(tick) {
            c.end(
                who(ways.len() - 1),
                Name::new("test-ended").expect("a name"),
            );
        }
        ladder
            .step(&mut c, &mut t)
            .unwrap_or_else(|e| panic!("refused: {}: {}", e.name, e.detail));
    }
    let ended: Vec<(i64, Progress)> = (0..ways.len())
        .map(|k| c.ended.get(&who(k)).cloned().expect("every walk ends"))
        .collect();
    let others: Vec<(String, i64)> = ended
        .iter()
        .filter(|e| e.1 != Progress::Done)
        .map(|e| (format!("{:?}", e.1), e.0 / TICK))
        .collect();
    (ways.len() - others.len(), others)
}

/// `each` people from either side to the places of those across, in rows of eleven 1.1 m apart from 2 m before the deck,
/// each up to 3 m farther out and 0.2 m to a side as `seed` throws it.
fn both_ways(long: i64, each: usize, seed: u64) -> Vec<Way> {
    const SIZES: [Size; 5] = [
        Size::Medium,
        Size::Standard,
        Size::Medium,
        Size::Large,
        Size::Standard,
    ];
    let mut dice = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
    let mut roll = |most: u64| {
        dice ^= dice << 13;
        dice ^= dice >> 7;
        dice ^= dice << 17;
        (dice % most) as i64
    };
    (0..2 * each)
        .map(|k| {
            let (k, back) = (k % each, k >= each);
            let x = -(2 * M + (k / 11) as i64 * 1_100_000);
            let z = ((k % 11) as i64 - 5) * 1_100_000;
            let (out, side) = (roll(3_000) * 1000, (roll(400) - 200) * 1000);
            let size = SIZES[(k + usize::from(back)) % SIZES.len()];
            let (near, far) = (Vec3::new(x, 0, z), Vec3::new(long - x, 0, z));
            if back {
                (size, Vec3::new(far.x + out, 0, z + side), near)
            } else {
                (size, Vec3::new(near.x - out, 0, z + side), far)
            }
        })
        .collect()
}

/// Seven from either side at once over decks of pieces 1 and 1.2 m long (#10258): a walker let in found one not let in,
/// who had just landed there from the step before, in the mouth it went to, and neither moved.
#[test]
fn a_crowd_from_both_sides_gets_over_a_deck_of_short_pieces() {
    let mut lost = Vec::new();
    for (n, piece) in [(5, 1_000), (9, 1_000), (7, 1_200)] {
        for seed in 0..12 {
            let ways = both_ways(n * piece * 1000, 7, seed);
            let (_, others) = crowd(&deck(n, piece, WIDE), &ways, None, None);
            if !others.is_empty() {
                lost.push(format!("{n} pieces of {piece} mm, seed {seed}: {others:?}"));
            }
        }
    }
    assert!(lost.is_empty(), "everybody arrives:\n{}", lost.join("\n"));
}

/// One of two who meet stays on the deck, its order at an end: it is stepped aside for the other as it is anywhere else,
/// though the other waits for no turn.
#[test]
fn one_left_standing_on_the_deck_is_stepped_aside_for_a_walker() {
    for (piece, size) in [(1_000, Size::Medium), (1_200, Size::Large)] {
        let (a, b) = (
            Vec3::new(-3 * M, 0, 0),
            Vec3::new(PIECES * piece * 1000 + 3 * M, 0, 0),
        );
        for at in (40..200).step_by(5) {
            let (_, others) = crowd(
                &deck(PIECES, piece, WIDE),
                &[(size, a, b), (size, b, a)],
                Some(at),
                None,
            );
            let ended = others.iter().all(|e| e.0.contains("test-ended"));
            assert!(
                ended,
                "pieces of {piece} mm, {}, left standing at tick {at}: {others:?}",
                size.name()
            );
        }
    }
}

/// A row of people who stay by their own order shuts the deck: whoever wants over it is told so by name within a minute,
/// however often the turn at a step passes from one to the next (those who walk by beside the deck arrive).
#[test]
fn where_nobody_gets_by_every_walk_ends_by_name() {
    for (piece, each) in [(1_000, 7), (1_200, 7), (2_000, 4), (2_000, 7)] {
        let ways = both_ways(PIECES * piece * 1000, each, 1);
        let (_, others) = crowd(&deck(PIECES, piece, WIDE), &ways, None, Some(piece));
        println!("pieces of {piece} mm, {each} from either side, a row in the way: {others:?}");
        assert!(!others.is_empty(), "the row shuts the deck");
        assert!(
            others
                .iter()
                .all(|e| e.1 < 1_200 && e.0.contains("goal-unreachable")),
            "told in a minute: {others:?}"
        );
    }
}

/// More people than a deck has room for: on one two can just pass on, twelve from either side at once, and on a plus of
/// such pieces, from two, three and four sides. Many are told by name that there is no way, and that is fair; but every
/// walk ends within two minutes, by arriving or by name. Those told stand in the mouths with nothing more to do: a
/// step's turn passed to and fro between two such mouths, nobody was let in, and each passing gave everybody who waited
/// the whole time again; and one routed round over the deck and back to where it had stood began again each time.
#[test]
fn where_a_crowd_is_too_much_for_a_deck_every_walk_still_ends() {
    let mut told = (0, 0);
    let mut ends = |what: String, land: &str, ways: &[Way]| {
        let (arrived, others) = crowd(land, ways, None, None);
        println!("{what}: {arrived} arrive, others: {others:?}");
        assert!(
            others
                .iter()
                .all(|e| e.1 < 2_400 && e.0.contains("goal-unreachable")),
            "{what}: told in two minutes: {others:?}"
        );
        told = (told.0 + arrived, told.1 + others.len());
    };
    let (n, piece) = (7, 1_200);
    for seed in 100..112 {
        let ways = both_ways(n * piece * 1000, 12, seed);
        ends(
            format!("a deck 1.3 m wide, seed {seed}"),
            &deck(n, piece, 1_300),
            &ways,
        );
    }
    for (mid, piece) in [(1_300, 1_000), (1_600, 1_000), (2_200, 1_200)] {
        for sides in 2..=4 {
            for seed in 0..12 {
                ends(
                    format!("a plus {mid} mm wide, {sides} sides, seed {seed}"),
                    &plus(mid, piece),
                    &over_a_plus((mid / 2 + 2 * piece) * 1000, sides, seed),
                );
            }
        }
    }
    println!("{} arrive, {} are told", told.0, told.1);
}

/// Six from each of `sides` sides, in rows of three, straight over a plus whose arms end `far` µm from its middle, each
/// up to 0.6 m farther out as `seed` throws it.
fn over_a_plus(far: i64, sides: usize, seed: u64) -> Vec<Way> {
    let mut dice = 7 + seed * 7_919;
    let mut ways = Vec::new();
    for side in 0..sides {
        for k in 0..6 {
            dice = dice
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let out = ((dice >> 33) % 600) as i64 * 1000;
            let along = far + 1_500_000 + (k / 3) * 900_000 + out;
            let off = (k % 3 - 1) * 700_000;
            let turn = |x: i64, z: i64| match side {
                0 => Vec3::new(x, 0, z),
                1 => Vec3::new(-x, 0, z),
                2 => Vec3::new(z, 0, x),
                _ => Vec3::new(z, 0, -x),
            };
            let size = [Size::Medium, Size::Standard][k as usize % 2];
            ways.push((size, turn(-along, off), turn(along, off)));
        }
    }
    ways
}
