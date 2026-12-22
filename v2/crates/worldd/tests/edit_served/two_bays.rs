//! End goal E302 (#5432): six Souls, each on its own connection, driven by this one script, build the two-bay row
//! (`content/kinds/construction/deck_row_2.json`, E301) by intents in a served world: three 12 ft frames raised into
//! their places and held, the middle one first; bay 1's four beams while frames 1 and 2 are held, then bay 2's while
//! frame 3 is held, so the middle frame is braced from both sides; ten 2x4s fed over the near beam; four sheets; the
//! stair. A creator conjures the parts (as God Mode does): the loose beams, 2x4s and the flight are in the world's
//! facts, each frame is placed lying at its place, and the sheets lying under theirs before they go in.
//!
//! Read from the log afterwards: the middle frame's holders stand beyond its ends, outside both bays, from its raise
//! until they let go, and never where a beam goes; `F_BRACED` names each frame in the part that braces it, and each
//! crew lets go after that; the log replays to the same bytes twice. A Soul walks up the stair, across bay 1's deck and
//! onto bay 2's (by the middle frame's ladder: no floor joins the two bays' sheets over it).
use super::*;
use replica::world_model::show;
use sim::activity::carry::grips::{GRIPS, HELD, HOLD_HANDS, Holds};
use sim::activity::carry::raise::{SIDE, Spec};
use std::collections::BTreeSet;

/// The deck beam's crew, as its entry publishes it (#9006, its `crew` section).
static DECK_BEAM_CREW: std::sync::LazyLock<replica::kinds::crew::Crew> =
    std::sync::LazyLock::new(|| entry_crew("construction/deck_beam.json"));
/// From a beam's middle to each of its two carriers along it, mm (E209, as `BEAM_END`), its entry's `crew.carry_mm`:
/// inside its end grips, so at the mouth they stand inside the frames' planes, clear of a frame's holders.
static BEAM_END: std::sync::LazyLock<i64> = std::sync::LazyLock::new(|| {
    let [back, front] = DECK_BEAM_CREW.carry_mm.expect("its carriers' places");
    assert_eq!(back[2], -front[2], "either side of its middle, along it");
    front[2]
});
/// How far outside a beam place's line its crew stands to put it in, mm (as `BEAM_MOUTH`), its entry's
/// `crew.put_off_mm`.
static MOUTH: std::sync::LazyLock<i64> = std::sync::LazyLock::new(|| {
    DECK_BEAM_CREW
        .put_off_mm
        .expect("its stop off a place's line")
});
/// The beam places' lines either side of the row's middle, x mm (`deck_row_2.json`).
const BEAM_LINE: i64 = 572;
/// Where the loose beams lie, x mm from the row's middle (the low ones, then the high ones), outside the row.
const LOW_PILE: i64 = 2_400;
const HIGH_PILE: i64 = 3_000;
/// Where the loose 2x4s lie, east of the row (x mm), each level with its place; a 2x4's carriers stand 1.082 m from
/// its middle, in line with it.
const JOIST_PILE: i64 = 4_700;
const JOIST_PLACE: i64 = 1_082;
/// Where the flight stands before it is set: 0.8 m west of its place, 2.4 m south of it (clear of the beam piles).
const FLIGHT_OFF: i64 = 800;
const FLIGHT_SOUTH: i64 = 2_400;
/// From the flight's middle to each of its carriers, mm: beyond its 2.5 m length by more than a body's radius. Its
/// stringers are on the walk map from the start (#7101), and a body overlapping where it lay is held there.
const FLIGHT_END: i64 = 1_600;
/// A frame's foot is conjured this far off its place, along the way it lies, mm: the raise slides it in.
const FOOT_OFF: i64 = 60;

/// The row's plan: each place's name, number, the kind it admits and the places its `joins` name, in number order.
struct Plan {
    places: Vec<(String, u64, String, Vec<String>)>,
    /// Each place's point in the row, mm.
    at: BTreeMap<String, [i64; 3]>,
}

impl Plan {
    fn read() -> Plan {
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds/construction");
        let text = std::fs::read_to_string(root.join("deck_row_2.json")).unwrap();
        let kind = replica::kinds::entry::entry_to_kind(&text).unwrap();
        let mut kinds = replica::kinds::Kinds::default();
        kinds.load(&[("deck_row_2", kind.as_str())]);
        let def = kinds
            .admits()
            .into_keys()
            .find_map(|k| {
                kinds
                    .get(&k)
                    .filter(|d| d.name.as_str().starts_with("mars:deck_row_2@"))
            })
            .expect("the row's kind");
        let entry = json::parse(&text).unwrap();
        let slots = entry.get("slots").unwrap();
        let mut places = Vec::new();
        let mut at = BTreeMap::new();
        for (n, s) in &def.slots {
            let name = s.name.as_ref().unwrap().as_str().to_owned();
            let e = slots.get(&name).unwrap();
            let kind = e.get("kinds").unwrap().arr().unwrap()[0]
                .str()
                .unwrap()
                .to_owned();
            let joins = e
                .get("joins")
                .and_then(json::Value::arr)
                .unwrap_or(&[])
                .iter()
                .map(|j| j.get("to").unwrap().str().unwrap().to_owned())
                .collect();
            at.insert(name.clone(), s.at_mm.unwrap_or([0, 0, 0]));
            places.push((name, *n, kind, joins));
        }
        places.sort_by_key(|p| p.1);
        Plan { places, at }
    }

    fn number(&self, place: &str) -> u64 {
        self.places.iter().find(|p| p.0 == place).unwrap().1
    }

    fn name(&self, n: u64) -> &str {
        &self.places.iter().find(|p| p.1 == n).unwrap().0
    }

    fn x(&self, place: &str) -> i64 {
        self.at[place][0]
    }

    fn z(&self, place: &str) -> i64 {
        self.at[place][2]
    }

    /// Every pair of places the plan lists a join between, each pair once, by number (lower first).
    fn pairs(&self) -> BTreeSet<(u64, u64)> {
        self.places
            .iter()
            .flat_map(|(_, n, _, joins)| {
                joins.iter().map(|j| {
                    let m = self.number(j);
                    (*n.min(&m), *n.max(&m))
                })
            })
            .collect()
    }
}

/// The beams' places in build order (bay 1's, then bay 2's): low ones first, left then right.
fn beams(bay: u64) -> [String; 4] {
    ["low_l", "low_r", "high_l", "high_r"].map(|s| format!("beam_{bay}_{s}"))
}

/// N2's test world with the two-bay row at the build site (its places empty) and its loose parts: the eight beams
/// lying along z outside the row (the low ones 2.4 m out, the high ones 3 m), each level with its bay; the ten 2x4s
/// lying along x 4.7 m east of the row, each level with its place; the flight standing south-west of its place. The
/// construction kinds are the entries. Returns the facts.
fn row_world(d: &Path, plan: &Plan) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    for f in std::fs::read_dir(root.join("construction")).unwrap() {
        let p = f.unwrap().path();
        if p.extension().is_some_and(|x| x == "json") {
            std::fs::copy(&p, entries.join(p.file_name().unwrap())).unwrap();
        }
    }
    std::fs::copy(
        root.join("body/humanoid.json"),
        entries.join("humanoid.json"),
    )
    .unwrap();
    let mut f = json::parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    let num = |v: i64| json::Value::Int(i128::from(v));
    let ints = |v: &[i64]| json::Value::Arr(v.iter().map(|&x| num(x)).collect());
    let refs = [
        ("testworld-deck-row-2@1", "mars:deck_row_2"),
        ("testworld-frame-12ft@1", "mars:rack_upright_12ft"),
        ("testworld-deck-beam@1", "mars:deck_beam"),
        ("testworld-two-by-four@1", "mars:two_by_four"),
        ("testworld-plywood-sheet@1", "mars:plywood_sheet"),
        ("testworld-stair-flight@1", "mars:stair_flight"),
    ];
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let mut things: Vec<(String, usize, [i64; 4])> = vec![("row".into(), 0, [x, 0, z, 0])];
    for bay in [1, 2] {
        for b in beams(bay) {
            let side = plan.x(&b).signum();
            let out = if b.contains("low") {
                LOW_PILE
            } else {
                HIGH_PILE
            };
            things.push((b.clone(), 2, [x + side * out, 0, z + plan.z(&b), 0]));
        }
    }
    for (name, _, kind, _) in &plan.places {
        if kind == "mars:two_by_four" {
            things.push((name.clone(), 3, [x + JOIST_PILE, 0, z + plan.z(name), 0]));
        }
    }
    things.push((
        "stair".into(),
        5,
        [
            x + plan.x("stair") - FLIGHT_OFF,
            0,
            z + plan.z("stair") - FLIGHT_SOUTH,
            0,
        ],
    ));
    for (k, v) in top.iter_mut() {
        match (k.as_str(), v) {
            ("kinds", json::Value::Arr(a)) => {
                for (r, name) in refs {
                    a.push(json::Value::Obj(vec![
                        ("ref".into(), json::Value::s(r)),
                        (
                            "hash".into(),
                            json::Value::s(&replica::encode::to_hex(&replica::ids::sha256(
                                format!("souls/testworld/{r}").as_bytes(),
                            ))),
                        ),
                        ("name".into(), json::Value::s(name)),
                        ("form".into(), json::Value::s("point")),
                    ]));
                }
            }
            ("things", json::Value::Arr(a)) => {
                for (id, r, pose) in &things {
                    let mut t = vec![
                        ("id".into(), json::Value::s(id)),
                        ("def".into(), json::Value::s(refs[*r].0)),
                        ("ref".into(), json::Value::s(refs[*r].0)),
                        ("parent".into(), json::Value::Null),
                        ("pose".into(), ints(pose)),
                        ("scale_ppm".into(), num(1_000_000)),
                        ("name".into(), json::Value::s(id)),
                    ];
                    if *r == 0 {
                        let rows = plan
                            .places
                            .iter()
                            .map(|(name, n, ..)| {
                                json::Value::Obj(vec![
                                    ("n".into(), num(*n as i64)),
                                    ("at".into(), ints(&plan.at[name])),
                                    ("yaw".into(), num(0)),
                                    ("capacity".into(), num(1)),
                                ])
                            })
                            .collect();
                        t.push(("slots".into(), json::Value::Arr(rows)));
                    }
                    a.push(json::Value::Obj(t));
                }
            }
            _ => {}
        }
    }
    f.to_json()
}

/// Every part the served world has logged, in order, those with no effects too (they carry body rows).
fn parts(w: &Seeded) -> Vec<replica::effects::Part> {
    sim::log::recover(&std::fs::read(w.dir.join("log")).unwrap())
        .unwrap()
        .records
        .into_iter()
        .filter(|r| !sim::recorder::is_input(r))
        .map(|r| replica::effects::Part::read(&r).unwrap())
        .collect()
}

/// The index in [`parts`] of the part holding log entry `entry`.
fn part_of_entry(all: &[replica::effects::Part], entry: u64) -> usize {
    all.iter()
        .position(|p| p.effects.iter().any(|e| e.envelope.sequence == entry))
        .unwrap_or_else(|| panic!("no part holds entry {entry}"))
}

/// The served world, its six Souls each on its own connection, its creator's connection and the row.
pub(super) struct Row {
    w: Seeded,
    s: Served,
    hands: Vec<Hand>,
    plan: Plan,
    row: Id,
    nodes: BTreeMap<String, Id>,
    kinds: BTreeMap<String, Name>,
    maker: UnixStream,
    /// The creator's id, for the test clock's count of its batches.
    maker_id: Id,
    actor: Actor,
    edits: u64,
    planned: u64,
    spec: Spec,
    /// For each Soul's act that ended a crew's hold or brought a part, its log entries: (what, entries).
    acts: Vec<(String, Vec<u64>)>,
}

impl Row {
    fn serve(tag: &str, souls: u64) -> Row {
        Row::serve_with(tag, souls, |_| {})
    }

    /// [`Row::serve`], with `more` writing the test's own entries into the world's entries folder before it is seeded.
    fn serve_with(tag: &str, souls: u64, more: impl FnOnce(&Path)) -> Row {
        let d = scratch(tag);
        let plan = Plan::read();
        let facts = row_world(&d, &plan);
        more(&d.join("entries"));
        let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
        let w = seed_entries(
            &d,
            &facts,
            souls,
            ((x - 6_000) / 1000, (z - 6_000) / 1000),
            Some(&d.join("entries")),
        );
        let (maker_id, actor) = creator(0xe3);
        static_creator(&w, maker_id);
        let socket = d.join("s");
        // #7142: on the test clock, so each act lands on a named tick and a run repeats under any load.
        let s = serve_clocked(&w, &socket);
        s.line("listening ", 120);
        let texts: Vec<(String, String)> = std::fs::read_dir(d.join("entries"))
            .unwrap()
            .map(|f| f.unwrap().path())
            .map(|p| {
                let name = p.file_stem().unwrap().to_string_lossy().into_owned();
                (name, std::fs::read_to_string(&p).unwrap())
            })
            .collect();
        let nodes: BTreeMap<String, Id> = import_eden::load_with(&facts, &texts)
            .unwrap()
            .nodes
            .into_iter()
            .collect();
        let (_, rules) = served_copy(&w);
        let kinds = rules
            .kinds
            .keys()
            .filter(|k| k.starts_with("mars:"))
            .map(|k| {
                let plain = replica::world_model::plain(k).to_owned();
                (plain, Name::new(k).unwrap())
            })
            .collect();
        let maker = connect_socket(&socket);
        maker
            .set_read_timeout(Some(Duration::from_secs(60)))
            .unwrap();
        let hands = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
        let spec = Spec::of(
            &json::parse(
                &std::fs::read_to_string(d.join("entries/rack_upright_12ft.json")).unwrap(),
            )
            .unwrap(),
        )
        .unwrap();
        Row {
            row: nodes["row"],
            w,
            s,
            hands,
            plan,
            nodes,
            kinds,
            maker,
            maker_id,
            actor,
            edits: 0,
            planned: 0,
            spec,
            acts: Vec::new(),
        }
    }

    /// The row's point `(dx, dz)` mm from its middle, on the ground, µm.
    fn at(dx: i64, dz: i64) -> Vec3 {
        v3(
            (testworld::SITE_X + dx) * 1000,
            0,
            (testworld::YARD_Z + dz) * 1000,
        )
    }

    fn says(&self) {
        for l in self.s.lines.try_iter().filter(|l| l.starts_with("worldd:")) {
            println!("  {l}");
        }
    }

    fn ok(&self, got: &Got, what: &str) {
        println!("{what}: {} {}", got.kind, got.reason);
        if got.kind != 1 {
            self.says();
            panic!("{what}: {got:?}");
        }
    }

    /// A creator's batch, asked again while the world answers `edit.stale`; accepted.
    fn conjure(&mut self, ops: Vec<Op>, what: &str) -> Got {
        for _ in 0..20 {
            self.edits += 1;
            let bytes =
                edit_batch_intent(&self.w, self.actor, self.edits, self.planned, ops.clone());
            self.maker
                .write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
                .unwrap();
            self.maker.write_all(&bytes).unwrap();
            clock_sent(
                &self.maker,
                clock_of(&self.w.dir).as_ref(),
                self.maker_id,
                self.edits,
            );
            let got = socket_answer(&mut self.maker);
            self.planned = self.planned.max(got.version);
            if got.reason != "edit.stale" {
                self.ok(&got, what);
                return got;
            }
            pass(&self.w, Duration::from_millis(300));
        }
        panic!("{what}: the edit stayed stale")
    }

    /// A thing of `kind` placed lying on the ground at `at`, turned `q`.
    fn lying(&self, name: u64, kind: &str, at: Vec3, q: Quat) -> Op {
        let g = self.w.ground;
        Op::Place {
            name,
            kind: self.kinds[kind].clone(),
            parent: Ref::Node(g),
            at: Spot {
                slot: None,
                position: at,
                orientation: q,
                support: Support::Surface {
                    surface: g,
                    height: 0,
                },
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        }
    }

    /// Each Soul `k` walks to its point, all at once; each walk ends where it was sent.
    fn walk(&mut self, to: &[(usize, Vec3)], what: &str) {
        let g = self.w.ground;
        for (k, p) in to {
            self.hands[*k].walk_to(g, *p);
        }
        for (k, _) in to {
            let got = socket_end(&mut self.hands[*k].s);
            if got.kind != 1 {
                self.says();
                for (n, soul) in self.w.souls.iter().enumerate() {
                    let at = body_at(&self.w, body_of(&self.w, *soul));
                    println!(
                        "  Soul {} at ({}, {}) mm from the row's middle",
                        n + 1,
                        at.x / 1000 - testworld::SITE_X,
                        at.z / 1000 - testworld::YARD_Z
                    );
                }
                println!(
                    "  sent to {:?}",
                    to.iter()
                        .map(|(n, p)| (
                            n + 1,
                            p.x / 1000 - testworld::SITE_X,
                            p.z / 1000 - testworld::YARD_Z
                        ))
                        .collect::<Vec<_>>()
                );
            }
            assert_eq!(got.kind, 1, "{what}: Soul {}: {got:?}", k + 1);
        }
    }

    /// A crew: Soul `a` offers in front, the others accept.
    fn crew(&mut self, a: usize, others: &[usize]) -> Id {
        let bodies = others
            .iter()
            .map(|o| body_of(&self.w, self.w.souls[*o]).to_value())
            .collect();
        let got = self.hands[a].act(
            "activity:offer",
            self.w.ground,
            BTreeMap::from([
                (1, pinned_activity(&self.w, "mars:carry_activity")),
                (2, Value::Text(Name::new("mars:front").unwrap())),
                (3, Value::Array(bodies)),
            ]),
        );
        self.ok(&got, "a crew offered");
        let made = created_by(&self.w, &got.entries, "mars:carry_activity@");
        for o in others {
            let got = self.hands[*o].act("activity:accept", made, BTreeMap::new());
            self.ok(&got, &format!("Soul {} accepts", o + 1));
        }
        made
    }

    fn leave(&mut self, k: usize, c: Id, what: &str) {
        let got = self.hands[k].act("activity:leave", c, BTreeMap::new());
        self.ok(&got, &format!("{what}: Soul {} leaves", k + 1));
        self.acts
            .push((format!("{what}: Soul {} leaves", k + 1), got.entries));
    }

    fn take(&mut self, k: usize, c: Id, part: Id, what: &str) {
        let got = self.hands[k].act("part:take", c, BTreeMap::from([(1, part.to_value())]));
        self.ok(&got, what);
    }

    /// `part:put` into the row's `place`, its joins the plan's.
    fn put(&mut self, k: usize, c: Id, place: &str) -> Got {
        let p = BTreeMap::from([
            (1, self.row.to_value()),
            (2, Value::Uint(self.plan.number(place))),
        ]);
        self.hands[k].act("part:put", c, p)
    }

    fn put_ok(&mut self, k: usize, c: Id, place: &str) {
        let got = self.put(k, c, place);
        self.ok(&got, place);
        self.acts.push((place.to_owned(), got.entries));
    }

    /// Crew `c`'s last word of who holds which grip.
    fn holds(&self, c: Id) -> Option<Holds> {
        logged(&self.w)
            .iter()
            .flat_map(|p| p.effects.iter())
            .flat_map(|e| e.events.iter().flatten())
            .filter(|ev| ev.name.as_str() == GRIPS && ev.fields.get(&1) == Some(&c.to_value()))
            .filter_map(|ev| Holds::read(&Value::Map(ev.fields.clone())))
            .next_back()
    }

    /// The row's braced places as the served tree holds them now.
    fn braced(&self) -> BTreeSet<u64> {
        let (copy, _) = served_copy(&self.w);
        let t = copy.tree();
        match t
            .node(t.handle(self.row).unwrap())
            .unwrap()
            .fields()
            .get(&sim::structure::F_BRACED)
        {
            Some(Value::Array(a)) => a
                .iter()
                .filter_map(|v| match v {
                    Value::Uint(n) => Some(*n),
                    _ => None,
                })
                .collect(),
            _ => BTreeSet::new(),
        }
    }

    /// Waits (at most 20 s of the world's time) until the row's `F_BRACED` names `frames`.
    fn until_braced(&self, frames: &[&str]) {
        let want: BTreeSet<u64> = frames.iter().map(|f| self.plan.number(f)).collect();
        let t0 = world_tick(&self.w);
        loop {
            let b = self.braced();
            if want.is_subset(&b) {
                println!(
                    "braced: {:?}",
                    b.iter().map(|n| self.plan.name(*n)).collect::<Vec<_>>()
                );
                return;
            }
            assert!(
                world_since(&self.w, t0) < Duration::from_secs(20),
                "{frames:?} never braced: {b:?}"
            );
            pass(&self.w, Duration::from_millis(200));
        }
    }

    /// Frame `place` conjured lying at its place, its foot [`FOOT_OFF`] off it along the way it lies (`dir`: −1 its
    /// top toward −z, 1 toward +z), then raised into it by Souls `lifter` and `footer`, who hold it there: the lifter
    /// beside its top end, the footer beside its base on the other side. Returns the crew and the raise's entries.
    fn raise(&mut self, place: &str, dir: i64, (lifter, footer): (usize, usize)) -> (Id, Vec<u64>) {
        let spec = self.spec;
        let (px, pz) = (self.plan.x(place), self.plan.z(place));
        let foot = {
            let p = Row::at(px, pz + dir * FOOT_OFF);
            v3(p.x, spec.half_thick, p.z)
        };
        let half = 759_250_125;
        let lie = Quat::new(half, -half, 0, 0).unwrap();
        let lie = match dir {
            -1 => lie,
            _ => Quat::from_yaw_mdeg(180_000).unwrap().then(lie).unwrap(),
        };
        let got = self.conjure(
            vec![self.lying(1, "mars:rack_upright_12ft", foot, lie)],
            &format!("{place} conjured lying"),
        );
        let frame = got.names[&1];
        self.nodes.insert(place.to_owned(), frame);
        let beside = spec.half_width + SIDE;
        // The lifter on the frame's +x side when its top is toward −z, else on its −x side (as the frame lies).
        let side = -dir;
        let stations = [
            (
                lifter,
                v3(foot.x + side * beside, 0, foot.z + dir * spec.height),
            ),
            (footer, v3(foot.x - side * beside, 0, foot.z)),
        ];
        // First 0.8 m further out beside the frame, then in to the stations: a straight way along the lying frame's
        // side from where a Soul held another frame passes too near it.
        let wide = [
            (
                lifter,
                v3(
                    foot.x + side * (beside + 800_000),
                    0,
                    foot.z + dir * spec.height,
                ),
            ),
            (footer, v3(foot.x - side * (beside + 800_000), 0, foot.z)),
        ];
        self.walk(
            &wide,
            &format!("{place}'s raise stations, from further out"),
        );
        self.walk(&stations, &format!("{place}'s raise stations"));
        let crew = self.crew(lifter, &[footer]);
        let into = BTreeMap::from([
            (1, frame.to_value()),
            (4, self.row.to_value()),
            (5, Value::Uint(self.plan.number(place))),
        ]);
        let got = self.hands[lifter].act("part:raise", crew, into);
        self.ok(&got, &format!("{place} raised"));
        let t0 = world_tick(&self.w);
        while self.holds(crew).is_none_or(|h| h.phase != HELD) {
            if world_since(&self.w, t0) > Duration::from_secs(60) {
                self.says();
                panic!("{place} never held: {:?}", where_is(&self.w, frame));
            }
            pass(&self.w, Duration::from_millis(200));
        }
        let (parent, slot, _) = where_is(&self.w, frame);
        assert_eq!(
            (parent, slot),
            (Some(self.row), Some(self.plan.number(place))),
            "{place} in its place"
        );
        at_stances(&self.w, crew, frame, place);
        (crew, got.entries)
    }

    /// Bay `bay`'s four beams, by Souls 5 and 6 (one crew for all four): each taken where it lies, its carriers
    /// [`BEAM_END`] from its middle along it, carried to its place's mouth and put in from there.
    fn beams(&mut self, bay: u64) {
        let mut crew = None;
        for b in beams(bay) {
            let (x, z) = (self.plan.x(&b), self.plan.z(&b));
            let side = x.signum();
            let pile = if b.contains("low") {
                LOW_PILE
            } else {
                HIGH_PILE
            };
            let ends = |px: i64| {
                [
                    (4, Row::at(px, z + *BEAM_END)),
                    (5, Row::at(px, z - *BEAM_END)),
                ]
            };
            self.walk(&ends(side * pile), &format!("Souls 5 and 6 to {b}'s pile"));
            let c = match crew {
                Some(c) => c,
                None => *crew.insert(self.crew(4, &[5])),
            };
            let beam = self.nodes[&b];
            self.take(4, c, beam, &format!("{b} taken"));
            self.walk(
                &ends(side * (BEAM_LINE + *MOUTH)),
                &format!("{b} carried to its mouth"),
            );
            self.put_ok(4, c, &b);
            assert_eq!(joints_at(&self.w, beam), 2, "{b} joins both frames");
        }
        let c = crew.unwrap();
        self.leave(4, c, "the beams' crew");
        self.leave(5, c, "the beams' crew");
    }

    /// Each of bay `bay`'s five 2x4s fed over the near 1.8 m beam by Souls 3 and 4, from the east: carried from its
    /// pile toward the row until the put is refused saying where it would be fed from, then carried there and put.
    fn joists(&mut self, bay: u64) {
        for j in 1..=5 {
            let place = format!("joist_{bay}_{j}");
            let z = self.plan.z(&place);
            self.walk(
                &[
                    (2, Row::at(JOIST_PILE + JOIST_PLACE, z)),
                    (3, Row::at(JOIST_PILE - JOIST_PLACE, z)),
                ],
                &format!("Souls 3 and 4 to {place}'s pile"),
            );
            let c = self.crew(2, &[3]);
            let joist = self.nodes[&place];
            self.take(2, c, joist, &format!("{place} taken"));
            let got = self.put(2, c, &place);
            // From its pile the straight set-in is out of reach: refused, saying where it would be fed from.
            assert!(
                got.kind != 1 && got.detail.contains(worldd::assembly::FED_FROM),
                "{place}: the refusal says where it would be fed from: {got:?}"
            );
            let (fx, fz) = named_place(&got.detail, worldd::assembly::FED_FROM);
            let (hx, hz) = (fx - testworld::SITE_X, fz - testworld::YARD_Z);
            self.walk(
                &[
                    (3, Row::at(hx - JOIST_PLACE, hz)),
                    (2, Row::at(hx + JOIST_PLACE, hz)),
                ],
                &format!("{place} carried to where it is fed from"),
            );
            self.put_ok(2, c, &place);
            Self::fed_over(&self.w, c, &place);
            assert_eq!(
                joints_at(&self.w, joist),
                2,
                "{place} rests on both 1.8 m beams"
            );
            self.leave(2, c, &place);
            self.leave(3, c, &place);
        }
    }

    /// Crew `c`'s set-in was a feed (FOR-FABLE 6): its node's samples reach the place's height while still more than
    /// 0.5 m from where it ends on the plan, then slide level to it.
    pub(super) fn fed_over(w: &Seeded, c: Id, place: &str) {
        use replica::effects::{Body, Change};
        let samples: Vec<Vec3> = logged(w)
            .iter()
            .flat_map(|p| p.effects.iter())
            .filter_map(|e| match &e.body {
                Body::Changes(cs) => cs.iter().find_map(|c2| match &c2.change {
                    Change::Motion(h) if h.node == c => Some(h.pose.position),
                    _ => None,
                }),
                _ => None,
            })
            .collect();
        let end = *samples.last().expect("the set-in's samples");
        let raised_off = samples.iter().any(|p| {
            p.y >= end.y - 20_000
                && (i128::from(p.x - end.x).pow(2) + i128::from(p.z - end.z).pow(2)).isqrt()
                    > 500_000
        });
        assert!(
            raised_off,
            "{place}: fed, raised to its height before it slid in ({} samples)",
            samples.len()
        );
    }

    /// The four sheets, conjured lying under their places, each put in by Souls 1 and 2 from beside its ends.
    fn sheets(&mut self) {
        let names: Vec<String> = self
            .plan
            .places
            .iter()
            .filter(|p| p.2 == "mars:plywood_sheet")
            .map(|p| p.0.clone())
            .collect();
        let ops = names
            .iter()
            .enumerate()
            .map(|(k, s)| {
                self.lying(
                    k as u64 + 1,
                    "mars:plywood_sheet",
                    Row::at(0, self.plan.z(s)),
                    Quat::IDENTITY,
                )
            })
            .collect();
        let got = self.conjure(ops, "the sheets conjured under their places");
        for (k, s) in names.iter().enumerate() {
            self.nodes.insert(s.clone(), got.names[&(k as u64 + 1)]);
        }
        for s in names {
            let z = self.plan.z(&s);
            self.walk(
                &[(0, Row::at(-1_264, z)), (1, Row::at(1_264, z))],
                &format!("Souls 1 and 2 to {s}'s ends"),
            );
            let c = self.crew(0, &[1]);
            let sheet = self.nodes[&s];
            self.take(0, c, sheet, &format!("{s} taken"));
            self.put_ok(0, c, &s);
            assert_eq!(joints_at(&self.w, sheet), 3, "{s} on its three 2x4s");
            self.leave(0, c, &s);
            self.leave(1, c, &s);
        }
    }

    /// The flight: Souls 1 and 2 at its ends, carried north to 0.8 m west of its place and set in it.
    fn stair(&mut self) {
        let (x, z) = (self.plan.x("stair") - FLIGHT_OFF, self.plan.z("stair"));
        self.walk(
            &[
                (0, Row::at(x - FLIGHT_END, z - FLIGHT_SOUTH)),
                (1, Row::at(x + FLIGHT_END, z - FLIGHT_SOUTH)),
            ],
            "Souls 1 and 2 to the flight's ends",
        );
        let c = self.crew(0, &[1]);
        let flight = self.nodes["stair"];
        self.take(0, c, flight, "the flight taken");
        self.walk(
            &[
                (0, Row::at(x - FLIGHT_END, z)),
                (1, Row::at(x + FLIGHT_END, z)),
            ],
            "the flight carried beside its place",
        );
        self.put_ok(0, c, "stair");
        assert_eq!(joints_at(&self.w, flight), 1, "the flight hooks one beam");
        self.leave(0, c, "the flight");
        self.leave(1, c, "the flight");
    }
}

/// The numbers after `x=` and `z=` in a refusal's detail following `words`, mm.
fn named_place(detail: &str, words: &str) -> (i64, i64) {
    let rest = detail.split(words).nth(1).expect("the words");
    let num = |key: &str| -> i64 {
        let t = rest.split(key).nth(1).expect("a number");
        t.split(|c: char| c != '-' && !c.is_ascii_digit())
            .next()
            .and_then(|n| n.parse().ok())
            .expect("a whole number")
    };
    (num("x="), num("z="))
}

/// The floor a placed part holds (its top), by the tree as served.
fn floor_of(w: &Seeded, part: Id) -> Id {
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    t.children(t.handle(part).unwrap())
        .unwrap_or(&[])
        .iter()
        .filter_map(|h| t.node(*h))
        .find(|n| replica::world_model::plain(n.kind().as_str()) == sim::ground::scene::FLOOR)
        .map(|n| n.id())
        .expect("a floor")
}

/// Every body row of `body` in parts `from..to`: its node and its place there.
fn rows_in(all: &[replica::effects::Part], body: Id, from: usize, to: usize) -> Vec<(Id, Vec3)> {
    let mut out = Vec::new();
    for p in &all[from..=to.min(all.len() - 1)] {
        if let Some(Value::Array(rows)) = p.rest.get(&answers::BODIES) {
            for (b, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                if b == body {
                    out.push((pose.frame.node, pose.position));
                }
            }
        }
    }
    out
}

/// #8507: E302's first low beam passes the shared frame's holder on its way in.
/// The carriers can both be clear while the end of their load crosses Soul 2.
#[test]
fn shared_frame_holder_clears_first_low_beam() {
    use replica::effects::{Body, Change};
    let mut k = Row::serve("row-bend", 6);
    k.walk(
        &(0..6)
            .map(|s| (s, Row::at(-5_000, -6_000 + 1_200 * s as i64)))
            .collect::<Vec<_>>(),
        "the six to the site",
    );
    let (middle, _) = k.raise("frame_2", -1, (0, 1));
    k.raise("frame_1", -1, (2, 3));
    let holder = body_of(&k.w, k.w.souls[1]);
    let place = "beam_1_low_l";
    let beam = k.nodes[place];
    let z = k.plan.z(place);
    let ends = |x| {
        [
            (4, Row::at(x, z + *BEAM_END)),
            (5, Row::at(x, z - *BEAM_END)),
        ]
    };
    k.walk(&ends(-LOW_PILE), "to the low pile");
    let crew = k.crew(4, &[5]);
    k.take(4, crew, beam, "first low beam taken");
    k.walk(&ends(-BEAM_LINE - *MOUTH), "to the mouth");
    let held = k.holds(middle).unwrap();
    assert_eq!(held.phase, HELD);
    assert!(held.holds.iter().any(|h| h.body == holder));
    k.put_ok(4, crew, place);
    assert_eq!(joints_at(&k.w, beam), 2);

    // The level beam runs along z. Compare each logged crew pose with the
    // latest feet, including ticks when the holder did not move.
    let radius = replica::kinds::sizes::Size::Standard.radius_mm() * 1000;
    let mut feet = None;
    let mut crossed = false;
    for part in parts(&k.w) {
        if let Some((p, _)) = last_row_in(std::slice::from_ref(&part), holder) {
            feet = Some(p);
        }
        for e in &part.effects {
            let Body::Changes(cs) = &e.body else { continue };
            for c in cs {
                let Change::Motion(m) = &c.change else {
                    continue;
                };
                if m.node != crew {
                    continue;
                }
                let p = m.pose.position;
                let h = feet.expect("holder at the shared frame");
                // deck_beam bounds are 51 by 2743 mm in plan.
                let dx = ((p.x - h.x).abs() - 25_500).max(0);
                let dz = ((p.z - h.z).abs() - 1_371_500).max(0);
                let gap = (dx * dx + dz * dz).isqrt();
                assert!(gap >= radius, "Soul 2 only {gap} µm from the beam at {p:?}");
                crossed |=
                    p.x > Row::at(-BEAM_LINE - *MOUTH, z).x && p.x < Row::at(-BEAM_LINE, z).x;
            }
        }
    }
    assert!(crossed, "observed the beam sliding in from the mouth");
}

/// E302: six Souls build the two-bay row by intents (above); then every check reads the world and its log.
/// Build both braced bays and the first bay's joists with the same six Souls.
fn row_to_joists(tag: &str, t0: Instant) -> (Row, Vec<Id>, [Vec<u64>; 3]) {
    let mut k = Row::serve(tag, 6);
    // Each Soul to its own spot south of the row: the first intent gives it its body.
    k.walk(
        &(0..6)
            .map(|s| (s, Row::at(-5_000, -6_000 + 1_200 * s as i64)))
            .collect::<Vec<_>>(),
        "the six to the site",
    );
    let bodies: Vec<Id> = (0..6).map(|s| body_of(&k.w, k.w.souls[s])).collect();

    // The middle frame first, lying into bay 1 (its neighbours are not there yet), by Souls 1 and 2.
    let (middle, middle_raised) = k.raise("frame_2", -1, (0, 1));
    // Frames 1 and 3 conjured lying outward; Souls 3 and 4 raise frame 1.
    let (first, first_raised) = k.raise("frame_1", -1, (2, 3));
    // Bay 1's beams while frames 1 and 2 are held: both braced, then their crews let go.
    k.beams(1);
    k.until_braced(&["frame_1", "frame_2"]);
    k.leave(0, middle, "frame_2's crew");
    k.leave(1, middle, "frame_2's crew");
    k.leave(2, first, "frame_1's crew");
    k.leave(3, first, "frame_1's crew");
    // Frame 3, by Souls 4 and 3; bay 2's beams while it is held: the middle frame braced from both sides.
    k.walk(
        &[
            (0, Row::at(-5_000, -6_000)),
            (1, Row::at(-5_000, -4_800)),
            (4, Row::at(3_600, -1_000)),
            (5, Row::at(3_600, -2_200)),
        ],
        "Souls 1 and 2 stand clear west, 5 and 6 east",
    );
    // Frame 3 lies the other way from frame 1, so its lifter's side is frame 1's footer's: Soul 4, who held frame 1's
    // foot on the -x side, lifts, and Soul 3 holds the foot on the +x side. Each keeps its side, so their two walks
    // from frame 1 do not cross in the middle frame's opening. With the roles the other way round they met head-on
    // there, which neither could pass while both were walking; whether they met depended on the ticks the two walk
    // intents landed on, so the test failed only under load (#6858).
    let (last, last_raised) = k.raise("frame_3", 1, (3, 2));
    k.beams(2);
    k.until_braced(&["frame_1", "frame_2", "frame_3"]);
    k.leave(2, last, "frame_3's crew");
    k.leave(3, last, "frame_3's crew");
    let framed = t0.elapsed();
    println!("frames and beams in {} s", framed.as_secs());

    // The 2x4s, fed from the east; the others stand off west.
    k.walk(
        &[
            (0, Row::at(-5_000, -6_000)),
            (1, Row::at(-5_000, -4_800)),
            (4, Row::at(-6_200, -6_000)),
            (5, Row::at(-6_200, -4_800)),
        ],
        "the others stand off west",
    );
    k.joists(1);
    (k, bodies, [middle_raised, first_raised, last_raised])
}

#[test]
fn six_souls_build_two_bays_that_share_a_frame_by_intents() {
    use replica::effects::{Body, Change};
    let t0 = Instant::now();
    let (mut k, bodies, [middle_raised, first_raised, last_raised]) = row_to_joists("e302-row", t0);
    let g = k.w.ground;
    k.joists(2);
    k.walk(
        &[(2, Row::at(3_500, 4_500)), (3, Row::at(3_500, 5_700))],
        "Souls 3 and 4 stand clear",
    );
    k.sheets();
    k.stair();
    println!("built in {} s", t0.elapsed().as_secs());

    // E302.1: nobody holds anything, every place is filled, every joint the plan lists is there, once.
    let (copy, _) = served_copy(&k.w);
    let t = copy.tree();
    let rh = t.handle(k.row).unwrap();
    let mut filled = BTreeMap::new();
    for h in t.children(rh).unwrap_or(&[]) {
        let n = t.node(*h).unwrap();
        if let Some(s) = n.slot() {
            filled.insert(s, n.id());
        }
    }
    let all: BTreeSet<u64> = k.plan.places.iter().map(|p| p.1).collect();
    assert_eq!(
        filled.keys().copied().collect::<BTreeSet<_>>(),
        all,
        "every place filled"
    );
    let number: BTreeMap<Id, u64> = filled.iter().map(|(n, id)| (*id, *n)).collect();
    let mut joints = Vec::new();
    for id in number.keys() {
        for e in t.links_at(*id) {
            let Some((ty, ends, ..)) = t.link(e.link) else {
                continue;
            };
            if ty.as_str() == "mars:joint" && ends[0] == *id {
                let (a, b) = (number[&ends[0]], number.get(&ends[1]).copied().unwrap_or(0));
                joints.push((a.min(b), a.max(b)));
            }
        }
    }
    let made: BTreeSet<(u64, u64)> = joints.iter().copied().collect();
    println!(
        "{} joints; the plan lists {}",
        joints.len(),
        k.plan.pairs().len()
    );
    assert_eq!(joints.len(), made.len(), "each pair joined once");
    assert_eq!(made, k.plan.pairs(), "every joint as the plan lists it");
    let state = t.to_state();
    let holding: Vec<(Id, Id)> = state
        .nodes
        .iter()
        .filter_map(|(id, n)| Some((*id, n.parent?)))
        .filter(|(_, p)| {
            state
                .nodes
                .get(p)
                .is_some_and(|n| n.kind.as_str().starts_with("mars:carry_activity@"))
        })
        .collect();
    assert!(holding.is_empty(), "nobody holds anything: {holding:?}");
    drop(copy);

    // E302.4: a Soul walks up the stair onto bay 1's deck, and across onto bay 2's.
    let decks: Vec<Id> = ["sheet_1_1", "sheet_1_2", "sheet_2_1", "sheet_2_2"]
        .iter()
        .map(|s| floor_of(&k.w, k.nodes[*s]))
        .collect();
    k.walk(
        &[(5, Row::at(k.plan.x("stair") - 2_300, k.plan.z("stair")))],
        "Soul 6 to the flight's foot",
    );
    let walker = bodies[5];
    let before = parts(&k.w).len();
    let mut walked = Vec::new();
    for (n, deck) in decks.iter().enumerate() {
        let to = BTreeMap::from([(1, Value::Array(vec![int(300_000), int(19_000), int(0)]))]);
        k.hands[5].send("eden:walk", *deck, to);
        let got = socket_end(&mut k.hands[5].s);
        let at = super::deck::body_on(&k.w, walker);
        println!(
            "Soul 6 onto sheet {}: {got:?}, on {} at {:?}",
            n + 1,
            show(at.0),
            at.1
        );
        walked.push((
            got.kind == 1 && at.0 == *deck,
            got.reason.clone(),
            got.detail.clone(),
        ));
        if got.kind != 1 {
            k.says();
            break;
        }
    }

    // E302.2, from the log: the middle frame's holders, from its raise until each lets go.
    let log = parts(&k.w);
    // E302.4's way, leg by leg from the first sheet on: bay 1's deck is crossed on its two sheets' tops. Bay 2's is
    // reached as the world finds a way: the row's plan leaves 457 mm between the bays' sheets, the middle frame's posts
    // and rungs in it, so today that way goes down the middle frame's ladder and up again (printed, not asserted).
    let on: Vec<(Id, Vec3)> = rows_in(&log, walker, before, log.len() - 1);
    let first = on
        .iter()
        .position(|(n, _)| *n == decks[0])
        .expect("on the first sheet");
    // Up the stair: before the first sheet, its rows rise off the ground on the flight's run (its place's x less its
    // 2.5 m length, to its place's x, on its line) to the deck's height.
    let (sx, sz) = (k.plan.x("stair"), k.plan.z("stair"));
    let local = |p: &Vec3| {
        (
            p.x / 1000 - testworld::SITE_X,
            p.z / 1000 - testworld::YARD_Z,
        )
    };
    let climb: Vec<&(Id, Vec3)> = on[..first]
        .iter()
        .filter(|(n, p)| {
            let (dx, dz) = local(p);
            *n == g && p.y > 0 && (sx - 2_500..=sx + 1_250).contains(&dx) && (dz - sz).abs() <= 450
        })
        .collect();
    let top = climb.iter().map(|(_, p)| p.y).max().unwrap_or(0);
    for (n, p) in on[..first].iter().filter(|(_, p)| p.y > 0) {
        if !climb.iter().any(|(m, q)| m == n && q == p) {
            println!(
                "  a row off the ground beside the flight: on {} at {:?}",
                show(*n),
                local(p)
            );
        }
    }
    println!(
        "Soul 6 up the stair: {} rows on the flight's run, up to {} mm",
        climb.len(),
        top / 1000
    );
    assert!(
        climb.len() > 5 && top >= 1_900_000,
        "Soul 6 walks up the stair to the deck's height"
    );
    // Its way has no jump: rows on one node follow one another at most 0.3 m apart (a walk's tick is 75 mm).
    for w in on.windows(2) {
        let ((a, p), (b, q)) = (&w[0], &w[1]);
        if a == b {
            let d = (i128::from(p.x - q.x).pow(2)
                + i128::from(p.y - q.y).pow(2)
                + i128::from(p.z - q.z).pow(2))
            .isqrt();
            assert!(
                d <= 300_000,
                "Soul 6 jumped {} mm on {}",
                d / 1000,
                show(*a)
            );
        }
    }
    let nodes_on: BTreeSet<Id> = on[first..].iter().map(|(n, _)| *n).collect();
    println!(
        "Soul 6 across the decks: {} rows on {:?}",
        on.len() - first,
        nodes_on.iter().map(|n| show(*n)).collect::<Vec<_>>()
    );
    let mut legs: Vec<(Id, Vec3, usize)> = Vec::new();
    for (n, p) in &on[first..] {
        match legs.last_mut() {
            Some(l) if l.0 == *n => l.2 += 1,
            _ => legs.push((*n, *p, 1)),
        }
    }
    for (n, p, rows) in &legs {
        println!(
            "  on {} from ({}, {}, {}) mm, {rows} rows",
            show(*n),
            p.x / 1000,
            p.y / 1000,
            p.z / 1000
        );
    }
    let nodes: Vec<Id> = legs.iter().map(|l| l.0).collect();
    let bay1 = nodes.starts_with(&[decks[0], decks[1]]);
    let to_bay2 = nodes
        .iter()
        .position(|n| *n == decks[2])
        .unwrap_or(nodes.len());
    println!(
        "Soul 6 from bay 1's deck to bay 2's by way of the open ground: {}",
        nodes[..to_bay2].contains(&g)
    );
    let row_x = testworld::SITE_X * 1000;
    let lets_go = |what: &str| -> Vec<usize> {
        k.acts
            .iter()
            .filter(|(w, _)| w.starts_with(what))
            .map(|(_, e)| part_of_entry(&log, e[0]))
            .collect()
    };
    let beam_lines: Vec<(i64, i64, i64)> = [1i64, 2]
        .iter()
        .flat_map(|b| {
            [-1i64, 1].map(|s| {
                let z0 = if *b == 1 { -2_858 } else { 38 };
                (s * BEAM_LINE * 1000, z0 * 1000, (z0 + 2_820) * 1000)
            })
        })
        .collect();
    let radius = replica::kinds::sizes::Size::Standard.radius_mm() * 1000;
    let half = k.spec.half_width;
    // Each frame's holders (the middle one's first), from its raise until each lets go: beyond one of its ends (all
    // three stand on the row's middle line, x 0), so outside both bays, and never where a beam goes.
    for (frame, raised, holders) in [
        ("frame_2", &middle_raised, [bodies[0], bodies[1]]),
        ("frame_1", &first_raised, [bodies[2], bodies[3]]),
        ("frame_3", &last_raised, [bodies[2], bodies[3]]),
    ] {
        let from = part_of_entry(&log, raised[0]);
        let go = lets_go(&format!("{frame}'s crew"));
        for (n, b) in holders.iter().enumerate() {
            let rows = rows_in(&log, *b, from, go[n]);
            assert!(
                rows.len() > 10,
                "rows of {frame}'s holder {n}: {}",
                rows.len()
            );
            let mut least = i64::MAX;
            for (node, p) in &rows {
                assert_eq!(*node, g, "{frame}'s holder {n} on the ground");
                let dx = p.x - row_x;
                least = least.min(dx.abs());
                assert!(
                    dx.abs() > half,
                    "{frame}'s holder {n} beyond one of its ends, outside both bays: {} mm",
                    dx / 1000
                );
                for (bx, z0, z1) in &beam_lines {
                    let lz = p.z - testworld::YARD_Z * 1000;
                    let off_z = if lz < *z0 {
                        z0 - lz
                    } else if lz > *z1 {
                        lz - z1
                    } else {
                        0
                    };
                    let off_x = ((p.x - row_x) - bx).abs() - 25_500;
                    let off = (i128::from(off_x.max(0)).pow(2) + i128::from(off_z).pow(2)).isqrt();
                    assert!(
                        off > i128::from(radius),
                        "{frame}'s holder {n} where a beam goes: {} mm off",
                        off / 1000
                    );
                }
            }
            println!(
                "{frame}'s holder {n}: {} rows from its raise to its letting go, at least {} mm beyond its middle",
                rows.len(),
                least / 1000
            );
        }
    }
    // `F_BRACED` names each frame in the part that brings the beam whose joint braces it, and each crew lets go after.
    let mut braced_at: BTreeMap<u64, usize> = BTreeMap::new();
    for (i, p) in log.iter().enumerate() {
        for e in &p.effects {
            let Body::Changes(cs) = &e.body else { continue };
            for c in cs {
                if let Change::Set {
                    node,
                    field,
                    to: Value::Array(a),
                    ..
                } = &c.change
                    && *node == k.row
                    && *field == sim::structure::F_BRACED
                {
                    for v in a {
                        if let Value::Uint(f) = v {
                            braced_at.entry(*f).or_insert(i);
                        }
                    }
                }
            }
        }
    }
    for (f, crew) in [
        ("frame_1", "frame_1's crew"),
        ("frame_2", "frame_2's crew"),
        ("frame_3", "frame_3's crew"),
    ] {
        let at = braced_at[&k.plan.number(f)];
        let frame = k.nodes[f];
        let joined_here = log[at].effects.iter().any(|e| match &e.body {
            Body::Changes(cs) => cs.iter().any(|c| {
                matches!(&c.change, Change::Link { ty, ends, .. }
                    if ty.as_str() == "mars:joint" && ends.contains(&frame))
            }),
            _ => false,
        });
        assert!(
            joined_here,
            "{f}: F_BRACED names it in the part that joins its bracing beam"
        );
        for go in lets_go(crew) {
            assert!(
                go > at,
                "{f}: its crew lets go (part {go}) after it is braced (part {at})"
            );
        }
        println!(
            "{f}: braced in part {at}; its crew let go in {:?}",
            lets_go(crew)
        );
    }

    // E302.3: the log replays to the same bytes twice.
    let seal = |w: &Seeded| {
        let (mut copy, _) = served_copy(w);
        let state = copy.tree().to_state();
        let s = copy.seal().unwrap();
        (copy.version(), s.nodes, state)
    };
    let (a, b) = (seal(&k.w), seal(&k.w));
    assert_eq!(a.0, b.0, "the same version");
    assert!(a.1 == b.1, "the same bytes, {} records", a.1.len());
    assert!(a.2 == b.2, "the same state, {} nodes", a.2.nodes.len());
    println!(
        "replayed twice: version {}, {} records the same",
        a.0,
        a.1.len()
    );

    // E302.4's verdict last, so the rest is read whatever it says.
    assert!(
        bay1,
        "Soul 6 up the stair and across bay 1's deck on its sheets: {nodes:?}"
    );
    for (n, (ok, reason, detail)) in walked.iter().enumerate() {
        assert!(ok, "Soul 6 onto sheet {}: {reason} {detail}", n + 1);
    }
    assert_eq!(walked.len(), 4, "Soul 6 walked onto all four sheets");
    println!("E302 done in {} s", t0.elapsed().as_secs());
}

/// The phase a raise's contacts are said in, as the world says it (`engine::raise::RAISE`).
const RAISE: &str = "souls:raise";

/// A deck beam, a kind of this test's own (not a rack's part): 3.6 m long, 140 by 90 mm, its foot at its origin, raised
/// by two and stood on end (#7757, A3); a deck joist ([`DECK_JOIST`]) joins it at its join point, so it is a standing part.
const DECK_BEAM: &str = r#"{"format": "souls-entry/1", "kind": "mars:deck_beam", "owner": "thing",
  "state": {
    "hold_crew": {"n": 28, "type": "int", "unit": "count", "default": 2, "audience": {"rule": "everyone"}},
    "carry_crew": {"n": 29, "type": "int", "unit": "count", "default": 2, "audience": {"rule": "everyone"}},
    "raise_crew": {"n": 30, "type": "int", "unit": "count", "default": 2, "audience": {"rule": "everyone"}}},
  "points": {"foot": {"role": "contact", "at_mm": [0, 0, 0]},
             "join": {"role": "joint", "connector": "joist_socket", "mates": "joist_end", "at_mm": [0, 3000, 45],
                      "yaw_mdeg": 0},
             "grip_low": {"role": "grip", "at_mm": [0, 400, 0]},
             "grip_high": {"role": "grip", "at_mm": [0, 3200, 0]}},
  "geometry": {"bounds_mm": [140, 3600, 90]},
  "children": {"crew": {"kind": "mars:carry_activity", "most": 2}},
  "motion": {"how": "two_hands"}, "loose": {"ever": true}, "text": {"card": "card"}, "card": {"text": "card"}}"#;

/// What joins a deck beam ([`DECK_BEAM`]): a joist, of this test's own.
const DECK_JOIST: &str = r#"{"format": "souls-entry/1", "kind": "mars:deck_joist", "owner": "thing",
  "state": {
    "hold_crew": {"n": 28, "type": "int", "unit": "count", "default": 2, "audience": {"rule": "everyone"}},
    "carry_crew": {"n": 29, "type": "int", "unit": "count", "default": 2, "audience": {"rule": "everyone"}}},
  "links": {"joint": {"n": 1, "from": "mars:deck_beam", "most": 2, "most_per": 2, "audience": {"rule": "everyone"}}},
  "points": {"end_l": {"role": "joint", "connector": "joist_end", "mates": "joist_socket", "at_mm": [0, 0, -1200],
                       "yaw_mdeg": 180000},
             "end_r": {"role": "joint", "connector": "joist_end", "mates": "joist_socket", "at_mm": [0, 0, 1200],
                       "yaw_mdeg": 0},
             "grip_l": {"role": "grip", "at_mm": [0, 50, -1000]},
             "grip_r": {"role": "grip", "at_mm": [0, 50, 1000]}},
  "geometry": {"bounds_mm": [50, 140, 2400]},
  "motion": {"how": "two_hands"}, "loose": {"ever": true}, "text": {"card": "card"}, "card": {"text": "card"}}"#;

/// The row's world with a deck beam ([`DECK_BEAM`]) conjured lying on open ground west of the row, its top toward −z,
/// and Souls 1 and 2 at its raise stations (the lifter beside its top, the footer beside its foot), a crew: its raise
/// asked, stood up on the ground at its foot. The row, the crew and the beam.
fn deck_beam_raised(tag: &str) -> (Row, Id, Id) {
    let (mut r, crew, beam, _) = deck_beam_lying(tag);
    let got = r.hands[0].act("part:raise", crew, BTreeMap::from([(1, beam.to_value())]));
    r.ok(&got, "the deck beam raised");
    (r, crew, beam)
}

/// [`deck_beam_raised`] before the raise is asked, and two joists that a Soul may take in both hands (`mars:take`): one
/// lying by the lifter, one by where the raise takes it. The row, the crew, the beam and the joists.
fn deck_beam_lying(tag: &str) -> (Row, Id, Id, [Id; 2]) {
    deck_beam_lying_among(tag, 2)
}

/// [`deck_beam_lying`] in a world of `souls` Souls, those after the crew's two left where they start. A joist has a take
/// in no steps too (`mars:snatch`), done in the tick it is asked.
fn deck_beam_lying_among(tag: &str, souls: u64) -> (Row, Id, Id, [Id; 2]) {
    let mut r = Row::serve_with(tag, souls, |entries| {
        std::fs::write(entries.join("deck_beam.json"), DECK_BEAM).unwrap();
        let joist = DECK_JOIST.trim_end().strip_suffix('}').unwrap();
        let take = r#""take": {"who": "anyone", "starts": "act", "needs": [{"need": "hand", "free": true}],
            "steps": [{"step": "take"}],
            "effects": [{"change": "reparent", "what": "this", "into": "actor_hand", "event": "taken"}]}"#;
        let snatch = take.replace("\"take\": {\"who", "\"snatch\": {\"who");
        let snatch = snatch.replace("[{\"step\": \"take\"}]", "[]");
        let joist = format!("{joist}, \"forms\": {{{take}, {snatch}}}}}");
        std::fs::write(entries.join("deck_joist.json"), joist).unwrap();
    });
    let spec = Spec::of(&json::parse(DECK_BEAM).unwrap()).unwrap();
    let p = Row::at(-7_000, 2_000);
    let foot = v3(p.x, spec.half_thick, p.z);
    let half = 759_250_125;
    let lie = Quat::new(half, -half, 0, 0).unwrap();
    let got = r.conjure(
        vec![r.lying(1, "mars:deck_beam", foot, lie)],
        "a deck beam lying",
    );
    let beam = got.names[&1];
    let beside = spec.half_width + SIDE;
    let joists = [foot.z - spec.height, foot.z].map(|z| {
        let by = v3(foot.x + beside + 700_000, 0, z);
        let got = r.conjure(
            vec![r.lying(1, "mars:deck_joist", by, Quat::IDENTITY)],
            "a joist on the lifter's side",
        );
        got.names[&1]
    });
    r.walk(
        &[
            (0, v3(foot.x + beside, 0, foot.z - spec.height)),
            (1, v3(foot.x - beside, 0, foot.z)),
        ],
        "the deck beam's raise stations",
    );
    let crew = r.crew(0, &[1]);
    (r, crew, beam, joists)
}

/// #8800: a raise takes both hands of each, as a lift does: with the lifter's hands full it is refused by name and the
/// beam stays where it lies.
#[test]
fn i8800_a_raise_waits_for_the_lifters_hands() {
    let (mut r, crew, beam, [joist, _]) = deck_beam_lying("i8800-raise-full");
    let lifter = body_of(&r.w, r.w.souls[0]);
    let got = r.hands[0].act("mars:take", joist, BTreeMap::new());
    r.ok(&got, "the lifter takes the joist in both hands");
    let lay = where_is(&r.w, beam);
    let got = r.hands[0].act("part:raise", crew, BTreeMap::from([(1, beam.to_value())]));
    println!("#8800 a raise with full hands: {got:?}");
    assert_eq!((got.kind, got.reason.as_str()), (2, "hands-full"));
    // #8867: the joist's entry says two hands, and both are on it; before, the world's kind said nothing and one
    // hand was counted free.
    assert!(got.detail.contains("it has 0"), "{}", got.detail);
    pass(&r.w, Duration::from_secs(1));
    assert_eq!(where_is(&r.w, beam), lay, "the beam lies where it lay");
    assert_eq!(
        where_is(&r.w, joist).0,
        Some(lifter),
        "the joist is still held"
    );
}

/// What Soul `who` asks, `first` then `then`, both in one tick: how each ended.
fn in_one_tick(r: &mut Row, who: usize, first: Asked, then: Asked) -> [Got; 2] {
    // A second connection of the same Soul's, so that both are sent before the world runs on.
    let socket = peer_of(&r.hands[who].s).expect("its socket");
    let mut again = Hand::new(&socket, &r.w, r.w.souls[who]);
    again.sequence = r.hands[who].sequence + 1;
    r.hands[who].send(first.0, first.1, first.2);
    again.send(then.0, then.1, then.2);
    let got = [socket_end(&mut r.hands[who].s), socket_end(&mut again.s)];
    r.hands[who].sequence = again.sequence;
    got
}
type Asked = (&'static str, Id, BTreeMap<u64, Value>);

/// #9223: a take and a raise asked in one tick: the lifter holds the joist, and the raise is refused with the joist named.
/// It was so before too: a raise is written a tick or more after it is asked, and its hands are asked again there.
#[test]
fn i9223_a_take_and_a_raise_in_one_tick_do_not_share_a_hand() {
    let (mut r, crew, beam, [joist, _]) = deck_beam_lying("i9223-raise");
    let lifter = body_of(&r.w, r.w.souls[0]);
    let lay = where_is(&r.w, beam);
    let raise = BTreeMap::from([(1, beam.to_value())]);
    let take = ("mars:snatch", joist, BTreeMap::new());
    let [took, raised] = in_one_tick(&mut r, 0, take, ("part:raise", crew, raise));
    r.ok(&took, "the joist is taken");
    assert_eq!((raised.kind, raised.reason.as_str()), (2, "hands-full"));
    assert!(raised.detail.contains(&show(joist)), "{}", raised.detail);
    pass(&r.w, Duration::from_secs(1));
    assert_eq!(where_is(&r.w, joist).0, Some(lifter), "in its hands");
    assert_eq!(where_is(&r.w, beam), lay, "the beam lies where it lay");
}

/// A small thing with no walk boxes, picked up in the tick it is asked.
const PEG: &str = r#"{"format": "souls-entry/1", "kind": "mars:peg", "owner": "thing", "state": {},
  "geometry": {"bounds_mm": [30, 30, 30]}, "motion": {"how": "one_hand"}, "loose": {"ever": true},
  "forms": {"snatch": {"who": "anyone", "starts": "act", "needs": [{"need": "hand", "free": true}], "steps": [],
    "effects": [{"change": "reparent", "what": "this", "into": "actor_hand", "event": "taken"}]}},
  "text": {"card": "card"}, "card": {"text": "card"}}"#;

/// Frame 1 of the row stood up and held by Soul 2 alone, Soul 3 in reach of its other end with its hands free, a peg on
/// the ground by it, and Soul 4 beside it with a joist in its hands, offered to it. The row, the crew, the peg, the joist
/// and its offer.
fn beside_a_held_frame(tag: &str) -> (Row, Id, Id, Id, Id) {
    let mut r = Row::serve_with(tag, 4, |entries| {
        let joist = DECK_JOIST.trim_end().strip_suffix('}').unwrap();
        let take = r#""take": {"who": "anyone", "starts": "act", "needs": [{"need": "hand", "free": true}],
            "steps": [{"step": "take"}],
            "effects": [{"change": "reparent", "what": "this", "into": "actor_hand", "event": "taken"}]}"#;
        let joist = format!("{joist}, \"forms\": {{{take}}}}}");
        std::fs::write(entries.join("deck_joist.json"), joist).unwrap();
        std::fs::write(entries.join("peg.json"), PEG).unwrap();
    });
    let sites = (0..4).map(|s| (s, Row::at(-5_000, -6_000 + 1_200 * s as i64)));
    r.walk(&sites.collect::<Vec<_>>(), "the four to the site");
    let (crew, _) = r.raise("frame_1", -1, (0, 1));
    let by = body_at(&r.w, body_of(&r.w, r.w.souls[0]));
    r.leave(0, crew, "one holder is enough");
    let out = |dx: i64, dz: i64| v3(by.x + dx, 0, by.z + dz);
    r.walk(&[(0, out(3_000_000, 3_000_000))], "Soul 1 away");
    let laid = vec![
        r.lying(1, "mars:peg", out(300_000, 300_000), Quat::IDENTITY),
        r.lying(2, "mars:deck_joist", out(2_500_000, 0), Quat::IDENTITY),
    ];
    let got = r.conjure(laid, "a peg and a joist");
    let (peg, joist) = (got.names[&1], got.names[&2]);
    r.walk(&[(3, out(1_900_000, 0))], "Soul 4 by the joist");
    let got = r.hands[3].act("mars:take", joist, BTreeMap::new());
    r.ok(&got, "Soul 4 takes the joist");
    r.walk(
        &[(2, by), (3, out(1_000_000, 0))],
        "Souls 3 and 4 by the frame",
    );
    let give = BTreeMap::from([
        (1, pinned_activity(&r.w, "mars:carry_activity")),
        (2, Value::Text(Name::new("mars:front").unwrap())),
        (
            3,
            Value::Array(vec![body_of(&r.w, r.w.souls[2]).to_value()]),
        ),
        (4, joist.to_value()),
    ]);
    let got = r.hands[3].act("activity:offer", r.w.ground, give);
    r.ok(&got, "Soul 4 offers it to Soul 3");
    let events = logged(&r.w);
    let offer = events
        .iter()
        .flat_map(|p| &p.effects)
        .filter(|e| got.entries.contains(&e.envelope.sequence))
        .flat_map(|e| e.events.iter().flatten())
        .find(|ev| ev.name.as_str() == "souls:offer")
        .map(|ev| replica::effects::read_id(&ev.fields[&1]).unwrap())
        .expect("the offer");
    (r, crew, peg, joist, offer)
}

/// #9223: whether crew `crew`'s holds name Soul 3, and what its own hands hold.
fn hands_of_3(r: &Row, crew: Id, things: [Id; 2]) -> (bool, Vec<Id>) {
    let body = body_of(&r.w, r.w.souls[2]);
    let on = r
        .holds(crew)
        .is_some_and(|h| h.holds.iter().any(|x| x.body == body));
    let held = |t: &Id| where_is(&r.w, *t).0 == Some(body);
    (on, things.into_iter().filter(held).collect())
}

/// #9223: what a tick has put into a Soul's hand counts for the hold it is given in that tick. Soul 3 picks up a peg and
/// joins the crew that holds a frame up, in one tick; it stands in reach. It holds the peg, and no hold of the crew's names
/// it. Before, its hands were free by the world as it stood before the tick: the hold took both, the peg in one of them.
#[test]
fn i9223_a_take_and_a_hold_in_one_tick_do_not_share_a_hand() {
    let (mut r, crew, peg, joist, _) = beside_a_held_frame("i9223-take");
    let take = ("mars:snatch", peg, BTreeMap::new());
    let join = ("activity:join", crew, BTreeMap::new());
    let [took, joined] = in_one_tick(&mut r, 2, take, join);
    println!("#9223 a take {took:?}, a join {joined:?}");
    r.ok(&took, "the peg is taken");
    r.ok(&joined, "it joins");
    assert_eq!(hands_of_3(&r, crew, [peg, joist]), (false, vec![peg]));
}

/// #9223: the same with a joist another Soul passes it, whichever of the two it asks first. The pass first: it holds the
/// joist, and no hold names it. The join first: its hands are on the frame, and the pass is refused, naming that.
#[test]
fn i9223_a_pass_and_a_hold_in_one_tick_do_not_share_a_hand() {
    let (mut r, crew, peg, joist, offer) = beside_a_held_frame("i9223-pass");
    let accept = ("activity:accept", offer, BTreeMap::new());
    let join = ("activity:join", crew, BTreeMap::new());
    let [passed, joined] = in_one_tick(&mut r, 2, accept, join);
    println!("#9223 a pass {passed:?}, a join {joined:?}");
    r.ok(&passed, "the joist is passed");
    r.ok(&joined, "it joins");
    assert_eq!(hands_of_3(&r, crew, [peg, joist]), (false, vec![joist]));
}

#[test]
fn i9223_a_hold_and_a_pass_in_one_tick_do_not_share_a_hand() {
    let (mut r, crew, peg, joist, offer) = beside_a_held_frame("i9223-hold");
    let accept = ("activity:accept", offer, BTreeMap::new());
    let join = ("activity:join", crew, BTreeMap::new());
    let [joined, passed] = in_one_tick(&mut r, 2, join, accept);
    println!("#9223 a join {joined:?}, a pass {passed:?}");
    r.ok(&joined, "it joins");
    assert_eq!(hands_of_3(&r, crew, [peg, joist]), (true, vec![]));
    assert_eq!(
        (passed.kind, passed.reason.as_str()),
        (2, "give.no-free-hand")
    );
    assert!(passed.detail.contains(&show(crew)), "{}", passed.detail);
}

/// #8800: the hands that hold a part up are on it, while it turns and once it stands held: the lifter takes nothing up.
/// Its crew can leave all the same, and then it takes the joist.
#[test]
fn i8800_hands_that_hold_a_part_up_take_nothing_else() {
    let (mut r, crew, beam, joists) = deck_beam_lying("i8800-raise-take");
    let lifter = body_of(&r.w, r.w.souls[0]);
    let got = r.hands[0].act("part:raise", crew, BTreeMap::from([(1, beam.to_value())]));
    r.ok(&got, "the deck beam raised");
    for (phase, joist) in [RAISE, HELD].into_iter().zip(joists) {
        run_until(
            &r,
            crew,
            |h| h.phase == phase,
            "the raise never came so far",
        );
        let got = r.hands[0].act("mars:take", joist, BTreeMap::new());
        println!("#8800 a take in {phase}: {got:?}");
        // #8867: refused at the ask by the form's own need of a free hand, as for any hand that is full, in words that
        // name the part and the way out; before, the need was met and the take was refused only where it was written.
        assert_eq!(
            (got.kind, got.reason.as_str()),
            (2, "no_free_hand"),
            "{phase}"
        );
        for said in [show(beam), "activity:leave".to_owned()] {
            assert!(got.detail.contains(&said), "{phase}: {}", got.detail);
        }
        assert_ne!(where_is(&r.w, joist).0, Some(lifter), "{phase}: not taken");
    }
    for k in [1, 0] {
        let got = r.hands[k].act("activity:leave", crew, BTreeMap::new());
        r.ok(&got, "a holder leaves");
    }
    pass(&r.w, Duration::from_secs(3));
    let got = r.hands[0].act("mars:take", joists[1], BTreeMap::new());
    r.ok(&got, "its hands are its own again");
}

/// Runs the row's world on until crew `crew`'s contacts say `until`, at most 60 s of the world's time.
fn run_until(r: &Row, crew: Id, until: impl Fn(&Holds) -> bool, what: &str) {
    let t0 = world_tick(&r.w);
    while r.holds(crew).is_none_or(|h| !until(&h)) {
        if world_since(&r.w, t0) > Duration::from_secs(60) {
            r.says();
            panic!("{what}: {:?}", r.holds(crew));
        }
        pass(&r.w, Duration::from_millis(50));
    }
}

/// #7757, A3 (racks first, never racks only): a deck beam, not a rack's part, raised by two Souls. Its crew's hands
/// are said along it at each step of the raise, then slide on to where a standing part is held, and it is held.
#[test]
fn a_deck_beam_is_raised_by_two_and_held_once_their_hands_are_there() {
    let (r, crew, beam) = deck_beam_raised("deck-beam-raise");
    run_until(&r, crew, |h| h.phase == HELD, "the deck beam never held");
    let said: Vec<Holds> = logged(&r.w)
        .iter()
        .flat_map(|p| p.effects.iter())
        .flat_map(|e| e.events.iter().flatten())
        .filter(|ev| ev.name.as_str() == GRIPS && ev.fields.get(&1) == Some(&crew.to_value()))
        .filter_map(|ev| Holds::read(&Value::Map(ev.fields.clone())))
        .collect();
    let raising = said.iter().filter(|h| h.phase == RAISE).count();
    println!(
        "deck beam: {raising} raise contacts said, then {:?}",
        said.last()
    );
    assert!(
        raising > 2,
        "its hands are said along it as it goes: {raising}"
    );
    let held = said.last().unwrap();
    assert_eq!(held.load, beam);
    assert_eq!(held.holds.len(), 2, "both hold it");
    for h in &held.holds {
        assert_eq!(h.hands.map(|p| p.y), HOLD_HANDS, "standing hold");
    }
}

/// #7757: a leave while the deck beam's crew's hands are still sliding on to the standing hold ends that slide: the
/// leave's own contacts stand, never overwritten by the slide's (no more said in its phase), and no later contacts name
/// #7757: a holder leaving while the crew's hands slide on to their hold. A leave asked while the part turns is kept
/// (the fifth order) and taken once it stands, inside the slide: the leaver's contacts go and the one left slides on
/// to its hold; with every holder gone the slide ends and nothing is held. No contact said after names a leaver.
#[test]
fn a_leave_while_the_hands_settle_ends_the_slide() {
    for all in [false, true] {
        let (mut r, crew, _) = deck_beam_raised(if all {
            "deck-beam-all-leave"
        } else {
            "deck-beam-leave"
        });
        run_until(&r, crew, |h| h.phase == RAISE, "the raise never began");
        // Asked mid-raise, the leave is kept and taken once the part stands: it lands inside the 1 s slide.
        let before = logged(&r.w).len();
        let got = r.hands[1].act("activity:leave", crew, BTreeMap::new());
        assert_eq!(
            got.kind, 1,
            "a leave mid-raise is taken once it stands: {got:?}"
        );
        let at = r.holds(crew).expect("contacts at the leave");
        assert_eq!(at.phase, RAISE, "the leave lands inside the slide: {at:?}");
        let mut gone = vec![body_of(&r.w, r.w.souls[1])];
        if all {
            let got = r.hands[0].act("activity:leave", crew, BTreeMap::new());
            assert_eq!(got.kind, 1, "the last holder's leave is taken: {got:?}");
            gone.push(body_of(&r.w, r.w.souls[0]));
        }
        pass(&r.w, Duration::from_secs(3));
        // What the world said from the last leave on (the raise's own end may be said in the leave's tick, before it).
        let said: Vec<(String, Option<Holds>)> = logged(&r.w)[before..]
            .iter()
            .flat_map(|p| p.effects.iter())
            .flat_map(|e| e.events.iter().flatten())
            .map(|ev| {
                let h = (ev.name.as_str() == GRIPS && ev.fields.get(&1) == Some(&crew.to_value()))
                    .then(|| Holds::read(&Value::Map(ev.fields.clone())))
                    .flatten();
                (ev.name.as_str().to_owned(), h)
            })
            .collect();
        let left = said
            .iter()
            .rposition(|(name, _)| name == "souls:activity-left")
            .expect("the leave is said");
        let after: Vec<Holds> = said[left..].iter().filter_map(|(_, h)| h.clone()).collect();
        for h in &after {
            let who: Vec<_> = h
                .holds
                .iter()
                .map(|x| (gone.contains(&x.body), x.hands[0].y))
                .collect();
            println!(
                "after the leave: {} {} {:?} {who:?}",
                h.phase, h.since, h.until
            );
        }
        if all {
            assert!(
                after.iter().all(|h| h.phase != HELD),
                "nobody left holds it: {after:?}"
            );
            let last = after.last().map_or(0, |h| h.holds.len());
            assert_eq!(last, 0, "no holder is said once all have left: {after:?}");
        } else {
            for h in &after {
                assert!(
                    !h.holds.iter().any(|x| gone.contains(&x.body)),
                    "no contacts name the one who left: {h:?}"
                );
            }
            let held = after.last().expect("the one left is said");
            assert_eq!(held.phase, HELD, "the one left holds it: {held:?}");
            assert_eq!(held.holds.len(), 1);
            let [lo, hi] = held.holds[0].hands;
            assert_eq!([lo.y, hi.y], HOLD_HANDS, "at its hold: {held:?}");
        }
    }
}

/// #9084: the reasons said on crew `crew` why a kept leave waits (`souls:member-waiting`, field 2), in order.
fn waits_said(w: &Seeded, crew: Id) -> Vec<String> {
    waits_said_at(w, crew, 2)
}

/// #9084: field `f` of each `souls:member-waiting` said on crew `crew` (2 the reason, 3 its words), in order.
fn waits_said_at(w: &Seeded, crew: Id, f: u64) -> Vec<String> {
    logged(w)
        .iter()
        .flat_map(|p| p.effects.iter())
        .flat_map(|e| e.events.iter().flatten())
        .filter(|ev| {
            ev.name.as_str() == "souls:member-waiting"
                && ev.fields.get(&1) == Some(&crew.to_value())
        })
        .map(|ev| match ev.fields.get(&f) {
            Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
            other => format!("{other:?}"),
        })
        .collect()
}

/// #9084: a holder is a member whose hands are on the part. Souls 1 and 2 raise frame 1 into the row (unbraced, it
/// stands only while held; one holder is enough); Soul 3, a joist in both hands, joins their crew (accepted) and holds
/// nothing of it. Soul 1 leaves: Soul 2 still holds it. Soul 2's leave would leave it held by nobody (the helper is
/// no holder), so it is kept: frame 1 is to be laid down by Soul 2, its last holder, alone. The row leaves no side
/// clear to lay it on, so the wait says so once, and Soul 2 holds it on. Before, the helper counted as a holder: the
/// leave went through at once, nothing was said, and frame 1 stood in its slot with no hands on it.
#[test]
fn i9084_a_helper_with_full_hands_holds_nothing_and_the_last_holder_holds_on() {
    let mut r = Row::serve_with("i9084-helper", 3, |entries| {
        let joist = DECK_JOIST.trim_end().strip_suffix('}').unwrap();
        let take = r#""take": {"who": "anyone", "starts": "act", "needs": [{"need": "hand", "free": true}],
            "steps": [{"step": "take"}],
            "effects": [{"change": "reparent", "what": "this", "into": "actor_hand", "event": "taken"}]}"#;
        let joist = format!("{joist}, \"forms\": {{{take}}}}}");
        std::fs::write(entries.join("deck_joist.json"), joist).unwrap();
    });
    r.walk(
        &(0..3)
            .map(|s| (s, Row::at(-5_000, -6_000 + 1_200 * s as i64)))
            .collect::<Vec<_>>(),
        "the three to the site",
    );
    let (crew, _) = r.raise("frame_1", -1, (0, 1));
    let frame = r.nodes["frame_1"];
    let at = Row::at(-5_000, -3_600);
    let got = r.conjure(
        vec![r.lying(
            1,
            "mars:deck_joist",
            v3(at.x + 700_000, 0, at.z),
            Quat::IDENTITY,
        )],
        "a joist by Soul 3",
    );
    let joist = got.names[&1];
    let got = r.hands[2].act("mars:take", joist, BTreeMap::new());
    r.ok(&got, "Soul 3 takes the joist in both hands");
    let (fx, fz) = (r.plan.x("frame_1"), r.plan.z("frame_1"));
    r.walk(&[(2, Row::at(fx + 1_500, fz))], "Soul 3 beside the frame");
    let got = r.hands[2].act("activity:join", crew, BTreeMap::new());
    r.ok(&got, "Soul 3 joins with the joist in hand");
    // #9152: full hands are said, in reach or out of it. Out of reach the word gives the point to stand at; Soul 3
    // walks there, and at that walk's end, in reach and its hands still full, the word gives its own place.
    let helper_told = |r: &Row| -> Vec<(Vec3, bool)> {
        let helper = body_of(&r.w, r.w.souls[2]);
        logged(&r.w)
            .iter()
            .flat_map(|p| p.effects.iter())
            .flat_map(|e| e.events.iter().flatten())
            .filter(|ev| {
                ev.name.as_str() == "souls:hold-out-of-reach"
                    && ev.fields.get(&1) == Some(&crew.to_value())
                    && ev.fields.get(&3) == Some(&helper.to_value())
            })
            .map(|ev| {
                let Some(Value::Array(p)) = ev.fields.get(&5) else {
                    panic!("its point: {ev:?}")
                };
                let n = |v: &Value| match v {
                    Value::Uint(i) => i64::try_from(*i).unwrap(),
                    Value::Nint(i) => -i64::try_from(*i).unwrap() - 1,
                    _ => panic!("a point's number: {v:?}"),
                };
                let full =
                    ev.fields.get(&6) == Some(&Value::Text(Name::new("souls:hands-full").unwrap()));
                (v3(n(&p[0]), n(&p[1]), n(&p[2])), full)
            })
            .collect()
    };
    let told = helper_told(&r);
    assert_eq!(told.len(), 1, "told once at its join: {told:?}");
    assert!(told[0].1, "out of reach with full hands: said so: {told:?}");
    r.walk(&[(2, told[0].0)], "Soul 3 to the point the world named");
    let told = helper_told(&r);
    let stands = body_at(&r.w, body_of(&r.w, r.w.souls[2]));
    println!("#9152 the helper's words: {told:?}; it stands at {stands:?}");
    assert_eq!(told.len(), 2, "told again at its walk's end: {told:?}");
    assert!(told[1].1, "in reach with full hands: said so");
    assert!(
        (told[1].0.x - stands.x)
            .abs()
            .max((told[1].0.z - stands.z).abs())
            <= 1_000,
        "the point is its own place: {:?} against {stands:?}",
        told[1].0
    );
    assert!(
        r.holds(crew).is_none_or(|h| h
            .holds
            .iter()
            .all(|x| x.body != body_of(&r.w, r.w.souls[2]))),
        "and no hold names it"
    );
    r.walk(
        &[(2, Row::at(fx + 1_500, fz))],
        "Soul 3 back beside the frame",
    );
    r.leave(0, crew, "one holder is enough");
    let seated = where_is(&r.w, frame);
    let holder = body_of(&r.w, r.w.souls[1]);
    let helper = body_of(&r.w, r.w.souls[2]);
    while r.s.lines.try_recv().is_ok() {}
    r.hands[1].send("activity:leave", crew, BTreeMap::new());
    pass(&r.w, Duration::from_secs(5));
    let said = waits_said(&r.w, crew);
    let words = waits_said_at(&r.w, crew, 3);
    // R92: the kept leave is asked again every tick; the hold it would drop is refused by B18 each time, quietly.
    let noise: Vec<String> = std::iter::from_fn(|| r.s.lines.try_recv().ok())
        .filter(|l| l.contains("were not said"))
        .collect();
    println!(
        "#9084 the wait's words {words:?}; {} lines of grips not said",
        noise.len()
    );
    assert!(
        noise.is_empty(),
        "the kept leave is quiet: {:?}",
        noise.first()
    );
    // R92: the member with no hands on the frame is named, with its next step.
    assert!(
        words.iter().any(|w| w.contains(&show(helper))
            && w.contains("frees its hands (hands:set-down) and asks part:unseat with this crew")
            && w.len() <= 240),
        "names the helper: {words:?}"
    );
    let held = r.holds(crew).expect("the crew's holds");
    println!(
        "#9084 Soul 2 asks to leave, Soul 3 beside the frame: said {said:?}; frame 1 in {:?}; held by {:?}",
        where_is(&r.w, frame),
        held.holds.iter().map(|h| h.body).collect::<Vec<_>>()
    );
    // Kept, the frame held by its last holder: Soul 3 stands where it would be laid, and the wait says so.
    assert_eq!(
        said,
        vec!["laydown.no-room".to_owned()],
        "the wait names its cause"
    );
    assert_eq!(
        where_is(&r.w, frame),
        seated,
        "frame 1 still standing in its slot"
    );
    assert_eq!(
        held.holds.iter().map(|h| h.body).collect::<Vec<_>>(),
        vec![holder],
        "held by Soul 2, never by the helper"
    );
    assert_eq!(
        where_is(&r.w, joist).0,
        Some(body_of(&r.w, r.w.souls[2])),
        "the joist still in Soul 3's hands"
    );
    // R101: the step the words give. Soul 3 puts the joist down and asks part:unseat with the crew: Souls 2 and 3 take
    // frame 1 out of its slot together, and Soul 2's kept leave then goes through, the frame set down.
    let got = r.hands[2].act("hands:set-down", joist, BTreeMap::new());
    r.ok(&got, "Soul 3 puts the joist down");
    let got = r.hands[2].act("part:unseat", crew, BTreeMap::from([(1, frame.to_value())]));
    println!("#9084 Soul 3 asks part:unseat with the crew: {got:?}");
    r.ok(&got, "Souls 2 and 3 take frame 1 out together");
    pass(&r.w, Duration::from_secs(15));
    let gone = socket_end(&mut r.hands[1].s);
    let laid = where_is(&r.w, frame);
    println!("#9084 then Soul 2's leave: {gone:?}; frame 1 in {laid:?}");
    assert_ne!(laid.0, seated.0, "frame 1 out of its slot");
    assert_eq!(gone.kind, 1, "Soul 2's kept leave goes through: {gone:?}");
    assert_eq!(laid.0, Some(r.w.ground), "frame 1 set down on the ground");
}

/// What joins the 6 m upright in [`i9152_four_souls_raise_the_6m_upright_and_lay_it_down_every_hand_where_the_world_says`]:
/// a tie of this test's own.
pub(super) const TIE_6M: &str = r#"{"format": "souls-entry/1", "kind": "mars:test_tie", "owner": "thing",
  "state": {
    "hold_crew": {"n": 28, "type": "int", "unit": "count", "default": 2, "audience": {"rule": "everyone"}},
    "carry_crew": {"n": 29, "type": "int", "unit": "count", "default": 2, "audience": {"rule": "everyone"}}},
  "links": {"joint": {"n": 1, "from": "mars:rack_upright_6m", "most": 2, "most_per": 2,
                      "audience": {"rule": "everyone"}}},
  "points": {"end_l": {"role": "joint", "connector": "tie_end", "mates": "tie_socket", "at_mm": [0, 0, -1200],
                       "yaw_mdeg": 180000},
             "end_r": {"role": "joint", "connector": "tie_end", "mates": "tie_socket", "at_mm": [0, 0, 1200],
                       "yaw_mdeg": 0},
             "grip_l": {"role": "grip", "at_mm": [0, 50, -1000]},
             "grip_r": {"role": "grip", "at_mm": [0, 50, 1000]}},
  "geometry": {"bounds_mm": [50, 140, 2400]},
  "motion": {"how": "two_hands"}, "loose": {"ever": true}, "text": {"card": "card"}, "card": {"text": "card"}}"#;

/// A crew's said holds, in order, from log part `from` on: each `souls:carry-grips` naming `crew`.
fn holds_said(w: &Seeded, crew: Id, from: usize) -> Vec<Holds> {
    logged(w)
        .iter()
        .skip(from)
        .flat_map(|p| p.effects.iter())
        .flat_map(|e| e.events.iter().flatten())
        .filter(|ev| ev.name.as_str() == GRIPS && ev.fields.get(&1) == Some(&crew.to_value()))
        .filter_map(|ev| Holds::read(&Value::Map(ev.fields.clone())))
        .collect()
}

/// Where `part` is on the ground now, seated, standing loose or riding its crew's node.
fn part_pose(w: &Seeded, part: Id) -> sim::ground::scene::Xform {
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    sim::ground::scene::xform_to(t, t.handle(part).unwrap(), t.handle(w.ground).unwrap())
        .or_else(|_| held_unstuck::carried_pose(t, part, w.ground))
        .unwrap()
}

/// Each of `holds`' hands is within a grip's reach, on the plan, of where its holder stands now, and no two hands on
/// the part share a place: where the world says a hand is, a body can put it. Returns the farthest, µm.
fn hands_in_reach(w: &Seeded, part: Id, holds: &Holds, what: &str) -> i64 {
    let x = part_pose(w, part);
    let mut far = 0;
    for h in &holds.holds {
        let feet = body_at(w, h.body);
        for hand in h.hands {
            let p = x.point(hand).unwrap();
            let d =
                (i128::from(p.x - feet.x).pow(2) + i128::from(p.z - feet.z).pow(2)).isqrt() as i64;
            assert!(
                d <= sim::activity::carry::GRIP_REACH,
                "{what}: {}'s hand is {} mm from where it stands ({:?} in {})",
                show(h.body),
                d / 1000,
                holds.holds,
                holds.phase
            );
            far = far.max(d);
        }
    }
    let hands: Vec<Vec3> = holds.holds.iter().flat_map(|h| h.hands).collect();
    for (i, a) in hands.iter().enumerate() {
        for b in &hands[i + 1..] {
            assert!(
                a.x != b.x || (a.y - b.y).abs() >= 100_000,
                "{what}: two hands at one place: {:?}",
                holds.holds
            );
        }
    }
    far
}

/// #9152: a raise takes the crew its part's entry says. The 6 m upright says four: a crew of two is refused
/// `raise.crew-too-small`, saying it takes four; four Souls raise it by their own commands, one footing it and three
/// lifting, each at its own hold beside its own post, and lay it down again where it lay. On every tick of both ways
/// the part's holds name all four (never fewer, never released: no tick with the part unsupported), and at every
/// sample each said hand is within a grip's reach of where its holder stands and no two hands share a place. It
/// stands held by all four between the two, and its crew lets go only once it lies. On main the 6 m upright names no
/// foot and no raise is possible (`raise.no-foot`).
#[test]
fn i9152_four_souls_raise_the_6m_upright_and_lay_it_down_every_hand_where_the_world_says() {
    let Four {
        mut r,
        upright,
        crew,
        bodies,
        lying,
        standing,
        foot,
    } = four_at_the_upright("i9152-6m", 4);
    four_raise_and_lower(&mut r, upright, crew, &bodies, lying, standing);
    // It lies where it lay, and its crew lets go.
    let (parent, _, at) = where_is(&r.w, upright);
    assert_eq!(parent, Some(r.w.ground));
    assert!(
        apart_mm(at, foot) <= 50,
        "it lies with its foot where it was: {at:?}"
    );
    for k in 0..4 {
        r.leave(k, crew, "the upright lies");
    }
}

/// #9152: one of four leaves while the part leans. Leave is always accepted: Soul 4, a lifter, asks to leave two
/// seconds into the raise. It is not refused; it is kept, the Soul holding on, and no hold is let go while the part
/// leans: every hold said on the way up still names all four. Its leave is answered once the part stands, and then
/// the holds name the three that stay, still held.
#[test]
fn i9152_one_of_four_leaves_while_the_upright_leans_and_holds_on_until_it_stands() {
    let Four {
        mut r,
        upright,
        crew,
        bodies,
        ..
    } = four_at_the_upright("i9152-6m-leave", 4);
    let from = logged(&r.w).len();
    let got = r.hands[0].act(
        "part:raise",
        crew,
        BTreeMap::from([(1, upright.to_value())]),
    );
    r.ok(&got, "part:raise");
    pass(&r.w, Duration::from_secs(2));
    let leaning = holds_said(&r.w, crew, from);
    assert_eq!(
        leaning.last().map(|h| h.phase.as_str()),
        Some(RAISE),
        "on its way up"
    );
    let up = part_pose(&r.w, upright).rot.rotate(v3(0, M, 0)).unwrap();
    assert!(up.y > M / 50 && up.y < M - M / 10, "it leans: {up:?}");
    // The test's clock runs the world until the leave is answered.
    let left = r.hands[3].act("activity:leave", crew, BTreeMap::new());
    println!("#9152 a lifter's leave while it leans: {left:?}");
    assert_eq!(left.kind, 1, "leave is always accepted: {left:?}");
    let up = part_pose(&r.w, upright).rot.rotate(v3(0, M, 0)).unwrap();
    assert!(up.y >= M - M / 100, "answered once it stands: {up:?}");
    // The raise's last second of holds runs out, and they are said held.
    pass(&r.w, Duration::from_secs(2));
    let said = holds_said(&r.w, crew, from);
    let released = sim::activity::carry::grips::RELEASED;
    // On the way: the raise's own holds, before its end (the hold said as it comes to stand names when it ends).
    let on_the_way: Vec<&Holds> = said
        .iter()
        .filter(|h| h.phase == RAISE && h.until.is_none())
        .collect();
    assert!(on_the_way.len() > leaning.len(), "the raise went on");
    for h in &on_the_way {
        assert_eq!(
            h.holds.iter().map(|x| x.body).collect::<Vec<_>>(),
            bodies,
            "while it leans all four hold, the leaver too: {h:?}"
        );
    }
    assert!(said.iter().all(|h| h.phase != released), "never let go");
    // As it comes to stand the leaver goes: from then on the three that stay, never fewer, and never four again.
    let names: Vec<usize> = said.iter().map(|h| h.holds.len()).collect();
    let gone = names.iter().position(|n| *n == 3).expect("the leaver goes");
    assert!(
        names[..gone].iter().all(|n| *n == 4) && names[gone..].iter().all(|n| *n == 3),
        "four, then the three that stay: {names:?}"
    );
    for h in &said[gone..] {
        assert!(
            h.until.is_some() || h.phase == HELD,
            "no hold of three while it is on its way: {h:?}"
        );
        assert_eq!(
            h.holds.iter().map(|x| x.body).collect::<Vec<_>>(),
            bodies[..3]
        );
    }
    let last = said.last().unwrap();
    println!("#9152 after the leave: {last:?}");
    assert_eq!(last.phase, HELD);
    assert_eq!(
        last.holds.iter().map(|x| x.body).collect::<Vec<_>>(),
        bodies[..3],
        "the three that stay hold it standing"
    );
    hands_in_reach(&r.w, upright, last, "held standing by three");
}

/// #8500: a body in the arc of a part four lay down stops all four. The upright stands held by them; Soul 5 stands 1.5 m
/// in front of it, where it comes down. It comes down as far as it can and stops, its crew's track naming Soul 5; while
/// it waits neither the part nor any of the four moves, and its holds go on naming all four, each in reach. Soul 5 gone,
/// it goes on by itself and lies, and only then is it let go.
#[test]
fn i8500_four_souls_stop_with_the_upright_over_a_body_and_go_on_together() {
    let Four {
        mut r,
        upright,
        crew,
        bodies,
        standing,
        foot,
        ..
    } = four_at_the_upright("i8500-6m", 5);
    let clear = v3(foot.x, 0, foot.z + 7_600_000);
    r.walk(&[(4, clear)], "Soul 5 beyond the upright's top");
    let fifth = body_of(&r.w, r.w.souls[4]);
    let from = logged(&r.w).len();
    let got = r.hands[0].act(
        "part:raise",
        crew,
        BTreeMap::from([(1, upright.to_value())]),
    );
    r.ok(&got, "part:raise");
    let until = |r: &Row, from: usize, phase: &str| {
        let t0 = world_tick(&r.w);
        while holds_said(&r.w, crew, from)
            .last()
            .is_none_or(|h| h.phase != phase)
        {
            pass(&r.w, Duration::from_millis(200));
            assert!(
                world_since(&r.w, t0) < Duration::from_secs(90),
                "never {phase}"
            );
        }
    };
    until(&r, from, HELD);
    let mut to: Vec<(usize, Vec3)> = (0..4).map(|k| (k, standing[k])).collect();
    to.push((4, v3(foot.x, 0, foot.z + 1_500_000)));
    r.walk(
        &to,
        "the four beside the standing upright, Soul 5 in front of it",
    );
    let from = logged(&r.w).len();
    let toward = Value::Array(vec![int(0), int(0), int(M)]);
    let got = r.hands[0].act(
        "part:lower",
        crew,
        BTreeMap::from([(1, upright.to_value()), (3, toward)]),
    );
    r.ok(&got, "part:lower");
    // Each `souls:carry-track` of the crew since: its phase, and whom it names in the way.
    let tracks = |r: &Row| -> Vec<(String, Option<Id>)> {
        logged(&r.w)
            .iter()
            .skip(from)
            .flat_map(|p| p.effects.iter())
            .flat_map(|e| e.events.iter().flatten())
            .filter(|ev| {
                ev.name.as_str() == "souls:carry-track"
                    && ev.fields.get(&1) == Some(&crew.to_value())
            })
            .filter_map(|ev| match ev.fields.get(&3) {
                Some(Value::Text(t)) => Some((
                    t.as_str().to_owned(),
                    ev.fields
                        .get(&7)
                        .and_then(|v| replica::effects::read_id(v).ok()),
                )),
                _ => None,
            })
            .collect()
    };
    let waits = ("souls:raise-waits".to_owned(), Some(fifth));
    let t0 = world_tick(&r.w);
    while !tracks(&r).contains(&waits) {
        pass(&r.w, Duration::from_millis(200));
        assert!(
            world_since(&r.w, t0) < Duration::from_secs(30),
            "never said to wait: {:?}",
            tracks(&r)
        );
    }
    let now = |r: &Row| -> (Vec3, Vec<Vec3>) {
        (
            part_pose(&r.w, upright).rot.rotate(v3(0, M, 0)).unwrap(),
            bodies.iter().map(|b| body_at(&r.w, *b)).collect(),
        )
    };
    let stopped = now(&r);
    println!("#8500 four stopped over Soul 5: its length {:?}", stopped.0);
    assert!(
        stopped.0.y > M / 10 && stopped.0.y < M - M / 1000,
        "it leans: {:?}",
        stopped.0
    );
    pass(&r.w, Duration::from_secs(3));
    let later = now(&r);
    assert_eq!(later.0, stopped.0, "the part stands still");
    for (k, (a, b)) in stopped.1.iter().zip(&later.1).enumerate() {
        assert!(
            apart_mm(*a, *b) <= 10,
            "Soul {} walks on: {a:?} {b:?}",
            k + 1
        );
    }
    let held = holds_said(&r.w, crew, from).pop().expect("its holds");
    assert_eq!(
        held.holds.iter().map(|h| h.body).collect::<Vec<_>>(),
        bodies
    );
    hands_in_reach(&r.w, upright, &held, "stopped over a body");
    r.walk(&[(4, clear)], "Soul 5 out of its way");
    until(&r, from, sim::activity::carry::grips::RELEASED);
    let said = tracks(&r);
    println!("#8500 four lay it down: {said:?}");
    assert_eq!(said.iter().filter(|t| **t == waits).count(), 1, "{said:?}");
    assert_eq!(
        said.last().map(|t| t.0.as_str()),
        Some("souls:lowered"),
        "{said:?}"
    );
    for h in holds_said(&r.w, crew, from).iter().rev().skip(1) {
        assert_eq!(
            h.holds.iter().map(|x| x.body).collect::<Vec<_>>(),
            bodies,
            "all four hold it until it lies"
        );
    }
    let (parent, _, at) = where_is(&r.w, upright);
    assert_eq!(parent, Some(r.w.ground));
    assert!(apart_mm(at, foot) <= 50, "its foot where it was: {at:?}");
    for k in 0..4 {
        r.leave(k, crew, "the upright lies");
    }
}

/// What [`four_at_the_upright`] sets up.
struct Four {
    r: Row,
    upright: Id,
    crew: Id,
    bodies: Vec<Id>,
    lying: [Vec3; 4],
    standing: [Vec3; 4],
    foot: Vec3,
}

/// A 6 m upright lying west of the row, four Souls at their places beside it, a crew of two refused, a crew of four
/// formed.
fn four_at_the_upright(tag: &str, souls: u64) -> Four {
    use replica::kinds::sizes::Size;
    use sim::activity::carry::raise::Raise;
    // The shipped 6 m upright names no join point yet (its beam seats are #9142's), and the structure rule reads a
    // kind as a part only when another kind joins it: so the world's own entry gets one join point here, and a tie of
    // this test's own joins it. Its foot, its grips, its bounds and its raise crew are the shipped entry's.
    let shipped = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../content/kinds/construction/rack_upright_6m.json"),
    )
    .unwrap();
    let seat = r#""points": {"tie_seat": {"role": "joint", "connector": "tie_socket", "mates": "tie_end",
        "at_mm": [0, 3000, 38], "yaw_mdeg": 0},"#;
    let patched = shipped.replacen("\"points\": {", seat, 1);
    assert_ne!(patched, shipped, "its points were found");
    let mut r = Row::serve_with(tag, souls, |entries| {
        std::fs::write(entries.join("rack_upright_6m.json"), &patched).unwrap();
        std::fs::write(entries.join("test_tie.json"), TIE_6M).unwrap();
    });
    let entry = json::parse(&patched).unwrap();
    let spec = Spec::of(&entry).expect("its raise");
    assert_eq!(spec.crew, 4, "its entry says four raise it");
    let mut grips: Vec<i64> = sim::activity::carry::grips::grips_of(&entry)
        .unwrap()
        .iter()
        .map(|g| g.at.y)
        .collect();
    grips.sort();
    let places = spec.places(3, &grips).expect("places for three lifters");
    // Lying west of the row and its piles, its foot to the south, its top toward +z.
    let foot = {
        let p = Row::at(-9_000, -3_000);
        v3(p.x, spec.half_thick, p.z)
    };
    let half = 759_250_125;
    let lie = Quat::from_yaw_mdeg(180_000)
        .unwrap()
        .then(Quat::new(half, -half, 0, 0).unwrap())
        .unwrap();
    let got = r.conjure(
        vec![r.lying(1, "mars:rack_upright_6m", foot, lie)],
        "a 6 m upright lying",
    );
    let upright = got.names[&1];
    // Where each stands, as the raise's own geometry has it: the asker (Soul 1) at its post's top, Soul 2 at the
    // foot, Soul 3 at the other post's top, Soul 4 at the grip nearest the middle of the asker's post.
    let west = v3(foot.x - 2 * M, 0, foot.z + spec.height);
    let geo = Raise::up(spec, foot, lie, west).unwrap();
    let h = spec.height;
    let lying = [
        geo.place_at(places[0], h, Size::Standard),
        geo.footer_for(Size::Standard),
        geo.place_at(places[1], h, Size::Standard),
        geo.place_at(places[2], h, Size::Standard),
    ];
    let standing = [
        geo.place_at(places[0], 0, Size::Standard),
        geo.footer_for(Size::Standard),
        geo.place_at(places[1], 0, Size::Standard),
        geo.place_at(places[2], 0, Size::Standard),
    ];
    println!("#9152 stations lying {lying:?}, standing {standing:?}");
    // Round the foot's end first, well clear of the lying part, then in beside it.
    let south = foot.z - 1_500_000;
    r.walk(
        &[
            (0, v3(lying[0].x, 0, south)),
            (3, v3(lying[3].x - 900_000, 0, south)),
            (1, v3(lying[1].x + 900_000, 0, south)),
            (2, v3(lying[2].x + 900_000, 0, lying[2].z)),
        ],
        "the four round the upright's foot",
    );
    r.walk(
        &(0..4).map(|k| (k, lying[k])).collect::<Vec<_>>(),
        "the four at their places beside the upright",
    );
    let bodies: Vec<Id> = (0..4).map(|k| body_of(&r.w, r.w.souls[k])).collect();

    // Two of them: refused, saying how many it takes.
    let two = r.crew(0, &[1]);
    let got = r.hands[0].act("part:raise", two, BTreeMap::from([(1, upright.to_value())]));
    println!("#9152 a crew of two asks: {got:?}");
    assert_eq!(got.reason, "raise.crew-too-small", "{got:?}");
    assert!(got.detail.contains("it takes 4"), "{got:?}");
    for k in [0, 1] {
        let left = r.hands[k].act("activity:leave", two, BTreeMap::new());
        r.ok(&left, "the two let go");
    }

    let crew = r.crew(0, &[1, 2, 3]);
    Four {
        r,
        upright,
        crew,
        bodies,
        lying,
        standing,
        foot,
    }
}

/// Four: raised, then laid down again, by their own commands.
fn four_raise_and_lower(
    r: &mut Row,
    upright: Id,
    crew: Id,
    bodies: &[Id],
    lying: [Vec3; 4],
    standing: [Vec3; 4],
) {
    let mut from = logged(&r.w).len();
    for (verb, word, ends) in [
        ("part:raise", RAISE, standing),
        ("part:lower", "souls:lower", lying),
    ] {
        let mut params = BTreeMap::from([(1, upright.to_value())]);
        if verb == "part:lower" {
            // Each back at its place beside the base (held, the world steps a holder to its stance at the part's
            // edge, 70 mm nearer than a lifter's line), as a crew stands to lower any standing part; then laid toward
            // where it lay.
            r.walk(
                &(0..4).map(|k| (k, standing[k])).collect::<Vec<_>>(),
                "the four at their places beside the standing upright",
            );
            params.insert(3, Value::Array(vec![int(0), int(0), int(M)]));
        }
        let got = r.hands[0].act(verb, crew, params);
        r.ok(&got, verb);
        let released = sim::activity::carry::grips::RELEASED;
        let done = |holds: &Holds| match verb {
            "part:raise" => holds.phase == HELD,
            _ => holds.phase == released,
        };
        let t0 = world_tick(&r.w);
        let (mut far, mut samples) = (0, 0);
        loop {
            pass(&r.w, Duration::from_millis(200));
            let said = holds_said(&r.w, crew, from);
            let Some(last) = said.last() else {
                assert!(
                    world_since(&r.w, t0) < Duration::from_secs(20),
                    "{verb}: nothing said"
                );
                continue;
            };
            if last.phase == word || last.phase == HELD {
                far = far.max(hands_in_reach(&r.w, upright, last, verb));
                samples += 1;
            }
            if done(last) {
                break;
            }
            if world_since(&r.w, t0) > Duration::from_secs(90) {
                r.says();
                panic!(
                    "{verb}: never done: {last:?} at {:?}",
                    where_is(&r.w, upright)
                );
            }
        }
        let mut said = holds_said(&r.w, crew, from);
        if verb == "part:lower" {
            // Let go only once it lies: the last word, and the only one.
            let last = said.pop().unwrap();
            assert_eq!(last.phase, released);
            let y = part_pose(&r.w, upright).rot.rotate(v3(0, M, 0)).unwrap();
            assert!(
                y.y.abs() <= 20_000,
                "let go with it lying, never leaning: {y:?}"
            );
        }
        let turning = said.iter().filter(|s| s.phase == word).count();
        println!(
            "#9152 {verb}: {turning} holds said on the way, {samples} sampled, the farthest hand {} mm from its \
             holder; last {:?}",
            far / 1000,
            said.last()
        );
        assert!(
            turning > 20,
            "{verb}: its hands are said as it turns: {turning}"
        );
        assert!(samples > 10, "{verb}: sampled on its way: {samples}");
        for s in &said {
            assert_eq!(s.load, upright);
            assert_ne!(s.phase, released, "{verb}: let go on the way");
            assert_eq!(
                s.holds.iter().map(|x| x.body).collect::<Vec<_>>(),
                bodies,
                "{verb}: every said hold names all four, the lifter, the footer, then the other lifters: {s:?}"
            );
        }
        for (k, to) in ends.iter().enumerate() {
            let off = apart_mm(body_at(&r.w, bodies[k]), *to);
            assert!(
                off <= 150,
                "{verb}: Soul {} ends {off} mm from its place",
                k + 1
            );
        }
        if verb == "part:raise" {
            // It stands, held by all four; on one end no two hold at one height.
            let held = said.last().unwrap();
            assert_eq!(held.phase, HELD);
            let x = part_pose(&r.w, upright);
            let up = x.rot.rotate(v3(0, M, 0)).unwrap();
            assert!(up.y >= M - M / 100, "it stands: {up:?}");
            hands_in_reach(&r.w, upright, held, "held standing");
            let mut top = 0;
            for hold in &held.holds {
                top += usize::from(hold.hands.map(|p| p.y) == HOLD_HANDS);
            }
            assert_eq!(
                top, 2,
                "one on each end holds at a standing hold's height, the others below: {held:?}"
            );
        }
        from = logged(&r.w).len();
    }
}

/// Two members climb the ladder onto the first sheet. Stop while one
/// of them and the front carrier are sliding the second across the joists.
#[test]
fn i9352_a_restarted_slide_keeps_the_receiver_through_transfer() {
    use sim::activity::carry::{Fixed, borne_at_top, overlap};
    let (mut k, bodies, _) = row_to_joists("slide-return", Instant::now());
    k.walk(
        &[(2, Row::at(3_500, 4_500)), (3, Row::at(3_500, 5_700))],
        "Souls 3 and 4 stand clear",
    );
    let names = ["sheet_1_1", "sheet_1_2"];
    let ops = names
        .iter()
        .enumerate()
        .map(|(n, s)| {
            k.lying(
                n as u64 + 1,
                "mars:plywood_sheet",
                Row::at([0, JOIST_PILE][n], k.plan.z(s)),
                Quat::IDENTITY,
            )
        })
        .collect();
    let got = k.conjure(ops, "two sheets conjured");
    for (n, s) in names.iter().enumerate() {
        k.nodes.insert((*s).to_owned(), got.names[&(n as u64 + 1)]);
    }
    let z = k.plan.z("sheet_1_1");
    k.walk(
        &[(0, Row::at(-1_264, z)), (1, Row::at(1_264, z))],
        "Souls 1 and 2 to the first sheet's ends",
    );
    let c = k.crew(0, &[1]);
    let sheet = k.nodes["sheet_1_1"];
    k.take(0, c, sheet, "the first sheet taken");
    k.put_ok(0, c, "sheet_1_1");
    k.leave(0, c, "the first sheet");
    k.leave(1, c, "the first sheet");
    k.walk(
        &[(0, Row::at(-5_000, -6_000)), (1, Row::at(-5_000, -4_800))],
        "Souls 1 and 2 stand clear",
    );
    let deck = floor_of(&k.w, k.nodes["sheet_1_1"]);
    let out = k.plan.z("frame_1");
    k.walk(
        &[(2, Row::at(0, out - 1_500)), (3, Row::at(0, out - 2_500))],
        "Souls 3 and 4 outside frame 1",
    );

    let target_x = 572_000;
    {
        for (n, x) in [(2, -target_x), (3, target_x)] {
            let to = BTreeMap::from([(1, Value::Array(vec![int(x), int(19_000), int(267_000)]))]);
            k.hands[n].send("eden:walk", deck, to);
            let got = socket_end(&mut k.hands[n].s);
            k.ok(&got, &format!("Soul {} climbs onto the first sheet", n + 1));
        }
    }
    for n in [2, 3] {
        assert_eq!(super::deck::body_on(&k.w, bodies[n]).0, deck);
    }
    let dx = 1264;
    let z = k.plan.z("sheet_1_2");
    k.walk(
        &[
            (0, Row::at(JOIST_PILE - dx, z)),
            (1, Row::at(JOIST_PILE + dx, z)),
        ],
        "Souls 1 and 2 to the second sheet's ends",
    );
    let c = k.crew(0, &[1]);
    let sheet = k.nodes["sheet_1_2"];
    k.take(0, c, sheet, "the second sheet taken");
    assert_ne!(k.put(0, c, "sheet_1_2").kind, 1);
    let (hx, hz) = (2369, k.plan.z("sheet_1_2"));
    k.walk(
        &[(0, Row::at(hx - dx, hz)), (1, Row::at(hx + dx, hz))],
        "the second sheet carried to where it is fed from",
    );
    for n in [2, 3] {
        let role = Value::Text(Name::new("mars:stay").unwrap());
        let got = k.hands[n].act("activity:join", c, BTreeMap::from([(1, role)]));
        k.ok(&got, &format!("Soul {} joins apart from the crew", n + 1));
    }
    let params = BTreeMap::from([
        (1, k.row.to_value()),
        (2, Value::Uint(k.plan.number("sheet_1_2"))),
    ]);
    k.hands[0].send("part:put", c, params);

    let mut cut = false;
    for _ in 0..84 {
        pass(&k.w, Duration::from_millis(100));
        let cur = *super::deck::node_samples(&k.w, c).last().unwrap();
        let x = cur.x - testworld::SITE_X * 1000;
        if cur.y == 1_991_000 && (1_200_000..1_300_000).contains(&x) {
            cut = true;
            break;
        }
    }
    assert!(cut);
    let tick = world_tick(&k.w);
    k.hands.clear();
    k.s.child.kill().unwrap();
    k.s.child.wait().unwrap();
    let first = logged_all(&k.w).len();
    let (mut snapshot, _) = served_copy(&k.w);
    let mut holds = k.holds(c).unwrap();
    let front = bodies[1];
    let receiver = bodies[3];
    assert_eq!(
        holds.holds.iter().map(|h| h.body).collect::<Vec<_>>(),
        [front, receiver]
    );
    let stands = [front, receiver].map(|body| super::deck::body_on(&k.w, body));
    assert_eq!((stands[0].0, stands[1].0), (k.w.ground, deck));
    k.s = super::deck_kinds::member_part::restart_on_time(&k.w, tick);
    k.s.line("listening ", 120);
    std::thread::sleep(Duration::from_secs(10));
    k.s.child.kill().unwrap();
    k.s.child.wait().unwrap();
    let mut one = false;
    let mut phases = Vec::new();
    let mut released = false;
    for part in logged_all(&k.w).into_iter().skip(first) {
        if !part.effects.is_empty() {
            snapshot.apply(&part).unwrap();
        }
        for event in part.effects.iter().flat_map(|e| e.events.iter().flatten()) {
            if event.name.as_str() == GRIPS && event.fields.get(&1) == Some(&c.to_value()) {
                holds = Holds::read(&Value::Map(event.fields.clone())).unwrap();
                phases.push(holds.phase.clone());
            }
        }
        if let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) {
            for (body, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                if let Some(i) = [front, receiver].iter().position(|id| *id == body) {
                    assert_eq!((pose.frame.node, pose.position), stands[i]);
                    assert!(
                        matches!(pose.support, Support::Surface { .. })
                            && pose.frame.slot.is_none()
                    );
                }
            }
        }
        let tree = snapshot.tree();
        let ground = tree.handle(k.w.ground).unwrap();
        let load = tree.handle(sheet).unwrap();
        let pose = sim::ground::scene::xform_to(tree, load, ground)
            .or_else(|_| held_unstuck::carried_pose(tree, sheet, k.w.ground))
            .unwrap();
        assert_eq!(pose.pos.y, 1_991_000);
        // The actual sheet footprint, including the transfer at the end of the prepared wait.
        let q = [(-1, -1), (1, -1), (1, 1), (-1, 1)].map(|(i, j)| {
            let p = pose.point(Vec3::new(i * 914_500, 0, j * 609_500)).unwrap();
            [p.x, p.z]
        });
        let fixed = Fixed::of(tree, k.w.ground).unwrap();
        assert!(
            fixed
                .quads
                .iter()
                .zip(&fixed.heights)
                .any(|(quad, height)| height[1] == pose.pos.y && overlap(&q, quad))
        );
        released = holds.phase == sim::activity::carry::grips::RELEASED;
        assert!(holds.holds.iter().any(|h| h.body == receiver));
        for h in &holds.holds {
            let i = [front, receiver]
                .iter()
                .position(|id| *id == h.body)
                .unwrap();
            let (node, local) = stands[i];
            let feet = sim::ground::scene::xform_to(tree, tree.handle(node).unwrap(), ground)
                .unwrap()
                .point(local)
                .unwrap();
            let grip = worldd::assembly::Carrier {
                body: h.body,
                feet,
                grip: h.middle(),
                hands: None,
                reach: sim::slots::standing_reach(sim::slots::STANDARD_BUILD),
            };
            worldd::assembly::out_of_reach(&[grip], (pose.pos, pose.rot)).unwrap();
        }
        for body in [front, receiver] {
            assert!(
                tree.links_at(body)
                    .iter()
                    .any(|link| link.other == c && tree.ty(link).as_str() == "souls:member")
            );
            assert_eq!(
                sim::slots::hands::on_load(tree, body).map(|h| h.load),
                (!released && holds.holds.iter().any(|h| h.body == body)).then_some(sheet)
            );
        }
        if released {
            assert_eq!(tree.node(load).unwrap().parent(), Some(k.w.ground));
            assert!(borne_at_top(&fixed, pose.pos.y, q));
            break;
        }
        assert_eq!(holds.until, None);
        if holds.holds.len() == 1 {
            one = true;
        }
        if one {
            assert_eq!(holds.holds.len(), 1);
        }
    }
    assert!(one && released);
    assert_eq!(phases, ["souls:supported-return", "souls:released"]);
}

#[test]
fn i9131_a_sheet_is_handed_up_to_two_who_stand_on_the_deck() {
    let t0 = Instant::now();
    let count = 6;
    let mut k = Row::serve("corner-receivers", count);
    k.walk(
        &(0..6)
            .map(|s| (s, Row::at(-5_000, -6_000 + 1_200 * s as i64)))
            .collect::<Vec<_>>(),
        "the six to the site",
    );
    let bodies: Vec<Id> = (0..count as usize)
        .map(|s| body_of(&k.w, k.w.souls[s]))
        .collect();
    let (middle, _) = k.raise("frame_2", -1, (0, 1));
    let (first, _) = k.raise("frame_1", -1, (2, 3));
    k.beams(1);
    k.until_braced(&["frame_1", "frame_2"]);
    for (n, c) in [(0, middle), (1, middle), (2, first), (3, first)] {
        k.leave(n, c, "a frame's crew");
    }
    k.walk(
        &[
            (0, Row::at(-5_000, -6_000)),
            (1, Row::at(-5_000, -4_800)),
            (4, Row::at(3_600, -1_000)),
            (5, Row::at(3_600, -2_200)),
        ],
        "Souls 1 and 2 stand clear west, 5 and 6 east",
    );
    let (last, _) = k.raise("frame_3", 1, (3, 2));
    k.beams(2);
    k.until_braced(&["frame_1", "frame_2", "frame_3"]);
    k.leave(2, last, "frame_3's crew");
    k.leave(3, last, "frame_3's crew");
    k.walk(
        &[
            (0, Row::at(-5_000, -6_000)),
            (1, Row::at(-5_000, -4_800)),
            (4, Row::at(-6_200, -6_000)),
            (5, Row::at(-6_200, -4_800)),
        ],
        "the others stand off west",
    );
    k.joists(1);
    k.walk(
        &[(2, Row::at(3_500, 4_500)), (3, Row::at(3_500, 5_700))],
        "Souls 3 and 4 stand clear",
    );
    println!("the row to bay 1's 2x4s in {} s", t0.elapsed().as_secs());

    // The first sheet lying under its place, the second on the 2x4s' pile; the first put in by Souls 1 and 2 as the build does.
    let names = ["sheet_1_1", "sheet_1_2"];
    let ops = names
        .iter()
        .enumerate()
        .map(|(n, s)| {
            k.lying(
                n as u64 + 1,
                "mars:plywood_sheet",
                Row::at([0, JOIST_PILE][n], k.plan.z(s)),
                Quat::IDENTITY,
            )
        })
        .collect();
    let got = k.conjure(ops, "two sheets conjured");
    for (n, s) in names.iter().enumerate() {
        k.nodes.insert((*s).to_owned(), got.names[&(n as u64 + 1)]);
    }
    let z = k.plan.z("sheet_1_1");
    k.walk(
        &[(0, Row::at(-1_264, z)), (1, Row::at(1_264, z))],
        "Souls 1 and 2 to the first sheet's ends",
    );
    let c = k.crew(0, &[1]);
    let sheet = k.nodes["sheet_1_1"];
    k.take(0, c, sheet, "the first sheet taken");
    k.put_ok(0, c, "sheet_1_1");
    k.leave(0, c, "the first sheet");
    k.leave(1, c, "the first sheet");
    k.walk(
        &[(0, Row::at(-5_000, -6_000)), (1, Row::at(-5_000, -4_800))],
        "Souls 1 and 2 stand clear",
    );
    // Souls 3 and 4 climb frame 1's outer ladder onto the first sheet, one after the other, and stand on its half
    // toward the second's place. The flight is not in: landing on this sheet, its passage would leave none of it to
    // stand on (it goes in when the deck is whole).
    let deck = floor_of(&k.w, k.nodes["sheet_1_1"]);
    let out = k.plan.z("frame_1");
    k.walk(
        &[(2, Row::at(0, out - 1_500)), (3, Row::at(0, out - 2_500))],
        "Souls 3 and 4 outside frame 1",
    );

    let target_x = 572_000;
    {
        for (n, x) in [(2, -target_x), (3, target_x)] {
            let to = BTreeMap::from([(1, Value::Array(vec![int(x), int(19_000), int(267_000)]))]);
            k.hands[n].send("eden:walk", deck, to);
            let got = socket_end(&mut k.hands[n].s);
            k.ok(&got, &format!("Soul {} climbs onto the first sheet", n + 1));
        }
    }
    // Both stand on the one sheet at once, the second to climb not shut out by the first.
    let stood: Vec<(Id, Vec3)> = [2, 3]
        .iter()
        .map(|n| super::deck::body_on(&k.w, bodies[*n]))
        .collect();
    println!(
        "the two above stand at {:?} and {:?}",
        stood[0].1, stood[1].1
    );
    {
        assert!(stood.iter().all(|s| s.0 == deck), "both on the first sheet");
        assert!(
            (stood[0].1.x - stood[1].1.x).abs() >= 600_000,
            "apart along the sheet: {stood:?}"
        );
    }
    for (i, id) in bodies.iter().enumerate() {
        println!("T9262 body {} {}", i + 1, show(*id));
    }
    // Souls 1 and 2 take the second sheet at its pile; the put from there says where it is fed from.
    let dx = 1264;
    let z = k.plan.z("sheet_1_2");
    k.walk(
        &[
            (0, Row::at(JOIST_PILE - dx, z)),
            (1, Row::at(JOIST_PILE + dx, z)),
        ],
        "Souls 1 and 2 to the second sheet's ends",
    );
    let c = k.crew(0, &[1]);
    let sheet = k.nodes["sheet_1_2"];
    k.take(0, c, sheet, "the second sheet taken");
    println!(
        "T9262 take p={:?} a={:?} b={:?}",
        part_pose(&k.w, sheet).rot,
        body_at(&k.w, bodies[0]),
        body_at(&k.w, bodies[1])
    );
    let far = k.put(0, c, "sheet_1_2");
    println!("from its pile: {} {} {}", far.kind, far.reason, far.detail);

    let (hx, hz) = (2369, k.plan.z("sheet_1_2"));
    k.walk(
        &[(0, Row::at(hx - dx, hz)), (1, Row::at(hx + dx, hz))],
        "the second sheet carried to where it is fed from",
    );
    let pair = false;
    println!(
        "T9302 at={:?} asked x={hx} z={hz} first={:?} second={:?}",
        super::deck::node_samples(&k.w, c).last(),
        body_at(&k.w, bodies[0]),
        body_at(&k.w, bodies[1])
    );
    if !pair {
        for n in [2, 3] {
            let role = Value::Text(Name::new("mars:stay").unwrap());
            let got = k.hands[n].act("activity:join", c, BTreeMap::from([(1, role)]));
            k.ok(&got, &format!("Soul {} joins apart from the crew", n + 1));
        }
    }
    let from = parts(&k.w).len();
    let (mut snapshot, _) = served_copy(&k.w);
    let mut last = k.holds(c).unwrap();
    let mut feet: Vec<_> = bodies
        .iter()
        .map(|b| super::deck::body_on(&k.w, *b))
        .collect();
    if let Ok(which) = std::env::var("CUT") {
        let params = BTreeMap::from([
            (1, k.row.to_value()),
            (2, Value::Uint(k.plan.number("sheet_1_2"))),
        ]);
        k.hands[0].send("part:put", c, params);
        let before = world_tick(&k.w);
        for _ in 0..84 {
            pass(&k.w, Duration::from_millis(100));
            let cur = *super::deck::node_samples(&k.w, c).last().unwrap();
            let x = cur.x - testworld::SITE_X * 1000;
            if if which == "rise" {
                cur.y > 1_500_000 && cur.y < 1_991_000
            } else {
                cur.y >= 1_990_000 && x > 600_000 && x < 1_300_000
            } {
                break;
            }
        }
        let cut = world_tick(&k.w) - before;
        let actor = if which == "front" { 1 } else { 3 };
        let seq = k.hands[actor].sequence;
        println!("CUT {which} {cut} {:?}", k.holds(c));
        k.hands.clear();
        k.s.child.kill().unwrap();
        k.s.child.wait().unwrap();
        let old = super::deck::node_samples(&k.w, c);
        let point = *old.last().unwrap();
        println!("CUT stop {point:?}");
        assert_eq!(where_is(&k.w, sheet).0, Some(c));
        let start = logged_all(&k.w).len();
        let (mut snapshot, _) = served_copy(&k.w);
        let mut last = k.holds(c).unwrap();
        let mut feet: Vec<_> = bodies
            .iter()
            .map(|b| super::deck::body_on(&k.w, *b))
            .collect();
        let tick = world_tick(&k.w);
        let mut supported = BTreeMap::new();
        for part in logged_all(&k.w) {
            if let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) {
                for (body, p, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    supported.insert(
                        body,
                        matches!(p.support, replica::pose::Support::Surface { .. })
                            && p.frame.slot.is_none(),
                    );
                }
            }
        }
        {
            let tree = snapshot.tree();
            let ground = tree.handle(k.w.ground).unwrap();
            for (i, (node, local)) in feet.iter().copied().enumerate() {
                let stand = sim::ground::scene::xform_to(tree, tree.handle(node).unwrap(), ground)
                    .unwrap()
                    .point(local)
                    .unwrap();
                let member = tree
                    .links_at(bodies[i])
                    .iter()
                    .any(|link| link.other == c && tree.ty(link).as_str() == "souls:member");
                let bound = sim::slots::hands::on_load(tree, bodies[i]).is_some();
                println!(
                    "ELIGIBLE {tick} {i} {stand:?} member={member} bound={bound} grounded={:?}",
                    supported.get(&bodies[i])
                );
            }
        }
        println!("STOP {tick} {point:?}");
        k.s = super::deck_kinds::member_part::restart_on_time(&k.w, tick);
        k.s.line("listening ", 120);
        let mut departed = Hand::new(&k.w.dir.with_file_name("r"), &k.w, k.w.souls[actor]);
        departed.sequence = seq;
        departed.clock = None;
        let expect = if which == "prepared" {
            "RETURN-POSE prepared n=1"
        } else {
            "RETURN-POSE moving n=1"
        };
        k.s.line(expect, 120);
        let ask = k.holds(c).unwrap();
        println!(
            "LEAVING {which} actor={actor} phase={} holders={} at={} log={}",
            ask.phase,
            ask.holds.len(),
            ask.since,
            logged_all(&k.w).len()
        );
        let reply = departed.act("activity:leave", c, BTreeMap::new());
        let got = k.holds(c).unwrap();
        println!(
            "ANSWER {which} {} {} {:?} phase={} holders={} at={} log={}",
            reply.kind,
            reply.reason,
            reply.entries,
            got.phase,
            got.holds.len(),
            got.since,
            logged_all(&k.w).len()
        );
        std::thread::sleep(Duration::from_secs(6));
        let (snap, _) = served_copy(&k.w);
        let t = snap.tree();
        let after = k.holds(c).unwrap();
        println!(
            "AFTER {which} phase={} grips={} landing={} members={:?} hands={:?}",
            after.phase,
            after.holds.len(),
            where_is(&k.w, sheet).0 == Some(k.w.ground),
            bodies
                .iter()
                .map(|&b| t
                    .links_at(b)
                    .iter()
                    .any(|l| l.other == c && t.ty(l).as_str() == "souls:member"))
                .collect::<Vec<_>>(),
            bodies
                .iter()
                .map(|&b| sim::slots::hands::on_load(t, b).is_some())
                .collect::<Vec<_>>()
        );
        assert_eq!(reply.kind, 1);
        k.s.child.kill().unwrap();
        k.s.child.wait().unwrap();
        let events = logged_all(&k.w);
        for h in events
            .iter()
            .flat_map(|p| p.effects.iter())
            .flat_map(|e| e.events.iter().flatten())
            .filter(|ev| ev.name.as_str() == GRIPS && ev.fields.get(&1) == Some(&c.to_value()))
            .filter_map(|ev| Holds::read(&Value::Map(ev.fields.clone())))
        {
            println!(
                "RETURN {} {} {:?}",
                h.since,
                h.phase,
                h.holds.iter().map(|x| &x.grip).collect::<Vec<_>>()
            );
        }
        let landed = where_is(&k.w, sheet);
        println!("CUT landed {landed:?} ground={:?}", k.w.ground);
        let v = super::deck::node_samples(&k.w, c);
        for q in &v[old.len()..] {
            println!("CUT comeback {q:?}");
        }
        println!("CUT first change {:?}", v.get(old.len()));
        assert_eq!(landed.0, Some(k.w.ground));
        let mut ticks = 0;
        let mut low = usize::MAX;
        let mut far = [0i128; 4];
        let mut heights = [(i64::MAX, i64::MIN); 4];
        let mut misses = 0;
        let mut previous = None;
        for part in logged_all(&k.w).into_iter().skip(start) {
            if !part.effects.is_empty() {
                snapshot.apply(&part).unwrap();
                println!(
                    "ENVELOPE {:?} from={} to={}",
                    part.rest.get(&answers::TICK),
                    part.effects.first().unwrap().envelope.at,
                    part.effects.last().unwrap().envelope.at
                );
            }
            for e in part.effects.iter().flat_map(|e| e.events.iter().flatten()) {
                if e.name.as_str() == GRIPS && e.fields.get(&1) == Some(&c.to_value()) {
                    last = Holds::read(&Value::Map(e.fields.clone())).unwrap();
                }
            }
            if let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) {
                for (body, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                    if let Some(i) = bodies.iter().position(|b| *b == body) {
                        feet[i] = (pose.frame.node, pose.position);
                        supported.insert(
                            body,
                            matches!(pose.support, replica::pose::Support::Surface { .. })
                                && pose.frame.slot.is_none(),
                        );
                    }
                }
            }
            let Some(Value::Uint(tick)) = part.rest.get(&answers::TICK) else {
                continue;
            };
            if last.phase == sim::activity::carry::grips::RELEASED {
                let t = snapshot.tree();
                let load = t.node(t.handle(sheet).unwrap()).unwrap();
                let hands = bodies
                    .iter()
                    .filter(|b| sim::slots::hands::on_load(t, **b).is_some())
                    .count();
                println!(
                    "REST {tick} hands={hands} resting={} {:?}",
                    load.parent() == Some(k.w.ground),
                    load.place().map(|p| p.position)
                );
                assert_eq!(hands, 0);
                assert_eq!(load.parent(), Some(k.w.ground));
            }
            if let Some(t) = previous {
                if *tick != t + 1 {
                    println!("GAP {t} {tick}");
                }
            }
            previous = Some(*tick);
            let tree = snapshot.tree();
            let ground = tree.handle(k.w.ground).unwrap();
            let pose = sim::ground::scene::xform_to(tree, tree.handle(sheet).unwrap(), ground)
                .or_else(|_| held_unstuck::carried_pose(tree, sheet, k.w.ground))
                .unwrap();
            let transfer = last.phase == sim::activity::carry::grips::RELEASED;
            if which != "rise" {
                assert_eq!(pose.pos.y, 1991000);
                assert!(last.holds.iter().any(|h| h.body == bodies[3]));
                let fixed = sim::activity::carry::Fixed::of(tree, k.w.ground).unwrap();
                let q = [(-1, -1), (1, -1), (1, 1), (-1, 1)].map(|(i, j)| {
                    let p = pose.point(Vec3::new(i * 914500, 0, j * 609500)).unwrap();
                    [p.x, p.z]
                });
                assert!(
                    fixed
                        .quads
                        .iter()
                        .zip(&fixed.heights)
                        .any(|(quad, height)| height[1] == pose.pos.y
                            && sim::activity::carry::overlap(&q, quad))
                );
                if transfer {
                    assert!(sim::activity::carry::borne_at_top(&fixed, pose.pos.y, q));
                } else {
                    assert!(last.until.is_none());
                }
            }
            low = low.min(last.holds.len());
            ticks += 1;
            for h in &last.holds {
                let i = bodies.iter().position(|b| *b == h.body).unwrap();
                let (node, local) = feet[i];
                let stand = sim::ground::scene::xform_to(tree, tree.handle(node).unwrap(), ground)
                    .unwrap()
                    .point(local)
                    .unwrap();
                let grip = pose.point(h.middle()).unwrap();
                let d = (i128::from(grip.x - stand.x).pow(2) + i128::from(grip.z - stand.z).pow(2))
                    .isqrt();
                let member = tree
                    .links_at(h.body)
                    .iter()
                    .any(|link| link.other == c && tree.ty(link).as_str() == "souls:member");
                let bound = sim::slots::hands::on_load(tree, h.body).is_some();
                println!(
                    "HELD {tick} who={i} member={member} bound={bound} grounded={:?} floor={} deck={}",
                    supported.get(&h.body),
                    node == k.w.ground,
                    node == deck
                );
                println!(
                    "OBS {tick} {i} {} {d} centre={:?} feet={stand:?} grip={grip:?}",
                    h.grip, pose.pos
                );
                if transfer {
                    println!(
                        "TRANSFER {tick} {i} {} {d} up={} {grip:?}",
                        last.since,
                        grip.y - stand.y
                    );
                } else {
                    assert!(member && bound && supported.get(&h.body) == Some(&true));
                }
                far[i] = far[i].max(d);
                heights[i].0 = heights[i].0.min(grip.y - stand.y);
                heights[i].1 = heights[i].1.max(grip.y - stand.y);
                let carrier = worldd::assembly::Carrier {
                    body: h.body,
                    feet: stand,
                    reach: sim::slots::standing_reach(sim::slots::STANDARD_BUILD),
                    grip: h.middle(),
                    hands: None,
                };
                if let Err(why) = worldd::assembly::out_of_reach(&[carrier], (pose.pos, pose.rot)) {
                    if misses < 3 {
                        println!("T9302 miss {tick} {i} {stand:?} {grip:?} {why:?}");
                    }
                    misses += 1;
                }
            }
            if transfer {
                break;
            }
        }
        println!(
            "T9302 pair={pair} ticks={ticks} low={low} far={far:?} heights={heights:?} misses={misses}"
        );
        assert_eq!(last.phase, sim::activity::carry::grips::RELEASED);
        assert!(ticks > 0);
        assert_eq!(low, if which == "rise" { 2 } else { 1 });
        assert_eq!(misses, 0);
        return;
    }
    let start = logged_all(&k.w).len();
    let with = k.put(0, c, "sheet_1_2");
    println!(
        "put pair={pair}: {} {} {}",
        with.kind, with.reason, with.detail
    );

    assert_eq!(with.kind, 1, "admitted with two above");
    // Who held it, word by word, from the put on.
    let said: Vec<Holds> = parts(&k.w)[from..]
        .iter()
        .flat_map(|p| p.effects.iter())
        .flat_map(|e| e.events.iter().flatten())
        .filter(|ev| ev.name.as_str() == GRIPS && ev.fields.get(&1) == Some(&c.to_value()))
        .filter_map(|ev| Holds::read(&Value::Map(ev.fields.clone())))
        .collect();
    let who = |h: &Holds| {
        h.holds
            .iter()
            .map(|x| {
                (
                    bodies.iter().position(|b| *b == x.body).unwrap() + 1,
                    x.grip.clone(),
                )
            })
            .collect::<Vec<_>>()
    };
    for h in &said {
        println!("  {} since {}: {:?}", h.phase, h.since, who(h));
    }
    let mut ticks = 0;
    let mut low = usize::MAX;
    let mut far = [0i128; 4];
    let mut heights = [(i64::MAX, i64::MIN); 4];
    let mut misses = 0;
    let mut previous = None;
    for part in logged_all(&k.w).into_iter().skip(start) {
        if !part.effects.is_empty() {
            snapshot.apply(&part).unwrap();
        }
        for e in part.effects.iter().flat_map(|e| e.events.iter().flatten()) {
            if e.name.as_str() == GRIPS && e.fields.get(&1) == Some(&c.to_value()) {
                last = Holds::read(&Value::Map(e.fields.clone())).unwrap();
            }
        }
        if let Some(Value::Array(rows)) = part.rest.get(&answers::BODIES) {
            for (body, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                if let Some(i) = bodies.iter().position(|b| *b == body) {
                    feet[i] = (pose.frame.node, pose.position);
                }
            }
        }
        let Some(Value::Uint(tick)) = part.rest.get(&answers::TICK) else {
            continue;
        };
        if last.phase == sim::activity::carry::grips::RELEASED {
            break;
        }
        if let Some(t) = previous {
            assert_eq!(*tick, t + 1);
        }
        previous = Some(*tick);
        let tree = snapshot.tree();
        let ground = tree.handle(k.w.ground).unwrap();
        let pose = sim::ground::scene::xform_to(tree, tree.handle(sheet).unwrap(), ground)
            .or_else(|_| held_unstuck::carried_pose(tree, sheet, k.w.ground))
            .unwrap();
        low = low.min(last.holds.len());
        ticks += 1;
        for h in &last.holds {
            let i = bodies.iter().position(|b| *b == h.body).unwrap();
            let (node, local) = feet[i];
            let stand = sim::ground::scene::xform_to(tree, tree.handle(node).unwrap(), ground)
                .unwrap()
                .point(local)
                .unwrap();
            let grip = pose.point(h.middle()).unwrap();
            let d =
                (i128::from(grip.x - stand.x).pow(2) + i128::from(grip.z - stand.z).pow(2)).isqrt();
            far[i] = far[i].max(d);
            heights[i].0 = heights[i].0.min(grip.y - stand.y);
            heights[i].1 = heights[i].1.max(grip.y - stand.y);
            let carrier = worldd::assembly::Carrier {
                body: h.body,
                feet: stand,
                reach: sim::slots::standing_reach(sim::slots::STANDARD_BUILD),
                grip: h.middle(),
                hands: None,
            };
            if let Err(why) = worldd::assembly::out_of_reach(&[carrier], (pose.pos, pose.rot)) {
                if misses < 3 {
                    println!("T9302 miss {tick} {i} {stand:?} {grip:?} {why:?}");
                }
                misses += 1;
            }
        }
    }
    println!(
        "T9302 pair={pair} ticks={ticks} low={low} far={far:?} heights={heights:?} misses={misses}"
    );
    assert!(ticks > 0 && low > 0);
    assert_eq!(misses, 0);
    assert_eq!(last.phase, sim::activity::carry::grips::RELEASED);
    if !pair {
        for n in [2, 3] {
            assert!(
                said.iter()
                    .any(|h| h.holds.iter().any(|x| x.body == bodies[n])),
                "Soul {} above holds it at some word",
                n + 1
            );
        }
    } else {
        assert!(
            said.iter()
                .all(|h| h.holds.iter().all(|x| bodies[..2].contains(&x.body)))
        );
    }
    assert_eq!(joints_at(&k.w, sheet), 3, "seated on its three 2x4s");
    println!("handed up in {} s", t0.elapsed().as_secs());
    for n in [3, 2] {
        k.leave(n, c, "after receiving");
        k.walk(
            &[(n, Row::at((n as i64 * 2 - 5) * 1300, out - 3000))],
            "walk down",
        );
        let where_now = super::deck::body_on(&k.w, bodies[n]);
        println!("LEFT {n} {where_now:?}");
        assert_eq!(where_now.0, k.w.ground);
    }
}
