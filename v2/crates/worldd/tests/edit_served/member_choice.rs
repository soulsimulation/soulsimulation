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
/// Where the three frames lie, their feet's end first, mm from the site, and the turn each lies at. For Souls who start
/// 9 m west of the site the first is the nearest.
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

/// Twelve beams, half of them on either side of the row.
const BOTH_SIDES: [(i64, i64); 12] = [
    (-4_900, -1_448),
    (4_900, -1_448),
    (-6_200, -1_448),
    (6_200, -1_448),
    (-4_900, 1_448),
    (4_900, 1_448),
    (-6_200, 1_448),
    (6_200, 1_448),
    (-7_500, -1_448),
    (7_500, -1_448),
    (-7_500, 1_448),
    (7_500, 1_448),
];

struct Row {
    w: Seeded,
    _server: Served,
    site: Id,
    build: Id,
    /// The loose frames, the plan's own order, lying as [`FRAMES`] has them.
    frames: Vec<Id>,
    /// The loose beams, in that order too.
    beams: Vec<Id>,
    /// The pallets in the way.
    pallets: Vec<Id>,
    socket: PathBuf,
    /// Who made the site.
    author: (Id, Actor),
    /// The world's tick once the last of them had joined.
    from: i64,
    hands: Vec<Hand>,
}

/// The site with the places `filled` filled by a creator, a loose frame and beam for each other place that takes one (the
/// beams along the row, each at its x and z in `beams`, mm, as many as that has) and a pallet at each of `pallets`, then
/// `joins` Souls who start `off` m east of it and join its build once each.
fn row(
    tag: &str,
    filled: &[u64],
    (joins, off): (u64, i64),
    beams: &[(i64, i64)],
    pallets: &[(i64, i64)],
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
    let plan = std::fs::read_to_string(kinds.join(PLAN)).unwrap();
    let plan = json::parse(&plan).unwrap();
    let slots = plan.get("slots").and_then(J::obj).unwrap();
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let w = seed_entries(
        &d,
        &testworld::generate(1, 0).unwrap().text,
        joins,
        (x / 1000 + off, z / 1000),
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
    let (stand, open): (Vec<_>, Vec<_>) = (1..).zip(slots).partition(|(k, _)| filled.contains(k));
    let loose = (open.iter())
        .filter(|(_, (_, s))| slot_kind(s) == "mars:rack_upright_6m")
        .count();
    let (mut frames, mut part) = (Vec::new(), Vec::new());
    for (_, (_, slot)) in &open {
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
    let barred: Vec<u64> = (pallets.iter())
        .map(|(x, z)| add("mars:pallet_crates", (*x, *z, 0)))
        .collect();
    // The test world's open ground ends with the last 16 m square a thing reaches: stools far out keep it open.
    for dx in [-12_500, 0, 12_500] {
        add("eden:stool", (dx, -13_000, 0));
        add("eden:stool", (dx, 11_000, 0));
    }
    let ids = place(&w, &socket, author, &ops);
    if !stand.is_empty() {
        let ops: Vec<Op> = (stand.iter())
            .map(|(k, (_, slot))| {
                let mut op = on_ground(&w, &rules, slot_kind(slot), (x * 1000, z * 1000));
                let Op::Place {
                    name, parent, at, ..
                } = &mut op
                else {
                    unreachable!()
                };
                *name = *k;
                *parent = Ref::Node(ids[&site]);
                *at = Spot {
                    slot: Some(*k),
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
        pallets: barred.iter().map(|k| ids[k]).collect(),
        from: world_tick(&w),
        socket,
        author,
        w,
        _server: server,
        hands,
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

    /// The first part a crew of the build lifted within `most` of the last join.
    fn first_lift(&self, most: Duration) -> Option<Id> {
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
                println!(
                    "lifted {:?} after {since:?}; said {said:?}",
                    lifted.map(show)
                );
                return lifted;
            }
            pass(&self.w, Duration::from_millis(500));
        }
    }
}

/// Before, the four walked to and fro between the first two frames for good: the first of them walks to the far end of
/// one, comes to stand nearer to the foot of the other on the way, and all four turned to that.
#[test]
fn i9142_a_crew_lifts_the_long_part_it_first_walks_to() {
    let row = row("choice-kept", &[], (4, -9), &EAST, &[]);
    let lifted = row.first_lift(Duration::from_secs(60));
    let part = lifted.expect("a frame is lifted");
    assert_eq!(
        part, row.frames[0],
        "the one nearest to them as they set out"
    );
}

/// Six build the first bay. Its last beam goes in on the west side, and the first one they bring for it lies to the east:
/// there is no way to the place with that. The like one to the west goes in. Before, the build went on to the next frame,
/// whose holder then stood in the beam's way for good.
#[test]
fn i9142_a_part_like_the_one_without_a_way_goes_in_from_the_other_side() {
    let row = row("like", &[], (6, -9), &BOTH_SIDES, &[]);
    let got = row.fills(5, Duration::from_secs(360));
    assert_eq!(got, row.beams[2], "the one that lies to the west");
}

/// A tall frame is longer than two bays. The last frame of the row lies with its head away from it, and its crew raises
/// it from outside while the bay beside it already stands. Before, its lay had its head in that bay: it was never raised.
#[test]
fn i9142_the_last_frame_of_a_row_is_raised_from_outside_it() {
    let row = row("outside", &[1, 2, 3, 4, 5, 6], (4, -9), &EAST, &[]);
    assert_eq!(row.fills(7, Duration::from_secs(150)), row.frames[0]);
}

/// The end frames wait for the middle one: with pallets on its ground it is passed over and no end is begun. The pallets
/// gone, it goes up first.
#[test]
fn i9142_the_ends_of_a_row_wait_for_the_middle_while_its_ground_is_barred() {
    let row = row("middle", &[], (4, -9), &EAST, &[(0, 900), (0, -900)]);
    let ends = || {
        let (copy, _) = served_copy(&row.w);
        [2, 7].map(|k| in_slot(copy.tree(), row.site, k))
    };
    // Until the build has passed the middle over for a pallet, and a while on.
    let mut barred = None;
    loop {
        let since = world_since(&row.w, row.from);
        let said = row.said();
        assert_eq!(ends(), [None; 2], "after {since:?}; said {said:?}");
        let names = |s: &String| {
            s.contains("place 1 is passed over")
                && row.pallets.iter().any(|id| s.contains(&show(*id)))
        };
        if barred.is_none() && said.iter().any(names) {
            println!("barred after {since:?}: {said:?}");
            barred = Some(since);
        }
        if barred.is_some_and(|b| since > b + Duration::from_secs(120)) {
            break;
        }
        assert!(since < Duration::from_secs(400), "never barred: {said:?}");
        pass(&row.w, Duration::from_secs(1));
    }
    let gone: Vec<Op> = (row.pallets.iter())
        .map(|id| Op::Remove {
            node: Ref::Node(*id),
        })
        .collect();
    super::member_wait::edit_more(&row.w, &row.socket, row.author, &gone);
    row.fills(1, Duration::from_secs(700));
    assert_eq!(
        ends(),
        [None; 2],
        "the middle is the first; said {:?}",
        row.said()
    );
}

/// The whole lower storey stands, and nobody on the ground reaches a place of the upper one. Six Souls have joined once
/// each: two raise a beam beside its place, two more go up the ladder to the lower deck before that and take it over
/// there. All four upper beams go in, the last two by those who are up already.
#[test]
fn i9142_a_joined_build_hands_its_upper_beams_up() {
    let lower: Vec<u64> = (1..=25).collect();
    let row = row("hand-up", &lower, (6, -9), &BOTH_SIDES[..4], &[]);
    let got: Vec<Id> = (26..=29)
        .map(|k| row.fills(k, Duration::from_secs(1_200)))
        .collect();
    let all: std::collections::BTreeSet<Id> = got.iter().copied().collect();
    assert_eq!(all, row.beams.iter().copied().collect());
    println!("said {:?}", row.said());
}

/// Three cannot hand a beam up: the build says that it takes four together, and nobody lifts one.
#[test]
fn i9142_a_joined_build_says_how_many_hand_a_beam_up() {
    let lower: Vec<u64> = (1..=25).collect();
    let row = row("hand-up-three", &lower, (3, -9), &BOTH_SIDES[..4], &[]);
    assert_eq!(row.first_lift(Duration::from_secs(40)), None);
    let said = row.said();
    let words = "takes 4 together; this build has 3; next: 1 more join this build";
    assert!(said.iter().any(|s| s.contains(words)), "{said:?}");
}

/// The same row with `joins` Souls, until two of them stand on the lower deck for the first beam. One of the two leaves
/// the build there.
fn one_leaves_the_deck(tag: &str, joins: u64) -> Row {
    let lower: Vec<u64> = (1..=25).collect();
    let mut row = row(tag, &lower, (joins, -9), &BOTH_SIDES[..4], &[]);
    let bodies: Vec<Id> = row.w.souls.iter().map(|s| body_of(&row.w, *s)).collect();
    let up = loop {
        let above = |b: &Id| super::deck::body_on(&row.w, *b).0 != row.w.ground;
        let up: Vec<usize> = (0..bodies.len()).filter(|k| above(&bodies[*k])).collect();
        if up.len() == 2 {
            break up;
        }
        let since = world_since(&row.w, row.from);
        assert!(since < Duration::from_secs(150), "{up:?} went up; said {:?}", row.said());
        pass(&row.w, Duration::from_millis(500));
    };
    let got = row.hands[up[0]].act("activity:leave", row.build, BTreeMap::new());
    println!("Soul {} leaves from above: {got:?}", up[0]);
    assert_eq!(got.kind, 1, "{got:?}");
    row
}

/// Another goes up for the one who left: the beam goes in all the same.
#[test]
fn i9142_another_goes_up_for_one_who_leaves_from_above() {
    let row = one_leaves_the_deck("hand-up-left", 6);
    row.fills(26, Duration::from_secs(900));
    println!("said {:?}", row.said());
}

/// With nobody left to go up for them, the build says how many it takes and how many it has.
#[test]
fn i9142_a_build_too_small_after_one_left_from_above_says_so() {
    let row = one_leaves_the_deck("hand-up-too-few", 4);
    let words = "takes 4 together; this build has 3; next: 1 more join this build";
    let from = world_since(&row.w, row.from);
    while !row.said().iter().any(|s| s.contains(words)) {
        let since = world_since(&row.w, row.from) - from;
        assert!(since < Duration::from_secs(60), "said {:?}", row.said());
        pass(&row.w, Duration::from_secs(1));
    }
    println!("said {:?}", row.said());
}

/// The two frames nearest to the first place lie shut in between pallets, the third lies free. Each is tried once for
/// that place, which the others wait for, and the third goes in.
#[test]
fn i9142_each_loose_frame_is_tried_for_the_place_the_others_wait_for() {
    // Beside each frame at both ends of its length, and before its foot and its head.
    let about = |out: i64| {
        [
            (1_650, 0),
            (4_000, 1_550),
            (4_000, -1_550),
            (7_400, 1_550),
            (7_400, -1_550),
            (10_250, 0),
        ]
        .map(|(x, z)| (out * x, -3_048 + z))
    };
    let pallets = [about(-1), about(1)].concat();
    let row = row("each-tried", &[], (4, -9), &EAST, &pallets);
    assert_eq!(row.fills(1, Duration::from_secs(700)), row.frames[2]);
    println!("said {:?}", row.said());
}
