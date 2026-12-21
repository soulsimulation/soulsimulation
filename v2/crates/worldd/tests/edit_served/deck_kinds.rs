//! A deck bay by intents (racks T2, the scripted build's bay: `mars/viewer/engine/scenarios/build-bay.ts`): two Souls
//! carry a plywood sheet and set it down; a deck bay's two 12 ft frames are held while four 9 ft beams are seated at
//! 0.5 m and 1.8 m; a crew seats a 2x4 joist across the two 1.8 m beams, which it rests on by the support rule's resting
//! tier; a beam under it cannot be taken out; the joist comes out again by the same rules. A sheet on two joists waits
//! for support to any depth (draft PR #5256): that test is ignored until it merges.
use super::*;

/// The joist slots `j1`, `j2`, `j4`'s and the sheet slot `s1`'s places along the bay (mm from its middle,
/// `deck_bay.json`).
const J1_Z: i64 = -1_172;
const J2_Z: i64 = -572;
const J4_Z: i64 = 578;
const J3_Z: i64 = -2;
const J5_Z: i64 = 1_178;
const S1_Z: i64 = -612;

/// N2's test world with a deck bay's parts at its site (`content/kinds/construction/`): the bay at the site's centre,
/// its two 12 ft frames standing loose on their slots' places, its four beams lying outside their columns (the low
/// ones 0.5 m out, the high ones 1 m), a 2x4 lying on the ground under each of its slots `j1`, `j2` and `j4`, and one
/// plywood sheet under its slot `s1` (each crew takes its part where it lies and puts it from there, one carrier each
/// side of the bay; on the ground the sheet and the `j2` joist overlap), and a plywood sheet lying 5 m east. The folder of entries: the construction kinds and the body. Returns the facts and the
/// bay's slot numbers, by name.
fn deck_world(d: &Path) -> (String, BTreeMap<String, u64>) {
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
    let text = std::fs::read_to_string(root.join("construction/deck_bay.json")).unwrap();
    let kind = replica::kinds::entry::entry_to_kind(&text).unwrap();
    let mut kinds = replica::kinds::Kinds::default();
    kinds.load(&[("deck_bay", kind.as_str())]);
    let def = kinds
        .admits()
        .into_keys()
        .find_map(|k| {
            kinds
                .get(&k)
                .filter(|d| d.name.as_str().starts_with("mars:deck_bay@"))
        })
        .expect("the deck bay's kind");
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
        ("testworld-deck-bay@1", "mars:deck_bay"),
        ("testworld-frame-12ft@1", "mars:rack_upright_12ft"),
        ("testworld-deck-beam@1", "mars:deck_beam"),
        ("testworld-two-by-four@1", "mars:two_by_four"),
        ("testworld-plywood-sheet@1", "mars:plywood_sheet"),
    ];
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let things = [
        ("deck-bay", 0, [x, 0, z, 0]),
        ("deck-frame-1", 1, [x, 0, z - 1_448, 0]),
        ("deck-frame-2", 1, [x, 0, z + 1_448, 0]),
        ("deck-beam-low-l", 2, [x - 1_072, 0, z, 0]),
        ("deck-beam-low-r", 2, [x + 1_072, 0, z, 0]),
        ("deck-beam-high-l", 2, [x - 1_572, 0, z, 0]),
        ("deck-beam-high-r", 2, [x + 1_572, 0, z, 0]),
        ("two-by-four", 3, [x, 0, z + J4_Z, 0]),
        ("two-by-four-1", 3, [x, 0, z + J1_Z, 0]),
        ("two-by-four-2", 3, [x, 0, z + J2_Z, 0]),
        ("two-by-four-3", 3, [x, 0, z + J3_Z, 0]),
        ("two-by-four-5", 3, [x, 0, z + J5_Z, 0]),
        ("plywood-sheet", 4, [x + 5_000, 0, z, 0]),
        ("plywood-sheet-2", 4, [x, 0, z + S1_Z, 0]),
    ];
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

/// The served world's node ids by name: the import with the entries, as the world's (the kinds' floors and ladders
/// are nodes too, so the ids differ from the facts' alone).
fn served_nodes(d: &Path, facts: &str) -> BTreeMap<String, Id> {
    let texts: Vec<(String, String)> = std::fs::read_dir(d.join("entries"))
        .unwrap()
        .map(|f| f.unwrap().path())
        .map(|p| {
            let name = p.file_stem().unwrap().to_string_lossy().into_owned();
            (name, std::fs::read_to_string(&p).unwrap())
        })
        .collect();
    import_eden::load_with(facts, &texts)
        .unwrap()
        .nodes
        .into_iter()
        .collect()
}

/// A served deck world (`deck_world`) and a hand for each of its Souls.
struct Yard {
    w: Seeded,
    _s: Served,
    hands: Vec<Hand>,
    slots: BTreeMap<String, u64>,
    nodes: BTreeMap<String, Id>,
    x: i64,
    z: i64,
}

impl Yard {
    fn serve(tag: &str, souls: u64) -> Yard {
        Yard::serve_edited(tag, souls, |_, f| f)
    }

    /// [`Yard::serve`] with the deck world's facts and entries changed first by `edit` (the scratch folder, the facts).
    fn serve_edited(tag: &str, souls: u64, edit: impl FnOnce(&Path, String) -> String) -> Yard {
        let d = scratch(tag);
        let (facts, slots) = deck_world(&d);
        let facts = edit(&d, facts);
        let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
        let w = seed_entries(
            &d,
            &facts,
            souls,
            ((x - 4_000) / 1000, (z - 5_000) / 1000),
            Some(&d.join("entries")),
        );
        let socket = d.join("s");
        let s = serve_clocked(&w, &socket);
        s.line("listening ", 120);
        let nodes = served_nodes(&d, &facts);
        let hands = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
        Yard {
            w,
            _s: s,
            hands,
            slots,
            nodes,
            x,
            z,
        }
    }

    fn id(&self, name: &str) -> Id {
        self.nodes[name]
    }

    /// A place `dx`, `dz` mm from the bay's middle, on the ground.
    fn at(&self, dx: i64, dz: i64) -> Vec3 {
        v3((self.x + dx) * 1000, 0, (self.z + dz) * 1000)
    }

    /// Each Soul named walks to its place, all at once; every walk ends there.
    fn walk(&mut self, to: &[(usize, (i64, i64))], what: &str) {
        let g = self.w.ground;
        for (k, (dx, dz)) in to {
            let p = self.at(*dx, *dz);
            self.hands[*k].walk_to(g, p);
        }
        for (k, _) in to {
            let got = socket_end(&mut self.hands[*k].s);
            assert_eq!(got.kind, 1, "{what}: Soul {}: {got:?}", k + 1);
        }
    }

    /// A carry crew Soul `a` offers on the open ground to `others`, who each accept.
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
        assert_eq!(got.kind, 1, "offered: {got:?}");
        let made = created_by(&self.w, &got.entries, "mars:carry_activity@");
        for o in others {
            let got = self.hands[*o].act("activity:accept", made, BTreeMap::new());
            assert_eq!(got.kind, 1, "Soul {} accepts: {got:?}", o + 1);
        }
        made
    }

    fn leave(&mut self, k: usize, c: Id) {
        let got = self.hands[k].act("activity:leave", c, BTreeMap::new());
        assert_eq!(got.kind, 1, "Soul {} leaves: {got:?}", k + 1);
    }

    fn act(&mut self, k: usize, verb: &str, c: Id, p: BTreeMap<u64, Value>, what: &str) -> Got {
        let got = self.hands[k].act(verb, c, p);
        println!("{what}: {got:?}");
        got
    }

    fn ok(&mut self, k: usize, verb: &str, c: Id, p: BTreeMap<u64, Value>, what: &str) {
        let got = self.act(k, verb, c, p, what);
        assert_eq!(got.kind, 1, "{what}");
    }

    fn part(p: Id) -> BTreeMap<u64, Value> {
        BTreeMap::from([(1, p.to_value())])
    }

    /// Into the bay's slot `slot`, joined to `joins` when named.
    fn slot_in(&self, slot: &str, joins: &[Id]) -> BTreeMap<u64, Value> {
        let mut p = BTreeMap::from([
            (1, self.id("deck-bay").to_value()),
            (2, Value::Uint(self.slots[slot])),
        ]);
        if !joins.is_empty() {
            p.insert(
                4,
                Value::Array(joins.iter().map(|j| j.to_value()).collect()),
            );
        }
        p
    }

    fn ground_at(&self, dx: i64, dz: i64) -> BTreeMap<u64, Value> {
        let p = self.at(dx, dz);
        BTreeMap::from([
            (1, self.w.ground.to_value()),
            (3, Value::Array(vec![int(p.x), int(0), int(p.z)])),
        ])
    }

    /// The parts `part` is joined to.
    fn joined(&self, part: Id) -> Vec<Id> {
        let (copy, _) = served_copy(&self.w);
        let t = copy.tree();
        let mut on: Vec<Id> = t
            .links_at(part)
            .iter()
            .filter(|e| t.ty(e).as_str().contains("joint"))
            .filter_map(|e| t.link(e.link))
            .flat_map(|(_, ends, _, _)| ends)
            .filter(|e| *e != part)
            .collect();
        on.sort();
        on
    }

    /// The frame by six Souls: Souls 2 and 3 take frame 1 where it stands and put it in `upright_a`, Souls 4 and 5
    /// frame 2 in `upright_b`. One holder suffices, but both stay until beams brace each column at two
    /// heights. Souls 1 and 6 seat the 0.5 m beams from where they lie, 0.5 m outside their
    /// slots, then carry each 1.8 m beam in from 1 m outside its column and seat it; the holders let go.
    fn frame(&mut self) {
        let mut holds = Vec::new();
        for (frame, dz, (a, b), slot) in [
            ("deck-frame-1", -1_448, (1, 2), "upright_a"),
            ("deck-frame-2", 1_448, (3, 4), "upright_b"),
        ] {
            self.walk(
                &[(a, (1_060, dz)), (b, (-1_060, dz))],
                "beside a frame's edges",
            );
            let hold = self.crew(a, &[b]);
            let f = self.id(frame);
            self.ok(a, "part:take", hold, Self::part(f), "a 12 ft frame taken");
            let p = self.slot_in(slot, &[]);
            self.ok(a, "part:put", hold, p, slot);
            holds.push(((a, b), hold));
        }
        let mut beams = None;
        for (beam, dx, from, slot) in [
            ("deck-beam-low-l", -1_072, -1_072, "beam_low_l"),
            ("deck-beam-low-r", 1_072, 1_072, "beam_low_r"),
            ("deck-beam-high-l", -1_072, -1_572, "beam_high_l"),
            ("deck-beam-high-r", 1_072, 1_572, "beam_high_r"),
        ] {
            self.walk(
                &[(0, (from, -BAY_BEAM_END)), (5, (from, BAY_BEAM_END))],
                "Souls 1 and 6 to a beam's ends",
            );
            let c = match beams {
                Some(c) => c,
                None => *beams.insert(self.crew(0, &[5])),
            };
            let b = self.id(beam);
            self.ok(0, "part:take", c, Self::part(b), "a beam taken");
            if from != dx {
                self.walk(
                    &[(0, (dx, -BAY_BEAM_END)), (5, (dx, BAY_BEAM_END))],
                    "the beam carried to 0.5 m outside its slot",
                );
            }
            let p = self.slot_in(slot, &[]);
            self.ok(0, "part:put", c, p, slot);
            assert_eq!(joints_at(&self.w, b), 2, "{slot} joins both frames");
        }
        for ((a, b), hold) in holds {
            self.leave(a, hold);
            self.leave(b, hold);
        }
        let beams = beams.unwrap();
        self.leave(0, beams);
        self.leave(5, beams);
        let frames = [self.id("deck-frame-1"), self.id("deck-frame-2")];
        assert_eq!(
            (
                crews_on(&self.w, frames[0]).0,
                crews_on(&self.w, frames[1]).0
            ),
            (0, 0),
            "the frames stand unheld on two levels of beams"
        );
    }

    /// Souls `a` and `b` beside the bay at the ends of the joist `name` lying under slot `slot` (`dz` along the bay)
    /// take it and seat it there across the two 1.8 m beams. → the crew, still holding it
    fn joist(&mut self, (a, b): (usize, usize), name: &str, slot: &str, dz: i64) -> Id {
        // The back 20 mm off the front's line: with both on one line along x this crew's take was refused `part-pose`
        // (`OrientationSign`) on #5207's head 70a07fdca, an engine defect reported to that lane.
        self.walk(
            &[(a, (-1_082, dz)), (b, (1_082, dz + 20))],
            "at a joist's ends, either side of the bay",
        );
        let c = self.crew(a, &[b]);
        let j = self.id(name);
        self.ok(a, "part:take", c, Self::part(j), "a joist taken");
        let high = [self.id("deck-beam-high-l"), self.id("deck-beam-high-r")];
        let p = self.slot_in(slot, &high);
        self.ok(a, "part:put", c, p, "the joist across both 1.8 m beams");
        let (parent, at, _) = where_is(&self.w, j);
        assert_eq!(
            (parent, at),
            (Some(self.id("deck-bay")), Some(self.slots[slot])),
            "the joist in {slot}"
        );
        let mut both = high.to_vec();
        both.sort();
        assert_eq!(
            self.joined(j),
            both,
            "the joist's joints: one to each 1.8 m beam"
        );
        c
    }
}

/// Racks T2, by Souls' intents, each on its own connection:
///
/// - Two Souls at a plywood sheet's ends take it, carry it 2 m north and lay it down there.
/// - The deck bay's frame by six ([`Yard::frame`]).
/// - A crew of two, one each side of the bay, takes the 2x4 where it lies and seats it in `j4` (1.9 m up), naming the
///   two 1.8 m beams: it rests on both (one joint to each); its crew lets go and it stays.
/// - A crew at the left 1.8 m beam's ends unseats it: refused `support.none`. The joist's crew unseats the joist and
///   lays it back where it lay.
#[test]
fn deck_two_carry_a_plywood_sheet_and_a_crew_seats_a_two_by_four_across_two_seated_beams() {
    let mut y = Yard::serve("deckyard", 6);
    let sheet = y.id("plywood-sheet");
    // The sheet: Souls 2 and 3 at its ends (its grips on its short edges, 0.91 m from its middle), 0.35 m beyond.
    y.walk(
        &[(1, (5_000 - 1_264, 0)), (2, (5_000 + 1_264, 0))],
        "Souls 2 and 3 at the sheet's ends",
    );
    let pair = y.crew(1, &[2]);
    y.ok(
        1,
        "part:take",
        pair,
        Yard::part(sheet),
        "Souls 2 and 3 take the sheet",
    );
    assert_eq!(
        where_is(&y.w, sheet).0,
        Some(pair),
        "the sheet rides its crew"
    );
    y.walk(
        &[(1, (5_000 - 1_264, 2_000)), (2, (5_000 + 1_264, 2_000))],
        "the sheet carried 2 m north",
    );
    assert_eq!(where_is(&y.w, sheet).0, Some(pair), "still carried");
    let p = y.ground_at(5_000, 2_000);
    y.ok(1, "part:put", pair, p, "the sheet laid down");
    let (parent, _, lies) = where_is(&y.w, sheet);
    println!("the sheet lies at {lies:?}");
    assert_eq!(parent, Some(y.w.ground), "the sheet on the open ground");
    let to = y.at(5_000, 2_000);
    assert!(
        (lies.x - to.x).abs() < 300_000 && (lies.z - to.z).abs() < 300_000,
        "where it was laid: {lies:?}"
    );
    y.leave(1, pair);
    y.leave(2, pair);

    y.frame();
    let joist = y.id("two-by-four");
    let pair = y.joist((0, 5), "two-by-four", "j4", J4_Z);
    y.leave(0, pair);
    y.leave(5, pair);
    assert_eq!(
        where_is(&y.w, joist).0,
        Some(y.id("deck-bay")),
        "it stays, unheld"
    );

    // The left 1.8 m beam out from under the joist: Souls 2 and 3 at its ends, 0.5 m outside its slot. Refused.
    y.walk(
        &[(1, (-1_072, -1_547)), (2, (-1_072, 1_547))],
        "Souls 2 and 3 to the left 1.8 m beam's ends",
    );
    let out = y.crew(1, &[2]);
    let high_l = y.id("deck-beam-high-l");
    let got = y.act(
        1,
        "part:unseat",
        out,
        Yard::part(high_l),
        "the left 1.8 m beam out from under the joist",
    );
    assert_eq!((got.kind, got.reason.as_str()), (2, "support.none"));
    assert_eq!(
        where_is(&y.w, high_l).0,
        Some(y.id("deck-bay")),
        "the beam stays seated"
    );
    y.leave(1, out);
    y.leave(2, out);

    // The joist out again by its crew, and laid back where it lay.
    y.walk(
        &[(0, (-1_082, J4_Z)), (5, (1_082, J4_Z + 20))],
        "Souls 1 and 6 back at the joist's ends",
    );
    let pair = y.crew(0, &[5]);
    y.ok(
        0,
        "part:unseat",
        pair,
        Yard::part(joist),
        "the joist unseated",
    );
    assert_eq!(
        where_is(&y.w, joist).0,
        Some(pair),
        "the joist rides its crew"
    );
    assert_eq!(joints_at(&y.w, joist), 0, "its joints gone");
    pass(&y.w, Duration::from_millis(1500));
    let p = y.ground_at(0, J4_Z);
    y.ok(0, "part:put", pair, p, "the joist laid back where it lay");
    assert_eq!(
        where_is(&y.w, joist).0,
        Some(y.w.ground),
        "the joist on the ground"
    );
}

/// A thing a pair of hands carries, with a floor at its top `top_mm` up: `atelier:<name>`.
fn hand_panel(name: &str, top_mm: i64) -> String {
    format!(
        r#"{{"format":"souls-entry/1","kind":"atelier:{name}","owner":"thing","geometry":{{"bounds_mm":[1600,{top_mm},1200],"floors":[{{"top_mm":{top_mm},"size_mm":[1600,1200]}}]}},"motion":{{"how":"two_hands"}},"loose":{{"ever":true}}}}"#
    )
}

/// #8774: a loose thing is not taken from under a body, however it got there. A walk onto a plywood sheet or a panel
/// lying on the ground, the thing named, is refused `no-surface`; one to the ground under it ends there, as on open
/// ground (its floor is ground cover). A crew's take of the sheet and a Soul's pick-up of the panel are then refused
/// `part.stood-on`, naming the body and the next step, and done once it has stepped off, a body beside the thing. One
/// under a canopy's floor is not on it. Every answer is printed before any is checked.
#[test]
fn i8774_a_loose_sheet_or_panel_is_not_taken_from_under_a_soul_and_one_beside_or_under_it_is() {
    let mut y = Yard::serve_edited("stoodon", 3, |d, facts| {
        let entries = d.join("entries");
        for (name, top) in [("panel", 40), ("canopy", 2_400)] {
            std::fs::write(entries.join(format!("{name}.json")), hand_panel(name, top)).unwrap();
        }
        let mut f = json::parse(&facts).unwrap();
        let json::Value::Obj(top) = &mut f else {
            panic!("facts")
        };
        for (k, v) in top.iter_mut() {
            let json::Value::Arr(a) = v else { continue };
            for (name, dz) in [("panel", 3_000), ("canopy", -3_000)] {
                let r = format!("testworld-{name}@1");
                let text = match k.as_str() {
                    "kinds" => format!(
                        r#"{{"ref":"{r}","hash":"{}","name":"atelier:{name}","form":"point"}}"#,
                        replica::encode::to_hex(&replica::ids::sha256(r.as_bytes()))
                    ),
                    "things" => format!(
                        r#"{{"id":"{name}","def":"{r}","ref":"{r}","parent":null,"pose":[{},0,{},0],"scale_ppm":1000000,"name":"{name}"}}"#,
                        testworld::SITE_X + 5_000,
                        testworld::YARD_Z + dz
                    ),
                    _ => continue,
                };
                a.push(json::parse(&text).unwrap());
            }
        }
        f.to_json()
    });
    // A walk onto the thing's top, as a Soul walks onto a deck's seated sheet: the thing named, the point in its frame.
    let onto = |y: &mut Yard, k: usize, thing: Id, top_mm: i64, what: &str| {
        let at = Value::Array(vec![int(0), int(top_mm * 1_000), int(0)]);
        y.act(k, "eden:walk", thing, BTreeMap::from([(1, at)]), what)
    };
    let pick_up = |y: &mut Yard, k: usize, thing: Id, what: &str| {
        let me = body_of(&y.w, y.w.souls[k]);
        let arg = Value::Array(vec![Value::Array(vec![
            Value::Bytes(b"thing".to_vec()),
            thing.to_value(),
        ])]);
        y.act(k, "eden:pick_up", me, BTreeMap::from([(1, arg)]), what)
    };
    let (sheet, panel, canopy) = (y.id("plywood-sheet"), y.id("panel"), y.id("canopy"));

    // A crew's sheet, its floor 19 mm up.
    y.walk(
        &[(0, (5_000 - 1_264, 0)), (1, (5_000 + 1_264, 0))],
        "Souls 1 and 2 at the sheet's ends",
    );
    let onto_sheet = onto(&mut y, 2, sheet, 19, "Soul 3 onto the sheet");
    y.walk(&[(2, (5_000, 0))], "Soul 3 to the ground under the sheet");
    let three = body_of(&y.w, y.w.souls[2]);
    let pair = y.crew(0, &[1]);
    let crew_on = y.act(
        0,
        "part:take",
        pair,
        Yard::part(sheet),
        "the sheet, Soul 3 on it",
    );
    let stayed = (super::deck::body_on(&y.w, three), where_is(&y.w, sheet).0);
    y.walk(&[(2, (5_000, 1_300))], "Soul 3 beside the sheet");
    let crew_beside = y.act(
        0,
        "part:take",
        pair,
        Yard::part(sheet),
        "the sheet, Soul 3 beside it",
    );
    let back = y.ground_at(5_000, 0);
    y.ok(0, "part:put", pair, back, "the sheet laid down");
    y.leave(0, pair);
    y.leave(1, pair);

    // One Soul's panel, its floor 40 mm up: the same.
    let onto_panel = onto(&mut y, 2, panel, 40, "Soul 3 onto the panel");
    y.walk(
        &[(2, (5_000, 3_000))],
        "Soul 3 to the ground under the panel",
    );
    let hand_on = pick_up(&mut y, 0, panel, "the panel, Soul 3 on it");
    y.walk(&[(2, (5_000, 4_300))], "Soul 3 beside the panel");
    let hand_beside = pick_up(&mut y, 0, panel, "the panel, Soul 3 beside it");

    // Soul 3 under the canopy's floor, which Soul 2 picks up.
    y.walk(&[(2, (5_000, -3_000))], "Soul 3 under the canopy");
    let under = pick_up(&mut y, 1, canopy, "the canopy, Soul 3 under it");

    for (what, got) in [
        ("Soul 3 onto the sheet", &onto_sheet),
        ("Soul 3 onto the panel", &onto_panel),
        ("a crew's take, Soul 3 on the sheet", &crew_on),
        ("a pick-up, Soul 3 on the panel", &hand_on),
        ("a crew's take, Soul 3 beside the sheet", &crew_beside),
        ("a pick-up, Soul 3 beside the panel", &hand_beside),
        ("a pick-up, Soul 3 under the canopy", &under),
    ] {
        println!("#8774 {what}: {got:?}");
    }
    for (what, got) in [
        ("onto the sheet", &onto_sheet),
        ("onto the panel", &onto_panel),
    ] {
        super::deck::refused_as(got, "no-surface", what);
    }
    println!("#8774 after the refused take: {stayed:?}");
    for (what, got, thing) in [
        ("the sheet, a body on it", &crew_on, sheet),
        ("the panel, a body on it", &hand_on, panel),
    ] {
        super::deck::refused_as(got, "part.stood-on", what);
        assert_eq!(
            got.detail,
            format!(
                "{} is on {}; next: ask again once nothing is on it",
                replica::world_model::show(three),
                replica::world_model::show(thing)
            ),
            "{what}"
        );
    }
    assert_eq!(stayed.0.0, y.w.ground, "the body where it was");
    assert_ne!(stayed.1, Some(pair), "the sheet stays");
    for (what, got) in [
        ("the sheet, a body beside it", &crew_beside),
        ("the panel, a body beside it", &hand_beside),
        ("the canopy, a body under it", &under),
    ] {
        assert_eq!(got.kind, 1, "{what}: {got:?}");
    }
    assert_ne!(where_is(&y.w, sheet).0, None, "the sheet is in the world");
}

/// Racks T2's sheet, once support reaches any depth (draft PR #5256): the frame by six; joists in `j1` and `j2`; a
/// crew of two takes the plywood sheet lying under `s1` and seats it there on the two joists (its two joints, one to
/// each); its crew lets go and it stays; the `j1` joist cannot be unseated from under it (`support.none`); the sheet
/// comes out again. Today a sheet resting on a joist, which itself rests, is refused (`support.none`, "would rest on
/// nothing").
#[test]
#[ignore = "a sheet resting on joists needs support to any depth: draft PR #5256 (agent/racks-deck-floor)"]
fn deck_a_crew_seats_a_plywood_sheet_on_two_joists_and_a_joist_under_it_stays() {
    let mut y = Yard::serve("decksheet", 6);
    y.frame();
    let j1 = y.joist((0, 5), "two-by-four-1", "j1", J1_Z);
    y.leave(0, j1);
    y.leave(5, j1);
    let j2 = y.joist((0, 5), "two-by-four-2", "j2", J2_Z);
    y.leave(0, j2);
    y.leave(5, j2);
    let (joist_1, joist_2) = (y.id("two-by-four-1"), y.id("two-by-four-2"));
    let sheet = y.id("plywood-sheet-2");
    y.walk(
        &[(1, (-1_164, S1_Z)), (2, (1_164, S1_Z))],
        "Souls 2 and 3 at the sheet's ends",
    );
    let pair = y.crew(1, &[2]);
    y.ok(1, "part:take", pair, Yard::part(sheet), "the sheet taken");
    let p = y.slot_in("s1", &[joist_1, joist_2]);
    y.ok(1, "part:put", pair, p, "the sheet onto two joists");
    let mut both = vec![joist_1, joist_2];
    both.sort();
    assert_eq!(
        y.joined(sheet),
        both,
        "the sheet's joints: one to each joist"
    );
    y.leave(1, pair);
    y.leave(2, pair);
    assert_eq!(
        where_is(&y.w, sheet).0,
        Some(y.id("deck-bay")),
        "it stays, unheld"
    );
    y.walk(
        &[(0, (-1_082, J1_Z)), (5, (1_082, J1_Z + 20))],
        "Souls 1 and 6 at joist 1's ends",
    );
    let out = y.crew(0, &[5]);
    let got = y.act(
        0,
        "part:unseat",
        out,
        Yard::part(joist_1),
        "joist 1 out from under the sheet",
    );
    assert_eq!((got.kind, got.reason.as_str()), (2, "support.none"));
    y.leave(0, out);
    y.leave(5, out);
    y.walk(
        &[(1, (-1_164, S1_Z)), (2, (1_164, S1_Z))],
        "Souls 2 and 3 back at the sheet's ends",
    );
    let pair = y.crew(1, &[2]);
    y.ok(
        1,
        "part:unseat",
        pair,
        Yard::part(sheet),
        "the sheet unseated",
    );
    assert_eq!(
        where_is(&y.w, sheet).0,
        Some(pair),
        "the sheet rides its crew"
    );
}

/// #5067 (the joists' puts, page lane's rehearsal): the bay's frame stands on its beams ([`Yard::frame`]); then each of
/// its five joists is taken by a crew of two at its ends, carried 0.6 m along the bay, and put into its slot from
/// there. A put the crew cannot reach from where it stands is refused `part.grip-out-of-reach`, naming the place its
/// node is admitted from (`admitted with the crew's node at x= z= mm`, that 50 mm inside every reach); the crew walks
/// there by that place alone (no point of the test's own) and puts it again: seated across both 1.8 m beams.
#[test]
fn deck_five_joists_seated_across_the_high_beams_from_where_their_put_is_admitted() {
    let mut y = Yard::serve("deckjoists", 6);
    y.frame();
    // The frames' holders step 1 m back out of the bay once they let go: the end joists' ends are 0.28 m from where
    // they stood, and a Soul sent there would stand inside one (#5605).
    y.walk(
        &[
            (1, (1_060, -2_448)),
            (2, (-1_060, -2_448)),
            (3, (1_060, 2_448)),
            (4, (-1_060, 2_448)),
        ],
        "the holders step back from the bay",
    );
    let high = [y.id("deck-beam-high-l"), y.id("deck-beam-high-r")];
    for (name, slot, dz) in [
        ("two-by-four-1", "j1", J1_Z),
        ("two-by-four-2", "j2", J2_Z),
        ("two-by-four-3", "j3", J3_Z),
        ("two-by-four", "j4", J4_Z),
        ("two-by-four-5", "j5", J5_Z),
    ] {
        y.walk(&[(0, (-1_082, dz)), (5, (1_082, dz))], "at a joist's ends");
        let c = y.crew(0, &[5]);
        let j = y.id(name);
        y.ok(0, "part:take", c, Yard::part(j), "a joist taken");
        // 0.6 m along the bay, off its slot's line.
        let off = if dz > 0 { -600 } else { 600 };
        y.walk(
            &[(0, (-1_082, dz + off)), (5, (1_082, dz + off))],
            "carried along the bay",
        );
        let p = y.slot_in(slot, &high);
        let mut got = y.act(0, "part:put", c, p.clone(), "the joist put from 0.6 m off");
        for _ in 0..2 {
            if got.kind == 1 {
                break;
            }
            assert_eq!(
                got.reason, "part.grip-out-of-reach",
                "{slot}: refused only out of reach: {got:?}"
            );
            let m = got
                .detail
                .split("admitted with the crew's node at x=")
                .nth(1)
                .unwrap_or_else(|| {
                    panic!(
                        "{slot}: the refusal names where it is admitted: {}",
                        got.detail
                    )
                });
            let n: Vec<i64> = m
                .split(|c: char| !(c.is_ascii_digit() || c == '-'))
                .filter(|w| !w.is_empty())
                .take(2)
                .map(|w| w.parse().unwrap())
                .collect();
            // The whole crew moved by the node's way there, each its own walk.
            let node = where_is(&y.w, c).2;
            let (dx, dz2) = (n[0] - node.x / 1000, n[1] - node.z / 1000);
            let feet: Vec<Vec3> = [0, 5]
                .iter()
                .map(|k| body_at(&y.w, body_of(&y.w, y.w.souls[*k])))
                .collect();
            let (bx, bz) = (y.x, y.z);
            let rel = |f: Vec3| ((f.x / 1000 - bx) + dx, (f.z / 1000 - bz) + dz2);
            let to = [(0, rel(feet[0])), (5, rel(feet[1]))];
            y.walk(&to, "to where the put is admitted");
            got = y.act(0, "part:put", c, p.clone(), "the joist put again");
        }
        assert_eq!(got.kind, 1, "{slot} seated: {got:?}");
        let (parent, at, _) = where_is(&y.w, j);
        assert_eq!(
            (parent, at),
            (Some(y.id("deck-bay")), Some(y.slots[slot])),
            "the joist in {slot}"
        );
        let mut both = high.to_vec();
        both.sort();
        assert_eq!(y.joined(j), both, "{slot}: one joint to each 1.8 m beam");
        y.leave(0, c);
        y.leave(5, c);
    }
}

/// The slot `node` is in, and the turn of its own pose there.
fn yaw_in_slot(w: &Seeded, node: Id) -> (Option<u64>, Quat) {
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    let n = t.node(t.handle(node).unwrap()).unwrap();
    (n.slot(), n.place().unwrap().orientation)
}

/// Whether two turns are the same (a unit quaternion and its negation are one turn).
fn same_turn(a: Quat, b: Quat) -> bool {
    let (p, q) = (a.parts(), b.parts());
    let d = |s: i64| (0..4).map(|k| (p[k] - s * q[k]).abs()).max().unwrap();
    d(1).min(d(-1)) <= Quat::IDENTITY.parts()[0] / 10_000
}

/// FOR-FABLE 10, slots that declare a turn, in a served world by Souls' intents: the deck bay's two upright slots
/// declare `turn_mdeg: 90000` (its entry, changed for this test). Frame 1 stands loose on `upright_a`'s place turned
/// 90°, frame 2 on `upright_b`'s turned 270° (the half turn from it; a 12 ft frame is the same either way,
/// `symmetry` `front_back`). Two take each frame from beside its edges and put it in its slot: frame 1 is seated turned
/// 90° in it, frame 2 at the half turn, 270°, the nearer to how it is held, as a slot with no turn seats at 0 and 180.
#[test]
fn deck_slots_that_declare_a_turn_seat_their_frames_turned_90_and_the_half_turn_270() {
    let turns = [("deck-frame-1", 90_000), ("deck-frame-2", 270_000)];
    let mut y = Yard::serve_edited("deckturn", 5, |d, facts| {
        let path = d.join("entries/deck_bay.json");
        let mut bay = json::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let json::Value::Obj(top) = &mut bay else {
            panic!("an entry")
        };
        let (_, json::Value::Obj(slots)) = top.iter_mut().find(|(k, _)| k == "slots").unwrap()
        else {
            panic!("its slots")
        };
        for (name, s) in slots.iter_mut() {
            if let (true, json::Value::Obj(s)) = (name.starts_with("upright_"), s) {
                s.push(("turn_mdeg".into(), json::Value::Int(90_000)));
            }
        }
        std::fs::write(&path, bay.to_json()).unwrap();
        let mut f = json::parse(&facts).unwrap();
        let json::Value::Obj(top) = &mut f else {
            panic!("facts")
        };
        let (_, json::Value::Arr(things)) = top.iter_mut().find(|(k, _)| k == "things").unwrap()
        else {
            panic!("things")
        };
        for t in things.iter_mut() {
            let json::Value::Obj(t) = t else { continue };
            let id = t
                .iter()
                .find(|(k, _)| k == "id")
                .and_then(|(_, v)| v.str())
                .map(str::to_owned);
            if let Some((_, yaw)) = turns.iter().find(|(n, _)| Some(*n) == id.as_deref())
                && let Some((_, json::Value::Arr(pose))) = t.iter_mut().find(|(k, _)| k == "pose")
            {
                pose[3] = json::Value::Int(i128::from(*yaw));
            }
        }
        f.to_json()
    });
    for ((frame, yaw), (dz, (a, b), slot)) in turns
        .into_iter()
        .zip([(-1_448, (1, 2), "upright_a"), (1_448, (3, 4), "upright_b")])
    {
        // Beside its edges: 1.06 m either side of its middle along its own x, turned as it stands.
        let q = Quat::from_yaw_mdeg(yaw).unwrap();
        let e = q.rotate(v3(1_060_000, 0, 0)).unwrap();
        let (ex, ez) = (e.x / 1000, e.z / 1000);
        y.walk(
            &[(a, (ex, dz + ez)), (b, (-ex, dz - ez))],
            "beside a turned frame's edges",
        );
        let hold = y.crew(a, &[b]);
        let f = y.id(frame);
        assert!(
            same_turn(yaw_in_slot(&y.w, f).1, q),
            "{frame} stands turned {yaw} mdeg"
        );
        y.ok(
            a,
            "part:take",
            hold,
            Yard::part(f),
            "a turned 12 ft frame taken",
        );
        let p = y.slot_in(slot, &[]);
        y.ok(a, "part:put", hold, p, slot);
        let (in_slot, turn) = yaw_in_slot(&y.w, f);
        println!("{frame} in slot {in_slot:?} turned {:?}", turn.parts());
        assert_eq!(in_slot, Some(y.slots[slot]), "{frame} in {slot}");
        assert!(
            same_turn(turn, q),
            "{frame} seated turned {yaw} mdeg in {slot}: {:?}",
            turn.parts()
        );
    }
}

/// FOR-FABLE 10, a creator's place into a slot that declares a turn: the frame stand's slot `frame_1` declares
/// `turn_mdeg: 90000` (its entry, changed for this test). A creator places two stands on the open ground and a rack
/// upright into each one's `frame_1`: the first given no turn is seated turned 90°, the second given 270° (the half turn
/// from the slot's; an upright is the same either way) is seated at 270°, as a crew's put would seat them.
#[test]
fn deck_a_creators_place_into_a_slot_that_declares_a_turn_seats_the_part_turned_so() {
    let d = scratch("deckplace");
    let (facts, _) = deck_world(&d);
    let path = d.join("entries/frame_stand.json");
    let mut stand = json::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let json::Value::Obj(top) = &mut stand else {
        panic!("an entry")
    };
    let (_, json::Value::Obj(slots)) = top.iter_mut().find(|(k, _)| k == "slots").unwrap() else {
        panic!("its slots")
    };
    let (_, json::Value::Obj(first)) = slots.iter_mut().find(|(k, _)| k == "frame_1").unwrap()
    else {
        panic!("frame_1")
    };
    first.push(("turn_mdeg".into(), json::Value::Int(90_000)));
    std::fs::write(&path, stand.to_json()).unwrap();
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let w = seed_entries(
        &d,
        &facts,
        1,
        ((x - 4_000) / 1000, (z - 5_000) / 1000),
        Some(&d.join("entries")),
    );
    let (creator_id, creator_actor) = creator(0xd7);
    static_creator(&w, creator_id);
    let socket = d.join("s");
    let s = serve_with(&w, &socket, None);
    s.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let mut world = connect_socket(&socket);
    world
        .set_read_timeout(Some(Duration::from_secs(60)))
        .unwrap();
    let (mut edits, mut planned) = (0, 0);
    let mut creator_edit = |op: Op| loop {
        edits += 1;
        let bytes = edit_intent(&w, creator_actor, edits, planned, op.clone());
        world
            .write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
            .unwrap();
        world.write_all(&bytes).unwrap();
        let got = socket_answer(&mut world);
        planned = planned.max(got.version);
        if got.reason != "edit.stale" {
            return got;
        }
    };
    let g = w.ground;
    let stand_kind = rules
        .kinds
        .keys()
        .find(|k| k.starts_with("mars:frame_stand@"))
        .expect("the stand's kind")
        .clone();
    for (k, yaw) in [(0, 0), (1, 270_000)] {
        let got = creator_edit(Op::Place {
            name: 1,
            kind: Name::new(&stand_kind).unwrap(),
            parent: Ref::Node(g),
            at: Spot {
                slot: None,
                position: v3((x - 3_000 + k * 6_000) * 1000, 0, (z + 7_000) * 1000),
                orientation: Quat::IDENTITY,
                support: Support::Surface {
                    surface: g,
                    height: 0,
                },
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        });
        assert_eq!(got.kind, 1, "a frame stand commits: {got:?}");
        let stand = got.names[&1];
        let mut op = upright(&w, &rules, Some((stand, 1)), 0, 0);
        let given = Quat::from_yaw_mdeg(yaw).unwrap();
        if let Op::Place { at, .. } = &mut op {
            at.orientation = given;
        }
        let got = creator_edit(op);
        assert_eq!(
            got.kind, 1,
            "an upright in the stand's frame_1 commits: {got:?}"
        );
        let (slot, turn) = yaw_in_slot(&w, got.names[&1]);
        let want = Quat::from_yaw_mdeg(if yaw == 0 { 90_000 } else { 270_000 }).unwrap();
        println!(
            "given {yaw} mdeg: seated in slot {slot:?} turned {:?}",
            turn.parts()
        );
        assert_eq!(slot, Some(1), "in frame_1");
        assert!(
            same_turn(turn, want),
            "given {yaw} mdeg, seated at {:?}",
            turn.parts()
        );
    }
}

impl Yard {
    /// Frames 1 and 2 taken where they stand and put in `upright_a` and `upright_b` by Souls 2 and 3, and 4 and 5,
    /// each pair staying to hold its frame ([`Yard::frame`]'s first step). → the two hold crews
    fn frames_held(&mut self) -> [Id; 2] {
        let mut holds = Vec::new();
        for (frame, dz, (a, b), slot) in [
            ("deck-frame-1", -1_448, (1, 2), "upright_a"),
            ("deck-frame-2", 1_448, (3, 4), "upright_b"),
        ] {
            self.walk(
                &[(a, (1_060, dz)), (b, (-1_060, dz))],
                "beside a frame's edges",
            );
            let hold = self.crew(a, &[b]);
            let f = self.id(frame);
            self.ok(a, "part:take", hold, Self::part(f), "a 12 ft frame taken");
            let p = self.slot_in(slot, &[]);
            self.ok(a, "part:put", hold, p, slot);
            holds.push(hold);
        }
        [holds[0], holds[1]]
    }

    /// Souls 1 and 6 at the left 0.5 m beam's ends take it where it lies. → their crew, holding it lifted
    fn low_beam_taken(&mut self) -> Id {
        self.walk(
            &[(0, (-1_072, -BAY_BEAM_END)), (5, (-1_072, BAY_BEAM_END))],
            "Souls 1 and 6 to the left 0.5 m beam's ends",
        );
        let c = self.crew(0, &[5]);
        let b = self.id("deck-beam-low-l");
        self.ok(
            0,
            "part:take",
            c,
            Self::part(b),
            "the left 0.5 m beam taken",
        );
        c
    }
}

/// The phases crew `crew`'s tracks were said in (`souls:carry-track` field 3), in order.
fn track_phases(w: &Seeded, crew: Id) -> Vec<String> {
    logged(w)
        .iter()
        .flat_map(|p| p.effects.iter())
        .flat_map(|e| e.events.iter().flatten())
        .filter(|ev| {
            ev.name.as_str() == "souls:carry-track" && ev.fields.get(&1) == Some(&crew.to_value())
        })
        .filter_map(|ev| match ev.fields.get(&3) {
            Some(Value::Text(t)) => Some(t.as_str().to_owned()),
            _ => None,
        })
        .collect()
}

/// Waits (at most 20 s of world time) until crew `crew`'s tracks have been said in `phase` (the world's end of a step), and fails
/// otherwise: a test's next command waits on the world, never on a clock.
fn track_said(w: &Seeded, crew: Id, phase: &str) {
    let c = clock_of(&w.dir).expect("track waits use the test clock");
    let from = c.lock().unwrap().tick;
    while !track_phases(w, crew).iter().any(|p| p == phase) {
        assert!(
            c.lock().unwrap().tick - from < 20_000_000 / TICK_US,
            "no {phase} of {}: {:?}",
            crew.counter(),
            track_phases(w, crew)
        );
        pass(w, Duration::from_millis(100));
    }
}

/// The turn of `node` in the open ground's frame.
fn turn_on_ground(w: &Seeded, node: Id) -> Quat {
    let (copy, _) = served_copy(w);
    let t = copy.tree();
    sim::ground::scene::xform_to(t, t.handle(node).unwrap(), t.handle(w.ground).unwrap())
        .unwrap()
        .rot
}

/// N4 item 4, a frame lowered out of its slot, in a served world by Souls' intents: frames 1 and 2 stand in their slots,
/// each held by its crew of two; the left 0.5 m beam is seated, joining both. Frame 1's crew asks `part:lower`: refused
/// `support.none` (the beam is braced by it), and it stays in its slot. The beam's crew unseats it, carries it 2 m west
/// and sets it down. Asked again, frame 1 is unseated and laid down on its turning track (`souls:lower`, then its
/// crew's grips `souls:released`): it lies on the open ground, its up axis now level.
#[test]
fn deck_a_frame_lowered_out_of_its_slot_is_refused_while_a_beam_braces_it_then_laid_down() {
    let mut y = Yard::serve("decklower", 6);
    let [hold, _] = y.frames_held();
    let (bay, frame) = (y.id("deck-bay"), y.id("deck-frame-1"));
    let beams = y.low_beam_taken();
    let p = y.slot_in("beam_low_l", &[]);
    y.ok(0, "part:put", beams, p, "beam_low_l");
    let beam = y.id("deck-beam-low-l");
    assert_eq!(joints_at(&y.w, beam), 2, "the beam joins both frames");
    // Toward the bay's outside (-z), so it lies clear of the bay.
    let toward = y.at(0, -1_448 - 4_000);
    let lower = || BTreeMap::from([(3, Value::Array(vec![int(toward.x), int(0), int(toward.z)]))]);
    let got = y.act(
        1,
        "part:lower",
        hold,
        lower(),
        "frame 1 lowered while the beam braces it",
    );
    assert_eq!(
        (got.kind, got.reason.as_str()),
        (2, "support.none"),
        "{got:?}"
    );
    assert_eq!(
        where_is(&y.w, frame).0,
        Some(bay),
        "frame 1 stays in its slot"
    );

    y.ok(
        0,
        "part:unseat",
        beams,
        Yard::part(beam),
        "the beam unseated",
    );
    y.walk(
        &[(0, (-3_072, -1_547)), (5, (-3_072, 1_547))],
        "the beam carried 2 m west",
    );
    y.ok(
        0,
        "carry:set-down",
        beams,
        BTreeMap::new(),
        "the beam set down",
    );
    assert_eq!(
        where_is(&y.w, beam).0,
        Some(y.w.ground),
        "the beam on the open ground"
    );

    y.ok(
        1,
        "part:lower",
        hold,
        lower(),
        "frame 1 lowered out of its slot",
    );
    let (phase, _) = grips_said(&y.w, hold, |p, _| p == "souls:released");
    println!("frame 1's crew's grips: {phase}");
    let tracks = track_phases(&y.w, hold);
    println!("frame 1's crew's tracks: {tracks:?}");
    assert!(
        tracks.iter().any(|n| n == "souls:lowered"),
        "laid down on its track, ended `souls:lowered`: {tracks:?}"
    );
    assert_eq!(
        where_is(&y.w, frame).0,
        Some(y.w.ground),
        "out of its slot, on the open ground"
    );
    let up = turn_on_ground(&y.w, frame)
        .rotate(v3(0, 1_000_000, 0))
        .unwrap();
    println!("frame 1's up axis now {up:?}");
    assert!(up.y.abs() < 100_000, "it lies: its up axis level, {up:?}");
}

/// N4 item 4, `carry-turn-blocked`, in a served world by Souls' intents: a creator stands a wall (1 m long, 2.5 m
/// tall) 0.9 m north of the plywood sheet lying 5 m east of the bay. Souls 2 and 3 take the sheet from its ends and,
/// once the world has it lifted, ask a quarter turn: its swept load (or a carrier's way round it) meets the wall, so
/// it is refused `carry-turn-blocked` before anything moves, saying what it meets; the crew's node and both carriers
/// stand where they were.
#[test]
fn deck_a_carried_sheet_turned_into_a_wall_is_refused_before_anything_moves() {
    let d = scratch("deckturnblock");
    let (facts, _) = deck_world(&d);
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    let w = seed_entries(
        &d,
        &facts,
        3,
        ((x - 4_000) / 1000, (z - 5_000) / 1000),
        Some(&d.join("entries")),
    );
    let (creator_id, creator_actor) = creator(0xd8);
    static_creator(&w, creator_id);
    let socket = d.join("s");
    let s = serve_clocked(&w, &socket);
    s.line("listening ", 120);
    let mut world = connect_socket(&socket);
    world
        .set_read_timeout(Some(Duration::from_secs(60)))
        .unwrap();
    let bytes = edit_intent(
        &w,
        creator_actor,
        1,
        0,
        wall(&w, (x + 5_000) * 1000, (z - 900) * 1000),
    );
    world
        .write_all(&u32::try_from(bytes.len()).unwrap().to_be_bytes())
        .unwrap();
    world.write_all(&bytes).unwrap();
    clock_sent(&world, clock_of(&w.dir).as_ref(), creator_id, 1);
    let got = socket_answer(&mut world);
    assert_eq!(got.kind, 1, "the wall commits: {got:?}");
    let sheet = served_nodes(&d, &facts)["plywood-sheet"];
    let g = w.ground;
    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    for (k, dx) in [(1, -1_264), (2, 1_264)] {
        hands[k].walk_to(g, v3((x + 5_000 + dx) * 1000, 0, z * 1000));
    }
    for k in [1, 2] {
        let got = socket_end(&mut hands[k].s);
        assert_eq!(got.kind, 1, "Soul {} at the sheet's end: {got:?}", k + 1);
    }
    let body = body_of(&w, w.souls[2]);
    let got = hands[1].act(
        "activity:offer",
        g,
        BTreeMap::from([
            (1, pinned_activity(&w, "mars:carry_activity")),
            (2, Value::Text(Name::new("mars:front").unwrap())),
            (3, Value::Array(vec![body.to_value()])),
        ]),
    );
    assert_eq!(got.kind, 1, "offered: {got:?}");
    let crew = created_by(&w, &got.entries, "mars:carry_activity@");
    let got = hands[2].act("activity:accept", crew, BTreeMap::new());
    assert_eq!(got.kind, 1, "accepted: {got:?}");
    let got = hands[1].act("part:take", crew, BTreeMap::from([(1, sheet.to_value())]));
    assert_eq!(got.kind, 1, "the sheet taken: {got:?}");
    // The take lifts it on a track: the turn is asked once the world has it lifted (else `carry-lifting`).
    track_said(&w, crew, "souls:lifted");
    let bodies = [body_of(&w, w.souls[1]), body];
    let feet = || bodies.map(|b| body_at(&w, b));
    let (before, at) = (feet(), where_is(&w, crew).2);
    let got = hands[1].act(
        "carry:turn",
        crew,
        BTreeMap::from([(3, Value::Array(vec![int(0), int(0), int(-1_000_000)]))]),
    );
    println!("the sheet turned a quarter, toward north: {got:?}");
    assert_eq!(
        (got.kind, got.reason.as_str()),
        (2, "carry-turn-blocked"),
        "{got:?}"
    );
    assert!(got.detail.contains("meets"), "says what it meets: {got:?}");
    assert_eq!(
        where_is(&w, crew).2,
        at,
        "the crew's node (the sheet rides it) where it was"
    );
    assert_eq!(
        where_is(&w, sheet).0,
        Some(crew),
        "the sheet still in its crew's hands"
    );
    assert_eq!(feet(), before, "both carriers where they were");
}

/// A deck's floor, a kind of this test's own: 3 m by 2 m, its top 0.4 m above the ground (more than a step: not ground
/// cover, so the open ground is cut round it), with no box of its own.
const DECK_FLOOR: &str = r#"{"format": "souls-entry/1", "kind": "mars:deck_floor", "owner": "thing",
  "geometry": {"bounds_mm": [3000, 400, 2000], "floors": [{"top_mm": 400, "size_mm": [3000, 2000]}]},
  "text": {"card": "card"}, "card": {"text": "card"}}"#;

/// #7758, A3 (racks first, never racks only): a plywood sheet turned by two Souls at a deck's edge. Souls 2 and 3 take
/// the sheet lying 5 m east of the bay from its ends, on the open ground beside a deck's floor (its middle 2.9 m south
/// of the sheet's, where the ground's cut round it leaves them room to stand), and ask a quarter turn: one carrier's way
/// round the sheet would cross the deck's edge, off the ground it stands on. Nothing is in the way on the plan (the
/// deck has no box), so it is not refused as meeting something; it is refused `carry-turn-blocked` by the support rule
/// (`level-chord.unsupported`) before anything moves, and the crew's node and both carriers stand where they were.
/// Without the rule the same turn is taken (checked by hand on this branch).
#[test]
fn deck_a_carried_sheet_turned_across_a_decks_edge_is_refused_before_anything_moves() {
    let d = scratch("deckturnedge");
    let (facts, _) = deck_world(&d);
    let (x, z) = (testworld::SITE_X, testworld::YARD_Z);
    std::fs::write(d.join("entries/deck_floor.json"), DECK_FLOOR).unwrap();
    let mut f = json::parse(&facts).unwrap();
    let json::Value::Obj(top) = &mut f else {
        panic!("facts")
    };
    let num = |v: i64| json::Value::Int(i128::from(v));
    let floor_ref = "testworld-deck-floor@1";
    for (k, v) in top.iter_mut() {
        match (k.as_str(), v) {
            ("kinds", json::Value::Arr(a)) => a.push(json::Value::Obj(vec![
                ("ref".into(), json::Value::s(floor_ref)),
                (
                    "hash".into(),
                    json::Value::s(&replica::encode::to_hex(&replica::ids::sha256(
                        format!("souls/testworld/{floor_ref}").as_bytes(),
                    ))),
                ),
                ("name".into(), json::Value::s("mars:deck_floor")),
                ("form".into(), json::Value::s("point")),
            ])),
            ("things", json::Value::Arr(a)) => a.push(json::Value::Obj(vec![
                ("id".into(), json::Value::s("deck-floor")),
                ("def".into(), json::Value::s(floor_ref)),
                ("ref".into(), json::Value::s(floor_ref)),
                ("parent".into(), json::Value::Null),
                (
                    "pose".into(),
                    json::Value::Arr([x + 5_000, 0, z + 2_900, 0].map(num).to_vec()),
                ),
                ("scale_ppm".into(), num(1_000_000)),
                ("name".into(), json::Value::s("deck-floor")),
            ])),
            _ => {}
        }
    }
    let facts = f.to_json();
    let w = seed_entries(
        &d,
        &facts,
        3,
        ((x - 4_000) / 1000, (z - 5_000) / 1000),
        Some(&d.join("entries")),
    );
    let socket = d.join("s");
    let s = serve_clocked(&w, &socket);
    s.line("listening ", 120);
    let sheet = served_nodes(&d, &facts)["plywood-sheet"];
    let g = w.ground;
    let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, &w, *s)).collect();
    for (k, dx) in [(1, -1_264), (2, 1_264)] {
        hands[k].walk_to(g, v3((x + 5_000 + dx) * 1000, 0, z * 1000));
    }
    for k in [1, 2] {
        let got = socket_end(&mut hands[k].s);
        assert_eq!(got.kind, 1, "Soul {} at the sheet's end: {got:?}", k + 1);
    }
    let body = body_of(&w, w.souls[2]);
    let got = hands[1].act(
        "activity:offer",
        g,
        BTreeMap::from([
            (1, pinned_activity(&w, "mars:carry_activity")),
            (2, Value::Text(Name::new("mars:front").unwrap())),
            (3, Value::Array(vec![body.to_value()])),
        ]),
    );
    assert_eq!(got.kind, 1, "offered: {got:?}");
    let crew = created_by(&w, &got.entries, "mars:carry_activity@");
    let got = hands[2].act("activity:accept", crew, BTreeMap::new());
    assert_eq!(got.kind, 1, "accepted: {got:?}");
    let got = hands[1].act("part:take", crew, BTreeMap::from([(1, sheet.to_value())]));
    assert_eq!(got.kind, 1, "the sheet taken: {got:?}");
    track_said(&w, crew, "souls:lifted");
    let bodies = [body_of(&w, w.souls[1]), body];
    let feet = || bodies.map(|b| body_at(&w, b));
    let (before, at) = (feet(), where_is(&w, crew).2);
    let got = hands[1].act(
        "carry:turn",
        crew,
        BTreeMap::from([(3, Value::Array(vec![int(0), int(0), int(-1_000_000)]))]),
    );
    println!("the sheet turned a quarter, across the deck's edge: {got:?}");
    assert_eq!(
        (got.kind, got.reason.as_str()),
        (2, "carry-turn-blocked"),
        "{got:?}"
    );
    assert!(
        !got.detail.contains("meets"),
        "not in the way on the plan: {got:?}"
    );
    assert_eq!(where_is(&w, crew).2, at, "the crew's node where it was");
    assert_eq!(
        where_is(&w, sheet).0,
        Some(crew),
        "the sheet still in its crew's hands"
    );
    assert_eq!(feet(), before, "both carriers where they were");
}

#[path = "member_beam.rs"]
mod member_beam;

#[path = "member_part.rs"]
pub(super) mod member_part;

#[test]
fn loose_beam_ground_put_refuses_own_holder_then_retries() {
    use replica::effects::{Body as EffectBody, TransferRec};
    use sim::activity::carry::grips;
    use worldd::engine::holds_on;

    const BEAM: &str = "deck-beam-high-l";
    const BEAM_X: i64 = -1_572;
    let mut y = Yard::serve_edited("plain-ground-put-room", 2, |_, facts| {
        let mut facts = json::parse(&facts).unwrap();
        let json::Value::Obj(top) = &mut facts else {
            panic!("facts");
        };
        let Some((_, json::Value::Arr(things))) = top.iter_mut().find(|(k, _)| k == "things")
        else {
            panic!("things");
        };
        // The neighboring beam overlaps an approach station in the full bay yard.
        things.retain(|thing| {
            let id = thing.get("id").and_then(json::Value::str).unwrap_or("");
            id == BEAM
                || id == "deck-bay"
                || !["deck-", "two-by-four", "plywood-sheet"]
                    .iter()
                    .any(|&prefix| id.starts_with(prefix))
        });
        let frame = things
            .iter_mut()
            .find(|t| t.get("id").and_then(json::Value::str) == Some("deck-bay"))
            .unwrap();
        let json::Value::Obj(fields) = frame else {
            panic!("frame")
        };
        for (key, value) in fields {
            if matches!(key.as_str(), "def" | "ref") {
                *value = json::Value::s("testworld-box@1");
            }
            if key == "id" {
                *value = json::Value::s("local-frame");
            }
        }
        facts.to_json()
    });
    let stock = y.id(BEAM);
    let ground = y.w.ground;
    assert_eq!(where_is(&y.w, stock), (Some(ground), None, y.at(BEAM_X, 0)));
    let stations = [(0, (BEAM_X - 450, 850)), (1, (BEAM_X + 450, -850))];
    y.walk(&stations, "walk to the opposite lateral grips");
    let bodies = [0, 1].map(|k| body_of(&y.w, y.w.souls[k]));
    let crew = y.crew(0, &[1]);
    y.ok(
        1,
        "part:take",
        crew,
        Yard::part(stock),
        "take the loose beam",
    );
    track_said(&y.w, crew, "souls:lifted");

    let feet = bodies.map(|body| body_at(&y.w, body));
    assert_eq!(feet, stations.map(|(_, (x, z))| y.at(x, z)));
    let (before, _) = served_copy(&y.w);
    let held = holds_on(before.tree(), crew).unwrap();
    assert_eq!((held.load, held.phase.as_str()), (stock, grips::CARRY));
    assert_eq!(held.holds.len(), bodies.len());
    assert!(bodies.iter().all(|&id| held.of(id).is_some()));
    let retained = |t: &replica::tree::Tree| {
        [stock, crew].map(|id| {
            let node = t.node(t.handle(id).unwrap()).unwrap();
            (node.parent(), node.slot(), node.place())
        })
    };
    let state = retained(before.tree());
    assert_eq!(state[0].0, Some(crew));

    let mark = logged_all(&y.w).len();
    // The same point can be expressed relative to a translated child.
    let local = BTreeMap::from([
        (1, y.id("local-frame").to_value()),
        (
            3,
            Value::Array(vec![int((BEAM_X - 388) * 1000), int(0), int(0)]),
        ),
    ]);
    for params in [y.ground_at(BEAM_X - 388, 0), local] {
        let bad = y.act(1, "part:put", crew, params, "388 mm toward the west holder");
        assert_eq!(
            (bad.kind, bad.reason.as_str()),
            (2, "part.way-blocked"),
            "{bad:?}"
        );
        assert!(
            bad.detail.contains(&replica::world_model::show(bodies[0])),
            "{bad:?}"
        );
    }
    pass(&y.w, Duration::from_secs(4));

    let puts = |parts: &[replica::effects::Part]| {
        parts
            .iter()
            .flat_map(|p| &p.effects)
            .filter_map(|e| match &e.body {
                EffectBody::Transfer(TransferRec::Leave { node, pose, .. }) if *node == stock => {
                    Some((pose.frame.node, pose.frame.slot, pose.position))
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let refused = logged_all(&y.w);
    assert!(
        puts(&refused[mark..]).is_empty(),
        "refusal transfers the beam"
    );
    let (after, _) = served_copy(&y.w);
    assert_eq!(retained(after.tree()), state);
    assert_eq!(holds_on(after.tree(), crew), Some(held));
    assert_eq!(bodies.map(|body| body_at(&y.w, body)), feet);

    let clear_x = BEAM_X - 82;
    y.ok(
        1,
        "part:put",
        crew,
        y.ground_at(clear_x, 0),
        "retry clear of the holder",
    );
    let landed = y.at(clear_x, 0);
    assert_eq!(
        puts(&logged_all(&y.w)[refused.len()..]),
        [(ground, None, landed)]
    );
    assert_eq!(where_is(&y.w, stock), (Some(ground), None, landed));
    assert_eq!(yaw_in_slot(&y.w, stock).1, Quat::IDENTITY);
}

/// #8774: a load held over a Soul lets it walk off, whichever way it goes. A sheet with no floor of its own and a wide
/// door lie on the ground, each low enough to be stepped over, and Soul 3 stands in the middle of one as a crew takes it.
/// Held, it hung over the Soul, whose every walk ended `act.timed-out`. Now it walks out across the load, past its
/// edge, by its own Soul's command alone. Once out it is held off as anybody beside a load is: a walk back under it
/// ends short of the load's edge by its own width. Then the crew puts the load down.
#[test]
fn i8774_a_soul_under_a_held_load_walks_off_and_does_not_come_back_under_it() {
    // Each load: its name, its bounds, and where along x its carriers stand, mm.
    const LOADS: [(&str, [i64; 3], i64); 2] = [
        ("bare_sheet", [1829, 19, 1219], 1_264),
        ("wide_door", [2100, 40, 1000], 1_400),
    ];
    let place = |k: usize| (5_000, [3_500, -3_500][k]);
    let mut y = Yard::serve_edited("under-held", 3, |d, facts| {
        let entries = d.join("entries");
        let sheet = std::fs::read_to_string(entries.join("plywood_sheet.json")).unwrap();
        let mut f = json::parse(&facts).unwrap();
        for (k, (name, [w, h, l], stand)) in LOADS.iter().enumerate() {
            let mut e = json::parse(&sheet).unwrap();
            let kind = format!("atelier:{name}");
            super::member_steps::set(&mut e, "kind", json::Value::Str(kind.clone()));
            let bounds = format!(r#"{{"bounds_mm":[{w},{h},{l}]}}"#);
            super::member_steps::set(&mut e, "geometry", json::parse(&bounds).unwrap());
            let crew = format!(r#"{{"carry_mm":[[-{stand},0,0],[{stand},0,0]]}}"#);
            super::member_steps::set(&mut e, "crew", json::parse(&crew).unwrap());
            std::fs::write(entries.join(format!("{name}.json")), e.to_json()).unwrap();
            let r = format!("testworld-{name}@1");
            let json::Value::Obj(top) = &mut f else {
                panic!("facts")
            };
            for (key, rows) in top.iter_mut() {
                let json::Value::Arr(rows) = rows else {
                    continue;
                };
                let text = match key.as_str() {
                    "kinds" => format!(
                        r#"{{"ref":"{r}","hash":"{}","name":"{kind}","form":"point"}}"#,
                        replica::encode::to_hex(&replica::ids::sha256(r.as_bytes()))
                    ),
                    "things" => format!(
                        r#"{{"id":"{name}","def":"{r}","ref":"{r}","parent":null,"pose":[{},0,{},0],"scale_ppm":1000000,"name":"{name}"}}"#,
                        testworld::SITE_X + place(k).0,
                        testworld::YARD_Z + place(k).1
                    ),
                    _ => continue,
                };
                rows.push(json::parse(&text).unwrap());
            }
        }
        f.to_json()
    });
    let ground = y.w.ground;
    let off = |y: &Yard, (x, z): (i64, i64)| {
        let (_, at) = super::deck::body_on(&y.w, body_of(&y.w, y.w.souls[2]));
        (at.x / 1000 - y.x - x, at.z / 1000 - y.z - z)
    };
    for (k, (name, [_, _, wide], stand)) in LOADS.into_iter().enumerate() {
        let (x, z) = place(k);
        let load = y.id(name);
        y.walk(
            &[(0, (x - stand, z)), (1, (x + stand, z))],
            "the carriers at its ends",
        );
        y.walk(&[(2, (x + 200, z + 100))], "Soul 3 to its middle");
        let pair = y.crew(0, &[1]);
        y.ok(0, "part:take", pair, Yard::part(load), "taken over Soul 3");
        assert_ne!(where_is(&y.w, load).0, Some(ground), "{name}: held");
        // Across the load to its far side, at a slant.
        y.walk(&[(2, (x - 200, z - 1_700))], "Soul 3 out from under it");
        let to = y.at(x, z);
        y.hands[2].walk_to(ground, to);
        let back = socket_end(&mut y.hands[2].s);
        let (_, dz) = off(&y, (x, z));
        println!("{name}: back under it: {back:?}, {dz} mm from its middle");
        assert_eq!(back.kind, 2, "{name}: not under it again: {back:?}");
        let radius = replica::kinds::sizes::Size::Standard.radius_mm();
        assert!(-dz >= wide / 2 + radius, "{name}: {dz} mm from its middle");
        let down = y.ground_at(x, z);
        y.ok(0, "part:put", pair, down, "put down");
        y.leave(0, pair);
        y.leave(1, pair);
    }
}

/// #9252: two Souls hold a frame up, each beside a post, and a house stands behind it with its corner at one of them. A
/// third walks from along the house's one wall to behind the frame, and back. The shortest way leads round the corner and
/// between the post and the one who holds it, where there is no room, and a holder is never moved. It goes round the
/// holder and loses under 4 s by it.
#[test]
fn i9252_a_walker_goes_round_the_one_who_holds_a_frame() {
    let mut y = Yard::serve_edited("round-holder", 3, |_, facts| {
        let mut facts = json::parse(&facts).unwrap();
        let json::Value::Obj(top) = &mut facts else {
            panic!("facts");
        };
        let Some((_, json::Value::Arr(things))) = top.iter_mut().find(|(k, _)| k == "things")
        else {
            panic!("things");
        };
        things.retain(|thing| {
            let id = thing.get("id").and_then(json::Value::str).unwrap_or("");
            ["deck-bay", "deck-frame-1"].contains(&id)
                || !["deck-", "two-by-four", "plywood-sheet"]
                    .iter()
                    .any(|&prefix| id.starts_with(prefix))
        });
        // 4 m square, its corner 600 mm from the holder, slantwise.
        let house = format!(
            r#"{{"id":"house","def":"testworld-box@1","ref":"testworld-box@1","parent":null,"pose":[{},0,{},0],
                "scale_ppm":1000000,"solids":[[0,0,2000,2000,0,0,1980,1,0]]}}"#,
            testworld::SITE_X + 636 - 2_000,
            testworld::YARD_Z - 1_872 - 2_000
        );
        things.push(json::parse(&house).unwrap());
        facts.to_json()
    });
    let held = [(1, (1_060, -1_448)), (2, (-1_060, -1_448))];
    y.walk(&held, "beside the frame's posts");
    let hold = y.crew(1, &[2]);
    let frame = y.id("deck-frame-1");
    y.ok(1, "part:take", hold, Yard::part(frame), "the frame taken");
    let p = y.slot_in("upright_a", &[]);
    y.ok(1, "part:put", hold, p, "the frame stood in its place");
    let (one, other) = ((1_000, -4_500), (-2_500, -400));
    for (from, to) in [(one, other), (other, one)] {
        y.walk(&[(0, from)], "to the start");
        let t = world_tick(&y.w);
        y.walk(&[(0, to)], "past the holder");
        let took = world_tick(&y.w) - t;
        let feet = |k: usize| body_at(&y.w, body_of(&y.w, y.w.souls[k]));
        println!(
            "#9252: from {from:?} to {to:?} in {took} ticks, to {:?}",
            feet(0)
        );
        for (k, (dx, dz)) in held {
            let at = y.at(dx, dz);
            assert!(
                apart_mm(feet(k), at) <= 400,
                "Soul {} holds on: {:?}",
                k + 1,
                feet(k)
            );
        }
        // 6.7 m past the corner, 96 ticks, and 80 more.
        assert!(took <= 176, "{from:?} to {to:?}: {took} ticks");
    }
}

#[test]

fn trial_sweep() {
    for hx in [1_060, 1_120, 1_180] {
    let mut y = Yard::serve_edited(&format!("sweep{hx}"), 3, |_, facts| {
        let mut facts = json::parse(&facts).unwrap();
        let json::Value::Obj(top) = &mut facts else {
            panic!("facts");
        };
        let Some((_, json::Value::Arr(things))) = top.iter_mut().find(|(k, _)| k == "things")
        else {
            panic!("things");
        };
        things.retain(|thing| {
            let id = thing.get("id").and_then(json::Value::str).unwrap_or("");
            ["deck-bay", "deck-frame-1"].contains(&id)
                || !["deck-", "two-by-four", "plywood-sheet"]
                    .iter()
                    .any(|&prefix| id.starts_with(prefix))
        });
        // 4 m square, its corner 600 mm from the holder, slantwise.
        let house = format!(
            r#"{{"id":"house","def":"testworld-box@1","ref":"testworld-box@1","parent":null,"pose":[{},0,{},0],
                "scale_ppm":1000000,"solids":[[0,0,2000,2000,0,0,1980,1,0]]}}"#,
            testworld::SITE_X + 636 - 2_000,
            testworld::YARD_Z - 1_872 - 2_000
        );
        things.push(json::parse(&house).unwrap());
        facts.to_json()
    });
    let held = [(1, (hx, -1_448)), (2, (-1_060, -1_448))];
    y.walk(&held, "beside the frame's posts");
    let hold = y.crew(1, &[2]);
    let frame = y.id("deck-frame-1");
    y.ok(1, "part:take", hold, Yard::part(frame), "the frame taken");
    let p = y.slot_in("upright_a", &[]);
    y.ok(1, "part:put", hold, p, "the frame stood in its place");
    for a in [(1_000, -4_500), (2_000, -5_000), (3_600, -5_500), (3_600, -3_500), (3_600, -2_200)] {
        for b in [(-2_500, -400), (-1_500, 400), (0, 600), (0, -700), (800, 800)] {
            for (from, to) in [(a, b), (b, a)] {
                y.walk(&[(0, from)], "to the start");
                let t = world_tick(&y.w);
                y.walk(&[(0, to)], "past the holder");
                let took = world_tick(&y.w) - t;
                println!("SWEEP {hx} {from:?} {to:?} {took}");
            }
        }
    }
    }
}
