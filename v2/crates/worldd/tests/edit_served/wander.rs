//! Wandering on a thing's own ground (#12300), in a served world with the shipped entries: a Soul told to wander really
//! covers ground there, stays on the thing and ends `done`; so do several at once, and nobody is left shut in. A wander
//! dropped half way is over at once, and the next one goes its whole way.
//! `cargo test -p worldd --test edit_served wander -- --nocapture`.

use super::*;

/// Where the thing stands, µm: on the open square, nothing else near.
const AT: [i64; 2] = [10 * M, 5 * M];
const SECOND: i64 = 1_000_000;
/// How far off its edge one may step to make way for another, µm.
const ASIDE: i64 = 300_000;

/// A thing one wanders on, an area as a creator lays one: its entry's file and name, its half width and half depth in µm,
/// and whether two beds stand on it with a way a metre wide between them.
struct Ground {
    file: &'static str,
    entry: &'static str,
    half: [i64; 2],
    beds: bool,
}

const LAWN: Ground = Ground {
    file: "floors/lawn.json",
    entry: "eden:lawn",
    half: [10 * M, 10 * M],
    beds: false,
};

/// Longer than wide, as most are: its places are laid on its own outline.
const LONG_LAWN: Ground = Ground {
    half: [15 * M, 6 * M],
    ..LAWN
};

const GARDEN: Ground = Ground {
    file: "plants/flower_garden.json",
    entry: "eden:flower_garden",
    half: [3 * M, 1_500_000],
    beds: true,
};

/// The small world with `g` in it and `souls` Souls a little way off; its directory's socket and the thing.
fn world_with(tag: &str, g: &Ground, souls: u64) -> (Seeded, PathBuf, Served, Id) {
    let d = scratch(tag);
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    for file in ["body/humanoid.json", g.file] {
        let name = file.rsplit('/').next().unwrap();
        std::fs::copy(kinds.join(file), entries.join(name)).unwrap();
    }
    let mut f = json::parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    let [x, z] = AT.map(|v| v / 1000);
    let [w, d2] = g.half.map(|v| v / 1000);
    let kind = format!(
        r#"{{"ref": "yard-patch@1", "hash": "{}", "name": "yard:patch", "form": "area", "layer": "surface"}}"#,
        "ab".repeat(32)
    );
    let area = format!(
        "[[{}, {}], [{}, {}], [{}, {}], [{}, {}]]",
        x - w,
        z - d2,
        x + w,
        z - d2,
        x + w,
        z + d2,
        x - w,
        z + d2
    );
    let solids = match g.beds {
        true => format!(
            r#", "solids": [[{}, {z}, 1200, 1200, 0, 0, 600, 0, 0], [{}, {z}, 1200, 1200, 0, 0, 600, 0, 0]]"#,
            x - 1700,
            x + 1700
        ),
        false => String::new(),
    };
    let thing = format!(
        r#"{{"id": "e_thing", "def": "yard-patch@1", "ref": "yard-patch@1", "parent": null,
          "pose": [0, 0, 0, 0], "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "thing",
          "worldShape": true, "entry": "{}", "shape": {{"area": {area}}}{solids}}}"#,
        g.entry
    );
    for (k, v) in top.iter_mut() {
        if let json::Value::Arr(rows) = v {
            match k.as_str() {
                "kinds" => rows.push(json::parse(&kind).unwrap()),
                "things" => rows.push(json::parse(&thing).unwrap()),
                _ => {}
            }
        }
    }
    let w = seed_entries(&d, &f.to_json(), souls, (-5, 20), Some(&entries));
    let socket = d.join("s");
    let s = serve_clocked(&w, &socket);
    s.line("listening ", 120);
    let (copy, _) = served_copy(&w);
    let t = copy.tree();
    let on = t.children(t.handle(w.ground).unwrap()).unwrap();
    let id = (on.iter().map(|h| t.node(*h).unwrap()))
        .find(|n| import_eden::entry_name(n.kind().as_str(), n.fields()) == g.entry)
        .expect("the thing stands")
        .id();
    (w, socket, s, id)
}

/// Every place `body` is logged at in `log`, in order.
fn track(log: &[replica::effects::Part], body: Id) -> Vec<Vec3> {
    let mut all = Vec::new();
    for p in log {
        if let Some(Value::Array(rows)) = p.rest.get(&answers::BODIES) {
            let rows = rows.iter().filter_map(worldd::bodies::read_row);
            all.extend(
                rows.filter(|(b, ..)| *b == body)
                    .map(|(_, p, _)| p.position),
            );
        }
    }
    all
}

/// How far a track goes on the thing, µm, and how far off its edge it comes at most once it has come onto it.
fn on_it(track: &[Vec3], g: &Ground) -> (i64, i64) {
    let off = |p: &Vec3| {
        let out = |v: i64, k: usize| (v - AT[k]).abs() - g.half[k];
        out(p.x, 0).max(out(p.z, 1)).max(0)
    };
    let from = track
        .iter()
        .position(|p| off(p) == 0)
        .expect("it comes onto it");
    let on = &track[from..];
    let gone = on.windows(2).map(|p| sim::spots::flat(p[0], p[1])).sum();
    (gone, on.iter().map(off).max().unwrap())
}

/// `souls` Souls are told to wander on `g` at once: each ends `done` within `most` seconds of world time, having gone
/// `least` µm there and never off it, but for a step aside ([`ASIDE`]) where several are on it. Afterwards all walk away.
fn all_wander(tag: &str, g: &Ground, souls: u64, least: i64, most: i64) {
    let (w, socket, _s, thing) = world_with(tag, g, souls);
    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    let from = world_tick(&w);
    for hand in &mut hands {
        hand.send_for("eden:wander", Some(thing), BTreeMap::new(), 600 * SECOND);
    }
    let mut ends = Vec::new();
    for hand in &mut hands {
        let got = socket_end(&mut hand.s);
        ends.push((got.kind, got.reason, world_since(&w, from).as_secs()));
    }
    let bodies: Vec<Id> = w.souls.iter().map(|s| body_of(&w, *s)).collect();
    let log = logged_all(&w);
    let most_off = if souls > 1 { ASIDE } else { 0 };
    let mut wrong = Vec::new();
    for (k, (kind, reason, secs)) in ends.iter().enumerate() {
        let t = track(&log, bodies[k]);
        let (gone, off) = on_it(&t, g);
        println!(
            "#12300 | {} | Soul {k} of {souls}: {kind} {reason:?} by {secs} s; {} mm on it, {} mm off it, {} rows",
            g.entry,
            gone / 1000,
            off / 1000,
            t.len()
        );
        if *kind != 1 || gone < least || off > most_off || *secs > most.unsigned_abs() {
            wrong.push(k);
        }
    }
    assert!(wrong.is_empty(), "these did not wander: {wrong:?}");
    for (k, hand) in hands.iter_mut().enumerate() {
        let to = v3(-10 * M + 2 * M * i64::try_from(k).unwrap(), 0, 25 * M);
        hand.walk_to(w.ground, to);
    }
    for (k, hand) in hands.iter_mut().enumerate() {
        let got = socket_end(&mut hand.s);
        assert_eq!(got.kind, 1, "Soul {k} walks away: {got:?}");
    }
}

#[test]
fn i12300_a_soul_wanders_over_the_lawn() {
    all_wander("wanderlawn", &LAWN, 1, 35 * M, 90);
}

#[test]
fn i12300_a_soul_wanders_over_a_long_lawn() {
    all_wander("wanderlong", &LONG_LAWN, 1, 40 * M, 90);
}

#[test]
fn i12300_ten_wander_over_one_lawn() {
    all_wander("wanderten", &LAWN, 10, 35 * M, 180);
}

#[test]
fn i12300_a_soul_wanders_along_the_garden_path() {
    all_wander("wandergarden", &GARDEN, 1, 4 * M, 90);
}

#[test]
fn i12300_three_wander_along_one_garden_path() {
    all_wander("wanderthree", &GARDEN, 3, 3 * M, 180);
}

/// One naps in the middle of the lawn: a wander goes its whole way round about them, never through them.
#[test]
fn i12300_a_wander_goes_past_one_who_naps_there() {
    let (w, socket, _s, lawn) = world_with("wandernap", &LAWN, 2);
    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    hands[0].send("eden:nap", lawn, BTreeMap::new());
    pass(&w, Duration::from_secs(25));
    let got = hands[1].act("eden:wander", lawn, BTreeMap::new());
    assert_eq!(got.kind, 1, "{got:?}");
    let bodies: Vec<Id> = w.souls.iter().map(|s| body_of(&w, *s)).collect();
    let log = logged_all(&w);
    let lies = *track(&log, bodies[0]).last().unwrap();
    let t = track(&log, bodies[1]);
    let (gone, off) = on_it(&t, &LAWN);
    let near = t.iter().map(|p| sim::spots::flat(*p, lies)).min().unwrap();
    println!(
        "#12300 | past one who naps at {lies:?}: {gone} µm on it, {off} off it, {near} from them at the nearest"
    );
    assert!(gone >= 35 * M && off == 0 && near > 500_000);
}

/// A wander dropped half way for a walk elsewhere: the walk is done, the body stays there, and the next wander goes the
/// whole way again.
#[test]
fn i12300_a_wander_dropped_half_way_is_over() {
    let (w, socket, _s, lawn) = world_with("wanderdropped", &LAWN, 1);
    let mut hand = Hand::new(&socket, &w, w.souls[0]);
    hand.send("eden:wander", lawn, BTreeMap::new());
    pass(&w, Duration::from_secs(25));
    let body = body_of(&w, w.souls[0]);
    let (gone, _) = on_it(&track(&logged_all(&w), body), &LAWN);
    assert!(gone > 2 * M, "it was not under way: {gone}");
    let away = v3(-10 * M, 0, 22 * M);
    hand.walk_to(w.ground, away);
    let dropped = socket_end(&mut hand.s);
    println!("#12300 | dropped after {} mm | {dropped:?}", gone / 1000);
    assert_ne!(dropped.kind, 1, "a dropped wander is not done");
    let walked = socket_end(&mut hand.s);
    assert_eq!(walked.kind, 1, "{walked:?}");
    pass(&w, Duration::from_secs(20));
    let stands = body_at(&w, body);
    assert!(
        sim::spots::flat(stands, away) < 300_000,
        "it went on by itself: {stands:?}"
    );
    let before = track(&logged_all(&w), body).len();
    let got = hand.act("eden:wander", lawn, BTreeMap::new());
    assert_eq!(got.kind, 1, "{got:?}");
    let (again, off) = on_it(&track(&logged_all(&w), body)[before..], &LAWN);
    assert!(again >= 35 * M && off == 0, "{again} µm, {off} off");
}
