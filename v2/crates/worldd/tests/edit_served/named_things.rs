//! Served: a named thing is held to the same conditions as one the world picks. At a shipped shelf, a shipped chest and
//! a made-up stand, a Soul names a thing to forms that take theirs from this thing, from the hand or from near: one that
//! is where the form says is taken; any other is refused by name, and nothing has moved. Asked as the act is taken, and
//! again as its effects land. A thing that is only pushed goes into no hand but by a form that needs to push it.
use super::closed_public::entries;
use super::*;

const WATER: u64 = 28;

/// A made-up stand of six places, with water in it. `swap` takes two things: one in the hand and one that lies here.
/// `fill` pours into a jug near it, `draw` walks to a jug and pours from it, `rest` puts one down in a place that takes
/// anything, `hook` in one that takes jugs alone, and `smash` leaves nothing of it. `polish` changes the stand alone.
const STAND: &str = r#"{ "format": "souls-entry/1", "kind": "test:stand", "owner": "thing",
  "motion": { "how": "fixed" }, "loose": { "ever": true },
  "state": { "water": { "n": 28, "type": "int", "unit": "count", "default": 5, "min": 0, "max": 9,
    "audience": { "rule": "everyone" } } },
  "slots": {
    "in_front": { "admits": "thing", "most": 1, "at_mm": [-300, 700, 200], "stand": "front" },
    "beside": { "admits": "thing", "most": 1, "at_mm": [0, 700, 200], "stand": "front" },
    "low": { "admits": "thing", "most": 1, "at_mm": [300, 100, 200], "stand": "front" },
    "hook": { "admits": "thing", "kinds": ["test:jug"], "most": 1, "at_mm": [400, 800, 200], "stand": "front" } },
  "points": { "front": { "role": "stand", "at_mm": [0, 0, 700], "yaw_mdeg": 180000 } },
  "geometry": { "bounds_mm": [1000, 900, 600] },
  "forms": {
    "take_off": { "who": "anyone", "starts": "act",
      "takes": { "thing": { "type": "thing", "select": { "of": "things", "in": "this", "anchor": "me",
        "order": "nearest", "rank": 1 } } },
      "needs": [{ "need": "hand", "free": true }], "steps": [{ "step": "walk_to", "point": "front" }],
      "effects": [{ "change": "reparent", "what": { "arg": "thing" }, "into": "actor_hand", "event": "taken" }] },
    "swap": { "who": "anyone", "starts": "act",
      "takes": {
        "give": { "type": "thing", "select": { "of": "things", "in": "held", "anchor": "me", "order": "nearest",
          "rank": 1 } },
        "take": { "type": "thing", "select": { "of": "things", "in": "this", "anchor": "me", "order": "nearest",
          "rank": 1 } } },
      "needs": [{ "need": "slot_free", "slot": "in_front" }], "steps": [{ "step": "walk_to", "point": "front" }],
      "effects": [{ "change": "reparent", "what": { "arg": "give" }, "into": "in_front", "event": "given" },
        { "change": "reparent", "what": { "arg": "take" }, "into": "actor_hand", "event": "taken" }] },
    "fill": { "who": "anyone", "starts": "act",
      "takes": { "jug": { "type": "thing", "select": { "of": "things", "kind": "test:jug", "in": "here",
        "anchor": "me", "order": "nearest", "rank": 1 } } },
      "needs": [], "steps": [{ "step": "walk_to", "point": "front" }],
      "effects": [{ "change": "transfer", "field": "water", "from": "this", "into": { "arg": "jug" }, "amount": 1,
        "event": "filled" }] },
    "draw": { "who": "anyone", "starts": "act",
      "takes": { "jug": { "type": "thing", "select": { "of": "things", "kind": "test:jug", "in": "here",
        "anchor": "me", "order": "nearest", "rank": 1 } } },
      "needs": [], "steps": [{ "step": "walk_to", "point": { "arg": "jug" } }],
      "effects": [{ "change": "transfer", "field": "water", "from": { "arg": "jug" }, "into": "this", "amount": 1,
        "event": "drawn" }] },
    "rest": { "who": "anyone", "starts": "act",
      "takes": { "jug": { "type": "thing", "select": { "of": "things", "kind": "test:jug", "in": "held",
        "anchor": "me", "order": "nearest", "rank": 1 } } },
      "needs": [], "steps": [{ "step": "walk_to", "point": "front" }],
      "effects": [{ "change": "reparent", "what": { "arg": "jug" }, "into": "beside", "event": "rested" }] },
    "hook": { "who": "anyone", "starts": "act",
      "takes": { "jug": { "type": "thing", "select": { "of": "things", "kind": "test:jug", "in": "held",
        "anchor": "me", "order": "nearest", "rank": 1 } } },
      "needs": [], "steps": [{ "step": "walk_to", "point": "front" }],
      "effects": [{ "change": "reparent", "what": { "arg": "jug" }, "into": "hook", "event": "hooked" }] },
    "polish": { "who": "anyone", "starts": "act", "needs": [], "steps": [{ "step": "walk_to", "point": "front" }],
      "effects": [{ "change": "set", "field": "water", "to": 1, "event": "polished" }] },
    "smash": { "who": "anyone", "starts": "act",
      "takes": { "jug": { "type": "thing", "select": { "of": "things", "kind": "test:jug", "in": "here",
        "anchor": "me", "order": "nearest", "rank": 1 } } },
      "needs": [], "steps": [{ "step": "walk_to", "point": "front" }],
      "effects": [{ "change": "remove", "what": { "arg": "jug" }, "event": "smashed" }] } } }"#;
const JUG: &str = r#"{ "format": "souls-entry/1", "kind": "test:jug", "owner": "thing",
  "motion": { "how": "one_hand" }, "loose": { "ever": true },
  "state": { "water": { "n": 28, "type": "int", "unit": "count", "default": 5, "min": 0, "max": 9,
    "audience": { "rule": "everyone" } } },
  "points": { "grip": { "role": "grip", "at_mm": [0, 100, 0] } }, "geometry": { "bounds_mm": [150, 200, 150] },
  "forms": { "take": { "who": "anyone", "starts": "act", "needs": [{ "need": "hand", "free": true }], "steps": [],
    "effects": [{ "change": "reparent", "what": "this", "into": "actor_hand", "event": "taken" }] } } }"#;

/// A made-up perch with a seat and a role.
const PERCH: &str = r#"{ "format": "souls-entry/1", "kind": "test:perch", "owner": "thing",
  "motion": { "how": "fixed" }, "loose": { "ever": true },
  "state": { "water": { "n": 28, "type": "int", "unit": "count", "default": 5, "min": 0, "max": 9,
    "audience": { "rule": "everyone" } } },
  "links": { "player": { "n": 1, "from": "soul", "most": 1, "audience": { "rule": "everyone" } } },
  "points": { "front": { "role": "stand", "at_mm": [0, 0, 480], "yaw_mdeg": 180000 } },
  "slots": { "seat": { "admits": "body", "posture": "sit", "most": 1, "at_mm": [0, 470, 0], "stand": "front" } },
  "geometry": { "bounds_mm": [360, 475, 360] },
  "forms": {
    "sit": { "who": "anyone", "starts": "act",
      "takes": { "seat": { "type": "slot", "select": { "of": "free_slots", "in": "this", "anchor": "me",
        "order": "nearest", "rank": 1 } } },
      "needs": [{ "need": "slot_free", "slot": { "arg": "seat" } }],
      "steps": [{ "step": "walk_to", "point": { "arg": "seat" } }, { "step": "sit", "slot": { "arg": "seat" } }],
      "effects": [{ "change": "reparent", "what": "actor", "into": { "arg": "seat" }, "event": "sat_down" }] },
    "get_up": { "who": "anyone", "starts": "act", "needs": [], "steps": [{ "step": "rise" }],
      "effects": [{ "change": "reparent", "what": "actor", "into": "here", "event": "got_up" }] },
    "join": { "who": "anyone", "starts": "act", "needs": [{ "need": "unlinked", "link": "player" }], "steps": [],
      "effects": [{ "change": "link", "link": "player", "from": "actor", "event": "joined" }] },
    "leave": { "who": { "link": "player" }, "starts": "act", "needs": [{ "need": "linked", "link": "player" }],
      "steps": [], "effects": [{ "change": "unlink", "link": "player", "from": "actor", "event": "left" }] },
    "polish": { "who": "anyone", "starts": "act", "needs": [], "steps": [],
      "effects": [{ "change": "set", "field": "water", "to": 1, "event": "polished" }] } } }"#;
/// A bell that stands beside a seat: its form seats the asker there.
const BELL: &str = r#"{ "format": "souls-entry/1", "kind": "test:bell", "owner": "thing",
  "motion": { "how": "one_hand" }, "loose": { "ever": true },
  "points": { "grip": { "role": "grip", "at_mm": [0, 30, 0] } }, "geometry": { "bounds_mm": [60, 60, 60] },
  "forms": { "sit_by": { "who": "anyone", "starts": "act",
    "takes": { "seat": { "type": "slot", "select": { "of": "free_slots", "in": "parent", "anchor": "this",
      "order": "nearest", "rank": 1 } } },
    "needs": [{ "need": "slot_free", "slot": { "arg": "seat" } }],
    "steps": [{ "step": "walk_to", "point": { "arg": "seat" } }, { "step": "sit", "slot": { "arg": "seat" } }],
    "effects": [{ "change": "reparent", "what": "actor", "into": { "arg": "seat" }, "event": "sat_down" }] } } }"#;

/// A kind the world's creator defines: a pot that holds water, in a timed field. No form lists it.
const POT: &str = r#"{ "format": "souls-entry/1", "kind": "garden:pot", "owner": "thing",
  "motion": { "how": "one_hand" }, "loose": { "ever": true },
  "state": { "water": { "n": 28, "type": "timed", "unit": "count", "default": { "value": 5, "per_s": 0, "set_us": 0 },
    "min": 0, "max": 9, "audience": { "rule": "everyone" } } },
  "points": { "grip": { "role": "grip", "at_mm": [0, 100, 0] } }, "geometry": { "bounds_mm": [150, 200, 150] },
  "text": { "name": "pot" },
  "forms": { "take": { "who": "anyone", "starts": "act", "needs": [{ "need": "hand", "free": true }], "steps": [],
    "effects": [{ "change": "reparent", "what": "this", "into": "actor_hand", "event": "taken" }] } } }"#;

/// Where a thing is: what holds it, in which place, and how much water it has.
pub(super) type Where = (Option<Id>, Option<u64>, Option<Value>);

pub(super) struct Room {
    pub(super) w: Seeded,
    _s: Served,
    pub(super) hands: [Hand; 2],
    pub(super) made: BTreeMap<&'static str, Id>,
    /// The world's creator: its socket, itself, its last edit's sequence and the version it planned on.
    god: (Ws, Actor, u64, u64),
}

/// What is asked for a thing: its name, its kind, and where it is: on the ground (x and z, m) or in another's place.
pub(super) enum At {
    Ground(i64, i64),
    In(&'static str, usize),
}

/// A served world with two Souls at (-30, 30) and (-28, 30) and `things`, each placed by the world's creator.
async fn room(tag: &str, things: &[(&'static str, &str, At)]) -> Room {
    let bowl = JUG.replace("test:jug", "test:bowl");
    let kinds = [("stand", STAND), ("jug", JUG), ("bowl", bowl.as_str())];
    room_of(tag, &kinds, things).await
}

/// [`room`], with `kinds` of its own (each a name for its file, and its entry) beside the shipped ones.
pub(super) async fn room_of(
    tag: &str,
    kinds: &[(&str, &str)],
    things: &[(&'static str, &str, At)],
) -> Room {
    let d = scratch(tag);
    let facts = testworld::generate(1, 0).unwrap().text;
    let shipped = entries(&d);
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    for file in [
        "storage/chest.json",
        "storage/lockers.json",
        "containers/swap_shelf.json",
        "storage/barrel.json",
        "containers/hollow_stump.json",
        "containers/wall_niche.json",
        "furniture/display_case.json",
        "rest/sleeping_mat.json",
    ] {
        let to = shipped.join(Path::new(file).file_name().unwrap());
        std::fs::copy(root.join(file), to).unwrap();
    }
    for (name, entry) in kinds {
        std::fs::write(shipped.join(format!("{name}.json")), entry).unwrap();
    }
    let w = seed_entries(&d, &facts, 2, (-40, 30), Some(&shipped));
    let bucket = d.join("bucket");
    let (c, god) = creator(0xc9);
    record(&bucket, &w, c);
    let socket = d.join("s");
    let s = serve(&w, &socket, &bucket);
    s.line("listening ", 120);
    let (_, rules) = served_copy(&w);
    let pot = replica::kinds::defined::read(POT.as_bytes(), &|_| false).unwrap();
    let pinned = |plain: &str| {
        let full = |k: &&String| replica::world_model::plain(k) == plain;
        let of_the_world = rules.kinds.keys().find(full);
        let full = match plain {
            "garden:pot" => &pot.full,
            _ => of_the_world.expect("pinned"),
        };
        Name::new(full).unwrap()
    };
    let (url, tokens) = gateway(&socket, &[god]).await;
    let mut ws = sign_in(&url, &tokens[0]).await;
    let mut made: BTreeMap<&'static str, Id> = BTreeMap::new();
    let mut version = 0;
    let define = Op::Place {
        name: 1,
        kind: Name::new(&replica::kinds::defined::kind().0).unwrap(),
        parent: Ref::Node(w.root),
        at: Spot {
            slot: None,
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::None,
        },
        audience: Audience::Everyone,
        fields: BTreeMap::from([(
            replica::kinds::defined::ENTRY,
            Value::Bytes(POT.as_bytes().to_vec()),
        )]),
    };
    let (got, _) = send(&mut ws, edit_intent(&w, god, 1, version, define)).await;
    assert_eq!(got.kind, 1, "the pot's kind is defined: {got:?}");
    version = got.version;
    for (n, (name, kind, at)) in things.iter().enumerate() {
        let (parent, slot, position, support) = match at {
            At::Ground(x, z) => {
                let on = Support::Surface {
                    surface: w.ground,
                    height: 0,
                };
                (w.ground, None, v3(x * M, 0, z * M), on)
            }
            At::In(on, k) => {
                let on = made[on];
                let copy = served_copy(&w).0;
                let node = copy.tree().node(copy.tree().handle(on).unwrap()).unwrap();
                let slots = &rules.kinds[node.kind().as_str()].slots;
                let slot = *slots.keys().nth(*k).expect("a place");
                (on, Some(slot), Vec3::ZERO, Support::Slot)
            }
        };
        let op = Op::Place {
            name: 1,
            kind: pinned(kind),
            parent: Ref::Node(parent),
            at: Spot {
                slot,
                position,
                orientation: Quat::IDENTITY,
                support,
            },
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        };
        let (got, _) = send(&mut ws, edit_intent(&w, god, n as u64 + 2, version, op)).await;
        assert_eq!(got.kind, 1, "{name} placed: {got:?}");
        version = got.version;
        made.insert(name, got.names[&1]);
    }
    let hands = [0, 1].map(|n| {
        let mut hand = Hand::new(&socket, &w, w.souls[n]);
        hand.walk_to(w.ground, v3((-30 + 2 * n as i64) * M, 0, 30 * M));
        let got = socket_end(&mut hand.s);
        assert_eq!(got.kind, 1, "walks: {got:?}");
        hand
    });
    Room {
        w,
        _s: s,
        hands,
        made,
        god: (ws, god, things.len() as u64 + 1, version),
    }
}

impl Room {
    /// The world stopped, its folder given to `change`, and served again with the same Souls, from its folder alone: no
    /// store, and its creator gone. It is served on the test clock from here: a start has the walkers' maps still to
    /// make, off the clock, and what moves a solid thing waits for them, on a busy machine past an act's ten seconds.
    pub(super) fn again(&mut self, change: impl FnOnce(&Path)) {
        self._s.child.kill().unwrap();
        self._s.child.wait().unwrap();
        change(&self.w.dir);
        let socket = self
            .w
            .dir
            .with_file_name(format!("r{}", self.hands[0].sequence));
        self._s = serve_clocked(&self.w, &socket);
        self._s.line("listening ", 120);
        for h in &mut self.hands {
            let mut again = Hand::new(&socket, &self.w, h.soul);
            again.sequence = h.sequence;
            *h = again;
        }
    }

    fn args(&self, named: &[(&str, &str)]) -> BTreeMap<u64, Value> {
        let row = |(key, thing): &(&str, &str)| {
            let id = match *thing {
                "never" => Id::new(self.w.ground.scope(), 9_999_999).unwrap(),
                t => self.made[t],
            };
            Value::Array(vec![Value::Bytes(key.as_bytes().to_vec()), id.to_value()])
        };
        match named.is_empty() {
            true => BTreeMap::new(),
            false => BTreeMap::from([(1, Value::Array(named.iter().map(row).collect()))]),
        }
    }

    pub(super) fn act(&mut self, who: usize, verb: &str, on: &str, named: &[(&str, &str)]) -> Got {
        let (args, on) = (self.args(named), self.on(who, on));
        let got = self.hands[who].act(verb, on, args);
        println!(
            "named: Soul {who} {verb} {named:?}: {} {} {}",
            got.kind, got.reason, got.detail
        );
        got
    }

    /// The world's creator lets `thing` borrow the entry of kind `of`.
    async fn borrows(&mut self, thing: &str, of: &str) {
        let of = Value::Text(Name::new(of).unwrap());
        self.set(thing, import_eden::F_ENTRY, of).await;
    }

    /// The world's creator sets `field` of `thing`.
    pub(super) async fn set(&mut self, thing: &str, field: u64, to: Value) {
        let node = Ref::Node(self.made[thing]);
        let (ws, god, sequence, version) = &mut self.god;
        loop {
            *sequence += 1;
            let op = Op::Set {
                node,
                field,
                to: to.clone(),
            };
            let (got, _) = send(ws, edit_intent(&self.w, *god, *sequence, *version, op)).await;
            *version = (*version).max(got.version);
            if got.reason != "edit.stale" {
                assert_eq!(got.kind, 1, "{thing}: field {field} is {to:?}: {got:?}");
                return;
            }
        }
    }

    /// The world's creator asks `asked`: the answer's frame.
    pub(super) async fn ask(&mut self, asked: &replica::edit::wire::Asked) -> Value {
        let (ws, god, sequence, version) = &mut self.god;
        *sequence += 1;
        put(ws, asked_intent(&self.w, *god, *sequence, *version, asked)).await;
        next(ws).await
    }

    /// As [`Room::ask`], twice at once: both answers, as they come.
    pub(super) async fn ask_twice(&mut self, asked: &replica::edit::wire::Asked) -> [Value; 2] {
        let (ws, god, sequence, version) = &mut self.god;
        for _ in 0..2 {
            *sequence += 1;
            put(ws, asked_intent(&self.w, *god, *sequence, *version, asked)).await;
        }
        [next(ws).await, next(ws).await]
    }

    /// The world's creator defines the kind `record`: what the world answers.
    pub(super) async fn define(&mut self, record: &str) -> Got {
        let op = Op::Place {
            name: 1,
            kind: Name::new(&replica::kinds::defined::kind().0).unwrap(),
            parent: Ref::Node(self.w.root),
            at: Spot {
                slot: None,
                position: Vec3::ZERO,
                orientation: Quat::IDENTITY,
                support: Support::None,
            },
            audience: Audience::Everyone,
            fields: BTreeMap::from([(
                replica::kinds::defined::ENTRY,
                Value::Bytes(record.as_bytes().to_vec()),
            )]),
        };
        let (ws, god, sequence, version) = &mut self.god;
        *sequence += 1;
        let (got, _) = send(ws, edit_intent(&self.w, *god, *sequence, *version, op)).await;
        *version = (*version).max(got.version);
        got
    }

    /// The world's creator places one of the kind it defined as `record` on the ground at `x` and `z`, m, to be called
    /// `name`.
    pub(super) async fn place(&mut self, name: &'static str, record: &str, x: i64, z: i64) {
        let kind = replica::kinds::defined::read(record.as_bytes(), &|_| false)
            .unwrap()
            .full;
        let op = Op::Place {
            name: 1,
            kind: Name::new(&kind).unwrap(),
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
        let (ws, god, sequence, version) = &mut self.god;
        *sequence += 1;
        let (got, _) = send(ws, edit_intent(&self.w, *god, *sequence, *version, op)).await;
        assert_eq!(got.kind, 1, "{name} placed: {got:?}");
        *version = (*version).max(got.version);
        self.made.insert(name, got.names[&1]);
    }

    pub(super) fn done(&mut self, who: usize, verb: &str, on: &str, named: &[(&str, &str)]) {
        let got = self.act(who, verb, on, named);
        assert_eq!(got.kind, 1, "{verb} {named:?}: {got:?}");
    }

    /// Soul `who` sets `thing` down on the top of `on`, where the world puts it.
    pub(super) fn set_on(&mut self, who: usize, thing: &str, on: &str) {
        self.set_by(who, thing, "on", on);
    }

    /// Soul `who` sets `thing` down by `word`, a placement's word, and `by`.
    pub(super) fn set_by(&mut self, who: usize, thing: &str, word: &str, by: &str) {
        let place = Value::Text(Name::new(&format!("place:{word}")).unwrap());
        let to = BTreeMap::from([(1, place), (2, self.made[by].to_value())]);
        let got = self.hands[who].act("hands:set-down", self.made[thing], to);
        assert_eq!(got.kind, 1, "{thing} set {word} {by}: {got:?}");
    }

    /// Where `thing` stands in what holds it, µm.
    pub(super) fn at(&self, thing: &str) -> Vec3 {
        let copy = served_copy(&self.w).0;
        let tree = copy.tree();
        let node = tree.node(tree.handle(self.made[thing]).unwrap()).unwrap();
        node.place().expect("in the world").position
    }

    /// How a refusal names `thing`.
    pub(super) fn said(&self, thing: &str) -> String {
        replica::world_model::show(self.made[thing])
    }

    fn on(&self, who: usize, on: &str) -> Id {
        match on {
            "me" => body_of(&self.w, self.w.souls[who]),
            on => self.made[on],
        }
    }

    pub(super) fn walk(&mut self, who: usize, x: i64, z: i64) {
        self.hands[who].walk_to(self.w.ground, v3(x * M, 0, z * M));
        let got = socket_end(&mut self.hands[who].s);
        assert_eq!(got.kind, 1, "walks: {got:?}");
    }

    /// Each thing's [`Where`].
    pub(super) fn places(&self) -> BTreeMap<&'static str, Where> {
        let copy = served_copy(&self.w).0;
        let tree = copy.tree();
        self.made
            .iter()
            .map(|(name, id)| {
                let n = tree.node(tree.handle(*id).expect("there")).unwrap();
                (
                    *name,
                    (n.parent(), n.slot(), n.fields().get(&WATER).cloned()),
                )
            })
            .collect()
    }

    /// Where Soul `who` stands: what its body is in, and its place there.
    pub(super) fn stands(&self, who: usize) -> (Option<Id>, Vec3) {
        let me = body_of(&self.w, self.w.souls[who]);
        let copy = served_copy(&self.w).0;
        let tree = copy.tree();
        let n = tree.node(tree.handle(me).expect("there")).unwrap();
        (n.parent(), n.place().expect("a place").position)
    }

    /// Where Soul `who`'s feet are once it stands, as the world's last row of its body has them.
    pub(super) fn feet(&self, who: usize) -> Vec3 {
        pass(&self.w, Duration::from_millis(500));
        body_at(&self.w, body_of(&self.w, self.w.souls[who]))
    }

    /// Refused as `name`, its words holding `says`, with nothing moved and nothing poured.
    pub(super) fn refused(
        &mut self,
        verb: &str,
        on: &str,
        named: &[(&str, &str)],
        name: &str,
        says: &str,
    ) {
        let before = self.places();
        let got = self.act(0, verb, on, named);
        assert_eq!((got.kind, got.reason.as_str()), (2, name), "{got:?}");
        assert!(got.detail.contains(says), "{says:?} in {got:?}");
        assert_eq!(self.places(), before, "{verb} {named:?}: nothing moved");
    }

    pub(super) fn holds(&self, who: usize, thing: &str) {
        let me = body_of(&self.w, self.w.souls[who]);
        assert_eq!(self.places()[thing].0, Some(me), "{thing} in its hand");
    }
}

/// At the shelf, the chest and the stand, whichever form of theirs takes a thing out of them.
#[tokio::test(flavor = "multi_thread")]
async fn a_thing_named_is_taken_only_from_where_the_form_says() {
    let mug = "eden:coffee_mug";
    let mut r = room(
        "named-places",
        &[
            ("chest", "eden:chest", At::Ground(-30, 27)),
            ("shut", "eden:chest", At::Ground(-26, 27)),
            ("shelf", "eden:swap_shelf", At::Ground(-32, 27)),
            ("stand", "test:stand", At::Ground(-34, 27)),
            ("across", mug, At::Ground(-30, 46)),
            ("locked_up", mug, At::In("shut", 0)),
            ("hers", mug, At::Ground(-28, 31)),
            ("in_chest", mug, At::In("chest", 0)),
            ("on_shelf", mug, At::In("shelf", 0)),
            ("on_stand", mug, At::In("stand", 0)),
        ],
    )
    .await;
    r.done(1, "eden:take", "hers", &[]);
    r.done(0, "eden:open", "chest", &[]);
    for (on, verb, own) in [
        ("chest", "eden:take_out", "in_chest"),
        ("shelf", "eden:take", "on_shelf"),
        ("stand", "test:take_off", "on_stand"),
    ] {
        let not_in = "is not in it; next: name one that is";
        let none = "thing.none-selected";
        r.refused(verb, on, &[("thing", "across")], none, not_in);
        let beside = if on == "shelf" {
            "on_stand"
        } else {
            "on_shelf"
        };
        r.refused(verb, on, &[("thing", beside)], none, not_in);
        r.refused(
            verb,
            on,
            &[("thing", "hers")],
            "held-by-another",
            "next: ask ",
        );
        // One out of sight reads as one that never was.
        let said = ["locked_up", "never"].map(|t| {
            let got = r.act(0, verb, on, &[("thing", t)]);
            assert_eq!(got.reason, "thing-missing", "{got:?}");
            let id = match t {
                "never" => Id::new(r.w.ground.scope(), 9_999_999).unwrap(),
                t => r.made[t],
            };
            got.detail.replace(&replica::world_model::show(id), "it")
        });
        assert_eq!(said[0], said[1], "{on}: out of sight, and never was");
        r.refused(verb, on, &[("thing", "shut")], none, not_in);
        // The one that is there, by its name.
        r.done(0, verb, on, &[("thing", own)]);
        r.holds(0, own);
        r.walk(0, -31, 31);
        r.done(0, "hands:set-down", own, &[]);
    }
}

/// The hollow stump and the wall niche as they ship, closed to whoever searches them: a search finds what is in them,
/// which the world picks, also when it was hidden there by another; with nothing in them it goes without a find. A thing
/// in one, named, is a thing that never was.
#[tokio::test(flavor = "multi_thread")]
async fn a_search_of_a_place_closed_to_the_searcher_finds_what_is_in_it() {
    let mug = "eden:coffee_mug";
    let mut r = room(
        "named-search",
        &[
            ("stump", "eden:hollow_stump", At::Ground(-30, 27)),
            ("niche", "eden:wall_niche", At::Ground(-34, 27)),
            ("in_stump", mug, At::In("stump", 0)),
            ("in_niche", mug, At::In("niche", 0)),
        ],
    )
    .await;
    for (on, thing, x) in [("stump", "in_stump", -30), ("niche", "in_niche", -34)] {
        let named = [("thing", thing)];
        r.refused("eden:search", on, &named, "thing-missing", "");
        r.done(0, "eden:search", on, &[]);
        r.holds(0, thing);
        // Hidden again, by its finder, and found by another.
        r.done(0, "eden:hide", on, &[]);
        r.walk(0, -32, 32);
        r.done(1, "eden:search", on, &[]);
        r.holds(1, thing);
        r.walk(1, -28, 32);
        r.done(1, "hands:set-down", thing, &[]);
        // What is in one is told to nobody from afar, so neither is that nothing is.
        r.refused("eden:search", on, &[], "out-of-reach", "walk to it");
        r.walk(0, x, 28);
        r.refused("eden:search", on, &[], "thing.none-selected", "");
    }
}

/// Two things named, the second of them wrong: nothing of the act is done. A thing near: one across the ground is too
/// far, one carried past is near, one of another kind is not one; one the form walks to is walked to from afar.
#[tokio::test(flavor = "multi_thread")]
async fn each_thing_named_is_asked_before_the_first_is_touched() {
    let mug = "eden:coffee_mug";
    let mut r = room(
        "named-two",
        &[
            ("stand", "test:stand", At::Ground(-30, 27)),
            ("mine", mug, At::Ground(-30, 31)),
            ("there", mug, At::In("stand", 1)),
            ("loose", mug, At::Ground(-31, 31)),
            ("jug", "test:jug", At::Ground(-28, 31)),
            ("far_jug", "test:jug", At::Ground(-30, 56)),
        ],
    )
    .await;
    r.done(0, "eden:take", "mine", &[]);
    let none = "thing.none-selected";
    let two = [("give", "mine"), ("take", "loose")];
    r.refused("test:swap", "stand", &two, none, "take: ");
    let two = [("give", "loose"), ("take", "there")];
    r.refused("test:swap", "stand", &two, none, "is not in your hand");
    r.done(
        0,
        "test:swap",
        "stand",
        &[("give", "mine"), ("take", "there")],
    );
    r.holds(0, "there");

    r.refused(
        "test:fill",
        "stand",
        &[("jug", "far_jug")],
        none,
        "is not within 20 m",
    );
    r.refused(
        "test:fill",
        "stand",
        &[("jug", "loose")],
        none,
        "is no test:jug",
    );
    // Carried past in another's hand: near, as the world itself would pick it.
    r.done(1, "test:take", "jug", &[]);
    r.done(0, "test:fill", "stand", &[("jug", "jug")]);
    assert_eq!(r.places()["jug"].2, Some(int(6)), "poured");
    r.done(0, "test:draw", "stand", &[("jug", "far_jug")]);
    assert_eq!(r.places()["far_jug"].2, Some(int(4)), "drawn there");
}

/// A selector's kinds are what the world picks among. A kind the world's creator defines is on no list, and is right by
/// name where the act's use of it tells what it has to be: a pot that declares the water is poured into, and goes into a
/// place that takes anything. A place that takes jugs alone says so. Where the act tells nothing more (it leaves nothing
/// of the thing), only a kind on its list will do: the pot is still there, and its creator is told how it is made to
/// count as one.
#[tokio::test(flavor = "multi_thread")]
async fn a_creators_kind_is_right_by_name_where_the_act_tells_what_it_needs() {
    let mug = "eden:coffee_mug";
    let mut r = room(
        "named-creators",
        &[
            ("stand", "test:stand", At::Ground(-30, 27)),
            ("pot", "garden:pot", At::Ground(-31, 31)),
            ("mug", mug, At::Ground(-29, 31)),
        ],
    )
    .await;
    let none = "thing.none-selected";
    // The world picks no pot by itself (that nothing is there to pick is told only within reach of the stand).
    r.walk(0, -30, 28);
    r.refused("test:fill", "stand", &[], none, "");
    r.done(0, "test:fill", "stand", &[("jug", "pot")]);
    let water = r.places()["pot"].2.clone().expect("the pot's water");
    let water = replica::timed::Timed::from_value(&water).expect("three numbers");
    assert_eq!(water.value, 6, "poured into the pot");
    let no_jug = "is no test:jug";
    r.refused("test:fill", "stand", &[("jug", "mug")], none, no_jug);
    r.refused("test:smash", "stand", &[("jug", "mug")], none, no_jug);
    let borrow = "to test:jug: it then goes by that kind's entry, and counts as one";
    r.refused("test:smash", "stand", &[("jug", "pot")], none, no_jug);
    r.refused("test:smash", "stand", &[("jug", "pot")], none, borrow);
    let got = r.act(0, "test:smash", "stand", &[("jug", "mug")]);
    assert!(
        !got.detail.contains("creator"),
        "no creator's kind: {got:?}"
    );

    let not_held = "is not in your hand";
    r.refused("test:rest", "stand", &[("jug", "pot")], none, not_held);
    r.walk(0, -31, 30);
    r.done(0, "garden:take", "pot", &[]);
    let admits = "child-not-admitted";
    r.refused("test:hook", "stand", &[("jug", "pot")], admits, "test:jug");
    r.done(0, "test:rest", "stand", &[("jug", "pot")]);
    let on = r.made["stand"];
    assert_eq!(r.places()["pot"].0, Some(on), "the pot is on the stand");

    // As the refusal says: it borrows the jug's entry, and counts as one.
    r.borrows("pot", "test:jug").await;
    r.done(0, "test:smash", "stand", &[("jug", "pot")]);
}

/// An amount is drawn only from a thing of a kind the act lists: a bowl holds the same water and is on no list, so the
/// stand draws none from it, in its holder's hand or on the ground. Into the bowl it pours: there the field it declares
/// is enough.
#[tokio::test(flavor = "multi_thread")]
async fn an_amount_is_drawn_only_from_a_kind_the_act_lists() {
    let mut r = room(
        "named-drawn",
        &[
            ("stand", "test:stand", At::Ground(-30, 27)),
            ("jug", "test:jug", At::Ground(-31, 31)),
            ("bowl", "test:bowl", At::Ground(-28, 31)),
        ],
    )
    .await;
    let none = "thing.none-selected";
    r.done(1, "test:take", "bowl", &[]);
    r.refused(
        "test:draw",
        "stand",
        &[("jug", "bowl")],
        none,
        "is no test:jug",
    );
    r.done(0, "test:fill", "stand", &[("jug", "bowl")]);
    assert_eq!(r.places()["bowl"].2, Some(int(6)), "poured into the bowl");
    r.holds(1, "bowl");
    r.done(1, "hands:set-down", "bowl", &[]);
    r.refused(
        "test:draw",
        "stand",
        &[("jug", "bowl")],
        none,
        "is no test:jug",
    );
    r.done(0, "test:draw", "stand", &[("jug", "jug")]);
    assert_eq!(r.places()["jug"].2, Some(int(4)), "drawn from the jug");
}

/// The thing named was there as the act was asked, and is taken away before it lands: refused then, and it stays where
/// it was put.
#[tokio::test(flavor = "multi_thread")]
async fn a_thing_moved_before_the_act_lands_is_asked_again() {
    let mug = "eden:coffee_mug";
    let mut r = room(
        "named-moved",
        &[
            ("stand", "test:stand", At::Ground(-30, 27)),
            ("there", mug, At::In("stand", 1)),
        ],
    )
    .await;
    r.walk(1, -30, 28);
    r.walk(0, -30, 44);
    let (args, on) = (r.args(&[("thing", "there")]), r.made["stand"]);
    r.hands[0].send("test:take_off", on, args);
    // (on its way: 17 m to walk; the stand is its own until it is done, the thing is not)
    pass(&r.w, Duration::from_secs(3));
    r.done(1, "eden:take", "there", &[]);
    r.done(1, "hands:set-down", "there", &[]);
    let put = r.places();
    let got = socket_end(&mut r.hands[0].s);
    println!(
        "named: after it was moved: {} {} {}",
        got.kind, got.reason, got.detail
    );
    assert_eq!(
        (got.kind, got.reason.as_str()),
        (2, "thing.none-selected"),
        "{got:?}"
    );
    assert!(
        got.detail.contains("it was moved before you were done"),
        "{got:?}"
    );
    assert_eq!(r.places(), put, "it stays where it was put");
}

/// A thing given to an act is asked whose it is, like the act's own thing: one private to another is not taken by the
/// body's own forms, not taken out of a thing that is everybody's, and nothing is poured out of it or into it; and not
/// one made private on the way. The world picks another where there is one. Its owner takes it by the same forms.
#[tokio::test(flavor = "multi_thread")]
async fn a_thing_given_to_an_act_is_asked_whose_it_is() {
    use replica::who_may::{F_ACCESS, F_OWNER};
    let mug = "eden:coffee_mug";
    let mut r = room(
        "named-whose",
        &[
            ("stand", "test:stand", At::Ground(-30, 27)),
            ("shut", "eden:chest", At::Ground(-26, 27)),
            ("barrel", "eden:barrel", At::Ground(-28, 32)),
            ("mug", mug, At::Ground(-29, 31)),
            ("plain", mug, At::Ground(-30, 31)),
            ("there", mug, At::In("stand", 1)),
            ("locked_up", mug, At::In("shut", 0)),
            ("jug", "test:jug", At::Ground(-30, 28)),
            ("far_jug", "test:jug", At::Ground(-30, 56)),
        ],
    )
    .await;
    let other = r.w.souls[1];
    for thing in ["mug", "barrel", "there", "jug", "locked_up"] {
        r.set(thing, F_OWNER, other.to_value()).await;
        r.set(thing, F_ACCESS, Value::Uint(2)).await;
    }
    let whose = format!(
        "Soul {}'s and private; next: ",
        replica::world_model::show(other)
    );
    let private = "object.private";
    r.refused("eden:take", "mug", &[], private, "");
    r.refused("eden:pick_up", "me", &[("thing", "mug")], private, &whose);
    r.refused("eden:push", "me", &[("thing", "barrel")], private, &whose);
    // One in a closed chest is a thing that never was, whoever's it is.
    let locked = [("thing", "locked_up")];
    r.refused("eden:pick_up", "me", &locked, "thing-missing", "");
    // Before any walk: the Soul stays where it stands, 12 m off. With none named the world passes over it for another.
    r.walk(0, -30, 40);
    let stood = r.stands(0);
    r.refused("test:draw", "stand", &[("jug", "jug")], private, &whose);
    assert_eq!(r.stands(0), stood, "no walk");
    r.done(0, "test:draw", "stand", &[]);
    assert_eq!(r.places()["far_jug"].2, Some(int(4)), "drawn there");
    r.walk(0, -30, 29);
    r.refused(
        "test:take_off",
        "stand",
        &[("thing", "there")],
        private,
        &whose,
    );
    for form in ["test:draw", "test:fill", "test:smash"] {
        r.refused(form, "stand", &[("jug", "jug")], private, &whose);
        // The world's own pick, with no other near.
        r.refused(form, "stand", &[], private, &whose);
    }
    r.refused("test:take_off", "stand", &[], private, &whose);
    // Nobody's to ask.
    r.set("jug", F_OWNER, Value::Uint(0)).await;
    let nobodys = "it is private; next: choose another";
    r.refused("test:draw", "stand", &[("jug", "jug")], private, nobodys);
    r.set("jug", F_OWNER, other.to_value()).await;
    // One nobody marked, by the same form; its owner's, by its owner.
    r.done(0, "eden:pick_up", "me", &[("thing", "plain")]);
    r.holds(0, "plain");
    r.done(1, "eden:pick_up", "me", &[("thing", "mug")]);
    r.holds(1, "mug");
    r.done(1, "hands:set-down", "mug", &[]);
    r.walk(1, -29, 29);
    r.done(1, "test:draw", "stand", &[("jug", "jug")]);
    r.done(1, "test:take_off", "stand", &[]);
    r.holds(1, "there");
}

/// The same asked again as the act lands: a jug made private to another while a Soul walks to it is not poured from, and
/// a mug not taken. The act's own thing too: a stand made private by then is not changed.
#[tokio::test(flavor = "multi_thread")]
async fn a_thing_made_private_before_the_act_lands_is_asked_again() {
    use replica::who_may::{F_ACCESS, F_OWNER};
    let mut r = room(
        "named-whose-later",
        &[
            ("stand", "test:stand", At::Ground(-30, 27)),
            ("jug", "test:jug", At::Ground(-32, 27)),
            ("there", "eden:coffee_mug", At::In("stand", 1)),
        ],
    )
    .await;
    let other = r.w.souls[1];
    for (form, key, thing) in [
        ("test:draw", "jug", "jug"),
        ("test:take_off", "thing", "there"),
        ("test:polish", "", "stand"),
    ] {
        r.walk(0, -30, 44);
        let before = r.places();
        let named = [(key, thing)];
        let named = if key.is_empty() { &[][..] } else { &named[..] };
        let (args, on) = (r.args(named), r.made["stand"]);
        r.hands[0].send(form, on, args);
        // (on its way: 17 m to walk)
        pass(&r.w, Duration::from_secs(3));
        r.set(thing, F_OWNER, other.to_value()).await;
        r.set(thing, F_ACCESS, Value::Uint(2)).await;
        let got = socket_end(&mut r.hands[0].s);
        println!("named: {form} of one made private: {got:?}");
        assert_eq!(
            (got.kind, got.reason.as_str()),
            (2, "object.private"),
            "{got:?}"
        );
        assert_eq!(r.places(), before, "nothing taken, nothing poured");
    }
}

/// A place to sit or lie on that is made private on the way is not taken: refused, the body stands on the ground, whether
/// the place is of the act's own thing or of another. Once it is anyone's again the same act seats it.
#[tokio::test(flavor = "multi_thread")]
async fn a_place_made_private_before_the_body_is_in_it_is_not_taken() {
    use replica::who_may::{F_ACCESS, F_OWNER};
    let mut r = room_of(
        "named-whose-seat",
        &[("perch", PERCH), ("bell", BELL)],
        &[
            ("perch", "test:perch", At::Ground(-30, 27)),
            ("bell", "test:bell", At::Ground(-31, 27)),
            ("mat", "eden:sleeping_mat", At::Ground(-33, 27)),
        ],
    )
    .await;
    let other = r.w.souls[1];
    for (form, on, marked) in [
        ("test:sit", "perch", "perch"),
        ("test:sit_by", "bell", "perch"),
        ("eden:lie", "mat", "mat"),
    ] {
        r.walk(0, -30, 44);
        let (args, node) = (r.args(&[]), r.made[on]);
        r.hands[0].send(form, node, args);
        // (on its way: 17 m to walk)
        pass(&r.w, Duration::from_secs(3));
        r.set(marked, F_OWNER, other.to_value()).await;
        r.set(marked, F_ACCESS, Value::Uint(2)).await;
        let got = socket_end(&mut r.hands[0].s);
        println!("named: {form} at one made private: {got:?}");
        assert_eq!(
            (got.kind, got.reason.as_str()),
            (2, "object.private"),
            "{form}: {got:?}"
        );
        let next = "next: ask its owner, or choose another";
        assert!(got.detail.ends_with(next), "{got:?}");
        pass(&r.w, Duration::from_secs(3));
        assert_eq!(r.stands(0).0, Some(r.w.ground), "{form}: it stands");
        r.set(marked, F_ACCESS, Value::Uint(1)).await;
        r.done(0, form, on, &[]);
        assert_eq!(r.stands(0).0, Some(r.made[marked]), "{form}: in its place");
        if marked == "perch" {
            r.done(0, "eden:stand", "me", &[]);
        }
    }
}

/// On ground that is another's alone a Soul's own body stays its own: it does the body's forms and picks up its own mug.
/// What the place holds stays the owner's, a mug nobody marked that the Soul let go of there too.
#[tokio::test(flavor = "multi_thread")]
async fn a_body_is_its_souls_own_on_anothers_ground() {
    use replica::who_may::{F_ACCESS, F_OWNER};
    let mug = "eden:coffee_mug";
    let mut r = room(
        "named-own-body",
        &[
            ("stand", "test:stand", At::Ground(-30, 27)),
            ("mine", mug, At::Ground(-30, 31)),
            ("held", mug, At::Ground(-29, 31)),
            ("theirs", mug, At::Ground(-31, 31)),
        ],
    )
    .await;
    let [me, other] = [0, 1].map(|n| r.w.souls[n]);
    r.made.insert("ground", r.w.ground);
    r.set("mine", F_OWNER, me.to_value()).await;
    r.done(0, "eden:take", "held", &[]);
    r.set("ground", F_OWNER, other.to_value()).await;
    r.set("ground", F_ACCESS, Value::Uint(2)).await;
    let private = "object.private";
    r.done(0, "eden:nod", "me", &[]);
    r.refused("eden:pick_up", "me", &[("thing", "theirs")], private, "");
    r.refused("eden:take", "theirs", &[], private, "");
    r.refused("test:rest", "stand", &[("jug", "held")], private, "");
    r.done(0, "eden:pick_up", "me", &[("thing", "mine")]);
    r.holds(0, "mine");
    r.done(0, "hands:set-down", "held", &[]);
    r.refused("eden:pick_up", "me", &[("thing", "held")], private, "");
}

/// Leaving is never refused for whose the thing or the place is by then: on ground that has become another's alone a Soul
/// gives up its role at a thing and gets up from it, by the thing's own form, by the body's and by a bare `rise` aimed at
/// it. What else the thing does is its owner's, sitting down again too.
#[tokio::test(flavor = "multi_thread")]
async fn a_leave_is_taken_whoever_the_thing_is_by_then() {
    use replica::who_may::{F_ACCESS, F_OWNER};
    let perch = At::Ground(-30, 27);
    let mut r = room_of(
        "private-leave",
        &[("perch", PERCH)],
        &[("perch", "test:perch", perch)],
    )
    .await;
    let other = r.w.souls[1];
    r.made.insert("ground", r.w.ground);
    r.set("ground", F_OWNER, other.to_value()).await;
    let seat = r.made["perch"];
    let private = "object.private";
    for way in ["test:get_up", "eden:stand", "eden:rise"] {
        r.set("ground", F_ACCESS, Value::Uint(1)).await;
        r.done(0, "test:sit", "perch", &[]);
        r.done(0, "test:join", "perch", &[]);
        assert_eq!(r.stands(0).0, Some(seat), "sits");
        r.set("ground", F_ACCESS, Value::Uint(2)).await;
        r.refused("test:polish", "perch", &[], private, "");
        r.done(0, "test:leave", "perch", &[]);
        r.done(
            0,
            way,
            if way == "eden:stand" { "me" } else { "perch" },
            &[],
        );
        assert_eq!(r.stands(0).0, Some(r.w.ground), "{way}: up");
        // Up already, it is no leave any more.
        r.refused("test:get_up", "perch", &[], private, "");
        r.refused("test:sit", "perch", &[], private, "");
        r.refused("test:join", "perch", &[], private, "");
    }
}

/// A barrel is pushed, never carried: no form takes it into the hand but one that needs to push it.
#[tokio::test(flavor = "multi_thread")]
async fn what_is_only_pushed_goes_into_no_hand() {
    let mut r = room(
        "named-heavy",
        &[
            ("stand", "test:stand", At::Ground(-30, 27)),
            ("barrel", "eden:barrel", At::In("stand", 2)),
        ],
    )
    .await;
    for named in [&[][..], &[("thing", "barrel")][..]] {
        r.refused("test:take_off", "stand", named, "moves_by", "next: push it");
    }
    r.done(0, "eden:push", "me", &[("thing", "barrel")]);
    r.holds(0, "barrel");
}

/// #10069: the lockers as they ship. What a Soul puts in at the open door is there behind the locked one, whose keeper
/// alone unlocks it; at the open door again another Soul looks in and takes it out. The last place, at the far end, is
/// put into and taken from as the first is.
#[tokio::test(flavor = "multi_thread")]
async fn lockers_hold_what_is_put_in_and_open_for_their_keeper() {
    const FULL: [&str; 11] = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k"];
    let mug = "eden:coffee_mug";
    let mut things = vec![
        ("lockers", "eden:lockers", At::Ground(-30, 27)),
        ("mine", mug, At::Ground(-30, 31)),
    ];
    things.extend(FULL.map(|t| (t, mug, At::In("lockers", 0))));
    let mut r = room("lockers", &things).await;
    let inside = Some(r.made["lockers"]);
    r.done(0, "eden:take", "mine", &[]);
    let shut = "Its door is shut: open it first.";
    r.refused("eden:put_in", "lockers", &[], "field_differs", shut);
    r.done(0, "eden:open", "lockers", &[]);
    r.done(0, "eden:put_in", "lockers", &[]);
    assert_eq!(r.places()["mine"].0, inside, "put in");
    r.done(0, "eden:close", "lockers", &[]);
    r.done(0, "eden:lock", "lockers", &[]);
    // Shut and locked: the other Soul neither unlocks it, opens it, looks in nor takes a thing out.
    for (verb, why) in [
        ("eden:unlock", "not_linked"),
        ("eden:unlock_unkept", "already_linked"),
        ("eden:open", "field_differs"),
        ("eden:look_in", "field_differs"),
        ("eden:take_out", "not-permitted"),
    ] {
        let got = r.act(1, verb, "lockers", &[]);
        assert_eq!((got.kind, got.reason.as_str()), (2, why), "{verb}: {got:?}");
    }
    assert_eq!(r.places()["mine"].0, inside, "still there");
    r.done(0, "eden:unlock", "lockers", &[]);
    r.done(0, "eden:open", "lockers", &[]);
    // At the open door the other Soul takes out what it sees once it has looked in, the last and the first.
    let got = r.act(1, "eden:take_out", "lockers", &[]);
    assert_eq!(
        (got.kind, got.reason.as_str()),
        (2, "not-permitted"),
        "{got:?}"
    );
    r.done(1, "eden:look_in", "lockers", &[]);
    for thing in ["mine", "a"] {
        r.done(1, "eden:take_out", "lockers", &[("thing", thing)]);
        r.holds(1, thing);
    }
}

/// A set-down on a private thing is refused like every other use of it, and each next step works. The owner sets things
/// on it as ever. Who stands on private ground puts down what they hold all the same, and is told whose it counts as
/// from then on; a thing with an owner of its own stays its owner's.
#[tokio::test(flavor = "multi_thread")]
async fn a_set_down_on_a_private_thing_is_refused_and_a_full_hand_can_always_be_emptied() {
    use replica::who_may::{F_ACCESS, F_OWNER};
    const DESK: &str = r#"{ "format": "souls-entry/1", "kind": "test:desk", "owner": "thing",
      "motion": { "how": "fixed" }, "loose": { "ever": true },
      "geometry": { "bounds_mm": [1400, 750, 700], "solids_mm": [[0, 0, 700, 350, 0, 0, 750]] } }"#;
    let mug = "eden:coffee_mug";
    let things = [
        ("desk", "test:desk", At::Ground(-29, 27)),
        ("plain", mug, At::Ground(-30, 31)),
        ("mine", mug, At::Ground(-29, 31)),
        ("theirs", mug, At::Ground(-28, 31)),
    ];
    let mut r = room_of("private-put", &[("desk", DESK)], &things).await;
    let [me, other] = [0, 1].map(|n| r.w.souls[n]);
    r.set("desk", F_OWNER, other.to_value()).await;
    r.set("desk", F_ACCESS, Value::Uint(2)).await;
    r.set("mine", F_OWNER, me.to_value()).await;
    let put = |r: &mut Room, who: usize, thing: &str, word: &str, by: Option<&str>| {
        let place = Value::Text(Name::new(&format!("place:{word}")).unwrap());
        let mut to = BTreeMap::from([(1, place)]);
        to.extend(by.map(|b| (2, r.made[b].to_value())));
        let got = r.hands[who].act("hands:set-down", r.made[thing], to);
        println!("private-put: {who} puts {thing} {word} {by:?}: {got:?}");
        got
    };
    let whose = format!("Soul {}'s", replica::world_model::show(other));
    for thing in ["plain", "mine"] {
        r.walk(0, -29, 30);
        r.done(0, "eden:take", thing, &[]);
        r.walk(0, -29, 28);
        let got = put(&mut r, 0, thing, "on", Some("desk"));
        assert_eq!(
            (got.kind, got.reason.as_str()),
            (2, "object.private"),
            "{got:?}"
        );
        assert!(
            got.detail.contains(&whose) && got.detail.contains("; next: "),
            "{got:?}"
        );
        r.holds(0, thing);
        let got = put(&mut r, 0, thing, "next_to", Some("desk"));
        assert_eq!(
            (got.kind, got.detail.as_str()),
            (1, ""),
            "beside it: {got:?}"
        );
        r.done(0, "eden:take", thing, &[]);
        let got = put(&mut r, 0, thing, "here", None);
        assert_eq!(
            (got.kind, got.detail.as_str()),
            (1, ""),
            "where it stands: {got:?}"
        );
    }
    // The desk's owner, at their own desk.
    r.walk(1, -28, 30);
    r.done(1, "eden:take", "theirs", &[]);
    r.walk(1, -28, 28);
    let got = put(&mut r, 1, "theirs", "on", Some("desk"));
    assert_eq!((got.kind, got.detail.as_str()), (1, ""), "{got:?}");
    assert_eq!(r.places()["theirs"].0, Some(r.made["desk"]), "on the desk");
    r.done(1, "eden:take", "theirs", &[]);
    // The ground itself becomes the other's alone while the first Soul holds an unmarked mug, then one of its own.
    let ground = r.w.ground;
    r.made.insert("ground", ground);
    r.done(0, "eden:take", "plain", &[]);
    r.set("ground", F_OWNER, other.to_value()).await;
    r.set("ground", F_ACCESS, Value::Uint(2)).await;
    let got = put(&mut r, 0, "plain", "here", None);
    let says = format!(
        "what it was put down in is {whose} and private, and it counts as that too now: only they can take it from there"
    );
    assert_eq!((got.kind, got.detail), (1, says));
    let got = r.act(0, "eden:take", "plain", &[]);
    assert_eq!(
        (got.kind, got.reason.as_str()),
        (2, "object.private"),
        "{got:?}"
    );
    r.done(0, "eden:take", "mine", &[]);
    let got = put(&mut r, 0, "mine", "here", None);
    assert_eq!((got.kind, got.detail.as_str()), (1, ""), "{got:?}");
    // The same by the body's own form, at its own body, which has no mark either.
    r.done(0, "eden:take", "mine", &[]);
    let pair = |key: &str, to: Value| Value::Array(vec![Value::Bytes(key.into()), to]);
    let args = vec![
        pair("thing", r.made["mine"].to_value()),
        pair("at", Value::Bytes(b"here".to_vec())),
    ];
    let args = BTreeMap::from([(1, Value::Array(args))]);
    let body = r.on(0, "me");
    let got = r.hands[0].act("eden:put", body, args);
    println!("private-put: 0 puts mine by its body's form: {got:?}");
    assert_eq!((got.kind, got.detail.as_str()), (1, ""), "{got:?}");
    assert_eq!(r.places()["mine"].0, Some(ground), "on the ground");
}
