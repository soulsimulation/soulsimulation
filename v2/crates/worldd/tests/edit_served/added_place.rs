//! Served: a release adds a place to what a kind already has. A made-up shelf and a made-up bench are the world's from its
//! facts, which give them their places (so the kind's pin holds those places and no others); a made-up rack is the
//! world's by its entry alone. The release gives each a third place, and a Soul asks for it: of one that stood already,
//! and of one placed after. What it puts there stands at the place's point, on the old one as on the new. A shelf that
//! has fewer places than its kind says so, before anybody walks. A case, as the facts have a bookcase, lists beside its
//! places where one stands before it, under the number the release's place wants: the place gets it, and the point is
//! kept under the next.
use super::*;

const PUT: &str = r#"{ "who": "anyone", "starts": "act",
  "takes": { "thing": { "type": "thing", "select": { "of": "things", "in": "held", "anchor": "me",
    "order": "nearest", "rank": 1 } } },
  "needs": [{ "need": "held_by_actor", "thing": { "arg": "thing" } }],
  "steps": [{ "step": "walk_to", "point": "front" }],
  "effects": [{ "change": "reparent", "what": { "arg": "thing" }, "into": "PLACE", "event": "put" }] }"#;
const MAKE: &str = r#"{ "who": "anyone", "starts": "act", "steps": [{ "step": "walk_to", "point": "front" }],
  "effects": [{ "change": "create", "kind": "test:crate", "into": "PLACE", "event": "made" }] }"#;
const SIT: &str = r#"{ "who": "anyone", "starts": "act", "needs": [{ "need": "slot_free", "slot": "PLACE" }],
  "steps": [{ "step": "walk_to", "point": "front" }, { "step": "sit", "slot": "PLACE" }],
  "effects": [{ "change": "reparent", "what": "actor", "into": "PLACE", "event": "sat_down" }] }"#;
const CRATE: &str = r#"{ "format": "souls-entry/1", "kind": "test:crate", "owner": "thing",
  "motion": { "how": "one_hand" }, "loose": { "ever": true },
  "points": { "grip": { "role": "grip", "at_mm": [0, 50, 0] } }, "geometry": { "bounds_mm": [150, 150, 150] },
  "forms": { "take": { "who": "anyone", "starts": "act", "needs": [{ "need": "hand", "free": true }], "steps": [],
    "effects": [{ "change": "reparent", "what": "this", "into": "actor_hand", "event": "taken" }] } } }"#;

/// Where the three places of a kind are, mm: the third is the release's.
const PLACES: [(&str, [i64; 3]); 3] = [
    ("left", [-400, 465, 20]),
    ("right", [400, 465, 20]),
    ("middle", [0, 465, 20]),
];

/// The entry of `kind`, a thing with the first `places` of [`PLACES`], each admitting `admits`, and a form to go or put
/// something into each, and one to make something in each.
fn entry(kind: &str, admits: &str, places: usize) -> String {
    let of = &PLACES[..places];
    let sit = match admits {
        "body" => r#""posture": "sit", "#,
        _ => "",
    };
    let slots: Vec<String> = of
        .iter()
        .map(|(name, at)| {
            format!(
                r#""{name}": {{ "admits": "{admits}", {sit}"most": 1, "at_mm": {at:?}, "stand": "front" }}"#
            )
        })
        .collect();
    let all: &[(&str, &str)] = match admits {
        "body" => &[("to", SIT)],
        _ => &[("to", PUT), ("make", MAKE)],
    };
    let forms: Vec<String> = of
        .iter()
        .flat_map(|(name, _)| {
            all.iter().map(move |(verb, form)| {
                format!(r#""{verb}_{name}": {}"#, form.replace("PLACE", name))
            })
        })
        .collect();
    format!(
        r#"{{ "format": "souls-entry/1", "kind": "{kind}", "owner": "thing", "motion": {{ "how": "fixed" }},
  "loose": {{ "ever": true }}, "slots": {{ {} }},
  "points": {{ "front": {{ "role": "stand", "at_mm": [0, 0, 700], "yaw_mdeg": 180000 }} }},
  "geometry": {{ "bounds_mm": [1600, 440, 549] }}, "forms": {{ {} }} }}"#,
        slots.join(", "),
        forms.join(", ")
    )
}

/// Where one stands before a case, mm, as the facts list it: a point that holds nothing.
const FRONT: [i64; 3] = [0, 0, 700];

/// The test world's facts with a shelf at (-30, 27) and a bench at (-26, 27), each with the first two of [`PLACES`], and
/// a smaller shelf at (-38, 27) with the first alone; and a case at (-38, 21) and a smaller one at (-34, 21), likewise,
/// each with [`FRONT`] numbered after its places.
fn facts() -> String {
    let text = testworld::generate(1, 0).unwrap().text;
    let kind = |k: &str, h: &str| {
        let hash = h.repeat(32);
        format!(r#"{{"ref":"{k}@1","hash":"{hash}","name":"test:{k}","form":"point"}}"#)
    };
    let slot = |n: usize| {
        let (name, at) = PLACES[n];
        format!(
            r#"{{"n":{},"id":"{name}","kind":"place","at":{at:?},"yaw":0,"capacity":1}}"#,
            n + 1
        )
    };
    let thing = |id: &str, k: &str, (x, z): (i64, i64), places: usize| {
        let mut slots: Vec<String> = (0..places).map(slot).collect();
        if k == "case" {
            slots.push(format!(
                r#"{{"n":{},"id":"browse","kind":"stand","at":{FRONT:?},"yaw":180000,"capacity":1}}"#,
                places + 1
            ));
        }
        format!(
            r#"{{"id":"{id}-{k}","def":"{k}@1","ref":"{k}@1","parent":null,"pose":[{x},0,{z},0],"scale_ppm":1000000,"name":"{k}","slots":[{}],"solids":[[0,0,800,270,0,0,440,0,0]]}}"#,
            slots.join(",")
        )
    };
    let at = |t: &str, list: &str, more: String| {
        let open = format!("\"{list}\":[");
        assert_eq!(t.matches(&open).count(), 1, "one list of {list}");
        let start = t.find(&open).expect("the list") + open.len();
        format!("{}{more},{}", &t[..start], &t[start..])
    };
    let kinds = [kind("shelf", "a1"), kind("bench", "b2"), kind("case", "c3")].join(",");
    let things = [
        thing("old", "shelf", (-30_000, 27_000), 2),
        thing("old", "bench", (-26_000, 27_000), 2),
        thing("small", "shelf", (-38_000, 27_000), 1),
        thing("old", "case", (-38_000, 21_000), 2),
        thing("small", "case", (-34_000, 21_000), 1),
    ]
    .join(",");
    at(&at(&text, "kinds", kinds), "things", things)
}

struct Site {
    w: Seeded,
    s: Served,
    hands: [Hand; 2],
    god: (Ws, Actor, u64, u64),
    made: BTreeMap<String, Id>,
}

impl Site {
    async fn open(tag: &str) -> Site {
        let d = scratch(tag);
        let shipped = closed_public::entries(&d);
        for (name, text) in [
            ("shelf", entry("test:shelf", "thing", 2)),
            ("bench", entry("test:bench", "body", 2)),
            ("rack", entry("test:rack", "thing", 2)),
            ("case", entry("test:case", "thing", 2)),
            ("crate", CRATE.to_owned()),
        ] {
            std::fs::write(shipped.join(format!("{name}.json")), text).unwrap();
        }
        let text = facts();
        let w = seed_entries(&d, &text, 2, (-40, 30), Some(&shipped));
        let nodes = import_eden::load(&text).unwrap().nodes;
        let (c, god) = creator(0xc9);
        record(&d.join("bucket"), &w, c);
        let (s, hands, ws) = Site::up(&w, god, [0, 0], "s").await;
        let made = [
            "old shelf",
            "old bench",
            "small shelf",
            "old case",
            "small case",
        ]
        .map(|k| (k.to_owned(), nodes[&k.replace(' ', "-")]));
        let mut site = Site {
            w,
            s,
            hands,
            god: (ws, god, 0, 0),
            made: made.into(),
        };
        site.place("old rack", "test:rack", -34, 27).await;
        site.place("other rack", "test:rack", -42, 25).await;
        site.place("placed case", "test:case", -42, 20).await;
        site.place("crate 4", "test:crate", -32, 33).await;
        for n in 0..4 {
            site.place(&format!("crate {n}"), "test:crate", -32 + n, 31)
                .await;
        }
        site
    }

    /// Served on the test clock: what is taken and put is solid, so each waits for walkers' maps made off the clock.
    async fn up(w: &Seeded, god: Actor, at: [u64; 2], name: &str) -> (Served, [Hand; 2], Ws) {
        let socket = w.dir.with_file_name(name);
        let bucket = w.dir.with_file_name("bucket");
        let s = serve_env(w, &socket, Some(&bucket), &[("WORLDD_TEST_CLOCK", "1")]);
        on_test_clock(w, &socket);
        s.line("listening ", 120);
        let (url, tokens) = gateway(&socket, &[god]).await;
        let ws = sign_in(&url, &tokens[0]).await;
        let hands = [0, 1].map(|n| {
            let mut hand = Hand::new(&socket, w, w.souls[n]);
            hand.sequence = hand.sequence.max(at[n]);
            hand
        });
        (s, hands, ws)
    }

    /// The world stops, `between`, and starts again.
    async fn again(&mut self, name: &str, between: impl FnOnce(&Path)) {
        self.s.child.kill().unwrap();
        self.s.child.wait().unwrap();
        between(&self.w.dir);
        let at = [self.hands[0].sequence, self.hands[1].sequence];
        (self.s, self.hands, self.god.0) = Site::up(&self.w, self.god.1, at, name).await;
    }

    /// How many times each thing's places were written in the log.
    fn written(&self) -> BTreeMap<Id, usize> {
        let mut times = BTreeMap::new();
        served_copy_by(&self.w, &mut |_, part| {
            for e in &part.effects {
                let replica::effects::Body::Changes(cs) = &e.body else {
                    continue;
                };
                for c in cs {
                    if let replica::effects::Change::Set { node, field, .. } = &c.change
                        && *field == import_eden::F_SLOTS
                    {
                        *times.entry(*node).or_default() += 1;
                    }
                }
            }
        });
        times
    }

    /// The world's pin of the kind `plain`, else the one its creator's copy names it by.
    fn pinned(&self, plain: &str) -> Name {
        let of = |k: &str| replica::world_model::plain(k) == plain;
        let header = std::fs::read(self.w.dir.join("header")).unwrap();
        let header = replica::effects::Header::read(&header).unwrap();
        let pinned = header.kinds.into_iter().find(|k| of(k.as_str()));
        pinned.unwrap_or_else(|| {
            let (_, rules) = served_copy(&self.w);
            let k = rules.kinds.keys().find(|k| of(k.as_str()));
            Name::new(k.expect("a kind of the world")).unwrap()
        })
    }

    /// A thing the creator places on the ground, accepted.
    async fn place(&mut self, name: &str, kind: &str, x: i64, z: i64) {
        let (position, height) = (v3(x * M, 0, z * M), 0);
        let surface = self.w.ground;
        let at = Spot {
            slot: None,
            position,
            orientation: Quat::IDENTITY,
            support: Support::Surface { surface, height },
        };
        let got = self.placed(kind, surface, at).await;
        assert_eq!(got.kind, 1, "{name} placed: {got:?}");
        self.made.insert(name.to_owned(), got.names[&1]);
    }

    /// The answer to a creator's place of a `kind` into slot `slot` of `on`.
    async fn place_into(&mut self, kind: &str, on: &str, slot: u64) -> Got {
        let at = Spot {
            slot: Some(slot),
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::Slot,
        };
        self.placed(kind, self.made[on], at).await
    }

    async fn placed(&mut self, kind: &str, parent: Id, at: Spot) -> Got {
        let kind = self.pinned(kind);
        let (ws, god, sequence, version) = &mut self.god;
        let Actor::Creator(who) = *god else {
            panic!("the creator");
        };
        loop {
            *sequence += 1;
            let op = Op::Place {
                name: 1,
                kind: kind.clone(),
                parent: Ref::Node(parent),
                at,
                audience: Audience::Everyone,
                fields: BTreeMap::new(),
            };
            put(ws, edit_intent(&self.w, *god, *sequence, *version, op)).await;
            let clock = clock_of(&self.w.dir).expect("served on the test clock");
            clock.lock().unwrap().sent_one();
            clock.lock().unwrap().until_answered(who, *sequence);
            let got = read_answer(&next(ws).await);
            *version = (*version).max(got.version);
            if got.reason != "edit.stale" {
                return got;
            }
        }
    }

    fn act(&mut self, who: usize, verb: &str, on: &str) -> Got {
        self.hands[who].act(verb, self.made[on], BTreeMap::new())
    }

    fn walk(&mut self, who: usize, x: i64, z: i64) {
        self.hands[who].walk_to(self.w.ground, v3(x * M, 0, z * M));
        let got = socket_end(&mut self.hands[who].s);
        assert_eq!(got.kind, 1, "Soul {who} walks to {x}, {z}: {got:?}");
    }

    /// The points at which things stand in place `slot` of `on`, mm in its own frame.
    fn points(&self, on: &str, slot: u64) -> Vec<[i64; 3]> {
        let copy = served_copy(&self.w).0;
        let tree = copy.tree();
        let holder = tree.handle(self.made[on]).unwrap();
        let mut at = Vec::new();
        for c in tree.children(holder).unwrap_or(&[]) {
            if tree.node(*c).unwrap().slot() == Some(slot) {
                let x = sim::ground::scene::xform_to(tree, *c, holder);
                let p = x.expect("a place its holder has a point for").pos;
                at.push([p.x, p.y, p.z].map(|v| v / 1000));
            }
        }
        at
    }

    /// Every point `on` lists, `[number, x, y, z]`, mm.
    fn listed(&self, on: &str) -> Vec<(u64, [i64; 3])> {
        let copy = served_copy(&self.w).0;
        let tree = copy.tree();
        let holder = tree.handle(self.made[on]).unwrap();
        let points = sim::ground::scene::slot_points(tree, holder, holder).unwrap();
        points
            .into_iter()
            .map(|(n, p)| (n, [p.x, p.y, p.z].map(|v| v / 1000)))
            .collect()
    }

    /// Where Soul `who` is, by the log.
    fn whereabouts(&self, who: usize) -> Vec3 {
        let body = body_of(&self.w, self.w.souls[who]);
        let copy = served_copy(&self.w).0;
        let tree = copy.tree();
        let node = tree.node(tree.handle(body).unwrap()).unwrap();
        node.place().unwrap().position
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_place_a_release_adds_is_a_place_of_what_stands_and_of_what_comes() {
    let mut r = Site::open("added-place").await;
    // The smaller case's own second number is where one stands before it, and its entry has a second place already: so
    // that gave its number up at the first start.
    let [left, right, middle] = PLACES.map(|(_, at)| at);
    assert_eq!(r.listed("small case"), [(1, left), (3, FRONT)]);
    assert_eq!(r.listed("old case"), [(1, left), (2, right), (3, FRONT)]);
    r.again("r", |dir| {
        for (name, admits) in [
            ("shelf", "thing"),
            ("bench", "body"),
            ("rack", "thing"),
            ("case", "thing"),
        ] {
            let file = dir.join("entries").join(format!("test.{name}.json"));
            assert!(file.exists(), "the world's own entry");
            std::fs::write(file, entry(&format!("test:{name}"), admits, 3)).unwrap();
        }
    })
    .await;
    for (n, kind) in ["shelf", "bench", "rack"].into_iter().enumerate() {
        let x = [-30, -26, -34][n];
        r.place(&format!("new {kind}"), &format!("test:{kind}"), x, 35)
            .await;
    }

    // Into the place the release added: a Soul's put, a thing made there, and a creator's own.
    for (n, on) in ["old shelf", "new shelf", "old rack"]
        .into_iter()
        .enumerate()
    {
        r.walk(0, -31, 32);
        let got = r.act(0, "test:take", &format!("crate {n}"));
        assert_eq!(got.kind, 1, "a crate in its hand: {got:?}");
        let got = r.act(0, "test:to_middle", on);
        assert_eq!(got.kind, 1, "{on}: {got:?}");
        assert_eq!(r.points(on, 3), [middle], "{on}: not at its own feet");
    }
    let got = r.act(0, "test:make_middle", "other rack");
    assert_eq!(got.kind, 1, "made there: {got:?}");
    assert_eq!(r.points("other rack", 3), [middle]);
    let got = r.place_into("test:crate", "new rack", 3).await;
    assert_eq!(got.kind, 1, "a creator's own: {got:?}");
    assert_eq!(r.points("new rack", 3), [middle]);

    // The smaller shelf has the first place alone: of the others of its kind it says why not and what to do, to a Soul
    // from where it stands, and to a creator.
    r.walk(0, -31, 32);
    let got = r.act(0, "test:take", "crate 3");
    assert_eq!(got.kind, 1, "a crate in its hand: {got:?}");
    let before = r.whereabouts(0);
    for verb in ["test:to_middle", "test:to_right"] {
        let got = r.act(0, verb, "small shelf");
        assert_eq!(got.reason, "slot-unknown", "{verb}: {got:?}");
        println!("added: the smaller shelf, {verb}: {}", got.detail);
        assert!(got.detail.contains("next: name a place it has (1)"));
    }
    assert_eq!(r.whereabouts(0), before, "nobody walked for it");
    let got = r.place_into("test:crate", "small shelf", 2).await;
    assert_eq!(got.reason, "slot-unknown", "a creator: {got:?}");
    let got = r.act(0, "test:make_middle", "small shelf");
    assert_eq!(got.reason, "slot-unknown", "made there: {got:?}");
    let got = r.act(0, "test:to_left", "small shelf");
    assert_eq!(got.kind, 1, "the place it has: {got:?}");
    assert_eq!(r.points("small shelf", 1), [PLACES[0].1]);
    assert_eq!(
        r.points("small shelf", 2).len() + r.points("small shelf", 3).len(),
        0
    );

    // The cases, whose place in front had the number: the release's place has it now, and the point in front is kept.
    assert_eq!(
        r.listed("old case"),
        [(1, left), (2, right), (4, FRONT), (3, middle)]
    );
    assert_eq!(
        r.listed("placed case"),
        [(1, left), (2, right), (3, middle)]
    );
    assert_eq!(r.listed("small case"), [(1, left), (4, FRONT)]);
    r.walk(0, -31, 32);
    let got = r.act(0, "test:take", "crate 4");
    assert_eq!(got.kind, 1, "a crate in its hand: {got:?}");
    for verb in ["test:to_middle", "test:to_right"] {
        let got = r.act(0, verb, "small case");
        assert_eq!(
            got.reason, "slot-unknown",
            "{verb}: not on the floor in front: {got:?}"
        );
    }
    let got = r.act(0, "test:to_middle", "old case");
    assert_eq!(got.kind, 1, "the old case: {got:?}");
    assert_eq!(r.points("old case", 3), [middle], "in it, not before it");
    let got = r.place_into("test:crate", "placed case", 3).await;
    assert_eq!(got.kind, 1, "a creator's own, in the placed one: {got:?}");
    assert_eq!(r.points("placed case", 3), [middle]);

    // A body's place is read from the entry: the old bench has it as the new one does.
    for (who, on) in [(1, "old bench"), (0, "new bench")] {
        r.walk(who, -27, 32);
        let got = r.act(who, "test:to_middle", on);
        assert_eq!(got.kind, 1, "{on}: {got:?}");
    }

    // The limit: a creator's own place into it on a kind whose places the facts gave goes by the places its pin was
    // made with, and is refused, with what it can do.
    let got = r.place_into("test:crate", "old shelf", 3).await;
    assert_eq!(got.reason, "edit.child-not-admitted", "{got:?}");
    println!("added: a creator's own: {}", got.detail);
    assert!(got.detail.contains("has no 3 (it has 1, 2); next: "));

    // Written once; for the smaller case once at each start whose entry wanted the number of its point.
    let once = r.written();
    assert_eq!(once.get(&r.made["old shelf"]), Some(&1));
    assert_eq!(once.get(&r.made["old rack"]), Some(&1));
    assert_eq!(once.get(&r.made["small shelf"]), None);
    for (case, times) in [("old case", 1), ("placed case", 1), ("small case", 2)] {
        assert_eq!(once.get(&r.made[case]), Some(&times), "{case}");
    }
    r.again("t", |_| {}).await;
    r.place("a crate after", "test:crate", -36, 35).await;
    assert_eq!(r.written(), once, "a second start writes none");
}

/// Trial, never merged (#11651, for L14): a world made from a template, by the live release's own engine. A release adds a
/// place for things to a shelf of its facts, to a rack of its entries and to a case, whose kinds get another hash by it.
/// Things are put into the new places; then the world goes back to that engine.
/// `L27_PINS=1`: this build's plan does not hold such a kind back (`entries.pin-changed`).
#[test]
#[ignore = "trial"]
fn new_a_place_used_and_the_way_back() {
    let live = PathBuf::from(std::env::var_os("LIVE_WORLDD").expect("LIVE_WORLDD"));
    for back in [
        "the release's entries stay",
        "the entries it was made with return",
    ] {
        println!("NEW ===== {back}");
        let tag = if back.starts_with("the r") {
            "plstay"
        } else {
            "plmade"
        };
        there_and_back(&live, tag, tag == "plstay");
    }
}

fn there_and_back(live: &Path, tag: &str, stay: bool) {
    let d = scratch(tag);
    let shipped = closed_public::entries(&d);
    let write = |at: &Path, places: usize| {
        for (name, text) in [
            ("shelf", entry("test:shelf", "thing", places)),
            ("bench", entry("test:bench", "body", 2)),
            ("rack", entry("test:rack", "thing", places)),
            ("case", entry("test:case", "thing", places)),
            ("crate", CRATE.to_owned()),
        ] {
            std::fs::write(at.join(format!("{name}.json")), text).unwrap();
        }
    };
    write(&shipped, 2);
    let text = facts();
    let w = seed_by(live, &d, &text, 2, (-40, 30), Some(&shipped));
    let nodes = import_eden::load(&text).unwrap().nodes;
    let author = creator(0xe7);
    static_creator(&w, author.0);
    let serves = |by: &Path, name: &str| {
        let socket = d.join(name);
        let s = serve_by(by, &w, &socket, None, &[], &[("WORLDD_TEST_CLOCK", "1")]);
        on_test_clock(&w, &socket);
        let said = s.line("listening ", 120);
        println!("NEW {name}: starts: {said}");
        (s, socket)
    };
    let mut at = 20;
    let hand = |socket: &Path, at: &mut u64| {
        let mut h = Hand::new(socket, &w, w.souls[0]);
        h.sequence = *at;
        *at += 100;
        h
    };
    let mut told = 0;
    let mut puts = |socket: &Path, things: &[(&str, i64, i64)]| -> Vec<Id> {
        let (_, rules) = served_copy(&w);
        let header = std::fs::read(w.dir.join("header")).unwrap();
        let header = replica::effects::Header::read(&header).unwrap();
        let ops = (1..).zip(things).map(|(n, (kind, x, z))| {
            let mut op = on_ground(&w, &rules, kind, (x * M, z * M));
            let Op::Place { name, kind: k, .. } = &mut op else {
                unreachable!()
            };
            *name = n;
            // By the pin the world holds, as a creator's page names it.
            let of = |p: &&Name| replica::world_model::plain(p.as_str()) == *kind;
            if let Some(own) = header.kinds.iter().find(of) {
                *k = own.clone();
            }
            op
        });
        let ops: Vec<Op> = ops.collect();
        told += 30;
        let ids = super::member_bay::edit_from(&w, socket, author, told, &ops, false);
        (1..=things.len() as u64).map(|n| ids[&n]).collect()
    };
    let shows = |when: &str, things: &[(&str, Id)]| {
        let copy = served_copy(&w).0;
        let tree = copy.tree();
        for (name, id) in things {
            let Some(h) = tree.handle(*id) else {
                println!("NEW {when}: {name}: GONE");
                continue;
            };
            let n = tree.node(h).unwrap();
            let on = n.parent().and_then(|p| tree.handle(p)).map(|p| {
                let of = tree.node(p).unwrap().kind().as_str().to_owned();
                let x = sim::ground::scene::xform_to(tree, h, p)
                    .map(|x| [x.pos.x, x.pos.y, x.pos.z].map(|v| v / 1000));
                (of, x)
            });
            println!("NEW {when}: {name}: in place {:?} of {on:?}", n.slot());
        }
    };
    let act = |h: &mut Hand, verb: &str, on: Id, name: &str| {
        let got = h.act(verb, on, BTreeMap::new());
        println!(
            "NEW   {verb} {name}: {} {} {}",
            if got.kind == 1 { "done" } else { "REFUSED" },
            got.reason,
            got.detail
        );
        got.kind == 1
    };

    let goes = |h: &mut Hand, x: i64, z: i64| {
        h.walk_to(w.ground, v3(x * M, 0, z * M));
        let got = socket_end(&mut h.s);
        if got.kind != 1 {
            println!(
                "NEW   walk to {x}, {z}: REFUSED {} {}",
                got.reason, got.detail
            );
        }
    };
    let front = [(-30, 28), (-34, 28), (-38, 22)];

    // 0.202 makes the world, and a Soul puts a crate into a place each has.
    let (s, socket) = serves(live, "a");
    let things = puts(
        &socket,
        &[
            ("test:rack", -34, 27),
            ("test:crate", -32, 31),
            ("test:crate", -31, 31),
            ("test:crate", -30, 31),
            ("test:crate", -29, 31),
            ("test:crate", -28, 31),
            ("test:crate", -27, 31),
        ],
    );
    let (rack, crates) = (things[0], &things[1..]);
    let (shelf, case) = (nodes["old-shelf"], nodes["old-case"]);
    let on = [("shelf", shelf), ("rack", rack), ("case", case)];
    let mut h = hand(&socket, &mut at);
    for (n, (name, thing)) in on.iter().enumerate() {
        goes(&mut h, -32 + n as i64, 32);
        assert!(act(&mut h, "test:take", crates[n], "a crate"));
        assert!(act(&mut h, "test:to_left", *thing, name));
    }
    pass(&w, Duration::from_secs(1));
    drop((h, s));
    super::mended_fork::as_made_from_a_template(&w.dir);
    let first = super::mended_fork::files(&w.dir.join("entries"));
    let (s, socket) = serves(live, "b");
    let mut h = hand(&socket, &mut at);
    h.walk_to(w.ground, v3(-31 * M, 0, 32 * M));
    println!(
        "NEW the world from a template on 0.202: walks {}",
        socket_end(&mut h.s).kind
    );
    drop((h, s));

    // The release adds a place, and it is used, on what stood and on one placed since.
    let release = d.join("release");
    std::fs::create_dir_all(&release).unwrap();
    write(&release, 3);
    let (code, said) = entries_cmd("stage", &w.dir, &release);
    println!("NEW stage {code}:\n{said}");
    supervisor::deploy::swap_entries(&w.dir, true).unwrap();
    let (s, socket) = serves(this_build(), "c");
    let newer = puts(&socket, &[("test:rack", -34, 35)])[0];
    let mut h = hand(&socket, &mut at);
    let four = [("shelf", shelf), ("rack", rack), ("case", case)];
    let mut into = Vec::new();
    for (n, (name, thing)) in four.iter().enumerate() {
        goes(&mut h, -29 + n as i64, 32);
        act(&mut h, "test:take", crates[3 + n], "a crate");
        if !act(&mut h, "test:to_middle", *thing, name) {
            act(&mut h, "hands:set-down", crates[3 + n], "a crate");
        }
        into.push((
            [
                "in the shelf's new place",
                "in the rack's new place",
                "in the case's new place",
            ][n],
            crates[3 + n],
        ));
    }
    act(&mut h, "test:make_middle", newer, "the newer rack");
    for (n, name) in [
        "in the shelf's old place",
        "in the rack's old place",
        "in the case's old place",
    ]
    .iter()
    .enumerate()
    {
        into.push((*name, crates[n]));
    }
    shows("on the release", &into);
    pass(&w, Duration::from_millis(500));
    drop((h, s));

    // Back.
    let old = match stay {
        true => live.to_owned(),
        false => super::mended_fork::before_the_list(&d.join("old-build")),
    };
    let (code, said) =
        super::entries_back::done(super::entries_back::back(&w.dir, &old, &d.join("room")));
    println!("NEW back {code}:\n{said}");
    if w.dir.join("entries.back").exists() {
        super::mended_fork::goes_back(&w.dir);
    }
    let now = super::mended_fork::files(&w.dir.join("entries"));
    println!(
        "NEW the entries are {}",
        if now == first {
            "those it was made with"
        } else {
            "the release's"
        }
    );
    let (s, socket) = serves(live, "e");
    pass(&w, Duration::from_secs(2));
    shows("back on 0.202", &into);
    let mut h = hand(&socket, &mut at);
    for (n, (name, thing)) in on.iter().enumerate() {
        goes(&mut h, front[n].0, front[n].1);
        if act(
            &mut h,
            "test:take",
            crates[3 + n],
            "the crate in the new place",
        ) && !act(&mut h, "test:to_middle", *thing, name)
            && !act(&mut h, "test:to_right", *thing, name)
        {
            act(&mut h, "hands:set-down", crates[3 + n], "the crate");
        }
    }
    shows("used on 0.202", &into);
    drop((h, s));
    let (s, _) = serves(live, "f");
    pass(&w, Duration::from_secs(2));
    shows("0.202 again", &into);
    drop(s);
    // And forward once more.
    let (code, said) = entries_cmd("stage", &w.dir, &release);
    println!("NEW stage again {code}:\n{said}");
    if w.dir.join("entries.next").exists() {
        supervisor::deploy::swap_entries(&w.dir, true).unwrap();
    }
    let (s, _) = serves(this_build(), "g");
    pass(&w, Duration::from_secs(1));
    shows("the release again", &into);
    drop(s);
    let _ = std::fs::remove_dir_all(&d);
}

/// Trial, never merged (#11651, for #11599): a kind of a creator's own whose looks name the world's hour in place of a
/// field, and three things of it, on the live release's engine, which starts, takes an edit and lets a Soul walk.
#[test]
#[ignore = "trial"]
fn new_a_clock_by_the_worlds_hour_and_the_way_back() {
    use replica::kinds::defined;
    const CLOCK: &str = r##"{"format":"souls-entry/1","kind":"walls:day_clock","owner":"thing","geometry":{"bounds_mm":[1800,3000,400]},"text":{"card":"a clock that shows the world's time of day"},"card":{"text":"card"},"looks":{"shape":{"shapes":[{"kind":"cyl","at":[0,2000,0],"r":900,"h":100,"pitch":90000,"color":"#f4efe0","segments":48},{"kind":"box","at":[0,550,0],"size":[200,1100,200],"material":"wood"},{"kind":"box","at":[0,2780,64],"size":[90,180,16],"color":"#b02020"},{"kind":"box","at":[390,2675,64],"size":[30,100,16],"color":"#222222","roll":-30000},{"kind":"box","at":[675,2390,64],"size":[30,100,16],"color":"#222222","roll":-60000},{"kind":"box","at":[780,2000,64],"size":[60,180,16],"color":"#222222","roll":-90000},{"kind":"box","at":[675,1610,64],"size":[30,100,16],"color":"#222222","roll":-120000},{"kind":"box","at":[390,1325,64],"size":[30,100,16],"color":"#222222","roll":-150000},{"kind":"box","at":[0,1220,64],"size":[60,180,16],"color":"#222222","roll":-180000},{"kind":"box","at":[-390,1325,64],"size":[30,100,16],"color":"#222222","roll":-210000},{"kind":"box","at":[-675,1610,64],"size":[30,100,16],"color":"#222222","roll":-240000},{"kind":"box","at":[-780,2000,64],"size":[60,180,16],"color":"#222222","roll":-270000},{"kind":"box","at":[-675,2390,64],"size":[30,100,16],"color":"#222222","roll":-300000},{"kind":"box","at":[-390,2675,64],"size":[30,100,16],"color":"#222222","roll":-330000},{"kind":"box","at":[0,2230,84],"size":[80,460,20],"color":"#222222","role":"needle","pivot":[0,2000,84]},{"kind":"box","at":[0,2350,108],"size":[45,700,20],"color":"#1a3a8a","role":"knob","pivot":[0,2000,108]}]},"table":[{"part":"needle","field":"@time_of_day","do":"rotate","axis":"z","range":[0,43200],"to":[0,-360000]},{"part":"knob","field":"@time_of_day","do":"rotate","axis":"z","range":[0,3600],"to":[0,-360000]}]}}"##;
    let live = PathBuf::from(std::env::var_os("LIVE_WORLDD").expect("LIVE_WORLDD"));
    let d = scratch("clk");
    let shipped = closed_public::entries(&d);
    let text = testworld::generate(1, 0).unwrap().text;
    let w = seed_entries(&d, &text, 2, (-40, 30), Some(&shipped));
    let author = creator(0xe7);
    static_creator(&w, author.0);
    let full = defined::read(CLOCK.as_bytes(), &|_| false).unwrap().full;
    let define = Op::Place {
        name: 1,
        kind: Name::new(&defined::kind().0).unwrap(),
        parent: Ref::Node(w.zone),
        at: Spot {
            slot: None,
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::None,
        },
        audience: Audience::Everyone,
        fields: BTreeMap::from([(defined::ENTRY, Value::Bytes(CLOCK.as_bytes().to_vec()))]),
    };
    let put = |x: i64| Op::Place {
        name: 1,
        kind: Name::new(&full).unwrap(),
        parent: Ref::Node(w.ground),
        at: Spot {
            slot: None,
            position: v3(x * M, 0, 24 * M),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: w.ground,
                height: 0,
            },
        },
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let mut first = 1;
    let mut edit = |socket: &Path, op: Op| {
        let ids = super::member_bay::edit_from(&w, socket, author, first, &[op], false);
        first += 30;
        ids[&1]
    };
    let mut clocks = Vec::new();
    for (by, name) in [
        (this_build(), "a"),
        (live.as_path(), "b"),
        (live.as_path(), "c"),
    ] {
        let socket = d.join(name);
        let s = serve_by(by, &w, &socket, None, &[], &[("WORLDD_TEST_CLOCK", "1")]);
        on_test_clock(&w, &socket);
        println!("NEW clock {name}: starts: {}", s.line("listening ", 120));
        if name == "a" {
            edit(&socket, define.clone());
            for x in [-42, -39, -36] {
                clocks.push(edit(&socket, put(x)));
            }
        } else {
            clocks.push(edit(
                &socket,
                put(-33 + 3 * i64::try_from(clocks.len()).unwrap() - 9),
            ));
        }
        let mut h = Hand::new(&socket, &w, w.souls[0]);
        h.sequence = 1000 * clocks.len() as u64;
        h.walk_to(
            w.ground,
            v3(-40 * M + clocks.len() as i64 * 100_000, 0, 31 * M),
        );
        let got = socket_end(&mut h.s);
        let copy = served_copy(&w).0;
        let there = clocks.iter().filter(|c| copy.tree().handle(**c).is_some());
        println!(
            "NEW clock {name}: {} clocks of {} stand, a Soul walks: {} {}",
            there.count(),
            clocks.len(),
            got.kind,
            got.reason
        );
        assert_eq!(got.kind, 1, "{got:?}");
        pass(&w, Duration::from_secs(2));
        drop((h, s));
    }
    let _ = std::fs::remove_dir_all(&d);
}

const LIE: &str = r#"{ "who": "anyone", "starts": "act", "needs": [{ "need": "slot_free", "slot": "PLACE" }],
  "steps": [{ "step": "walk_to", "point": "front" }, { "step": "sit", "slot": "PLACE" }],
  "effects": [{ "change": "reparent", "what": "actor", "into": "PLACE", "event": "fell_asleep" },
    { "change": "link", "link": "sleeper", "from": "actor", "event": "lying_in" }] }"#;

/// A mat for several, by its entry alone, with the first `places` of three to lie in, and the act to get up from it.
fn mat(places: usize) -> String {
    let all = [("left", -800), ("right", 800), ("middle", 0)];
    let slots = all[..places].iter().map(|(n, x)| {
        format!(r#""{n}": {{ "admits": "body", "posture": "lie", "most": 1, "at_mm": [{x}, 80, 0], "stand": "front" }}"#)
    });
    let forms = all[..places]
        .iter()
        .map(|(n, _)| format!(r#""to_{n}": {}"#, LIE.replace("PLACE", n)));
    format!(
        r#"{{ "format": "souls-entry/1", "kind": "test:mat", "owner": "thing", "motion": {{ "how": "fixed" }},
  "loose": {{ "ever": true }}, "slots": {{ {} }},
  "links": {{ "sleeper": {{ "n": 1, "from": "body", "most": 3, "audience": {{ "rule": "everyone" }} }} }},
  "points": {{ "front": {{ "role": "stand", "at_mm": [0, 0, 1300], "yaw_mdeg": 180000 }} }},
  "geometry": {{ "bounds_mm": [2400, 150, 1900] }}, "forms": {{ {},
    "get_up": {{ "who": {{ "link": "sleeper" }}, "starts": "act", "needs": [{{ "need": "linked", "link": "sleeper" }}],
      "steps": [{{ "step": "rise" }}],
      "effects": [{{ "change": "unlink", "link": "sleeper", "from": "actor", "event": "got_up" }},
        {{ "change": "reparent", "what": "actor", "into": "here", "event": "stood_by" }}] }} }} }}"#,
        slots.collect::<Vec<_>>().join(", "),
        forms.collect::<Vec<_>>().join(", ")
    )
}

/// L14's second question: a place for a Soul that a release adds, with a Soul in it, and the way back to 0.202.
#[test]
#[ignore = "needs LIVE_WORLDD, 0.202's engine, and L27_PINS=1"]
fn new_a_place_for_a_soul_and_the_way_back() {
    let live = PathBuf::from(std::env::var_os("LIVE_WORLDD").expect("LIVE_WORLDD"));
    for (tag, stay, asleep) in [
        ("sstay", true, false),
        ("smade", false, false),
        ("sslept", true, true),
        ("smslept", false, true),
    ] {
        println!(
            "NEW ===== the entries {}, the Souls {}",
            if stay {
                "stay the release's"
            } else {
                "it was made with return"
            },
            if asleep { "asleep" } else { "awake" }
        );
        in_it_and_back(&live, tag, stay, asleep);
    }
}

fn in_it_and_back(live: &Path, tag: &str, stay: bool, asleep: bool) {
    let d = scratch(tag);
    let shipped = closed_public::entries(&d);
    let write = |at: &Path, places: usize| {
        for (name, text) in [
            ("shelf", entry("test:shelf", "thing", 2)),
            ("case", entry("test:case", "thing", 2)),
            ("bench", entry("test:bench", "body", places)),
            ("cot", entry("test:cot", "body", places)),
            ("mat", mat(places)),
            ("crate", CRATE.to_owned()),
        ] {
            std::fs::write(at.join(format!("{name}.json")), text).unwrap();
        }
    };
    write(&shipped, 2);
    let text = facts();
    let w = seed_by(live, &d, &text, 3, (-40, 30), Some(&shipped));
    let nodes = import_eden::load(&text).unwrap().nodes;
    let author = creator(0xe7);
    static_creator(&w, author.0);
    let serves = |by: &Path, name: &str, env: &[(&str, &str)]| {
        let socket = d.join(name);
        let mut all = env.to_vec();
        all.push(("WORLDD_TEST_CLOCK", "1"));
        let s = serve_by(by, &w, &socket, None, &[], &all);
        on_test_clock(&w, &socket);
        println!("NEW {name}: starts: {}", s.line("listening ", 120));
        (s, socket)
    };
    let mut at = 20;
    let mut hands = |socket: &Path| {
        at += 100;
        [0, 1, 2].map(|n| {
            let mut h = Hand::new(socket, &w, w.souls[n]);
            h.sequence = at;
            h
        })
    };
    let said = |what: &str, got: &Got| {
        let how = if got.kind == 1 { "done" } else { "REFUSED" };
        println!("NEW   {what}: {how} {} {}", got.reason, got.detail);
        got.kind == 1
    };
    let names = ["the bench (facts)", "the cot (entry)", "the mat (entry)"];
    let shows = |when: &str| {
        let copy = served_copy(&w).0;
        let tree = copy.tree();
        for (n, name) in names.iter().enumerate() {
            let body = body_of(&w, w.souls[n]);
            let h = tree.handle(body).expect("its body");
            let node = tree.node(h).unwrap();
            let on = node.parent().and_then(|p| tree.handle(p)).map(|p| {
                let of = tree.node(p).unwrap().kind().as_str().to_owned();
                let x = sim::ground::scene::xform_to(tree, h, p)
                    .map(|x| [x.pos.x, x.pos.y, x.pos.z].map(|v| v / 1000));
                (of.split('@').next().unwrap_or("").to_owned(), x)
            });
            let row = body_at(&w, body);
            println!(
                "NEW {when}: who is at {name}: in place {:?} of {on:?}, last row {:?}",
                node.slot(),
                [row.x, row.y, row.z].map(|v| v / 1000)
            );
        }
    };
    let rises = |h: &mut Hand, n: usize, on: Id| {
        if n == 2
            && said(
                "test:get_up from the mat",
                &h.act("test:get_up", on, BTreeMap::new()),
            )
        {
            return;
        }
        h.send_to("eden:rise", None, BTreeMap::new());
        said(
            &format!("eden:rise from {}", names[n]),
            &socket_end(&mut h.s),
        );
    };
    let off = [(-26, 30), (-34, 30), (-30, 37)];
    let walks = |h: &mut Hand, n: usize, by: i64| {
        h.walk_to(w.ground, v3(off[n].0 * M, 0, off[n].1 * M + by));
        said(
            &format!("walks off from {}", names[n]),
            &socket_end(&mut h.s),
        );
    };

    // 0.202 makes the world; then it is one made from a template.
    let (s, socket) = serves(live, "a", &[]);
    let header = std::fs::read(w.dir.join("header")).unwrap();
    let header = replica::effects::Header::read(&header).unwrap();
    let (_, rules) = served_copy(&w);
    let ops = [("test:cot", -34, 27), ("test:mat", -30, 34)].map(|(kind, x, z)| {
        let mut op = on_ground(&w, &rules, kind, (x * M, z * M));
        let Op::Place { name, kind: k, .. } = &mut op else {
            unreachable!()
        };
        *name = if kind == "test:cot" { 1 } else { 2 };
        let of = |p: &&Name| replica::world_model::plain(p.as_str()) == kind;
        *k = header.kinds.iter().find(of).expect("pinned").clone();
        op
    });
    let ids = super::member_bay::edit_from(&w, &socket, author, 1, &ops, false);
    let on = [nodes["old-bench"], ids[&1], ids[&2]];
    let mut h = hands(&socket);
    for n in 0..3 {
        said(
            "test:to_left, and up again",
            &h[n].act("test:to_left", on[n], BTreeMap::new()),
        );
        rises(&mut h[n], n, on[n]);
        walks(&mut h[n], n, 0);
    }
    drop((h, s));
    super::mended_fork::as_made_from_a_template(&w.dir);

    // The release adds a place, and a Soul gets into it.
    let release = d.join("release");
    std::fs::create_dir_all(&release).unwrap();
    write(&release, 3);
    let (code, words) = entries_cmd("stage", &w.dir, &release);
    println!("NEW stage {code}:\n{words}");
    supervisor::deploy::swap_entries(&w.dir, true).unwrap();
    let short = [("WORLDD_WIND_DOWN", "20,30,4,8,150")];
    let (s, socket) = serves(this_build(), "c", if asleep { &short } else { &[] });
    let mut h = hands(&socket);
    for n in 0..3 {
        said(
            &format!("test:to_middle {}", names[n]),
            &h[n].act("test:to_middle", on[n], BTreeMap::new()),
        );
    }
    drop(h);
    pass(&w, Duration::from_secs(if asleep { 200 } else { 1 }));
    let words: Vec<String> = (logged(&w).iter())
        .flat_map(|p| p.effects.iter())
        .flat_map(|e| e.events.iter().flatten())
        .filter(|ev| skills::wind_down::EVENTS.contains(&ev.name.as_str()))
        .map(|ev| ev.name.as_str().to_owned())
        .collect();
    println!("NEW words of who winds down: {words:?}");
    shows("on the release");
    drop(s);

    // Back.
    let old = match stay {
        true => live.to_owned(),
        false => super::mended_fork::before_the_list(&d.join("old-build")),
    };
    let (code, words) =
        super::entries_back::done(super::entries_back::back(&w.dir, &old, &d.join("room")));
    println!("NEW back {code}:\n{words}");
    if w.dir.join("entries.back").exists() {
        super::mended_fork::goes_back(&w.dir);
    }
    let (s, _) = serves(live, "e", &[]);
    pass(&w, Duration::from_secs(2));
    shows("back on 0.202");
    drop(s);
    let (s, socket) = serves(live, "f", &[]);
    pass(&w, Duration::from_secs(2));
    shows("0.202 a second time");
    let mut h = hands(&socket);
    for n in 0..3 {
        rises(&mut h[n], n, on[n]);
        walks(&mut h[n], n, 500_000);
    }
    shows("up on 0.202");
    for n in 0..3 {
        if !said(
            &format!("test:to_middle {}", names[n]),
            &h[n].act("test:to_middle", on[n], BTreeMap::new()),
        ) {
            said(
                &format!("test:to_right {}", names[n]),
                &h[n].act("test:to_right", on[n], BTreeMap::new()),
            );
        }
    }
    pass(&w, Duration::from_millis(500));
    drop((h, s));

    // And forward once more, with who sat down again on 0.202.
    let (code, words) = entries_cmd("stage", &w.dir, &release);
    println!("NEW stage again {code}:\n{words}");
    if w.dir.join("entries.next").exists() {
        supervisor::deploy::swap_entries(&w.dir, true).unwrap();
    }
    let (s, socket) = serves(this_build(), "g", &[]);
    pass(&w, Duration::from_secs(1));
    shows("the release again");
    let mut h = hands(&socket);
    for n in 0..3 {
        rises(&mut h[n], n, on[n]);
        walks(&mut h[n], n, 1_000_000);
    }
    drop((h, s));
    let _ = std::fs::remove_dir_all(&d);
}
