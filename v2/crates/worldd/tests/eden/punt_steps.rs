//! The commons pond's steps as one thing of a creator's own kind (`punt_steps.json`), for an Eden that has none: the
//! twelve boards of the template (#10448) at the same places, sizes and heights, each a floor the kind declares.
//! Its one walk box is the lowest board's foot, in the ground: a kind that says none gets its whole bounds as one.
//!
//! A served Eden, three times on one folder: as the template has it; with the twelve boards and their place removed by
//! its creator; and with the one thing placed there instead. Each time the forms no body reaches and the places a class
//! can't take are read as the world serves them, and a Soul of each body class walks down the bank, boards the punt,
//! gets off and walks up again. The third world is to be the first one's equal in all of it.
//!
//! `EDEN_FACTS=<file> cargo test --release -p worldd --test eden punt_steps -- --ignored --nocapture`, from `v2/`.
use super::*;
use replica::edit::{Op, Ref, Spot};
use replica::kinds::defined;
use replica::pose::{Quat, Support};
use replica::rules::json::{self, Value as J};
use std::collections::BTreeSet;

/// The kind's record, as its creator defines it.
const RECORD: &str = include_str!("punt_steps.json");
/// Where the thing is placed, µm: the middle of the template's twelve boards, its foot 2.2 m under the path.
const AT: Vec3 = Vec3 {
    x: -32_400_000,
    y: -2_200_000,
    z: 0,
};
/// The template's place of the steps.
const PLACE: &str = "commons-steps-down-to-the-punt";
const CLASSES: [&str; 5] = ["small", "standard", "medium", "large", "giant"];
/// Down the bank along the steps' middle, x m.
const DOWN: [f64; 6] = [-30.3, -31.4, -32.2, -33.2, -33.9, -34.5];

/// The template's twelve boards and their place, by their ids in the facts.
fn steps_of(facts: &str) -> Vec<String> {
    let all = json::parse(facts).unwrap();
    let mut out = Vec::new();
    for t in all.get("things").and_then(J::arr).unwrap() {
        let id = t.get("id").and_then(J::str).unwrap().to_owned();
        if t.get("name").and_then(J::str) == Some(PLACE) {
            out.push(id);
            continue;
        }
        let deck = t.get("entry").and_then(J::str) == Some("eden:deck");
        let floors = t.get("floors").and_then(J::arr).unwrap_or(&[]);
        let [floor] = floors else { continue };
        let int = |v: &J| match v {
            J::Int(n) => *n as i64,
            _ => i64::MAX,
        };
        let on_the_bank = floor
            .get("polygon")
            .and_then(J::arr)
            .unwrap()
            .iter()
            .all(|p| {
                let p = p.arr().unwrap();
                (-34_800..=-30_000).contains(&int(&p[0])) && int(&p[1]).abs() == 1_300
            });
        if deck && on_the_bank {
            out.push(id);
        }
    }
    out
}

/// `worldd serve` on `dir`, up to its `listening` line.
fn serve_again(dir: &Path) -> Served {
    let mut child = Command::new(env!("CARGO_BIN_EXE_worldd"))
        .args(["serve", "--dir"])
        .arg(dir)
        .stdout(Stdio::piped())
        .spawn_world()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut line = String::new();
    while out.read_line(&mut line).unwrap() > 0 && !line.contains("listening ") {
        line.clear();
    }
    assert!(line.contains("listening "), "the world serves again");
    std::thread::spawn(move || {
        for l in out.lines().map_while(Result::ok) {
            println!("worldd: {l}");
        }
    });
    Served(child)
}

/// The rows of a fact the world serves: a use no standard body reaches, or a place with the classes that can't take it.
fn rows(dir: &Path, file: &str, key: &str) -> BTreeSet<String> {
    let text = std::fs::read_to_string(dir.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
    let fact = json::parse(&text).unwrap();
    let rows = fact.get(key).and_then(J::arr).expect("rows");
    rows.iter().map(J::to_json).collect()
}

fn counts(dir: &Path) -> [BTreeSet<String>; 2] {
    [
        rows(dir, "no-reach.json", "uses"),
        rows(dir, "place-classes.json", "places"),
    ]
}

struct Ride {
    ground: Id,
    punt: Id,
    period: i64,
    t0: i64,
}

impl Ride {
    fn walk(&self, soul: &mut Client, x: f64) -> Result<Vec<u64>, String> {
        let um = |m: f64| replica::sky::int((m * 1e6) as i64);
        let to = Value::Array(vec![um(x), um(0.0), um(0.0)]);
        soul.act("eden:walk", Some(self.ground), BTreeMap::from([(1, to)]))
    }

    /// What a body of `class` does, in plain words: each stop on the way down with the height its feet are at, the
    /// boarding, the getting off, and the way up.
    fn of(&self, soul: &mut Client, dir: &Path, class: &str) -> Vec<String> {
        let words = BTreeMap::from([(
            worldd::words::WORDS,
            Value::Bytes(class.as_bytes().to_vec()),
        )]);
        let mut said = Vec::new();
        let plain = |r: Result<Vec<u64>, String>| r.map_or_else(|e| e, |_| "done".to_owned());
        let feet = |dir: &Path| {
            std::thread::sleep(Duration::from_secs(1));
            let (node, p) = end_pose(dir).expect("a body");
            let m = |v: i64| v as f64 / 1e6;
            let on = if node == self.ground {
                ""
            } else {
                " (not on the ground)"
            };
            format!("x {:.1} z {:.1} feet {:.2}{on}", m(p.x), m(p.z), m(p.y))
        };
        let top = self.walk(soul, -28.0);
        said.push(format!("the path: {}", plain(top)));
        let mut worn = Err(String::new());
        for _ in 0..10 {
            let w = BTreeMap::from([(1, Value::Map(words.clone()))]);
            worn = soul.act(skills::wear::VERB, None, w);
            if !worn
                .as_ref()
                .is_err_and(|e| e.starts_with("body-change-stale"))
            {
                break;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        let wears = worn.is_ok();
        said.push(format!("wears {class}: {}", plain(worn)));
        if !wears {
            return said;
        }
        for x in DOWN {
            let walked = self.walk(soul, x);
            said.push(format!("down to {x}: {}; {}", plain(walked), feet(dir)));
        }
        let up = self.walk(soul, -28.0);
        said.push(format!("up: {}; {}", plain(up), feet(dir)));
        // The punt lies at its boarding stop for the first 30 s of each lap.
        let p = (answers::now() - self.t0).rem_euclid(self.period);
        if p > 3_000_000 {
            std::thread::sleep(Duration::from_micros((self.period - p + 500_000) as u64));
        }
        let seat = args(&[("seat", Value::Uint(1))]);
        let boarded = soul.act("eden:row", Some(self.punt), seat);
        let on = boarded.is_ok();
        let seated = last_frames(dir).into_values().any(|f| f.0 == self.punt);
        said.push(format!("boards: {}, in the punt: {seated}", plain(boarded)));
        if on {
            let mut off = Err(String::new());
            for _ in 0..80 {
                off = soul.act("eden:rise", None, BTreeMap::new());
                if off.is_ok() {
                    break;
                }
                std::thread::sleep(Duration::from_secs(3));
            }
            std::thread::sleep(Duration::from_secs(5));
            said.push(format!("gets off: {}; {}", plain(off), feet(dir)));
        }
        let up = self.walk(soul, -28.0);
        said.push(format!("up again: {}; {}", plain(up), feet(dir)));
        said
    }

    fn all(&self, soul: &mut Client, dir: &Path, world: &str) -> Vec<Vec<String>> {
        let each = CLASSES.map(|class| {
            let said = self.of(soul, dir, class);
            for s in &said {
                println!("{world}, {class}: {s}");
            }
            said
        });
        println!("{world}: bodies below what they stand on: {}", sunk(dir));
        each.to_vec()
    }
}

#[test]
#[ignore = "needs the generated Eden 2026 facts file and a built worldd (see the module doc)"]
fn punt_steps_as_one_thing_do_what_the_twelve_boards_do() {
    let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
    let facts = facts_path();
    let text = std::fs::read_to_string(&facts).unwrap();
    let im = import_eden::load(&text).expect("Eden loads");
    let lineage = im.nodes["world"].scope();
    let ground = im.nodes["ground"];
    let gone = steps_of(&text);
    assert_eq!(gone.len(), 13, "twelve boards and their place: {gone:?}");
    let record = defined::read_new(RECORD.as_bytes(), &|_| false).expect("a creator's record");
    let (k1, _, period, t0) = moored(&punts(&facts, "steps"), 0);
    println!("the punt's lap: {:.1} s", period as f64 / 1e6);

    let scratch = std::env::temp_dir().join(format!("eden-steps-b-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    let bodies = scratch.join("bodies.json");
    let list = CLASSES.iter().enumerate().map(|(k, class)| {
        let hash = format!("{}{}", k + 1, k + 1).repeat(32);
        format!(
            r#"{{"preset":"{class}","hash":"{hash}","size":"{class}","height":1700,"hover":0}}"#
        )
    });
    let list: Vec<String> = list.collect();
    let catalogue = format!(
        r#"{{"format":"souls/bodies/1","bodies":[{}]}}"#,
        list.join(",")
    );
    std::fs::write(&bodies, catalogue).unwrap();
    let creator = Id::new(Scope([0xc7; 16]), 1).unwrap();
    let named = format!("{}-1", replica::encode::to_hex(&creator.scope().0));
    let more = ["--creator", &named, "--bodies", bodies.to_str().unwrap()];
    let entries = format!("{root}/content/kinds");
    let (mut served, dir, lines) = seed_and_serve(&facts, &entries, &more, "-28,0", "steps", &[]);
    let tag = format!("punt: rowing-punt-{k1} is ");
    let shown = lines.iter().find_map(|l| l.trim().strip_prefix(&tag));
    let shown = shown.expect("the punt's id line");
    let punt = Id::new(lineage, shown.split(':').nth(1).unwrap().parse().unwrap()).unwrap();
    let ride = Ride {
        ground,
        punt,
        period,
        t0,
    };
    let slow = Some(Duration::from_secs(400));

    let mut soul = join(&dir, 1, lineage);
    soul.0.set_read_timeout(slow).unwrap();
    let first = counts(&dir);
    let boards = ride.all(&mut soul, &dir, "twelve boards");

    // The creator takes the thirteen away, as an Eden without them is.
    let connect = |dir: &Path| {
        let s = UnixStream::connect(dir.join("gateway.sock")).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(120))).unwrap();
        s
    };
    let mut sequence = 0;
    let away: Vec<Op> = gone
        .iter()
        .map(|id| Op::Remove {
            node: Ref::Node(im.nodes[id]),
        })
        .collect();
    creator_edit(&mut connect(&dir), creator, lineage, &mut sequence, &away).expect("removed");
    std::thread::sleep(Duration::from_secs(20));
    let live = rows(&dir, "place-classes.json", "places");
    let seq = soul.2;
    drop((soul, served));
    served = serve_again(&dir);
    let none = counts(&dir);
    assert_eq!(
        live, none[1],
        "the classes told after the edit are those of a start"
    );

    // One new kind and one thing of it.
    let everyone = replica::world_model::Audience::Everyone;
    let define = Op::Place {
        name: 1,
        kind: Name::new(&defined::kind().0).unwrap(),
        parent: Ref::Node(im.nodes["world"]),
        at: Spot {
            slot: None,
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::None,
        },
        audience: everyone.clone(),
        fields: BTreeMap::from([
            (defined::NAME, Value::Text(name(&record.full))),
            (defined::ENTRY, Value::Bytes(record.bytes.clone())),
        ]),
    };
    let place = Op::Place {
        name: 2,
        kind: name(&record.full),
        parent: Ref::Node(ground),
        at: Spot {
            slot: None,
            position: AT,
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: ground,
                height: 0,
            },
        },
        audience: everyone,
        fields: BTreeMap::from([(101, Value::Bytes(PLACE.as_bytes().to_vec()))]),
    };
    let ops = [define, place];
    let placed = creator_edit(&mut connect(&dir), creator, lineage, &mut sequence, &ops);
    println!("the kind and the thing: {placed:?}");
    placed.expect("defined and placed");
    std::thread::sleep(Duration::from_secs(20));
    let live = rows(&dir, "place-classes.json", "places");
    drop(served);
    served = serve_again(&dir);
    let one = counts(&dir);
    assert_eq!(
        live, one[1],
        "the classes told after the edit are those of a start"
    );
    for (what, k) in [("uses no body reaches", 0), ("places closed to a class", 1)] {
        println!(
            "{what}: {} with the boards, {} with none, {} with the one thing",
            first[k].len(),
            none[k].len(),
            one[k].len()
        );
        println!(
            "  only with none: {:?}",
            none[k].difference(&first[k]).collect::<Vec<_>>()
        );
        println!(
            "  only with the boards: {:?}",
            first[k].difference(&none[k]).collect::<Vec<_>>()
        );
        println!(
            "  the one thing's own: {:?}",
            one[k].symmetric_difference(&first[k]).collect::<Vec<_>>()
        );
    }

    let mut soul = reconnect(&dir, 1, seq, lineage);
    soul.0.set_read_timeout(slow).unwrap();
    let thing = ride.all(&mut soul, &dir, "one thing");
    let below = sunk(&dir);
    drop(served);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&scratch);
    assert_ne!(
        first[0], none[0],
        "without the steps the punt is out of reach"
    );
    assert_eq!(one, first, "nothing else is open or closed");
    assert_eq!(
        thing, boards,
        "every class does with the one thing what it does with the boards"
    );
    let standard = &boards[1];
    assert!(standard.iter().all(|s| s.contains("done")), "{standard:?}");
    assert_eq!(below, 0, "nobody below what they stand on");
}
