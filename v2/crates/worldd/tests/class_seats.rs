//! #6607: a body of every size class takes a seat at the party of the E502 rehearsal (#5451), where three medium
//! guests were refused at every bench (`place-no-stand-point`) and only the host joined. The scene is join-once's
//! `party` case (`tools/playtest/join-once/cases.mjs`) exported to facts: a party table with a bench along each side.
//!
//! The cause: a seat's stand point is placed for a standard body (moved clear at registration), and the check that a
//! body can rise from a seat (`sim::slots::rise_point`) searched only along the seat's exit, from the slot through
//! the stand point. A larger class's ground is cut its own clearance from each thing, and here the exit runs toward
//! the table: the benches' stand points are moved clear past the table's corners, and the cake's slot is its own
//! stand point, facing the table. So no point on the exit held a medium, large or giant body, though such ground lay
//! beside the stand point. Now the search goes round the stand point too, out to the same bound (the class's radius).
//!
//! - In process: every seat as `worldd serve` registers it ([`worldd::places::register`]), and whether a body of each
//!   class rises from it, as the sit's own check asks before it seats anyone.
//! - Served: one world per class, as `worldd serve` runs it; a Soul walks to a start west of the table, puts on a
//!   body of its class (`life:wear`), walks in it to an open point on the grass, and joins the party as a guest
//!   (`eden:join_the_party`, the form the client's `join` sends): it ends seated, and then leaves
//!   (`eden:leave_the_party`): it rises.
//!
//! - Served (#9137): at a full card table and a full meal table, each seat a Soul leaves is taken by the next one while
//!   the one who left stands still.
//!
//! `cargo test -p worldd --test class_seats -- --nocapture` from `v2/` (the served test: four worlds at once, about
//! half a minute).

// A real process on the real clock: the waits are real time.
#![allow(clippy::disallowed_methods)]

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use replica::effects::Actor;
use replica::encode::{Name, Value, decode, encode, from_hex};
use replica::ids::{Id, Scope, Version};
use replica::intents::{Intent, Target};
use replica::kinds::sizes::{Build, Size};
use replica::pose::{Pose, Support};
use replica::rules::json::{self, Value as Json};
use sim::controller::Stance;
use sim::slots::PlaceAt;
use worldd::answers;

mod world_child;
use world_child::SpawnWorld;

/// The party table's id in the facts.
const TABLE: &str = "e_5f056e19";

/// The party scene's facts. Its flat ground's four tiles are one tile, stored once without its heights (all 0).
fn party_facts() -> String {
    let path = format!(
        "{}/tests/fixtures/party-benches.facts.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path).unwrap();
    let f = json::parse(&text).unwrap();
    let classes = f
        .get("ground")
        .and_then(|g| g.get("tiles"))
        .and_then(Json::arr)
        .and_then(|t| t.first())
        .and_then(|t| t.get("classes"))
        .and_then(Json::str)
        .unwrap()
        .to_owned();
    // 16,900 zero bytes (130 × 130 heights), in base64.
    let heights = "A".repeat(16_900 / 3 * 4) + "AA==";
    let tiles: Vec<String> = [(-1, -1), (0, -1), (-1, 0), (0, 0)]
        .iter()
        .map(|(x, z)| {
            format!(r#"{{"tx":{x},"tz":{z},"heights":"{heights}","classes":"{classes}"}}"#)
        })
        .collect();
    let start = text.find(r#""tiles":["#).unwrap();
    let end = start + text[start..].find(']').unwrap() + 1;
    format!(
        "{}\"tiles\":[{}]{}",
        &text[..start],
        tiles.join(","),
        &text[end..]
    )
}

fn entries(dir: &Path, out: &mut Vec<(String, Json)>) {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            entries(&p, out);
        } else if p.extension().is_some_and(|x| x == "json") {
            let Ok(v) = json::parse(&std::fs::read_to_string(&p).unwrap()) else {
                continue;
            };
            if v.get("format").and_then(Json::str) == Some("souls-entry/1")
                && let Some(k) = v.get("kind").and_then(Json::str)
            {
                out.push((k.to_owned(), v.clone()));
            }
        }
    }
}

/// A seat (its thing's facts id and its slot) and where a body rises from it, mm, if anywhere.
type Rise = (String, u64, Option<(i64, i64)>);

/// Each seat of the party scene as `worldd serve` registers it (the thing's facts id and the slot), and whether a body
/// of `size` rises from it (`sim::slots::rise_point` on the class's ground): where it would stand, mm, or `None`.
fn rises(size: Size) -> Vec<Rise> {
    let (town, places, names) = places_in(&party_facts(), size);
    let body = Id::new(Scope([0xc1; 16]), 1).unwrap();
    let build = Build {
        size,
        ..Build::STANDARD
    };
    places
        .iter()
        .map(|p| {
            let floor = town.surfaces_for(size).and_then(|s| s.get(&p.floor));
            let at = floor
                .and_then(|f| sim::slots::rise_point(f, p, body, build, &|_| false).ok())
                .flatten()
                .map(|q| (q.x / 1000, q.z / 1000));
            (names[&p.thing].clone(), p.place.slot, at)
        })
        .collect()
}

/// The town of the scene `text` prepared for `size`, its seats as `worldd serve` registers them, and each thing's
/// facts id.
fn places_in(
    text: &str,
    size: Size,
) -> (sim::walk::town::Town, Vec<PlaceAt>, BTreeMap<Id, String>) {
    let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
    let text = text.to_owned();
    let mut found = Vec::new();
    entries(Path::new(&format!("{root}/content/kinds")), &mut found);
    let _ = import_eden::clear_stand_points(&import_eden::load(&text).unwrap(), &mut found);
    let texts: Vec<(String, String)> = found
        .iter()
        .map(|(k, e)| (k.clone(), e.to_json()))
        .collect();
    let im = import_eden::load_with(&text, &texts).unwrap();
    let names: BTreeMap<Id, String> = im.nodes.iter().map(|(k, v)| (*v, k.clone())).collect();
    let ground = im.nodes["ground"];
    let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
    let next = im.tree.to_state().next;
    let mut town = sim::walk::town::Town::new(
        im.tree,
        ground,
        sim::links::Doors::new(header, im.rules, next),
    )
    .unwrap();
    town.prepare_classes([Size::Standard, size]).unwrap();
    let (places, ..) = worldd::places::register(&mut town, &found);
    (town, places, names)
}

/// #7671: the published place classes agree with the planner's own answer on the party scene. For every place and every
/// class, a body of that class standing west of the table asks the planner's rule for where a walk before a sit ends
/// (`View::walk_end`, with the sit's reach for its class) and its route there (`View::plan`): the fact names the class
/// as unable exactly when the planner finds no end; here no place is out of any class's reach.
#[test]
fn the_place_classes_fact_agrees_with_the_planner() {
    let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
    let text = party_facts();
    let mut found = Vec::new();
    entries(Path::new(&format!("{root}/content/kinds")), &mut found);
    let _ = import_eden::clear_stand_points(&import_eden::load(&text).unwrap(), &mut found);
    let texts: Vec<(String, String)> = found
        .iter()
        .map(|(k, e)| (k.clone(), e.to_json()))
        .collect();
    let im = import_eden::load_with(&text, &texts).unwrap();
    let ground = im.nodes["ground"];
    let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
    let next = im.tree.to_state().next;
    let mut town = sim::walk::town::Town::new(
        im.tree,
        ground,
        sim::links::Doors::new(header, im.rules, next),
    )
    .unwrap();
    let sizes = [Size::Standard, Size::Medium, Size::Large, Size::Giant];
    town.prepare_classes(sizes).unwrap();
    let (places, ..) = worldd::places::register(&mut town, &found);
    let fact = worldd::place_classes::PlaceClasses::of(&mut town, &found, &places);
    let frame = replica::pose::Frame {
        node: ground,
        slot: None,
    };
    let mut ends = 0;
    for size in sizes {
        let build = Build {
            size,
            ..Build::STANDARD
        };
        let surface = &town.surfaces_for(size).unwrap()[&ground];
        let body = surface
            .place_built(
                Id::new(Scope([0xc2; 16]), 1).unwrap(),
                frame,
                replica::pose::Vec3::new(-5_000_000, 0, -1_000_000),
                replica::pose::Quat::IDENTITY,
                build,
            )
            .expect("a body of the class west of the table");
        let view = town.view_for_size(size).unwrap();
        let reach = skills::form_runner::SIT_REACH + size.reach_more_mm() * 1000;
        for p in &places {
            let end = p.walk_end().unwrap();
            let planner = view
                .walk_end(p.floor, end, reach, None, None, None, Some(&body))
                .and_then(|(floor, to)| view.plan(&body, floor, to).map_err(|r| r.detail))
                .and_then(|legs| {
                    if legs.is_empty() {
                        Err("no route".into())
                    } else {
                        Ok(legs)
                    }
                });
            println!(
                "{} | slot {} | {}: planner {:?}, fact cannot {}",
                replica::world_model::show(p.thing),
                p.place.slot,
                size.name(),
                planner.as_ref().map(|legs| legs.len()),
                fact.cannot(p.thing, p.place.slot, size)
            );
            assert_eq!(
                fact.cannot(p.thing, p.place.slot, size),
                planner.is_err(),
                "the fact and the planner disagree on a {} body at {} slot {}",
                size.name(),
                replica::world_model::show(p.thing),
                p.place.slot
            );
            ends += usize::from(planner.is_ok());
        }
    }
    assert_eq!(
        ends,
        places.len() * sizes.len(),
        "every class reaches every place"
    );
    assert_eq!(fact.counts().0, 0, "no place is listed");
}

/// Every seat of the scene, the cake's standing place and the benches' four seats, holds a body of `size` rising.
fn every_seat_holds(size: Size) {
    let rows = rises(size);
    for (thing, slot, at) in &rows {
        println!("RISE {} | {thing} slot {slot} | {at:?}", size.name());
    }
    assert_eq!(rows.len(), 5, "the cake's place and four bench seats");
    let none: Vec<_> = rows.iter().filter(|r| r.2.is_none()).collect();
    assert!(
        none.is_empty(),
        "a {} body rises nowhere from {none:?}",
        size.name()
    );
}

#[test]
fn a_standard_body_rises_from_every_party_seat() {
    every_seat_holds(Size::Standard);
}

/// Before the fix: no seat (`None` at all five).
#[test]
fn a_medium_body_rises_from_every_party_seat() {
    every_seat_holds(Size::Medium);
}

/// Before the fix: no seat.
#[test]
fn a_large_body_rises_from_every_party_seat() {
    every_seat_holds(Size::Large);
}

/// Before the fix: no seat.
#[test]
fn a_giant_body_rises_from_every_party_seat() {
    every_seat_holds(Size::Giant);
}

/// The search's worst case (#6607 review): a giant at each seat with every point taken, so the rise looks along the
/// exit and all the way round. How many points it tries (each looked up on the class's ground), and how long it takes
/// here, printed; the count is the bound `sim::slots::rise_point_by` states.
#[test]
fn a_rise_that_finds_nothing_tries_a_bounded_number_of_points() {
    let size = Size::Giant;
    let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
    let text = party_facts();
    let mut found = Vec::new();
    entries(Path::new(&format!("{root}/content/kinds")), &mut found);
    let _ = import_eden::clear_stand_points(&import_eden::load(&text).unwrap(), &mut found);
    let texts: Vec<(String, String)> = found
        .iter()
        .map(|(k, e)| (k.clone(), e.to_json()))
        .collect();
    let im = import_eden::load_with(&text, &texts).unwrap();
    let ground = im.nodes["ground"];
    let header = import_eden::header(im.nodes["world"], &im.rules).unwrap();
    let next = im.tree.to_state().next;
    let mut town = sim::walk::town::Town::new(
        im.tree,
        ground,
        sim::links::Doors::new(header, im.rules, next),
    )
    .unwrap();
    town.prepare_classes([Size::Standard, size]).unwrap();
    let (places, ..) = worldd::places::register(&mut town, &found);
    let body = Id::new(Scope([0xc1; 16]), 1).unwrap();
    let build = Build {
        size,
        ..Build::STANDARD
    };
    let steps = sim::slots::rise_bound(build) / sim::slots::RISE_STEP;
    let most = steps + 1 + steps * (sim::slots::RISE_WAYS - 1);
    for p in &places {
        let floor = &town.surfaces_for(size).unwrap()[&p.floor];
        let tried = std::cell::Cell::new(0i64);
        let started = Instant::now();
        let frame = replica::pose::Frame {
            node: p.floor,
            slot: None,
        };
        // Each point is looked up on the ground as an untaken one is, then called taken.
        let r = sim::slots::rise_point(floor, p, body, build, &|q| {
            tried.set(tried.get() + 1);
            let _ = floor.place_built(body, frame, q, p.facing, build);
            true
        })
        .unwrap();
        println!(
            "SEARCH giant | slot {} | {} points | {} µs",
            p.place.slot,
            tried.get(),
            started.elapsed().as_micros()
        );
        assert_eq!(r, None);
        assert_eq!(tried.get(), most, "every point within the bound, once");
    }
}

// ---- Served ----

fn scratch(tag: &str) -> PathBuf {
    // Short: a Unix socket's path is at most 104 bytes on macOS.
    let d = std::env::temp_dir().join(format!("{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("a scratch folder");
    d
}

struct Served(Child);

impl Drop for Served {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// `worldd seed` from the facts `text` with the kind library as entries, one Soul born at `at` (`x,z` m), and a
/// catalogue of one preset of `class`, then `worldd serve`: the server, its socket's path and the Soul's body.
/// A served world of the scene `text` with `souls` Souls at `at`, bodies of `class` worn on request: the first Soul.
fn serve(
    d: &Path,
    text: &str,
    at: &str,
    class: &str,
    height: i64,
    souls: u32,
) -> (Served, PathBuf, Id) {
    let path = d.join("facts.json");
    std::fs::write(&path, text).unwrap();
    let root = format!("{}/../../..", env!("CARGO_MANIFEST_DIR"));
    let dir = d.join("w");
    let out = Command::new(env!("CARGO_BIN_EXE_worldd"))
        .args(["seed", "--facts"])
        .arg(&path)
        .arg("--dir")
        .arg(&dir)
        .args(["--entries", &format!("{root}/content/kinds")])
        .args(["--souls", &souls.to_string(), "--at", at])
        .output()
        .expect("seed runs");
    assert!(
        out.status.success(),
        "seed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    std::fs::write(
        dir.join("bodies.json"),
        format!(
            r#"{{"format":"souls/bodies/1","bodies":[{{"preset":"{class}","hash":"{}","size":"{class}","height":{height},"hover":0}}]}}"#,
            "66".repeat(32)
        ),
    )
    .unwrap();
    let meta = json::parse(&std::fs::read_to_string(dir.join("world.json")).unwrap()).unwrap();
    let scope: [u8; 16] = from_hex(meta.get("souls_scope").and_then(Json::str).unwrap())
        .unwrap()
        .try_into()
        .unwrap();
    let socket = d.join("s");
    let mut child = Command::new(env!("CARGO_BIN_EXE_worldd"))
        .args(["serve", "--dir"])
        .arg(&dir)
        .arg("--socket")
        .arg(&socket)
        .args(["--machine", "test-machine"])
        .env_remove("WORLDD_STORE")
        .env_remove("DIRECTORY_STORE_URL")
        .env_remove("SOULS_BACKUP_URL")
        .env_remove("SOULS_BACKUP_KEY_FILE")
        .stdout(Stdio::piped())
        .spawn_world()
        .expect("worldd serve starts");
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let served = Served(child);
    let mut line = String::new();
    while out.read_line(&mut line).unwrap() > 0 && !line.contains("listening ") {
        line.clear();
    }
    std::thread::spawn(move || for _ in out.lines().map_while(Result::ok) {});
    (served, socket, Id::new(Scope(scope), 1).unwrap())
}

fn connect(socket: &Path) -> UnixStream {
    let end = Instant::now() + Duration::from_secs(60);
    let s = loop {
        match UnixStream::connect(socket) {
            Ok(s) => break s,
            Err(_) if Instant::now() < end => std::thread::sleep(Duration::from_millis(50)),
            Err(e) => panic!("the socket: {e}"),
        }
    };
    s.set_read_timeout(Some(Duration::from_secs(120))).unwrap();
    s
}

fn int(v: i64) -> Value {
    u64::try_from(v).map_or_else(|_| Value::Nint(v.unsigned_abs() - 1), Value::Uint)
}

/// Sends one intent of `body`'s on the world's socket and reads its end: `Ok` done, or the refusal's name and words.
fn act(
    s: &mut UnixStream,
    lineage: Scope,
    body: Id,
    sequence: u64,
    verb: &str,
    target: Option<Id>,
    parameters: BTreeMap<u64, Value>,
) -> Result<(), String> {
    let i = Intent {
        actor: Actor::Soul(body),
        verb: Name::new(verb).unwrap(),
        target: target.map(Target::Node),
        parameters,
        sequence,
        basis: Version {
            lineage,
            zone: Id::new(lineage, 0).unwrap(),
            epoch: 1,
            sequence: 0,
        }
        .to_value(),
        expiry: answers::now() + 120_000_000,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body: None,
        reflex: false,
    };
    let bytes = encode(&i.to_value()).unwrap();
    s.write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
        .unwrap();
    s.write_all(&bytes).unwrap();
    loop {
        let mut len = [0u8; 4];
        s.read_exact(&mut len).expect("an answer");
        let mut frame = vec![0u8; u32::from_be_bytes(len) as usize];
        s.read_exact(&mut frame).unwrap();
        let Value::Map(mut f) = decode(&frame).unwrap().value else {
            panic!("a frame")
        };
        let Some(Value::Map(a)) = f.remove(&2) else {
            continue;
        };
        match (a.get(&3), a.get(&4)) {
            (Some(Value::Uint(1)), _) => return Ok(()),
            (Some(Value::Uint(2)), Some(Value::Text(t))) => {
                let words = match a.get(&8) {
                    Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
                    _ => String::new(),
                };
                return Err(format!("{} ({words})", t.as_str()));
            }
            _ => {}
        }
    }
}

/// One world of `class`: its Soul walks to a start west of the table, puts on its body, walks to an open point in it,
/// joins as a guest and leaves.
fn joins(class: &str, height: i64) -> Result<(), String> {
    let text = party_facts();
    let im = import_eden::load(&text).expect("the scene loads");
    let d = scratch(&format!("c6607{}", &class[..2]));
    let (served, socket, body) = serve(&d, &text, "-5,-1", class, height, 1);
    let lineage = im.nodes["world"].scope();
    let mut s = connect(&socket);
    let to = BTreeMap::from([(
        1,
        Value::Array(vec![int(-5_000_000), int(0), int(1_000_000)]),
    )]);
    let out = (|| {
        act(
            &mut s,
            lineage,
            body,
            1,
            "eden:walk",
            Some(im.nodes["ground"]),
            to,
        )
        .map_err(|e| format!("never at its start: {e}"))?;
        if class != "standard" {
            let words = BTreeMap::from([(
                worldd::words::WORDS,
                Value::Bytes(class.as_bytes().to_vec()),
            )]);
            let mut worn = Err(String::new());
            for n in 0..10 {
                std::thread::sleep(Duration::from_secs(1));
                worn = act(
                    &mut s,
                    lineage,
                    body,
                    2 + n,
                    skills::wear::VERB,
                    None,
                    BTreeMap::from([(1, Value::Map(words.clone()))]),
                );
                if !worn
                    .as_ref()
                    .is_err_and(|e| e.starts_with("body-change-stale"))
                {
                    break;
                }
            }
            worn.map_err(|e| format!("never in its body: {e}"))?;
        }
        // In its own body, a walk to an open point on the grass, 3.5 m on: it arrives (the walk is done, not refused).
        let open = BTreeMap::from([(
            1,
            Value::Array(vec![int(-5_000_000), int(0), int(4_500_000)]),
        )]);
        act(
            &mut s,
            lineage,
            body,
            15,
            "eden:walk",
            Some(im.nodes["ground"]),
            open,
        )
        .map_err(|e| format!("never at the open point: {e}"))?;
        // #6607's first criterion: it stops within the reach a standard body's walk gets (`skills::route::AT_GOAL`).
        let (_, pose, _) = last_row(&d.join("w"), |_| true)?;
        let (dx, dz) = (pose.position.x + 5_000_000, pose.position.z - 4_500_000);
        let off =
            (i128::from(dx) * i128::from(dx) + i128::from(dz) * i128::from(dz)).isqrt() as i64;
        println!("ARRIVE {class} | {off} µm from the open point");
        if off > skills::route::AT_GOAL {
            return Err(format!(
                "stopped {off} µm from the open point, past a standard body's {} µm",
                skills::route::AT_GOAL
            ));
        }
        act(
            &mut s,
            lineage,
            body,
            20,
            "eden:join_the_party",
            Some(im.nodes[TABLE]),
            BTreeMap::new(),
        )?;
        // Seated: its last row is held in a seat, sitting.
        last_row(&d.join("w"), |(_, pose, stance)| {
            pose.support == Support::Slot && *stance == Some(Stance::Sit)
        })
        .map_err(|e| format!("joined, but not seated: {e}"))?;
        // And rises from its seat again, on its class's ground.
        act(
            &mut s,
            lineage,
            body,
            21,
            "eden:leave_the_party",
            Some(im.nodes[TABLE]),
            BTreeMap::new(),
        )
        .map_err(|e| format!("seated, but never rose: {e}"))
    })();
    drop(served);
    let _ = std::fs::remove_dir_all(&d);
    out
}

/// A body's row in the log: the body, its pose and its stance in a seat.
type Row = (Id, Pose, Option<Stance>);

/// The latest of the bodies' last rows in the served world's log under `dir` that `ok` holds of (within 10 s). The
/// last rows when none holds.
fn last_row(dir: &Path, ok: impl Fn(&Row) -> bool) -> Result<Row, String> {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        let bytes = std::fs::read(dir.join("log")).map_err(|e| e.to_string())?;
        let parts = sim::log::recover(&bytes).map_err(|e| format!("{e:?}"))?;
        let mut last: Vec<Row> = Vec::new();
        for r in parts
            .records
            .into_iter()
            .filter(|r| !sim::recorder::is_input(r))
        {
            let Ok(p) = replica::effects::Part::read(&r) else {
                continue;
            };
            if let Some(Value::Array(rows)) = p.rest.get(&answers::BODIES) {
                for row in rows.iter().filter_map(worldd::bodies::read_row) {
                    last.retain(|r| r.0 != row.0);
                    last.push(row);
                }
            }
        }
        if let Some(row) = last.iter().rev().find(|r| ok(r)) {
            return Ok(*row);
        }
        if Instant::now() >= end {
            return Err(format!("the last rows: {last:?}"));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Before the fix the medium, large and giant guests were refused `place-no-stand-point`, as in the rehearsal.
#[test]
fn a_guest_of_every_class_joins_and_leaves_the_party() {
    let classes = [
        ("standard", 1_750),
        ("medium", 2_000),
        ("large", 2_500),
        ("giant", 5_000),
    ];
    let ends: Vec<Result<(), String>> = std::thread::scope(|sc| {
        let runs: Vec<_> = classes
            .iter()
            .map(|&(c, h)| sc.spawn(move || joins(c, h)))
            .collect();
        runs.into_iter().map(|r| r.join().unwrap()).collect()
    });
    let mut wrong = Vec::new();
    for ((class, _), end) in classes.iter().zip(&ends) {
        println!("JOIN {class} | {end:?}");
        if let Err(e) = end {
            wrong.push(format!("{class}: {e}"));
        }
    }
    assert!(wrong.is_empty(), "guests not seated:\n{}", wrong.join("\n"));
}

/// #7665: the party scene with a slab behind the west bench. The bench keeps its seats and loses its own solids, and the
/// table is one slab just behind those seats (x 1.46 m to 1.34 m west, z 1.92 m to 4.08 m). A large body's ground is
/// cut its own clearance round the slab: the seats' points lie in that cut, so no straight line from a seat's point
/// reaches the floor (nor does a climb out), while the floor in front holds a large body at each seat's stand point,
/// on its exit, 0.58 m from the seat's point.
fn nook_facts() -> String {
    let text = party_facts();
    let table = r#""pose":[0,0,3000,0],"world":[0,0,3000,0],"scale_ppm":1000000,"name":"party-table","entry":"eden:party","solids":[[-390,-1140,30,30,0,-1,714,0,0],[390,-1140,30,30,0,-1,714,0,0],[-390,1140,30,30,0,-1,714,0,0],[390,1140,30,30,0,-1,714,0,0],[0,0,60,1080,0,-1,714,0,0],[-390,1140,6,6,0,755,1755,0,0],[390,1140,6,6,0,755,1655,0,0],[390,-1140,6,6,0,755,1755,0,0]]"#;
    let slab = r#""pose":[-1400,0,3000,0],"world":[-1400,0,3000,0],"scale_ppm":1000000,"name":"party-table","entry":"eden:party","solids":[[0,0,60,1080,0,-1,714,0,0]]"#;
    let bench = r#""solids":[[-720,0,20,235,0,15,425,0,0],[720,0,20,235,0,15,425,0,0],[-720,-218,30,52,0,369,625,0,0],[-720,-262,30,52,0,615,871,0,0],[720,-218,30,52,0,369,625,0,0],[720,-262,30,52,0,615,871,0,0]],"slots":"#;
    assert_eq!(text.matches(table).count(), 1, "the party table");
    assert_eq!(text.matches(bench).count(), 2, "the two benches");
    text.replacen(table, slab, 1)
        .replacen(bench, r#""solids":[],"slots":"#, 1)
}

/// A walk of `who`'s on the ground to (`x`, `z`) µm, as `eden:walk` takes it.
fn walk_to(
    s: &mut UnixStream,
    lineage: Scope,
    ground: Id,
    who: Id,
    n: u64,
    x: i64,
    z: i64,
) -> Result<(), String> {
    let to = BTreeMap::from([(1, Value::Array(vec![int(x), int(0), int(z)]))]);
    act(s, lineage, who, n, "eden:walk", Some(ground), to)
}

/// #7665 (#7647's served case): in [`nook_facts`]'s scene a large guest joins the party and is seated, admitted
/// for a point on its seat's exit. A second Soul walks onto that exit, 250 mm out from that point, so every point on the
/// exit within the large body's bound is taken. The guest leaves: its rise is accepted, it stands beside the exit, within
/// its bound of the stand point and clear of the other Soul, and a walk away is accepted. Before (#7647): the rise
/// refused `off-surface`, and the walk away refused `resource-held`, seated for good.
#[test]
fn a_large_guest_whose_way_out_is_taken_rises_beside_it_and_walks_away() {
    let text = nook_facts();
    let im = import_eden::load(&text).expect("the scene loads");
    let d = scratch("c7665");
    let (served, socket, soul) = serve(&d, &text, "-5,-1", "large", 2_500, 2);
    let other = Id::new(soul.scope(), 2).unwrap();
    let lineage = im.nodes["world"].scope();
    let ground = im.nodes["ground"];
    let dir = d.join("w");
    let mut s = connect(&socket);
    let out = (|| {
        walk_to(&mut s, lineage, ground, soul, 1, -5_000_000, 1_000_000)
            .map_err(|e| format!("never at its start: {e}"))?;
        let words = BTreeMap::from([(worldd::words::WORDS, Value::Bytes(b"large".to_vec()))]);
        let mut worn = Err(String::new());
        for n in 0..10 {
            std::thread::sleep(Duration::from_secs(1));
            worn = act(
                &mut s,
                lineage,
                soul,
                2 + n,
                skills::wear::VERB,
                None,
                BTreeMap::from([(1, Value::Map(words.clone()))]),
            );
            if !worn
                .as_ref()
                .is_err_and(|e| e.starts_with("body-change-stale"))
            {
                break;
            }
        }
        worn.map_err(|e| format!("never in its body: {e}"))?;
        act(
            &mut s,
            lineage,
            soul,
            20,
            "eden:join_the_party",
            Some(im.nodes[TABLE]),
            BTreeMap::new(),
        )?;
        let (body, seated, _) = last_row(&dir, |(_, pose, stance)| {
            pose.support == Support::Slot && *stance == Some(Stance::Sit)
        })
        .map_err(|e| format!("joined, but not seated: {e}"))?;
        // Its seat's exit point for a large body, as the sit admitted it, and 250 mm on along the exit.
        let (town, places, names) = places_in(&text, Size::Large);
        let build = Build {
            size: Size::Large,
            ..Build::STANDARD
        };
        let p = places
            .iter()
            .find(|p| p.thing == seated.frame.node && Some(p.place.slot) == seated.frame.slot)
            .ok_or("seated in no registered seat")?;
        let floor = &town.surfaces_for(Size::Large).unwrap()[&p.floor];
        let (e, on_exit) = sim::slots::rise_point_by(floor, p, body, build, &|_| false)
            .unwrap()
            .ok_or("no rise point")?;
        if !on_exit {
            return Err(format!("admitted for a point off its exit: {e:?}"));
        }
        let stand = p.stand().unwrap();
        let (dx, dz) = (stand.x - p.point.x, stand.z - p.point.z);
        let len = (i128::from(dx).pow(2) + i128::from(dz).pow(2)).isqrt() as i64;
        let q = (e.x + dx * 250_000 / len, e.z + dz * 250_000 / len);
        println!(
            "SEAT {} slot {} | exit {:?} | the other to {q:?}",
            names[&p.thing],
            p.place.slot,
            (e.x, e.z)
        );
        walk_to(&mut s, lineage, ground, other, 1, q.0, q.1)
            .map_err(|e| format!("the other never there: {e}"))?;
        let near_q = |p: &Pose| {
            (i128::from(p.position.x - q.0).pow(2) + i128::from(p.position.z - q.1).pow(2)).isqrt()
                < 1_000_000
        };
        let (_, there, _) = last_row(&dir, |(b, pose, _)| *b != body && near_q(pose))?;
        let o = there.position;
        println!("OTHER at {:?}", (o.x, o.z));
        if let Err(e) = act(
            &mut s,
            lineage,
            soul,
            21,
            "eden:leave_the_party",
            Some(im.nodes[TABLE]),
            BTreeMap::new(),
        ) {
            let away = walk_to(&mut s, lineage, ground, soul, 22, -5_000_000, -1_000_000);
            return Err(format!(
                "seated, but never rose: {e}; a walk away then: {away:?}"
            ));
        }
        let (_, stood, _) = last_row(&dir, |(b, pose, _)| {
            *b == body && pose.support != Support::Slot
        })
        .map_err(|e| format!("rose, but not standing: {e}"))?;
        let b = stood.position;
        let from_stand =
            (i128::from(b.x - stand.x).pow(2) + i128::from(b.z - stand.z).pow(2)).isqrt() as i64;
        let from_other =
            (i128::from(b.x - o.x).pow(2) + i128::from(b.z - o.z).pow(2)).isqrt() as i64;
        println!(
            "ROSE to {:?}: {from_stand} µm from the stand point, {from_other} µm from the other",
            (b.x, b.z)
        );
        if from_stand > sim::slots::rise_bound(build) {
            return Err(format!("stood {from_stand} µm from the stand point"));
        }
        if from_other < sim::controller::LANDING_ROOM {
            return Err(format!("stood {from_other} µm from the other"));
        }
        walk_to(&mut s, lineage, ground, soul, 22, -5_000_000, -1_000_000)
            .map_err(|e| format!("rose, but never walked away: {e}"))
    })();
    drop(served);
    let _ = std::fs::remove_dir_all(&d);
    if let Err(e) = out {
        panic!("{e}");
    }
}

/// #8729: the party scene with two walls, 0.9 m apart, along the way to the cake's standing place (the host's: 1.6 m
/// short of the table's middle, `eden:party`'s `by_the_cake`), from 0.5 m south of the table's near end to 2.3 m
/// short of it. A standard body (radius 280 mm) walks between them; a large one (500 mm) has no ground there, nor within
/// its walk's reach of the cake's place (520 mm): the walls' outer faces are 650 mm off, the open end 1.9 m.
fn alcove_facts() -> String {
    let text = party_facts();
    let last = "[390,-1140,6,6,0,755,1755,0,0]]";
    assert_eq!(
        text.matches(last).count(),
        1,
        "the party table's last solid"
    );
    text.replacen(
        last,
        "[390,-1140,6,6,0,755,1755,0,0],[550,-2350,100,1150,0,-1,1500,0,0],[-550,-2350,100,1150,0,-1,1500,0,0]]",
        1,
    )
}

/// One world of `class` in [`alcove_facts`]'s scene: its Soul walks to a start west of the table, puts on its body and
/// asks to host the party (`eden:host_the_party`, a walk to the cake's place, then standing in it): the host's end, and
/// the classes the world's published place classes say cannot take the cake's place.
fn hosts(class: &str, height: i64) -> (Result<(), String>, Vec<String>) {
    let text = alcove_facts();
    let im = import_eden::load(&text).expect("the scene loads");
    let d = scratch(&format!("c8729{}", &class[..2]));
    let (served, socket, body) = serve(&d, &text, "-5,-1", class, height, 1);
    let lineage = im.nodes["world"].scope();
    let ground = im.nodes["ground"];
    let mut s = connect(&socket);
    let out = (|| {
        walk_to(&mut s, lineage, ground, body, 1, -5_000_000, 1_000_000)
            .map_err(|e| format!("never at its start: {e}"))?;
        if class != "standard" {
            let words = BTreeMap::from([(
                worldd::words::WORDS,
                Value::Bytes(class.as_bytes().to_vec()),
            )]);
            let mut worn = Err(String::new());
            for n in 0..10 {
                std::thread::sleep(Duration::from_secs(1));
                worn = act(
                    &mut s,
                    lineage,
                    body,
                    2 + n,
                    skills::wear::VERB,
                    None,
                    BTreeMap::from([(1, Value::Map(words.clone()))]),
                );
                if !worn
                    .as_ref()
                    .is_err_and(|e| e.starts_with("body-change-stale"))
                {
                    break;
                }
            }
            worn.map_err(|e| format!("never in its body: {e}"))?;
        }
        act(
            &mut s,
            lineage,
            body,
            20,
            "eden:host_the_party",
            Some(im.nodes[TABLE]),
            BTreeMap::new(),
        )?;
        last_row(&d.join("w"), |(_, pose, _)| pose.support == Support::Slot)
            .map(|_| ())
            .map_err(|e| format!("hosting, but not in the cake's place: {e}"))
    })();
    let fact = std::fs::read_to_string(d.join("w").join(worldd::place_classes::FILE))
        .ok()
        .and_then(|t| json::parse(&t).ok());
    let cannot = fact
        .as_ref()
        .and_then(|f| f.get("places"))
        .and_then(Json::arr)
        .into_iter()
        .flatten()
        .filter(|p| p.get("slot").and_then(Json::str) == Some("at_the_cake"))
        .filter_map(|p| p.get("cannot").and_then(Json::arr))
        .flatten()
        .filter_map(|c| c.str().map(str::to_owned))
        .collect();
    drop(served);
    let _ = std::fs::remove_dir_all(&d);
    (out, cannot)
}

/// #8729: a large body asking to host where no ground holds a large body within its walk's reach of the cake's place is
/// refused with the reason (its size: no place a large body can stand, though a standard one can) and a next step, as
/// the published place classes say (they name large for the place). A standard body hosts there. On main the large
/// body's walk was sent to the bare point, off its walk map, and refused "no route to … destination-gone".
#[test]
fn i8729_a_body_too_large_for_a_place_is_told_why_and_what_next() {
    let ((standard, std_cannot), (large, large_cannot)) = std::thread::scope(|sc| {
        let a = sc.spawn(|| hosts("standard", 1_750));
        let b = sc.spawn(|| hosts("large", 2_500));
        (a.join().unwrap(), b.join().unwrap())
    });
    println!("HOST standard | {standard:?} | cannot {std_cannot:?}");
    println!("HOST large | {large:?} | cannot {large_cannot:?}");
    standard.expect("a standard body hosts at the cake");
    assert!(std_cannot.is_empty(), "a standard body can take the place");
    assert_eq!(
        large_cannot,
        ["large"],
        "the place classes name large for the cake's place"
    );
    let e = large.expect_err("a large body has no place to stand at the cake");
    assert!(
        e.starts_with(sim::planner::NO_WAY),
        "refused as no way there: {e}"
    );
    for gone in ["destination-gone", "no route"] {
        assert!(!e.contains(gone), "not a missing route ({gone}): {e}");
    }
    for words in [
        "no place to stand within",
        "room for a standard body, not a large one",
        "next: another place a large body can use",
        "or a smaller body",
    ] {
        assert!(e.contains(words), "the refusal says \"{words}\": {e}");
    }
}

/// #9137: two tables with their own seats, 12 m apart, and a bench: Eden's card table for four at (-6, 3) m and its
/// shared meal for six at (6, 3) m, exported as [`party_facts`] is (`tools/playtest/join-once`'s `writeScene`) and put
/// on its ground.
fn turnover_facts() -> String {
    let text = party_facts();
    let two = include_str!("fixtures/turnover-tables.facts.json").trim();
    let start = text.find(r#""kinds":["#).unwrap();
    let end = text.find(r#","doors":"#).unwrap();
    format!(
        "{}{}{}",
        &text[..start],
        &two[1..two.len() - 1],
        &text[end..]
    )
}

/// Every event of the served world's log under `dir`: its name and the world time it was written at, µs, in log order.
fn events(dir: &Path) -> Vec<(String, i64)> {
    let bytes = std::fs::read(dir.join("log")).unwrap();
    let mut out = Vec::new();
    for r in sim::log::recover(&bytes).unwrap().records {
        if sim::recorder::is_input(&r) {
            continue;
        }
        let Ok(p) = replica::effects::Part::read(&r) else {
            continue;
        };
        for e in &p.effects {
            for ev in e.events.iter().flatten() {
                out.push((ev.name.as_str().to_owned(), e.envelope.at));
            }
        }
    }
    out
}

/// #9137: the seat turnover of a gathering, at the table `thing` of [`turnover_facts`] at (`x`, 3) m with `seats`
/// seats. One Soul more than it seats: all but one sit down (`join`), so it is full. Then, `seats` times, one seated
/// gets up (`leave`) and stands still where its rise left it, and the one without a seat joins, naming none: it is
/// given the freed one. Each is seated within 10 s of the leave, no sit waits on a body in its way, nobody is asked
/// to move, and the one who left has not moved.
fn turnover(
    thing: &str,
    x: i64,
    seats: u32,
    join: &str,
    leave: &str,
) -> Result<Vec<String>, String> {
    let text = turnover_facts();
    let im = import_eden::load(&text).expect("the scene loads");
    let d = scratch(&format!("c9137{seats}"));
    let at = format!("{},-2", x / 1_000_000);
    let (served, socket, first) = serve(&d, &text, &at, "standard", 1_750, seats + 1);
    let lineage = im.nodes["world"].scope();
    let (ground, table) = (im.nodes["ground"], im.nodes[thing]);
    let dir = d.join("w");
    let mut s = connect(&socket);
    let who = |k: u32| Id::new(first.scope(), u64::from(k) + 1).unwrap();
    // The first walk is that Soul's intent 1; every act after it is numbered on from here.
    let mut seq = 1;
    let mut said = Vec::new();
    let out = (|| {
        let mut act_of = |s: &mut UnixStream, k: u32, verb: &str| {
            seq += 1;
            act(s, lineage, who(k), seq, verb, Some(table), BTreeMap::new())
        };
        // Each Soul's body, by the seat it is first found in: the only one seated there that is nobody else's.
        let bodies = std::cell::RefCell::new(BTreeMap::<u32, Id>::new());
        let seated = |k: u32| {
            let mut bodies = bodies.borrow_mut();
            let (b, pose, _) = last_row(&dir, |(b, pose, stance)| {
                bodies
                    .get(&k)
                    .map_or(!bodies.values().any(|o| o == b), |own| own == b)
                    && pose.support == Support::Slot
                    && *stance == Some(Stance::Sit)
            })
            .map_err(|e| format!("{k} joined, but is not seated: {e}"))?;
            bodies.insert(k, b);
            Ok::<_, String>(pose.frame.slot)
        };
        for k in 0..seats {
            act_of(&mut s, k, join).map_err(|e| format!("{k} never sat down: {e}"))?;
            seated(k)?;
        }
        walk_to(
            &mut s,
            lineage,
            ground,
            who(seats),
            1,
            x - 2_600_000,
            500_000,
        )
        .map_err(|e| format!("the one without a seat never came near: {e}"))?;
        let mut next = seats;
        for k in 0..seats {
            let slot = seated(k)?;
            act_of(&mut s, k, leave).map_err(|e| format!("{k} never got up: {e}"))?;
            let body = bodies.borrow()[&k];
            let stood = || {
                last_row(&dir, |(r, pose, _)| {
                    *r == body && pose.support != Support::Slot
                })
                .map(|(_, pose, _)| (pose.position.x, pose.position.z))
                .map_err(|e| format!("{k} got up, but does not stand: {e}"))
            };
            let before = stood()?;
            act_of(&mut s, next, join)
                .map_err(|e| format!("{next} not seated in {slot:?}, {k} at {before:?}: {e}"))?;
            let given = seated(next)?;
            if given != slot {
                return Err(format!(
                    "{next} was given {given:?}, not the freed {slot:?}"
                ));
            }
            let after = stood()?;
            if after != before {
                return Err(format!("{k} moved from {before:?} to {after:?}"));
            }
            // The last two forms that ended are the leave and then the join.
            let ended: Vec<i64> = events(&dir)
                .iter()
                .filter(|e| e.0 == "souls:form-ended")
                .map(|e| e.1)
                .collect();
            let [.., left, sat] = ended[..] else {
                return Err(format!("{} forms ended", ended.len()));
            };
            let took = sat - left;
            said.push(format!(
                "slot {slot:?}: {k} left it and stands at {before:?}; {next} sat in it {} ms later",
                took / 1000
            ));
            if !(0..=10_000_000).contains(&took) {
                return Err(format!("{next} sat down {took} µs after {k} had left"));
            }
            next = k;
        }
        let asked = |n: &&(String, i64)| n.0.ends_with(":make-way") || n.0.ends_with("way-waits");
        match events(&dir).iter().filter(asked).count() {
            0 => Ok(()),
            n => Err(format!("{n} sits waited on a body in the way")),
        }
    })();
    drop(served);
    let _ = std::fs::remove_dir_all(&d);
    out.map_err(|e| format!("{thing}: {e}\n{}", said.join("\n")))
        .map(|()| said)
}

/// #9137: on the card gathering's main (19 Dec) the one who got up stood on its seat's stand point, and the next one's
/// join of that seat was refused `place-way-taken` for as long as it stood there.
#[test]
fn a_seat_left_at_a_full_table_is_taken_by_the_next_while_the_one_who_left_stands_still() {
    let tables = [
        ("e_5f056e19", -6_000_000, 4, "eden:sit_in", "eden:leave"),
        (
            "e_b859319b",
            6_000_000,
            6,
            "eden:join_diner",
            "eden:leave_diner",
        ),
    ];
    let ends: Vec<_> = std::thread::scope(|sc| {
        let runs: Vec<_> = tables
            .iter()
            .map(|&(t, x, n, join, leave)| sc.spawn(move || turnover(t, x, n, join, leave)))
            .collect();
        runs.into_iter().map(|r| r.join().unwrap()).collect()
    });
    let mut wrong = Vec::new();
    for end in ends {
        match end {
            Ok(said) => println!("TURNOVER\n{}", said.join("\n")),
            Err(e) => wrong.push(e),
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
