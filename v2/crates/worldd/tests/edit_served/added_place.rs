//! Served: a release adds a place to what a kind already has. A made-up shelf and a made-up bench are the world's from its
//! facts, which give them their places (so the kind's pin holds those places and no others); a made-up rack is the
//! world's by its entry alone. The release gives each a third place, and a Soul asks for it: of one that stood already,
//! and of one placed after.
use super::*;

const PUT: &str = r#"{ "who": "anyone", "starts": "act",
  "takes": { "thing": { "type": "thing", "select": { "of": "things", "in": "held", "anchor": "me",
    "order": "nearest", "rank": 1 } } },
  "needs": [{ "need": "held_by_actor", "thing": { "arg": "thing" } }],
  "steps": [{ "step": "walk_to", "point": "front" }],
  "effects": [{ "change": "reparent", "what": { "arg": "thing" }, "into": "PLACE", "event": "put" }] }"#;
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

/// The entry of `kind`, a thing with the first `places` of [`PLACES`], each admitting `admits`, and a form for each.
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
    let form = if admits == "body" { SIT } else { PUT };
    let forms: Vec<String> = of
        .iter()
        .map(|(name, _)| format!(r#""to_{name}": {}"#, form.replace("PLACE", name)))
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

/// The test world's facts with a shelf at (-30, 27) and a bench at (-26, 27), each with the first two of [`PLACES`].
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
    let thing = |k: &str, x: i64| {
        format!(
            r#"{{"id":"old-{k}","def":"{k}@1","ref":"{k}@1","parent":null,"pose":[{x},0,27000,0],"scale_ppm":1000000,"name":"{k}","slots":[{},{}],"solids":[[0,0,800,270,0,0,440,0,0]]}}"#,
            slot(0),
            slot(1)
        )
    };
    let at = |t: &str, list: &str, more: String| {
        let open = format!("\"{list}\":[");
        let found = t.matches(&open).count();
        let start = t.find(&open).expect("the list") + open.len();
        println!("added: {list}: {found} in the facts");
        format!("{}{more},{}", &t[..start], &t[start..])
    };
    let kinds = [kind("shelf", "a1"), kind("bench", "b2")].join(",");
    let things = [thing("shelf", -30_000), thing("bench", -26_000)].join(",");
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
        let made = ["shelf", "bench"].map(|k| (format!("old {k}"), nodes[&format!("old-{k}")]));
        let mut site = Site {
            w,
            s,
            hands,
            god: (ws, god, 0, 0),
            made: made.into(),
        };
        site.place("old rack", "test:rack", -34, 27).await;
        for n in 0..5 {
            site.place(&format!("crate {n}"), "test:crate", -32 + n, 31)
                .await;
        }
        site
    }

    async fn up(w: &Seeded, god: Actor, at: [u64; 2], name: &str) -> (Served, [Hand; 2], Ws) {
        let socket = w.dir.with_file_name(name);
        let s = serve(w, &socket, &w.dir.with_file_name("bucket"));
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

    /// The release's entries are the world's, and it starts again. Returns what the plan said.
    async fn release(&mut self) -> String {
        self.s.child.kill().unwrap();
        self.s.child.wait().unwrap();
        let release = self.w.dir.with_file_name("release");
        std::fs::create_dir_all(&release).unwrap();
        for (name, admits) in [("shelf", "thing"), ("bench", "body"), ("rack", "thing")] {
            let text = entry(&format!("test:{name}"), admits, 3);
            std::fs::write(release.join(format!("{name}.json")), text).unwrap();
        }
        let (_, plan) = entries_cmd("plan", &self.w.dir, &release);
        let (code, said) = entries_cmd("stage", &self.w.dir, &release);
        assert_eq!(code, 0, "{said}");
        supervisor::deploy::swap_entries(&self.w.dir, true).unwrap();
        let at = [self.hands[0].sequence, self.hands[1].sequence];
        (self.s, self.hands, self.god.0) = Site::up(&self.w, self.god.1, at, "r").await;
        format!("{plan}{said}")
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

    async fn place(&mut self, name: &str, kind: &str, x: i64, z: i64) {
        let kind = self.pinned(kind);
        let (ws, god, sequence, version) = &mut self.god;
        loop {
            *sequence += 1;
            let op = Op::Place {
                name: 1,
                kind: kind.clone(),
                parent: Ref::Node(self.w.ground),
                at: Spot {
                    slot: None,
                    position: v3(x * M, 0, z * M),
                    orientation: Quat::IDENTITY,
                    support: Support::Surface {
                        surface: self.w.ground,
                        height: 0,
                    },
                },
                audience: Audience::Everyone,
                fields: BTreeMap::new(),
            };
            let (got, _) = send(ws, edit_intent(&self.w, *god, *sequence, *version, op)).await;
            *version = (*version).max(got.version);
            if got.reason != "edit.stale" {
                assert_eq!(got.kind, 1, "{name} placed: {got:?}");
                self.made.insert(name.to_owned(), got.names[&1]);
                return;
            }
        }
    }

    fn act(&mut self, who: usize, verb: &str, on: &str) -> Got {
        let got = self.hands[who].act(verb, self.made[on], BTreeMap::new());
        println!(
            "added: Soul {who} {verb} {on}: {} {} {}",
            got.kind, got.reason, got.detail
        );
        got
    }

    /// What stands in each place of `on`: the place's number, and where it is, µm in the place's own frame.
    fn holds(&self, on: &str) -> Vec<(Option<u64>, Vec3)> {
        let copy = served_copy(&self.w).0;
        let tree = copy.tree();
        let h = tree.handle(self.made[on]).unwrap();
        let rows = tree.node(h).unwrap().fields().get(&import_eden::F_SLOTS);
        println!("added: {on}: its own rows {rows:?}");
        (tree.children(h).unwrap_or(&[]).iter())
            .filter_map(|c| tree.node(*c))
            .map(|n| (n.slot(), n.place().expect("a place").position))
            .collect()
    }

    fn walk(&mut self, who: usize, x: i64, z: i64) {
        self.hands[who].walk_to(self.w.ground, v3(x * M, 0, z * M));
        let got = socket_end(&mut self.hands[who].s);
        println!("added: Soul {who} walks: {} {}", got.kind, got.reason);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_place_a_release_adds_is_a_place_of_what_stands_and_of_what_comes() {
    let mut r = Site::open("added-place").await;
    let said = r.release().await;
    println!("added: the release: {said}");
    for (n, kind) in ["shelf", "bench", "rack"].into_iter().enumerate() {
        let x = [-30, -26, -34][n];
        r.place(&format!("new {kind}"), &format!("test:{kind}"), x, 35)
            .await;
    }
    r.walk(0, -31, 32);
    r.walk(1, -27, 32);
    let mut crates = 0;
    let mut heard: Vec<(&str, u64, String)> = Vec::new();
    for on in ["old shelf", "new shelf", "old rack", "new rack"] {
        if crates == 0 || heard.last().is_some_and(|(_, k, _)| *k == 1) {
            r.walk(0, -31, 32);
            let got = r.act(0, "test:take", &format!("crate {crates}"));
            assert_eq!(got.kind, 1, "a crate in its hand: {got:?}");
            crates += 1;
        }
        let got = r.act(0, "test:to_middle", on);
        println!("added: {on} holds {:?}", r.holds(on));
        heard.push((on, got.kind, got.reason));
    }
    r.walk(0, -31, 32);
    for (who, on) in [(1, "old bench"), (0, "new bench")] {
        let got = r.act(who, "test:to_middle", on);
        println!("added: {on} holds {:?}", r.holds(on));
        heard.push((on, got.kind, got.reason));
    }
    println!("added: heard {heard:?}");
    assert!(heard.iter().all(|(_, k, _)| *k == 1), "{heard:?}");
}
