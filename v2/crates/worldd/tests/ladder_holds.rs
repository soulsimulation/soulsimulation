//! #5563: a body on a ladder link is published with a line of holds: every rung, and when each hand and foot takes one,
//! as a climb into a place is, so a page draws it on the rungs without guessing. The test world's ladder leans, 600 mm
//! out over 3 m, and is climbed along its slope; the same ladder with its foot given twice is a face's rungs, climbed
//! straight up in front of the face. Neither is a rack.

use std::collections::BTreeMap;

use import_eden::Import;
use replica::bodies::{Class, Family, Resource};
use replica::effects::{Actor, Header, schema_hash};
use replica::encode::{Name, Value, encode};
use replica::ids::{Hash, Id, Purpose, Scope};
use replica::pose::{Frame, Quat, Vec3};
use sim::links::{Doors, Kind};
use sim::slots::holds::{ARM_OVER_FEET, HAND_OVER_FEET};
use sim::walk::town::Town;
use worldd::bodies::{Ask, Asked, Bodies};

const TICK: i64 = 50_000;
const S: i64 = 1_000_000;

fn id(n: u64) -> Id {
    Id::new(Scope([0x3e; 16]), n).unwrap()
}

fn name(n: &str) -> Name {
    Name::new(n).unwrap()
}

fn humanoid() -> Family {
    let r = |n: &str, class| Resource {
        name: name(n),
        class,
        slot: match n {
            "souls:hand-left" => Some(1),
            "souls:hand-right" => Some(2),
            _ => None,
        },
    };
    Family {
        name: name("souls:humanoid"),
        resources: vec![
            r("souls:leg-left", Class::Locomotion),
            r("souls:leg-right", Class::Locomotion),
            r("souls:hand-left", Class::Manipulator),
            r("souls:hand-right", Class::Manipulator),
        ],
    }
}

/// How the test world's ladder is given.
#[derive(Clone, Copy, PartialEq)]
enum Ladder {
    /// Leaning, with no rungs of its own.
    Leans,
    /// Up a face, with no rungs of its own.
    Face,
    /// Up a face, with a rung each 300 mm from 200 up, 40 mm behind the face; the last two over its top.
    Given,
}

/// The test world, its ladder as `how` has it.
fn town(how: Ladder) -> (Town, Id, BTreeMap<String, Id>) {
    let mut text = testworld::generate(1, 0).expect("the test world").text;
    if how != Ladder::Leans {
        let at = text.find("\"ladder\"").expect("the ladder");
        let path = at + text[at..].find("\"path\"").expect("its path");
        let open = path + text[path..].find("[[").expect("a path") + 1;
        let foot = open + text[open..].find(']').expect("a point") + 1;
        let first = text[open..foot].to_owned();
        text.insert_str(open, &format!("{first}, "));
        if how == Ladder::Given {
            let end = open + text[open..].find("]]").expect("the path's end") + 2;
            let p: Vec<i64> = text[open..end]
                .split(|c: char| !(c.is_ascii_digit() || c == '-'))
                .filter_map(|n| n.parse().ok())
                .collect();
            let holds: Vec<String> = (0..12)
                .map(|k| format!("[{}, {}, {}]", p[4], 3_000 + 200 + 300 * k, p[5] + 40))
                .collect();
            text.insert_str(end, &format!(", \"holds\": [{}]", holds.join(", ")));
        }
    }
    let Import {
        tree, rules, nodes, ..
    } = import_eden::load(&text).expect("the test world loads");
    let root = nodes["world"];
    let v = Value::Map(BTreeMap::from([
        (
            1,
            Value::Bytes(Hash::of(Purpose::Fixture, b"souls/ladder-holds/1").to_bytes()),
        ),
        (2, Value::Bytes(schema_hash().to_bytes())),
        (3, Value::Bytes(root.scope().0.to_vec())),
        (4, root.to_value()),
        (5, Value::Uint(0)),
        (6, Value::Array(Vec::new())),
        (7, Value::Array(Vec::new())),
    ]));
    let header = Header::read(&encode(&v).unwrap()).unwrap();
    let next = tree.to_state().next;
    let ground = nodes["ground"];
    let town = Town::new(tree, ground, Doors::new(header, rules, next)).expect("the town");
    (town, ground, nodes)
}

/// A climb's record as the log has it.
#[derive(Debug)]
struct Climb {
    start: i64,
    end: i64,
    target: Id,
    line: Vec<Vec3>,
    contacts: Vec<(i64, String, Option<usize>)>,
}

fn int(v: &Value) -> i64 {
    match v {
        Value::Uint(n) => i64::try_from(*n).unwrap(),
        Value::Nint(n) => -i64::try_from(*n).unwrap() - 1,
        _ => panic!("a number: {v:?}"),
    }
}

fn arr(v: &Value) -> &[Value] {
    match v {
        Value::Array(a) => a,
        _ => panic!("a list: {v:?}"),
    }
}

fn word(v: &Value) -> String {
    match v {
        Value::Text(n) => n.as_str().to_owned(),
        Value::Bytes(b) => String::from_utf8(b.clone()).unwrap(),
        _ => panic!("a word: {v:?}"),
    }
}

/// The `souls:climb` records the world wrote of `body` since the last take.
fn climbs(b: &mut Bodies, body: Id, floor: Id) -> Vec<Climb> {
    let mut out = Vec::new();
    for e in std::mem::take(&mut b.wind_log) {
        for ev in e.events.iter().flatten() {
            let Some(Value::Map(r)) = ev.fields.get(&3) else {
                continue;
            };
            if ev.name.as_str() != "souls:form-move" || word(&r[&2]) != "souls:climb" {
                continue;
            }
            assert_eq!(e.envelope.node, body, "on the body");
            let Some(Value::Map(h)) = r.get(&11) else {
                panic!("a climb with no line of holds: {r:?}")
            };
            assert_eq!(replica::effects::read_id(&h[&1]).unwrap(), floor);
            out.push(Climb {
                start: int(&r[&7]),
                end: int(arr(&r[&8]).last().unwrap()),
                target: replica::effects::read_id(&r[&5]).unwrap(),
                line: arr(&h[&2])
                    .iter()
                    .map(|p| {
                        let p = arr(p);
                        Vec3::new(int(&p[0]), int(&p[1]), int(&p[2]))
                    })
                    .collect(),
                contacts: arr(&h[&3])
                    .iter()
                    .map(|c| {
                        let c = arr(c);
                        let hold = c.get(2).map(|h| usize::try_from(int(h)).unwrap());
                        (int(&c[0]), word(&c[1]), hold)
                    })
                    .collect(),
            });
        }
    }
    out
}

/// Climbs the ladder `how` has, up or down, and reads its record beside where the body is each tick.
fn climb(how: Ladder, up: bool) {
    let (town, _, nodes) = town(how);
    let l = town
        .buildings
        .iter()
        .flat_map(|b| &b.links)
        .find(|l| l.kind == Kind::Ladder)
        .expect("the ladder")
        .clone();
    let ends = l.ends.map(|e| e.expect("an end"));
    let (from, to) = if up {
        (ends[0], ends[1])
    } else {
        (ends[1], ends[0])
    };
    assert_eq!(ends[0].floor, nodes["building/floor-1"]);
    let who = id(1);
    let frame = Frame {
        node: from.floor,
        slot: None,
    };
    let start = town.surfaces[&from.floor]
        .place(who, frame, from.middle(), Quat::IDENTITY)
        .expect("it stands at the ladder");
    let mut b = Bodies::new(town, TICK).expect("the bodies");
    b.add_body_at(humanoid(), start, &BTreeMap::new())
        .expect("the climber");
    b.begin(0);
    let walk = Asked {
        body: who,
        actor: Actor::Soul(who),
        ask: Ask::Walk {
            node: to.floor,
            point: Some(to.middle()),
            gait: None,
        },
        fallbacks: Vec::new(),
    };
    assert!(
        b.start(vec![(id(100), walk)])
            .iter()
            .all(|(_, r)| r.is_ok())
    );
    let what = format!(
        "{} {}",
        ["leaning", "face", "given"][how as usize],
        ["down", "up"][usize::from(up)]
    );
    // Every tick: its place while it is on the link, and what the world has written.
    let (mut now, mut on, mut written, mut done) = (0, Vec::new(), Vec::new(), None);
    while done.is_none() {
        now += TICK;
        assert!(now < 60 * S, "{what}: it never got there");
        done = b.step(now).into_iter().find(|(i, _)| *i == id(100));
        let crossing = b.runner.controller.crossing(who).is_some();
        written.extend(climbs(&mut b, who, from.floor));
        if crossing {
            assert!(
                !written.is_empty(),
                "{what}: on the ladder at {now} µs with no line of holds"
            );
            on.push((now, b.runner.controller.body(who).unwrap().pose.position));
        } else if !written.is_empty() {
            assert!(!on.is_empty(), "{what}: a line of holds off the ladder");
        }
    }
    assert_eq!(done.unwrap().1, Ok(()), "{what}");
    assert_eq!(
        written.len(),
        1,
        "{what}: one record for the whole climb: {written:?}"
    );
    let c = &written[0];
    assert_eq!(
        (c.target, c.start),
        (l.id, on[0].0),
        "{what}: written as it steps on"
    );
    let landed = on.last().unwrap().0 + TICK;
    assert!(
        (c.end - landed).abs() <= TICK,
        "{what}: lands at {landed}, said {}",
        c.end
    );
    // The rungs: the ladder's own, or first 0.25 m along it and then each 0.35 m. The first point is its foot, the last
    // the landing at its top; between them each lies where the ladder is.
    let (foot, place) = (c.line[0], *c.line.last().unwrap());
    let rungs = &c.line[1..c.line.len() - 1];
    let (lo, hi) = (ends[0].middle(), ends[1].middle());
    println!(
        "{what}: {} rungs, {} contacts, foot {foot:?}, landing {place:?}",
        rungs.len(),
        c.contacts.len()
    );
    assert!(
        (foot.y - lo.y).abs() <= 5_000 && (place.y - hi.y).abs() <= 5_000,
        "{what}"
    );
    match how {
        Ladder::Given => {
            assert_eq!(rungs, &l.holds[..], "{what}: the holds its row gives");
            assert_eq!(rungs.len(), 12);
        }
        _ => {
            let d = |a: Vec3, b: Vec3| {
                let sq = |a: i64, b: i64| i128::from(a - b).pow(2);
                (sq(a.x, b.x) + sq(a.y, b.y) + sq(a.z, b.z)).isqrt() as i64
            };
            assert!(
                rungs
                    .windows(2)
                    .all(|w| (d(w[0], w[1]) - 350_000).abs() < 10),
                "{what}: {rungs:?}"
            );
            assert_eq!(rungs.len(), 8, "{what}");
            let lean = (rungs[7].z - rungs[0].z).abs() + (rungs[7].x - rungs[0].x).abs();
            assert_eq!(lean > 100_000, how == Ladder::Leans, "{what}: {rungs:?}");
        }
    }
    // Each foot takes each rung as the body is at its height, over the foot of the ladder or on its slope.
    for leg in ["souls:leg-left", "souls:leg-right"] {
        let first = c.contacts.iter().find(|x| x.1 == leg).unwrap();
        let from = if up { 0 } else { c.line.len() - 1 };
        assert_eq!(
            (first.0, first.2),
            (c.start, Some(from)),
            "{what}: {leg} sets out"
        );
    }
    let at = |t: i64| on.iter().min_by_key(|(n, _)| (n - t).abs()).unwrap().1;
    // Going down off a face the feet are on its highest rung as the body comes over it, before it goes down past it.
    let first = c.line.iter().rposition(|h| h.y < place.y - 50_000);
    let mut stepped = 0;
    for (t, limb, hold) in &c.contacts {
        let (Some(k), true) = (hold, limb.contains("leg")) else {
            continue;
        };
        if *k == 0
            || *k + 1 == c.line.len()
            || *t == c.start
            || (!up && how != Ladder::Leans && hold == &first)
        {
            continue;
        }
        let (h, p) = (c.line[*k], at(*t));
        stepped += 1;
        assert!(
            (h.y - p.y).abs() <= 45_000,
            "{what}: {limb} on {h:?} with the body at {p:?}"
        );
        let off = i128::from(h.x - p.x).pow(2) + i128::from(h.z - p.z).pow(2);
        let off = off.isqrt() as i64;
        let want = match how {
            Ladder::Leans => 0,
            Ladder::Face => 600_000,
            Ladder::Given => 640_000,
        };
        assert!(
            (off - want).abs() <= 45_000,
            "{what}: {limb} {off} µm from the body"
        );
    }
    // Every rung under the landing, less the highest going down off a face (above).
    let under = rungs.iter().filter(|h| h.y < place.y - 50_000).count();
    let all = under - usize::from(!up && how != Ladder::Leans);
    assert_eq!(stepped, all, "{what}: rungs stepped on");
    // At any time each hand is on a rung in its reach over the feet, or free; once it has landed no hand holds.
    let mut hands = 0;
    for (t, p) in &on {
        let mut held: BTreeMap<&str, Option<usize>> = BTreeMap::new();
        for (at, limb, hold) in &c.contacts {
            if at <= t {
                held.insert(limb, *hold);
            }
        }
        assert_eq!(held.len(), 4, "{what}: every limb is said from the start");
        for (limb, k) in held {
            let Some(k) = k.filter(|_| limb.contains("hand")) else {
                continue;
            };
            hands += 1;
            let over = c.line[k].y - p.y;
            assert!(
                (HAND_OVER_FEET - 400_000..=ARM_OVER_FEET + 400_000).contains(&over),
                "{what}: {limb} {over} µm over the feet"
            );
        }
    }
    assert!(hands > on.len(), "{what}: a hand holds most of the way");
    for limb in [
        "souls:hand-left",
        "souls:hand-right",
        "souls:leg-left",
        "souls:leg-right",
    ] {
        let last = c.contacts.iter().rfind(|x| x.1 == limb).unwrap().2;
        let want = (up && limb.contains("leg")).then_some(c.line.len() - 1);
        assert_eq!(last, want, "{what}: {limb} at the end");
    }
}

/// A ladder that leans on a wall: its rungs lie along its slope, up and down.
#[test]
fn a_leaning_ladder_is_climbed_on_the_rungs_along_its_slope() {
    climb(Ladder::Leans, true);
    climb(Ladder::Leans, false);
}

/// A ladder up a face: its rungs are on the face, before the body that rises in front of it.
#[test]
fn a_ladder_up_a_face_is_climbed_on_the_rungs_of_the_face() {
    climb(Ladder::Face, true);
    climb(Ladder::Face, false);
}

/// A ladder whose entry gives its rungs is climbed on those; the two over its top are the hands' alone.
#[test]
fn a_ladder_is_climbed_on_the_rungs_its_entry_gives() {
    climb(Ladder::Given, true);
    climb(Ladder::Given, false);
}

/// #9282: a hand that fills part-way up holds no rung from there on: the climb is written again from that tick, with the
/// other hand's holds, and lands when it would have.
#[test]
fn a_hand_that_fills_on_a_ladder_lets_go_of_its_rung() {
    use replica::world_model::{Audience, Node, parse_kinds, parse_world};
    let (town, _, _) = town(Ladder::Face);
    let l = town
        .buildings
        .iter()
        .flat_map(|b| &b.links)
        .find(|l| l.kind == Kind::Ladder)
        .expect("the ladder");
    let [from, to] = l.ends.map(|e| e.expect("an end"));
    let who = id(1);
    let frame = Frame {
        node: from.floor,
        slot: None,
    };
    let start = town.surfaces[&from.floor]
        .place(who, frame, from.middle(), Quat::IDENTITY)
        .expect("it stands at the ladder");
    let mut b = Bodies::new(town, TICK).expect("the bodies");
    b.add_body_at(humanoid(), start, &BTreeMap::new())
        .expect("the climber");
    b.begin(0);
    let ask = Ask::Walk {
        node: to.floor,
        point: Some(to.middle()),
        gait: None,
    };
    let walk = Asked {
        body: who,
        actor: Actor::Soul(who),
        ask,
        fallbacks: Vec::new(),
    };
    b.start(vec![(id(100), walk)]);
    // The world with a mug in the climber's right hand.
    let kinds = parse_kinds(
        r#"{1: "test:ground", 2: "place", 11: ["body"]}
{1: "test:walker", 2: "family", 6: {1: ["thing"], 2: ["thing"]}}
{1: "test:mug", 2: "thing", 18: {1: "one_hand"}}"#,
    )
    .expect("the kinds");
    let mut draft = parse_world(
        &kinds,
        r#"{1: [], 2: {}, 3: [{1: 1, 2: "test:ground"}], 4: []}"#,
    )
    .expect("a world");
    let full = |plain: &str| {
        let is = |k: &&String| replica::world_model::plain(k) == plain;
        kinds.keys().find(is).expect("a kind").clone()
    };
    let ground = draft.nodes[0].id;
    for (node, kind, parent, slot) in [
        (who, "test:walker", ground, None),
        (id(7), "test:mug", who, Some(2)),
    ] {
        draft.nodes.push(Node {
            id: node,
            kind: full(kind),
            parent: Some(parent),
            slot,
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        });
    }
    let (held, rules) = replica::tree::Tree::load(&draft).expect("loads");
    let (mut now, mut written) = (0, Vec::new());
    while b.runner.controller.crossing(who).is_none() {
        now += TICK;
        b.step(now);
    }
    written.extend(climbs(&mut b, who, from.floor));
    for _ in 0..30 {
        now += TICK;
        b.step(now);
    }
    assert!(climbs(&mut b, who, from.floor).is_empty(), "as written");
    b.hands_in(&held, &rules);
    while b.runner.controller.crossing(who).is_some() {
        now += TICK;
        b.step(now);
        written.extend(climbs(&mut b, who, from.floor));
    }
    assert_eq!(written.len(), 2, "written again once: {written:?}");
    let took = |c: &Climb, limb: &str| c.contacts.iter().any(|x| x.1 == limb && x.2.is_some());
    assert!(took(&written[0], "souls:hand-right"));
    assert!(!took(&written[1], "souls:hand-right"), "the full hand");
    assert!(took(&written[1], "souls:hand-left"), "the free one");
    assert!((written[1].end - written[0].end).abs() <= 2 * TICK);
}
