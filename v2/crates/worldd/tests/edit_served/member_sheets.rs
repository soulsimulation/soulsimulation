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
        &testworld::generate(1, 0).unwrap().text,
        joins,
        (x / 1000 - 9, z / 1000),
        Some(&entries),
    );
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

/// The world is started again as the one loose part, for the place `first`, has come `past` a point of its way up: it
/// comes down from there, and the same five, whose joins stand, take it up again and put it in its place.
fn started_again(tag: &str, first: usize, past: impl Fn(&Vec3) -> bool) {
    let mut one = open_from(first, tag, 5, 1);
    let crew = one.goes(past);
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
    let (start, had) = one.set_off(one.sheets[0]);
    let place = served_copy(&one.row.w).0;
    let place = (one.first as u64..)
        .take(one.names.len())
        .find(|k| in_slot(place.tree(), one.row.row, *k).is_some())
        .unwrap();
    let name = &one.names[place as usize - one.first];
    (one.row).judge(start, had, one.sheets[0], name, true);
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
