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
    /// The loose beams, in that order too; the floor's timbers where every beam stands.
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
/// beams along the row, or the timbers across it where no beam is missing, each at its x and z in `beams`, mm, as many
/// as that has) and a pallet at each of `pallets`, then
/// `joins` Souls who start `off` m east of it and join its build once each.
fn row(
    tag: &str,
    filled: &[u64],
    joins: (u64, i64),
    beams: &[(i64, i64)],
    pallets: &[(i64, i64)],
) -> Row {
    row_held(tag, filled, joins, beams, pallets, None)
}

/// [`row`], and where the frames' own entry says their holders stand (`crew.hold_mm`), if it does.
fn row_held(
    tag: &str,
    filled: &[u64],
    (joins, off): (u64, i64),
    beams: &[(i64, i64)],
    pallets: &[(i64, i64)],
    held_at: Option<[[i64; 3]; 2]>,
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
    if let Some(at) = held_at {
        let entry = entries.join("rack_upright_6m.json");
        let said = std::fs::read_to_string(&entry).unwrap();
        let crew = format!(r#"{{"crew":{{"hold_mm":{at:?}}},"#);
        std::fs::write(&entry, said.replacen('{', &crew, 1)).unwrap();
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
    let beam = "mars:deck_beam";
    let next = match open.iter().any(|(_, (_, s))| slot_kind(s) == beam) {
        true => beam,
        false => "mars:two_by_four",
    };
    let (mut frames, mut part) = (Vec::new(), Vec::new());
    for (_, (_, slot)) in &open {
        match slot_kind(slot) {
            kind if kind == "mars:rack_upright_6m" => {
                frames.push(add(kind, FRAMES[3 - loose + frames.len()]));
            }
            kind if kind == next => {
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

    /// Until the build gives a reason with these `words` in it, within `most` from now.
    fn says(&self, words: &str, most: Duration) {
        let from = world_since(&self.w, self.from);
        while !self.said().iter().any(|s| s.contains(words)) {
            let since = world_since(&self.w, self.from) - from;
            assert!(since < most, "said {:?}", self.said());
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

    /// The parts crews of the build lifted, in that order.
    fn lifts(&self) -> Vec<Id> {
        logged(&self.w)
            .iter()
            .flat_map(|p| p.effects.iter())
            .flat_map(|e| e.events.iter().flatten())
            .filter(|ev| ev.name.as_str() == "souls:carry-track")
            .filter(|ev| matches!(ev.fields.get(&3), Some(Value::Text(t)) if t.as_str() == "souls:lifted"))
            .filter_map(|ev| read_id(&ev.fields[&2]).ok())
            .collect()
    }

    /// The first `n` of them, or as many as there are `most` after the last join.
    fn first_lifts(&self, n: usize, most: Duration) -> Vec<Id> {
        loop {
            let mut lifted = self.lifts();
            let since = world_since(&self.w, self.from);
            if lifted.len() >= n || since > most {
                lifted.truncate(n);
                let named: Vec<_> = lifted.iter().map(|id| show(*id)).collect();
                println!("lifted {named:?} after {since:?}; said {:?}", self.said());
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
    assert_eq!(
        row.first_lifts(1, Duration::from_secs(60)),
        [row.frames[0]],
        "the one nearest to them as they set out"
    );
}

/// Six build the first bay. Its last beam goes in on the west side, and the first one they bring for it lies to the east:
/// one who holds the frame stands in its way. The frame's entry says where its holders stand, so nobody can make room, and
/// there is no way to the place with that beam. The like one to the west goes in. Before, the build went on to the next
/// frame, whose holder then stood in the beam's way for good.
#[test]
fn i9142_a_part_like_the_one_without_a_way_goes_in_from_the_other_side() {
    let held_at = Some([[-960, 0, 0], [960, 0, 0]]);
    let row = row_held("like", &[], (6, -9), &BOTH_SIDES, &[], held_at);
    let got = row.fills(5, Duration::from_secs(360));
    assert_eq!(got, row.beams[2], "the one that lies to the west");
}

/// The same bay, and its frame says nothing of its holders: whoever is in the way steps to another place beside it, both
/// hands on it, and the beam that they already carry goes in. Before, it was put down again and the like one fetched:
/// 274 s to fill the place, and 130 now.
#[test]
fn i11474_a_holder_makes_room_for_the_part_its_build_already_carries() {
    let row = row("room", &[], (6, -9), &BOTH_SIDES, &[]);
    let got = row.fills(5, Duration::from_secs(200));
    assert_eq!(
        got, row.beams[5],
        "the first one they brought, from the east"
    );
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
    assert!(row.first_lifts(1, Duration::from_secs(40)).is_empty());
    let said = row.said();
    let words = "takes 4 together; this build has 3; next: 1 more join this build";
    assert!(said.iter().any(|s| s.contains(words)), "{said:?}");
}

/// Both storeys' frames and beams stand. A timber of the upper floor slides 1.9 m over the first beam into its place,
/// farther than two hold it: two raise it, two take it over at the deck's edge and a third beyond them, each at a place
/// of their own on a deck where nobody can pass another. Two go in, one after the other.
#[test]
fn i9142_a_joined_build_hands_the_upper_floors_timbers_in() {
    let below: Vec<u64> = (1..=29).collect();
    let lie = [(5_600, 4_000), (5_600, 4_500)];
    let row = row("hand-in", &below, (6, -9), &lie, &[]);
    let mut seated = Vec::new();
    while seated.len() < lie.len() {
        let (copy, _) = served_copy(&row.w);
        let since = world_since(&row.w, row.from);
        for k in 30..=39 {
            if let Some(id) = in_slot(copy.tree(), row.site, k)
                && !seated.contains(&id)
            {
                println!("place {k} filled after {since:?}");
                seated.push(id);
            }
        }
        assert!(
            since < Duration::from_secs(900),
            "{} went in; said {:?}",
            seated.len(),
            row.said()
        );
        pass(&row.w, Duration::from_secs(1));
    }
    assert!(seated.iter().all(|id| row.beams.contains(id)));
    println!("said {:?}", row.said());
}

/// Four cannot hand one of them in: the build says that it takes five together, and nobody lifts one.
#[test]
fn i9142_a_joined_build_says_how_many_hand_a_timber_in() {
    let below: Vec<u64> = (1..=29).collect();
    let row = row("hand-in-four", &below, (4, -9), &[(5_600, 4_000)], &[]);
    assert!(row.first_lifts(1, Duration::from_secs(40)).is_empty());
    let said = row.said();
    let words = "takes 5 together; this build has 4; next: 1 more join this build";
    assert!(said.iter().any(|s| s.contains(words)), "{said:?}");
}

/// The same row with `joins` Souls, until two of them stand on the lower deck for the first beam. One of the two leaves
/// the build there, and stands on: which of the Souls.
fn one_leaves_the_deck(tag: &str, joins: u64) -> (Row, usize) {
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
        assert!(
            since < Duration::from_secs(150),
            "{up:?} went up; said {:?}",
            row.said()
        );
        pass(&row.w, Duration::from_millis(500));
    };
    let got = row.hands[up[0]].act("activity:leave", row.build, BTreeMap::new());
    println!("Soul {} leaves from above: {got:?}", up[0]);
    assert_eq!(got.kind, 1, "{got:?}");
    (row, up[0])
}

/// Another goes up for the one who left. Nobody is sent to where that one still stands: the build goes on with its other
/// beams, then says who is in the way, and once they walk off the first beam goes in too.
#[test]
fn i9142_another_goes_up_for_one_who_leaves_from_above() {
    let (mut row, left) = one_leaves_the_deck("hand-up-left", 6);
    row.says("would be taken over from. Next, ", Duration::from_secs(600));
    let (x, z) = (testworld::SITE_X - 9_000, testworld::YARD_Z);
    row.hands[left].walk_to(row.w.ground, v3(x * 1_000, 0, z * 1_000));
    row.fills(26, Duration::from_secs(900));
    println!("said {:?}", row.said());
}

/// With nobody left to go up for them, the build says how many it takes and how many it has.
#[test]
fn i9142_a_build_too_small_after_one_left_from_above_says_so() {
    let (row, _) = one_leaves_the_deck("hand-up-too-few", 4);
    let words = "takes 4 together; this build has 3; next: 1 more join this build";
    row.says(words, Duration::from_secs(60));
    println!("said {:?}", row.said());
}

/// Pallets bar the ground of the place the others wait for. Each of the three loose frames is brought for it once
/// before one of them is lifted again.
#[test]
fn i9142_each_loose_frame_is_tried_for_the_place_the_others_wait_for() {
    let row = row("each-tried", &[], (4, -9), &EAST, &[(0, 900), (0, -900)]);
    let mut lifted = row.first_lifts(3, Duration::from_secs(400));
    lifted.sort();
    let mut all = row.frames.clone();
    all.sort();
    assert_eq!(lifted, all);
}
