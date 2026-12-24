//! #9142: a joined build keeps to the loose part its crew walks to. Three frames of 6.1 m lie beside the site of the row
//! of two bays and two storeys, all alike, any of them good for its first place, and four Souls join once each. Which
//! one is nearest to the first of them changes as that one walks along a frame to its far end.
use super::member_bay::{field, place, slot_kind};
use super::*;
use replica::effects::read_id;
use replica::rules::json::Value as J;
use replica::world_model::show;
use worldd::assembly::in_slot;

const PLAN: &str = "construction/deck_row_2_storey_2.json";
const FRAME: &str = "construction/rack_upright_6m.json";
/// Where the three frames lie, their feet's end first, mm from the site, and the turn each lies at. The four Souls start
/// 9 m west of the site, so the first is the nearest to them.
const FRAMES: [(i64, i64, i64); 3] = [
    (-2_900, -3_048, 90_000),
    (2_900, -3_048, 270_000),
    (0, 6_500, 90_000),
];

/// A frame is not begun without the beams that will brace it: twelve to the east.
const EAST: [(i64, i64); 12] = {
    let mut all = [(6_000, 1_448); 12];
    let mut k = 1;
    while k < all.len() {
        all[k].0 += 500 * k as i64;
        k += 1;
    }
    all
};

struct Row {
    w: Seeded,
    _server: Served,
    site: Id,
    build: Id,
    /// The loose frames, the plan's own order, lying as [`FRAMES`] has them.
    frames: Vec<Id>,
    /// The loose beams, in that order too.
    beams: Vec<Id>,
    /// The world's tick once the last of them had joined.
    from: i64,
    _hands: Vec<Hand>,
}

/// The site with its first `filled` places filled by a creator, a loose frame and beam for each other place that takes
/// one (the beams along the row, each at its x and z in `beams`, mm, as many as that has), and what else a creator puts
/// there (kind, x and z), then `joins` Souls who join its build once each.
fn row(
    tag: &str,
    (filled, joins): (usize, usize),
    beams: &[(i64, i64)],
    more: &[(&str, i64, i64)],
) -> Row {
    let d = scratch(tag);
    let kinds = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entries = d.join("entries");
    std::fs::create_dir(&entries).unwrap();
    for f in std::fs::read_dir(kinds.join("construction")).unwrap() {
        let f = f.unwrap();
        if f.path().extension().is_some_and(|x| x == "json") {
            std::fs::copy(f.path(), entries.join(f.file_name())).unwrap();
        }
    }
    for (from, to) in [
        ("body/humanoid.json", "humanoid.json"),
        ("seating/stool.json", "stool.json"),
    ] {
        std::fs::copy(kinds.join(from), entries.join(to)).unwrap();
    }
    // The library's plan opens no joined build yet, and its last frame is laid with its head in the row, where no crew
    // gets it up. This world's copy does open one, and lays that frame the other way, as a frame that is the same
    // either way round may be.
    let text = |file: &str| std::fs::read_to_string(kinds.join(file)).unwrap();
    let mut edited = Vec::new();
    for (file, from, to) in [
        (PLAN, "{", r#"{"children": {"build": {"kind": "mars:carry_activity", "most": 1}},"#),
        (PLAN, "\"at_mm\": [0, 0, 2896]", "\"at_mm\": [0, 0, 2896], \"approach_mdeg\": 180000"),
        (FRAME, "\"default\": \"none\"", "\"default\": \"front_back\""),
    ] {
        let name = file.rsplit('/').next().unwrap();
        let was = if edited.contains(&name) {
            std::fs::read_to_string(entries.join(name)).unwrap()
        } else {
            text(file)
        };
        assert!(was.contains(from), "{file}: {from}");
        std::fs::write(entries.join(name), was.replacen(from, to, 1)).unwrap();
        edited.push(name);
    }
    let plan = json::parse(&text(PLAN)).unwrap();
    let slots = plan.get("slots").and_then(J::obj).unwrap();
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let w = seed_entries(
        &d,
        &testworld::generate(1, 0).unwrap().text,
        joins,
        (x / 1000 - 9, z / 1000),
        Some(&entries),
    );
    let author = creator(0xe4);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let server = serve_clocked(&w, &socket);
    server.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let mut ops = Vec::new();
    let mut add = |kind: &str, (dx, dz, yaw): (i64, i64, i64)| {
        let at = ((x + dx) * 1000, (z + dz) * 1000);
        let mut op = on_ground(&w, &rules, kind, at);
        let Op::Place { name, at, .. } = &mut op else {
            unreachable!()
        };
        *name = ops.len() as u64 + 1;
        at.orientation = Quat::from_yaw_mdeg(yaw).unwrap();
        ops.push(op);
        ops.len() as u64
    };
    let site = add(field(&plan, "kind"), (0, 0, 0));
    let loose = slots[filled..]
        .iter()
        .filter(|(_, s)| slot_kind(s) == "mars:rack_upright_6m")
        .count();
    let (mut frames, mut part) = (Vec::new(), Vec::new());
    for (_, slot) in &slots[filled..] {
        match slot_kind(slot) {
            kind if kind == "mars:rack_upright_6m" => {
                frames.push(add(kind, FRAMES[3 - loose + frames.len()]));
            }
            kind if kind == "mars:deck_beam" => {
                if let Some((x, z)) = beams.get(part.len()) {
                    part.push(add(kind, (*x, *z, 0)));
                }
            }
            _ => {}
        }
    }
    for (kind, dx, dz) in more {
        add(kind, (*dx, *dz, 0));
    }
    // The test world's open ground ends with the last 16 m square a thing reaches: stools far out keep it open.
    for (dx, dz) in [(-12_500, -13_000), (0, -13_000), (-12_500, 11_000), (0, 11_000)] {
        add("eden:stool", (dx, dz, 0));
    }
    let ids = place(&w, &socket, author, &ops);
    if filled > 0 {
        let ops: Vec<Op> = (1..)
            .zip(&slots[..filled])
            .map(|(k, (_, slot))| {
                let mut op = on_ground(&w, &rules, slot_kind(slot), (x * 1000, z * 1000));
                let Op::Place { name, parent, at, .. } = &mut op else {
                    unreachable!()
                };
                *name = k;
                *parent = Ref::Node(ids[&site]);
                *at = Spot {
                    slot: Some(k),
                    position: Vec3::ZERO,
                    orientation: Quat::IDENTITY,
                    support: Support::Slot,
                };
                op
            })
            .collect();
        super::member_wait::edit_more(&w, &socket, author, &ops);
    }
    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    let pin = pinned_activity(&w, "mars:carry_activity");
    let got = hands[0].act("activity:propose", ids[&site], BTreeMap::from([(1, pin)]));
    assert_eq!(got.kind, 1, "{got:?}");
    let build = created_by(&w, &got.entries, "mars:carry_activity@");
    for (k, h) in hands.iter_mut().enumerate() {
        let got = h.act("activity:join", build, BTreeMap::new());
        assert_eq!(got.kind, 1, "Soul {k}: {got:?}");
    }
    Row {
        site: ids[&site],
        build,
        frames: frames.iter().map(|k| ids[k]).collect(),
        beams: part.iter().map(|k| ids[k]).collect(),
        from: world_tick(&w),
        w,
        _server: server,
        _hands: hands,
    }
}

impl Row {
    /// What fills place `slot` of the row within `most` of the last join.
    fn fills(&self, slot: u64, most: Duration) -> Id {
        loop {
            let (copy, _) = served_copy(&self.w);
            let since = world_since(&self.w, self.from);
            if let Some(id) = in_slot(copy.tree(), self.site, slot) {
                println!("place {slot} filled after {since:?}");
                return id;
            }
            assert!(since < most, "place {slot} is open; said {:?}", self.said());
            pass(&self.w, Duration::from_secs(1));
        }
    }

    /// Each reason the build gave, none where it took one back.
    fn said(&self) -> Vec<String> {
        let mut said = Vec::new();
        for ev in logged(&self.w)
            .iter()
            .flat_map(|p| p.effects.iter())
            .flat_map(|e| e.events.iter().flatten())
            .filter(|ev| ev.name.as_str() == "souls:member-waiting")
            .filter(|ev| ev.fields.get(&1) == Some(&self.build.to_value()))
        {
            let text = |k: u64| match ev.fields.get(&k) {
                Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
                Some(Value::Text(t)) => t.as_str().to_owned(),
                _ => String::new(),
            };
            said.push(format!("{} {}", text(2), text(3)).trim().to_owned());
        }
        said
    }

    /// The first part a crew of the build lifted within `most` of the last join, and how long it took; and each reason
    /// the build gave until then.
    fn first_lift(&self, most: Duration) -> (Option<(Id, Duration)>, Vec<String>) {
        loop {
            let lifted = logged(&self.w)
                .iter()
                .flat_map(|p| p.effects.iter())
                .flat_map(|e| e.events.iter().flatten())
                .filter(|ev| ev.name.as_str() == "souls:carry-track")
                .filter(|ev| matches!(ev.fields.get(&3), Some(Value::Text(t)) if t.as_str() == "souls:lifted"))
                .find_map(|ev| read_id(&ev.fields[&2]).ok());
            let since = world_since(&self.w, self.from);
            if lifted.is_some() || since > most {
                let said = self.said();
                println!("lifted {:?} after {since:?}; said {said:?}", lifted.map(show));
                return (lifted.map(|id| (id, since)), said);
            }
            pass(&self.w, Duration::from_millis(500));
        }
    }
}

/// Before, the four walked to and fro between the first two frames for good: the first of them walks to the far end of
/// one, comes to stand nearer to the foot of the other on the way, and all four turned to that.
#[test]
fn i9142_a_crew_lifts_the_long_part_it_first_walks_to() {
    let row = row("choice-kept", (0, 4), &EAST, &[]);
    let (lifted, said) = row.first_lift(Duration::from_secs(60));
    let (part, _) = lifted.expect("a frame is lifted");
    assert_eq!(part, row.frames[0], "the one nearest to them as they set out");
    let gathering = |s: &String| s.starts_with("member.crew-gathering");
    assert!(!said.iter().any(gathering), "{said:?}");
}

/// A pallet stands at each end of the nearest frame, where one of the crew has to stand to lift it. It is given up, and
/// another is lifted.
#[test]
fn i9142_a_part_nobody_can_get_to_is_given_up_for_another() {
    let row = row(
        "choice-given-up",
        (0, 4),
        &EAST,
        &[
            ("mars:pallet_crates", -2_900, -6_800),
            ("mars:pallet_crates", -2_900, 700),
        ],
    );
    let (lifted, _) = row.first_lift(Duration::from_secs(120));
    let (part, _) = lifted.expect("a frame is lifted");
    assert_ne!(part, row.frames[0], "the one between the pallets");
    assert!(row.frames.contains(&part));
}

/// The second bay's high beam on the west side, its other three beams in, and the loose beam nearest to the crew lies to
/// the east, with the row between: there is no way with it. Another like it lies to the west: that one goes in. Before,
/// the place was passed over with the first and tried again with the next one from the east.
#[test]
fn i9142_a_part_like_the_one_without_a_way_goes_in_from_the_other_side() {
    // frame_2, frame_1 and the four beams between them stand: frame_3 and the second bay's beams are left
    let beams = [(4_900, 1_448), (6_200, 1_448), (-7_500, 1_448), (7_500, 1_448)];
    let row = row("like", (6, 6), &beams, &[]);
    let got = row.fills(10, Duration::from_secs(240));
    assert_eq!(got, row.beams[2], "the one that lies to the west");
}
