//! #9142: the upper floor's sheets by joins. A creator has filled every place of the row of two bays and two storeys up
//! to its last joists, the four sheets of the upper floor lie beside it, and six Souls join its build once each. No one
//! sends anything after that. What the log says of each sheet from the start of its way up to its place is judged tick by
//! tick as in [`super::hand_up`]: enough hold it, each within reach, and it goes through nobody.
use super::hand_up::Deck;
use super::member_bay::{field, place, slot_kind};
use super::*;
use replica::effects::read_id;
use replica::rules::json::Value as J;
use replica::world_model::show;
use sim::activity::carry::grips::{self, Holds};
use worldd::assembly::in_slot;

const PLAN: &str = "construction/deck_row_2_storey_2.json";
/// The first of the plan's places for a sheet of the upper floor. The three after it are the others.
const FIRST: usize = 40;
/// Where the loose sheets lie, mm from the site: at both ends of the row.
const LIE: [(i64, i64); 4] = [
    (-5_900, -7_800),
    (-5_900, -9_700),
    (5_900, -7_800),
    (5_900, -9_700),
];

struct Floor {
    row: Deck,
    build: Id,
    /// The first of the plan's places that is open.
    first: usize,
    /// The loose sheets and the names of the places they are laid for.
    sheets: Vec<Id>,
    names: Vec<String>,
    /// The world's tick once the last of them had joined.
    from: i64,
}

/// The row with all its places before [`FIRST`] filled, `sheets` loose ones beside it, and `joins` Souls who start 9 m
/// west of it and join its build once each.
fn floor(tag: &str, joins: u64, sheets: usize) -> Floor {
    open_from(FIRST, tag, joins, sheets)
}

/// As [`floor`], with the places from `first` on open and a loose part for each of the first `sheets` of them.
fn open_from(first: usize, tag: &str, joins: u64, sheets: usize) -> Floor {
    open_as(first, tag, joins, sheets, None, false)
}

/// The test world's facts with the ground west of the row falling away from it by 1 in 20, to 0.2 m down 5 m west of its
/// middle, as wide as the row, and level where the loose parts lie.
fn sloped() -> String {
    let mut facts = json::parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let J::Obj(top) = &mut facts else {
        panic!("facts")
    };
    let (sx, sz) = (testworld::SITE_X / 1000, testworld::YARD_Z / 1000);
    let mut tiles = Vec::new();
    for tx in 1..=5i64 {
        for tz in -4..=2i64 {
            let mut heights = Vec::new();
            for k in 0..=20 {
                for i in 0..=20 {
                    let (x, z) = (tx * 20 + i - sx, tz * 20 + k - sz);
                    let mm: i32 = match (x, z.abs() <= 4) {
                        (-8..=-6, true) => -65 * (x + 8) as i32,
                        (-5..=-1, true) => 50 * (x + 1) as i32,
                        _ => 0,
                    };
                    heights.extend(mm.to_le_bytes());
                }
            }
            tiles.push(format!(
                r#"{{"tx":{tx},"tz":{tz},"heights":"{}","classes":"{}"}}"#,
                b64(&heights),
                b64(&[0; 400])
            ));
        }
    }
    let ground = format!(r#"{{"tileM":20,"tiles":[{}]}}"#, tiles.join(","));
    top.push(("ground".into(), json::parse(&ground).unwrap()));
    facts.to_json()
}

/// As [`open_from`], for five of the `bodies` given if they are not all as usual, and on [`sloped`] ground if it is.
fn open_as(
    first: usize,
    tag: &str,
    joins: u64,
    sheets: usize,
    bodies: Option<[&str; 5]>,
    slope: bool,
) -> Floor {
    open_plan((PLAN, &[]), first, tag, (joins, sheets), bodies, slope)
}

/// As [`open_as`], for the plan of that name: one of the content's, or one of the kinds given besides, each with its name.
fn open_plan(
    (plan, more): (&str, &[(&str, String)]),
    first: usize,
    tag: &str,
    (joins, sheets): (u64, usize),
    bodies: Option<[&str; 5]>,
    slope: bool,
) -> Floor {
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
    for (name, text) in more {
        std::fs::write(entries.join(format!("{name}.json")), text).unwrap();
    }
    let given = more.iter().find(|m| m.0 == plan).map(|m| m.1.clone());
    let plan = given.unwrap_or_else(|| std::fs::read_to_string(kinds.join(plan)).unwrap());
    let plan = json::parse(&plan).unwrap();
    let (stand, open) = (plan.get("slots").and_then(J::obj).unwrap()).split_at(first - 1);
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let w = seed_entries(
        &d,
        &match slope {
            true => sloped(),
            false => testworld::generate(1, 0).unwrap().text,
        },
        joins,
        (x / 1000 - 9, z / 1000),
        Some(&entries),
    );
    if let Some(bodies) = bodies {
        super::member_bay::install_presets(&w, bodies);
    }
    let author = creator(0xe5);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let server = serve_clocked(&w, &socket);
    server.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let mut lay = vec![(field(&plan, "kind"), (0, 0))];
    lay.extend(open.iter().map(|(_, s)| slot_kind(s)).zip(LIE).take(sheets));
    // The test world's open ground ends with the last 16 m square a thing reaches: stools far out keep it open.
    for dx in [-12_500, 0, 12_500] {
        lay.extend([-13_000, 11_000].map(|dz| ("eden:stool", (dx, dz))));
    }
    let ops: Vec<Op> = (1..)
        .zip(&lay)
        .map(|(k, (kind, (dx, dz)))| {
            let mut op = on_ground(&w, &rules, kind, ((x + dx) * 1000, (z + dz) * 1000));
            let Op::Place { name, .. } = &mut op else {
                unreachable!()
            };
            *name = k;
            op
        })
        .collect();
    let ids = place(&w, &socket, author, &ops);
    let site = ids[&1];
    let ops: Vec<Op> = (1..)
        .zip(stand)
        .map(|(k, (_, slot))| {
            let mut op = on_ground(&w, &rules, slot_kind(slot), (x * 1000, z * 1000));
            let Op::Place {
                name, parent, at, ..
            } = &mut op
            else {
                unreachable!()
            };
            *name = k;
            *parent = Ref::Node(site);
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
    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    let pin = pinned_activity(&w, "mars:carry_activity");
    let got = hands[0].act("activity:propose", site, BTreeMap::from([(1, pin)]));
    assert_eq!(got.kind, 1, "{got:?}");
    let build = created_by(&w, &got.entries, "mars:carry_activity@");
    for (k, h) in hands.iter_mut().enumerate() {
        let got = h.act("activity:join", build, BTreeMap::new());
        assert_eq!(got.kind, 1, "Soul {k}: {got:?}");
    }
    let mut row = Deck::of(
        (w, server, socket, author),
        hands,
        (site, [stand, open].concat()),
    );
    // A tall one reaches higher by as much as it is taller.
    let tall = |b: &&str| match *b {
        "tall" | "medium" => 2_000,
        "taller" => 2_100,
        _ => 1_750,
    };
    row.reach = row.reach * bodies.iter().flatten().map(tall).max().unwrap_or(1_750) / 1_750;
    // One who is wider reaches farther on the plan, as far from its edge as any.
    let wide = |b: &&str| ["wide", "medium"].contains(b);
    let more = replica::kinds::sizes::Size::Medium.reach_more_mm() * 1_000;
    let of = row.bodies.iter().zip(bodies.iter().flatten());
    row.more = of
        .filter(|(_, b)| wide(b))
        .map(|(id, _)| (*id, more))
        .collect();
    Floor {
        build,
        first,
        sheets: (2..2 + sheets as u64).map(|k| ids[&k]).collect(),
        names: open.iter().map(|s| s.0.clone()).collect(),
        from: world_tick(&row.w),
        row,
    }
}

impl Floor {
    /// What became of the build so far: each reason it gave and each thing a crew of it did with a sheet, one line each,
    /// a reason said again left out.
    fn told(&self) -> Vec<String> {
        let mut told: Vec<String> = Vec::new();
        for part in logged(&self.row.w) {
            for ev in part.effects.iter().flat_map(|e| e.events.iter().flatten()) {
                let text = |k: u64| match ev.fields.get(&k) {
                    Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
                    Some(Value::Text(t)) => t.as_str().to_owned(),
                    _ => String::new(),
                };
                let line = match ev.name.as_str() {
                    "souls:member-waiting" if ev.fields.get(&1) == Some(&self.build.to_value()) => {
                        format!("{} {}", text(2), text(3)).trim().to_owned()
                    }
                    "souls:carry-track" => {
                        let load = read_id(&ev.fields[&2]).unwrap();
                        format!("{} {}", text(3), show(load))
                    }
                    _ => continue,
                };
                if !line.is_empty() && told.last() != Some(&line) {
                    told.push(line);
                }
            }
        }
        told
    }

    /// Where in the log the last way of `sheet` to its place begins, and the crew that has it then.
    fn set_off(&self, sheet: Id) -> (usize, Id) {
        let mut last = None;
        for (n, part) in logged_all(&self.row.w).iter().enumerate() {
            for ev in part.effects.iter().flat_map(|e| e.events.iter().flatten()) {
                let is = |k: u64, v: &Value| ev.fields.get(&k) == Some(v);
                let fit = Value::Text(Name::new("souls:fit").unwrap());
                if ev.name.as_str() == "souls:carry-track"
                    && is(2, &sheet.to_value())
                    && is(3, &fit)
                {
                    last = Some((n, read_id(&ev.fields[&1]).unwrap()));
                }
            }
        }
        last.expect("a sheet that lies there was set in")
    }

    /// `n` sheets lie in the upper floor, the last within `most` of the last join, each held all the way there.
    fn lay(&self, n: usize, most: Duration) {
        let mut laid: BTreeMap<u64, Id> = BTreeMap::new();
        loop {
            let (copy, _) = served_copy(&self.row.w);
            let since = world_since(&self.row.w, self.from);
            for k in self.first as u64..(self.first + self.names.len()) as u64 {
                match in_slot(copy.tree(), self.row.row, k) {
                    Some(id) if laid.insert(k, id).is_none() => {
                        println!("place {k} filled after {since:?}");
                    }
                    _ => {}
                }
            }
            if laid.len() == n {
                break;
            }
            assert!(
                since < most,
                "{} of {n} sheets lie; they stand at {:?}; the build told:\n{}",
                laid.len(),
                (self.row.bodies.iter())
                    .map(|b| self.row.mm(*b))
                    .collect::<Vec<_>>(),
                self.told().join("\n")
            );
            pass(&self.row.w, Duration::from_secs(1));
        }
        for (k, id) in laid {
            assert!(self.sheets.contains(&id));
            let (start, crew) = self.set_off(id);
            let name = &self.names[k as usize - self.first];
            self.row.judge(start, crew, id, name, true);
        }
        self.row.nobody_jumped();
    }
}

impl Floor {
    /// Whether the one sheet is in its place.
    fn in_place(&self) -> bool {
        self.row.lies(self.sheets[0]).0 == Some(self.row.row)
    }

    /// The crew that has the one sheet, once that is on its way up past `high` mm.
    fn rises(&self, high: i64) -> Id {
        self.goes(|p| p.y > high * 1_000)
    }

    /// The crew that has the one part, once its way has come `past` a point.
    fn goes(&self, past: impl Fn(&Vec3) -> bool) -> Id {
        loop {
            let crew = self.row.lies(self.sheets[0]).0;
            let up = |c: &Id| {
                let way = super::deck::node_samples(&self.row.w, *c);
                way.last().is_some_and(&past)
            };
            assert!(!self.in_place(), "never seen there on its way");
            if let Some(crew) = crew.filter(up) {
                return crew;
            }
            let since = world_since(&self.row.w, self.from);
            let told = || self.told().join("\n");
            assert!(since < Duration::from_secs(400), "never up:\n{}", told());
            pass(&self.row.w, Duration::from_millis(200));
        }
    }
}

/// One of the two who raise a sheet asks to leave the build as it goes up. Until those who are left can do without that
/// one it holds on, and it is out in the end. The sheet hangs from too few at no moment, and the five left lay it.
#[test]
fn i9142_one_below_leaves_a_joined_build_as_the_sheet_goes_up() {
    let mut one = floor("upper-sheet-left", 6, 1);
    let crew = one.rises(2_000);
    let at = *super::deck::node_samples(&one.row.w, crew).last().unwrap();
    let far = |k: &usize| {
        let (on, p) = super::deck::body_on(&one.row.w, one.row.bodies[*k]);
        let off = (p.x - at.x).abs().max((p.z - at.z).abs());
        (on != one.row.w.ground, off)
    };
    let who = (0..6).min_by_key(far).unwrap();
    println!(
        "Soul {who} leaves with the sheet at {at:?}, {:?}",
        far(&who)
    );
    let build = one.build;
    one.row.hands[who].send("activity:leave", build, BTreeMap::new());
    let got = socket_end(&mut one.row.hands[who].s);
    println!("LEFT: {} {} {}", got.kind, got.reason, got.detail);
    println!("told:\n{}", one.told().join("\n"));
    assert_eq!(got.kind, 1, "{got:?}");
    assert_eq!(tree_members(&one.row.w, build), Some(5));
    if !one.in_place() {
        let (start, had) = one.set_off(one.sheets[0]);
        (one.row).judge(start, had, one.sheets[0], &one.names[0], false);
    }
    one.lay(1, Duration::from_secs(1_200));
}

impl Floor {
    /// Those said to hold the one part now, by their number, which `crew` has.
    fn holders(&self, crew: Id) -> Vec<usize> {
        let (copy, _) = served_copy(&self.row.w);
        let node = copy.tree().handle(crew).and_then(|h| copy.tree().node(h));
        let grips = node.and_then(|n| n.fields().get(&grips::F_GRIPS).and_then(Holds::read));
        let grips = grips.expect("a crew that holds its part");
        let who = |b: Id| self.row.bodies.iter().position(|x| *x == b).unwrap();
        grips.holds.iter().map(|h| who(h.body)).collect()
    }

    /// In the log's parts from `start` on, nobody is said to hold the one part, in `crew`'s hands, from where they do
    /// not reach it.
    fn held_in_reach(&self, start: usize, crew: Id) {
        let w = &self.row.w;
        let mut feet: BTreeMap<Id, Vec3> = BTreeMap::new();
        let mut holds: Option<Holds> = None;
        let (mut n, mut held, mut loose) = (0, 0, 0);
        let (mut far, mut low) = (0, 0);
        served_copy_by(w, &mut |copy, p| {
            let t = copy.tree();
            n += 1;
            let Some(ground) = t.handle(w.ground) else {
                return;
            };
            let part = t.handle(self.sheets[0]).and_then(|h| t.node(h));
            if n > start && part.is_some_and(|n| n.parent() == Some(crew)) {
                let pose = super::held_unstuck::carried_pose(t, self.sheets[0], w.ground).unwrap();
                match holds.as_ref().filter(|h| h.phase != grips::RELEASED) {
                    None => loose += 1,
                    Some(h) => {
                        held += 1;
                        for h in &h.holds {
                            let (at, f) = (pose.point(h.middle()).unwrap(), feet[&h.body]);
                            far = far.max(((at.x - f.x).pow(2) + (at.z - f.z).pow(2)).isqrt());
                            low = low.max(f.y - at.y);
                        }
                    }
                }
            }
            if let Some(Value::Array(rows)) = p.rest.get(&answers::BODIES) {
                for (b, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    if let Some(h) = t.handle(pose.frame.node)
                        && let Ok(x) = sim::ground::scene::xform_to(t, h, ground)
                    {
                        feet.insert(b, x.point(pose.position).unwrap());
                    }
                }
            }
            for ev in p.effects.iter().flat_map(|e| e.events.iter().flatten()) {
                if ev.name.as_str() == grips::GRIPS && ev.fields.get(&1) == Some(&crew.to_value()) {
                    holds = Holds::read(&Value::Map(ev.fields.clone()));
                }
            }
        });
        println!(
            "HELD in {held} parts of the log, in nobody's hands in {loose}: {far} µm off, {low} µm below the feet"
        );
        assert!(
            far <= 700_000 && low <= 500_000,
            "said to be held from {far} µm off, {low} µm below the feet"
        );
    }
}

/// One of those who hold the sheet, the `which`th, is gone from the world with it `past` a point of its way up. It comes
/// down where it can be taken up again, held by nobody from farther off than they reach, and the five left lay it.
fn one_gone(tag: &str, which: usize, past: impl Fn(&Vec3) -> bool) {
    gone_of(floor(tag, 6, 1), which, past);
}

/// [`one_gone`] of the six in `one`.
fn gone_of(mut one: Floor, which: usize, past: impl Fn(&Vec3) -> bool) {
    let crew = one.goes(past);
    let start = logged_all(&one.row.w).len();
    let hold = one.holders(crew);
    println!("Soul {} of {hold:?} is gone", hold[which]);
    let hand = &mut one.row.hands[hold[which]];
    hand.send_to(answers::LEAVE, None, BTreeMap::new());
    let got = socket_end(&mut hand.s);
    assert_eq!(got.kind, 1, "{got:?}");
    left_the_world(&one.row.w, one.row.bodies[hold[which]], "a retire");
    assert_eq!(tree_members(&one.row.w, one.build), Some(5));
    one.lay(1, Duration::from_secs(1_200));
    println!("told:\n{}", one.told().join("\n"));
    one.held_in_reach(start, crew);
}

/// Two on the ground carry it to the row, and the one who joined as its front is gone: the five go on without a sixth.
#[test]
fn i9142_a_joined_build_goes_on_with_its_front_carrier_gone() {
    let x = testworld::SITE_X * 1000 - 4_000_000;
    one_gone("upper-gone-front", 0, |p| p.y > 1_000_000 && p.x > x);
}

/// Two on the ground carry it to the row, and the one who joined as its back is gone.
#[test]
fn i9142_a_joined_build_goes_on_with_its_back_carrier_gone() {
    let x = testworld::SITE_X * 1000 - 4_000_000;
    one_gone("upper-gone-back", 1, |p| p.y > 1_000_000 && p.x > x);
}

/// The two above hold it alone, and the first of them is gone.
#[test]
fn i9142_a_joined_build_lays_its_sheet_with_the_first_above_gone() {
    one_gone("upper-gone-first", 0, |p| p.y > 3_000_000);
}

/// The two above hold it alone, and the second of them is gone.
#[test]
fn i9142_a_joined_build_lays_its_sheet_with_the_second_above_gone() {
    one_gone("upper-gone-second", 1, |p| p.y > 3_000_000);
}

/// The one who holds it alone is gone.
#[test]
fn i9142_a_joined_build_lays_its_sheet_with_the_last_to_hold_it_gone() {
    let (x, high) = (testworld::SITE_X * 1000 - 700_000, 3_000_000);
    one_gone("upper-gone-last", 0, |p| p.y > high && p.x > x);
}

/// The world is started again as the one loose part, for the place `first`, has come `past` a point of its way up: it
/// comes down from there, and the same five, whose joins stand, take it up again and put it in its place.
fn started_again(tag: &str, first: usize, past: impl Fn(&Vec3) -> bool) {
    let one = again(open_from(first, tag, 5, 1), false, past);
    let (start, had) = one.set_off(one.sheets[0]);
    let place = served_copy(&one.row.w).0;
    let place = (one.first as u64..)
        .take(one.names.len())
        .find(|k| in_slot(place.tree(), one.row.row, *k).is_some())
        .unwrap();
    let name = &one.names[place as usize - one.first];
    (one.row).judge(start, had, one.sheets[0], name, true);
}

/// [`started_again`] with `one`, whoever they are and wherever they stand. If one `leaves`, that is the first of those
/// who hold it, as soon as the world is there again: out of the build once the part is down, not before.
fn again(mut one: Floor, leaves: bool, past: impl Fn(&Vec3) -> bool) -> Floor {
    let crew = one.goes(past);
    let start = logged_all(&one.row.w).len();
    let hold = one.holders(crew);
    println!("held by {hold:?}");
    let sent = one.row.hands[hold[0]].sequence;
    let w = &one.row.w;
    let tick = world_tick(w);
    one.row.hands.clear();
    let _ = one.row.server.child.kill();
    let _ = one.row.server.child.wait();
    let old = super::deck::node_samples(w, crew);
    println!("RESTARTED with the part at {:?}", old.last());
    CLOCKS.lock().unwrap().remove(&w.dir);
    one.row.server = super::deck_kinds::member_part::restart_on_time(w, tick);
    one.row.server.line("listening ", 120);
    let served = std::time::Instant::now();
    if leaves {
        let (w, who) = (&one.row.w, hold[0]);
        let mut hand = Hand::new(&w.dir.with_file_name("r"), w, w.souls[who]);
        hand.sequence = sent;
        let all = tree_members(w, one.build).unwrap();
        hand.send("activity:leave", one.build, BTreeMap::new());
        let got = socket_end(&mut hand.s);
        println!("LEFT after {:?}: {got:?}", served.elapsed());
        assert_eq!(got.kind, 1, "{got:?}");
        assert_eq!(tree_members(w, one.build), Some(all - 1));
        assert_ne!(one.row.lies(one.sheets[0]).0, Some(crew), "left as it hung");
    }
    let mut down = false;
    while !one.in_place() {
        if !down && one.row.lies(one.sheets[0]).0 != Some(crew) {
            let feet = |b: &Id| super::deck::body_on(&one.row.w, *b).1;
            let feet: Vec<Vec3> = one.row.bodies.iter().map(feet).collect();
            let at = one.row.lies(one.sheets[0]);
            println!("down after {:?}: {at:?}, {feet:?}", served.elapsed());
            down = true;
        }
        if served.elapsed() >= Duration::from_secs(300) {
            let w = &one.row.w;
            let feet = one.row.bodies.iter().map(|b| super::deck::body_on(w, *b));
            let feet: Vec<_> = feet.collect();
            let said: Vec<String> = one.row.server.lines.try_iter().collect();
            panic!(
                "{:?}, {:?} in the build at {feet:?}; it told:\n{}\nthe world said:\n{}",
                one.row.lies(one.sheets[0]),
                tree_members(w, one.build),
                one.told().join("\n"),
                said.join("\n")
            );
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    println!("in its place after {:?}", served.elapsed());
    println!("told:\n{}", one.told().join("\n"));
    assert!(down, "it came down first");
    one.held_in_reach(start, crew);
    one
}

/// Those below have let go of the sheet, and the two above hold it alone.
#[test]
fn i9142_a_joined_build_lays_its_sheet_after_a_restart_on_its_way_up() {
    started_again("upper-sheet-restart", FIRST, |p| p.y > 3_000_000);
}

/// The sheet is over the floor it is handed up from, on its way in.
#[test]
fn i9142_a_joined_build_lays_its_sheet_after_a_restart_on_its_way_in() {
    let (x, high) = (testworld::SITE_X * 1000 - 1_200_000, 3_000_000);
    started_again("upper-sheet-in", FIRST, |p| p.y > high && p.x > x);
}

/// Farther in, one alone of those who take it over holds it, who reaches no place where it can be taken up again.
#[test]
fn i9142_a_joined_build_lays_its_sheet_after_a_restart_as_one_alone_holds_it() {
    let (x, high) = (testworld::SITE_X * 1000 - 700_000, 3_000_000);
    started_again("upper-sheet-alone", FIRST, |p| p.y > high && p.x > x);
}

/// The one who holds it alone then asks to leave the build as soon as the world is there again.
#[test]
fn i9142_one_alone_leaves_right_after_a_restart() {
    let (x, high) = (testworld::SITE_X * 1000 - 700_000, 3_000_000);
    let six = open_from(FIRST, "upper-sheet-alone-leaves", 6, 1);
    again(six, true, |p| p.y > high && p.x > x);
}

/// Five of the `bodies` given, or usual ones on sloped ground: the sheet is held by two, then by one alone.
fn again_as(tag: &str, bodies: Option<[&str; 5]>, slope: bool) {
    let (x, high) = (testworld::SITE_X * 1000, 3_000_000);
    for (n, from) in [-9_000_000, -700_000].into_iter().enumerate() {
        let one = open_as(FIRST, &format!("{tag}-{n}"), 5, 1, bodies, slope);
        again(one, false, |p| p.y > high && p.x > x + from);
    }
}

/// Those above are 2.00 m tall.
#[test]
fn i9142_tall_bodies_lay_their_sheet_after_a_restart() {
    again_as(
        "upper-tall",
        Some(["usual", "usual", "tall", "tall", "tall"]),
        false,
    );
}

/// One of those above is wider than most, and alone holds it in the end.
#[test]
fn i9142_wide_bodies_lay_their_sheet_after_a_restart() {
    again_as(
        "upper-wide",
        Some(["usual", "usual", "usual", "usual", "wide"]),
        false,
    );
}

/// The first two are too wide or too tall to raise it both, so another crew does, from the side where the ladder stands:
/// the sheet is not let down with an end at the ladder's foot, where nobody stands to take it up.
#[test]
fn i9142_a_sheet_comes_down_clear_of_the_ladder_after_a_restart() {
    for first in ["wide", "medium"] {
        let bodies = Some([first, "usual", "usual", "usual", "usual"]);
        let one = open_as(FIRST, &format!("upper-foot-{first}"), 5, 1, bodies, false);
        again(one, false, |p| p.y > 3_000_000);
    }
}

/// The same as one of those above is gone.
#[test]
fn i9142_a_sheet_comes_down_clear_of_the_ladder_as_one_above_goes() {
    let bodies = Some(["wide", "usual", "usual", "usual", "usual"]);
    let one = open_as(FIRST, "upper-foot-gone", 6, 1, bodies, false);
    gone_of(one, 0, |p| p.y > 3_000_000);
}

/// The ground falls away from the row where the sheet comes down.
#[test]
fn i9142_a_sheet_comes_down_on_a_slope_after_a_restart() {
    again_as("upper-slope", None, true);
}

/// A 2x4 on its way up to the same floor.
#[test]
fn i9142_a_joined_build_lays_its_joist_after_a_restart_on_its_way_up() {
    started_again("upper-joist-restart", 30, |p| p.y > 2_500_000);
}

/// A beam on its way up to the upper storey.
#[test]
fn i9142_a_joined_build_seats_its_beam_after_a_restart_on_its_way_up() {
    started_again("upper-beam-restart", 26, |p| p.y > 2_000_000);
}

/// Three are too few for a sheet. The build says once how many it takes, and says that still while its four places are
/// looked at one after another, a look round in a pass.
#[test]
fn i9142_three_hear_once_how_many_a_sheet_takes() {
    let few = floor("upper-sheets-few", 3, LIE.len());
    pass(&few.row.w, Duration::from_secs(60));
    let mut said: Vec<String> = Vec::new();
    for part in logged(&few.row.w) {
        for ev in part.effects.iter().flat_map(|e| e.events.iter().flatten()) {
            if ev.name.as_str() == "souls:member-waiting"
                && ev.fields.get(&1) == Some(&few.build.to_value())
            {
                said.push(format!("{:?}", ev.fields));
            }
        }
    }
    println!(
        "told:\n{}\nas said:\n{}",
        few.told().join("\n"),
        said.join("\n")
    );
    let told = few.told();
    assert!(
        told.last()
            .is_some_and(|t| t.contains(" together; this build has 3")),
        "{told:?}"
    );
    assert!(said.len() <= 3, "said {} times in a minute", said.len());
}

impl Floor {
    /// The floors of the lower sheets, the first of them at the row's -z end.
    fn floors_below(&self) -> Vec<Id> {
        let (copy, _) = served_copy(&self.row.w);
        let t = copy.tree();
        let slots = self.row.slots[..FIRST - 1].iter().zip(1..);
        let slots = slots.filter(|(s, _)| slot_kind(&s.1) == "mars:plywood_sheet");
        slots
            .map(|(_, k)| in_slot(t, self.row.row, k).unwrap())
            .flat_map(|sheet| t.children(t.handle(sheet).unwrap()).unwrap().to_vec())
            .map(|h| t.node(h).unwrap())
            .filter(|n| n.kind().as_str().starts_with(replica::kinds::ways::FLOOR))
            .map(|n| n.id())
            .collect()
    }

    /// A creator lays a sheet on lower sheet `which`: on its floor, or, `hung` on the ground's own node, as high.
    fn lay_above(&mut self, which: usize, hung: bool) {
        let on = self.floors_below()[which];
        let (w, (socket, author)) = (&self.row.w, self.row.creator());
        let (copy, rules) = served_copy(w);
        let (t, top) = (copy.tree(), v3(0, 19_000, 0));
        let to =
            sim::ground::scene::xform_to(t, t.handle(on).unwrap(), t.handle(w.ground).unwrap());
        let mut op = on_ground(w, &rules, "mars:plywood_sheet", (0, 0));
        let Op::Place { parent, at, .. } = &mut op else {
            unreachable!()
        };
        if hung {
            (at.position, at.support) = (to.unwrap().point(top).unwrap(), Support::None);
        } else {
            (*parent, at.position) = (Ref::Node(on), top);
            at.support = Support::Surface {
                surface: on,
                height: 19_000,
            };
        }
        let ids = super::member_bay::edit_from(w, socket, author, 1_000_000, &[op], true);
        self.sheets.extend(ids.values());
        self.from = world_tick(w);
        let lies = ids.values().map(|id| self.row.lies(*id));
        println!("it lies {:?}", lies.collect::<Vec<_>>());
    }
}

/// The only sheet lies on the floor above. Two on the ground fetch it down, and it goes up and into its place.
fn lies_above(tag: &str, which: usize, hung: bool) {
    let mut one = floor(tag, 5, 0);
    one.lay_above(which, hung);
    one.lay(1, Duration::from_secs(300));
    println!("told:\n{}", one.told().join("\n"));
}

#[test]
fn i9142_a_sheet_that_lies_on_the_floor_above_is_fetched_down_and_laid() {
    lies_above("upper-lies-0", 0, false);
}

#[test]
fn i9142_a_sheet_let_down_on_the_floor_above_is_fetched_down_and_laid() {
    lies_above("upper-lies-1", 1, true);
}

/// Whether a sheet taken from the middle of the floor above is `mm` or more on its way out.
fn out_by(mm: i64) -> impl Fn(&Vec3) -> bool {
    move |p| (p.x - testworld::SITE_X * 1000).abs() >= mm * 1_000
}

/// One of the two who fetch it down is gone as it comes out: the other is not left with it in hand.
#[test]
fn i9142_a_sheet_fetched_down_is_laid_with_one_who_fetched_it_gone() {
    let mut one = floor("upper-lies-gone", 6, 0);
    one.lay_above(1, true);
    gone_of(one, 0, out_by(300));
}

/// The world is started again as it comes out: it lies off the middle of that floor then, and is fetched from there.
#[test]
fn i9142_a_sheet_fetched_down_is_laid_after_a_restart_on_its_way_out() {
    let mut one = floor("upper-lies-again", 5, 0);
    one.lay_above(1, true);
    again(one, false, out_by(800));
}

/// A sheet lies on the floor above, and the first two of the five in the build are both as given.
fn above_for(tag: &str, first: &str) -> Floor {
    let bodies = [first, first, "usual", "usual", "usual"];
    let mut one = open_as(FIRST, tag, 5, 0, Some(bodies), false);
    one.lay_above(1, true);
    one
}

/// The first two find no way to bring it down, and are too tall to stand under the floor where it is raised from: others of
/// the build do both.
#[test]
fn i9142_a_sheet_above_that_two_tall_ones_cannot_fetch_is_laid() {
    let one = above_for("upper-lies-tall", "tall");
    one.lay(1, Duration::from_secs(400));
    println!("told:\n{}", one.told().join("\n"));
}

/// The first two bring it out and come to a stop with it: it is let down there, and is laid.
#[test]
fn i9142_a_sheet_above_that_two_wide_ones_fetch_is_laid() {
    let one = above_for("upper-lies-wide", "wide");
    one.lay(1, Duration::from_secs(300));
    println!("told:\n{}", one.told().join("\n"));
}

/// The next sheet lies on the floor from which they took over the first, and some of them are still up there.
#[test]
fn i9142_a_sheet_that_lies_on_the_floor_above_is_fetched_down_past_those_up_there() {
    let mut one = floor("upper-lies-2", 5, 1);
    one.lay(1, Duration::from_secs(300));
    let up = |b: &&Id| one.row.mm(**b)[1] > 1_000;
    assert!(one.row.bodies.iter().any(|b| up(&b)), "nobody is up there");
    one.lay_above(2, true);
    one.lay(2, Duration::from_secs(400));
    println!("told:\n{}", one.told().join("\n"));
}

/// Stools stand all over the floor from which the sheet would be taken over, so nobody has a place there, and the creator
/// clears them away again. Nothing on the ground has moved meanwhile. The build finds its places then and lays the sheet.
#[test]
fn i9142_a_joined_build_goes_on_once_the_floor_above_is_cleared() {
    let mut one = floor("upper-sheet-cleared", 5, 1);
    let (w, (socket, author)) = (&one.row.w, one.row.creator());
    let (_, rules) = served_copy(w);
    let floors = one.floors_below();
    assert_eq!(floors.len(), 4);
    let spots = [-650, 0, 650].into_iter();
    let spots = spots.flat_map(|x| [-300, 300].map(|z| v3(x * 1_000, 19_000, z * 1_000)));
    let ops: Vec<Op> = (floors.iter())
        .flat_map(|on| spots.clone().map(move |p| (*on, p)))
        .zip(1..)
        .map(|((on, p), k)| {
            let mut op = on_ground(w, &rules, "eden:stool", (0, 0));
            let Op::Place {
                name, parent, at, ..
            } = &mut op
            else {
                unreachable!()
            };
            (*name, *parent, at.position) = (k, Ref::Node(on), p);
            at.support = Support::Surface {
                surface: on,
                height: 19_000,
            };
            op
        })
        .collect();
    // Numbers no other edit of the run has.
    let stools = super::member_bay::edit_from(w, socket, author, 1_000_000, &ops, true);
    let nobody =
        |one: &Floor| (one.told().last()).is_some_and(|t| t.contains("no place on the floors"));
    pass(w, Duration::from_secs(60));
    println!("with the stools there:\n{}", one.told().join("\n"));
    assert!(nobody(&one), "{:?}", one.told());
    let ops: Vec<Op> = (stools.values())
        .map(|id| Op::Remove {
            node: Ref::Node(*id),
        })
        .collect();
    super::member_bay::edit_from(w, socket, author, 1_000_100, &ops, true);
    one.from = world_tick(w);
    one.lay(1, Duration::from_secs(300));
    println!("told:\n{}", one.told().join("\n"));
}

/// Six lay the upper floor, one sheet after another.
#[test]
fn i9142_a_joined_build_lays_its_upper_floor() {
    let all = floor("upper-floor", 6, LIE.len());
    all.lay(LIE.len(), Duration::from_secs(1_800));
    println!("told:\n{}", all.told().join("\n"));
}

/// One sheet and no more: how far a build of five comes with it.
#[test]
fn i9142_five_lay_one_sheet_of_an_upper_floor() {
    let one = floor("upper-sheet", 5, 1);
    one.lay(1, Duration::from_secs(600));
    println!("told:\n{}", one.told().join("\n"));
}

/// Five of whom the first two are as given and the others as usual lay a sheet: whoever finds no room where it is raised
/// goes up, and another raises it.
fn whoever_comes_first(first: [&str; 2]) {
    let bodies = [first[0], first[1], "usual", "usual", "usual"];
    let tag = format!("upper-{}-{}", first[0], first[1]);
    let one = open_as(FIRST, &tag, 5, 1, Some(bodies), false);
    one.lay(1, Duration::from_secs(600));
    println!("told:\n{}", one.told().join("\n"));
}

#[test]
fn i9142_a_sheet_goes_up_with_two_tall_ones_first() {
    whoever_comes_first(["tall", "tall"]);
}

#[test]
fn i9142_a_sheet_goes_up_with_two_wide_ones_first() {
    whoever_comes_first(["wide", "wide"]);
}

#[test]
fn i9142_a_sheet_goes_up_with_a_wide_and_a_tall_one_first() {
    whoever_comes_first(["medium", "tall"]);
}

impl Floor {
    /// How often the one sheet was set out with.
    fn lifted(&self) -> usize {
        let out = |t: &String| t.starts_with("souls:lift ");
        self.told().iter().filter(|t| out(t)).count()
    }
}

/// Five `bodies` lay a sheet, and it goes up at the first try.
fn at_the_first_try(tag: &str, bodies: [&str; 5]) {
    let one = open_as(FIRST, tag, 5, 1, Some(bodies), false);
    one.lay(1, Duration::from_secs(300));
    let told = one.told();
    println!("told:\n{}", told.join("\n"));
    assert_eq!(one.lifted(), 1);
    assert!(!told.iter().any(|t| t.starts_with("member.nobody-reaches")));
}

/// One who reaches less high than the others: those who do not take the sheet over there do not count, and who comes
/// last goes up only if it has to.
#[test]
fn i9142_a_sheet_goes_up_with_a_short_one_last() {
    at_the_first_try(
        "upper-short-last",
        ["usual", "usual", "usual", "usual", "short"],
    );
}

#[test]
fn i9142_a_sheet_goes_up_with_a_short_one_first() {
    at_the_first_try(
        "upper-short-first",
        ["short", "usual", "usual", "usual", "usual"],
    );
}

#[test]
fn i9142_a_sheet_goes_up_with_a_still_shorter_one() {
    at_the_first_try(
        "upper-shorter",
        ["usual", "usual", "shorter", "usual", "usual"],
    );
}

/// These two can't raise it: it goes in over the head of the one, higher than the other reaches. Others do.
#[test]
fn i9142_a_sheet_goes_up_with_a_tall_and_a_short_one_first() {
    at_the_first_try(
        "upper-tall-shorter",
        ["tall", "shorter", "usual", "usual", "usual"],
    );
}

/// One who reaches it neither from the floor above nor over the heads of those who raise it: it takes another in that
/// one's place, or a sixth.
#[test]
fn i9142_those_with_one_too_short_for_it_are_told_before_they_lift() {
    let bodies = ["shortest", "usual", "usual", "usual", "usual"];
    told_before("upper-shortest", bodies, "shorter");
}

/// The sheet goes in over their heads lower than one of them is tall, below as above: nobody lifts it with that one.
#[test]
fn i9142_those_with_one_too_tall_for_it_are_told_before_they_lift() {
    let bodies = ["taller", "usual", "usual", "usual", "usual"];
    told_before("upper-taller", bodies, "wider or taller");
}

/// None of them reaches the sheet's far holds from the floor above.
#[test]
fn i9142_those_who_all_are_too_short_are_told_before_they_lift() {
    told_before("upper-all-shorter", ["shorter"; 5], "shorter");
}

/// Five of them lay it, though the first two are too wide to raise it both. Three are told how many it takes.
#[test]
fn i9142_too_few_are_told_how_many_it_takes_whoever_they_are() {
    let bodies = Some(["wide", "wide", "usual", "usual", "usual"]);
    let mut one = open_as(FIRST, "upper-three", 5, 1, bodies, false);
    let build = one.build;
    for k in [4, 3] {
        let got = one.row.hands[k].act("activity:leave", build, BTreeMap::new());
        assert_eq!(got.kind, 1, "{got:?}");
    }
    let from = one.told().len();
    pass(&one.row.w, Duration::from_secs(20));
    let told = one.told();
    println!("told:\n{}", told.join("\n"));
    assert!(
        told[from..].iter().all(|t| !t.contains("nobody-reaches")),
        "{told:?}"
    );
    let last = told.last().unwrap();
    assert!(
        last.contains("this build has 3; next: 2 more join this build"),
        "{last}"
    );
}

/// Five of whom none finds room where the sheet is raised are told so, with who could make way for another, before any of
/// them lifts it.
#[test]
fn i9142_those_who_all_find_no_room_are_told_before_they_lift() {
    told_before("upper-all-tall", ["tall"; 5], "wider or taller");
}

/// Five `bodies` who cannot lay the sheet are told to have one join who is no `other` than most, and do not lift it.
fn told_before(tag: &str, bodies: [&str; 5], other: &str) {
    let one = open_as(FIRST, tag, 5, 1, Some(bodies), false);
    while world_since(&one.row.w, one.from) < Duration::from_secs(40) {
        pass(&one.row.w, Duration::from_secs(1));
    }
    let told = one.told();
    println!("told:\n{}", told.join("\n"));
    assert!(!told.iter().any(|t| t.starts_with("souls:")), "{told:?}");
    let said = told.last().unwrap();
    assert!(said.starts_with("member.nobody-reaches"), "{said}");
    let next = format!("; next: one no {other} than most joins, or takes the place of ");
    assert!(said.contains(&next), "{said}");
}

/// A stage 1.83 m wide and 2.01 m high that is open below and stands by itself, with a flight of steps to it, and a long
/// chest that goes across it `top` mm up: on a post 2 m over its floor, where the two on the ground do not reach its place,
/// or on its floor. No rack.
pub(super) fn stage(top: i64) -> [(&'static str, String); 4] {
    let looks = |size: [i64; 3]| {
        let [x, y, z] = size;
        format!(
            r##""looks":{{"shape":{{"round":2,"palette":{{"wood":"#a47a4c"}},"tags":["wood"],"shapes":[
              {{"kind":"box","at":[0,{},0],"size":[{x},{y},{z}],"tint":"wood"}}]}}}},
              "text":{{"card":"Wood."}},"card":{{"text":"card"}},"loose":{{"ever":true}}"##,
            y / 2
        )
    };
    let post = match top > 2_010 {
        true => format!(",[0,-1500,100,100,0,2010,{top}]"),
        false => String::new(),
    };
    let block = format!(
        r#"{{"format":"souls-entry/1","kind":"mars:stage_block","owner":"thing","motion":{{"how":"fixed"}},
          "state":{{"brace_levels":{{"n":31,"type":"int","unit":"count","default":0,"audience":{{"rule":"everyone"}}}}}},
          "points":{{"rest":{{"role":"joint","brace":"top","connector":"stage_top","mates":"chest_foot","at_mm":[0,{top},-1500]}}}},
          "geometry":{{"under":"open","bounds_mm":[1828,{top},6000],
            "solids_mm":[[0,0,914,3000,0,1910,2010],[0,2900,50,50,0,0,1910],[0,-2900,50,50,0,0,1910]{post}],
            "floors":[{{"top_mm":2010,"size_mm":[1828,6000]}}]}},{}}}"#,
        looks([1_828, 2_010, 6_000])
    );
    let steps = format!(
        r#"{{"format":"souls-entry/1","kind":"mars:stage_steps","owner":"thing","motion":{{"how":"fixed"}},
          "geometry":{{"bounds_mm":[2500,1980,900],
            "solids_mm":[[0,-431,1250,19,0,0,1980],[0,431,1250,19,0,0,1980]],
            "stairs":[{{"from_mm":[-1250,0],"to_mm":[1250,0],"bottom_mm":0,"top_mm":2010,"width_mm":900}}],
            "floors":[{{"top_mm":2010,"size_mm":[500,900],"at_mm":[1500,0]}}]}},{}}}"#,
        looks([2_500, 1_980, 900])
    );
    let grips: String = [(-500, -350), (500, -350), (-500, 350), (500, 350)]
        .iter()
        .chain(&[(-900, -250), (-900, 250), (900, -250), (900, 250)])
        .enumerate()
        .map(|(k, (x, z))| {
            let (role, hands) = match k < 4 {
                true => ("grip", ""),
                false => ("hand_over", r#","hand_offsets_mm":[[0,0,-50],[0,0,50]]"#),
            };
            format!(r#","{role}_{k}":{{"role":"{role}","at_mm":[{x},9,{z}]{hands}}}"#)
        })
        .collect();
    let crew = |n: u64, name: &str| {
        format!(
            r#""{name}":{{"n":{n},"type":"int","unit":"count","default":2,"audience":{{"rule":"everyone"}}}}"#
        )
    };
    let chest = format!(
        r#"{{"format":"souls-entry/1","kind":"mars:long_chest","owner":"thing","state":{{{},{}}},
          "links":{{"joint":{{"n":1,"from":"mars:stage_block","most":1,"most_per":4,"audience":{{"rule":"everyone"}}}}}},
          "points":{{"feet":{{"role":"joint","connector":"chest_foot","mates":"stage_top","at_mm":[0,0,0]}},
            "grip_back":{{"role":"grip","at_mm":[-900,9,0]}},
            "grip_front":{{"role":"grip","at_mm":[900,9,0]}}{grips}}},
          "crew":{{"carry_mm":[[-1250,0,0],[1250,0,0]]}},"motion":{{"how":"two_souls"}},
          "geometry":{{"bounds_mm":[1800,40,700]}},{}}}"#,
        crew(28, "hold_crew"),
        crew(29, "carry_crew"),
        looks([1_800, 40, 700])
    );
    let slot = |name: &str, kind: &str, [x, y, z]: [i64; 3]| {
        let joins = match name {
            "chest" => r#","joins":[{"to":"block","own":"feet","its":"rest"}]"#,
            _ => "",
        };
        format!(
            r#""{name}":{{"admits":"thing","kinds":["mars:{kind}"],"most":1,"at_mm":[{x},{y},{z}]{joins}}}"#
        )
    };
    let plan = format!(
        r#"{{"format":"souls-entry/1","kind":"mars:stage_plan","owner":"thing","motion":{{"how":"fixed"}},
          "slots":{{{},{},{}}},"children":{{"build":{{"kind":"mars:carry_activity","most":1}},
            "take_apart":{{"kind":"mars:take_apart_activity","most":1}}}},
          "geometry":{{"bounds_mm":[8000,3000,6200]}},{}}}"#,
        slot("block", "stage_block", [0, 0, 0]),
        slot("stairs", "stage_steps", [-2_164, 0, 2_400]),
        slot("chest", "long_chest", [0, top, -1_500]),
        looks([2_400, 10, 6_000])
    );
    [
        ("stage_plan", plan),
        ("stage_block", block),
        ("stage_steps", steps),
        ("long_chest", chest),
    ]
}

/// The same with no rack: five hand a long chest up over a stage, two like `first` before the others.
fn over_a_stage(first: &str) {
    let bodies = [first, first, "usual", "usual", "usual"];
    let plan = ("stage_plan", &stage(4_010)[..]);
    let one = open_plan(
        plan,
        3,
        &format!("stage-{first}"),
        (5, 1),
        Some(bodies),
        false,
    );
    one.lay(1, Duration::from_secs(300));
    let told = one.told();
    println!("told:\n{}", told.join("\n"));
    let down = |t: &String| t.starts_with("souls:set-down");
    assert!(!told.iter().any(down), "it goes up at once");
}

#[test]
fn i9142_a_long_chest_goes_up_over_a_stage() {
    over_a_stage("usual");
}

#[test]
fn i9142_a_long_chest_goes_up_over_a_stage_with_two_tall_ones_first() {
    over_a_stage("tall");
}

#[test]
fn i9142_a_long_chest_goes_up_over_a_stage_with_two_wide_ones_first() {
    over_a_stage("wide");
}

/// The chest goes onto the stage's floor, which two reach from the ground, one of them under it. Two tall ones who come
/// first find no way there, and two others do it.
#[test]
fn i9142_others_carry_it_where_two_tall_ones_find_no_way() {
    let bodies = ["tall", "tall", "usual", "usual", "usual"];
    let plan = ("stage_plan", &stage(2_010)[..]);
    let one = open_plan(plan, 3, "stage-low", (5, 1), Some(bodies), false);
    one.lay(1, Duration::from_secs(300));
    println!("told:\n{}", one.told().join("\n"));
}

/// The chest lies on the stage's own floor, off its place there. Two fetch it down and lay it, and it goes into neither of
/// them on its way in (#9142).
#[test]
fn i9142_a_long_chest_that_lies_on_a_low_stage_goes_into_nobody() {
    let plan = ("stage_plan", &stage(2_010)[..]);
    let mut one = open_plan(plan, 3, "stage-lies", (5, 0), None, false);
    let (w, (socket, author)) = (&one.row.w, one.row.creator());
    let (copy, rules) = served_copy(w);
    let t = copy.tree();
    let block = in_slot(t, one.row.row, 1).unwrap();
    let on = (t.children(t.handle(block).unwrap()).unwrap().iter())
        .map(|h| t.node(*h).unwrap())
        .find(|n| n.kind().as_str().starts_with(replica::kinds::ways::FLOOR))
        .unwrap()
        .id();
    let mut op = on_ground(w, &rules, "mars:long_chest", (0, 0));
    let Op::Place { parent, at, .. } = &mut op else {
        unreachable!()
    };
    (*parent, at.position) = (Ref::Node(on), v3(0, 2_010_000, 600_000));
    at.support = Support::Surface {
        surface: on,
        height: 2_010_000,
    };
    let ids = super::member_bay::edit_from(w, socket, author, 2_000_000, &[op], true);
    let from = world_tick(w);
    one.sheets.extend(ids.values());
    one.from = from;
    one.lay(1, Duration::from_secs(300));
    println!("told:\n{}", one.told().join("\n"));
}

/// So too with one among them who reaches less high than most, who is asked last.
#[test]
fn i9142_others_carry_it_with_a_short_one_among_them() {
    let bodies = ["tall", "tall", "shorter", "usual", "usual"];
    let plan = ("stage_plan", &stage(2_010)[..]);
    let one = open_plan(plan, 3, "stage-low-short", (5, 1), Some(bodies), false);
    one.lay(1, Duration::from_secs(300));
    println!("told:\n{}", one.told().join("\n"));
}

/// A flight of steps stands on both sides of the stage for a minute, so nobody comes to the chest's place. Once they are
/// gone it is laid, whoever has tried it.
fn shut_for_a_minute(tag: &str, n: u64, bodies: [&str; 5]) {
    let plan = ("stage_plan", &stage(2_010)[..]);
    let one = open_plan(plan, 3, tag, (n, 1), Some(bodies), false);
    let (w, (socket, author)) = (&one.row.w, one.row.creator());
    let (_, rules) = served_copy(w);
    let steps = |(k, x): (u64, i64)| {
        let at = (testworld::SITE_X + x, testworld::YARD_Z - 1_500);
        let mut op = on_ground(w, &rules, "mars:stage_steps", (at.0 * 1000, at.1 * 1000));
        let Op::Place { name, .. } = &mut op else {
            unreachable!()
        };
        *name = k;
        op
    };
    let ops: Vec<Op> = [(1, -2_250), (2, 2_250)].map(steps).into();
    let ids = super::member_bay::edit_from(w, socket, author, 1_000_000, &ops, true);
    pass(w, Duration::from_secs(60));
    // What stands on them goes with them.
    let node = |k: u64| Op::Remove {
        node: Ref::Node(ids[&k]),
    };
    let ops: Vec<Op> = [1, 2].map(node).into();
    super::member_bay::edit_from(w, socket, author, 1_000_100, &ops, true);
    println!("told so far:\n{}", one.told().join("\n"));
    one.lay(1, world_since(w, one.from) + Duration::from_secs(150));
    println!("told:\n{}", one.told().join("\n"));
}

#[test]
fn i9142_five_with_a_short_one_go_on_once_the_way_is_open() {
    let bodies = ["usual", "usual", "usual", "usual", "short"];
    shut_for_a_minute("stage-shut-short", 5, bodies);
}

#[test]
fn i9142_six_with_a_shorter_one_go_on_once_the_way_is_open() {
    let bodies = ["usual", "usual", "usual", "usual", "shorter"];
    shut_for_a_minute("stage-shut-shorter", 6, bodies);
}

#[test]
fn i9142_five_go_on_once_the_way_is_open() {
    shut_for_a_minute("stage-shut", 5, ["usual"; 5]);
}

/// Five who are all tall find no way under the stage with a chest. They try it ever more seldom, and the build says who
/// could do it in their stead.
#[test]
fn i9142_five_tall_ones_try_a_low_way_ever_more_seldom() {
    let bodies = ["tall"; 5];
    let plan = ("stage_plan", &stage(2_010)[..]);
    let one = open_plan(plan, 3, "stage-tall-five", (5, 1), Some(bodies), false);
    pass(&one.row.w, Duration::from_secs(900));
    let told = one.told();
    println!("told:\n{}", told.join("\n"));
    let lifted = told.iter().filter(|t| t.starts_with("souls:lifted"));
    let times = lifted.count();
    assert!((2..=5).contains(&times), "{times} times in 15 minutes");
    let next = "; next: one no wider or taller than most joins, or takes the place of ";
    let said = told.iter().rfind(|t| t.contains(" is passed over until "));
    assert!(said.is_some_and(|t| t.contains(next)), "{said:?}");
}
