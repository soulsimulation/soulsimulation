//! A deck on a timber frame by intents (racks T3): support to any depth in a served world. The frame is the timber
//! shade's bents and rails; the joists, the sheet and their site are test kinds
//! (`v2/crates/sim/src/structure/fixtures/`): a joist names the rail in its joining link, the sheet names the joist.
use super::step_out::rest;
use super::*;
use replica::world_model::show;

/// The test deck kinds' folder.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../sim/src/structure/fixtures")
}

/// N2's test world with a deck's parts at its build site: the site marked at the site's centre, its two bents
/// standing loose on their slots' places, its two rails lying 0.5 m outside theirs, and each joist and the sheet lying
/// on the ground under its own slot, so each crew takes a part and puts it from where it stands, no load carried.
/// The sheet holds a floor of its own, its top (racks T9: a thing's `floors`, as a building's or a boat's). A stair
/// flight stands 0.5 m beside its slot: 5 m of run from its foot up to the sheet's edge at the sheet's height, its
/// landing too small to stand on, as a roof stair's is.
/// The folder of entries: the construction kinds (the carry), the carpentry kinds, the test deck kinds and the body.
/// Returns the facts and the site's slot numbers, by name.
pub(super) fn deck_world(d: &Path) -> (String, BTreeMap<String, u64>) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    for dir in [
        root.join("construction"),
        root.join("carpentry"),
        fixtures(),
    ] {
        for f in std::fs::read_dir(dir).unwrap() {
            let p = f.unwrap().path();
            if p.extension().is_some_and(|x| x == "json") {
                std::fs::copy(&p, entries.join(p.file_name().unwrap())).unwrap();
            }
        }
    }
    std::fs::copy(
        root.join("body/humanoid.json"),
        entries.join("humanoid.json"),
    )
    .unwrap();
    // The site's slots as its entry numbers them.
    let text = std::fs::read_to_string(fixtures().join("test_deck_site.json")).unwrap();
    let kind = replica::kinds::entry::entry_to_kind(&text).unwrap();
    let mut kinds = replica::kinds::Kinds::default();
    kinds.load(&[("test_deck_site", kind.as_str())]);
    let def = kinds
        .admits()
        .into_keys()
        .find_map(|k| {
            kinds
                .get(&k)
                .filter(|d| d.name.as_str().starts_with("mars:test_deck_site@"))
        })
        .expect("the site's kind");
    let slots: Vec<(u64, String, [i64; 3])> = def
        .slots
        .iter()
        .map(|(n, s)| {
            (
                *n,
                s.name.as_ref().unwrap().as_str().to_owned(),
                s.at_mm.unwrap_or([0, 0, 0]),
            )
        })
        .collect();
    let numbers = slots.iter().map(|s| (s.1.clone(), s.0)).collect();
    let mut f = json::parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    let num = |v: i64| json::Value::Int(i128::from(v));
    let ints = |v: &[i64]| json::Value::Arr(v.iter().map(|&x| num(x)).collect());
    let refs = [
        ("testworld-deck-site@1", "mars:test_deck_site"),
        ("testworld-timber-bent@1", "mars:timber_bent"),
        ("testworld-timber-rail@1", "mars:timber_rail"),
        ("testworld-test-joist@1", "mars:test_joist"),
        ("testworld-test-sheet@1", "mars:test_sheet"),
        ("testworld-test-flight@1", "mars:test_flight"),
    ];
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let things = [
        ("deck-site", 0, [x, 0, z, 0]),
        ("timber-bent-1", 1, [x, 0, z - 1_500, 0]),
        ("timber-bent-2", 1, [x, 0, z + 1_500, 0]),
        ("timber-rail-1", 2, [x - 1_350, 0, z, 0]),
        ("timber-rail-2", 2, [x + 1_350, 0, z, 0]),
        ("joist-back", 3, [x, 0, z - 900, 0]),
        ("joist-front", 3, [x, 0, z + 900, 0]),
        ("sheet", 4, [x, 0, z, 0]),
        ("flight", 5, [x + 3_500, 0, z + 500, 0]),
    ];
    let quad = |x0: i64, x1: i64, z0: i64, z1: i64| {
        json::Value::Arr(vec![
            ints(&[x0, z0]),
            ints(&[x1, z0]),
            ints(&[x1, z1]),
            ints(&[x0, z1]),
        ])
    };
    let floor = |y: i64, polygon: json::Value| {
        json::Value::Arr(vec![json::Value::Obj(vec![
            ("level".into(), num(1)),
            ("y".into(), num(y)),
            ("polygon".into(), polygon),
        ])])
    };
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
                for (id, r, pose) in things {
                    let mut t = vec![
                        ("id".into(), json::Value::s(id)),
                        ("def".into(), json::Value::s(refs[r].0)),
                        ("ref".into(), json::Value::s(refs[r].0)),
                        ("parent".into(), json::Value::Null),
                        ("pose".into(), ints(&pose)),
                        ("scale_ppm".into(), num(1_000_000)),
                        ("name".into(), json::Value::s(id)),
                    ];
                    if r == 4 {
                        // The sheet's top, 18 mm up, in its own frame.
                        t.push(("floors".into(), floor(18, quad(-1_000, 1_000, -950, 950))));
                    }
                    if r == 5 {
                        // The flight: its landing beyond its top, and its stair from the ground up to it.
                        t.push((
                            "floors".into(),
                            floor(DECK_TOP, quad(-3_000, -2_500, -550, 550)),
                        ));
                        let stair = json::Value::Obj(vec![
                            ("id".into(), json::Value::s("deck-flight")),
                            ("kind".into(), json::Value::s("stairs")),
                            ("from".into(), num(0)),
                            ("to".into(), num(1)),
                            (
                                "path".into(),
                                json::Value::Arr(vec![ints(&[2_500, 0]), ints(&[-2_500, 0])]),
                            ),
                            ("width".into(), num(1_100)),
                            ("y0".into(), num(0)),
                            ("y1".into(), num(DECK_TOP)),
                        ]);
                        t.push(("stairs".into(), json::Value::Arr(vec![stair])));
                    }
                    if r == 0 {
                        let rows = slots
                            .iter()
                            .map(|(n, _, at)| {
                                json::Value::Obj(vec![
                                    ("n".into(), num(*n as i64)),
                                    ("at".into(), ints(at)),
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
    (f.to_json(), numbers)
}

/// The seated sheet's top above the ground, mm: its slot's height and its own 18 mm.
const DECK_TOP: i64 = 2_056;

/// The deck's world served, its Souls each on its own connection, and what its steps name.
pub(super) struct Deck {
    pub w: Seeded,
    /// Held for the world to keep running.
    pub _s: Served,
    pub hands: Vec<Hand>,
    pub slots: BTreeMap<String, u64>,
    pub site: Id,
    pub bents: [Id; 2],
    pub rails: [Id; 2],
    pub joists: [Id; 2],
    pub sheet: Id,
}

impl Deck {
    /// A place `dx`, `dz` mm from the site's centre, on the ground.
    pub fn at(dx: i64, dz: i64) -> Vec3 {
        v3(
            (testworld::SITE_X + dx) * 1000,
            0,
            (testworld::YARD_Z + dz) * 1000,
        )
    }

    pub fn serve(tag: &str, souls: u64) -> Deck {
        let d = scratch(tag);
        let (facts, slots) = deck_world(&d);
        let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
        let w = seed_entries(
            &d,
            &facts,
            souls,
            ((x - 4_000) / 1000, (z - 5_000) / 1000),
            Some(&d.join("entries")),
        );
        let socket = d.join("s");
        let s = serve_with(&w, &socket, None);
        s.line("listening ", 120);
        let im = import_eden::load(&facts).unwrap();
        let hands = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
        Deck {
            site: im.nodes["deck-site"],
            bents: [im.nodes["timber-bent-1"], im.nodes["timber-bent-2"]],
            rails: [im.nodes["timber-rail-1"], im.nodes["timber-rail-2"]],
            joists: [im.nodes["joist-back"], im.nodes["joist-front"]],
            sheet: im.nodes["sheet"],
            w,
            _s: s,
            hands,
            slots,
        }
    }

    /// `got` is a receipt; else what the world said on its own output about it (why a carry stopped), and a panic.
    pub fn ok(&self, got: Got, what: &str) {
        println!("{what}: {got:?}");
        if got.kind != 1 {
            for l in self
                ._s
                .lines
                .try_iter()
                .filter(|l| l.starts_with("worldd:"))
            {
                println!("  {l}");
            }
            panic!("{what}: {got:?}");
        }
    }

    pub fn walk(&mut self, to: &[(usize, Vec3)], what: &str) {
        walk_all(&mut self.hands, self.w.ground, to, what);
    }

    pub fn crew(&mut self, a: usize, others: &[usize]) -> Id {
        crew_of_all(&self.w, &mut self.hands, a, others)
    }

    pub fn leave(&mut self, k: usize, c: Id) -> Got {
        self.hands[k].act("activity:leave", c, BTreeMap::new())
    }

    pub fn take(&mut self, k: usize, c: Id, p: Id) -> Got {
        self.hands[k].act("part:take", c, BTreeMap::from([(1, p.to_value())]))
    }

    pub fn unseat(&mut self, k: usize, c: Id, p: Id) -> Got {
        self.hands[k].act("part:unseat", c, BTreeMap::from([(1, p.to_value())]))
    }

    /// `part:put` into the site's `slot`, naming the parts it joins when `joins` is given.
    pub fn put(&mut self, k: usize, c: Id, slot: &str, joins: Option<&[Id]>) -> Got {
        let mut p = BTreeMap::from([
            (1, self.site.to_value()),
            (2, Value::Uint(self.slots[slot])),
        ]);
        if let Some(j) = joins {
            p.insert(4, Value::Array(j.iter().map(|i| i.to_value()).collect()));
        }
        self.hands[k].act("part:put", c, p)
    }

    /// The frame as the shade's test builds it: each bent taken where it stands and put in its slot with one holding
    /// it, each rail put across both bents, then the holders let go. Souls 1 to 4.
    pub fn frame(&mut self) {
        let [ba, bb] = self.bents;
        let rails = self.rails;
        self.walk(
            &[(0, Deck::at(1_250, -1_500)), (1, Deck::at(-1_250, -1_500))],
            "Souls 1 and 2 beside bent 1's edges",
        );
        let hold_a = self.crew(0, &[1]);
        let got = self.take(0, hold_a, ba);
        self.ok(got, "bent 1 taken");
        let got = self.put(0, hold_a, "bent_a", None);
        self.ok(got, "bent 1 in bent_a");
        let got = self.leave(0, hold_a);
        self.ok(got, "Soul 1 lets go of bent 1");
        self.walk(
            &[(0, Deck::at(1_250, 1_500)), (2, Deck::at(-1_250, 1_500))],
            "Souls 1 and 3 beside bent 2's edges",
        );
        let hold_b = self.crew(0, &[2]);
        let got = self.take(0, hold_b, bb);
        self.ok(got, "bent 2 taken");
        let got = self.put(0, hold_b, "bent_b", None);
        self.ok(got, "bent 2 in bent_b");
        let got = self.leave(0, hold_b);
        self.ok(got, "Soul 1 lets go of bent 2");
        let mut rail = None;
        for (k, (dx, slot)) in [(-1_350, "rail_l"), (1_350, "rail_r")]
            .into_iter()
            .enumerate()
        {
            self.walk(
                &[(0, Deck::at(dx, -1_750)), (3, Deck::at(dx, 1_750))],
                "Souls 1 and 4 to a rail's ends",
            );
            let c = match rail {
                Some(c) => c,
                None => self.crew(0, &[3]),
            };
            rail = Some(c);
            let got = self.take(0, c, rails[k]);
            self.ok(got, "a rail taken");
            let got = self.put(0, c, slot, None);
            self.ok(got, slot);
            assert_eq!(joints_at(&self.w, rails[k]), 2, "{slot} joins both bents");
        }
        let got = self.leave(1, hold_a);
        self.ok(got, "bent 1's holder lets go");
        let got = self.leave(2, hold_b);
        self.ok(got, "bent 2's holder lets go");
        let rail = rail.unwrap();
        let got = self.leave(0, rail);
        self.ok(got, "Soul 1 leaves the rail crew");
        let got = self.leave(3, rail);
        self.ok(got, "Soul 4 leaves the rail crew");
    }

    /// Souls `a` and `b` walk to the ends of the part lying or seated `dz` mm from the site's middle, its length
    /// across the site (each `dx` mm from the middle, 350 mm beyond its grip), and form a crew.
    pub fn crew_at(&mut self, (a, b): (usize, usize), (dx, dz): (i64, i64), what: &str) -> Id {
        self.walk(&[(a, Deck::at(dx, dz)), (b, Deck::at(-dx, dz))], what);
        self.crew(a, &[b])
    }
}

/// Each Soul named walks to its place, all at once; every walk ends there.
fn walk_all(hands: &mut [Hand], g: Id, to: &[(usize, Vec3)], what: &str) {
    for (k, p) in to {
        hands[*k].walk_to(g, *p);
    }
    for (k, _) in to {
        let got = socket_end(&mut hands[*k].s);
        assert_eq!(got.kind, 1, "{what}: Soul {}: {got:?}", k + 1);
    }
}

/// A carry crew Soul `a` offers on the open ground to `others`, who each accept.
fn crew_of_all(w: &Seeded, hands: &mut [Hand], a: usize, others: &[usize]) -> Id {
    let bodies = others
        .iter()
        .map(|o| body_of(w, w.souls[*o]).to_value())
        .collect();
    let got = hands[a].act(
        "activity:offer",
        w.ground,
        BTreeMap::from([
            (1, pinned_activity(w, "mars:carry_activity")),
            (2, Value::Text(Name::new("mars:front").unwrap())),
            (3, Value::Array(bodies)),
        ]),
    );
    assert_eq!(got.kind, 1, "offered: {got:?}");
    let made = created_by(w, &got.entries, "mars:carry_activity@");
    for o in others {
        let got = hands[*o].act("activity:accept", made, BTreeMap::new());
        assert_eq!(got.kind, 1, "Soul {} accepts: {got:?}", o + 1);
    }
    made
}

pub(super) fn done(got: Got, what: &str) {
    println!("{what}: {got:?}");
    assert_eq!(got.kind, 1, "{what}");
}

/// Where the sheet's carriers stand from the site's middle, mm: each 350 mm beyond its grip.
const SHEET_ENDS: (i64, i64) = (1_300, 0);

pub(super) fn refused_as(got: &Got, name: &str, what: &str) {
    println!("{what}: {got:?}");
    assert_eq!((got.kind, got.reason.as_str()), (2, name), "{what}");
}

/// Racks T3, in a served world by Souls' intents, each on its own connection:
///
/// - the frame stands (two bents, a rail on each side: the shade's);
/// - the sheet put before any joist is in is refused `support.none` and stays in its crew's hands;
/// - two take each joist and put it across both rails, naming no joins: it rests on the two rails;
/// - the sheet put on one joist is refused `support.none`; put on both it is in, its two joints one to each joist;
/// - a crew unseating a joist under the sheet is refused `support.none`, the refusal naming the sheet, the joist
///   where it was;
/// - a crew takes the sheet off and sets it down; the joist then comes out.
#[test]
fn deck_joists_on_rails_take_a_sheet_and_a_joist_under_it_stays_until_the_sheet_is_off() {
    let mut k = Deck::serve("deck", 4);
    k.frame();
    let g = k.w.ground;
    let (site, sheet) = (k.site, k.sheet);
    let [jb, jf] = k.joists;
    let slot_of = |k: &Deck, name: &str| (Some(site), Some(k.slots[name]));

    // The sheet first: nothing to rest on.
    let c = k.crew_at((0, 1), SHEET_ENDS, "Souls 1 and 2 to the sheet's ends");
    done(k.take(0, c, sheet), "Souls 1 and 2 take the sheet");
    let got = k.put(0, c, "sheet", Some(&[]));
    refused_as(&got, "support.none", "the sheet before any joist");
    assert!(got.detail.contains("would rest on nothing"), "{got:?}");
    assert_eq!(where_is(&k.w, sheet).0, Some(c), "the sheet stays held");
    done(k.leave(0, c), "Soul 1 lets go: the sheet is set down");
    done(k.leave(1, c), "Soul 2 leaves");
    assert_eq!(where_is(&k.w, sheet).0, Some(g), "the sheet on the ground");

    // The joists, each across both rails by default.
    for (j, slot, dz) in [(jb, "joist_back", -900), (jf, "joist_front", 900)] {
        let c = k.crew_at((2, 3), (1_250, dz), "Souls 3 and 4 to a joist's ends");
        done(k.take(2, c, j), "a joist taken");
        done(k.put(2, c, slot, None), slot);
        let (parent, in_slot, _) = where_is(&k.w, j);
        assert_eq!(
            (parent, in_slot),
            slot_of(&k, slot),
            "{slot}: the joist in it"
        );
        assert_eq!(joints_at(&k.w, j), 2, "{slot} rests on both rails");
        done(k.leave(2, c), "Soul 3 leaves");
        done(k.leave(3, c), "Soul 4 leaves");
    }

    // The sheet: on one joist refused, on both in.
    k.walk(
        &[(2, Deck::at(2_400, 900)), (3, Deck::at(-2_400, 900))],
        "the joist crew leaves the sheet clear",
    );
    let c = k.crew_at((0, 1), SHEET_ENDS, "Souls 1 and 2 to the sheet's ends");
    done(k.take(0, c, sheet), "Souls 1 and 2 take the sheet");
    let got = k.put(0, c, "sheet", Some(&[jb]));
    refused_as(&got, "support.none", "the sheet on one joist");
    done(
        k.put(0, c, "sheet", Some(&[jb, jf])),
        "the sheet on both joists",
    );
    let (parent, in_slot, _) = where_is(&k.w, sheet);
    assert_eq!(
        (parent, in_slot),
        slot_of(&k, "sheet"),
        "the sheet in its slot"
    );
    assert_eq!(joints_at(&k.w, sheet), 2, "the sheet's joints");
    assert_eq!(joints_at(&k.w, jb), 3, "two rails under, the sheet over");
    done(k.leave(0, c), "Soul 1 leaves");
    done(k.leave(1, c), "Soul 2 leaves");

    // A joist under the sheet stays.
    let under = k.crew_at(
        (2, 3),
        (1_250, -900),
        "Souls 3 and 4 under the back joist's ends",
    );
    let got = k.unseat(2, under, jb);
    refused_as(
        &got,
        "support.none",
        "the back joist out from under the sheet",
    );
    let named = show(sheet);
    assert!(
        got.detail.contains(&named) && got.detail.contains("would rest on"),
        "the refusal names the sheet {named}: {got:?}"
    );
    let (parent, in_slot, _) = where_is(&k.w, jb);
    assert_eq!(
        (parent, in_slot),
        slot_of(&k, "joist_back"),
        "the joist where it was"
    );
    assert_eq!(joints_at(&k.w, jb), 3, "its joints as they were");

    // The sheet off frees it.
    let c = k.crew_at((0, 1), SHEET_ENDS, "Souls 1 and 2 under the sheet's ends");
    done(k.unseat(0, c, sheet), "Souls 1 and 2 take the sheet off");
    assert_eq!(where_is(&k.w, sheet).0, Some(c), "the sheet rides its crew");
    done(
        k.unseat(2, under, jb),
        "the back joist out, nothing resting on it",
    );
    assert_eq!(
        where_is(&k.w, jb).0,
        Some(under),
        "the joist rides its crew"
    );
    assert_eq!(joints_at(&k.w, jb), 0, "its joints undone");
}

/// Where body `body` last was, as the log's body rows have it: the node it stands on and its place there.
pub(super) fn body_on(w: &Seeded, body: Id) -> (Id, Vec3) {
    let mut at = None;
    for p in logged_all(w) {
        if let Some(Value::Array(rows)) = p.rest.get(&answers::BODIES) {
            for (b, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                if b == body {
                    at = Some((pose.frame.node, pose.position));
                }
            }
        }
    }
    at.expect("a body row")
}

/// The last tick the served world has logged.
/// Every row of body `body` in the log, in order, from every part (those with no effect too): the tick, the node it
/// was on and its place there.
fn body_ticks(w: &Seeded, body: Id) -> Vec<(u64, Id, Vec3)> {
    let mut out = Vec::new();
    for r in sim::log::recover(&std::fs::read(w.dir.join("log")).unwrap())
        .unwrap()
        .records
    {
        if sim::recorder::is_input(&r) {
            continue;
        }
        let p = replica::effects::Part::read(&r).unwrap();
        let Some(Value::Uint(t)) = p.rest.get(&answers::TICK) else {
            continue;
        };
        if let Some(Value::Array(rows)) = p.rest.get(&answers::BODIES) {
            for (b, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                if b == body {
                    out.push((*t, pose.frame.node, pose.position));
                }
            }
        }
    }
    out
}

// --- The deck bay (racks T9, the brief's task 3): the scripted build's bay at #5258's sizes, in test kinds. ----------

/// Where each 2x4 in the bay sits, mm from the bay's middle along z: `j2`, `j3`, `j4`.
const JOISTS_Z: [i64; 3] = [-572, -2, 578];
/// Where each sheet sits, mm from the bay's middle along z: `s1`, `s2`.
const SHEETS_Z: [i64; 2] = [-612, 607];
/// How far west of its slot the flight stands before it is set, mm: clear of the 1.8 m beams lying 1 m outside.
const FLIGHT_OFF: i64 = 800;
/// The stair slot's place in the bay, mm: its top at the sheets' west edge (x = -914), over `s1`, on `j2`'s line.
const STAIR_AT: [i64; 2] = [-2_164, -572];

/// Where the bay's five 2x4 slots are along it, mm from its middle (`j1` to `j5`), and how far east of its middle
/// each 2x4 of [`Bay::serve_fed`]'s world lies, along x, level with its slot.
const FED_Z: [i64; 5] = [-1_172, -572, -2, 578, 1_178];
const FED_PILE: i64 = 4_700;

/// N2's test world with a deck bay's parts at the site, in the test kinds `test_deck_*` (`#5258`'s sizes, with a
/// `stair` slot and a flight that hooks onto a 2x4): the bay at the site's centre, its two 12 ft frames standing loose
/// on their slots' places, its four beams lying outside their columns (the low ones 0.5 m out, the high ones 1 m),
/// the three 2x4s and the two sheets lying under their slots, and the flight standing 0.8 m west of its slot.
/// What each part is walked on and up is its kind's (`geometry.floors`, `stairs`, `ladders`): a sheet's top, the
/// flight's stair from the ground to the deck's top, each frame's ladders. Returns the facts and
/// the bay's slot numbers, by name.
/// With `fed`, five 2x4s lie east of the bay instead of three under it. With `helped` (#9274), a 2x4 has a third grip,
/// for one apart who helps to hold it.
fn bay_world_with(d: &Path, fed: bool, helped: bool) -> (String, BTreeMap<String, u64>) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let entries = d.join("entries");
    std::fs::create_dir_all(&entries).unwrap();
    for dir in [root.join("construction"), fixtures()] {
        for f in std::fs::read_dir(dir).unwrap() {
            let p = f.unwrap().path();
            if p.extension().is_some_and(|x| x == "json") {
                std::fs::copy(&p, entries.join(p.file_name().unwrap())).unwrap();
            }
        }
    }
    std::fs::copy(
        root.join("body/humanoid.json"),
        entries.join("humanoid.json"),
    )
    .unwrap();
    if helped {
        let at = entries.join("test_two_by_four.json");
        let text = std::fs::read_to_string(&at).unwrap();
        let more = "\"grip_side\": {\"role\": \"grip\", \"at_mm\": [400, 44, 0]}, \"grip_front\":";
        let changed = text.replacen("\"grip_front\":", more, 1);
        assert_ne!(changed, text, "SETUP: the 2x4's grips");
        std::fs::write(&at, changed).unwrap();
    }
    let text = std::fs::read_to_string(fixtures().join("test_deck_bay.json")).unwrap();
    let kind = replica::kinds::entry::entry_to_kind(&text).unwrap();
    let mut kinds = replica::kinds::Kinds::default();
    kinds.load(&[("test_deck_bay", kind.as_str())]);
    let def = kinds
        .admits()
        .into_keys()
        .find_map(|k| {
            kinds
                .get(&k)
                .filter(|d| d.name.as_str().starts_with("mars:test_deck_bay@"))
        })
        .expect("the bay's kind");
    let slots: Vec<(u64, String, [i64; 3])> = def
        .slots
        .iter()
        .map(|(n, s)| {
            (
                *n,
                s.name.as_ref().unwrap().as_str().to_owned(),
                s.at_mm.unwrap_or([0, 0, 0]),
            )
        })
        .collect();
    let numbers = slots.iter().map(|s| (s.1.clone(), s.0)).collect();
    let mut f = json::parse(&testworld::generate(1, 0).unwrap().text).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    let num = |v: i64| json::Value::Int(i128::from(v));
    let ints = |v: &[i64]| json::Value::Arr(v.iter().map(|&x| num(x)).collect());
    let refs = [
        ("testworld-test-deck-bay@1", "mars:test_deck_bay"),
        ("testworld-test-deck-frame@1", "mars:test_deck_frame"),
        ("testworld-test-deck-beam@1", "mars:test_deck_beam"),
        ("testworld-test-two-by-four@1", "mars:test_two_by_four"),
        ("testworld-test-plywood@1", "mars:test_plywood"),
        ("testworld-test-stair-flight@1", "mars:test_stair_flight"),
    ];
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let mut things: Vec<(String, usize, [i64; 4])> = vec![
        ("bay".into(), 0, [x, 0, z, 0]),
        ("frame-1".into(), 1, [x, 0, z - 1_448, 0]),
        ("frame-2".into(), 1, [x, 0, z + 1_448, 0]),
        ("beam-low-l".into(), 2, [x - 1_072, 0, z, 0]),
        ("beam-low-r".into(), 2, [x + 1_072, 0, z, 0]),
        ("beam-high-l".into(), 2, [x - 1_572, 0, z, 0]),
        ("beam-high-r".into(), 2, [x + 1_572, 0, z, 0]),
        (
            "flight".into(),
            5,
            [x + STAIR_AT[0] - FLIGHT_OFF, 0, z + STAIR_AT[1], 0],
        ),
    ];
    for (k, jz) in JOISTS_Z.iter().enumerate().filter(|_| !fed) {
        things.push((format!("joist-{}", k + 2), 3, [x, 0, z + jz, 0]));
    }
    for (k, jz) in FED_Z.iter().enumerate().filter(|_| fed) {
        things.push((format!("joist-{}", k + 1), 3, [x + mirror()*FED_PILE, 0, z + jz, 0]));
    }
    for (k, sz) in SHEETS_Z.iter().enumerate() {
        things.push((format!("sheet-{}", k + 1), 4, [x, 0, z + sz, 0]));
    }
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
                        let rows = slots
                            .iter()
                            .map(|(n, _, at)| {
                                json::Value::Obj(vec![
                                    ("n".into(), num(*n as i64)),
                                    ("at".into(), ints(at)),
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
    (f.to_json(), numbers)
}

/// The deck bay's world served, its Souls each on its own connection, and its parts.
struct Bay {
    w: Seeded,
    _s: Served,
    hands: Vec<Hand>,
    slots: BTreeMap<String, u64>,
    bay: Id,
    frames: [Id; 2],
    low: [Id; 2],
    high: [Id; 2],
    joists: [Id; 3],
    /// [`Bay::serve_fed`]'s five 2x4s, `j1`'s to `j5`'s.
    fed: Vec<Id>,
    sheets: [Id; 2],
    flight: Id,
    /// The floor each sheet holds: its top.
    decks: [Id; 2],
    /// The import's rules and the world's root, for a town built afresh from the served tree (a check).
    rules: replica::tree::Rules,
    root: Id,
}

impl Bay {
    fn at(dx: i64, dz: i64) -> Vec3 {
        Deck::at(dx, dz)
    }

    fn serve(tag: &str, souls: u64) -> Bay {
        Bay::serve_with(tag, souls, false)
    }

    /// The same bay with five 2x4s lying east of it, to be fed in ([`bay_world_with`]).
    fn serve_fed(tag: &str, souls: u64) -> Bay {
        Bay::serve_with(tag, souls, true)
    }

    fn serve_with(tag: &str, souls: u64, fed: bool) -> Bay {
        Bay::serve_env(tag, souls, fed, &[])
    }

    /// [`Bay::serve_with`], the served world given `envs`.
    fn serve_env(tag: &str, souls: u64, fed: bool, envs: &[(&str, &str)]) -> Bay {
        Bay::serve_world(tag, souls, (fed, false), envs)
    }

    /// [`Bay::serve_env`] on [`bay_world_with`]'s world: `(fed, helped)`.
    fn serve_world(
        tag: &str,
        souls: u64,
        (fed, helped): (bool, bool),
        envs: &[(&str, &str)],
    ) -> Bay {
        let d = scratch(tag);
        let (facts, slots) = bay_world_with(&d, fed, helped);
        let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
        let w = seed_entries(
            &d,
            &facts,
            souls,
            ((x - 4_000) / 1000, (z - 5_000) / 1000),
            Some(&d.join("entries")),
        );
        let socket = d.join("s");
        if std::env::var_os("VISITOR").is_some() && std::env::var_os("DEFAULT").is_none(){super::member_bay::install_presets(&w,["tall";4]);}
        static_creator(&w,creator(0xe3).0);
        let s = if std::env::var_os("CASE").is_some(){super::serve_clocked_env(&w,&socket,envs)}else{super::serve_env(&w,&socket,None,envs)};
        s.line("listening ", 120);
        // The import with the entries, as the world's: the kinds' floors and stairs are nodes too.
        let texts: Vec<(String, String)> = std::fs::read_dir(d.join("entries"))
            .unwrap()
            .map(|f| f.unwrap().path())
            .map(|p| {
                let name = p.file_stem().unwrap().to_string_lossy().into_owned();
                (name, std::fs::read_to_string(&p).unwrap())
            })
            .collect();
        let im = import_eden::load_with(&facts, &texts).unwrap();
        let hands = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
        let n = |k: &str| im.nodes[k];
        Bay {
            bay: n("bay"),
            frames: [n("frame-1"), n("frame-2")],
            low: [n("beam-low-l"), n("beam-low-r")],
            high: [n("beam-high-l"), n("beam-high-r")],
            joists: [n("joist-2"), n("joist-3"), n("joist-4")],
            fed: match fed {
                true => (1..=5).map(|k| n(&format!("joist-{k}"))).collect(),
                false => Vec::new(),
            },
            sheets: [n("sheet-1"), n("sheet-2")],
            flight: n("flight"),
            decks: [n("sheet-1/floor-1"), n("sheet-2/floor-1")],
            rules: im.rules.clone(),
            root: n("world"),
            w,
            _s: s,
            hands,
            slots,
        }
    }

    /// Where a body would stand at `p` on `node` on a town built afresh from the served world's tree (a check that
    /// the world's own ground, kept up as parts move, agrees).
    fn fresh(&self, node: Id, p: Vec3) -> Option<Vec3> {
        let (copy, _) = served_copy(&self.w);
        let tree = copy.tree().frozen();
        let header = import_eden::header(self.root, &self.rules).unwrap();
        let next = tree.to_state().next;
        let mut town = sim::walk::town::Town::new_on(
            tree,
            self.w.ground,
            sim::links::Doors::new(header, self.rules.clone(), next),
            4,
        )
        .unwrap();
        town.view().stand_near(node, p, 0, None)
    }

    fn ok(&self, got: Got, what: &str) {
        println!("{what}: {got:?}");
        if got.kind != 1 {
            for l in self
                ._s
                .lines
                .try_iter()
                .filter(|l| l.starts_with("worldd:"))
            {
                println!("  {l}");
            }
            panic!("{what}: {got:?}");
        }
    }

    fn walk(&mut self, to: &[(usize, Vec3)], what: &str) {
        walk_all(&mut self.hands, self.w.ground, to, what);
    }

    fn crew(&mut self, a: usize, others: &[usize]) -> Id {
        crew_of_all(&self.w, &mut self.hands, a, others)
    }

    fn act(&mut self, k: usize, form: &str, c: Id, p: Id) -> Got {
        self.hands[k].act(form, c, BTreeMap::from([(1, p.to_value())]))
    }

    /// Soul `k` joins crew `c` apart from it: a member who holds a part only on its way.
    fn apart(&mut self, k: usize, c: Id) {
        let role = Value::Text(Name::new("mars:stay").unwrap());
        let got = self.hands[k].act("activity:join", c, BTreeMap::from([(1, role)]));
        self.ok(got, &format!("Soul {} joins apart from the crew", k + 1));
    }

    fn leave(&mut self, k: usize, c: Id) {
        let got = self.hands[k].act("activity:leave", c, BTreeMap::new());
        self.ok(got, &format!("Soul {} leaves", k + 1));
    }

    /// `part:put` into the bay's `slot`, joined to `joins` when given.
    fn put(&mut self, k: usize, c: Id, slot: &str, joins: Option<&[Id]>) -> Got {
        let mut p = BTreeMap::from([(1, self.bay.to_value()), (2, Value::Uint(self.slots[slot]))]);
        if let Some(j) = joins {
            p.insert(4, Value::Array(j.iter().map(|i| i.to_value()).collect()));
        }
        self.hands[k].act("part:put", c, p)
    }

    /// Souls `a` and `b` at the ends of a part lying or seated at `dz` from the bay's middle, each `dx` from it along
    /// x, as a crew.
    fn crew_at(&mut self, (a, b): (usize, usize), (dx, dz): (i64, i64), what: &str) -> Id {
        self.walk(&[(a, Bay::at(-dx, dz)), (b, Bay::at(dx, dz))], what);
        self.crew(a, &[b])
    }

    /// The frame as #5258's test builds it: each frame taken where it stands and put in its slot, one of its crew
    /// staying to hold it; the four beams seated (the 0.5 m ones from where they lie, the 1.8 m ones carried in from
    /// 1 m outside); the holders let go, and the frames stand on two levels of beams. Souls 1 to 4.
    fn frame(&mut self) {
        let mut holds = Vec::new();
        for (k, (dz, holder, slot)) in [(-1_448, 1, "upright_a"), (1_448, 2, "upright_b")]
            .into_iter()
            .enumerate()
        {
            self.walk(
                &[(0, Bay::at(1_060, dz)), (holder, Bay::at(-1_060, dz))],
                "beside a frame's edges",
            );
            let hold = self.crew(0, &[holder]);
            let got = self.act(0, "part:take", hold, self.frames[k]);
            self.ok(got, "a 12 ft frame taken");
            let got = self.put(0, hold, slot, None);
            self.ok(got, slot);
            self.leave(0, hold);
            holds.push((holder, hold));
        }
        let mut crew = None;
        for (beam, (dx, from, slot)) in [
            (self.low[0], (-1_072, -1_072, "beam_low_l")),
            (self.low[1], (1_072, 1_072, "beam_low_r")),
            (self.high[0], (-1_072, -1_572, "beam_high_l")),
            (self.high[1], (1_072, 1_572, "beam_high_r")),
        ] {
            self.walk(
                &[
                    (0, Bay::at(from, -BAY_BEAM_END)),
                    (3, Bay::at(from, BAY_BEAM_END)),
                ],
                "Souls 1 and 4 to a beam's ends",
            );
            let c = match crew {
                Some(c) => c,
                None => self.crew(0, &[3]),
            };
            crew = Some(c);
            let got = self.act(0, "part:take", c, beam);
            self.ok(got, "a beam taken");
            if from != dx {
                self.walk(
                    &[
                        (0, Bay::at(dx, -BAY_BEAM_END)),
                        (3, Bay::at(dx, BAY_BEAM_END)),
                    ],
                    "the beam carried to 0.5 m outside its slot",
                );
            }
            let got = self.put(0, c, slot, None);
            self.ok(got, slot);
            assert_eq!(joints_at(&self.w, beam), 2, "{slot} joins both frames");
        }
        for (holder, hold) in holds {
            self.leave(holder, hold);
        }
        let c = crew.unwrap();
        self.leave(0, c);
        self.leave(3, c);
    }

    /// The deck: each 2x4 seated across the two 1.8 m beams by Souls 3 and 4 from where it lies, then each sheet by
    /// Souls 1 and 2 from where it lies, on its two 2x4s (`s1` on `j2` and `j3`, `s2` on `j3` and `j4`).
    fn deck(&mut self) {
        let high = self.high;
        for (k, (j, slot)) in self.joists.into_iter().zip(["j2", "j3", "j4"]).enumerate() {
            let c = self.crew_at(
                (2, 3),
                (1_082, JOISTS_Z[k]),
                "Souls 3 and 4 to a 2x4's ends",
            );
            let got = self.act(2, "part:take", c, j);
            self.ok(got, "a 2x4 taken");
            let got = self.put(2, c, slot, Some(&high));
            self.ok(got, slot);
            assert_eq!(joints_at(&self.w, j), 2, "{slot} rests on both 1.8 m beams");
            self.leave(2, c);
            self.leave(3, c);
        }
        // Step off the loose stock before the next crew raises it.
        self.walk(
            &[(2, Bay::at(-2_900, 850)), (3, Bay::at(2_900, 850))],
            "the previous pair walks clear of the sheets",
        );
        let [j2, j3, j4] = self.joists;
        for (k, (slot, on)) in [("s1", [j2, j3]), ("s2", [j3, j4])].into_iter().enumerate() {
            let sz = SHEETS_Z[k];
            self.walk(
                &[(0, Bay::at(-1_264, sz)), (1, Bay::at(1_264, sz))],
                "Souls 1 and 2 to a sheet's ends",
            );
            let c = self.crew(0, &[1]);
            let got = self.act(0, "part:take", c, self.sheets[k]);
            self.ok(got, "a sheet taken");
            let got = self.put(0, c, slot, Some(&on));
            self.ok(got, slot);
            assert_eq!(
                joints_at(&self.w, self.sheets[k]),
                2,
                "{slot}: its two joints"
            );
            self.leave(0, c);
            self.leave(1, c);
        }
    }
}

/// The numbers after `x=` and `z=` in a refusal's detail following `words`, mm.
pub(super) fn named_place(detail: &str, words: &str) -> (i64, i64) {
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

/// A 2x4 fed into the standing bay and seated, then asked out by its crew of two (Souls 3 and 4), each walked to
/// where the world tells it, until the unseat is taken: the bay, the crew, the 2x4, and how many samples of the
/// crew's node and words of its holds were written before.
fn feed_out_asked(tag: &str) -> (Bay, Id, Id, usize, usize) {
    let mut k = Bay::serve_env(tag, 4, true, &[("WORLDD_WAY_REFUSES", "1")]);
    k.frame();
    k.walk(
        &[(0, Bay::at(-4_000, -1_000)), (1, Bay::at(-4_000, 1_000))],
        "Souls 1 and 2 off west of the bay",
    );
    let (high, j, dz) = (k.high, k.fed[1], FED_Z[1]);
    const PLACE: i64 = 1_082;
    k.walk(
        &[
            (2, Bay::at(FED_PILE + PLACE, dz)),
            (3, Bay::at(FED_PILE - PLACE, dz)),
        ],
        "Souls 3 and 4 to a 2x4's ends",
    );
    let c = k.crew(2, &[3]);
    let got = k.act(2, "part:take", c, j);
    k.ok(got, "a 2x4 taken");
    let got = k.put(2, c, "j2", Some(&high));
    refused_as(&got, "part.out-of-reach", "a put from its pile");
    let (fx, fz) = named_place(&got.detail, "it would be fed with the crew's node at");
    let (hx, hz) = (fx - testworld::SITE_X, fz - testworld::YARD_Z);
    k.walk(
        &[(3, Bay::at(hx - PLACE, hz)), (2, Bay::at(hx + PLACE, hz))],
        "the 2x4 carried to where it is fed from",
    );
    let got = k.put(2, c, "j2", Some(&high));
    k.ok(got, "the 2x4 fed in");
    k.leave(2, c);
    k.leave(3, c);
    assert_eq!(joints_at(&k.w, j), 2, "j2 rests on both 1.8 m beams");
    let seat = where_is(&k.w, j);

    // Its crew under its ends: straight down it would pass through the beams it rests on.
    k.walk(
        &[(2, Bay::at(-PLACE, dz)), (3, Bay::at(PLACE, dz))],
        "Souls 3 and 4 under the 2x4's ends",
    );
    let c = k.crew(2, &[3]);
    let got = k.act(2, "part:unseat", c, j);
    refused_as(
        &got,
        "part.grip-out-of-reach",
        "the 2x4 unseated from under its ends",
    );
    println!("from under its ends: {}", got.detail);
    assert!(
        high.iter().any(|b| got
            .detail
            .contains(&format!("would pass through {} on its way out", show(*b)))),
        "the refusal names the beam {high:?}: {got:?}"
    );
    assert!(
        got.detail.contains("; fed out, ") && got.detail.contains("; next: stand at ("),
        "and where one of its crew stands to feed it out: {got:?}"
    );
    assert_eq!(where_is(&k.w, j), seat, "the 2x4 stays seated where it was");
    assert_eq!(joints_at(&k.w, j), 2, "with both its joins");

    // #9169: each one out of place walks to where the world says it stands; then the 2x4 is fed out, the feed in
    // run backwards. One holds it at its outer end and walks it out over the near beam; the other waits outside and
    // takes hold as it comes within reach; then it is lowered into their hands.
    let bodies = [2usize, 3].map(|n| (n, body_of(&k.w, k.w.souls[n])));
    let before = node_samples(&k.w, c).len();
    let words_before = holds_words(&k.w, c).len();
    let mut got = got;
    for _ in 0..4 {
        if got.kind == 1 {
            break;
        }
        refused_as(&got, "part.grip-out-of-reach", "a carrier out of place");
        let named = got.detail.split("fed out, ").nth(1).expect("who");
        let (n, _) = *bodies
            .iter()
            .find(|(_, b)| named.starts_with(&show(*b)))
            .unwrap_or_else(|| panic!("one of the crew is named: {got:?}"));
        let place = got
            .detail
            .split("next: stand at (")
            .nth(1)
            .expect("a place");
        let mut nums = place
            .split(')')
            .next()
            .expect("its end")
            .split(", ")
            .map(|n| n.parse::<i64>().expect("whole mm"));
        let (px, pz) = (nums.next().unwrap(), nums.next().unwrap());
        k.walk(
            &[(n, Bay::at(px - testworld::SITE_X, pz - testworld::YARD_Z))],
            "a carrier to where it stands for the feed out",
        );
        got = k.act(2, "part:unseat", c, j);
        println!("asked again: {} {}", got.kind, got.detail);
    }
    k.ok(got, "the 2x4 fed out");
    (k, c, j, before, words_before)
}

/// #9169: a member's leave while its crew's 2x4 is half-way out. The leave is kept until the 2x4 is in its carriers'
/// hands and answered then; the carry breaks off there and the 2x4 is set down on the ground, never left in the air.
#[test]
fn a_part_fed_out_with_a_leave_half_way_comes_into_its_crews_hands_first() {
    let (mut k, c, j, _, _) = feed_out_asked("deck-fed-out-leave");
    std::thread::sleep(Duration::from_secs(4));
    let (parent, _, at) = where_is(&k.w, j);
    assert_eq!(
        parent,
        Some(c),
        "half-way out the 2x4 rides its crew: {at:?}"
    );
    let t0 = std::time::Instant::now();
    k.leave(3, c);
    let waited = t0.elapsed();
    let (parent, _, at) = where_is(&k.w, j);
    println!("left half-way: answered after {waited:?}; the 2x4 under {parent:?} at {at:?}");
    assert!(
        waited > Duration::from_secs(2),
        "the leave waits for the 2x4 to be in its carriers' hands: {waited:?}"
    );
    std::thread::sleep(Duration::from_secs(8));
    let (parent, _, at) = where_is(&k.w, j);
    println!("after the leave: the 2x4 under {parent:?} at {at:?}");
    assert!(
        parent != Some(c) && parent != Some(k.bay) && at.y < 300_000,
        "set down on the ground: under {parent:?} at {at:?}"
    );
    k.leave(2, c);
}

/// #9169: the world stopped while a 2x4 is half-way out, and served again. Where the 2x4 is then, and that its crew's
/// next step is answered.
#[test]
fn a_part_fed_out_with_a_restart_half_way_is_borne_or_held_and_its_crew_goes_on() {
    let (mut k, c, j, _, _) = feed_out_asked("deck-fed-out-restart");
    std::thread::sleep(Duration::from_secs(4));
    let (parent, _, before) = where_is(&k.w, j);
    assert_eq!(
        parent,
        Some(c),
        "half-way out the 2x4 rides its crew: {before:?}"
    );
    let socket = k.w.dir.with_file_name("r");
    k.hands.clear();
    // The first world is gone before the second is served on its folder.
    let _ = k._s.child.kill();
    let _ = k._s.child.wait();
    k._s = super::serve_env(&k.w, &socket, None, &[("WORLDD_WAY_REFUSES", "1")]);
    k._s.line("listening ", 120);
    k.hands =
        k.w.souls
            .iter()
            .map(|s| Hand::new(&socket, &k.w, *s))
            .collect();
    std::thread::sleep(Duration::from_secs(3));
    let (parent, slot, at) = where_is(&k.w, j);
    println!(
        "restarted half-way: the 2x4 was at {before:?}; now under {parent:?} slot {slot:?} at {at:?}"
    );
    let got = k.hands[3].act("activity:leave", c, BTreeMap::new());
    println!("restarted half-way: Soul 4's leave: {got:?}");
    let got = k.hands[2].act("activity:leave", c, BTreeMap::new());
    println!("restarted half-way: Soul 3's leave: {got:?}");
    std::thread::sleep(Duration::from_secs(8));
    let (parent, slot, at) = where_is(&k.w, j);
    println!(
        "restarted half-way: after the leaves the 2x4 is under {parent:?} slot {slot:?} at {at:?}"
    );
    assert!(
        parent != Some(c),
        "MEASURE: the 2x4 is not left with a crew nobody is in: {parent:?} {at:?}"
    );
}

/// #8511, the world refusing a part with no clear way (`WORLDD_WAY_REFUSES=1`). A 2x4 fed over the near beam is
/// seated on both 1.8 m beams. Its crew under its ends, the unseat is refused, naming the beam it would pass through
/// and where one of its crew stands to feed it out; it stays seated with both its joins. Each walks where it is
/// told, and the 2x4 is fed out (#9169): level off the beams, one holding it and walking it out, the other taking
/// hold as it comes within reach, then down into their hands.
#[test]
fn a_part_with_no_clear_way_out_is_refused_naming_what_it_would_pass_through_then_fed_out() {
    let (k, c, j, before, words_before) = feed_out_asked("deck-way-refused");
    std::thread::sleep(Duration::from_secs(12));
    assert_eq!(where_is(&k.w, j).0, Some(c), "the 2x4 rides its crew");
    // Sample by sample: level at its seat's height while it slides off the beams, then straight down into its
    // carriers' hands; and at every sample two hold it, or one holds it while it is still at its seat's height.
    let track = node_samples(&k.w, c).split_off(before);
    let first = *track.first().expect("a track");
    let last = *track.last().expect("a track");
    println!(
        "fed out: {} samples from {first:?} to {last:?}",
        track.len()
    );
    assert!(track.len() > 20, "a track, not a jump: {}", track.len());
    assert!(
        first.y - last.y > 500_000,
        "it ends lower, in its carriers' hands: {first:?} {last:?}"
    );
    let far =
        |p: &Vec3| (i128::from(p.x - last.x).pow(2) + i128::from(p.z - last.z).pow(2)).isqrt();
    for (n, p) in track.iter().enumerate() {
        assert!(
            (p.y - first.y).abs() <= 1_000 || far(p) <= 1_000,
            "sample {n} is level at its seat's height or straight over its carriers' hands: {p:?}"
        );
    }
    let held = holds_at_samples(&k.w, c);
    let held = &held[held.len() - track.len()..];
    let mut fewest = usize::MAX;
    for (n, (p, hands)) in held.iter().enumerate() {
        if *p != first {
            fewest = fewest.min(*hands);
        }
        // Where it is seated it rests on both beams: a sample there written before its crew's first holds are said
        // counts no hand yet, and the part has not moved.
        assert!(
            *hands >= 2 || (*hands == 1 && (p.y - first.y).abs() <= 1_000) || *p == first,
            "sample {n} at {p:?}: {hands} of its crew hold it"
        );
    }
    println!(
        "fed out: fewest holding {fewest}; {} words of who holds it",
        holds_words(&k.w, c).len() - words_before
    );
    assert_eq!(fewest, 1, "one held it while the other waited outside");
    assert_eq!(held.last().map(|h| h.1), Some(2), "both hold it at the end");
    let got = no_clear_ways(&k._s, &[]);
    assert!(got.is_empty(), "nothing moved with no clear way: {got:?}");
}

/// #9306: the world stopped while two feed a 2x4 into the bay, its middle not yet over the near beam, and served again.
#[test]
fn a_part_cut_off_half_over_a_beam_by_a_restart_does_not_rest_on_that_beam_alone() {
    let mut k = Bay::serve_fed("deck-in-restart", 4);
    k.frame();
    const PLACE: i64 = 1_082;
    let (high, j, dz) = (k.high, k.fed[1], FED_Z[1]);
    k.walk(
        &[(0, Bay::at(-4_000, -1_000)), (1, Bay::at(-4_000, 1_000))],
        "Souls 1 and 2 off west",
    );
    k.walk(
        &[
            (2, Bay::at(FED_PILE + PLACE, dz)),
            (3, Bay::at(FED_PILE - PLACE, dz)),
        ],
        "Souls 3 and 4 to a 2x4's ends",
    );
    let c = k.crew(2, &[3]);
    let got = k.act(2, "part:take", c, j);
    k.ok(got, "a 2x4 taken");
    const FROM: i64 = 2_300;
    k.walk(
        &[
            (3, Bay::at(FROM - PLACE, dz)),
            (2, Bay::at(FROM + PLACE, dz)),
        ],
        "the 2x4 carried to where it is fed from",
    );
    let put = BTreeMap::from([
        (1, k.bay.to_value()),
        (2, Value::Uint(k.slots["j2"])),
        (4, Value::Array(high.iter().map(|h| h.to_value()).collect())),
    ]);
    k.hands[2].send("part:put", c, put);
    let site = testworld::SITE_X * 1000;
    restart_over_one_support(k, c, j, site);
}

#[test]
fn i9306_a_holder_apart_does_not_leave_a_part_hanging_after_a_restart() {
    let (mut k, c, j) = one_apart("deck-apart-restart");
    held_by_one_apart(&mut k, c);
    restart_over_one_support(k, c, j, testworld::SITE_X * 1000);
}

fn restart_over_one_support(mut k: Bay, c: Id, j: Id, site: i64) {
    let until = std::time::Instant::now() + Duration::from_secs(40);
    let before = loop {
        let at = *node_samples(&k.w, c).last().unwrap();
        if at.x - site <= 1_000_000 {
            break at;
        }
        assert!(std::time::Instant::now() < until, "never half-way: {at:?}");
        std::thread::sleep(Duration::from_millis(50));
    };
    let socket = k.w.dir.with_file_name("r");
    k.hands.clear();
    let _ = k._s.child.kill();
    let _ = k._s.child.wait();
    let old = node_samples(&k.w, c);
    let stop = *old.last().unwrap();
    // The recorded carrier is on the ground. Recover the actual floor
    // rather than inferring one from the usual carrying height.
    let lead = body_of(&k.w, k.w.souls[2]);
    let parts = logged_all(&k.w);
    let (_, pose, _) = parts
        .iter()
        .rev()
        .filter_map(|p| match p.rest.get(&answers::BODIES) {
            Some(Value::Array(rows)) => rows
                .iter()
                .filter_map(worldd::bodies::read_row)
                .find(|r| r.0 == lead),
            _ => None,
        })
        .next()
        .expect("carrier before restart");
    assert_eq!(
        (pose.frame.node, pose.frame.slot, pose.position.y),
        (k.w.ground, None, 0)
    );
    assert!(matches!(
        pose.support,
        replica::pose::Support::Surface { .. }
    ));
    assert!(
        stop.x - site > 650_000 && stop.y >= 1_900_000,
        "interrupted over one support: {stop:?}"
    );
    k._s = super::serve_env(&k.w, &socket, None, &[]);
    k._s.line("listening ", 120);
    std::thread::sleep(Duration::from_secs(8));
    let (parent, slot, at) = where_is(&k.w, j);
    println!(
        "the crew's node was at x {} y {} mm; served again the 2x4 is under {parent:?} (ground {:?}, crew {c:?}) slot {slot:?} at x {} y {} mm from the bay's middle",
        (before.x - site) / 1000,
        before.y / 1000,
        k.w.ground,
        (at.x - site) / 1000,
        at.y / 1000
    );
    assert_eq!((parent, slot), (Some(k.w.ground), None));
    // The two 50 mm wide beams run along z at x = ±572 mm. The 1828 mm
    // joist may bridge both, centre on one, or clear both on its way down.
    let x = (at.x - site).abs();
    let across_both = x < 914_000 - 547_000;
    let over_one = (x - 572_000).abs() < 25_000;
    assert!(
        at.y == 0 || (at.y == 1_902_000 && (across_both || over_one)),
        "unborne after restart: x {x} y {}",
        at.y
    );
    let samples = node_samples(&k.w, c);
    let mut prev = stop;
    for &p in &samples[old.len()..] {
        let d = (p.x - prev.x).abs() + (p.z - prev.z).abs() + (p.y - prev.y).abs();
        assert!(d < 180_000, "jumped from {prev:?} to {p:?}");
        if p.y < 1_902_000 {
            assert!(
                (p.x - site).abs() >= 914_000 + 597_000,
                "lowered through a beam at {p:?}"
            );
        }
        prev = p;
    }
    assert_eq!(prev, at, "the release track reaches the actual landing");
}

/// Every word of who holds crew `crew`'s part, in order: how many hold it.
fn holds_words(w: &Seeded, crew: Id) -> Vec<usize> {
    use sim::activity::carry::grips::{GRIPS, Holds};
    logged(w)
        .iter()
        .flat_map(|p| p.effects.iter())
        .flat_map(|e| e.events.iter().flatten())
        .filter(|ev| ev.name.as_str() == GRIPS && ev.fields.get(&1) == Some(&crew.to_value()))
        .filter_map(|ev| Holds::read(&Value::Map(ev.fields.clone())))
        .map(|h| h.holds.len())
        .collect()
}

/// Each motion sample of crew node `crew`, in order, with how many of its crew were last said to hold its part.
fn holds_at_samples(w: &Seeded, crew: Id) -> Vec<(Vec3, usize)> {
    use replica::effects::{Body, Change};
    use sim::activity::carry::grips::{GRIPS, Holds};
    let (mut out, mut hands) = (Vec::new(), 0);
    for e in logged(w).iter().flat_map(|p| p.effects.iter()) {
        for ev in e.events.iter().flatten() {
            if ev.name.as_str() == GRIPS
                && ev.fields.get(&1) == Some(&crew.to_value())
                && let Some(h) = Holds::read(&Value::Map(ev.fields.clone()))
            {
                hands = h.holds.len();
            }
        }
        if let Body::Changes(cs) = &e.body {
            for c in cs {
                if let Change::Motion(h) = &c.change
                    && h.node == crew
                {
                    out.push((h.pose.position, hands));
                }
            }
        }
    }
    out
}

/// The bodies said to hold crew `crew`'s part, word by word, in order.
fn holders_said(w: &Seeded, crew: Id) -> Vec<Vec<Id>> {
    use sim::activity::carry::grips::{GRIPS, Holds};
    logged(w)
        .iter()
        .flat_map(|p| p.effects.iter())
        .flat_map(|e| e.events.iter().flatten())
        .filter(|ev| ev.name.as_str() == GRIPS && ev.fields.get(&1) == Some(&crew.to_value()))
        .filter_map(|ev| Holds::read(&Value::Map(ev.fields.clone())))
        .map(|h| h.holds.iter().map(|x| x.body).collect())
        .collect()
}

/// Souls 3 and 4 hold a 2x4 where it is fed into the standing bay from, Soul 4 by the bay, and Soul 1 stands in the bay
/// beside the 2x4's line, joined apart from their crew; Soul 2 is off west. Returns the bay, the crew and the 2x4.
fn one_apart(tag: &str) -> (Bay, Id, Id) {
    let mut k = Bay::serve_fed(tag, 4);
    k.frame();
    const PLACE: i64 = 1_082;
    let (high, j, dz) = (k.high, k.fed[1], FED_Z[1]);
    k.walk(
        &[(0, Bay::at(-300, dz + 450)), (1, Bay::at(-4_000, 1_000))],
        "Soul 1 in the bay beside the 2x4's line, Soul 2 off west",
    );
    k.walk(
        &[
            (2, Bay::at(FED_PILE + PLACE, dz)),
            (3, Bay::at(FED_PILE - PLACE, dz)),
        ],
        "Souls 3 and 4 to a 2x4's ends",
    );
    let c = k.crew(2, &[3]);
    let got = k.act(2, "part:take", c, j);
    k.ok(got, "a 2x4 taken");
    let got = k.put(2, c, "j2", Some(&high));
    refused_as(&got, "part.out-of-reach", "a put from its pile");
    let (fx, fz) = named_place(&got.detail, "it would be fed with the crew's node at");
    let (hx, hz) = (fx - testworld::SITE_X, fz - testworld::YARD_Z);
    k.walk(
        &[(3, Bay::at(hx - PLACE, hz)), (2, Bay::at(hx + PLACE, hz))],
        "the 2x4 carried to where it is fed from",
    );
    k.apart(0, c);
    (k, c, j)
}

/// Soul 3 puts crew `c`'s 2x4 into `j2`; returns as soon as Soul 1 is said to hold it, the put not answered yet.
fn held_by_one_apart(k: &mut Bay, c: Id) {
    let put = BTreeMap::from([
        (1, k.bay.to_value()),
        (2, Value::Uint(k.slots["j2"])),
        (
            4,
            Value::Array(k.high.iter().map(|h| h.to_value()).collect()),
        ),
    ]);
    k.hands[2].send("part:put", c, put);
    let apart = body_of(&k.w, k.w.souls[0]);
    let until = std::time::Instant::now() + Duration::from_secs(30);
    while !holders_said(&k.w, c).iter().any(|h| h.contains(&apart)) {
        if std::time::Instant::now() >= until {
            let said = holders_said(&k.w, c);
            panic!(
                "Soul 1 never held it: {said:?}; the put: {:?}",
                socket_end(&mut k.hands[2].s)
            );
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// #9131: a member apart from the crew takes hold of a part on its way in, and the part is seated. Souls 3 and 4 feed a
/// 2x4 into the standing bay; Soul 1 stands in the bay beside the 2x4's line and joins the crew apart from it. The
/// carrier by the bay lets its end go as the 2x4 slides on; Soul 1 takes that end where it comes within its reach and
/// holds it to the seat. Before, the world never saw one apart holding: the 2x4 went back at Soul 1's first take.
#[test]
fn a_member_apart_takes_the_end_a_carrier_let_go_and_the_part_is_seated() {
    let (mut k, c, j) = one_apart("deck-fed-apart");
    let high = k.high;
    let got = k.put(2, c, "j2", Some(&high));
    k.ok(got, "the 2x4 fed in");
    assert_eq!(joints_at(&k.w, j), 2, "j2 rests on both 1.8 m beams");
    let [apart, walker, stepper] = [0, 2, 3].map(|n| body_of(&k.w, k.w.souls[n]));
    let said = holders_said(&k.w, c);
    let mut _report=(); println!("held by, word by word: {said:?}");
    let took = said.iter().position(|h| h.contains(&apart));
    let took = took.expect("Soul 1 is said to hold it");
    let let_go = said.iter().rposition(|h| h.contains(&stepper));
    assert!(let_go < Some(took), "after the carrier by the bay let go");
    assert_eq!(said[took].len(), 2, "the one who walks it in, and Soul 1");
    assert!(said[took].contains(&walker));
    // None of those said to hold it was taken away again before the 2x4 was in.
    let samples = node_samples(&k.w, c);
    let (last, high) = (samples.last().unwrap(), samples.iter().map(|p| p.y).max());
    assert_eq!(Some(last.y), high, "it never came down again");
}

/// #9274: the same 2x4, and Soul 1 leaves as soon as it is said to hold it. The 2x4 rests on the near beam and Soul 3
/// walks it in: the others hold it by the same rule. It goes on, Soul 1 is no longer said to hold it, and it is seated.
/// Before, it went back.
#[test]
fn a_spare_holder_apart_leaves_mid_way_and_the_part_is_seated() {
    let (mut k, c, j) = one_apart("deck-left-spare");
    held_by_one_apart(&mut k, c);
    k.leave(0, c);
    let got = socket_end(&mut k.hands[2].s);
    k.ok(got, "the 2x4 fed in");
    assert_eq!(joints_at(&k.w, j), 2, "j2 rests on both 1.8 m beams");
    let [apart, walker] = [0, 2].map(|n| body_of(&k.w, k.w.souls[n]));
    let said = holders_said(&k.w, c);
    println!("held by, word by word: {said:?}");
    let took = said.iter().position(|h| h.contains(&apart)).unwrap();
    assert!(
        said[took + 1..].iter().any(|h| h == &[walker]),
        "then the one who walks it in, alone: {said:?}"
    );
    let samples = node_samples(&k.w, c);
    let (last, high) = (samples.last().unwrap(), samples.iter().map(|p| p.y).max());
    assert_eq!(Some(last.y), high, "it never came down again");
}

/// #9131: a part that comes back is held by its carriers alone. Soul 2, apart from the crew, stands beside the 2x4 where
/// it is held and takes its third grip as the way in starts. Soul 1, no member, then steps where Soul 3 walks the 2x4 in: the way
/// is stopped and the 2x4 comes back. Soul 2 is a member still, and no holder: before, it was said to hold the 2x4 from then
/// on, and the next put read it as a carrier.
#[test]
fn a_part_that_comes_back_is_held_by_its_carriers_alone() {
    let mut k = Bay::serve_world("deck-back-alone", 4, (true, true), &[]);
    k.frame();
    const PLACE: i64 = 1_082;
    let (high, j, dz) = (k.high, k.fed[1], FED_Z[1]);
    k.walk(
        &[
            (0, Bay::at(1_700, dz + 1_500)),
            (1, Bay::at(2_600, dz + 1_500)),
        ],
        "Souls 1 and 2 east of the bay",
    );
    k.walk(
        &[
            (2, Bay::at(FED_PILE + PLACE, dz)),
            (3, Bay::at(FED_PILE - PLACE, dz)),
        ],
        "Souls 3 and 4 to a 2x4's ends",
    );
    let c = k.crew(2, &[3]);
    let got = k.act(2, "part:take", c, j);
    k.ok(got, "a 2x4 taken");
    const FROM: i64 = 2_200;
    k.walk(
        &[
            (3, Bay::at(FROM - PLACE, dz)),
            (2, Bay::at(FROM + PLACE, dz)),
        ],
        "the 2x4 carried to where it is fed from",
    );
    k.walk(
        &[(1, Bay::at(2_600, dz + 600))],
        "Soul 2 beside the 2x4's third grip",
    );
    k.apart(1, c);
    let put = BTreeMap::from([
        (1, k.bay.to_value()),
        (2, Value::Uint(k.slots["j2"])),
        (4, Value::Array(high.iter().map(|h| h.to_value()).collect())),
    ]);
    k.hands[2].send("part:put", c, put);
    std::thread::sleep(Duration::from_secs(1));
    k.walk(
        &[(0, Bay::at(1_700, dz))],
        "Soul 1 steps in the walker's way",
    );
    let got = socket_end(&mut k.hands[2].s);
    println!("the put ends {got:?}");
    assert_eq!(got.kind, 2, "Soul 1 stands in the walker's way");
    // The way back takes as long as the way there.
    std::thread::sleep(Duration::from_secs(10));
    assert_eq!(where_is(&k.w, j).0, Some(c), "it rides its crew");
    let [helper, a, b] = [1, 2, 3].map(|n| body_of(&k.w, k.w.souls[n]));
    let said = holders_said(&k.w, c);
    println!("held by, word by word: {said:?}");
    assert!(
        said.iter().any(|h| h.contains(&helper)),
        "Soul 2 held it on the way"
    );
    let mut last = said.last().unwrap().clone();
    last.sort();
    let mut crew = [a, b];
    crew.sort();
    assert_eq!(last, crew, "its carriers hold it again, and nobody else");
    k.leave(1, c);
    k.walk(&[(1, Bay::at(2_600, dz + 1_500))], "Soul 2 walks off");
    k.leave(3, c);
    k.leave(2, c);
}

/// FOR-FABLE 6, in a served world by Souls' intents, each on its own connection: a 2x4 brought into a standing bay.
///
/// - the bay's two 12 ft frames stand on their four beams, their holders gone; five 2x4s lie east of it;
/// - two take each 2x4 and carry it toward the bay. A put from 1 m too far off is refused by name, the refusal saying
///   where the crew's node would feed it from and which of the crew is toward the slot;
/// - carried there (the crew in line, the part pointing at its slot), the put is admitted: the part is raised to its
///   slot's height and slid over the near 1.8 m beam onto both. The carrier by the bay never moves and lets go as the
///   part passes on; the one behind walks it in. Every leg is swept by the world before anyone moves
///   (`part.way-blocked` otherwise), so no 2x4 passes through a beam or a frame;
/// - each 2x4 ends in its slot, resting on both 1.8 m beams, and its crew leaves.
#[test]
fn deck_bay_each_joist_is_fed_over_the_near_beam_into_the_standing_bay() {
    let mut k = Bay::serve_fed("deck-bay-fed", 4);
    k.frame();
    // The frame's builders, Souls 1 and 2, stand off west of the bay: the feed's walk beside a part reads the ground
    // and the bay's parts, not bystanders (Soul 1 stood at a 1.8 m beam's end, 0.37 m from where j1's walker ends).
    k.walk(
        &[(0, Bay::at(-4_000, -1_000)), (1, Bay::at(-4_000, 1_000))],
        "Souls 1 and 2 off west of the bay",
    );
    let (high, fed) = (k.high, k.fed.clone());
    // A 2x4's carriers stand 1.082 m from its middle, in line with it.
    const PLACE: i64 = 1_082;
    for (n, (j, slot)) in fed
        .into_iter()
        .zip(["j1", "j2", "j3", "j4", "j5"])
        .enumerate()
    {
        let dz = FED_Z[n];
        k.walk(
            &[
                (2, Bay::at(FED_PILE + PLACE, dz)),
                (3, Bay::at(FED_PILE - PLACE, dz)),
            ],
            "Souls 3 and 4 to a 2x4's ends",
        );
        // Where its carriers stand at rest as they take it, which sets the crew's line (below). Every place this test
        // judges is read at rest from the running world ([`rest`]), never from a log read as an answer comes back: its
        // last rows may not be there yet (#5620).
        let (walker, stepper) = (body_of(&k.w, k.w.souls[2]), body_of(&k.w, k.w.souls[3]));
        let (a, b) = match rest(&k.w, &[walker, stepper])[..] {
            [a, b] => (a, b),
            _ => unreachable!("two places"),
        };
        let c = k.crew(2, &[3]);
        let got = k.act(2, "part:take", c, j);
        k.ok(got, "a 2x4 taken");
        // Carried 1.5 m toward the bay: still too far to feed, and the refusal says where from.
        k.walk(
            &[
                (3, Bay::at(FED_PILE - 1_500 - PLACE, dz)),
                (2, Bay::at(FED_PILE - 1_500 + PLACE, dz)),
            ],
            "the 2x4 carried toward the bay",
        );
        let got = k.put(2, c, slot, Some(&high));
        refused_as(&got, "part.out-of-reach", "a put from too far to feed");
        assert!(
            got.detail.contains("not fed from here: part.out-of-reach")
                && got.detail.contains("back toward its slot"),
            "{slot}: the refusal says how it would be fed: {}",
            got.detail
        );
        let (fx, fz) = named_place(&got.detail, "it would be fed with the crew's node at");
        let (hx, hz) = (fx - testworld::SITE_X, fz - testworld::YARD_Z);
        // In line with its slot: on the crew's line through the slot's middle. The crew's node is turned as its
        // carriers stood at the take (from the one behind to the one in front) and keeps that turn seated, so that is
        // the line it is fed along, not the slot's own. Each carrier's walk to a 2x4's end stops a little off its goal
        // (on main, j2's carriers 45 mm apart across 2.17 m: its feed place 50 mm off the slot's line, 51 in CI), so
        // the slot's line alone is a bound the test does not hold.
        let along = hx * (a.z - b.z) / (a.x - b.x);
        assert!(
            (2_000..=2_400).contains(&hx) && (hz - dz - along).abs() <= 10,
            "{slot}: fed from beside the bay, in line with its slot ({along} mm off it, its crew's line): {}",
            got.detail
        );
        k.walk(
            &[(3, Bay::at(hx - PLACE, hz)), (2, Bay::at(hx + PLACE, hz))],
            "the 2x4 carried to where it is fed from",
        );
        let (by_bay, _) = match rest(&k.w, &[stepper, walker])[..] {
            [a, b] => (a, b),
            _ => unreachable!("two places"),
        };
        let since = body_ticks(&k.w, walker)
            .into_iter()
            .chain(body_ticks(&k.w, stepper))
            .map(|(t, _, _)| t)
            .max()
            .unwrap_or(0);
        // #6152: the crew's node as it is put, held where the 2x4 was taken, off its carriers' middle.
        let node = *node_samples(&k.w, c).last().expect("the crew's node");
        let got = k.put(2, c, slot, Some(&high));
        k.ok(got, slot);
        assert_eq!(joints_at(&k.w, j), 2, "{slot} rests on both 1.8 m beams");
        // Through the whole set-in, tick by tick: the two carriers never within a body's width of each other, and the
        // one by the bay moving at most a walk's tick at a time (a track, never a jump).
        let width = 2 * replica::kinds::sizes::Size::Standard.radius_mm() * 1000;
        let rows = |b: Id| -> BTreeMap<u64, Vec3> {
            body_ticks(&k.w, b)
                .into_iter()
                .filter(|(t, _, _)| *t > since)
                .map(|(t, _, p)| (t, p))
                .collect()
        };
        let (wr, sr) = (rows(walker), rows(stepper));
        let ticks: std::collections::BTreeSet<u64> = wr.keys().chain(sr.keys()).copied().collect();
        let (mut w_at, mut s_at, mut least) = (None, None, i128::MAX);
        let mut prev: Option<(u64, Vec3)> = None;
        for t in &ticks {
            w_at = wr.get(t).copied().or(w_at);
            if let Some(p) = sr.get(t) {
                if let Some((t0, q)) = prev {
                    let moved =
                        (i128::from(p.x - q.x).pow(2) + i128::from(p.z - q.z).pow(2)).isqrt();
                    assert!(
                        moved <= 75_000 * i128::from(t - t0),
                        "{slot}: the carrier by the bay moved {} mm in {} ticks",
                        moved / 1000,
                        t - t0
                    );
                }
                prev = Some((*t, *p));
                s_at = Some(*p);
            }
            if let (Some(a), Some(b)) = (w_at, s_at) {
                least = least
                    .min((i128::from(a.x - b.x).pow(2) + i128::from(a.z - b.z).pow(2)).isqrt());
            }
        }
        println!(
            "{slot}: the carriers at least {} mm apart over {} ticks",
            least / 1000,
            ticks.len()
        );
        assert!(
            least > i128::from(width),
            "{slot}: the carriers came {} mm apart",
            least / 1000
        );
        // E102 (found on #5386): the carrier by the bay fed it from where it stood, then, once it let go, stepped
        // 0.6 m off the 2x4's line (about z: the slot lies along x) before the one behind came near.
        let (after, behind) = match rest(&k.w, &[stepper, walker])[..] {
            [a, b] => (a, b),
            _ => unreachable!("two places"),
        };
        let aside = (after.z - by_bay.z).abs();
        // Square to the line the 2x4 is slid along: from the crew's node as it is put (held off its carriers' middle
        // where the 2x4 was taken, #6152) to the slot's middle (`assembly::step_asides`). That line is turned by how
        // the carriers stood, so a 0.6 m step square to it drifts along x by up to 20 mm (CI); on the test farm the
        // step's part along the line was 0 um in each of 50 joists, under load and alone, so this is a bound of
        // rounding.
        let mid = Bay::at(0, dz);
        let (lx, lz) = (
            i128::from(mid.x) - i128::from(node.x),
            i128::from(mid.z) - i128::from(node.z),
        );
        let along = (i128::from(after.x - by_bay.x) * lx + i128::from(after.z - by_bay.z) * lz)
            / (lx * lx + lz * lz).isqrt().max(1);
        assert!(
            along.abs() <= 1_000 && (560_000..=640_000).contains(&aside),
            "{slot}: the carrier by the bay stepped 0.6 m off the line from where it stood, square to it ({along} um \
             along it): {after:?} from {by_bay:?}"
        );
        let want = Bay::at(PLACE, hz);
        assert!(
            (behind.x - want.x).abs() <= 60_000 && (behind.z - want.z).abs() <= 60_000,
            "{slot}: the carrier behind walked it in to its end: {behind:?}"
        );
        // No two bodies end within a body's width of each other (a standard body: 280 mm radius).
        let width = 2 * replica::kinds::sizes::Size::Standard.radius_mm() * 1000;
        let bodies: Vec<Id> = k.w.souls.iter().map(|s| body_of(&k.w, *s)).collect();
        let at = rest(&k.w, &bodies);
        for (i, a) in at.iter().enumerate() {
            for (j, b) in at.iter().enumerate().skip(i + 1) {
                let apart = (i128::from(a.x - b.x).pow(2) + i128::from(a.z - b.z).pow(2)).isqrt();
                assert!(
                    apart > i128::from(width),
                    "{slot}: Souls {} and {} end {} mm apart",
                    i + 1,
                    j + 1,
                    apart / 1000
                );
            }
        }
        k.leave(2, c);
        k.leave(3, c);
    }
}

/// Where crew node `node`'s motion samples put it, in order (its set-in track and way back write one a tick).
pub(super) fn node_samples(w: &Seeded, node: Id) -> Vec<Vec3> {
    use replica::effects::{Body, Change};
    logged(w)
        .iter()
        .flat_map(|p| p.effects.iter())
        .flat_map(|e| match &e.body {
            Body::Changes(cs) => cs
                .iter()
                .filter_map(|c| match &c.change {
                    Change::Motion(h) if h.node == node => Some(h.pose.position),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        })
        .collect()
}

/// FOR-FABLE 6, review of #5386, bound while loaded (#5373): a carrier by the bay cannot walk off a fed set-in.
///
/// - the bay stands; two carry the first 2x4 to where the world says it is fed from and put it;
/// - once the 2x4 is sliding over the near beam, the carrier by the bay asks to walk off: refused `in-a-crew` (before
///   #5373 the walk was taken and stopped the set-in by name, `part.grip-out-of-reach`; a stop now comes only from a
///   carrier the world finds out of reach, and its way back is the engine's, `crate::assembly`);
/// - the 2x4 is seated, its node's samples on the rise's vertical line or level at the slot's height, never across.
#[test]
fn deck_bay_a_walk_off_a_fed_joist_is_refused_and_it_goes_in_on_its_two_legs() {
    let mut k = Bay::serve_fed("deck-bay-fed-stop", 4);
    k.frame();
    // Keep the frame builders clear of the feed approach, as in the test above.
    k.walk(
        &[(0, Bay::at(-4_000, -1_000)), (1, Bay::at(-4_000, 1_000))],
        "Souls 1 and 2 off west of the bay",
    );
    let (high, j, dz) = (k.high, k.fed[0], FED_Z[0]);
    const PLACE: i64 = 1_082;
    k.walk(
        &[
            (2, Bay::at(FED_PILE + PLACE, dz)),
            (3, Bay::at(FED_PILE - PLACE, dz)),
        ],
        "Souls 3 and 4 to a 2x4's ends",
    );
    let c = k.crew(2, &[3]);
    let got = k.act(2, "part:take", c, j);
    k.ok(got, "a 2x4 taken");
    k.walk(
        &[
            (3, Bay::at(FED_PILE - 1_500 - PLACE, dz)),
            (2, Bay::at(FED_PILE - 1_500 + PLACE, dz)),
        ],
        "the 2x4 carried toward the bay",
    );
    let got = k.put(2, c, "j1", Some(&high));
    refused_as(&got, "part.out-of-reach", "a put from too far to feed");
    let (fx, fz) = named_place(&got.detail, "it would be fed with the crew's node at");
    let (hx, hz) = (fx - testworld::SITE_X, fz - testworld::YARD_Z);
    k.walk(
        &[(3, Bay::at(hx - PLACE, hz)), (2, Bay::at(hx + PLACE, hz))],
        "the 2x4 carried to where it is fed from",
    );
    // As in the feed test above, read the completed carrier positions before
    // judging the load's feed origin. A successful walk alone need not reach its goal.
    rest(
        &k.w,
        &[body_of(&k.w, k.w.souls[2]), body_of(&k.w, k.w.souls[3])],
    );
    let n0 = node_samples(&k.w, c).len();
    let p = BTreeMap::from([
        (1, k.bay.to_value()),
        (2, Value::Uint(k.slots["j1"])),
        (4, Value::Array(high.iter().map(|i| i.to_value()).collect())),
    ]);
    k.hands[2].send("part:put", c, p);
    // Once the node moves along the ground (its slide), the carrier by the bay walks off.
    let t0 = std::time::Instant::now();
    loop {
        let s = node_samples(&k.w, c);
        if let Some(first) = s.get(n0)
            && s[n0..].iter().any(|p| (p.x - first.x).abs() > 100_000)
        {
            break;
        }
        assert!(t0.elapsed() < Duration::from_secs(20), "the 2x4 slides");
        std::thread::sleep(Duration::from_millis(50));
    }
    k.hands[3].walk_to(k.w.ground, Bay::at(hx - PLACE + 600, hz - 2_000));
    let off = socket_end(&mut k.hands[3].s);
    refused_as(&off, "in-a-crew", "the carrier by the bay asks to walk off");
    let got = socket_end(&mut k.hands[2].s);
    k.ok(got, "j1 fed in");
    assert_eq!(joints_at(&k.w, j), 2, "j1 rests on both 1.8 m beams");
    // The world's set-in track starts where the carry's last sample left the node (the samples before it are the
    // carry's own, at its height, as it settles in the crew's last steps): its first sample above that height is the
    // rise's, so the rise's line is the sample before it.
    let all = node_samples(&k.w, c)[n0..].to_vec();
    let base = all
        .windows(2)
        .position(|w| w[1].y > w[0].y)
        .expect("the 2x4 is raised");
    assert!(
        all[..base].iter().all(|p| p.y == all[base].y
            && (p.x - all[base].x).abs().max((p.z - all[base].z).abs()) <= 300_000),
        "before the rise, the node is carried at one height, within 0.3 m of where it rises: {:?}",
        &all[..=base]
    );
    let s = all[base..].to_vec();
    let (start, top) = (s[0], s.iter().map(|p| p.y).max().unwrap());
    let off = |p: &Vec3| (p.x - start.x).abs().max((p.z - start.z).abs());
    let slid = s.iter().filter(|p| off(p) > 1_000).count();
    println!(
        "{} carry samples, then {} on the set-in's track, {slid} off its rise's line; at most {} mm along the ground, {} mm up",
        base,
        s.len(),
        s.iter().map(off).max().unwrap() / 1000,
        top / 1000
    );
    assert!(slid > 0, "slid");
    for p in &s {
        assert!(
            off(p) <= 1_000 || (p.y - top).abs() <= 1_000,
            "the node is on its rise's line or level at the slot's height: {p:?}"
        );
    }
}

/// Racks T9, the brief's task 3, in a served world by Souls' intents, each on its own connection:
///
/// - the bay's frames stand on four beams; three 2x4s rest on the 1.8 m beams and two plywood sheets on them, seated
///   at 1.8 m, each sheet a floor at its top, 2.01 m up;
/// - two take the stair flight (one part: its treads are part of it) and seat it in the bay's `stair` slot, its top at
///   the first sheet's edge, hooked onto a 2x4: the declared way up;
/// - a fifth Soul walks from the open ground up the flight onto the first sheet and across to the second: its body rows
///   end on each sheet's floor, at its top;
/// - a crew unseating the sheet under it is refused `part.stood-on`, naming the body and the next step (#8774);
/// - the Soul walks down to the ground, and the sheet comes out.
#[test]
fn deck_bay_two_sheets_seated_at_1_8_m_a_soul_walks_up_the_stair_and_across_both() {
    let mut k = Bay::serve("deck-bay", 5);
    k.frame();
    k.deck();
    let g = k.w.ground;
    let (flight, decks, sheets) = (k.flight, k.decks, k.sheets);

    // The flight: Souls 1 and 2 at its ends (its grips 1 m from its middle, 0.35 m beyond), set in the stair slot
    // 0.8 m east of where it stands, hooked onto j2.
    let (fx, fz) = (STAIR_AT[0] - FLIGHT_OFF, STAIR_AT[1]);
    k.walk(
        &[(0, Bay::at(fx - 1_350, fz)), (1, Bay::at(fx + 1_350, fz))],
        "Souls 1 and 2 to the flight's ends",
    );
    let c = k.crew(0, &[1]);
    let got = k.act(0, "part:take", c, flight);
    k.ok(got, "Souls 1 and 2 take the flight");
    let got = k.put(0, c, "stair", Some(&[k.joists[0]]));
    k.ok(got, "the flight in the stair slot, hooked onto j2");
    assert_eq!(where_is(&k.w, flight).0, Some(k.bay), "the flight seated");
    k.leave(0, c);
    k.leave(1, c);
    k.walk(
        &[(0, Bay::at(-5_000, -3_500)), (1, Bay::at(-6_000, -3_500))],
        "Souls 1 and 2 step away",
    );

    // Soul 5 walks up onto the first sheet, then across onto the second.
    k.walk(
        &[(4, Bay::at(-4_500, STAIR_AT[1]))],
        "Soul 5 to the flight's foot",
    );
    let walker = body_of(&k.w, k.w.souls[4]);
    // The served tree's geometry, read afresh: a body stands on the first sheet's top.
    assert!(
        k.fresh(decks[0], v3(0, 19_000, 0)).is_some(),
        "a town built afresh from the served tree stands a body on the deck"
    );
    let up = |k: &mut Bay, node: Id, p: Vec3, what: &str| {
        let to = BTreeMap::from([(1, Value::Array(vec![int(p.x), int(p.y), int(p.z)]))]);
        k.hands[4].send("eden:walk", node, to);
        let got = socket_end(&mut k.hands[4].s);
        println!("{what}: {got:?}");
        if got.kind != 1 {
            for l in k._s.lines.try_iter().filter(|l| l.starts_with("worldd:")) {
                println!("  {l}");
            }
        }
        assert_eq!(got.kind, 1, "{what}");
        let at = body_on(&k.w, walker);
        println!("{what}: the body on {} at {:?}", show(at.0), at.1);
        at
    };
    // Past the stair's top, more than 0.7 m in from the deck's edge: no stopping on a stair.
    let (on, at) = up(
        &mut k,
        decks[0],
        v3(400_000, 19_000, 0),
        "Soul 5 up onto the first sheet",
    );
    assert_eq!((on, at.y), (decks[0], 19_000), "on the first sheet's top");
    assert!(at.x > 0, "past the stair's top: {at:?}");
    let (on, at) = up(
        &mut k,
        decks[1],
        v3(400_000, 19_000, 100_000),
        "Soul 5 across to the second sheet",
    );
    assert_eq!((on, at.y), (decks[1], 19_000), "on the second sheet's top");

    // Nothing under it leaves.
    let under = {
        k.walk(
            &[
                (2, Bay::at(-1_264, SHEETS_Z[1])),
                (3, Bay::at(1_264, SHEETS_Z[1])),
            ],
            "Souls 3 and 4 under the second sheet's ends",
        );
        k.crew(2, &[3])
    };
    let got = k.act(2, "part:unseat", under, sheets[1]);
    refused_as(
        &got,
        "part.stood-on",
        "the second sheet out from under Soul 5",
    );
    assert!(
        got.detail.contains(&show(walker)),
        "names the body: {got:?}"
    );
    // #8774: and says what to do.
    assert!(
        got.detail
            .ends_with("; next: ask again once nothing is on it"),
        "the next step: {got:?}"
    );
    assert_eq!(where_is(&k.w, sheets[1]).0, Some(k.bay), "the sheet stays");
    assert_eq!(body_on(&k.w, walker).0, decks[1], "the body where it was");

    // Down again, and the sheet comes out.
    let (on, at) = up(
        &mut k,
        g,
        Bay::at(-5_000, 3_000),
        "Soul 5 down to the ground",
    );
    assert_eq!((on, at.y), (g, 0), "on the open ground");
    let got = k.act(2, "part:unseat", under, sheets[1]);
    k.ok(got, "the second sheet out, nobody on it");
    assert_eq!(
        where_is(&k.w, sheets[1]).0,
        Some(under),
        "the sheet rides its crew"
    );
}

/// Where body `body`'s rows put it, from row `from` on: each row's tick, the node it was on, and its place in the
/// bay's frame (µm from the bay's middle).
fn rows_in_bay(k: &Bay, body: Id, from: usize) -> Vec<(u64, Id, Vec3)> {
    let (copy, _) = served_copy(&k.w);
    let t = copy.tree();
    let gh = t.handle(k.w.ground).unwrap();
    let o = sim::ground::scene::xform_to(t, t.handle(k.bay).unwrap(), gh)
        .unwrap()
        .pos;
    body_ticks(&k.w, body)[from..]
        .iter()
        .map(|&(tick, node, p)| {
            let w = sim::ground::scene::xform_to(t, t.handle(node).unwrap(), gh)
                .unwrap()
                .point(p)
                .unwrap();
            (tick, node, v3(w.x - o.x, w.y - o.y, w.z - o.z))
        })
        .collect()
}

/// N14 (28 Nov), in a served world by Souls' intents: a Soul climbs a frame of the built deck bay up its rungs onto
/// the deck, never through the air.
///
/// - the bay's frames stand on four beams, three 2x4s rest on the 1.8 m beams and two sheets on them, the deck 2.01 m
///   up. A frame's kind declares a ladder up each face to the 1.8 m beam level and no floor of its own to stand on;
/// - a fifth Soul outside frame 1 (the bay's -z end) walks to a point on the first sheet's deck: its way is frame 1's
///   outer ladder. Every row on the way up is on the ladder's line: 0.37 m in front of the frame's rung plane (its
///   foot, 0.33 m out from its face), between its posts, rising straight up, none a jump; at the beam level it steps in
///   across the frame onto the deck, and stands there at the deck's height. No row stands it anywhere off the deck;
/// - it climbs down, and the walk ends on the open ground.
#[test]
fn deck_bay_a_soul_climbs_a_frame_up_its_rungs_onto_the_deck() {
    let mut k = Bay::serve("deck-climb", 5);
    k.frame();
    k.deck();
    let g = k.w.ground;
    let deck = k.decks[0];
    k.walk(&[(4, Bay::at(0, -3_900))], "Soul 5 outside frame 1");
    let walker = body_of(&k.w, k.w.souls[4]);
    let before = body_ticks(&k.w, walker).len();
    // On the first sheet's deck (s1, 0.612 m north of the bay's middle in -z, 1.219 m deep), 0.3 m in from its north
    // edge, over the ladder's line.
    let to = BTreeMap::from([(1, Value::Array(vec![int(0), int(19_000), int(-288_000)]))]);
    k.hands[4].send("eden:walk", deck, to);
    let got = socket_end(&mut k.hands[4].s);
    k.ok(got, "Soul 5 climbs frame 1 onto the deck");
    let rows = rows_in_bay(&k, walker, before);
    for r in &rows {
        println!(
            "climb row: tick {} on {} at {:?} mm",
            r.0,
            show(r.1),
            [r.2.x / 1000, r.2.y / 1000, r.2.z / 1000]
        );
    }
    let (_, on, at) = *rows.last().expect("rows");
    assert_eq!((on, at.y), (deck, 2_010_000), "on the deck, at its top");
    // The ladder's line: frame 1's outer face is 38 mm out from its rung plane (z -1448 in the bay), its foot 330 mm
    // further; its posts' inner faces 534 mm either side of its middle.
    let line_z = -1_448_000 - 38_000 - 330_000;
    let rising: Vec<_> = rows
        .iter()
        .filter(|r| r.2.y > 0 && r.2.y < 1_800_000)
        .collect();
    assert!(rising.len() > 10, "rows on the rungs: {}", rising.len());
    for r in &rising {
        assert!(
            (r.2.z - line_z).abs() <= 30_000 && r.2.x.abs() <= 534_000,
            "on the rung line, between the posts: {r:?}"
        );
    }
    for w in rows.windows(2) {
        assert!((w[1].2.y - w[0].2.y).abs() <= 70_000, "no jump: {w:?}");
    }
    // Past the frame's outer face it is at the deck's height, stepping across onto it: never up through its edge.
    for r in rows
        .iter()
        .filter(|r| r.2.y > 0 && r.2.z > -1_448_000 - 38_000)
    {
        assert!(
            r.2.y >= 2_009_000,
            "across the frame at the deck's height: {r:?}"
        );
    }
    // Up off the ground, a row is on the rung line, stepping in from it at the top, or on the deck: never beside the
    // frame on nothing.
    for r in rows.iter().filter(|r| r.2.y > 0) {
        assert!(
            r.1 == deck || r.2.z >= line_z - 30_000,
            "up off the ground only on the ladder or the deck: {r:?}"
        );
    }

    // Down again.
    let down = Bay::at(0, -3_900);
    let to = BTreeMap::from([(1, Value::Array(vec![int(down.x), int(0), int(down.z)]))]);
    k.hands[4].send("eden:walk", g, to);
    let got = socket_end(&mut k.hands[4].s);
    k.ok(got, "the climb down ends on the ground");
    assert_eq!(body_on(&k.w, walker).0, g, "on the open ground");
}

/// Every motion sample written on body `body`'s node, in order: when, the node its frame is, its place there, its
/// velocity and its support.
fn samples_of(w: &Seeded, body: Id) -> Vec<(i64, Id, Vec3, Vec3, replica::pose::Support)> {
    use replica::effects::{Body, Change};
    let mut out = Vec::new();
    for p in logged(w) {
        for e in &p.effects {
            if let Body::Changes(cs) = &e.body {
                for c in cs {
                    if let Change::Motion(h) = &c.change
                        && h.node == body
                    {
                        out.push((
                            h.at,
                            h.pose.frame.node,
                            h.pose.position,
                            h.linear,
                            h.pose.support,
                        ));
                    }
                }
            }
        }
    }
    out
}

/// FOR-FABLE 8: a body walking up the stair flight (a track across its link) writes its place as it goes, as a walk
/// does: a body row every tick it moves on the track, with the link it is on and how far along it, and motion samples
/// on its node all the way up, so the page draws it moving up the flight.
#[test]
fn deck_bay_a_soul_walking_up_the_stair_writes_its_place_every_tick_on_the_flight() {
    let mut k = Bay::serve("deck-rows", 5);
    k.frame();
    k.deck();
    let (flight, decks) = (k.flight, k.decks);
    let (fx, fz) = (STAIR_AT[0] - FLIGHT_OFF, STAIR_AT[1]);
    k.walk(
        &[(0, Bay::at(fx - 1_350, fz)), (1, Bay::at(fx + 1_350, fz))],
        "Souls 1 and 2 to the flight's ends",
    );
    let c = k.crew(0, &[1]);
    let got = k.act(0, "part:take", c, flight);
    k.ok(got, "Souls 1 and 2 take the flight");
    let got = k.put(0, c, "stair", Some(&[k.joists[0]]));
    k.ok(got, "the flight in the stair slot, hooked onto j2");
    k.leave(0, c);
    k.leave(1, c);
    k.walk(
        &[(0, Bay::at(-5_000, -3_500)), (1, Bay::at(-6_000, -3_500))],
        "Souls 1 and 2 step away",
    );
    k.walk(
        &[(4, Bay::at(-4_500, STAIR_AT[1]))],
        "Soul 5 to the flight's foot",
    );
    let walker = body_of(&k.w, k.w.souls[4]);
    let (rows0, samples0) = (
        body_ticks(&k.w, walker).len(),
        samples_of(&k.w, walker).len(),
    );
    let to = BTreeMap::from([(1, Value::Array(vec![int(400_000), int(19_000), int(0)]))]);
    k.hands[4].send("eden:walk", decks[0], to);
    let got = socket_end(&mut k.hands[4].s);
    k.ok(got, "Soul 5 up onto the first sheet");
    let rows = body_ticks(&k.w, walker);
    let samples = samples_of(&k.w, walker);
    println!("the walk's body rows (tick, node, place):");
    for r in &rows[rows0..] {
        println!("  {} {} {:?}", r.0, show(r.1), r.2);
    }
    println!("the walk's motion samples (µs, node, place, velocity, support):");
    for s in &samples[samples0..] {
        println!("  {} {} {:?} {:?} {:?}", s.0, show(s.1), s.2, s.3, s.4);
    }
    // On the flight: its rows on the link, each with the tick, its place, the link and how far along it.
    let mut on: Vec<(u64, Vec3, Id, u32)> = Vec::new();
    // Every part, those with no effect too (a tick where only the climber moved writes rows alone).
    for r in sim::log::recover(&std::fs::read(k.w.dir.join("log")).unwrap())
        .unwrap()
        .records
    {
        if sim::recorder::is_input(&r) {
            continue;
        }
        let p = replica::effects::Part::read(&r).unwrap();
        let Some(Value::Uint(t)) = p.rest.get(&answers::TICK) else {
            continue;
        };
        if let Some(Value::Array(rows)) = p.rest.get(&answers::BODIES) {
            for r in rows {
                if let (Some((b, pose, _)), Some((l, along))) =
                    (worldd::bodies::read_row(r), worldd::bodies::read_link(r))
                    && b == walker
                {
                    on.push((*t, pose.position, l, along));
                }
            }
        }
    }
    println!(
        "{} rows on the link, along {:?} .. {:?}",
        on.len(),
        on.first().map(|r| r.3),
        on.last().map(|r| r.3)
    );
    assert!(
        on.len() >= 20,
        "a row every tick on the flight: {}",
        on.len()
    );
    assert!(on.iter().all(|r| r.2 == on[0].2), "one link");
    for w in on.windows(2) {
        assert_eq!(w[1].0, w[0].0 + 1, "one a tick: {w:?}");
        assert!(w[1].1.y >= w[0].1.y, "rising: {w:?}");
        assert!(
            w[1].1.y - w[0].1.y <= 70_000,
            "no jump between ticks: {w:?}"
        );
        assert!(w[1].3 >= w[0].3, "on along it: {w:?}");
    }
    assert!(
        on.last().unwrap().3 >= 950_000,
        "to its end: {:?}",
        on.last()
    );
    assert!(
        on.last().unwrap().1.y >= 1_900_000,
        "up to the deck: {:?}",
        on.last()
    );
    // Then off the link, on the deck.
    let last = on.last().unwrap().0;
    assert!(
        rows[rows0..].iter().any(|r| r.0 > last && r.1 == decks[0]),
        "its next row on the deck"
    );
    // The node's motion samples on the flight rise with it, as a walk's do, at least one every 200 ms.
    let up: Vec<_> = samples[samples0..]
        .iter()
        .filter(|s| s.1 == k.w.ground && s.2.y > 0)
        .collect();
    assert!(up.len() >= 8, "motion samples up the flight: {}", up.len());
    assert!(
        up.windows(2)
            .all(|w| w[1].2.y >= w[0].2.y && w[1].0 - w[0].0 <= 200_000),
        "rising, one every 200 ms"
    );
}

/// Where body `body` stands in the open ground's frame (µm), from its last body row.
fn body_in_ground(w: &Seeded, body: Id) -> Vec3 {
    let (node, at) = body_on(w, body);
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    sim::ground::scene::xform_to(t, t.handle(node).unwrap(), t.handle(w.ground).unwrap())
        .unwrap()
        .point(at)
        .unwrap()
}

/// FOR-FABLE 14, a walk to a point on the ground (`walk x,z` in the client: `eden:walk` on the open ground with the
/// point, its height not read), in a served world by a Soul's intents:
///
/// - Soul 5 climbs frame 1 onto the built deck (N14: a frame has no standing place of its own);
/// - sent to the point on the plan where it stands, it stays on the deck: the deck is the ground there nearest its
///   own level, not the open ground 2 m below;
/// - sent to a point on the open ground 2 m out from the frame's foot, it climbs down by the ordinary planner and
///   ends there, on the open ground;
/// - sent to a point with no ground under it (far off the world's ground), it is refused `walk.no-ground-there`,
///   which says so, and stays where it is.
#[test]
fn deck_bay_a_soul_on_the_deck_walks_to_a_point_on_the_ground_2_m_from_a_frames_foot() {
    let mut k = Bay::serve("deck-walk-point", 5);
    k.frame();
    k.deck();
    let g = k.w.ground;
    let deck = k.decks[0];
    k.walk(&[(4, Bay::at(0, -3_200))], "Soul 5 outside frame 1");
    let walker = body_of(&k.w, k.w.souls[4]);
    let up = BTreeMap::from([(1, Value::Array(vec![int(0), int(19_000), int(-288_000)]))]);
    k.hands[4].send("eden:walk", deck, up);
    let got = socket_end(&mut k.hands[4].s);
    k.ok(got, "Soul 5 climbs frame 1 onto the deck");
    assert_eq!(body_on(&k.w, walker).0, deck, "on the deck");

    // The point on the plan where it stands: the deck is the level there nearest its own.
    let here = body_in_ground(&k.w, walker);
    let to = |p: Vec3| BTreeMap::from([(1, Value::Array(vec![int(p.x), int(0), int(p.z)]))]);
    k.hands[4].send("eden:walk", g, to(here));
    let got = socket_end(&mut k.hands[4].s);
    k.ok(got, "Soul 5 sent to the point under it");
    let (on, at) = body_on(&k.w, walker);
    assert_eq!((on, at.y), (deck, 19_000), "it stays up, on the deck");

    // Down to a point on the open ground 2 m out from the frame's foot (frame 1 stands at the bay's -z end).
    let foot = Bay::at(0, -1_448 - 2_000);
    k.hands[4].send("eden:walk", g, to(foot));
    let got = socket_end(&mut k.hands[4].s);
    k.ok(got, "Soul 5 walks down to 2 m from the frame's foot");
    let (on, at) = body_on(&k.w, walker);
    assert_eq!(on, g, "on the open ground");
    let off = (i128::from(at.x - foot.x).pow(2) + i128::from(at.z - foot.z).pow(2)).isqrt();
    println!("ended {off} µm from the point");
    assert!(off <= 400_000, "at the point: {off} µm off it");

    // A point with no ground under it.
    let nowhere = v3(foot.x + 50_000_000_000, 0, foot.z);
    k.hands[4].send("eden:walk", g, to(nowhere));
    let got = socket_end(&mut k.hands[4].s);
    refused_as(
        &got,
        "walk.no-ground-there",
        "Soul 5 sent off the world's ground",
    );
    assert!(
        got.detail.contains("no ground to stand on"),
        "says so: {got:?}"
    );
    assert_eq!(body_on(&k.w, walker).0, g, "it stays where it was");

    // A point 2 m inside the ring's solid middle (`testworld`): refused, naming the nearest point to stand on, which
    // a walk then reaches.
    let solid = v3(
        (testworld::RING_X - testworld::RING_MIDDLE / 2 + 2_000) * 1000,
        0,
        0,
    );
    k.hands[4].send("eden:walk", g, to(solid));
    let got = socket_end(&mut k.hands[4].s);
    refused_as(
        &got,
        "walk.no-ground-there",
        "Soul 5 sent into the ring's solid middle",
    );
    let named = got
        .detail
        .split("the nearest point to stand on: ")
        .nth(1)
        .unwrap_or_else(|| panic!("names the nearest point: {got:?}"));
    let mm = |k: &str| -> i64 {
        named
            .split(k)
            .nth(1)
            .unwrap()
            .split([' ', ';'])
            .next()
            .unwrap()
            .parse()
            .unwrap()
    };
    let near = v3(mm("x=") * 1000, 0, mm("z=") * 1000);
    let off = (i128::from(near.x - solid.x).pow(2) + i128::from(near.z - solid.z).pow(2)).isqrt();
    println!("the nearest point named: {near:?}, {off} µm from the point asked");
    assert!(
        off > 400_000 && off <= 7_000_000,
        "between 0.4 m and 7 m off: {off}"
    );
    k.hands[4].send("eden:walk", g, to(near));
    let got = socket_end(&mut k.hands[4].s);
    k.ok(got, "Soul 5 walks to the point named");
    assert_eq!(body_on(&k.w, walker).0, g, "on the open ground there");
}

#[test]
fn i9361_ordinary() {
    let mut k = Bay::serve_fed("deck-in-restart",if std::env::var_os("VISITOR").is_some(){5}else{4});
    k.frame();
    if std::env::var_os("VISITOR").is_some(){
        k.walk(&[(4,Bay::at(3300,-3500))],"visitor stands clear");
        println!("VISITOR {:?}",body_of(&k.w,k.w.souls[4]));
    }
    let place=std::env::var("PLACE").ok().and_then(|s|s.parse::<i64>().ok()).unwrap_or(1082);
    let (high, j, dz) = (k.high, k.fed[1], FED_Z[1]);
    k.walk(
        &[(0, Bay::at(-4_000*mirror(), -1_000)), (1, Bay::at(-4_000*mirror(), 1_000))],
        "Souls 1 and 2 off west",
    );
    k.walk(
        &[
            (2, Bay::at(mirror()*FED_PILE + place, dz)),
            (3, Bay::at(mirror()*FED_PILE - place, dz)),
        ],
        "Souls 3 and 4 to a 2x4's ends",
    );
    let c = k.crew(2, &[3]);
    let got = k.act(2, "part:take", c, j);
    k.ok(got, "a 2x4 taken");
    let FROM=std::env::var("CASE").unwrap().parse::<i64>().unwrap_or(2300);
    k.walk(
        &[
            (3, Bay::at(mirror()*FROM - place, dz)),
            (2, Bay::at(mirror()*FROM + place, dz)),
        ],
        "the 2x4 carried to where it is fed from",
    );
    let put = BTreeMap::from([
        (1, k.bay.to_value()),
        (2, Value::Uint(k.slots["j2"])),
        (4, Value::Array(high.iter().map(|h| h.to_value()).collect())),
    ]);

    if let Ok(case)=std::env::var("POST") {
        let x=case.parse::<i64>().unwrap();
        let stopped=std::env::var_os("STOP").is_some();
        if stopped{k.walk(&[(0,Bay::at(1020,dz+1970))],"stand nearby");}
        let n=node_samples(&k.w,c).len();
        k.hands[2].send("part:put", c, put.clone());
        for _ in 0..175{
            let rows=node_samples(&k.w,c);
            if rows[n..].iter().any(|p|p.x-testworld::SITE_X*1000<=if stopped {1_150_000}else{1_480_000}){break;}
            pass(&k.w,Duration::from_millis(50));
        }
        if stopped{
            k.hands[0].walk_to(k.w.ground,Bay::at(1020,dz));
            let crossed=socket_end(&mut k.hands[0].s);
            k.ok(crossed,"crossing into the track");
            pass(&k.w,Duration::from_secs(1));
            println!("PAUSE {} {:?}",world_tick(&k.w),node_samples(&k.w,c).last());
        }
        let here=Bay::at(x,dz);
        let mut obstacle=wall(&k.w,here.x,here.z);
        let Op::Place{fields,..}=&mut obstacle else{unreachable!()};
        fields.insert(import_eden::F_SOLIDS,Value::Array(vec![Value::Array([0,0,50,50,0,1903,1990,5,0].map(int).to_vec())]));
        let socket=k.w.dir.with_file_name("s");
        let mut restore=None;
        let edit=if x>=6000{
            let node=high[if x==6000{0}else{1}];
            let (snapshot,_)=served_copy(&k.w);
            let tree=snapshot.tree();
            let value=tree.node(tree.handle(node).unwrap()).unwrap().fields()[&import_eden::F_SOLIDS].clone();
            restore=Some(Op::Set{node:Ref::Node(node),field:import_eden::F_SOLIDS,to:value});
            Op::Set{node:Ref::Node(node),field:import_eden::F_SOLIDS,to:Value::Array(vec![])}
        }else if x>=4000 {Op::Remove{node:Ref::Node(high[if x==4000{0}else{1}])}}else{obstacle};
        let got=super::member_bay::try_edit_from(&k.w,&socket,creator(0xe3),200,&[edit],true);
        println!("SITE {case} tick={} at={:?} {got:?}",world_tick(&k.w),node_samples(&k.w,c).last());
        if x>=4000 && got.kind!=1{return;}
        assert_eq!(got.kind,1);
        let changed_at=world_tick(&k.w);
        let describe=|phase:&str|{
            let (snapshot,_)=served_copy(&k.w);
            let t=snapshot.tree();
            let rows=high.map(|n|t.node(t.handle(n).unwrap()).unwrap().fields().get(&import_eden::F_SOLIDS).map(|v|match v{Value::Array(a)=>a.len(),_=>usize::MAX}));
            let members=t.node(t.handle(c).unwrap()).and_then(|n|replica::activity::Node::from_fields(n.fields()).ok()).map(|m|m.members.len());
            let holds=worldd::engine::holds_on(t,c).map(|g|(g.phase,g.holds.len()));
            let p=node_samples(&k.w,c).last().copied().unwrap();
            let q=[[-914000,-19000],[914000,-19000],[914000,19000],[-914000,19000]].map(|[x,z]|[p.x+x,p.z+z]);
            let f=sim::activity::carry::Fixed::of(t,k.w.ground).unwrap();
            let tops=f.quads.iter().zip(&f.heights).filter(|(r,h)|h[1]==p.y&&sim::activity::carry::overlap(r,&q)).count();
            println!("STOCK {phase} {} {rows:?} {members:?} {holds:?} {p:?} tops={tops}",world_tick(&k.w));
        };
        if x>=6000{describe("admitted");}
        pass(&k.w,Duration::from_millis(1300));
        println!("LATER {} {:?}",world_tick(&k.w),node_samples(&k.w,c).last());
        if std::env::var_os("LIVE").is_some(){
            if stopped{
            k.hands[0].walk_to(k.w.ground,Bay::at(1020,dz+1970));
            let moved=socket_end(&mut k.hands[0].s);
            println!("LIVE EXIT {moved:?}");
            }
            for _ in 0..24{
                if x>=6000{describe("active");}
                pass(&k.w,Duration::from_millis(50));
            }
            pass(&k.w,Duration::from_secs(12));
            let mut initial=true;
            for part in logged_all(&k.w) {
                let Some(Value::Uint(t))=part.rest.get(&answers::TICK) else{continue};
                if (*t as i64)<changed_at{continue;}
                for e in &part.effects{
                    for ev in e.events.iter().flatten(){
                        if ev.name.as_str()=="souls:carry-grips"{
                            let g=sim::activity::carry::grips::Holds::read(&Value::Map(ev.fields.clone())).unwrap();
                            println!("LIVE HANDS {t} {} {} {} {:?}",g.phase,g.holds.len(),g.since,g.until);
                        }
                    }
                    if let replica::effects::Body::Changes(cs)=&e.body{
                        for row in cs{
                            if let replica::effects::Change::Motion(m)=&row.change && m.node==c && initial && m.pose.position.x!=66066180{
                                println!("LIVE FIRST {t} {:?}",m.pose.position);initial=false;
                            }
                        }
                    }
                }
            }
            println!("LIVE END {} {:?}",world_tick(&k.w),where_is(&k.w,j));
            return;
        }
        replay_case(&mut k,c,j,restore.or_else(||got.names.get(&1).map(|id|Op::Remove{node:Ref::Node(*id)})));
        return;
    }
    if let Ok(which)=std::env::var("BLOCK") {
        let before=which=="first";
        let x=if before{1250}else{1020};
        let z=if before{dz-2000}else{dz+1970};
        k.walk(&[(0,Bay::at(x,z))],"stand nearby");
        let n=node_samples(&k.w,c).len();
        k.hands[2].send("part:put", c, put.clone());
        let start=std::time::Instant::now();
        let gate=if before{2_240_000}else{1_150_000};
        loop{
            let rows=node_samples(&k.w,c);
            if rows[n..].iter().any(|p|p.x-testworld::SITE_X*1000<=gate){break;}
            if start.elapsed()>Duration::from_secs(15){measure(&k.w,c);panic!("no slide {gate}");}
            pass(&k.w,Duration::from_millis(50));
        }
        let wanted=Bay::at(x,if before{dz-850}else{dz});
        k.hands[0].walk_to(k.w.ground,wanted);
        let passed=socket_end(&mut k.hands[0].s);
        let last=body_on(&k.w,body_of(&k.w,k.w.souls[0]));
        println!("TRAFFIC {which} placed={passed:?} actual={last:?}");
        pass(&k.w,Duration::from_millis(400));
        k.walk(&[(0,Bay::at(x,z))],"clear");
        let got=socket_end(&mut k.hands[2].s);
        println!("BLOCKED {which} {got:?}");
        assert_eq!(got.kind,2);
        assert_eq!(got.reason,"part.way-blocked");
        pass(&k.w,Duration::from_secs(12));
        measure(&k.w,c);
        assert_eq!(where_is(&k.w,j).0,Some(c));
        let got=k.hands[2].act("part:put",c,put);
        println!("RETRY {which} {got:?}");
        k.ok(got,"recovered");
        assert_eq!(joints_at(&k.w,j),2);
        return;
    }
    let mut got=k.hands[2].act("part:put",c,put.clone());
    println!("TRIED {FROM} {got:?}");
    if FROM!=2300 {
        if got.kind!=1 {
            assert_eq!(where_is(&k.w,j).0,Some(c));
            k.walk(&[(3,Bay::at(2300-place,dz)),(2,Bay::at(2300+place,dz))],"closer");
            got=k.hands[2].act("part:put",c,put);
            println!("RETRY {FROM} {got:?}");
            k.ok(got,"the retry");assert_eq!(joints_at(&k.w,j),2);
        }
        return;
    }
    k.ok(got,"the joist seated");
    replay(&mut k,c,j);
}

fn mirror()->i64 { if std::env::var("CASE").as_deref()==Ok("west") {-1} else {1} }

pub(super) fn measure(w:&Seeded,crew:Id){
    use replica::effects::{Body, Change};
    use sim::activity::carry::grips::{GRIPS,Holds};
    let mut places=BTreeMap::new();
    let mut notes=BTreeMap::new();
    for p in logged_all(w) {
        let Some(Value::Uint(t))=p.rest.get(&answers::TICK) else { continue };
        let row=notes.entry(*t).or_insert((None,None,BTreeMap::new()));
        if let Some(Value::Array(rows))=p.rest.get(&answers::BODIES) {
            for (b,pose,_) in rows.iter().filter_map(worldd::bodies::read_row) {
                row.2.insert(b,(pose.frame.node,pose.position));
            }
        }
        for e in &p.effects {
            for ev in e.events.iter().flatten(){
                if ev.name.as_str()==GRIPS && ev.fields.get(&1)==Some(&crew.to_value()) && let Some(h)=Holds::read(&Value::Map(ev.fields.clone())){
                    println!("WORD {} {:?}",t,h);
                    row.0=Some(h);
                }
            }
            if let Body::Changes(cs)=&e.body{
                for c in cs{
                    if let Change::Motion(h)=&c.change && h.node==crew{
                        row.1=Some((h.pose.position,h.pose.orientation));
                    }
                }
            }
        }
    }
    let mut holds=None;
    let (copy,_)=served_copy(w); let tree=copy.tree();
    let text=std::fs::read_to_string(fixtures().join("test_two_by_four.json")).unwrap();
    let grips=sim::activity::carry::grips::grips_of(&replica::rules::json::parse(&text).unwrap()).unwrap();
    let(mut far,mut model,mut handmax,mut count,mut display)=(0,0,0,0,0);
    let mut pose=None;
    for (t,(g,p,bs)) in notes{
        places.extend(bs);
        if g.is_some(){holds=g;}
        if p.is_some(){pose=p;}
        if let (Some(h),Some((p,q)))=(&holds,pose) {
            if h.phase=="souls:carry"||h.phase=="souls:return"||h.phase=="souls:supported-feed" {
                let slot=tree.node(tree.handle(h.load).unwrap()).unwrap().place().unwrap();
                assert_eq!(tree.node(tree.handle(h.load).unwrap()).unwrap().parent(),Some(crew));
                for g in &h.holds{
                   let (floor,feet)=places[&g.body];
                   assert_eq!(floor,w.ground);
                   let contact=|v|slot.position.plus(slot.orientation.rotate(v).unwrap()).unwrap();
                   let authored=worldd::assembly::authored_hands(&grips,g);
                   let hands=g.hands.map(contact);
                   let carrier=worldd::assembly::Carrier{body:g.body,feet,reach:sim::slots::standing_reach(sim::slots::STANDARD_BUILD),grip:contact(g.middle()),hands:authored.then_some(hands)};
                   let assess=|grip|{
                      let v=p.plus(q.rotate(grip).unwrap()).unwrap();
                      (i128::from(v.x-feet.x).pow(2)+i128::from(v.z-feet.z).pow(2)).isqrt()
                   };
                   let centre=assess(carrier.grip);
                   if centre>far{far=centre;model=t;}
                   handmax=handmax.max(hands.map(assess).into_iter().max().unwrap());
                   count+=1;
                   assert!(!authored);
                   if worldd::assembly::out_of_reach(&[worldd::assembly::Carrier{hands:Some(hands),..carrier}],(p,q)).is_err(){display+=1;}
                   assert!(worldd::assembly::out_of_reach(&[carrier],(p,q)).is_ok(),"{t} {carrier:?} {p:?}");
                }
            }

            let mut at=String::new();
            for (b,(floor,q)) in &places{
                at+=&format!(" {}:{}:{}:{}:{}:{}",b.counter(),floor.counter(),q.x,q.y,q.z,u8::from(h.of(*b).is_some()));
            }
            println!("AT {t} {} {} {}{at}",p.x,p.y,p.z);
        }
    }
    println!("CHECKED count={count} tick={model} centre={far} hands={handmax} display={display}");
}

#[test]
fn i9361_apart() {
    let (mut k,c,j)=one_apart("deck-interval-apart");
    let high=k.high;
    let got=k.put(2,c,"j2",Some(&high));
    k.ok(got,"the 2x4 fed in");
    replay(&mut k,c,j);
}

fn replay(k:&mut Bay,c:Id,j:Id){replay_case(k,c,j,None)}
fn replay_case(k:&mut Bay,c:Id,j:Id,post:Option<Op>){
    use sim::activity::carry::grips::{GRIPS,Holds};
    use replica::effects::{Body,Change};
    use replica::pose::Quat;
    let site=testworld::SITE_X*1000;
    k.hands.clear();
    k._s.child.kill().unwrap();
    k._s.child.wait().unwrap();
    let w=&k.w;
    let log=w.dir.join("log");
    let bytes=std::fs::read(&log).unwrap();
    let mut at=sim::log::HEADER_LEN;
    let mut windows=BTreeMap::new();
    let mut hands=None;
    let mut sample=None;
    for r in sim::log::recover(&bytes).unwrap().records{
        at+=r.len()+sim::log::HEAD_LEN;
        if sim::recorder::is_input(&r){continue;}
        let p=replica::effects::Part::read(&r).unwrap();
        let Some(Value::Uint(t))=p.rest.get(&answers::TICK) else{continue};
        for e in &p.effects{
            for ev in e.events.iter().flatten(){
                if ev.name.as_str()==GRIPS && ev.fields.get(&1)==Some(&c.to_value()){
                    hands=Holds::read(&Value::Map(ev.fields.clone()));
                }
            }
            if let Body::Changes(cs)=&e.body{
                for row in cs{
                    if let Change::Motion(h)=&row.change && h.node==c{
                        sample=Some((h.pose.position,h.pose.orientation));
                    }
                }
            }
        }
        if let (Some(h),Some((pos,q)))=(&hands,sample) && (h.phase=="souls:supported-feed" || (std::env::var_os("OLDER").is_some() && h.phase=="souls:return")) && h.holds.len()==1 && pos.y==1_902_000{
            windows.insert(*t,(at,pos,q,h.clone()));
        }else{windows.remove(t);}
    }
    if std::env::var_os("STOP").is_some() {
        let tick=world_tick(w);
        windows.retain(|t,_|*t+7>=tick as u64);
    }
    println!("WINDOWS {} {:?}",windows.len(),windows.keys().next());
    assert!(!windows.is_empty());
    let mut failed=vec![];
    let cases=windows.into_iter().collect::<Vec<_>>();
    let stopped=std::env::var_os("STOP").is_some();
    for idx in [if stopped{cases.len()-1}else{0}]{
        let (t,(end,pos,q,h))=cases[idx].clone();
        println!("CUT {t} {h:?}");
        if stopped{
            println!("SAVED {t} {end} {}",bytes.len());
        }else{std::fs::write(&log,&bytes[..end]).unwrap();}
        if std::env::var_os("DIRECT").is_some(){
            for (which,withdraw) in [(2,false),(3,false),(2,true)]{
                restored_departure(w,c,j,(t as i64+1)*TICK_US,which,withdraw);
            }
            return;
        }
        let first=logged_all(w).len();
        let (mut copy,_)=served_copy(w);
        let hand=h.holds[0].clone();
        let (floor,feet)=body_on(w,hand.body);
        assert_eq!(floor,w.ground);
        let up=Vec3::new(0,1_000_000,0);
        assert_eq!(q.rotate(up).unwrap(),up);
        if idx==0{println!("FULL {t} {pos:?} {q:?}");}
        let root=copy.tree();
        let mut f=sim::activity::carry::Fixed::of(root,w.ground).unwrap();
        let x=root.node(root.handle(j).unwrap()).unwrap().place().unwrap();
        let local=x.orientation.rotate(hand.middle()).unwrap();
        let grip=Vec3::new(local.x+x.position.x,local.y+x.position.y,local.z+x.position.z);
        let who=worldd::assembly::Carrier{body:hand.body,feet,reach:sim::slots::standing_reach(sim::slots::STANDARD_BUILD),grip,hands:None};
        let rot=q.rotate(grip).unwrap();
        let measure=|p:Vec3| (i128::from(p.x+rot.x-feet.x).pow(2)+i128::from(p.z+rot.z-feet.z).pow(2)).isqrt();
        let mut max=measure(pos);
        let mut last=pos;
        let path=w.dir.with_file_name(format!("rc{idx}"));
        CLOCKS.lock().unwrap().remove(&w.dir);
        let file=w.dir.with_file_name("clock-step");
        let epoch=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_micros() as i64;
        std::fs::write(&file,((t as i64+1)*TICK_US-epoch).to_string()).unwrap();
        let open=|path:&Path|{
            let server=serve_env(w,path,None,&[("WORLDD_TEST_CLOCK_STEP",file.to_str().unwrap())]);
            server.line("listening ",12);
            server
        };
        let mut server=open(&path);
        let mut retiring=None;
        if let Ok(n)=std::env::var("FORCE") {
            let which=n.parse::<usize>().unwrap();
            let mut hand=Hand::new(&path,w,w.souls[which]);hand.sequence=888;
            hand.send_to("life:leave",None,BTreeMap::new());
            hand.s.set_read_timeout(Some(Duration::from_secs(12))).unwrap();
            let got=socket_end(&mut hand.s);
            println!("FORCE {which} start={t} tick={} {got:?}",world_tick(w));
            assert_eq!(got.kind,1);
            retiring=Some(which);
        }
        let mut pending=None;
        if std::env::var_os("VOLUNTARY").is_some(){
            let mut holder=Hand::new(&path,w,w.souls[2]);holder.sequence=888;
            holder.s.set_read_timeout(Some(Duration::from_secs(12))).unwrap();
            holder.send("activity:leave",c,BTreeMap::new());
            pending=Some(holder);
        }
        if std::env::var_os("STOP").is_some(){
            pass(w,Duration::from_millis(200));
            let mut walker=Hand::new(&path,w,w.souls[0]);walker.sequence=900;walker.s.set_read_timeout(Some(Duration::from_secs(12))).unwrap();
            walker.walk_to(w.ground,Bay::at(1020,FED_Z[1]+1970));
            let moved=socket_end(&mut walker.s);
            println!("CLEAR WALK {moved:?}");assert_eq!(moved.kind,1);
        }
        pass(w,Duration::from_millis(2400));
        let live=where_is(w,j);
        println!("PENDING {idx} tick={} live={live:?} held={} now={:?}",world_tick(w),live.0==Some(c),node_samples(w,c).last());
        if let Some(mut holder)=pending{
            if live.0==Some(c){
                let rm=super::member_bay::try_edit_from(w,&path,creator(0xe3),300,&[post.clone().unwrap()],true);
                println!("CONSENT REOPEN {rm:?}");assert_eq!(rm.kind,1);
                f=sim::activity::carry::Fixed::of(served_copy(w).0.tree(),w.ground).unwrap();
            }
            let answer=socket_end(&mut holder.s);
            println!("CONSENT END {answer:?}");
            assert_eq!(answer.kind,1);
            pass(w,Duration::from_secs(1));
        }else if live.0==Some(c) {
            server.child.kill().unwrap();server.child.wait().unwrap();
            let again=w.dir.with_file_name(format!("rc{idx}b"));
            server=open(&again);
            pass(w,Duration::from_millis(800));
            println!("AGAIN {idx} tick={} held={} now={:?}",world_tick(w),where_is(w,j).0==Some(c),node_samples(w,c).last());
            if let Some(action)=post.clone() {
                let rm=super::member_bay::try_edit_from(w,&again,creator(0xe3),300,&[action],true);
                println!("CLEARED {idx} {rm:?}");
                assert_eq!(rm.kind,1);
                f=sim::activity::carry::Fixed::of(served_copy(w).0.tree(),w.ground).unwrap();
            }
            pass(w,Duration::from_secs(6));
        }
        let cross=|socket:&Path,seq:u64|{
            let b=body_of(w,w.souls[4]);
            let (snapshot,_)=served_copy(w);
            let tree=snapshot.tree();
            let worn=tree.node(tree.handle(b).unwrap()).unwrap().fields().get(&skills::wear::BODY);
            let build=if let Ok(text)=std::fs::read_to_string(w.dir.join("bodies.json")){
                skills::wear::Catalogue::read(&text).unwrap().build_of(worn).unwrap()
            }else{assert!(worn.is_none());skills::wear::DEFAULT};
            println!("START {seq} feet={:?} build={build:?} blocks={}",body_on(w,b).1,sim::ground::blocks(1902000,1991000,false,0));
            let mut walker=Hand::new(socket,w,w.souls[4]);walker.sequence=seq;
            walker.s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
            let aim=Bay::at(std::env::var("TARGET").unwrap().parse::<i64>().unwrap(),FED_Z[1]);
            walker.walk_to(w.ground,aim);
            let reply=socket_end(&mut walker.s);
            let (_,at)=body_on(w,b);
            let (_,_,beam)=where_is(w,j);
            println!("CROSS {seq} {reply:?} to={aim:?} actual={at:?} beam={beam:?} touch={}",(beam.x-at.x).abs()<914000 && (beam.z-at.z).abs()<280000+19000 && at.y+build.height_mm*1000>beam.y);
        };
        if std::env::var_os("VISITOR").is_some(){
            if std::env::var_os("SKIP").is_none(){cross(&path,960);}
        }
        server.child.kill().unwrap();server.child.wait().unwrap();
        for line in server.lines.try_iter(){
            if line.contains("carry.no-clear-ground"){println!("DIAG no-clear-ground");}
        }
        if std::env::var_os("VISITOR").is_some(){
            let path=w.dir.with_file_name("recheck");
            let mut again=open(&path);
            cross(&path,966);
            again.child.kill().unwrap();again.child.wait().unwrap();
        }
        let mut released=false;
        let mut count=0;
        for (i,part) in logged_all(w).iter().skip(first).enumerate(){
            if i<2 || (retiring.is_some() && !part.effects.is_empty()){
                let names=part.effects.iter().flat_map(|e|e.events.iter().flatten()).map(|ev|ev.name.as_str()).collect::<Vec<_>>();
                println!("ACTUAL {idx} {t} {i} {:?} {names:?}",part.rest.get(&answers::TICK));
            }
            if !part.effects.is_empty(){copy.apply(part).unwrap();}
            for e in &part.effects{
                if let Body::Changes(cs)=&e.body{
                    for row in cs{
                        if let Change::Motion(m)=&row.change && m.node==c{
                            let p=m.pose.position;
                            assert_eq!(m.pose.orientation,q);
                            println!("MOTION {idx} {p:?} reach={}",measure(p));
                            max=max.max(measure(p));
                            assert!((p.x-last.x).abs()+(p.z-last.z).abs()<180_000);
                            last=p;
                        }
                    }
                }
                for ev in e.events.iter().flatten(){
                    if ev.name.as_str()=="souls:set-down-waiting" && let Some(Value::Bytes(name))=ev.fields.get(&3){println!("WAIT {idx} {}",String::from_utf8_lossy(name));}
                    if ev.name.as_str()==GRIPS && ev.fields.get(&1)==Some(&c.to_value()){
                        let g=Holds::read(&Value::Map(ev.fields.clone())).unwrap();
                        if retiring==Some(2){println!("DEPARTED {} {} {}",idx,g.holds.len(),h.holds.len());}else{assert_eq!(g.holds,h.holds);}
                        println!("PHASE {idx} {} {} {:?}",g.phase,g.since,g.until);
                        if g.phase=="souls:released"{count+=1;released=true;}
                    }
                }
            }
        }
        if retiring==Some(2){
            println!("LAST {idx} {:?} count={count} released={released}",where_is(w,j));
        }else{assert_eq!(body_on(w,hand.body),(floor,feet));}
        let (parent,slot,goal)=place_in(copy.tree(),w.ground,j);
        if !released{println!("STILL {idx} {parent:?} {slot:?} {goal:?}");failed.push(t);continue;}
        let xf=sim::ground::scene::xform_to(copy.tree(),copy.tree().handle(j).unwrap(),copy.tree().handle(w.ground).unwrap()).ok();
        let short=xf.is_some_and(|p| {
            let corners=[[-914000i64,-19000],[914000,-19000],[914000,19000],[-914000,19000]].map(|[x,z]|{let r=p.point(Vec3::new(x,0,z)).unwrap();[r.x,r.z]});
            goal.y==1_902_000 && sim::activity::carry::borne_at_top(&f,goal.y,corners)
        });
        let entry=std::fs::read_to_string(fixtures().join("test_two_by_four.json")).unwrap();
        let load=sim::activity::carry::Load::of(&replica::rules::json::parse(&entry).unwrap()).unwrap();
        let x=load.half.x;
        let z=load.half.z;
        assert_eq!((x,z),(914500,19000));
        let corners=[[-x,-z],[x,-z],[x,z],[-x,z]].map(|[dx,dz]|{
            let a=xf.as_ref().unwrap().point(Vec3::new(dx,0,dz)).unwrap();
            [a.x,a.z]
        });
        let r=copy.tree();
        let after=sim::ground::scene::solids_under(r,r.handle(j).unwrap(),r.handle(w.ground).unwrap()).unwrap();
        assert_eq!(after.len(),1);
        let released_box=&after[0];
        let patches:Vec<_>=f.quads.iter().zip(&f.heights).filter(|(q,h)|h[1]==goal.y && sim::activity::carry::overlap(q,&corners)).collect();
        let actual=sim::activity::carry::borne_at_top(&f,goal.y,released_box.ring);
        println!("MATERIAL {idx} {short} {actual} {corners:?} {:?} {} {} {patches:?}",released_box.ring,released_box.y0,released_box.y1);
        let balanced=goal.y==1_902_000 && sim::activity::carry::borne_at_top(&f,goal.y,corners);
        assert!(released_box.y0==goal.y && released_box.y1==goal.y+89000);
        let ok=released && count==1 && max<=700_000 && balanced && last==goal && parent==Some(w.ground) && slot.is_none()
            && worldd::assembly::out_of_reach(&[who],(goal,q)).is_ok();
        println!("REST {idx} {t} {} {} {} {} {} {} {max} {released} {balanced} {ok}",hand.body.counter(),pos.x-site,feet.x-site,goal.x-site,goal.z-pos.z,goal.y);
        if retiring!=Some(2)&&(!ok || !actual){failed.push(t);}
    }
    assert!(failed.is_empty(),"unproved {failed:?}");
}
fn restored_departure(w:&Seeded,key:Id,board:Id,now:i64,which:usize,withdraw:bool){
    use replica::bodies::{Class,Family,Resource};
    use sim::controller::Controller;
    let (mut copy,rules)=served_copy(w);
    let header=copy.header().clone();
    let entries=seeded_entries(w);
    let kinds=worldd::activity_kinds::activity_kinds(&entries).unwrap();
    let kind=copy.tree().node(copy.tree().handle(key).unwrap()).unwrap().kind().clone();
    assert!(kinds.iter().any(|a|a.name==kind),"missing activity {kind:?}");
    let entries=Arc::new(json::Value::Obj(entries));
    let mut engine=worldd::engine::Engine::new(header.clone(),rules.clone(),kinds,Scope([0x57;16])).with_loads(&entries).with_structure(&entries);
    let mut controller=Controller::new();
    let mut slots=sim::slots::Slots::new();
    let mut poses=BTreeMap::new();
    for p in logged_all(w){
        if let Some(Value::Array(rows))=p.rest.get(&answers::BODIES){
            for (id,pose,_) in rows.iter().filter_map(worldd::bodies::read_row){
                poses.insert(id,pose);
            }
        }
    }
    let name=|s|Name::new(s).unwrap();
    let limb=|s,class,slot|Resource{name:name(s),class,slot};
    let human=Family{name:name("souls:humanoid"),resources:vec![
        limb("souls:leg-left",Class::Locomotion,None),limb("souls:leg-right",Class::Locomotion,None),
        limb("souls:hand-left",Class::Manipulator,Some(1)),limb("souls:hand-right",Class::Manipulator,Some(2)),
        limb("souls:eyes",Class::Gaze,None),limb("souls:voice",Class::Voice,None)]};
    for &s in &w.souls{
        let id=body_of(w,s);
        let pose=poses[&id].clone();
        controller.add(human.clone(),sim::mover::Body{height_mm:1750,id,pose,linear:Vec3::ZERO,piece:0,tri:0}).unwrap();
    }
    engine.restore(copy.tree(),&mut controller,&mut slots).unwrap();
    let activity=engine.activity_groups();
    println!("DIRECT {which} {withdraw} groups={} next={now}",activity.len());
    let original=worldd::engine::holds_on(copy.tree(),key).unwrap();
    assert_eq!(original.holds.len(),1);
    let body=body_of(w,w.souls[which]);
    assert_eq!(body==original.holds[0].body,which==2);
    let soul=w.souls[which];
    if withdraw{
        engine.withdraw(&[kind]);
    }else{
        let mut first=worldd::away::Away::after(1_500_000);
        let input=first.told(1,w.souls.iter().map(|&s|(s,s!=soul)).collect(),true).unwrap();
        first.apply(&input,now-1_500_000);
        let mut away=worldd::away::Away::after(1_500_000);
        away.carried(&first.to_value()).unwrap();
        assert!(away.gone(now-1).is_empty());
        let gone=away.gone(now);
        assert_eq!(gone,vec![(soul,now-1_500_000)]);
        let due=engine.gone(copy.tree(),&mut controller,&slots,&gone,now);
        println!("DUE {which} {} {:?} now={now}",due.len(),engine.kept_changed());
    }
    let town=sim::walk::town::Town::new_on(copy.tree().frozen(),w.ground,sim::links::Doors::new(header.clone(),rules,copy.tree().next()),4).unwrap();
    for tick in 0..4{
        let at=now+tick*TICK_US;
        if withdraw{engine.withdraw_members(copy.tree(),&mut controller,&slots,at);}
        let before=engine.out();
        for effect in &before{
            for ev in effect.events.iter().flatten(){
                println!("BEFORE {tick} {} {}",effect.envelope.at,ev.name.as_str());
            }
        }
        if !before.is_empty(){
            let part=replica::effects::Part::of_effects(header.hash().to_bytes(),before).unwrap();
            copy.apply(&part).unwrap();
        }
        engine.tick(copy.tree(),&mut controller,&mut slots,&town,at);
        let after=engine.out();
        for effect in &after{
            for ev in effect.events.iter().flatten(){
                println!("AFTER {tick} {} {}",effect.envelope.at,ev.name.as_str());
            }
        }
        if !after.is_empty(){
            let part=replica::effects::Part::of_effects(header.hash().to_bytes(),after).unwrap();
            copy.apply(&part).unwrap();
        }
        let t=copy.tree();
        let load=t.node(t.handle(board).unwrap()).unwrap();
        if load.parent()==Some(w.ground){
            let xf=sim::ground::scene::xform_to(t,t.handle(board).unwrap(),t.handle(w.ground).unwrap()).unwrap();
            let shape=sim::ground::scene::solids_under(t,t.handle(board).unwrap(),t.handle(w.ground).unwrap()).unwrap();
            let f=sim::activity::carry::Fixed::of(t,w.ground).unwrap();
            let stable=sim::activity::carry::borne_at_top(&f,xf.pos.y,shape[0].ring);
            println!("TRANSFER {which} {withdraw} pose={:?} stable={stable}",xf.pos);
        }
        let assigned=worldd::engine::holds_on(t,key);
        println!("FINAL {which} {withdraw} {tick} held={} phase={:?} standing={} away={:?}",load.parent()==Some(key),assigned.as_ref().map(|g|(g.phase.to_string(),g.holds.len())),controller.body(body).is_some(),engine.kept_changed());
        if load.parent()==Some(key){
            assert_eq!(assigned.unwrap().holds,original.holds);
        }else{assert_eq!(load.parent(),Some(w.ground));}
    }
}
