//! What a creator puts down from the library is there to be used: each kind that has places for a body, placed alone on
//! open ground by a creator's edit, flat and on a gentle slope, and one Soul takes a place of it by its short name. A
//! tennis court, a volleyball net, a tram stop, a balloon and a big wheel each stood as one solid box with their places
//! inside, and nobody could play, sit or ride. A house is gone into: each of its rooms in turn, on foot, and out again.
//! On a slope the floor of most houses lies higher over the ground, somewhere at its edge, than a body steps, and nobody gets in:
//! [`NEEDS_LEVEL_GROUND`] names those, and their rows on the slope are said, not counted, until all of one are used.
//!
//! By hand, on many cores, every place of every kind and every act one Soul with empty hands can ask for:
//! `LIBRARY_USE=every cargo test -p worldd --test edit_served -- library_use --ignored --nocapture` (or kinds by their
//! short names, `LIBRARY_USE=tennis_court,bed`; `LIBRARY_GROUND=flat` or `slope` for one of the grounds, `LIBRARY_HANDS` worlds at a time). Each row says `used`, `first`
//! (something else has to be done or held first) or `CANNOT`.
use super::creator_timed::{edit, on_ground};
use super::*;
use json::Value as J;

/// What a refusal by one of these names says: the act is there, and something comes first. Any other means that the
/// thing can't be used where it stands.
const FIRST: [&str; 13] = [
    "field_differs",
    "not_linked",
    "not_held",
    "not_holding_kind",
    "hands_full",
    "not-permitted",
    "place.none-free",
    "already_linked",
    "bad_input",
    "hand_not_empty",
    "slot_taken",
    "not_enough",
    "resource-held",
];
/// Kinds that are used in water: on open ground they are refused, rightly.
const IN_WATER: [&str; 1] = ["eden:narrowboat"];

/// The refusals that say so: there is no way there, or nowhere to stand by it. Any other failure on the slope counts.
const NO_WAY_ON: [&str; 2] = ["CANNOT souls:no-way ", "CANNOT place-no-ground "];
/// Kinds a body doesn't get into or onto where the ground falls 5 %: wide and flat below, they need level ground.
const NEEDS_LEVEL_GROUND: [&str; 16] = [
    "eden:bar",
    "eden:barn",
    "eden:cabin",
    "eden:cafe",
    "eden:chapel",
    "eden:church",
    "eden:corner_shop",
    "eden:cottage",
    "eden:hall",
    "eden:hall_audience_floor",
    "eden:house",
    "eden:lighthouse",
    "eden:mobile_home",
    "eden:roundhouse",
    "eden:shop",
    "eden:townhouse",
];

/// An act to ask for: its form, and the place it names.
type Ask = (String, Option<(String, String)>);

fn text<'a>(v: &'a J, key: &str) -> &'a str {
    v.get(key).and_then(J::str).unwrap_or("")
}

fn pairs<'a>(v: &'a J, key: &str) -> &'a [(String, J)] {
    v.get(key).and_then(J::obj).unwrap_or(&[])
}

/// Whether one Soul with empty hands can ask for `form`: it is started by an act and takes places alone.
fn alone(form: &J) -> bool {
    ["", "act"].contains(&text(form, "starts"))
        && pairs(form, "takes")
            .iter()
            .all(|(_, t)| text(t, "type") == "slot" || t.get("default").is_some())
}

/// The argument of `form` that takes place `slot` of the thing itself.
fn takes_place(form: &J, slot: &str) -> Option<String> {
    let own = |t: &J| {
        let listed = t.get("of").and_then(J::arr);
        let here = listed.is_none_or(|of| of.iter().any(|n| n.str() == Some(slot)));
        let this = match t.get("select") {
            Some(s) => text(s, "in") == "this",
            None => listed.is_some(),
        };
        text(t, "type") == "slot" && here && this
    };
    let takes = pairs(form, "takes").iter();
    takes.filter(|(_, t)| own(t)).map(|(k, _)| k.clone()).next()
}

/// The places of `entry` for a body, each with the first act that takes it.
fn places(entry: &J) -> Vec<Ask> {
    let bodies = pairs(entry, "slots").iter();
    let bodies = bodies.filter(|(_, s)| text(s, "admits") == "body");
    bodies
        .filter_map(|(slot, _)| {
            let forms = pairs(entry, "forms").iter().filter(|(_, f)| alone(f));
            let mut takers = forms.filter_map(|(k, f)| Some((k, takes_place(f, slot)?)));
            let (form, arg) = takers.next()?;
            Some((form.clone(), Some((arg, slot.clone()))))
        })
        .collect()
}

/// The rooms of the house `entry`, each with the act that goes there.
fn rooms(entry: &J) -> Vec<Ask> {
    let forms = pairs(entry, "forms").iter();
    let mut to_a_room = forms.filter_map(|(k, f)| {
        let takes = pairs(f, "takes");
        let (arg, _) = takes
            .first()
            .filter(|(_, t)| takes.len() == 1 && text(t, "type") == "part")?;
        Some((k.clone(), arg.clone()))
    });
    let to_a_room = to_a_room.find(|_| entry.get("building").is_some());
    let areas = pairs(entry, "areas").iter();
    to_a_room.map_or(Vec::new(), |(form, arg)| {
        areas
            .map(|(room, _)| (form.clone(), Some((arg.clone(), room.clone()))))
            .collect()
    })
}

/// Where the body of `soul` last stood in the frame of `thing`, if it stood on one of its floors or on what stands there.
fn stands_in(w: &Seeded, soul: Id, thing: Id) -> Option<Vec3> {
    let body = body_of(w, soul);
    let parts = logged_all(w);
    let rows = parts
        .iter()
        .filter_map(|p| match p.rest.get(&answers::BODIES) {
            Some(Value::Array(rows)) => Some(rows),
            _ => None,
        });
    let mut poses = rows.flatten().filter_map(worldd::bodies::read_row);
    let (_, pose, _) = poses.rfind(|(b, _, _)| *b == body)?;
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    let on = sim::ground::scene::xform_to(t, t.handle(pose.frame.node)?, t.handle(thing)?);
    on.ok()?.point(pose.position).ok()
}

/// Whether `at`, µm in the frame of the house `entry`, is in its room of area `area` (5 cm of a wall allowed), or
/// anywhere in it where the area is no room of it.
fn in_room(entry: &J, area: &str, at: Vec3) -> bool {
    let int = |v: &J| match v {
        J::Int(n) => i64::try_from(*n).unwrap() * 1_000,
        _ => panic!("a whole number of mm"),
    };
    let list = |v: &J, key: &str| v.get(key).and_then(J::arr).unwrap_or(&[]).to_vec();
    let rooms = entry
        .get("building")
        .map_or(Vec::new(), |b| list(b, "rooms"));
    let room = rooms
        .iter()
        .find(|r| text(r, "id").replace('-', "_") == area);
    room.is_none_or(|r| {
        let pose: Vec<i64> = list(r, "pose").iter().map(int).collect();
        let within = |axis: usize, p: i64| {
            let corners = list(r, "polygon");
            let side = corners.iter().map(|c| int(&c.arr().unwrap()[axis]));
            let (low, high) = side.fold((i64::MAX, i64::MIN), |(l, h), v| (l.min(v), h.max(v)));
            (low - 50_000..=high + 50_000).contains(&(p - pose[2 * axis]))
        };
        within(0, at.x) && within(1, at.z) && (at.y - pose[1]).abs() < 1_000_000
    })
}

/// The other acts of `entry` that one Soul with empty hands can ask for, in the entry's order.
fn other_acts(entry: &J) -> Vec<Ask> {
    let of_a_place = |f: &J| {
        let mut takes = pairs(f, "takes").iter();
        takes.any(|(_, t)| text(t, "type") == "slot")
    };
    let forms = pairs(entry, "forms").iter();
    forms
        .filter(|(_, f)| alone(f) && !of_a_place(f))
        .map(|(k, _)| (k.clone(), None))
        .collect()
}

/// The test world on terrain, as every world a creator makes has it: tiles 64 m a side, flat at 0, and from 64 m north
/// of the middle on rising `rise_mm` a tile.
fn on_terrain(facts: &str, rise_mm: i64) -> String {
    let num = |v: i64| J::Int(i128::from(v));
    let height = |tz: i64| i32::try_from((-1 - tz).max(0) * rise_mm).unwrap();
    let mut tiles = Vec::new();
    for tz in -6..=6 {
        let corners = [height(tz), height(tz), height(tz + 1), height(tz + 1)];
        let heights = b64(&corners.map(i32::to_le_bytes).concat());
        for tx in -6..=6 {
            tiles.push(J::Obj(vec![
                ("tx".into(), num(tx)),
                ("tz".into(), num(tz)),
                ("heights".into(), J::s(&heights)),
                ("classes".into(), J::s(&b64(&[0]))),
            ]));
        }
    }
    let ground = vec![("tileM".into(), num(64)), ("tiles".into(), J::Arr(tiles))];
    let mut facts = json::parse(facts).unwrap();
    let J::Obj(top) = &mut facts else {
        panic!("facts")
    };
    top.push(("ground".into(), J::Obj(ground)));
    facts.to_json()
}

/// The answer that ends the act, or none within `most`.
fn ends(hand: &mut Hand, most: Duration) -> Option<Got> {
    let by = Instant::now() + most;
    loop {
        let left = by.checked_duration_since(Instant::now())?;
        let left = left.max(Duration::from_millis(1));
        hand.s.set_read_timeout(Some(left)).unwrap();
        let read = std::panic::AssertUnwindSafe(|| socket_read(&mut hand.s));
        let got = std::panic::catch_unwind(read).ok()?;
        if got.kind != 3 {
            return Some(got);
        }
    }
}

/// A thing of `entry`'s kind placed alone, and each of `asks` asked of it: the act and what came of it, in words.
fn use_it(
    kind: &str,
    entry: &J,
    asks: &[Ask],
    entries: &Path,
    facts: &str,
) -> Vec<(String, String)> {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = scratch(&format!("use-{n}"));
    let w = seed_entries(&d, facts, 1, (0, -72), Some(entries));
    let (id, actor) = creator(0xc7);
    static_creator(&w, id);
    let socket = d.join("s");
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 180);
    let bounds = entry.get("geometry").and_then(|g| g.get("bounds_mm"));
    let deep = match bounds.and_then(J::arr).and_then(|b| b.get(2)) {
        Some(J::Int(n)) => i64::try_from(*n).unwrap(),
        _ => 1_000,
    };
    let at = -76_000 - deep / 2;
    let (full, height) = {
        let (copy, rules) = served_copy(&w);
        let start = format!("{kind}@");
        let full = rules.kinds.keys().find(|k| k.starts_with(&start));
        let full = full
            .unwrap_or_else(|| panic!("the kind {kind}"))
            .to_string();
        let terrain = sim::ground::scene::Terrain::of(copy.tree(), w.ground).unwrap();
        (
            full,
            terrain
                .and_then(|t| t.height_at(0, at * 1_000))
                .unwrap_or(0),
        )
    };
    let mut op = on_ground(&w, 1, &full, 0, at, BTreeMap::new());
    if let Op::Place { at, .. } = &mut op {
        at.position.y = height;
    }
    let mut world = connect_socket(&socket);
    let put = edit(&w, &mut world, actor, &mut 0, &mut 0, vec![op]);
    if put.kind != 1 {
        return vec![(
            "placed".into(),
            format!("CANNOT {} {}", put.reason, put.detail),
        )];
    }
    let thing = put.names[&1];
    let mut hand = Hand::new(&socket, &w, w.souls[0]);
    hand.walk_to(w.ground, v3(0, 0, -73_500_000));
    let _ = ends(&mut hand, Duration::from_secs(30));
    let mut ask = |form: &str, place: Option<&(String, String)>| {
        let bytes = |s: &str| Value::Bytes(s.as_bytes().to_vec());
        let args = place.map(|(k, v)| {
            (
                1,
                Value::Array(vec![Value::Array(vec![bytes(k), bytes(v)])]),
            )
        });
        hand.send(&format!("eden:{form}"), thing, args.into_iter().collect());
        ends(&mut hand, Duration::from_secs(90))
    };
    let mut came = Vec::new();
    for (form, place) in asks {
        let room = place.as_ref().map(|(_, p)| p.as_str());
        let room = room.filter(|p| entry.get("areas").is_some_and(|a| a.get(p).is_some()));
        // A room is gone to, or nobody can: nothing comes first, and a walk there ends.
        let house = room.is_some() && entry.get("building").is_some();
        let name = place
            .as_ref()
            .map_or(form.clone(), |(_, p)| format!("{form} {p}"));
        let mut before = String::new();
        let mut got = ask(form, place.as_ref());
        // What the refusal says to do first, when that is another act of the thing (a tent is opened) or a wait (a
        // carousel's cabins are away).
        for _ in 0..4 {
            let Some(g) = got.as_ref().filter(|g| g.kind == 2) else {
                break;
            };
            let next = g.detail.rsplit("next: ").next().unwrap_or("");
            let word = next.split([' ', ',', ';', ':']).next().unwrap_or("");
            let wait = next
                .strip_prefix("wait ")
                .and_then(|n| n.split(' ').next()?.parse().ok());
            if let Some(wait) = wait {
                std::thread::sleep(Duration::from_secs(1 + std::cmp::min(wait, 90)));
            } else if word != form && entry.get("forms").and_then(|f| f.get(word)).is_some() {
                before = format!("{before}after {word}: ");
                if ask(word, None).is_none_or(|g| g.kind != 1) {
                    break;
                }
            } else {
                break;
            }
            got = ask(form, place.as_ref());
        }
        let Some(got) = got else {
            // Still at it: its answer would be read for the next act's.
            let word = if house { "CANNOT end" } else { "used" };
            came.push((name, format!("{word} {before}(still at it after 90 s)")));
            break;
        };
        // The walk is all a house's act does: it is judged by where the Soul stands.
        let there = room.is_none_or(|p| {
            !house || stands_in(&w, w.souls[0], thing).is_some_and(|at| in_room(entry, p, at))
        });
        let word = match got.kind {
            1 if !there => "CANNOT not in that room, though answered done",
            1 => "used",
            _ if !house
                && (FIRST.contains(&got.reason.as_str())
                    || got.reason.starts_with("boarding-")) =>
            {
                "first"
            }
            _ => "CANNOT",
        };
        came.push((
            name,
            format!("{word} {before}{} {}", got.reason, got.detail),
        ));
    }
    if entry.get("building").is_some() {
        hand.walk_to(w.ground, v3(0, 0, -73_500_000));
        let out = ends(&mut hand, Duration::from_secs(90));
        let word = match out {
            Some(g) if g.kind == 1 && stands_in(&w, w.souls[0], thing).is_none() => "used".into(),
            Some(g) => format!("CANNOT {} {}", g.reason, g.detail),
            None => "CANNOT no answer in 90 s".into(),
        };
        came.push(("out again".into(), word));
    }
    drop(s);
    let _ = std::fs::remove_dir_all(&d);
    came
}

#[test]
#[ignore = "nightly: a served world for each of about a hundred kinds, twice"]
fn every_kind_with_places_is_used_where_a_creator_puts_it() {
    let asked = std::env::var("LIBRARY_USE").unwrap_or_default();
    let hands: usize = std::env::var("LIBRARY_HANDS").map_or(4, |n| n.parse().unwrap());
    let named: Vec<&str> = asked
        .split(',')
        .filter(|k| !["", "every"].contains(k))
        .collect();
    let d = scratch("library-use");
    let flat = d.join("entries");
    std::fs::create_dir_all(&flat).unwrap();
    let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let (mut folders, mut kinds) = (vec![content], BTreeMap::new());
    while let Some(folder) = folders.pop() {
        for f in std::fs::read_dir(&folder).unwrap() {
            let p = f.unwrap().path();
            if p.is_dir() {
                folders.push(p);
            } else if p.extension().is_some_and(|e| e == "json") {
                let entry = json::parse(&std::fs::read_to_string(&p).unwrap()).unwrap();
                let kind = text(&entry, "kind").to_owned();
                std::fs::copy(&p, flat.join(format!("{}.json", kind.replace(':', ".")))).unwrap();
                if text(&entry, "owner") == "thing" {
                    kinds.insert(kind, entry);
                }
            }
        }
    }
    let mut todo: Vec<(&str, &J, Vec<Ask>)> = Vec::new();
    let mut without = Vec::new();
    // Kinds of which one place alone is asked for: that it is used says nothing of the others.
    let mut in_part = Vec::new();
    // Houses whose rooms no act goes to.
    let mut no_way_to = Vec::new();
    for (kind, entry) in &kinds {
        let plain = kind.rsplit(':').next().unwrap();
        if !named.is_empty() && !named.contains(&plain) {
            continue;
        }
        let (mut places, acts, rooms) = (places(entry), other_acts(entry), rooms(entry));
        let built = entry.get("building").and_then(|b| b.get("rooms"));
        if rooms.is_empty() && built.and_then(J::arr).is_some_and(|r| !r.is_empty()) {
            no_way_to.push(plain);
        }
        if places.is_empty() && acts.is_empty() && rooms.is_empty() {
            without.push(plain);
        }
        if asked.is_empty() {
            if places.len() > 1 && rooms.is_empty() {
                in_part.push(kind.as_str());
            }
            places.truncate(1);
        } else if !acts.is_empty() {
            todo.push((kind, entry, acts));
        }
        if !rooms.is_empty() {
            todo.push((kind, entry, rooms));
        }
        todo.extend(places.into_iter().map(|p| (kind.as_str(), entry, vec![p])));
    }
    println!(
        "{} kinds, {} worlds on each ground; {} kinds have no act for one Soul with empty hands: {}",
        kinds.len(),
        todo.len(),
        without.len(),
        without.join(" ")
    );
    assert!(
        no_way_to.is_empty(),
        "houses with rooms, and no act that goes to one: {}",
        no_way_to.join(" ")
    );
    let facts = testworld::generate(1, 0).unwrap().text;
    // `LIBRARY_RISE`: another slope than 5 %, mm for each 64 m.
    let rise = std::env::var("LIBRARY_RISE")
        .ok()
        .map_or(3_200, |v| v.parse().unwrap());
    let grounds = [
        ("flat", on_terrain(&facts, 0)),
        ("slope", on_terrain(&facts, rise)),
    ];
    let only = std::env::var("LIBRARY_GROUND").unwrap_or_default();
    let grounds: Vec<_> = grounds
        .iter()
        .filter(|g| only.is_empty() || g.0 == only)
        .collect();
    let jobs: Vec<_> = grounds
        .iter()
        .flat_map(|g| todo.iter().map(move |t| (g, t)))
        .collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let cannot = std::sync::Mutex::new(Vec::new());
    // Of the kinds that need level ground, those asked for on the slope, and whether something of each failed there.
    let shut = std::sync::Mutex::new(BTreeMap::new());
    std::thread::scope(|scope| {
        for _ in 0..hands {
            scope.spawn(|| {
                while let Some(((ground, facts), (kind, entry, asks))) =
                    jobs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    let run = || use_it(kind, entry, asks, &flat, facts);
                    let came = std::panic::catch_unwind(std::panic::AssertUnwindSafe(run));
                    let came = came.unwrap_or_else(|why| {
                        let why = why.downcast_ref::<String>().cloned().unwrap_or_default();
                        vec![(
                            "world".into(),
                            format!("CANNOT broke {}", why.replace('\n', " ")),
                        )]
                    });
                    for (act, came) in came {
                        let row = format!("USE\t{ground}\t{kind}\t{act}\t{came}");
                        println!("{row}");
                        let failed = came.starts_with("CANNOT");
                        let level = *ground == "slope"
                            && NEEDS_LEVEL_GROUND.contains(kind)
                            && act != "out again"
                            && (!failed || NO_WAY_ON.iter().any(|n| came.starts_with(n)));
                        if level {
                            *shut.lock().unwrap().entry(*kind).or_insert(false) |= failed;
                        } else if failed && !IN_WATER.contains(kind) {
                            cannot.lock().unwrap().push(row);
                        }
                    }
                }
            });
        }
    });
    let cannot = cannot.into_inner().unwrap();
    assert!(cannot.is_empty(), "nobody can use:\n{}", cannot.join("\n"));
    let shut = shut.into_inner().unwrap();
    if named.is_empty() && only != "flat" {
        for k in NEEDS_LEVEL_GROUND {
            assert!(
                shut.contains_key(k),
                "{k} needs level ground, and was never asked for"
            );
        }
    }
    let whole: Vec<_> = shut
        .iter()
        .filter(|(kind, failed)| !**failed && !in_part.contains(*kind))
        .map(|(k, _)| *k)
        .collect();
    assert!(
        whole.is_empty(),
        "used on the slope too now; take it off NEEDS_LEVEL_GROUND: {}",
        whole.join(" ")
    );
}
