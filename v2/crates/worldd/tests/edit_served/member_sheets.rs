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
    Floor {
        build,
        first,
        sheets: (2..2 + sheets as u64).map(|k| ids[&k]).collect(),
        names: open.iter().map(|s| s.0.clone()).collect(),
        from: world_tick(&w),
        row: Deck::of(
            (w, server, socket, author),
            hands,
            (site, [stand, open].concat()),
        ),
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
            for k in FIRST as u64..FIRST as u64 + 4 {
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
                "{} of {n} sheets lie; the build told:\n{}",
                laid.len(),
                self.told().join("\n")
            );
            pass(&self.row.w, Duration::from_secs(1));
        }
        for (k, id) in laid {
            assert!(self.sheets.contains(&id));
            let (start, crew) = self.set_off(id);
            let name = &self.names[k as usize - FIRST];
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
    let mut one = floor(tag, 6, 1);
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

/// Those above are 2.00 m tall. (Two so tall on the ground never begin it: no place serves them there.)
#[test]
fn i9142_tall_bodies_lay_their_sheet_after_a_restart() {
    again_as(
        "upper-tall",
        Some(["usual", "usual", "tall", "tall", "tall"]),
        false,
    );
}

/// One of those above is wider than most, and alone holds it in the end. (Three so wide never begin it: the floors have no
/// room for them.)
#[test]
fn i9142_wide_bodies_lay_their_sheet_after_a_restart() {
    again_as(
        "upper-wide",
        Some(["usual", "usual", "usual", "usual", "wide"]),
        false,
    );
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

// TRIAL, never merged: a world stopped while a build's part comes down, somebody having let go, started by an older build.

/// `from`'s files and folders, not its sockets, copied to `to`.
fn copy_all(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let (kind, to) = (e.file_type().unwrap(), to.join(e.file_name()));
        if kind.is_dir() {
            copy_all(&e.path(), &to);
        } else if kind.is_file() {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

/// One moment of the way down: the world's folder as it stood, and what the log said of the part.
struct Moment {
    dir: PathBuf,
    tick: i64,
    phase: String,
    holders: usize,
    at: [i64; 3],
}

fn held(w: &Seeded, crew: Id) -> (String, usize) {
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    let n = t.handle(crew).and_then(|h| t.node(h));
    match n.and_then(|n| n.fields().get(&grips::F_GRIPS).and_then(Holds::read)) {
        Some(h) => (h.phase, h.holds.len()),
        None => ("no crew".to_owned(), 0),
    }
}

/// The world run on tick by tick until the part is out of `crew`'s hands, with a copy of its folder at every third
/// tick and wherever the word of who holds it changes; of those at most twelve, all with a new word among them.
fn way_down(one: &Floor, crew: Id, tag: &str) -> Vec<Moment> {
    let w = &one.row.w;
    let clock = clock_of(&w.dir).expect("the test clock");
    let (mut all, mut last): (Vec<(bool, Moment)>, _) = (Vec::new(), (String::new(), 0));
    for tick in 1..=600i64 {
        clock.lock().unwrap().run(1);
        let (parent, at) = one.row.lies(one.sheets[0]);
        if parent != Some(crew) {
            println!("{tag}: down {tick} ticks after: {at:?}");
            break;
        }
        let now = held(w, crew);
        let new = now != last;
        if new || tick % 3 == 0 {
            let dir = w.dir.with_file_name(format!("m{tick}")).join("w");
            copy_all(&w.dir, &dir);
            let (phase, holders) = now.clone();
            all.push((
                new,
                Moment {
                    dir,
                    tick,
                    phase,
                    holders,
                    at,
                },
            ));
        }
        last = now;
    }
    let step = (all.len() / 5).max(1);
    let mut kept: Vec<Moment> = (all.into_iter().enumerate())
        .filter(|(k, (new, _))| *new || k % step == 0)
        .map(|(_, (_, m))| m)
        .collect();
    kept.truncate(14);
    kept
}

/// The world of `m` started by the build `by`: the part comes to lie, nobody holds what is not there, a Soul is
/// answered and the clock goes on. What was seen, or what is wrong.
fn goes_on(by: &Path, one: &Floor, crew: Id, m: &Moment, gone: Option<usize>, sub: &str) -> String {
    let w0 = &one.row.w;
    let dir = m.dir.with_file_name(sub);
    copy_all(&m.dir, &dir);
    let w = Seeded {
        dir,
        souls: w0.souls.clone(),
        root: w0.root,
        zone: w0.zone,
        ground: w0.ground,
        wall: w0.wall.clone(),
    };
    let sheet = one.sheets[0];
    let socket = w.dir.with_file_name(format!("{sub}-s"));
    // 0.197 cannot start a world again on a test clock (it waits there for a first tick nobody asks for): it runs on the
    // machine's clock, 20 ticks a second.
    let clocked = sub != "older";
    let envs: &[(&str, &str)] = if clocked { &[("WORLDD_TEST_CLOCK", "1")] } else { &[] };
    let s = serve_by(by, &w, &socket, None, &[], envs);
    if clocked {
        on_test_clock(&w, &socket);
    }
    s.line("listening ", 120);
    let ran = std::cell::Cell::new(0i64);
    let run = |n: i64| {
        match clock_of(&w.dir) {
            Some(c) => c.lock().unwrap().run(n),
            None => std::thread::sleep(Duration::from_millis(50 * n as u64)),
        }
        ran.set(ran.get() + n);
    };
    run(1);
    let place = |w: &Seeded| {
        let (parent, _, p) = where_is(w, sheet);
        let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
        (parent, [p.x / 1000 - x, p.y / 1000, p.z / 1000 - z])
    };
    let mut down = None;
    while ran.get() < 2_400 {
        let (parent, at) = place(&w);
        if parent != Some(crew) {
            down = Some((ran.get(), at));
            break;
        }
        run(2);
    }
    let Some((after, at)) = down else {
        let (phase, n) = held(&w, crew);
        let said: Vec<String> = s.lines.try_iter().collect();
        panic!(
            "HANGS: {:?} in its crew after 120 s, {phase} by {n}; the world said:\n{}",
            place(&w).1,
            said.join("\n")
        );
    };
    run(200);
    // Who is said to hold what, over every crew the log ever named.
    let mut crews = std::collections::BTreeSet::new();
    for p in logged(&w) {
        for ev in p.effects.iter().flat_map(|e| e.events.iter().flatten()) {
            if ev.name.as_str() == grips::GRIPS {
                crews.insert(read_id(&ev.fields[&1]).unwrap());
            }
        }
    }
    let (copy, _) = served_copy(&w);
    let t = copy.tree();
    let mut holding = 0;
    for c in crews {
        let Some(n) = t.handle(c).and_then(|h| t.node(h)) else {
            continue;
        };
        let Some(h) = n.fields().get(&grips::F_GRIPS).and_then(Holds::read) else {
            continue;
        };
        if h.phase == grips::RELEASED || h.holds.is_empty() {
            continue;
        }
        holding += 1;
        let load = t.handle(h.load).and_then(|x| t.node(x));
        let load = load.unwrap_or_else(|| panic!("HOLDS NOTHING: {} is not there", show(h.load)));
        assert!(
            h.phase == grips::HELD || load.parent() == Some(c),
            "HOLDS WHAT IT HAS NOT: {} lies in {:?}, {}",
            show(h.load),
            load.parent().map(show),
            h.phase
        );
        for x in &h.holds {
            assert!(t.handle(x.body).is_some(), "HELD BY ONE WHO IS GONE: {}", show(x.body));
        }
    }
    let (parent, end) = place(&w);
    // One who is still there asks to leave the build, and is answered.
    let who = (0..w.souls.len()).rfind(|k| Some(*k) != gone).unwrap();
    let mut hand = Hand::new(&socket, &w, w.souls[who]);
    hand.sequence = 1_000;
    let got = hand.act("activity:leave", one.build, BTreeMap::new());
    assert_eq!(got.kind, 1, "NOT ANSWERED WELL: {got:?}");
    run(40);
    format!(
        "down after {after} ticks at {at:?}; 10 s later in {} at {end:?}, {holding} crews hold; a leave answered",
        parent.map(show).unwrap_or_default()
    )
}

/// Every moment, by the older build and by this one.
fn judged(one: &Floor, crew: Id, gone: Option<usize>, tag: &str) {
    let older = PathBuf::from(std::env::var_os("OLDER_WORLDD").expect("OLDER_WORLDD"));
    let all = way_down(one, crew, tag);
    let (mut wrong, mut loose) = (0, 0);
    for m in &all {
        loose += usize::from(m.phase == grips::RELEASED);
        for (sub, by) in [("older", older.as_path())] {
            let seen = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                goes_on(by, one, crew, m, gone, sub)
            }));
            let said = seen.unwrap_or_else(|e| {
                wrong += usize::from(sub == "older");
                let e = (e.downcast_ref::<String>().cloned())
                    .or_else(|| e.downcast_ref::<&str>().map(|s| (*s).to_owned()));
                format!("WRONG {}", e.unwrap_or_default())
            });
            println!(
                "MOMENT {tag} +{} {} by {} at {:?} | {sub}: {said}",
                m.tick, m.phase, m.holders, m.at
            );
        }
    }
    println!("SUM {tag}: {} moments, {loose} let go, {wrong} wrong on the older build", all.len());
    assert!(all.len() >= 3, "too few moments");
    assert_eq!(wrong, 0);
}

fn leaves_as_it_hangs(tag: &str, past: impl Fn(&Vec3) -> bool) {
    let mut one = floor(tag, 6, 1);
    let crew = one.goes(past);
    let hold = one.holders(crew);
    println!("{tag}: held by {hold:?}, the first of them leaves");
    one.row.hands[hold[0]].send_to(answers::LEAVE, None, BTreeMap::new());
    judged(&one, crew, Some(hold[0]), tag);
}

#[test]
#[ignore = "trial: needs OLDER_WORLDD"]
fn r1_letgo_one_of_two_above_leaves() {
    leaves_as_it_hangs("lg-above", |p| p.y > 3_000_000);
}

#[test]
#[ignore = "trial: needs OLDER_WORLDD"]
fn r1_letgo_one_of_two_below_leaves() {
    let x = testworld::SITE_X * 1000 - 4_000_000;
    leaves_as_it_hangs("lg-below", |p| p.y > 1_000_000 && p.x > x);
}

/// Stopped as two hold it, started again by this build, which lets go of it as it sets off, and stopped again on its
/// way down.
#[test]
#[ignore = "trial: needs OLDER_WORLDD"]
fn r1_letgo_after_a_restart() {
    let mut one = floor("lg-again", 6, 1);
    let crew = one.goes(|p| p.y > 3_000_000);
    println!("lg-again: held by {:?}", one.holders(crew));
    one.row.hands.clear();
    let _ = one.row.server.child.kill();
    let _ = one.row.server.child.wait();
    CLOCKS.lock().unwrap().remove(&one.row.w.dir);
    let socket = one.row.w.dir.with_file_name("r");
    one.row.server = serve_clocked(&one.row.w, &socket);
    one.row.server.line("listening ", 120);
    judged(&one, crew, None, "lg-again");
}
