//! #10440: every number a kind may have, at the most and at the least a world takes, one at a time. The numbers are those
//! of the shipped kinds (`content/kinds`, every file) and of [`MORE`]; together they have every number with a unit that the
//! entry check knows (`tools/entry/format.mjs`). For each, the kind it is in is defined with it as far up and as far down
//! as a new definition may have it; then what the world works out from it on its clock is worked out (where its members
//! stand, how its timed amounts run), and a thing of it stands in a world where two Souls do every act of it. Each act
//! works or is refused with a reason.
//!
//! What only a page draws (`looks`, `card`, `text`, `howtos`) is not here. A ride's and a vehicle's own numbers, which no
//! creator's kind has, are in `sim::courses::lines`' tests.
//!
//! `cargo test -p worldd --test acts entry_limits -- --nocapture`.
use super::*;
use replica::kinds::defined;

/// Kinds with the numbers that no shipped kind has: one that walks about, and one with a role's own time and a place got
/// onto from the other side.
const MORE: [&str; 2] = [
    r#"{"format": "souls-entry/1", "kind": "test:circle", "owner": "thing", "geometry": {"bounds_mm": [430, 330, 370]},
      "motion": {"how": "fixed"}, "loose": {"ever": true},
      "roams": {"within_mm": 4000, "speed_mm_s": 250, "hurry_mm_s": 600, "rest_us": [3000000, 9000000]}}"#,
    r#"{"format": "souls-entry/1", "kind": "test:circle", "owner": "thing", "geometry": {"bounds_mm": [3000, 400, 3000]},
      "points": {"by": {"role": "stand", "at_mm": [900, 0, 0], "yaw_mdeg": 0}},
      "slots": {"bed": {"admits": "body", "posture": "lie", "most": 1, "at_mm": [0, 400, 0], "stand": "by", "approach_mdeg": 180000}},
      "links": {"guest": {"n": 1, "from": "body", "most": 6, "within_mm": 5000, "audience": {"rule": "everyone"}}},
      "roles": {"lasts_s": 90, "guest": {"need": "optional", "places": {"in": "here", "within_mm": 3000, "shape": "rows", "apart_mm": 900, "row_mm": 1200}}},
      "forms": {"join": {"who": "anyone", "starts": "act", "effects": [{"change": "link", "link": "guest", "from": "actor", "event": "joined"}]}}}"#,
];
/// The sections only a page reads.
const DRAWN: [&str; 4] = ["looks", "card", "text", "howtos"];
/// The sections no creator's kind has: a building's rooms, and what goes by itself or is driven.
const OWN: [&str; 3] = ["building", "ride", "vehicle"];
/// The sections whose keys are the author's own names.
const NAMED: [&str; 8] = [
    "state", "links", "points", "slots", "children", "forms", "roles", "areas",
];

/// A number of an entry: where it is, where it is with the author's names left out, and the most of its unit.
#[derive(Clone)]
struct Number {
    path: Vec<String>,
    kind: String,
    key: String,
    most: i128,
}

/// The numbers of `v`, which stands at `path`.
fn numbers(v: &Json, path: &mut Vec<String>, (key, step): (&str, bool), out: &mut Vec<Number>) {
    let mut under = |k: String, v: &Json, at: (&str, bool)| {
        path.push(k);
        numbers(v, path, at, out);
        path.pop();
    };
    match v {
        Json::Int(_) => {
            let named = |i: usize| {
                i == 1 && NAMED.contains(&path[0].as_str()) || i == 3 && path[2] == "takes"
            };
            let kind = path.iter().enumerate().map(|(i, k)| match k {
                _ if named(i) => "*",
                k if k.parse::<usize>().is_ok() => "[]",
                k => k.as_str(),
            });
            let kind = kind.collect::<Vec<_>>().join(".");
            out.push(Number {
                path: path.clone(),
                kind,
                key: key.to_owned(),
                most: defined::most_of(key, step).0,
            });
        }
        Json::Arr(a) => {
            for (i, v) in a.iter().enumerate() {
                under(i.to_string(), v, (key, step));
            }
        }
        Json::Obj(o) => {
            let step = v.get("step").is_some();
            for (k, v) in o {
                under(k.clone(), v, (k, step));
            }
        }
        _ => {}
    }
}

/// `entry` with the number at `path` as `n`.
fn with(entry: &Json, path: &[String], n: i128) -> Json {
    let mut out = entry.clone();
    *at_mut(&mut out, path) = Json::Int(n);
    out
}

fn at_mut<'a>(v: &'a mut Json, path: &[String]) -> &'a mut Json {
    path.iter().fold(v, |v, k| match v {
        Json::Arr(a) => &mut a[k.parse::<usize>().unwrap()],
        Json::Obj(o) => &mut o.iter_mut().find(|(n, _)| n == k).unwrap().1,
        _ => panic!("{k} is in something"),
    })
}

/// Whether a creator may define `entry`, as an edit's check asks it (`definitions_form_checked`).
fn taken(entry: &Json) -> bool {
    let text = entry.to_json();
    let Ok(d) = defined::read_new(text.as_bytes(), &|_| false) else {
        return false;
    };
    worldd::activity_kinds::activity_kinds(&[(CIRCLE.to_owned(), d.entry.clone())]).is_ok()
        && skills::form_runner::check(&d.entry).is_ok()
}

/// The farthest from `from`, which is taken, toward `to` that the number at `path` may be: every check of a number is a
/// range, so what is between two that are taken is.
fn farthest(entry: &Json, path: &[String], from: i128, to: i128) -> i128 {
    let ok = |n: i128| taken(&with(entry, path, n));
    if ok(to) {
        return to;
    }
    let (mut good, mut bad) = (from, to);
    while (good - bad).abs() > 1 {
        let mid = (good + bad) / 2;
        match ok(mid) {
            true => good = mid,
            false => bad = mid,
        }
    }
    good
}

/// What the world works out from `entry` for whoever is at a thing of it: where the members of each role that stand in a
/// shape stand, up to thirty of them, on the ground at `at`, and what each timed amount is now, in a day and in a year.
fn worked_out(entry: &Json, at: Vec3) {
    use sim::activity::places::{Frame as Stand, in_shapes};
    use sim::timed::field_of;
    let kinds = worldd::activity_kinds::activity_kinds(&[(CIRCLE.to_owned(), entry.clone())]);
    for kind in kinds.expect("an activity") {
        for role in &kind.roles {
            for n in 1..=30 {
                let members = vec![(Some(&role.name), Some(role)); n];
                let stand = Stand {
                    origin: at,
                    yaw: 123_456,
                };
                for (p, yaw) in in_shapes(&members, &[]).into_iter().flatten() {
                    let _ = stand.place(p, yaw);
                }
                for (p, yaw) in &role.stands {
                    let _ = stand.place(*p, *yaw);
                }
            }
        }
    }
    for (name, def) in entry.get("state").and_then(Json::obj).unwrap_or(&[]) {
        let Ok(f) = field_of(entry, name) else {
            continue;
        };
        let of = |k: &str| match def.get("default").and_then(|d| d.get(k)) {
            Some(Json::Int(n)) => i64::try_from(*n).unwrap(),
            _ => 0,
        };
        let t = replica::timed::Timed {
            value: of("value"),
            per_s: of("per_s"),
            set_us: of("set_us"),
        };
        for later in [0, 86_400_000_000, 31_536_000_000_000] {
            let _ = t.at(f.bounds, t.set_us.saturating_add(later));
        }
    }
}

/// The places `entry` gives a body at the thing, on the ground `floor`: each slot for one with a point it is got onto
/// from, as a served world registers it.
fn body_places(entry: &Json, floor: Id) -> Vec<sim::slots::PlaceAt> {
    let int = |v: Option<&Json>| match v {
        Some(Json::Int(n)) => i64::try_from(*n).ok(),
        _ => None,
    };
    let um = |v: Option<&Json>| {
        let a = v?.arr()?;
        let mm = |k: usize| Some(int(a.get(k))? * 1_000);
        Some(Vec3::new(mm(0)?, mm(1)?, mm(2)?))
    };
    let at = circle_at();
    let place = |(slot, d): (u64, &Json)| {
        if d.get("admits").and_then(Json::str) != Some("body") {
            return None;
        }
        let by = d.get("stand").and_then(Json::str)?;
        let (its, stand) = (
            um(d.get("at_mm"))?,
            um(entry.get("points")?.get(by)?.get("at_mm"))?,
        );
        let facing = Quat::from_yaw_mdeg(int(d.get("yaw_mdeg")).unwrap_or(0)).ok()?;
        let [w, x, y, z] = facing.parts();
        let back = Quat::new(w, -x, -y, -z).or_else(|_| Quat::new(-w, x, y, z));
        let off = Vec3::new(stand.x - its.x, 0, stand.z - its.z);
        let off = back.ok()?.rotate(off).ok()?;
        Some(sim::slots::PlaceAt {
            thing: circle(),
            place: replica::moves::Place {
                slot,
                height: its.y,
                stand: [off.x, off.z],
            },
            point: Vec3::new(at.x + its.x, its.y, at.z + its.z),
            facing,
            floor,
            more: Vec::new(),
            turns: Vec::new(),
            yaw: 0,
        })
    };
    let slots = entry.get("slots").and_then(Json::obj).unwrap_or(&[]);
    (1..)
        .zip(slots.iter().map(|(_, d)| d))
        .filter_map(place)
        .collect()
}

/// A thing of kind `entry` on the open ground with two Souls by it, who do each act of it, `first` before the others: the
/// world answers each.
fn used(entry: &Json, first: Option<&str>, what: &str) {
    let Json::Obj(mut kinds) = entries() else {
        unreachable!()
    };
    for (kind, e) in &mut kinds {
        if kind == CIRCLE {
            *e = entry.clone();
        }
    }
    let near = |dx: i64| Vec3::new(circle_at().x + dx, 0, circle_at().z - 1_500_000);
    let g = ground();
    let built = world_of(
        zone_place(),
        vec![
            create(g, OPEN_GROUND, zone_place(), Vec3::ZERO),
            create(circle(), CIRCLE, g, circle_at()),
            create(w1(), WALKER, g, near(-600_000)),
            create(w2(), WALKER, g, near(600_000)),
        ],
    );
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.lockstep = true;
    let of = entry.clone();
    cfg.bodies = Some(Box::new(move |_: &worldd::bodies::Placed| {
        let (town, g) = town();
        let mut b = bodies_on(town, g, [(g, near(-600_000)), (g, near(600_000))])?;
        for place in body_places(&of, g) {
            // One the ground can't have is refused by name, as a start that leaves it out.
            let _ = b.add_place(place);
        }
        Ok(b)
    }));
    cfg.engine = Some((tree_rules(), Vec::new()));
    let rules = Rules {
        kinds: Json::Obj(kinds).into(),
        moves: Json::Obj(Vec::new()),
    };
    let world = answers::start(built, rules, Mem::with(Vec::new()), cfg)
        .unwrap_or_else(|e| panic!("{what}: the world does not start: {e:?}"));
    let forms = entry.get("forms").and_then(Json::obj).unwrap_or(&[]);
    let mut acts: Vec<&str> = forms
        .iter()
        .filter(|(_, f)| f.get("starts").and_then(Json::str) == Some("act"))
        .map(|(n, _)| n.as_str())
        .collect();
    acts.sort_by_key(|n| Some(*n) != first);
    acts.truncate(6);
    let (tx, rx) = std::sync::mpsc::channel();
    let mut tick = 1;
    for (k, act) in acts.iter().enumerate() {
        for who in [w1(), w2()] {
            let verb = format!("test:{act}");
            let on = Some(circle());
            let bytes = intent_bytes(who, k as u64 + 1, &verb, on, BTreeMap::new());
            world
                .events
                .send(answers::Event::ArrivalAt {
                    tick,
                    bytes,
                    reply: tx.clone(),
                })
                .unwrap_or_else(|_| panic!("{what}: no answer from {act} on"));
            tick += 20;
        }
    }
    let (done, ran) = std::sync::mpsc::channel();
    let to = tick + 40;
    let sent = world.events.send(answers::Event::RunTo { tick: to, done });
    assert!(sent.is_ok(), "{what}: no answer");
    assert!(
        ran.recv_timeout(Duration::from_secs(120)).is_ok(),
        "{what}: no answer to {acts:?}"
    );
    drop(tx);
    let answers = rx
        .try_iter()
        .filter(|f| answers::progress_of(f).is_none())
        .count();
    println!("{what}: {} acts sent, {answers} answered", acts.len() * 2);
    world.stop();
}

/// Every shipped kind, named as the thing the test places is, and [`MORE`].
fn shipped() -> Vec<Json> {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            match p.is_dir() {
                true => walk(&p, out),
                false if p.extension().is_some_and(|x| x == "json") => out.push(p),
                false => {}
            }
        }
    }
    let mut files = Vec::new();
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds");
    walk(std::path::Path::new(dir), &mut files);
    files.sort();
    let read = |p: &std::path::PathBuf| std::fs::read_to_string(p).unwrap();
    let texts = files.iter().map(read).chain(MORE.map(str::to_owned));
    let mut out = Vec::new();
    for text in texts {
        let mut e = parse(&text).unwrap();
        let Json::Obj(o) = &mut e else { continue };
        let Some((_, kind)) = o.iter_mut().find(|(k, _)| k == "kind") else {
            continue;
        };
        *kind = Json::s(CIRCLE);
        o.retain(|(k, _)| !DRAWN.contains(&k.as_str()));
        out.push(e);
    }
    assert!(out.len() > 400, "{} kinds", out.len());
    out
}

#[test]
fn every_number_of_a_kind_at_its_most_and_at_its_least_works_or_is_refused() {
    let kinds = shipped();
    // Each number once, in the shortest kind a creator may define that has it.
    let mut cases: BTreeMap<String, (usize, &Json, Number)> = BTreeMap::new();
    let (mut keys, mut seen) = (BTreeSet::new(), BTreeSet::new());
    for e in &kinds {
        let mut all = Vec::new();
        numbers(e, &mut Vec::new(), ("", false), &mut all);
        let size = e.to_json().len();
        let mut may = None;
        for n in all {
            keys.insert(n.key.clone());
            if OWN.contains(&n.path[0].as_str()) {
                continue;
            }
            seen.insert(n.kind.clone());
            let best = cases.get(&n.kind).is_none_or(|(s, ..)| size < *s);
            if best && *may.get_or_insert_with(|| taken(e)) {
                cases.insert(n.kind.clone(), (size, e, n));
            }
        }
    }
    // The entry check's own words: every number with a unit it knows is in one of the kinds read here.
    let check = include_str!("../../../../../tools/entry/format.mjs");
    let word = |w: &str| w.chars().all(|c| c.is_ascii_lowercase() || c == '_');
    let units = ["_mm", "_mm_s", "_us", "_ms", "_mdeg"];
    for w in check.split('\'').filter(|w| word(w) && !w.starts_with('_')) {
        let unit = units.iter().any(|u| w.ends_with(u)) || ["us", "lasts_s", "for_s"].contains(&w);
        assert!(!unit || keys.contains(w), "no kind here has a {w}");
    }
    let left: Vec<_> = seen.iter().filter(|k| !cases.contains_key(*k)).collect();
    println!(
        "{} numbers; only in kinds no creator may define: {left:?}",
        cases.len()
    );
    assert!(cases.len() > 60, "{} numbers", cases.len());
    for (kind, (_, e, n)) in &cases {
        let Json::Int(now) = *at_mut(&mut (*e).clone(), &n.path) else {
            unreachable!()
        };
        let first = (n.path[0] == "forms").then(|| n.path[1].as_str());
        let mut was = BTreeSet::new();
        for to in [n.most, -n.most] {
            let n = farthest(e, &n.path, now, to).min(n.most);
            if was.insert(n) {
                let what = format!("{kind} = {n}");
                let entry = with(e, &cases[kind].2.path, n);
                worked_out(&entry, circle_at());
                used(&entry, first, &what);
            }
        }
    }
}

/// Two places of one thing, each at the end of the range: the grips of every load the shipped kinds have, side by side
/// there. It is a load, or it is refused with a reason.
#[test]
fn grips_at_the_end_of_the_range_make_a_load_or_are_refused() {
    use sim::activity::carry::Load;
    let mut defined = 0;
    for e in shipped() {
        if !taken(&e) || Load::of(&e).is_err() {
            continue;
        }
        let mut all = Vec::new();
        numbers(&e, &mut Vec::new(), ("", false), &mut all);
        let role = |name: &str| e.get("points")?.get(name)?.get("role")?.str();
        all.retain(|n| {
            n.path[0] == "points" && n.path[2] == "at_mm" && role(&n.path[1]) == Some("grip")
        });
        for side in [1, -1] {
            let mut far = e.clone();
            for (k, n) in (0..).zip(&all) {
                *at_mut(&mut far, &n.path) = Json::Int(side * (n.most - k));
            }
            defined += usize::from(taken(&far));
            let _ = Load::of(&far);
        }
    }
    assert!(defined > 0, "none may be defined");
}
