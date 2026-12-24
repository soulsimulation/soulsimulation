//! #9142: a joined build keeps to the loose part its crew walks to. Three frames of 6.1 m lie beside the site of the row
//! of two bays and two storeys, all alike, any of them good for its first place, and four Souls join once each. Which
//! one is nearest to the first of them changes as that one walks along a frame to its far end.
use super::member_bay::{field, place, slot_kind};
use super::*;
use replica::effects::read_id;
use replica::rules::json::Value as J;
use replica::world_model::show;

const PLAN: &str = "construction/deck_row_2_storey_2.json";
/// Where the three frames lie, their feet's end first, mm from the site, and the turn each lies at. The four Souls start
/// 9 m west of the site, so the first is the nearest to them.
const FRAMES: [(i64, i64, i64); 3] = [
    (-2_900, -3_048, 90_000),
    (2_900, -3_048, 270_000),
    (0, 6_500, 90_000),
];

struct Row {
    w: Seeded,
    _server: Served,
    build: Id,
    /// The frames, as [`FRAMES`] has them.
    frames: [Id; 3],
    /// The world's tick once the last of the four had joined.
    from: i64,
    _hands: Vec<Hand>,
}

/// The site, its three frames and its other loose parts, and what else a creator puts there (kind, x and z), then four
/// Souls who join its build once each.
fn row(tag: &str, more: &[(&str, i64, i64)]) -> Row {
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
    // The library's plan opens no joined build yet: this world's copy does.
    let text = std::fs::read_to_string(kinds.join(PLAN)).unwrap();
    let plan = json::parse(&text).unwrap();
    if plan.get("children").is_none() {
        let build = r#"{"children": {"build": {"kind": "mars:carry_activity", "most": 1}},"#;
        let text = text.replacen('{', build, 1);
        std::fs::write(entries.join("deck_row_2_storey_2.json"), text).unwrap();
    }
    let slots = plan.get("slots").and_then(J::obj).unwrap();
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let w = seed_entries(
        &d,
        &testworld::generate(1, 0).unwrap().text,
        4,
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
    let mut frames = Vec::new();
    // A frame is not begun without the beams that will brace it: they lie to the east.
    let mut beams = 0;
    for (_, slot) in slots {
        match slot_kind(slot) {
            kind if kind == "mars:rack_upright_6m" => {
                frames.push(add(kind, FRAMES[frames.len()]));
            }
            kind if kind == "mars:deck_beam" => {
                add(kind, (6_000 + 900 * beams, 1_500, 0));
                beams += 1;
            }
            _ => {}
        }
    }
    for (kind, dx, dz) in more {
        add(kind, (*dx, *dz, 0));
    }
    // The test world's open ground ends with the last 16 m square a thing reaches: stools far out keep it open.
    for (dx, dz) in [
        (-12_500, -13_000),
        (0, -13_000),
        (-12_500, 11_000),
        (0, 11_000),
    ] {
        add("eden:stool", (dx, dz, 0));
    }
    let ids = place(&w, &socket, author, &ops);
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
        build,
        frames: [0, 1, 2].map(|k: usize| ids[&frames[k]]),
        from: world_tick(&w),
        w,
        _server: server,
        _hands: hands,
    }
}

impl Row {
    /// The first part a crew of the build lifted within `most` of the last join, and how long it took; and each reason
    /// the build gave until then, none where it took one back.
    fn first_lift(&self, most: Duration) -> (Option<(Id, Duration)>, Vec<String>) {
        loop {
            let mut said = Vec::new();
            let mut lifted = None;
            for ev in logged(&self.w)
                .iter()
                .flat_map(|p| p.effects.iter())
                .flat_map(|e| e.events.iter().flatten())
            {
                let text = |k: u64| match ev.fields.get(&k) {
                    Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
                    Some(Value::Text(t)) => t.as_str().to_owned(),
                    _ => String::new(),
                };
                match ev.name.as_str() {
                    "souls:member-waiting" if ev.fields.get(&1) == Some(&self.build.to_value()) => {
                        said.push(format!("{} {}", text(2), text(3)).trim().to_owned());
                    }
                    "souls:carry-track" if text(3) == "souls:lifted" => {
                        lifted = lifted.or(read_id(&ev.fields[&2]).ok());
                    }
                    _ => {}
                }
            }
            let since = world_since(&self.w, self.from);
            if lifted.is_some() || since > most {
                println!(
                    "lifted {:?} after {since:?}; said {said:?}",
                    lifted.map(show)
                );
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
    let row = row("choice-kept", &[]);
    let (lifted, said) = row.first_lift(Duration::from_secs(60));
    let (part, _) = lifted.expect("a frame is lifted");
    assert_eq!(
        part, row.frames[0],
        "the one nearest to them as they set out"
    );
    let gathering = |s: &String| s.starts_with("member.crew-gathering");
    assert!(!said.iter().any(gathering), "{said:?}");
}

/// A pallet stands at each end of the nearest frame, where one of the crew has to stand to lift it. It is given up, and
/// another is lifted.
#[test]
fn i9142_a_part_nobody_can_get_to_is_given_up_for_another() {
    let row = row(
        "choice-given-up",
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
