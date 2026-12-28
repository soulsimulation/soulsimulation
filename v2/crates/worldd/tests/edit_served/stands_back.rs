//! #11485: a builder with nothing to do who stands where its build's crew has to go with its part steps back for it.
use super::member_bay::{field, place, slot_kind};
use super::storeys_down::Reader;
use super::*;
use replica::rules::json::Value as J;
use replica::world_model::show;
use worldd::assembly::in_slot;

/// Where the parts of a deck of one bay lie, mm from its middle, and their turn. Once both frames and two beams are up, one
/// of the two who brought the last of them stands where the next goes, with nothing to do.
const LAY: [(&str, i64, i64, i64); 13] = [
    ("beam_1_high_l", 2_076, 7_514, 345_000),
    ("beam_1_high_r", 4_477, -4_203, 240_000),
    ("beam_1_low_l", 5_091, -7_244, 60_000),
    ("beam_1_low_r", -4_439, 5_704, 345_000),
    ("frame_1", -5_649, -1_888, 45_000),
    ("frame_2", -5_828, 2_188, 225_000),
    ("joist_1_1", 7_467, 5_810, 195_000),
    ("joist_1_2", -1_978, 4_221, 30_000),
    ("joist_1_3", -7_808, 6_793, 105_000),
    ("joist_1_4", 3_317, 2_017, 75_000),
    ("joist_1_5", 7_897, -3_883, 150_000),
    ("sheet_1_1", 6_071, 3_600, 75_000),
    ("sheet_1_2", -297, -6_960, 330_000),
];
/// Where the six stand as they join.
const FROM: [(i64, i64); 6] = [
    (-3_000, -7_000),
    (-3_500, -6_130),
    (-4_500, -6_130),
    (-5_000, -7_000),
    (-4_500, -7_870),
    (-3_500, -7_870),
];
/// So many parts are in as the next crew is held up, and after so long at the most the next one is.
const BEFORE: usize = 4;
const GOES_IN: Duration = Duration::from_secs(90);

/// Six build the deck until one of them was sent back for a crew and its part is in; `leaves`: that one leaves the build
/// as it is told. How often one was sent.
fn sent_back(tag: &str, leaves: bool) -> usize {
    let d = scratch(tag);
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entries = d.join("entries");
    std::fs::create_dir(&entries).unwrap();
    for group in ["construction", "carpentry"] {
        for f in std::fs::read_dir(kinds.join(group)).unwrap() {
            let f = f.unwrap();
            if f.path().extension().is_some_and(|x| x == "json") {
                std::fs::copy(f.path(), entries.join(f.file_name())).unwrap();
            }
        }
    }
    for (from, to) in [
        ("body/humanoid.json", "humanoid.json"),
        ("seating/stool.json", "stool.json"),
    ] {
        std::fs::copy(kinds.join(from), entries.join(to)).unwrap();
    }
    let text = std::fs::read_to_string(entries.join("deck_single.json")).unwrap();
    let plan = json::parse(&text).unwrap();
    let slots = plan.get("slots").and_then(J::obj).unwrap();

    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let w = seed_entries(
        &d,
        &testworld::generate(1, 0).unwrap().text,
        FROM.len() as u64,
        (x / 1000 - 4, z / 1000 - 7),
        Some(&entries),
    );
    let author = creator(0xe7);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let server = serve_clocked(&w, &socket);
    server.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let loose = |kind: &str, (dx, dz, yaw): (i64, i64, i64), n: usize| {
        let mut op = on_ground(&w, &rules, kind, ((x + dx) * 1000, (z + dz) * 1000));
        let Op::Place { name, at, .. } = &mut op else {
            unreachable!()
        };
        *name = n as u64;
        at.orientation = Quat::from_yaw_mdeg(yaw).unwrap();
        op
    };
    let mut ops = vec![loose(field(&plan, "kind"), (0, 0, 0), 1)];
    for (label, dx, dz, yaw) in LAY {
        let (_, slot) = slots.iter().find(|(l, _)| l == label).expect(label);
        ops.push(loose(slot_kind(slot), (dx, dz, yaw), ops.len() + 1));
    }
    // The test world's open ground ends with the last 16 m square a thing reaches: stools far out keep it open.
    for dx in [-12_500, 0, 12_500] {
        for dz in [-13_000, 11_000] {
            ops.push(loose("eden:stool", (dx, dz, 0), ops.len() + 1));
        }
    }
    let site = place(&w, &socket, author, &ops)[&1];

    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    for (h, (dx, dz)) in hands.iter_mut().zip(FROM) {
        h.walk_to(w.ground, v3((x + dx) * 1000, 0, (z + dz) * 1000));
        let got = socket_end(&mut h.s);
        assert_eq!(got.kind, 1, "goes to its place: {got:?}");
    }
    let bodies: Vec<Id> = w.souls.iter().map(|s| body_of(&w, *s)).collect();
    let mut read = Reader::new(&w);
    let kind = "mars:carry_activity";
    let pin = BTreeMap::from([(1, pinned_activity(&w, kind))]);
    let got = hands[0].act("activity:propose", site, pin);
    assert_eq!(got.kind, 1, "{got:?}");
    let build = created_by(&w, &got.entries, &format!("{kind}@"));
    for (k, h) in hands.iter_mut().enumerate() {
        let got = h.act("activity:join", build, BTreeMap::new());
        assert_eq!(got.kind, 1, "Soul {k}: {got:?}");
    }

    let (from, mut progress, mut filled) = (world_tick(&w), world_tick(&w), 0);
    let (mut told, mut sent) = (None, 0);
    while filled <= BEFORE {
        read.read_on();
        let t = read.copy.tree();
        let says = super::teardown::says_in(t, build);
        let new = says != told;
        if new {
            println!("tick {} SAYS {says:?}", world_tick(&w) - from);
            told = says;
        }
        let now = (1..=slots.len() as u64).filter(|k| in_slot(t, site, *k).is_some());
        let now = now.count();
        if now != filled {
            (filled, progress) = (now, world_tick(&w));
            println!("tick {} IN {filled}", progress - from);
        }
        let words = told.iter().filter(|_| new);
        let goes = words.flat_map(|s| {
            let is = |b: &Id| s.contains(&format!("Next, {} stands back.", show(*b)));
            bodies.iter().position(is)
        });
        if let Some(k) = goes.last() {
            assert_eq!(filled, BEFORE, "it is needed sooner: {told:?}");
            sent += 1;
            if leaves {
                let got = hands[k].act("activity:leave", build, BTreeMap::new());
                assert_eq!(got.kind, 1, "Soul {k} leaves on its way: {got:?}");
            }
        }
        let still = world_since(&w, progress);
        assert!(
            filled < BEFORE || still <= GOES_IN,
            "{filled} are in: {told:?}"
        );
        assert!(
            still <= Duration::from_secs(240),
            "SETUP: {filled}: {told:?}"
        );
        pass(&w, Duration::from_millis(250));
    }
    sent
}

/// After 15 s it is sent out of the way, once, and the crew brings its part in.
#[test]
fn i11485_a_builder_who_stands_in_a_crews_way_steps_back() {
    assert_eq!(sent_back("sent-back", false), 1);
}

/// It leaves the build as it goes: the leave is taken at once, and the part comes in all the same.
#[test]
fn i11485_a_builder_sent_back_may_leave_on_its_way() {
    assert_eq!(sent_back("sent-back-leaves", true), 1);
}
