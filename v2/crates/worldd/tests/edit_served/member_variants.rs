//! #6503: the joined build in the ways a live sitting varies it, every night. `member_bay.rs` a1 proves one build: four
//! Souls beside the stock, joining together, nobody else near. Here the same plan is built with who joins when, from
//! where, the stock and the bystanders each changed in turn. The plan is an argument: the shade runs the same code.
//!
//! Every run writes one row, passed or not ([`Row`]): places filled, joints made, leaves answered, the longest time the
//! build stood still with no reason published on its node, and the ticks in which a body's middle was over stock lying
//! loose (what #8555 waits on: a count, not a bar).
//!
//! A variant that fails is marked `gap: #n` with its open issue: the nightly table says NOT PROVED for it (ci.sh
//! `gap_rows`). Whoever fixes the issue runs it by name with `--ignored` and marks it `nightly` again once it passes.
use super::member_bay::{field, number, pinned, place, slot_kind, staging};
use super::member_unloaded::flat;
use super::*;
use replica::effects::Part;
use replica::rules::json::Value as J;
use replica::tree::{Place, Tree};
use replica::world_model::plain;
use sim::activity::F_MEMBER_WAIT;
use sim::activity::carry::{F_LOAD, grips};
use std::collections::BTreeSet;
use worldd::assembly::in_slot;
use worldd::engine::steps::F_MEMBER_ACTIVITY;

const DECK: (&str, &str, usize) = (
    "construction/deck_single",
    "25b40358da65b4dfdf6399146e89ae2353ba07c4364900533e7a4f65f3443d1f",
    24,
);
const SHADE: (&str, &str, usize) = (
    "carpentry/shade_site",
    "43b55aaebfc99e8dc79407c4f5484a9936ee996a748279f82377b4871fdb877f",
    6,
);
/// The longest a build may stand still without a published reason, ticks (10 s).
const QUIET_MOST: i64 = 10_000_000 / TICK_US;
/// A build that fills no place for this long has stopped, ticks (4 minutes). A bound on the test, not a rule of the build.
const STOPPED: i64 = 240_000_000 / TICK_US;
/// A run takes no more real time than this: the leg has a limit of its own, and says nothing more once past it.
const REAL_MOST: Duration = Duration::from_secs(12 * 60);
/// A leave is answered within this much world time once every place is filled, ticks (1 minute).
const LEAVE_MOST: i64 = 60_000_000 / TICK_US;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stock {
    /// Where the plan's fixture lists it.
    Listed,
    /// Every piece this many mm off its listed point, each the next way round; the first goes this many quarter turns
    /// on from +x.
    Off(i64, usize),
    /// Laid out from the plan by `tools/playtest/rack-bay/layout-stock.mjs`.
    FromPlan,
}

struct Variant {
    plan: (&'static str, &'static str, usize),
    /// The order in which the four send `join`.
    order: [usize; 4],
    stock: Stock,
    /// The fourth join comes this long after the third.
    fourth_after: Duration,
    /// The four start 15 m from the plan, the stock between them and it.
    far: bool,
    /// One carrier leaves with a part in its hands, and a fifth Soul joins.
    change: bool,
    /// A Soul that never joins stands where a carrier must. It moves off once the world has said for 15 s why it waits.
    bystander: bool,
}

const PLAIN: Variant = Variant {
    plan: DECK,
    order: [0, 1, 2, 3],
    stock: Stock::Listed,
    fourth_after: Duration::ZERO,
    far: false,
    change: false,
    bystander: false,
};

#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_1_the_joins_come_in_another_order() {
    let order = [3, 1, 0, 2];
    run("join order", "v1", Variant { order, ..PLAIN });
}

#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_2_the_fourth_joins_a_minute_after_the_third() {
    let fourth_after = Duration::from_secs(60);
    run(
        "fourth a minute late",
        "v2",
        Variant {
            fourth_after,
            ..PLAIN
        },
    );
}

#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_3_the_four_join_from_15_m_beyond_the_stock() {
    run("join from 15 m", "v3", Variant { far: true, ..PLAIN });
}

#[test]
#[ignore = "gap: #9202"]
fn variant_4_the_stock_is_laid_out_from_the_plan() {
    let stock = Stock::FromPlan;
    run("stock from the plan", "v4", Variant { stock, ..PLAIN });
}

#[test]
#[ignore = "gap: #9202"]
fn variant_5_every_piece_lies_off_its_listed_point() {
    let stock = Stock::Off(300, 0);
    run("stock 0.3 m off", "v5", Variant { stock, ..PLAIN });
}

/// Every piece 0.2 m off its listed point, in each of the four ways round: which piece lies nearer whose way differs
/// with each. Before #9244 three of the four did not finish: two stopped at 3 of 13 places, one at 12.
#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_9_every_piece_lies_a_little_off_the_first_way_round() {
    off("stock 0.2 m off", "v9a", 0);
}

#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_9_every_piece_lies_a_little_off_the_second_way_round() {
    off("stock 0.2 m off, a quarter round", "v9b", 1);
}

#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_9_every_piece_lies_a_little_off_the_third_way_round() {
    off("stock 0.2 m off, half round", "v9c", 2);
}

#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_9_every_piece_lies_a_little_off_the_fourth_way_round() {
    off("stock 0.2 m off, three quarters round", "v9d", 3);
}

fn off(name: &'static str, tag: &str, turns: usize) {
    let stock = Stock::Off(200, turns);
    run(name, tag, Variant { stock, ..PLAIN });
}

#[test]
#[ignore = "gap: #9201"]
fn variant_6_one_leaves_while_carrying_and_a_fifth_joins() {
    let change = true;
    run(
        "one leaves, a fifth joins",
        "v6",
        Variant { change, ..PLAIN },
    );
}

#[test]
#[ignore = "gap: #9185"]
fn variant_7_a_bystander_stands_where_a_carrier_must() {
    let bystander = true;
    run("bystander", "v7", Variant { bystander, ..PLAIN });
}

#[test]
#[ignore = "nightly: a whole joined build (#6503)"]
fn variant_shade_a_plan_that_is_no_rack() {
    run(
        "the shade",
        "vs",
        Variant {
            plan: SHADE,
            ..PLAIN
        },
    );
}

/// The shade's stock laid out as a site list lays it: its bents lie on the ground and are raised (#9133), where the
/// listed stock stands them up.
#[test]
#[ignore = "gap: #9172"]
fn variant_shade_from_stock_laid_out_from_the_plan() {
    let v = Variant {
        plan: SHADE,
        stock: Stock::FromPlan,
        ..PLAIN
    };
    run("the shade, stock from the plan", "vl", v);
}

/// One run's result, written when it goes, a panic among the ways it can. In the nightly leg (`NIGHTLY_ROWS` names a
/// file) it goes straight to the job's log, past the test's captured output, so a leg cut off at its time limit has said
/// it, and to that file, for the run's summary.
struct Row {
    name: &'static str,
    plan: String,
    places: (usize, usize),
    joints: (usize, usize),
    leaves: (usize, usize),
    quiet: i64,
    /// What the build was at when it stood still the longest.
    quiet_at: String,
    in_stock: i64,
    from: i64,
    now: i64,
    faults: Vec<String>,
}

impl Drop for Row {
    fn drop(&mut self) {
        let s = |ticks: i64| ticks as f64 * TICK_US as f64 / 1e6;
        if std::thread::panicking() && self.faults.is_empty() {
            self.faults.push("the test panicked".into());
        }
        let line = format!(
            "| {} | {} | {}/{} | {}/{} | {}/{} | {:.1} s | {} | {:.0} s | {} |",
            self.name,
            self.plan,
            self.places.0,
            self.places.1,
            self.joints.0,
            self.joints.1,
            self.leaves.0,
            self.leaves.1,
            s(self.quiet),
            self.in_stock,
            s(self.now - self.from),
            if self.faults.is_empty() {
                "pass".into()
            } else {
                format!("FAIL: {}", self.faults.join("; ").replace(['|', '\n'], " "))
            }
        );
        eprintln!("{line}");
        if let Some(file) = std::env::var_os("NIGHTLY_ROWS") {
            let _ = std::io::stderr().write_all(format!("nightly row: {line}\n").as_bytes());
            let mut f = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(file)
                .expect("the rows' file");
            // One write a row: the variants run side by side.
            f.write_all(format!("{line}\n").as_bytes()).expect("a row");
        }
    }
}

/// The boxes a kind fills, mm, in its own frame: its solids, else its bounds, standing on its origin.
fn boxes(entry: &J) -> Vec<[[i64; 2]; 3]> {
    let ints = |v: &J| -> Vec<i64> {
        v.arr()
            .unwrap()
            .iter()
            .map(|n| match n {
                J::Int(i) => i64::try_from(*i).unwrap(),
                other => panic!("a whole number: {other:?}"),
            })
            .collect()
    };
    let g = entry.get("geometry").expect("a geometry");
    if let Some(solids) = g.get("solids_mm").and_then(J::arr)
        && !solids.is_empty()
    {
        return solids
            .iter()
            .map(|s| {
                let [x, z, hx, hz, yaw, low, high] = ints(s)[..] else {
                    panic!("a solid of seven numbers")
                };
                assert_eq!(yaw % 90_000, 0, "a solid square to its kind");
                let (hx, hz) = if yaw % 180_000 == 0 {
                    (hx, hz)
                } else {
                    (hz, hx)
                };
                [[x - hx, x + hx], [low, high], [z - hz, z + hz]]
            })
            .collect();
    }
    let [w, h, d] = ints(g.get("bounds_mm").expect("bounds"))[..] else {
        panic!("three bounds")
    };
    vec![[[-w / 2, w / 2], [0, h], [-d / 2, d / 2]]]
}

/// A hand said past its arm: the phase, which body, how far past (µm), and where.
type Short = (String, usize, i64, String);

/// How far past its arm a hand on `part` may be said while a crew only carries it, µm (#9225). A wide part is taken up
/// to its place over the crew's heads from where its grips have them stand, and at the end no point of it is within
/// their arms: a sheet's edge by 21 mm at the most, for 5 s; the cloth's by 101 mm, for a third of a second. The world
/// then says the points nearest them. Every other part's hands are within the arm at every tick.
fn short_of(part: &str) -> i64 {
    match part {
        p if p.starts_with("sheet_") => 25_000,
        p if p.starts_with("cloth") => 110_000,
        _ => 0,
    }
}

/// The hands crew `crew`'s holds say on its load that their body's arm does not reach (#9225), `feet` being where each
/// of `bodies` stands. Hands let go are said no more.
fn out_of_arm(t: &Tree, crew: Id, bodies: &[Id], feet: &[Vec3]) -> Vec<Short> {
    use sim::activity::carry::arms;
    let holds = t
        .handle(crew)
        .and_then(|h| t.node(h))
        .and_then(|n| grips::Holds::read(n.fields().get(&grips::F_GRIPS)?))
        .filter(|h| h.phase != grips::RELEASED);
    let Some(h) = holds else {
        return Vec::new();
    };
    let load = t.handle(h.load).expect("the load");
    // Carried, it is in its crew's own frame; held where it stands, in its place in another thing.
    let carried = t.node(load).and_then(|n| n.parent()) == Some(crew);
    let at = |p: Vec3| {
        if carried {
            body_steps::in_world(t, h.load, p).expect("a carried load's place")
        } else {
            let x = sim::ground::scene::xform_to(t, load, t.root()).expect("a load's place");
            x.point(p).expect("a point")
        }
    };
    let mut out = Vec::new();
    for hold in &h.holds {
        let Some(k) = bodies.iter().position(|b| *b == hold.body) else {
            continue;
        };
        let hands = hold.hands.map(&at);
        let holder = arms::Holder {
            body: hold.body,
            feet: feet[k],
            build: sim::slots::STANDARD_BUILD,
        };
        let past = arms::Reach::new(holder, at(hold.middle())).beyond(hands);
        if past > 0 {
            let mm = |p: Vec3| [p.x, p.y, p.z].map(|v| v / 1000);
            let off = hands.map(|p| mm(p.minus(feet[k]).expect("near")));
            out.push((
                h.phase.clone(),
                k,
                past,
                format!("{} mm past its arm, {off:?} mm from its feet", past / 1000),
            ));
        }
    }
    out
}

/// Whether feet at `at` are over (within 0.3 m above the ground) one of `boxes` lying with the pose `p`.
fn over(boxes: &[[[i64; 2]; 3]], p: Place, at: Vec3) -> bool {
    flat(at, p.position) < 4 * M
        && (0..=60).any(|k| {
            let v = v3(at.x, at.y + k * 5_000, at.z)
                .minus(p.position)
                .and_then(|v| p.orientation.unrotate(v))
                .unwrap();
            boxes.iter().any(|b| {
                [v.x, v.y, v.z]
                    .iter()
                    .zip(b)
                    .all(|(v, [low, high])| (low * 1000..=high * 1000).contains(v))
            })
        })
}

/// The plan's stock as `layout-stock.mjs` lays it out round Souls who stand at `people` (mm from the plan):
/// (place, dx, dz, yaw), as [`staging`] says it.
fn from_plan(root: &Path, plan: &Path, people: &[(i64, i64)]) -> Vec<(String, i64, i64, i64)> {
    const LAY: &str = r"
import { readFileSync, readdirSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
const [root, plan, people] = process.argv.slice(1);
const { layoutStock } = await import(pathToFileURL(`${root}/tools/playtest/rack-bay/layout-stock.mjs`));
const read = f => JSON.parse(readFileSync(f, 'utf8'));
const kindEntries = new Map(['construction', 'carpentry'].flatMap(d => readdirSync(`${root}/content/kinds/${d}`)
  .filter(f => f.endsWith('.json')).map(f => read(`${root}/content/kinds/${d}/${f}`))).map(e => [e.kind, e]));
const out = layoutStock(read(plan), [0, 0, 0], { kindEntries, startingPeopleMm: JSON.parse(people) });
if (!out.ok) { console.error(JSON.stringify(out)); process.exit(1); }
for (const r of out.rows) console.log([r.place, r.atMm[0], r.atMm[2], r.yawMdeg].join(' '));
";
    let people = format!(
        "[{}]",
        people
            .iter()
            .map(|(x, z)| format!("[{x},{z}]"))
            .collect::<Vec<_>>()
            .join(",")
    );
    let out = Command::new("node")
        .args(["--input-type=module", "-e", LAY])
        .arg(root)
        .arg(plan)
        .arg(people)
        .output()
        .expect("node runs");
    assert!(
        out.status.success(),
        "the layout: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| {
            let mut w = l.split(' ');
            let place = w.next().unwrap().to_owned();
            let mut n = || w.next().unwrap().parse::<f64>().unwrap().round() as i64;
            (place, n(), n(), n())
        })
        .collect()
}

fn run(name: &'static str, tag: &str, v: Variant) {
    let d = scratch(tag);
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap();
    let kinds = root.join("content/kinds");
    let (file, hash, joints) = v.plan;
    let plan_file = kinds.join(format!("{file}.json"));
    let plan = pinned(&plan_file, hash);
    let slots = plan.get("slots").unwrap().obj().unwrap();
    let n = slots.len();
    let mut row = Row {
        name,
        plan: field(&plan, "kind").to_owned(),
        places: (0, n),
        joints: (0, joints),
        leaves: (0, 4),
        quiet: 0,
        quiet_at: String::new(),
        in_stock: 0,
        from: 0,
        now: 0,
        faults: Vec::new(),
    };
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
    std::fs::copy(
        kinds.join("body/humanoid.json"),
        entries.join("humanoid.json"),
    )
    .unwrap();
    // Six Souls are born in a ring a metre round this point: the four beside the stock, then the one who proposes the
    // build and one more, who first walk out of the way.
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let people = [
        (-3000, -5000),
        (-3500, -4134),
        (-4500, -4134),
        (-5000, -5000),
        (-10_000, -7_500),
        (-10_000, -5_500),
    ];
    let w = seed_entries(
        &d,
        &testworld::generate(1, 0).unwrap().text,
        6,
        (x / 1000 - 4, z / 1000 - 5),
        Some(&entries),
    );
    let content = J::Obj(seeded_entries(&w));
    let structure = sim::structure::Structure::from_entries(&content);
    let author = creator(0xe3);
    static_creator(&w, author.0);
    let socket = d.join("s");
    let server = serve_clocked(&w, &socket);
    server.line("listening ", 120);
    let point = |dx: i64, dz: i64| v3((x + dx) * 1000, 0, (z + dz) * 1000);

    // The plan and its stock.
    let mut rows = match v.stock {
        Stock::FromPlan => from_plan(&root, &plan_file, &people),
        _ => staging(slots, &root, n == 13),
    };
    if let Stock::Off(by, turns) = v.stock {
        for (k, r) in rows.iter_mut().enumerate() {
            let (dx, dz) = [(by, 0), (0, by), (-by, 0), (0, -by)][(k + turns) % 4];
            (r.1, r.2) = (r.1 + dx, r.2 + dz);
        }
    }
    assert_eq!(rows.iter().map(|r| &r.0).collect::<BTreeSet<_>>().len(), n);
    eprintln!("{name}: stock {rows:?}");
    let (_, rules) = served_copy(&w);
    let ground = |k: &str, dx, dz| on_ground(&w, &rules, k, ((x + dx) * 1000, (z + dz) * 1000));
    let labels: Vec<String> = rows.iter().map(|r| r.0.clone()).collect();
    let mut ops = vec![ground(field(&plan, "kind"), 0, 0)];
    for (label, dx, dz, yaw) in rows {
        let kind = slot_kind(&slots[number(slots, &label) as usize - 1].1);
        let mut op = ground(kind, dx, dz);
        let Op::Place { name, at, .. } = &mut op else {
            unreachable!()
        };
        *name = ops.len() as u64 + 1;
        at.orientation = Quat::from_yaw_mdeg(yaw).unwrap();
        ops.push(op);
    }
    let ids = place(&w, &socket, author, &ops);
    let site = ids[&1];
    // Names past these are the pieces a kind comes with.
    let stock: BTreeSet<Id> = (2..=n as u64 + 1).map(|name| ids[&name]).collect();
    assert_eq!(stock.len(), n);

    // Where everybody starts.
    let mut hands = [0, 1, 2, 3, 4, 5].map(|k| Hand::new(&socket, &w, w.souls[k]));
    let go = |hand: &mut Hand, to: Vec3, what: &str| {
        hand.walk_to(w.ground, to);
        let got = socket_end(&mut hand.s);
        assert_eq!(got.kind, 1, "{what}: {got:?}");
        let off = flat(body_at(&w, body_of(&w, hand.soul)), to);
        assert!(off <= sim::orders::ARRIVED, "{what}: {off} µm short");
    };
    // A Soul has its body from its first intent on, so each walks to its place, the four beside the stock too.
    for (k, hand) in hands.iter_mut().enumerate() {
        let to = match k {
            0..4 if v.far => point(15_000, k as i64 * 1_500 - 2_250),
            _ => point(people[k].0, people[k].1),
        };
        go(hand, to, &format!("Soul {k} to its starting place"));
    }
    let bodies = [0, 1, 2, 3, 4, 5].map(|k| body_of(&w, w.souls[k]));
    if v.bystander {
        // The first place's part, as the world lies it: where its entry stands the carrier at its far end.
        let (copy, _) = served_copy(&w);
        let t = copy.tree();
        let first = slot_kind(&slots[0].1);
        let node = stock
            .iter()
            .map(|id| t.node(t.handle(*id).unwrap()).unwrap())
            .find(|p| plain(p.kind().as_str()) == first)
            .expect("the first place's stock");
        let crew = replica::kinds::crew::Crew::read(content.get(first).unwrap())
            .unwrap()
            .expect("a crew section");
        assert_eq!(crew.put_off_mm, None, "its carriers stand on its line");
        let [_, [cx, cy, cz]] = crew.carry_mm.expect("its carriers' places");
        let p = node.place().unwrap();
        let at = p
            .orientation
            .rotate(v3(cx * 1000, cy * 1000, cz * 1000))
            .and_then(|c| p.position.plus(c))
            .unwrap();
        go(&mut hands[5], v3(at.x, 0, at.z), "the bystander");
    }

    // The build, read from the log as the world writes it.
    let mut log = std::fs::File::open(w.dir.join("log")).unwrap();
    let mut base = Vec::new();
    log.read_to_end(&mut base).unwrap();
    let initial = sim::log::recover(&base).unwrap();
    let mut cursor = sim::log::At {
        record: initial.first + initial.records.len() as u64,
        offset: initial.end as u64,
        crc: initial.last_crc,
    };
    let (mut copy, _) = served_copy(&w);
    let mut feet = bodies.map(|b| body_at(&w, b));
    let pin = pinned_activity(&w, "mars:carry_activity");
    let got = hands[4].act("activity:propose", site, BTreeMap::from([(1, pin)]));
    assert_eq!(got.kind, 1, "proposed: {got:?}");
    let parent = created_by(&w, &got.entries, "mars:carry_activity@");
    // A join. A Soul told that it stands too far from the build's first member does what that says: it walks over, to
    // 5 m from it, and joins again (twice at most), so that the rest of the build is seen. The run has failed all the
    // same: one join per Soul is the rule.
    let told = std::cell::Cell::new(0);
    let join = |hand: &mut Hand| loop {
        hand.send("activity:join", parent, BTreeMap::new());
        let got = socket_end(&mut hand.s);
        if got.kind == 2 && got.reason == "together.too-far" && told.get() < 2 {
            told.set(told.get() + 1);
            let (copy, _) = served_copy(&w);
            let t = copy.tree();
            let node = t.node(t.handle(parent).unwrap()).unwrap();
            let crew = replica::activity::Node::from_fields(node.fields()).unwrap();
            let (first, own) = (
                body_at(&w, crew.members[0].body),
                body_at(&w, body_of(&w, hand.soul)),
            );
            let d = flat(first, own);
            eprintln!("{name}: told {:?}: walks over and joins again", got.detail);
            let to = |a: i64, b: i64| a + (b - a) * 5_000 / (d / 1000);
            hand.walk_to(w.ground, v3(to(first.x, own.x), 0, to(first.z, own.z)));
            let got = socket_end(&mut hand.s);
            assert_eq!(got.kind, 1, "walked over: {got:?}");
            continue;
        }
        assert_eq!(got.kind, 1, "joined: {got:?}");
        break;
    };
    let mut to_join = v.order.to_vec();
    let mut fourth = (!v.fourth_after.is_zero()).then(|| to_join.pop().unwrap());
    for k in to_join {
        join(&mut hands[k]);
    }
    let third_at = world_tick(&w);
    row.from = third_at;
    let answered = |hand: &Hand| {
        let key = (encode(&hand.soul.to_value()).unwrap(), hand.sequence);
        let clock = clock_of(&w.dir).expect("a test clock");
        clock.lock().unwrap().answered.contains(&key)
    };
    let solid: BTreeMap<Id, Vec<[[i64; 2]; 3]>> = {
        let t = copy.tree();
        stock
            .iter()
            .map(|id| {
                let node = t.node(t.handle(*id).unwrap()).unwrap();
                let kind = plain(node.kind().as_str());
                (*id, boxes(content.get(kind).unwrap()))
            })
            .collect()
    };

    let mut placed: BTreeMap<u64, Id> = BTreeMap::new();
    let mut last_place = third_at;
    let mut last = String::from("the joins");
    // The last tick at which the build got on, or said why it did not.
    let mut got_on = third_at;
    let mut reason = String::new();
    let mut said_since = None;
    let mut anchors = feet;
    let (mut inside, mut inside_from) = (false, third_at);
    let mut leaver: Option<usize> = None;
    let mut wants_change = v.change;
    let mut stands_by = v.bystander;
    let mut carriers: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
    // For whoever reads a stop: each crew's part, by the place it was staged for, and what became of it.
    let staged: BTreeMap<Id, &str> = labels
        .iter()
        .enumerate()
        .map(|(k, l)| (ids[&(k as u64 + 2)], l.as_str()))
        .collect();
    let mut crews: BTreeMap<Id, String> = BTreeMap::new();
    let mut busy = true;
    // #9225: how often a hand said on a carried part was farther from its body than its arm reaches, and the first.
    let (mut beyond, mut farthest) = (BTreeMap::<String, (usize, String)>::new(), 0);
    let mut read_at = third_at;
    let began = Instant::now();
    while placed.len() != n || busy {
        let mut tail = Vec::new();
        log.read_to_end(&mut tail).unwrap();
        let chunk = sim::log::recover_from(&base, &tail, cursor)
            .unwrap()
            .unwrap();
        cursor = sim::log::At {
            record: chunk.first + chunk.records.len() as u64,
            offset: chunk.end as u64,
            crc: chunk.last_crc,
        };
        let mut lifting = None;
        for bytes in chunk.records {
            if sim::recorder::is_input(&bytes) {
                continue;
            }
            let part = Part::read(&bytes).unwrap();
            let tick = match part.rest.get(&answers::TICK) {
                Some(Value::Uint(t)) => i64::try_from(*t).unwrap(),
                _ => world_tick(&w),
            };
            if tick != read_at {
                // The tick before this one is whole: its bodies, its loads and the hands said on them.
                for c in carriers.keys() {
                    for (phase, k, past, said) in out_of_arm(copy.tree(), *c, &bodies, &feet) {
                        let of = crews.get(c).map_or("a carry", String::as_str);
                        if phase == grips::CARRY && past <= short_of(of) {
                            farthest = farthest.max(past / 1000);
                            continue;
                        }
                        let at = beyond.entry(phase).or_insert_with(|| {
                            (
                                0,
                                format!("Soul {k} at tick {}, {of}: {said}", read_at - row.from),
                            )
                        });
                        at.0 += 1;
                    }
                }
                read_at = tick;
            }
            if reason.is_empty() {
                if tick - got_on > row.quiet {
                    row.quiet = tick - got_on;
                    row.quiet_at = last.clone();
                }
            } else {
                got_on = tick;
            }
            if inside {
                row.in_stock += (tick - inside_from).max(0);
            }
            inside_from = tick;
            let mut moved = false;
            if let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) {
                for (id, p, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    if let Some(k) = bodies.iter().position(|b| *b == id) {
                        feet[k] = p.position;
                        moved = true;
                        // The one who proposes and a bystander do none of the work.
                        if (k < 4 || (k == 5 && leaver.is_some()))
                            && flat(feet[k], anchors[k]) >= 100_000
                        {
                            anchors[k] = feet[k];
                            got_on = tick;
                        }
                    }
                }
            }
            if !part.effects.is_empty() {
                structure
                    .check(copy.tree(), &part.effects)
                    .unwrap_or_else(|r| panic!("{last}: {r:?}"));
                copy.apply(&part).unwrap();
            }
            let t = copy.tree();
            for e in &part.effects {
                for ev in e.events.iter().flatten() {
                    match ev.name.as_str() {
                        "souls:activity-started" if e.envelope.node != parent => {
                            got_on = tick;
                            let Some(node) = t.handle(e.envelope.node).and_then(|h| t.node(h))
                            else {
                                continue;
                            };
                            let fields = node.fields();
                            if fields.get(&F_MEMBER_ACTIVITY) == Some(&parent.to_value()) {
                                let crew = replica::activity::Node::from_fields(fields).unwrap();
                                let Value::Array(load) = &fields[&F_LOAD] else {
                                    panic!("a carry's load")
                                };
                                let part = replica::effects::read_id(&load[0])
                                    .ok()
                                    .and_then(|id| staged.get(&id));
                                let crew: Vec<Id> = crew.members.iter().map(|m| m.body).collect();
                                let who: Vec<_> = crew
                                    .iter()
                                    .map(|b| bodies.iter().position(|x| x == b).unwrap_or(9))
                                    .collect();
                                last = format!("{} taken by {who:?}", part.unwrap_or(&"a part"));
                                crews.insert(e.envelope.node, last.clone());
                                eprintln!("{name}: tick {} {last}", tick - row.from);
                                carriers.insert(e.envelope.node, crew);
                            }
                        }
                        "souls:carry-track" => {
                            got_on = tick;
                            let child = replica::effects::read_id(&ev.fields[&1]).unwrap();
                            let phase = match ev.fields.get(&3) {
                                Some(Value::Text(t)) => t.as_str().to_owned(),
                                other => format!("{other:?}"),
                            };
                            let of = crews.get(&child).map_or("a carry", String::as_str);
                            last = format!("{of}, {phase}");
                            eprintln!("{name}: tick {} {last}", tick - row.from);
                            if phase.contains("souls:lift") {
                                lifting = Some(child);
                            }
                        }
                        "souls:activity-joined"
                        | "souls:activity-left"
                        | "souls:member-step"
                        | grips::GRIPS => got_on = tick,
                        _ => {}
                    }
                }
            }
            let wait = t
                .handle(parent)
                .and_then(|h| t.node(h))
                .and_then(|p| p.fields().get(&F_MEMBER_WAIT).cloned());
            let now = match wait {
                Some(Value::Map(f)) => match (f.get(&2), f.get(&3)) {
                    (Some(Value::Bytes(name)), words) => {
                        let words = match words {
                            Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
                            _ => String::new(),
                        };
                        format!("{}: {words}", String::from_utf8_lossy(name))
                    }
                    _ => String::new(),
                },
                _ => String::new(),
            };
            if now != reason {
                eprintln!("{name}: tick {} waits {now:?}", tick - row.from);
                got_on = tick;
                said_since = (!now.is_empty()).then_some(tick);
                reason = now;
            }
            for (k, _) in slots.iter().enumerate() {
                let k = k as u64 + 1;
                match (in_slot(t, site, k), placed.get(&k)) {
                    (Some(id), None) => {
                        placed.insert(k, id);
                        last_place = tick;
                        got_on = tick;
                        let label = &slots[k as usize - 1].0;
                        eprintln!("{name}: tick {} {label} filled", tick - row.from);
                    }
                    (id, Some(was)) if id != Some(*was) => {
                        panic!("{} lost its part", slots[k as usize - 1].0)
                    }
                    _ => {}
                }
            }
            row.places.0 = placed.len();
            if moved || !part.effects.is_empty() {
                inside = solid.iter().any(|(id, boxes)| {
                    let node = t.node(t.handle(*id).unwrap()).unwrap();
                    node.parent() == Some(w.ground)
                        && node.slot().is_none()
                        && node
                            .place()
                            .is_some_and(|p| feet.iter().any(|at| over(boxes, p, *at)))
                });
            }
        }
        let t = copy.tree();
        busy = carriers.keys().any(|c| t.handle(*c).is_some());
        let now = world_tick(&w);
        row.now = now;
        if reason.is_empty() && now - got_on > row.quiet {
            row.quiet = now - got_on;
            row.quiet_at = last.clone();
        }
        let stopped = now - last_place > STOPPED;
        if stopped || began.elapsed() > REAL_MOST {
            row.faults.push(format!(
                "{} with {} of {n} places filled, at {last}, waiting on {reason:?}, {:.0} s after the last place; feet (m from the plan) {}",
                if stopped {
                    "stopped"
                } else {
                    "out of real time"
                },
                placed.len(),
                (now - last_place) as f64 * TICK_US as f64 / 1e6,
                feet.iter()
                    .map(|p| {
                        let m = |a: i64, o: i64| (a / 1000 - o) as f64 / 1000.0;
                        format!("{:.1},{:.1}", m(p.x, x), m(p.z, z))
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            ));
            break;
        }
        // What this variant changes on the way.
        if let Some(k) = fourth
            && world_since(&w, third_at) >= v.fourth_after
        {
            fourth = None;
            join(&mut hands[k]);
            last_place = world_tick(&w);
        }
        if wants_change
            && !placed.is_empty()
            && let Some(crew) = lifting.and_then(|c| carriers.get(&c))
        {
            wants_change = false;
            let body = crew.last().expect("a carrier");
            let k = bodies
                .iter()
                .position(|b| b == body)
                .expect("one of the four");
            eprintln!("{name}: Soul {k} leaves with the part in its hands, a fifth joins");
            hands[k].send("activity:leave", parent, BTreeMap::new());
            leaver = Some(k);
            join(&mut hands[5]);
        }
        if stands_by && said_since.is_some_and(|t| now - t >= 15_000_000 / TICK_US) {
            stands_by = false;
            eprintln!("{name}: told {reason:?}, the bystander moves off");
            hands[5].walk_to(w.ground, point(-10_000, -2_000));
        }
        pass(&w, Duration::from_millis(250));
    }

    // Every joint the plan names, between the parts in its places.
    let t = copy.tree();
    let at: BTreeMap<Id, u64> = placed.iter().map(|(k, id)| (*id, *k)).collect();
    let pair = |a: u64, b: u64| (a.min(b), a.max(b));
    let mut asked = BTreeSet::new();
    let mut made = BTreeSet::new();
    for (k, (_, s)) in slots.iter().enumerate() {
        for j in s.get("joins").and_then(J::arr).unwrap_or_default() {
            asked.insert(pair(k as u64 + 1, number(slots, field(j, "to"))));
        }
    }
    for id in at.keys() {
        for e in t.links_at(*id) {
            let (ty, [a, b], ..) = t.link(e.link).unwrap();
            if structure.joint(ty.as_str())
                && let (Some(a), Some(b)) = (at.get(&a), at.get(&b))
            {
                made.insert(pair(*a, *b));
            }
        }
    }
    assert_eq!(asked.len(), joints, "the plan's joints");
    row.joints.0 = made.intersection(&asked).count();
    let short: Vec<&str> = (1..=n as u64)
        .filter(|k| !placed.contains_key(k))
        .map(|k| slots[k as usize - 1].0.as_str())
        .collect();
    if !short.is_empty() {
        row.faults.push(format!("empty: {}", short.join(", ")));
    }
    if row.joints.0 < joints {
        row.faults
            .push(format!("{} of {joints} joints", row.joints.0));
    }

    // Everybody still in leaves; the one who left on the way was answered by now.
    let last_in: Vec<usize> = (0..6)
        .filter(|k| *k != 4 && Some(*k) != leaver && (*k < 4 || leaver.is_some()))
        .filter(|k| Some(*k) != fourth)
        .collect();
    for k in &last_in {
        hands[*k].send("activity:leave", parent, BTreeMap::new());
    }
    let all: Vec<usize> = last_in.into_iter().chain(leaver).collect();
    row.leaves.1 = all.len();
    let from = world_tick(&w);
    while !all.iter().all(|k| answered(&hands[*k])) && world_tick(&w) - from < LEAVE_MOST {
        pass(&w, Duration::from_millis(250));
    }
    for k in all {
        if !answered(&hands[k]) {
            row.faults.push(format!("Soul {k}'s leave has no answer"));
            continue;
        }
        let got = socket_end(&mut hands[k].s);
        if got.kind == 1 {
            row.leaves.0 += 1;
        } else {
            row.faults.push(format!("Soul {k}'s leave: {got:?}"));
        }
    }
    row.now = world_tick(&w);
    if told.get() > 0 {
        row.faults.push(format!(
            "one join was not enough: refused {} time(s) as together.too-far from the first builder, wherever the work has taken it",
            told.get()
        ));
    }
    if row.quiet > QUIET_MOST {
        row.faults.push(format!(
            "stood still {:.1} s with no reason given, at {}",
            row.quiet as f64 * TICK_US as f64 / 1e6,
            row.quiet_at
        ));
    }
    // #9225: a part carried, fed in or on its way back. One raised, and a standing one held, are not carried.
    eprintln!("{name}: the farthest hand on a wide part was {farthest} mm past its arm");
    for (phase, (n, first)) in &beyond {
        eprintln!("{name}: hands beyond an arm in {phase}: {n}, first {first}");
        if ![grips::HELD, "souls:raise"].contains(&phase.as_str()) {
            row.faults.push(format!(
                "a hand beyond its arm {n} times in {phase}, first {first}"
            ));
        }
    }
    assert!(row.faults.is_empty(), "{name}: {}", row.faults.join("; "));
}

/// TRIAL ONLY: from the log, each tick's distances of crew `crew`'s said hands from its bodies.
pub(super) fn probe_hands(w: &Seeded, crew: Id, bodies: &[Id], start: Vec<Vec3>, from: usize) {
    let bytes = std::fs::read(w.dir.join("log")).unwrap();
    let all = sim::log::recover(&bytes[..from]).unwrap();
    let cursor = sim::log::At {
        record: all.first + all.records.len() as u64,
        offset: all.end as u64,
        crc: all.last_crc,
    };
    let mut copy = PROBE.with(|p| p.borrow_mut().take()).expect("the copy");
    let chunk = sim::log::recover_from(&bytes[..from], &bytes[from..], cursor)
        .unwrap()
        .unwrap();
    let mut feet = start;
    for bytes in chunk.records {
        if sim::recorder::is_input(&bytes) {
            continue;
        }
        let part = Part::read(&bytes).unwrap();
        let tick = match part.rest.get(&answers::TICK) {
            Some(Value::Uint(t)) => i64::try_from(*t).unwrap(),
            _ => -1,
        };
        if let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) {
            for (id, p, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                if let Some(k) = bodies.iter().position(|b| *b == id) {
                    feet[k] = p.position;
                }
            }
        }
        if !part.effects.is_empty() {
            copy.apply(&part).unwrap();
        }
        let t = copy.tree();
        let Some(h) = t
            .handle(crew)
            .and_then(|h| t.node(h))
            .and_then(|n| grips::Holds::read(n.fields().get(&grips::F_GRIPS)?))
        else {
            continue;
        };
        let load = t.handle(h.load).unwrap();
        let carried = t.node(load).and_then(|n| n.parent()) == Some(crew);
        let at = |p: Vec3| {
            if carried {
                body_steps::in_world(t, h.load, p).unwrap()
            } else {
                let x = sim::ground::scene::xform_to(t, load, t.root()).unwrap();
                x.point(p).unwrap()
            }
        };
        let o = at(Vec3::ZERO);
        let mm = |p: Vec3| [p.x / 1000, p.y / 1000, p.z / 1000];
        let said: Vec<String> = h
            .holds
            .iter()
            .filter_map(|hold| {
                let k = bodies.iter().position(|b| *b == hold.body)?;
                let hands = hold.hands.map(|p| mm(at(p).minus(feet[k]).unwrap()));
                Some(format!("S{k} own {:?} off {hands:?}", hold.hands.map(mm)))
            })
            .collect();
        eprintln!(
            "PULL {tick} {} part {:?} feet {:?} {}",
            h.phase,
            mm(o),
            feet.iter().map(|f| mm(*f)).collect::<Vec<_>>(),
            said.join(" | ")
        );
    }
}
thread_local! {
    static PROBE: std::cell::RefCell<Option<replica::apply::Replica>> = const { std::cell::RefCell::new(None) };
}
/// TRIAL ONLY: the log's length and a copy of the world now.
pub(super) fn probe_from(w: &Seeded) -> usize {
    let (copy, _) = served_copy(w);
    PROBE.with(|p| *p.borrow_mut() = Some(copy));
    std::fs::metadata(w.dir.join("log")).unwrap().len() as usize
}
