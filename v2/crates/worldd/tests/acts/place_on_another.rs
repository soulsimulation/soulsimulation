//! #8745: a place on another thing that the act leaves out. The collage paper's `mount` (its entry from
//! `content/kinds`) and a made-up sorting table's `sort` both put a held thing into a free place of another thing, and
//! their selects say which. Named by the caller it was refused `slot-unknown` wherever the world pins the kind by
//! another hash than its entry loads under, and left out `arg-missing`. Named it is now taken, and left out the world
//! gives the first free place, in the select's own order.
use super::*;

#[path = "counts.rs"]
mod counts;
#[path = "trial_fuzz.rs"]
mod trial_fuzz;
#[path = "refilled.rs"]
mod refilled;

const BOARD: &str = "eden:collage_board";
const PAPER: &str = "eden:collage_paper";
/// Not a rack and not a table: a board whose cells take mosaic tiles alone (#8809).
const MOSAIC: &str = "eden:mosaic_board";
const PEGS: &str = "test:pegs";
const SORTER: &str = "test:sorter";
const TAG: &str = "test:tag";
/// A closed container, whose one shelf nobody but its owner sees, and nobody owns.
const LOCKER: &str = "test:locker";
/// A rail whose one place takes cups alone, and a tray whose first place takes cups and whose second takes tags.
const RAIL: &str = "test:cup_rail";
const TRAY: &str = "test:tray";
/// A cart whose one place takes any thing, and a sign a Soul walks up to and then to its side: that act does nothing to the
/// sign and keeps it for nobody, so what holds the sign may go meanwhile.
const CART: &str = "test:cart";
const SIGN: &str = "test:sign";

/// The made-up rail of two hooks with a body's place beside them, the table near it that sorts a held tag onto a hook
/// or onto a locker's shelf, the tag and the locker.
fn made_up() -> [(&'static str, Json); 8] {
    let select = r#""select": { "of": "free_slots", "kind": "test:pegs", "in": "parent", "anchor": "me",
        "order": "nearest", "rank": 1 }"#;
    let sort = |take: &str| {
        format!(
            r#"{{ "who": "anyone", "starts": "act",
          "takes": {{ "item": {{ "type": "thing", "select": {{ "of": "things", "in": "held", "anchor": "me",
              "order": "nearest", "rank": 1 }} }}, "hook": {{ {take} }} }},
          "needs": [{{ "need": "held_by_actor", "thing": {{ "arg": "item" }} }}],
          "steps": [{{ "step": "walk_to", "point": {{ "arg": "hook" }} }}, {{ "step": "put", "slot": {{ "arg": "hook" }} }}],
          "effects": [{{ "change": "reparent", "what": {{ "arg": "item" }}, "into": {{ "arg": "hook" }},
            "event": "sorted" }}] }}"#
        )
    };
    let sorter = format!(
        r#"{{ "format": "souls-entry/1", "kind": "test:sorter", "owner": "thing",
      "forms": {{ "sort": {}, "sort_unsaid": {}, "sort_away": {}, "sort_tray": {} }} }}"#,
        sort(&format!(r#""type": "slot", {select}"#)),
        sort(r#""type": "slot""#),
        sort(
            r#""type": "slot", "select": { "of": "free_slots", "kind": "test:locker", "in": "here", "anchor": "me",
        "order": "nearest", "rank": 1 }"#
        ),
        sort(
            r#""type": "slot", "select": { "of": "free_slots", "kind": "test:tray", "in": "here", "anchor": "me",
        "order": "nearest", "rank": 1 }"#
        ),
    );
    // The rail's and the tray's own act, over their own places (`in` `this`).
    let stow = sort(
        r#""type": "slot", "select": { "of": "free_slots", "in": "this", "anchor": "me", "order": "nearest",
        "rank": 1 }"#,
    );
    // The same with no hand needed: a tag on the ground is moved into its place, as a bicycle is wheeled into a rack.
    let tuck = r#"{ "who": "anyone", "starts": "act",
      "takes": { "item": { "type": "thing", "select": { "of": "things", "kind": "test:tag", "in": "here",
          "anchor": "me", "order": "nearest", "rank": 1 } },
        "hook": { "type": "slot", "select": { "of": "free_slots", "in": "this", "anchor": "me", "order": "nearest",
          "rank": 1 } } },
      "needs": [{ "need": "slot_free", "slot": { "arg": "hook" } }],
      "steps": [{ "step": "walk_to", "point": { "arg": "hook" } }, { "step": "put", "slot": { "arg": "hook" } }],
      "effects": [{ "change": "reparent", "what": { "arg": "item" }, "into": { "arg": "hook" }, "event": "tucked" }] }"#;
    // #8921: the tray itself into the nearest locker's shelf, at once: no walk, no hand.
    let shut_away = r#"{ "who": "anyone", "starts": "act",
      "takes": { "into": { "type": "slot", "select": { "of": "free_slots", "kind": "test:locker", "in": "here",
          "anchor": "me", "order": "nearest", "rank": 1 } } },
      "needs": [], "steps": [],
      "effects": [{ "change": "reparent", "what": "this", "into": { "arg": "into" }, "event": "shut" }] }"#;
    // #8920: the tray out of the world, at once.
    let discard = r#"{ "who": "anyone", "starts": "act", "needs": [], "steps": [],
      "effects": [{ "change": "remove", "what": "this", "event": "discarded" }] }"#;
    // #9680: the same after 3 s, as a last bite is.
    let wear_out = discard.replace(
        r#""steps": []"#,
        r#""steps": [{ "step": "wait", "us": 3000000 }]"#,
    );
    // #9680: 3 s, then a field of the tray set, as a book is read.
    let mark = r#"{ "who": "anyone", "starts": "act", "needs": [], "steps": [{ "step": "wait", "us": 3000000 }],
      "effects": [{ "change": "set", "field": "marked", "to": true, "event": "marked" }] }"#;
    // #9728: a helper's link to the tray, and two leaves of 1 s: one also marks the tray, one also takes a tag the
    // helper holds out of the world.
    let leave = |also: &str| {
        format!(
            r#"{{ "who": {{ "link": "helper" }}, "starts": "act", "needs": [],
          "steps": [{{ "step": "wait", "us": 1000000 }}],
          "effects": [{also}, {{ "change": "unlink", "link": "helper", "from": "actor", "event": "stopped_helping" }}] }}"#
        )
    };
    // #9728: 1 s at the tray that changes nothing on it.
    let look_over = r#"{ "who": "anyone", "starts": "act", "needs": [],
      "steps": [{ "step": "wait", "us": 1000000 }], "effects": [] }"#;
    let help = r#"{ "who": "anyone", "starts": "act", "needs": [], "steps": [],
      "effects": [{ "change": "link", "link": "helper", "from": "actor", "event": "helping" }] }"#;
    let stop_helping =
        leave(r#"{ "change": "set", "field": "marked", "to": true, "event": "marked" }"#);
    let bow_out =
        leave(r#"{ "change": "remove", "what": { "held": "test:tag" }, "event": "tag_gone" }"#);
    let front = r#""points": { "front": { "role": "stand", "at_mm": [0, 0, 700], "yaw_mdeg": 180000 } },
      "geometry": { "bounds_mm": [1000, 900, 400] }"#;
    let rail = format!(
        r#"{{ "format": "souls-entry/1", "kind": "test:cup_rail", "owner": "thing", {front},
      "slots": {{ "peg": {{ "admits": "thing", "kinds": ["test:cup"], "most": 1, "at_mm": [0, 800, 0],
        "stand": "front" }} }}, "forms": {{ "stow": {stow} }} }}"#
    );
    let tray = format!(
        r#"{{ "format": "souls-entry/1", "kind": "test:tray", "owner": "thing", {front},
      "state": {{ "marked": {{ "n": 28, "type": "bool", "default": false, "audience": {{ "rule": "everyone" }} }} }},
      "links": {{ "helper": {{ "n": 1, "from": "body", "most": 4, "audience": {{ "rule": "everyone" }} }} }},
      "slots": {{ "cups": {{ "admits": "thing", "kinds": ["test:cup"], "most": 1, "at_mm": [300, 800, 0],
          "stand": "front" }},
        "tags": {{ "admits": "thing", "kinds": ["test:tag"], "most": 1, "at_mm": [-300, 800, 0],
          "stand": "front" }} }}, "forms": {{ "stow": {stow}, "tuck": {tuck}, "shut_away": {shut_away}, "discard": {discard},
        "wear_out": {wear_out}, "mark": {mark}, "help": {help}, "stop_helping": {stop_helping},
        "bow_out": {bow_out}, "look_over": {look_over} }} }}"#
    );
    let cart = format!(
        r#"{{ "format": "souls-entry/1", "kind": "test:cart", "owner": "thing", {front},
      "slots": {{ "bed": {{ "admits": "thing", "most": 1, "at_mm": [0, 0, 0], "stand": "front" }} }},
      "forms": {{ "shut_away": {shut_away}, "discard": {discard} }} }}"#
    );
    [
        (
            PEGS,
            parse(
                r#"{ "format": "souls-entry/1", "kind": "test:pegs", "owner": "thing",
      "points": { "front": { "role": "stand", "at_mm": [0, 0, 700], "yaw_mdeg": 180000 },
        "by": { "role": "stand", "at_mm": [1500, 0, 600] } },
      "slots": { "hook_1": { "admits": "thing", "most": 1, "at_mm": [-300, 1200, 0], "stand": "front" },
        "hook_2": { "admits": "thing", "most": 1, "at_mm": [300, 1200, 0], "stand": "front" },
        "nook": { "admits": "body", "most": 1, "at_mm": [1500, 0, 0], "stand": "by" } },
      "state": { "marked": { "n": 28, "type": "bool", "default": false, "audience": { "rule": "everyone" } } },
      "geometry": { "bounds_mm": [1000, 1400, 100] },
      "forms": { "lean": { "who": "anyone", "starts": "act",
        "takes": { "place": { "type": "slot",
          "select": { "of": "free_slots", "in": "this", "anchor": "me", "order": "nearest", "rank": 1 } } },
        "needs": [{ "need": "slot_free", "slot": { "arg": "place" } }],
        "steps": [{ "step": "walk_to", "point": { "arg": "place" } }],
        "effects": [{ "change": "reparent", "what": "actor", "into": { "arg": "place" }, "event": "leaned" }] },
        "lean_off": { "who": "anyone", "starts": "act", "needs": [], "steps": [{ "step": "rise" }],
        "effects": [{ "change": "set", "field": "marked", "to": true, "event": "marked" },
          { "change": "reparent", "what": "actor", "into": "here", "event": "stood_off" }] } } }"#,
            )
            .unwrap(),
        ),
        (
            LOCKER,
            parse(
                r#"{ "format": "souls-entry/1", "kind": "test:locker", "owner": "thing",
      "points": { "front": { "role": "stand", "at_mm": [0, 0, 900], "yaw_mdeg": 180000 } },
      "slots": { "shelf": { "admits": "thing", "most": 1, "at_mm": [0, 1000, 0], "stand": "front" } },
      "closed": { "audience": { "rule": "owner" }, "fields": [] },
      "geometry": { "bounds_mm": [1600, 1800, 1000] } }"#,
            )
            .unwrap(),
        ),
        (SORTER, parse(&sorter).unwrap()),
        (RAIL, parse(&rail).unwrap()),
        (TRAY, parse(&tray).unwrap()),
        (CART, parse(&cart).unwrap()),
        (
            SIGN,
            parse(
                r#"{ "format": "souls-entry/1", "kind": "test:sign", "owner": "thing",
      "points": { "front": { "role": "stand", "at_mm": [0, 0, 700], "yaw_mdeg": 180000 },
        "by": { "role": "stand", "at_mm": [-1500, 0, 700] } },
      "geometry": { "bounds_mm": [300, 300, 50] },
      "forms": { "look_round": { "who": "anyone", "starts": "act", "needs": [],
        "steps": [{ "step": "walk_to", "point": "front" }, { "step": "walk_to", "point": "by" }],
        "effects": [] } } }"#,
            )
            .unwrap(),
        ),
        (
            TAG,
            parse(
                r#"{ "format": "souls-entry/1", "kind": "test:tag", "owner": "thing",
      "geometry": { "bounds_mm": [100, 20, 60] },
      "forms": { "take": { "who": "anyone", "starts": "act", "needs": [{ "need": "hand", "free": true }],
        "steps": [{ "step": "take" }],
        "effects": [{ "change": "reparent", "what": "this", "into": "actor_hand", "event": "taken" }] },
        "sort_out": { "who": "anyone", "starts": "act",
          "takes": { "hook": { "type": "slot", "select": { "of": "free_slots", "kind": ["test:cup_rail", "test:tray"],
            "in": "here", "anchor": "me", "order": "nearest", "rank": 1 } } },
          "needs": [{ "need": "held_by_actor" }],
          "steps": [{ "step": "walk_to", "point": { "arg": "hook" } }, { "step": "put", "slot": { "arg": "hook" } }],
          "effects": [{ "change": "reparent", "what": "this", "into": { "arg": "hook" }, "event": "sorted" }] },
        "slide": { "who": "anyone", "starts": "act",
          "takes": { "hook": { "type": "slot", "select": { "of": "free_slots", "kind": "test:tray", "in": "here",
            "anchor": "me", "order": "nearest", "rank": 1 } } },
          "needs": [],
          "steps": [{ "step": "walk_to", "point": { "arg": "hook" } }, { "step": "put", "slot": { "arg": "hook" } }],
          "effects": [{ "change": "reparent", "what": "this", "into": { "arg": "hook" }, "event": "slid" }] } },
      "motion": { "how": "one_hand" }, "loose": { "ever": true } }"#,
            )
            .unwrap(),
        ),
    ]
}

/// The test world's entries with the collage's and the made-up ones.
fn with_these() -> Json {
    let Json::Obj(mut all) = entries() else {
        unreachable!("the entries")
    };
    for (kind, text) in [
        (
            BOARD,
            include_str!("../../../../../content/kinds/collage/collage_board.json"),
        ),
        (
            PAPER,
            include_str!("../../../../../content/kinds/collage/collage_paper.json"),
        ),
        (
            MOSAIC,
            include_str!("../../../../../content/kinds/art/mosaic_board.json"),
        ),
    ] {
        all.push((kind.into(), parse(text).unwrap()));
    }
    all.extend(made_up().map(|(k, e)| (k.to_owned(), e)));
    Json::Obj(all)
}

fn board() -> Id {
    id(120)
}
fn far_board() -> Id {
    id(121)
}
fn papers() -> [Id; 2] {
    [id(122), id(123)]
}
fn pegs() -> Id {
    id(124)
}
fn sorter() -> Id {
    id(125)
}
fn tags() -> [Id; 2] {
    [id(126), id(127)]
}

/// Clear ground west of the fixtures: the nearer board's place, µm.
fn spot(dx: i64, dz: i64) -> Vec3 {
    Vec3::new(-54_000_000 + dx, 0, 40_000_000 + dz)
}
/// Where the two walkers stand: 2.2 m from the nearer board, the first a little west of its middle.
fn stands() -> [Vec3; 2] {
    [spot(-100_000, 2_200_000), spot(900_000, 2_200_000)]
}

fn walkers((town, ground): (Town, Id)) -> Result<Bodies, replica::effects::Refusal> {
    let [a, b] = stands();
    let mut all = bodies_on(town, ground, [(ground, a), (ground, b)])?;
    // The hooks' third place, a body's, as a served world registers it.
    all.add_place(sim::slots::PlaceAt {
        thing: pegs(),
        place: replica::moves::Place {
            slot: 3,
            height: 0,
            stand: [0, 600_000],
        },
        point: spot(1_500_000, 5_000_000),
        facing: Quat::IDENTITY,
        floor: ground,
        more: Vec::new(),
        turns: Vec::new(),
        yaw: 0,
    })?;
    Ok(all)
}

/// What fills a place at the start: `thing` of `kind` in slot `slot` of `on`.
fn inside(thing: Id, kind: &str, on: Id, slot: u64) -> (Id, Change) {
    let (parent, mut change) = create(thing, kind, on, Vec3::ZERO);
    if let Change::Create { pose, .. } = &mut change {
        pose.frame.slot = Some(slot);
        pose.support = Support::Slot;
    }
    (parent, change)
}

/// The test world with two boards, two papers, the hooks, the table and two tags, the nearer board private to the
/// second walker's Soul when `private`, `full` things in places, and `more`.
fn laid_out(private: bool, full: &[(Id, &str, Id, u64)], more: Vec<(Id, Change)>) -> Replica {
    let g = ground();
    let near = |i: usize, dx: i64| {
        let s = stands()[i];
        Vec3::new(s.x + dx, 0, s.z)
    };
    let mut nearer = create(board(), BOARD, g, spot(0, 0));
    if let Change::Create { fields, .. } = &mut nearer.1
        && private
    {
        fields.insert(replica::who_may::F_OWNER, w2().to_value());
        fields.insert(replica::who_may::F_ACCESS, Value::Uint(2));
    }
    let mut all = built();
    for (who, at) in [w1(), w2()].into_iter().zip(stands()) {
        for (_, c) in &mut all {
            if let Change::Create { node, pose, .. } = c
                && *node == who
            {
                pose.position = at;
            }
        }
    }
    all.extend([
        nearer,
        create(far_board(), BOARD, g, spot(-5_000_000, 0)),
        create(papers()[0], PAPER, g, near(0, 300_000)),
        create(papers()[1], PAPER, g, near(1, 300_000)),
        create(pegs(), PEGS, g, spot(0, 5_000_000)),
        create(sorter(), SORTER, g, spot(0, 3_200_000)),
        create(tags()[0], TAG, g, near(0, -300_000)),
        create(tags()[1], TAG, g, near(1, -300_000)),
    ]);
    all.extend(full.iter().map(|(t, k, on, s)| inside(*t, k, *on, *s)));
    all.extend(more);
    world_of(zone_place(), all)
}

struct Laid {
    run: Run,
    made: Replica,
    sent: u64,
}

impl Laid {
    fn new(private: bool, full: &[(Id, &str, Id, u64)]) -> Laid {
        let made = laid_out(private, full, Vec::new());
        Laid::from(made, Mem::with(Vec::new()))
    }

    fn from(made: Replica, store: Mem) -> Laid {
        Laid::in_town(made, store, town)
    }

    fn in_town(made: Replica, store: Mem, town: fn() -> (Town, Id)) -> Laid {
        Laid::of_kinds(made, store, town, with_these())
    }

    fn of_kinds(made: Replica, store: Mem, town: fn() -> (Town, Id), kinds: Json) -> Laid {
        Laid::edited(made, store, town, kinds, None)
    }

    /// [`Laid::of_kinds`], its things the creator's to remove when there is one.
    fn edited(
        made: Replica,
        store: Mem,
        town: fn() -> (Town, Id),
        kinds: Json,
        creator: Option<Id>,
    ) -> Laid {
        let bodies = Box::new(move |_: &worldd::bodies::Placed| walkers(town()));
        Laid::with_bodies(made, store, bodies, kinds, creator)
    }

    fn with_bodies(
        made: Replica,
        store: Mem,
        bodies: answers::MakeBodies,
        kinds: Json,
        creator: Option<Id>,
    ) -> Laid {
        let mut cfg = Config::new(LINEAGE, 1);
        cfg.edits = creator.map(|creator| replica::edit::World {
            creator,
            kinds: tree_rules().kinds,
        });
        cfg.lockstep = true;
        cfg.bodies = Some(bodies);
        cfg.engine = Some((tree_rules(), Vec::new()));
        let rules = Rules {
            kinds: kinds.into(),
            moves: Json::Obj(Vec::new()),
        };
        let world =
            answers::start(made.frozen(), rules, store.clone(), cfg).expect("the world starts");
        let run = Run {
            world,
            store,
            path: std::path::PathBuf::new(),
        };
        Laid { run, made, sent: 0 }
    }

    /// Sends each act (Soul, verb, target, arguments) to arrive at `tick`, runs to `to`, and gives each one's final
    /// answer, in order: its receipt, or its refusal's name and words. An act with none by then is left open.
    fn acts(
        &mut self,
        tick: i64,
        to: i64,
        acts: &[(Id, &str, Id, BTreeMap<u64, Value>)],
    ) -> Vec<Result<(), (String, String)>> {
        let replies: Vec<_> = acts
            .iter()
            .map(|(soul, verb, on, args)| {
                self.sent += 1;
                let (tx, rx) = std::sync::mpsc::channel();
                let bytes = intent_bytes(*soul, self.sent, verb, Some(*on), args.clone());
                self.run
                    .world
                    .events
                    .send(answers::Event::ArrivalAt {
                        tick,
                        bytes,
                        reply: tx,
                    })
                    .unwrap();
                rx
            })
            .collect();
        let (done, ran) = std::sync::mpsc::channel();
        self.run
            .world
            .events
            .send(answers::Event::RunTo { tick: to, done })
            .unwrap();
        ran.recv().unwrap();
        replies
            .iter()
            .zip(acts)
            .map(|(rx, (_, verb, ..))| {
                let ends: Vec<_> = rx
                    .try_iter()
                    .filter(|f| answers::progress_of(f).is_none())
                    .collect();
                assert_eq!(ends.len(), 1, "{verb}: one final answer, never left open");
                answer_in(&ends[0])
                    .1
                    .map(|_| ())
                    .map_err(|e| (e, detail_in(&ends[0])))
            })
            .collect()
    }

    fn one(
        &mut self,
        tick: i64,
        to: i64,
        soul: Id,
        verb: &str,
        on: Id,
        args: BTreeMap<u64, Value>,
    ) -> Result<(), (String, String)> {
        self.acts(tick, to, &[(soul, verb, on, args)]).remove(0)
    }

    fn now(&self) -> Replica {
        self.run.replay_on(self.made.frozen())
    }
}

/// A refusal's words in its answer frame (field 8).
pub(crate) fn detail_in(frame: &[u8]) -> String {
    let Value::Map(m) = decode(frame).unwrap().value else {
        panic!("a frame")
    };
    let Some(Value::Map(a)) = m.get(&2) else {
        panic!("an answer")
    };
    match a.get(&8) {
        Some(Value::Bytes(b)) => String::from_utf8(b.clone()).unwrap(),
        _ => String::new(),
    }
}

fn none() -> BTreeMap<u64, Value> {
    BTreeMap::new()
}

/// Argument `key` as slot `slot` of `on`, as the wire names a place of another thing.
fn place(key: &str, on: Id, slot: u64) -> BTreeMap<u64, Value> {
    BTreeMap::from([(
        1,
        Value::Array(vec![Value::Array(vec![
            Value::Bytes(key.as_bytes().to_vec()),
            Value::Array(vec![on.to_value(), Value::Uint(slot)]),
        ])]),
    )])
}

/// The take of `thing` by `who`, then `verb` on `on` with `args`: the second's answer.
fn take_then(
    w: &mut Laid,
    who: Id,
    thing: Id,
    verb: &str,
    on: Id,
    args: BTreeMap<u64, Value>,
) -> Result<(), (String, String)> {
    w.one(1, 200, who, "test:take", thing, none())
        .expect("taken in the hand");
    let got = w.one(201, 800, who, verb, on, args);
    println!("#8745 {verb}: {got:?}");
    got
}

/// With the place named, both acts are done: the fill is all that was missing.
#[test]
fn i8745_a_place_on_another_thing_named_by_the_caller_is_taken() {
    let mut w = Laid::new(false, &[]);
    take_then(
        &mut w,
        w1(),
        papers()[0],
        "eden:mount",
        papers()[0],
        place("patch", board(), 5),
    )
    .expect("mounted on the named patch");
    assert_eq!(parent(&w.now(), papers()[0]), (Some(board()), Some(5)));
    w.run.stop();

    let mut w = Laid::new(false, &[]);
    take_then(
        &mut w,
        w1(),
        tags()[0],
        "test:sort",
        sorter(),
        place("hook", pegs(), 2),
    )
    .expect("sorted onto the named hook");
    assert_eq!(parent(&w.now(), tags()[0]), (Some(pegs()), Some(2)));
    w.run.stop();

    // A rack of its own kind that borrows the board's entry by its map row (field 27): the entry's places are its own.
    let lent = borrowing(
        create(id(140), RACK, ground(), spot(0, -4_000_000)),
        BOARD,
        &[],
    );
    let mut w = Laid::from(laid_out(false, &[], vec![lent]), Mem::with(Vec::new()));
    let args = place("patch", id(140), 1);
    take_then(&mut w, w1(), papers()[0], "eden:mount", papers()[0], args)
        .expect("mounted on the borrowed entry's patch");
    assert_eq!(parent(&w.now(), papers()[0]), (Some(id(140)), Some(1)));
    w.run.stop();
}

/// The collage paper mounted from its own offer: on the nearer board, on the free patch nearest the Soul.
#[test]
fn i8745_paper_is_mounted_on_the_nearest_boards_nearest_free_patch() {
    // patch_5 (slot 5) is the front row's middle, nearest the Soul; with it filled, patch_4 is.
    for (full, slot) in [(Vec::new(), 5), (vec![(id(130), PAPER, board(), 5)], 4)] {
        let mut w = Laid::new(false, &full);
        take_then(&mut w, w1(), papers()[0], "eden:mount", papers()[0], none()).expect("mounted");
        assert_eq!(
            parent(&w.now(), papers()[0]),
            (Some(board()), Some(slot)),
            "the nearest free patch, never a taken one"
        );
        w.run.stop();
    }
}

/// A full board is passed over for the next one; with every board full the refusal says what was sought and what to
/// do, and the paper stays in the hand. A board private to someone else is never given, as it is never a seat.
#[test]
fn i8745_a_full_or_private_board_is_passed_over_and_none_free_says_what_was_sought() {
    let filled = |on: Id, from: u64| (1..=6).map(move |s| (id(from + s), PAPER, on, s));
    let nearer: Vec<_> = filled(board(), 130).collect();
    for (private, full) in [(false, nearer.clone()), (true, Vec::new())] {
        let mut w = Laid::new(private, &full);
        take_then(&mut w, w1(), papers()[0], "eden:mount", papers()[0], none())
            .expect("mounted on the other board");
        assert_eq!(
            parent(&w.now(), papers()[0]).0,
            Some(far_board()),
            "private {private}"
        );
        w.run.stop();
    }
    let all: Vec<_> = nearer.into_iter().chain(filled(far_board(), 140)).collect();
    let mut w = Laid::new(false, &all);
    let got = take_then(&mut w, w1(), papers()[0], "eden:mount", papers()[0], none());
    assert_eq!(
        got,
        Err((
            "thing.none-selected".to_owned(),
            "patch: no eden:collage_board with a place free to you within 20 m; next: empty a place on one, or stand \
             within 20 m of one with a free place"
                .to_owned()
        ))
    );
    assert_eq!(parent(&w.now(), papers()[0]).0, Some(w1()), "in the hand");
    w.run.stop();
}

/// The made-up table: a held tag goes onto the hook nearest the Soul that is free; a place the form does not say how to
/// choose is still the caller's to name; with both hooks full it says what it sought.
#[test]
fn i8745_a_made_up_tables_place_is_filled_by_its_select_alone() {
    let hooks = |n: u64| -> Vec<_> { (1..=n).map(|s| (id(130 + s), TAG, pegs(), s)).collect() };
    for (form, full, then) in [
        ("test:sort", 0, Ok(1)),
        ("test:sort", 1, Ok(2)),
        (
            "test:sort_unsaid",
            0,
            Err((
                "arg-missing",
                "it needs hook (a place, as a thing's id, / and the place's name); next: look for one, then ask again with it",
            )),
        ),
        (
            "test:sort",
            2,
            Err((
                "thing.none-selected",
                "hook: no test:pegs with a place free to you beside it; next: empty a place on one, or put one with \
                 a free place beside it",
            )),
        ),
    ] {
        let mut w = Laid::new(false, &hooks(full));
        let got = take_then(&mut w, w1(), tags()[0], form, sorter(), none());
        let at = parent(&w.now(), tags()[0]);
        match then {
            Ok(slot) => {
                got.expect("sorted");
                assert_eq!(at, (Some(pegs()), Some(slot)), "{form}, {full} full");
            }
            Err((name, words)) => {
                let (n, said) = got.expect_err("refused");
                assert_eq!(n, name, "{form}, {full} full");
                assert!(said.contains(words), "{form}: {said}");
                assert_eq!(at.0, Some(w1()), "still in the hand");
            }
        }
        w.run.stop();
    }
}

/// Two racks of hooks as near the Soul, each stood at as near it: the choice is not the world's, as for two benches.
#[test]
fn i8745_two_things_as_near_are_refused_ambiguous() {
    // The first walker stands at x -100 mm, its tag in hand: the hooks at x 0 mirrored about it.
    let twin = create(id(131), PEGS, ground(), spot(-200_000, 5_000_000));
    let made = laid_out(false, &[(id(130), TAG, w1(), 1)], vec![twin]);
    let mut w = Laid::from(made, Mem::with(Vec::new()));
    let got = w.one(1, 400, w1(), "test:sort", sorter(), none());
    println!("#8745 two as near: {got:?}");
    assert_eq!(got.map_err(|e| e.0), Err("arg-ambiguous".to_owned()));
    w.run.stop();
}

/// Two Souls who leave the place out in one tick, with one patch free on the nearer board: both are given it, the
/// first mounts, the second is refused by name when it comes to put, its paper in its hand, and asked again it is
/// given a patch of the other board. Read back from its log it is the same world, by its hash, and run again from the
/// start each Soul has the same answer and each paper the same patch.
#[test]
fn i8745_two_souls_given_one_place_at_once_never_share_it_and_a_replay_is_the_same() {
    use replica::hash::state_hash;
    let full: Vec<_> = [1, 2, 3, 4, 6]
        .map(|s| (id(130 + s), PAPER, board(), s))
        .to_vec();
    let [one, two] = papers();
    let once = || {
        let mut w = Laid::new(false, &full);
        for got in w.acts(
            1,
            200,
            &[
                (w1(), "test:take", one, none()),
                (w2(), "test:take", two, none()),
            ],
        ) {
            got.expect("taken");
        }
        let got = w.acts(
            201,
            1_000,
            &[
                (w1(), "eden:mount", one, none()),
                (w2(), "eden:mount", two, none()),
            ],
        );
        println!("#8745 two at once: {got:?}");
        let r = w.now();
        let at = [parent(&r, one), parent(&r, two)];
        let there = at.iter().filter(|p| p.0 == Some(board())).count();
        assert_eq!(there, 1, "the one free patch holds one paper: {at:?}");
        let lost = usize::from(got[0].is_ok());
        assert!(got[1 - lost].is_ok(), "one mounts: {got:?}");
        let (name, words) = got[lost].clone().expect_err("the other is refused");
        assert_eq!(name, "slot-occupied");
        assert!(words.contains("next: "), "with a next step: {words}");
        let who = [w1(), w2()][lost];
        assert_eq!(at[lost].0, Some(who), "its paper still in its hand");
        w.one(1_001, 1_800, who, "eden:mount", papers()[lost], none())
            .expect("asked again: mounted");
        let r = w.now();
        assert_eq!(parent(&r, papers()[lost]).0, Some(far_board()));
        let hash = state_hash(r.tree()).expect("a hash");
        let Laid { run, made, .. } = w;
        let store = run.store.clone();
        run.stop();
        // Started again on its log.
        let again = Laid::from(made, store);
        let read = state_hash(again.now().tree()).expect("a hash");
        again.run.stop();
        assert_eq!(hash, read, "the log reads back to the same world");
        // A fresh run's state also holds when it was started, so two are compared by their answers and places.
        (got, papers().map(|p| parent(&r, p)))
    };
    assert_eq!(once(), once(), "the same acts choose the same places");
}

/// A board in a closed locker nobody has opened to the Soul is never given, named or counted: the next board is, and
/// with that one full the words are those of a world with no such board. Named by the caller it is no place at all, and
/// the locker's own shelf is never given either.
#[test]
fn i8745_a_place_in_a_closed_locker_is_never_given_or_told() {
    let full: Vec<_> = (1..=6)
        .map(|s| (id(140 + s), PAPER, far_board(), s))
        .collect();
    let locked = || {
        vec![
            create(id(150), LOCKER, ground(), spot(0, 1_000_000)),
            inside(id(151), BOARD, id(150), 1),
        ]
    };
    // The near board full too, so only the locked one has a place free.
    let near: Vec<_> = (1..=6).map(|s| (id(130 + s), PAPER, board(), s)).collect();
    let all: Vec<_> = near.iter().chain(&full).copied().collect();
    let ask = |full: &[(Id, &str, Id, u64)], more, verb: &str, thing: Id, on: Id, args| {
        let mut w = Laid::from(laid_out(false, full, more), Mem::with(Vec::new()));
        let got = take_then(&mut w, w1(), thing, verb, on, args);
        let at = parent(&w.now(), thing);
        w.run.stop();
        (got, at)
    };
    let paper = papers()[0];
    let (got, at) = ask(&near, locked(), "eden:mount", paper, paper, none());
    got.expect("mounted");
    assert_eq!(at.0, Some(far_board()), "never the locked board");

    let (with, at) = ask(&all, locked(), "eden:mount", paper, paper, none());
    let (without, _) = ask(&all, Vec::new(), "eden:mount", paper, paper, none());
    assert_eq!(
        with, without,
        "the locked board changes nothing that is said"
    );
    assert_eq!(
        with.expect_err("none free").0,
        "thing.none-selected",
        "none is free"
    );
    assert_eq!(at.0, Some(w1()), "still in the hand");

    let named = place("patch", id(151), 5);
    let (got, _) = ask(&[], locked(), "eden:mount", paper, paper, named);
    assert_eq!(
        got,
        Err(("slot-unknown".to_owned(), "patch: slot 5".to_owned()))
    );

    let empty = vec![create(id(150), LOCKER, ground(), spot(0, 1_000_000))];
    let (got, _) = ask(&[], empty, "test:sort_away", tags()[0], sorter(), none());
    assert_eq!(got.expect_err("no shelf is given").0, "thing.none-selected");
}

/// A board in another Soul's hand offers no place until it is set down: the next board is given.
#[test]
fn i8745_a_carried_board_is_passed_over() {
    let held = inside(id(152), BOARD, w2(), 1);
    let near: Vec<_> = (1..=6).map(|s| (id(130 + s), PAPER, board(), s)).collect();
    let mut w = Laid::from(laid_out(false, &near, vec![held]), Mem::with(Vec::new()));
    take_then(&mut w, w1(), papers()[0], "eden:mount", papers()[0], none()).expect("mounted");
    assert_eq!(parent(&w.now(), papers()[0]).0, Some(far_board()));
    w.run.stop();
}

/// #8725: hooks with a body in the place beside them are in use, so nobody takes them away; a tag put on a hook moves
/// nothing from under that body, so it goes on as before, left out or named, and never into the body's place.
#[test]
fn i8745_a_thing_somebody_uses_still_takes_what_is_put_on_it() {
    for args in [none(), place("hook", pegs(), 1)] {
        let mut w = Laid::new(false, &[]);
        w.one(1, 400, w2(), "test:lean", pegs(), none())
            .expect("the second Soul has the place beside the hooks");
        assert_eq!(parent(&w.now(), w2()), (Some(pegs()), Some(3)));
        w.one(401, 600, w1(), "test:take", tags()[0], none())
            .expect("taken in the hand");
        let got = w.one(601, 1_200, w1(), "test:sort", sorter(), args);
        println!("#8745 in use: {got:?}");
        got.expect("sorted");
        assert_eq!(parent(&w.now(), tags()[0]), (Some(pegs()), Some(1)));
        assert_eq!(parent(&w.now(), w2()), (Some(pegs()), Some(3)));
        w.run.stop();
    }
}

/// A place whose kinds do not take the thing is passed over. Before, the world chose it: a thing with solids was refused
/// (`child-not-admitted`) at each ask, and one without, as this tag, was put into it and the act done. The nearer place of one tray takes cups alone; the rail, nearer still, has no
/// other. Left out, by the tag's own act or the tray's, the tag goes into the tray's second place. With nothing that
/// takes it, and with the one place that does taken, the refusal says which of the two it is, and the tag stays in the
/// hand. Each world reads back from its log by its hash.
#[test]
fn i8745_a_place_that_does_not_take_the_thing_is_passed_over() {
    use replica::hash::state_hash;
    let (rail, tray) = (id(160), id(161));
    let near_rail = || create(rail, RAIL, ground(), spot(-2_500_000, 3_500_000));
    let far_tray = || create(tray, TRAY, ground(), spot(-2_500_000, 6_000_000));
    let tag = tags()[0];
    let shown = replica::world_model::show;
    let taken = [(id(162), TAG, tray, 2)];
    let sought = |what: &str, next: &str| {
        (
            "thing.none-selected",
            format!(
                "hook: no test:cup_rail or test:tray with a place {what} {} within 20 m; next: {next}",
                shown(tag)
            ),
        )
    };
    let none_takes = "put it somewhere else, or ask with a thing one of them takes";
    type Case<'a> = (
        &'a str,
        Vec<(Id, Change)>,
        &'a [(Id, &'a str, Id, u64)],
        Result<(), (&'a str, String)>,
    );
    let cases: [Case; 7] = [
        ("sort_out", vec![far_tray()], &[], Ok(())),
        ("sort_out", vec![near_rail(), far_tray()], &[], Ok(())),
        (
            "sort_out",
            vec![near_rail()],
            &[],
            Err(sought("open to you that takes", none_takes)),
        ),
        (
            "sort_out",
            vec![near_rail(), far_tray()],
            &taken,
            Err(sought(
                "free to you that takes",
                "empty a place that takes it, or stand within 20 m of one with a free place",
            )),
        ),
        ("stow", vec![far_tray()], &[], Ok(())),
        (
            "stow",
            vec![near_rail()],
            &[],
            Err((
                "child-not-admitted",
                format!(
                    "hook: no place of {} takes {}; next: {none_takes}",
                    shown(rail),
                    shown(tag)
                ),
            )),
        ),
        (
            "stow",
            vec![far_tray()],
            &taken,
            Err((
                "place.none-free",
                "hook; next: wait until one is free, or ask for another place".to_owned(),
            )),
        ),
    ];
    for (n, (form, mut things, full, then)) in cases.into_iter().enumerate() {
        let on = match (form, &things[0]) {
            ("stow", (_, Change::Create { node, .. })) => *node,
            _ => tag,
        };
        // What is on the tray is made after the tray.
        things.extend(full.iter().map(|(t, k, on, s)| inside(*t, k, *on, *s)));
        let made = laid_out(false, &[], things);
        let mut w = Laid::from(made, Mem::with(Vec::new()));
        let got = take_then(&mut w, w1(), tag, &format!("test:{form}"), on, none());
        let r = w.now();
        let at = parent(&r, tag);
        match then {
            Ok(()) => {
                got.unwrap_or_else(|e| panic!("{n}: {e:?}"));
                assert_eq!(at, (Some(tray), Some(2)), "{n}");
                // The walk went to the thing it was given a place on, never to the nearer rail: it ends within a form's
                // reach of the tray, 2.5 m beyond the rail.
                let t = r.tree();
                let me = t.node(t.handle(w1()).unwrap()).unwrap();
                let stood = me.place().expect("where the Soul stands").position;
                let to = |z: i64| sim::spots::flat(stood, spot(-2_500_000, z));
                println!("#8745 {n}: stood {} from the tray", to(6_000_000));
                assert!(to(6_000_000) <= 2_000_000, "{n}: by the tray: {stood:?}");
                assert!(
                    to(6_000_000) < to(3_500_000),
                    "{n}: past the rail: {stood:?}"
                );
            }
            Err((name, words)) => {
                assert_eq!(got, Err((name.to_owned(), words)), "{n}");
                assert_eq!(at.0, Some(w1()), "{n}: still in the hand");
            }
        }
        let hash = state_hash(r.tree()).expect("a hash");
        let Laid { run, made, .. } = w;
        let store = run.store.clone();
        run.stop();
        let again = Laid::from(made, store);
        let read = state_hash(again.now().tree()).expect("a hash");
        again.run.stop();
        assert_eq!(hash, read, "{n}: the log reads back to the same world");
    }
}

/// #8799: a put whose act's own thing the Soul does not carry, into a place on another thing: the table that sorts a held
/// tag onto a tray, and a tag on the ground slid onto one. The place counts only when that thing is in reach from its
/// stand point, less what a walk may end short. With a tray 8 m off alone, the act is refused before anybody walks, with
/// the distance and the step that works, and so with one 4.5 m off, no spot beside it being near enough; with a second in
/// reach, that one is given though the first is nearer to the Soul. Each log reads back to the same world.
#[test]
fn i8799_a_place_the_put_cannot_reach_from_is_passed_over_before_the_walk() {
    use replica::hash::state_hash;
    let (a, b) = (id(160), id(161));
    let tray = |who, x, z| create(who, TRAY, ground(), spot(x, z));
    let tag = tags()[0];
    // Each: the act, what it is asked of, whether the tag is taken in the hand first, the thing's half size and the trays;
    // then the tray given, or how far off it is.
    type Case = (
        &'static str,
        Id,
        bool,
        i64,
        Vec<(Id, Change)>,
        Result<Id, i64>,
    );
    let cases: [Case; 5] = [
        // The table at (0, 3.2) m, a tray's stand point 0.7 m north of it, so 8 m from the table.
        (
            "sort_tray",
            sorter(),
            true,
            0,
            vec![tray(a, 0, 10_500_000)],
            Err(8_000),
        ),
        // The nearer to the Soul, its stand point 1.56 m from the table, out of the reach; then one 1.08 m off.
        (
            "sort_tray",
            sorter(),
            true,
            0,
            vec![tray(a, -1_200_000, 1_500_000), tray(b, 600_000, 3_400_000)],
            Ok(b),
        ),
        (
            "sort_tray",
            sorter(),
            true,
            0,
            vec![tray(a, 0, 7_000_000)],
            Err(4_500),
        ),
        // The tag on the ground at (-0.4, 2.2) m.
        (
            "slide",
            tag,
            false,
            50,
            vec![tray(a, -400_000, 9_500_000)],
            Err(8_000),
        ),
        (
            "slide",
            tag,
            false,
            50,
            vec![tray(a, -400_000, 9_500_000), tray(b, -400_000, 2_400_000)],
            Ok(b),
        ),
    ];
    for (n, (form, on, held, half, trays, then)) in cases.into_iter().enumerate() {
        let made = laid_out(false, &[], trays);
        let mut w = Laid::from(made, Mem::with(Vec::new()));
        let verb = format!("test:{form}");
        let got = if held {
            take_then(&mut w, w1(), tag, &verb, on, none())
        } else {
            let got = w.one(1, 600, w1(), &verb, on, none());
            println!("#8799 {verb}: {got:?}");
            got
        };
        let r = w.now();
        let at = parent(&r, tag);
        let t = r.tree();
        let stood = t
            .node(t.handle(w1()).unwrap())
            .unwrap()
            .place()
            .expect("where the Soul stands")
            .position;
        match then {
            Ok(to) => {
                got.unwrap_or_else(|e| panic!("{n}: {e:?}"));
                assert_eq!(at, (Some(to), Some(2)), "{n}");
            }
            Err(gap) => {
                let show = replica::world_model::show;
                let reach = 1_500 + half;
                assert_eq!(
                    got,
                    Err((
                        "out-of-reach".to_owned(),
                        format!(
                            "hook: {gap} mm to {} from where a body puts things on {}, reach {reach} mm; \
                             next: bring the two nearer, until that is {reach} mm or less, then ask again",
                            show(on),
                            show(a)
                        )
                    )),
                    "{n}"
                );
                let held_by = if held { w1() } else { ground() };
                assert_eq!(at.0, Some(held_by), "{n}: the tag stays");
                assert_eq!(stood, stands()[0], "{n}: nobody walked");
            }
        }
        let hash = state_hash(t).expect("a hash");
        let Laid { run, made, .. } = w;
        let store = run.store.clone();
        run.stop();
        let again = Laid::from(made, store);
        let read = state_hash(again.now().tree()).expect("a hash");
        again.run.stop();
        assert_eq!(hash, read, "{n}: the log reads back to the same world");
    }
}

/// #8799, a measurement run by hand: what an ask costs the world in a hall of 1,029 trays, two places each, all within 20 m
/// of the Soul and none near enough to the table that sorts onto them, so every place is read in both looks.
/// Against an ask refused before any place is read, in the same world.
#[test]
#[ignore = "a measurement, run by hand with nothing else running"]
#[allow(clippy::disallowed_methods)] // It measures real time, which no rule of the world reads.
fn i8799_what_a_hall_full_of_places_costs_one_ask() {
    let trays: Vec<_> = (0..49)
        .flat_map(|x| (0..21).map(move |z| (x, z)))
        .zip(1_000..)
        .map(|((x, z), n)| {
            let at = spot(-12_000_000 + x * 500_000, 7_000_000 + z * 500_000);
            create(id(n), TRAY, ground(), at)
        })
        .collect();
    let made = laid_out(false, &[(id(130), TAG, w1(), 1)], trays);
    let mut w = Laid::from(made, Mem::with(Vec::new()));
    let mut tick = 1;
    let mut least = |form: &str, name: &str| {
        (0..7)
            .map(|_| {
                let began = std::time::Instant::now();
                let got = w.one(tick, tick + 40, w1(), form, sorter(), none());
                let took = began.elapsed();
                tick += 41;
                assert_eq!(got.expect_err("refused").0, name, "{form}");
                took
            })
            .min()
            .unwrap()
    };
    let (bare, hall) = (
        least("test:sort_unsaid", "arg-missing"),
        least("test:sort_tray", "out-of-reach"),
    );
    println!("#8799 a hall of 1,029 trays: {hall:?}; an ask that reads none: {bare:?}");
    w.run.stop();
}

/// #8799, what the start does not know: a tray whose outline is 2.5 m from the table that sorts onto it. No spot by it
/// reaches the table, but a walk may end 1.3 m from an outline it cannot come nearer to, so the act is begun. The put
/// refuses it with how far the table is from where the Soul stands and what to do, and the tag stays in the hand.
#[test]
fn i8799_a_put_begun_beside_another_thing_and_out_of_reach_says_how_far() {
    let tray = create(id(160), TRAY, ground(), spot(0, 5_900_000));
    let mut w = Laid::from(laid_out(false, &[], vec![tray]), Mem::with(Vec::new()));
    let tag = tags()[0];
    let got = take_then(&mut w, w1(), tag, "test:sort_tray", sorter(), none());
    println!("#8799 begun beside and out of reach: {got:?}");
    let (name, words) = got.expect_err("refused");
    assert_eq!(name, "out-of-reach");
    let shown = replica::world_model::show(sorter());
    let said = format!(" mm to {shown} from where the body stands, reach 1500 mm; next: bring it");
    assert!(words.contains(&said), "{words}");
    let r = w.now();
    assert_eq!(parent(&r, tag).0, Some(w1()), "the tag stays in the hand");
    w.run.stop();
}

/// #8799: a thing in a closed locker nobody owns, with no way to stand near it, is refused with no word of how far it is:
/// from a few places that would tell where it is. Since #8878 it is answered as a thing not in the world, before any
/// walk ([`gone`]). The same thing in the open there is told, with no next step, since bringing it nearer is what was
/// refused.
#[test]
fn i8799_a_take_out_of_reach_never_tells_how_far_a_hidden_thing_is() {
    let tag = id(153);
    let take = |more: Vec<(Id, Change)>| {
        let made = laid_out(false, &[], more);
        // A block 5 m wide and deep round the place, 8 m from the walkers: nowhere within reach of it to stand.
        let mut w = Laid::in_town(made, Mem::with(Vec::new()), || {
            put_reach::walled(-6_000, [2_500, 2_500])
        });
        let got = w.one(1, 1_200, w1(), "test:take", tag, none());
        let at = parent(&w.now(), tag).0;
        w.run.stop();
        println!("#8799 a take with no way near: {got:?}");
        (got.expect_err("out of reach"), at)
    };
    let shut = spot(0, -6_000_000);
    let ((name, words), at) = take(vec![
        create(id(150), LOCKER, ground(), shut),
        inside(tag, TAG, id(150), 1),
    ]);
    assert_eq!((name, words), gone(tag));
    assert_eq!(at, Some(id(150)), "it stays in the locker");
    let ((name, words), _) = take(vec![create(tag, TAG, ground(), shut)]);
    assert_eq!(name, "out-of-reach");
    let shown = replica::world_model::show(tag);
    let said = format!(" mm to {shown} from where the body stands, reach ");
    assert!(words.contains(&said) && !words.contains("next:"), "{words}");
}

/// The answer of `verb` on a tray 3 m north of the nearer board, in a closed locker nobody owns when `shut`, with a loose
/// tag `off` µm east of the tray's stand point, `named` by the caller or left out.
fn put_in_tray(shut: bool, verb: &str, off: i64, named: bool) -> Result<(), (String, String)> {
    let (tray, tag, at) = (id(160), id(153), spot(0, -3_000_000));
    let mut more = vec![create(tag, TAG, ground(), spot(off, -2_300_000))];
    if shut {
        more.push(create(id(150), LOCKER, ground(), at));
        more.push(inside(tray, TRAY, id(150), 1));
    } else {
        more.push(create(tray, TRAY, ground(), at));
    }
    let item = BTreeMap::from([(
        1,
        Value::Array(vec![Value::Array(vec![
            Value::Bytes(b"item".to_vec()),
            tag.to_value(),
        ])]),
    )]);
    let mut w = Laid::from(laid_out(false, &[], more), Mem::with(Vec::new()));
    let got = w.one(1, 800, w1(), verb, tray, if named { item } else { none() });
    w.run.stop();
    println!("#8799 {verb}, shut {shut}, {off} µm off, named {named}: {got:?}");
    got
}

/// #8799: a put that is out of reach never tells where a place in a closed locker is: since #8878 the tray is answered
/// as not in the world, whether the world chose the thing or the caller named it ([`gone`]). The same tray in the open
/// is told.
#[test]
fn i8799_a_put_out_of_reach_never_tells_where_a_hidden_place_is() {
    let far = |shut, named| put_in_tray(shut, "test:tuck", 6_000_000, named).expect_err("refused");
    assert_eq!(far(true, false), gone(id(160)));
    assert_eq!(far(true, true), gone(id(160)));
    let (name, words) = far(false, true);
    assert_eq!(name, "out-of-reach", "{words}");
    assert!(words.contains(" from where it is put, "), "{words}");
}

/// #8799: an act that needs its thing in the hand (a tray's `stow`, the shape of the pantry's `stock`) is refused the
/// same, code and words, however near the thing the caller names lies: not in the hand, and to pick it up. A hidden
/// tray is answered as not in the world, as near and as far (#8878).
#[test]
fn i8799_a_thing_named_that_must_be_in_the_hand_is_refused_the_same_near_and_far() {
    for shut in [true, false] {
        let all = [500_000, 1_400_000, 1_700_000, 3_000_000, 6_000_000]
            .map(|off| put_in_tray(shut, "test:stow", off, true).expect_err("not in the hand"));
        if shut {
            assert_eq!(all[0], gone(id(160)));
        } else {
            let (name, words) = &all[0];
            assert_eq!(name, "not_held", "{words}");
            assert!(words.contains("not in your hand; next: pick_up"), "{words}");
        }
        assert!(all.iter().all(|a| a == &all[0]), "shut {shut}: {all:?}");
    }
}

/// #8809: a place named by the caller that does not take the thing. The tray's first place takes cups alone and its
/// second takes tags. A held tag (light: no solids) named into the first is refused `child-not-admitted` and stays in
/// the hand; named into the second it is put there, as before.
#[test]
fn i8809_a_named_place_that_does_not_take_a_light_thing_is_refused() {
    let tray = id(161);
    let tag = tags()[0];
    for (slot, admitted) in [(1, false), (2, true)] {
        let made = laid_out(
            false,
            &[],
            vec![create(tray, TRAY, ground(), spot(-2_500_000, 6_000_000))],
        );
        let mut w = Laid::from(made, Mem::with(Vec::new()));
        let got = take_then(
            &mut w,
            w1(),
            tag,
            "test:stow",
            tray,
            place("hook", tray, slot),
        );
        let at = parent(&w.now(), tag);
        println!("#8809 place {slot}: {got:?}, the tag in {at:?}");
        w.run.stop();
        match admitted {
            true => {
                got.expect("the place that takes tags");
                assert_eq!(at, (Some(tray), Some(2)));
            }
            false => {
                let (name, words) = got.expect_err("the cups' place does not take a tag");
                assert_eq!(name, "child-not-admitted", "{words}");
                // Refused before the walk: the act's own words, naming the argument and the place.
                assert!(words.starts_with("hook: cups of "), "{words}");
                assert_eq!(at.0, Some(w1()), "still in the hand");
            }
        }
    }
}

/// #8809, not a rack and not a table, with the shipped entries: two Souls each mount a held collage paper in the same
/// tick, the first into a cell of a mosaic board (whose cells take mosaic tiles alone), the second into a patch of the
/// collage board. The first is refused `child-not-admitted` before anybody walks, saying what the cell takes, and its
/// paper stays in its hand; the second, the control, is mounted. The log reads back to the same world.
#[test]
fn i8809_paper_named_into_a_mosaic_cell_is_refused_and_another_souls_mount_that_tick_is_done() {
    use replica::hash::state_hash;
    let mosaic = id(150);
    let made = laid_out(
        false,
        &[],
        vec![create(mosaic, MOSAIC, ground(), spot(1_500_000, 0))],
    );
    let mut w = Laid::from(made, Mem::with(Vec::new()));
    let [one, two] = papers();
    for got in w.acts(
        1,
        200,
        &[
            (w1(), "test:take", one, none()),
            (w2(), "test:take", two, none()),
        ],
    ) {
        got.expect("taken");
    }
    let got = w.acts(
        201,
        1_000,
        &[
            (w1(), "eden:mount", one, place("patch", mosaic, 1)),
            (w2(), "eden:mount", two, place("patch", board(), 5)),
        ],
    );
    println!("#8809 a mosaic cell and a collage patch in one tick: {got:?}");
    let r = w.now();
    let (name, words) = got[0]
        .clone()
        .expect_err("a mosaic cell does not take paper");
    assert_eq!(name, "child-not-admitted", "{words}");
    assert!(
        words.contains("does not take") && words.contains("it takes eden:mosaic_tile; next: "),
        "{words}"
    );
    assert_eq!(parent(&r, one).0, Some(w1()), "the paper still in the hand");
    got[1].clone().expect("the collage patch takes paper");
    assert_eq!(parent(&r, two), (Some(board()), Some(5)));
    let hash = state_hash(r.tree()).expect("a hash");
    let Laid { run, made, .. } = w;
    let store = run.store.clone();
    run.stop();
    let again = Laid::from(made, store);
    let read = state_hash(again.now().tree()).expect("a hash");
    again.run.stop();
    assert_eq!(hash, read, "the log reads back to the same world");
}

/// The answer to an act on `thing` when it is not in the world the Soul sees: gone, never there, or in a closed
/// container that keeps it from the Soul (#8878).
fn gone(thing: Id) -> (String, String) {
    let words = format!(
        "{} is not in the world as you see it (gone since it was seen, out of sight, or never was); next: find one \
         like it, then ask again",
        replica::world_model::show(thing)
    );
    ("thing-missing".to_owned(), words)
}

/// Where a locker stands in [`i8878_a_hidden_thing_is_answered_the_same_near_or_far`]: beside the first walker, 8 m off
/// in the open, or 8 m off in a block with no way near it.
#[derive(Clone, Copy, Debug)]
enum Far {
    Near,
    Way,
    NoWay,
}

/// One act by the first walker on a world with a locker where `far` says, owned by that walker's Soul when `owned`,
/// holding `holds` (the take's tag, or the tray) on its shelf, with a tag loose at the walker's feet: its answer, and
/// how far the walker stood from where it began, µm.
fn at_locker(
    far: Far,
    owned: bool,
    holds: (Id, &str),
    act: impl FnOnce(&mut Laid) -> Result<(), (String, String)>,
) -> (Result<(), (String, String)>, i64) {
    let locker = id(150);
    let at = match far {
        Far::Near => spot(-2_000_000, 2_200_000),
        Far::Way | Far::NoWay => spot(0, -6_000_000),
    };
    let mut more = vec![
        create(locker, LOCKER, ground(), at),
        inside(holds.0, holds.1, locker, 1),
    ];
    if owned {
        more.push((
            locker,
            Change::Link {
                link: id(151),
                ty: Name::new(replica::audience::OWNS).unwrap(),
                ends: [w1(), locker],
                owner: replica::world_model::End::Second,
                audience: Audience::Everyone,
            },
        ));
    }
    let made = laid_out(false, &[], more);
    let mut w = match far {
        Far::NoWay => Laid::in_town(made, Mem::with(Vec::new()), || {
            put_reach::walled(-6_000, [2_500, 2_500])
        }),
        _ => Laid::from(made, Mem::with(Vec::new())),
    };
    let from = stands_on(&w.now(), w1());
    let got = act(&mut w);
    let to = stands_on(&w.now(), w1());
    w.run.stop();
    let moved = (i128::from(to.x - from.x).pow(2) + i128::from(to.z - from.z).pow(2)).isqrt();
    (got, i64::try_from(moved).unwrap())
}

/// Where a body stands in `now`, µm.
fn stands_on(now: &Replica, who: Id) -> Vec3 {
    let t = now.tree();
    t.node(t.handle(who).unwrap())
        .unwrap()
        .place()
        .unwrap()
        .position
}

/// #8878: what a Soul asks of a thing in a closed locker that is not opened to it, beside it or 8 m off, with a way
/// there or with none, held in the hand or not, is answered one way for each thing it asks about: as a thing not in the
/// world (a place on it: as a place of one), before any walk, naming nothing but what it asked for. The issue's case is
/// the held tag put into the hidden tray with no way near (`souls:no-way` and the tray's coordinates on main); a form
/// that needs nothing in the hand and names the hidden tray's place walked to its stand point; one whose thing the world
/// chose was refused far off and begun near. The locker's owner keeps the full answer.
#[test]
fn i8878_a_hidden_thing_is_answered_the_same_near_or_far() {
    let (tray, tag) = (id(160), id(153));
    type Act = fn(&mut Laid) -> Result<(), (String, String)>;
    type Case = (&'static str, Act, (Id, &'static str), (String, String));
    // What is asked, what the locker holds, and the answer: that to a thing, or a place of one, not in the world.
    let slot_unknown = ("slot-unknown".to_owned(), "hook: slot 2".to_owned());
    let acts: [Case; 5] = [
        (
            "take the hidden tag",
            |w| w.one(1, 1_200, w1(), "test:take", id(153), none()),
            (tag, TAG),
            gone(tag),
        ),
        (
            "put a held tag in the hidden tray",
            |w| take_then(w, w1(), tags()[0], "test:stow", id(160), none()),
            (tray, TRAY),
            gone(tray),
        ),
        (
            "tuck a loose tag the world chooses into the hidden tray",
            |w| w.one(1, 1_200, w1(), "test:tuck", id(160), none()),
            (tray, TRAY),
            gone(tray),
        ),
        (
            "tuck a loose tag named into the hidden tray",
            |w| {
                let named = BTreeMap::from([(
                    1,
                    Value::Array(vec![Value::Array(vec![
                        Value::Bytes(b"item".to_vec()),
                        tags()[0].to_value(),
                    ])]),
                )]);
                w.one(1, 1_200, w1(), "test:tuck", id(160), named)
            },
            (tray, TRAY),
            gone(tray),
        ),
        (
            "slide a loose tag onto the hidden tray's place, needing no hand",
            |w| {
                w.one(
                    1,
                    1_200,
                    w1(),
                    "test:slide",
                    tags()[0],
                    place("hook", id(160), 2),
                )
            },
            (tray, TRAY),
            slot_unknown,
        ),
    ];
    for (what, act, holds, answer) in acts {
        let mut owners = Vec::new();
        for far in [Far::Near, Far::Way, Far::NoWay] {
            let (got, moved) = at_locker(far, false, holds, act);
            println!("#8878 {what}, {far:?}: {got:?}, walked {moved} µm");
            assert_eq!(got.as_ref().err(), Some(&answer), "{what}, {far:?}");
            assert!(moved < 50_000, "{what}, {far:?}: walked {moved} µm");
            owners.push((far, at_locker(far, true, holds, act)));
        }
        // The owner: as before, so at least near and far differ, and never as a thing not in the world.
        println!("#8878 {what}, owner: {owners:?}");
        assert!(
            owners
                .iter()
                .all(|(_, (got, _))| got.as_ref().err() != Some(&answer)),
            "{what}: {owners:?}"
        );
        assert_ne!(
            owners[0].1, owners[2].1,
            "{what}: the owner is told near from far: {owners:?}"
        );
    }
}

impl Laid {
    /// [`Laid::one`] for an act with or without a target: a bare act word has none (#7290).
    fn one_at(
        &mut self,
        (tick, to): (i64, i64),
        soul: Id,
        verb: &str,
        on: Option<Id>,
        args: BTreeMap<u64, Value>,
    ) -> Result<(), (String, String)> {
        let end = self.final_frame((tick, to), soul, verb, on, args);
        answer_in(&end)
            .1
            .map(|_| ())
            .map_err(|e| (e, detail_in(&end)))
    }

    /// The final answer's frame of the act [`Laid::one_at`] sends.
    fn final_frame(
        &mut self,
        (tick, to): (i64, i64),
        soul: Id,
        verb: &str,
        on: Option<Id>,
        args: BTreeMap<u64, Value>,
    ) -> Vec<u8> {
        self.sent += 1;
        let (tx, rx) = std::sync::mpsc::channel();
        let bytes = intent_bytes(soul, self.sent, verb, on, args);
        let events = &self.run.world.events;
        events
            .send(answers::Event::ArrivalAt {
                tick,
                bytes,
                reply: tx,
            })
            .unwrap();
        let (done, ran) = std::sync::mpsc::channel();
        events
            .send(answers::Event::RunTo { tick: to, done })
            .unwrap();
        ran.recv().unwrap();
        let mut ends: Vec<_> = rx
            .try_iter()
            .filter(|f| answers::progress_of(f).is_none())
            .collect();
        assert_eq!(ends.len(), 1, "{verb}: one final answer, never left open");
        ends.remove(0)
    }
}

/// #9480: a refusal's next step as a fact never names a thing the world chose for a left-out argument that a closed
/// container keeps from the asker. A locker's (or, in the open, a rail's) `hand_in` takes a tag of its own and needs it
/// in the hand, so the way on is to pick that tag up. Its owner, and anyone where the tag is in the open, is told so by
/// its id; a stranger is told neither the step nor the id, only that it is something it cannot see.
#[test]
fn i9480_a_step_never_names_a_hidden_thing_the_world_chose() {
    let tag = id(153);
    let form = |text: &str| parse(text).unwrap();
    let hand_in = form(
        r#"{ "who": "anyone", "starts": "act", "steps": [], "effects": [],
          "takes": { "item": { "type": "thing", "select": { "of": "things", "kind": "test:tag", "in": "this",
              "anchor": "me", "order": "nearest", "rank": 1 } } },
          "needs": [{ "need": "held_by_actor", "thing": { "arg": "item" } }] }"#,
    );
    let pick_up = form(
        r#"{ "who": "anyone", "starts": "act", "takes": { "thing": { "type": "thing" } },
          "needs": [{ "need": "hand", "free": true }],
          "steps": [{ "step": "walk_to", "point": { "arg": "thing" } }, { "step": "take" }],
          "effects": [{ "change": "reparent", "what": { "arg": "thing" }, "into": "actor_hand", "event": "up" }] }"#,
    );
    let kinds = || {
        let Json::Obj(mut all) = with_these() else {
            unreachable!("the entries")
        };
        for (kind, entry) in &mut all {
            let (name, f) = match kind.as_str() {
                LOCKER | TRAY => ("hand_in", &hand_in),
                WALKER => ("pick_up", &pick_up),
                _ => continue,
            };
            let Json::Obj(fields) = entry else { continue };
            match fields.iter_mut().find(|(k, _)| k == "forms") {
                Some((_, Json::Obj(forms))) => forms.push((name.into(), f.clone())),
                _ => fields.push(("forms".into(), Json::Obj(vec![(name.into(), f.clone())]))),
            }
        }
        Json::Obj(all)
    };
    let ask = |kind: &str, slot: u64, owned: bool| {
        let on = id(150);
        let mut more = vec![
            create(on, kind, ground(), spot(-2_000_000, 2_200_000)),
            inside(tag, TAG, on, slot),
        ];
        if owned {
            let owns = Change::Link {
                link: id(151),
                ty: Name::new(replica::audience::OWNS).unwrap(),
                ends: [w1(), on],
                owner: replica::world_model::End::Second,
                audience: Audience::Everyone,
            };
            more.push((on, owns));
        }
        let made = laid_out(false, &[], more);
        let mut w = Laid::of_kinds(made, Mem::with(Vec::new()), town, kinds());
        let end = w.final_frame((1, 600), w1(), "test:hand_in", Some(on), none());
        w.run.stop();
        let Value::Map(m) = decode(&end).unwrap().value else {
            panic!("a frame")
        };
        let Some(Value::Map(a)) = m.get(&2) else {
            panic!("an answer")
        };
        let got = (answer_in(&end).1, detail_in(&end), a.get(&10).cloned());
        println!("#9480 hand_in of {kind}, owned {owned}: {got:?}");
        assert_eq!(got.0, Err("not_held".to_owned()), "{}", got.1);
        (got.1, got.2)
    };
    let shown = replica::world_model::show(tag);
    let up = Value::Map(BTreeMap::from([
        (1, Value::Text(Name::new("pick_up").unwrap())),
        (2, w1().to_value()),
        (
            3,
            Value::Array(vec![Value::Array(vec![
                Value::Text(Name::new("thing").unwrap()),
                tag.to_value(),
            ])]),
        ),
    ]));
    for (kind, slot, owned) in [(LOCKER, 1, true), (TRAY, 2, false)] {
        let (words, step) = ask(kind, slot, owned);
        assert!(words.contains(&format!("pick_up {shown}")), "{words}");
        assert_eq!(step, Some(up.clone()), "{kind}: {words}");
    }
    let (words, step) = ask(LOCKER, 1, false);
    assert!(
        words.contains("something you cannot see") && !words.contains(&shown),
        "{words}"
    );
    assert_eq!(step, None, "{words}");
}

/// #9990: a tag's `wave` is for whoever holds it, and a walker's `pick_up` takes a thing. Asked with the tag in the open,
/// `wave` names the pick up, as words and as a step, and that is done, and then `wave`; with the tag in another's hand it
/// names whom to ask. `pick_up` with nothing named says what it takes, and the kind of a thing near that it takes: no id,
/// as a refusal that says something is missing names none its asker did not give (#9226). `look_over`, which takes an
/// unmarked tray, names the tray near; with the only tray in a locker that is another's, it names none.
#[test]
fn i9990_a_hold_and_a_thing_left_out_are_said_with_what_can_be_sent() {
    let tag = id(153);
    let form = |text: &str| parse(text).unwrap();
    let wave = form(
        r#"{ "who": "holder", "starts": "act", "needs": [], "effects": [],
          "steps": [{ "step": "wait", "us": 50000 }] }"#,
    );
    let pick_up = form(
        r#"{ "who": "anyone", "starts": "act", "takes": { "thing": { "type": "thing" } },
          "needs": [{ "need": "hand", "free": true }],
          "steps": [{ "step": "walk_to", "point": { "arg": "thing" } }, { "step": "take" }],
          "effects": [{ "change": "reparent", "what": { "arg": "thing" }, "into": "actor_hand", "event": "up" }] }"#,
    );
    let look_over = form(
        r#"{ "who": "anyone", "starts": "act", "takes": { "thing": { "type": "thing" } }, "steps": [], "effects": [],
          "needs": [{ "need": "state", "of": { "arg": "thing" }, "field": "marked", "is": false }] }"#,
    );
    let kinds = || {
        let Json::Obj(mut all) = with_these() else {
            unreachable!("the entries")
        };
        for (kind, entry) in &mut all {
            let (name, f) = match kind.as_str() {
                TAG => ("wave", &wave),
                WALKER => ("pick_up", &pick_up),
                _ => continue,
            };
            let Json::Obj(fields) = entry else { continue };
            // The tag has no act of its own that takes it up here.
            let only = (name.to_owned(), f.clone());
            match fields.iter_mut().find(|(k, _)| k == "forms") {
                Some((_, Json::Obj(forms))) if name == "pick_up" => {
                    forms.push(only);
                    forms.push(("look_over".to_owned(), look_over.clone()));
                }
                Some((_, forms)) => *forms = Json::Obj(vec![only]),
                _ => fields.push(("forms".into(), Json::Obj(vec![only]))),
            }
        }
        Json::Obj(all)
    };
    let world = |more: Vec<(Id, Change)>| {
        Laid::of_kinds(
            laid_out(false, &[], more),
            Mem::with(Vec::new()),
            town,
            kinds(),
        )
    };
    let shown = replica::world_model::show(tag);
    let mut w = world(vec![create(
        tag,
        TAG,
        ground(),
        spot(-1_000_000, 2_200_000),
    )]);
    let (name, words) = w
        .one(1, 40, w1(), "test:wave", tag, none())
        .expect_err("not in its hand");
    println!("#9990 wave on the ground: {name}: {words}");
    assert_eq!(name, "not-permitted");
    assert_eq!(
        words,
        format!("who may: whoever holds it; next: pick_up {shown}")
    );
    let (name, words) = w
        .one(41, 80, w1(), "test:pick_up", w1(), none())
        .expect_err("nothing named");
    println!("#9990 pick_up of nothing: {name}: {words}");
    assert_eq!(name, "arg-missing");
    let example =
        "it needs thing (the id of a thing); next: ask again with, for example, thing=<id of the ";
    assert!(
        words.starts_with(example) && words.ends_with(" near you>"),
        "{words}"
    );
    let named = BTreeMap::from([(
        1,
        Value::Array(vec![Value::Array(vec![
            Value::Bytes(b"thing".to_vec()),
            tag.to_value(),
        ])]),
    )]);
    w.one(81, 600, w1(), "test:pick_up", w1(), named)
        .expect("picked up");
    w.one(601, 700, w1(), "test:wave", tag, none())
        .expect("it holds it now");
    let (name, words) = w
        .one(701, 740, w2(), "test:wave", tag, none())
        .expect_err("another holds it");
    println!("#9990 wave in another's hand: {name}: {words}");
    assert_eq!(name, "not-permitted");
    assert_eq!(
        words,
        "who may: whoever holds it; next: ask whoever has it in hand to put it down, or wait until they do"
    );
    w.run.stop();

    // The only tray in the open, and in a locker that is not the asker's: there it is never the example.
    let (locker, tray) = (id(150), id(160));
    let at = spot(-600_000, 2_200_000);
    let mut w = world(vec![create(tray, TRAY, ground(), at)]);
    let (_, words) = w
        .one(1, 40, w1(), "test:look_over", w1(), none())
        .expect_err("nothing named");
    println!("#9990 look_over by a tray: {words}");
    assert_eq!(words, format!("{example}{TRAY} near you>"));
    w.run.stop();
    let mut w = world(vec![
        create(locker, LOCKER, ground(), at),
        inside(tray, TRAY, locker, 1),
    ]);
    let (_, words) = w
        .one(1, 40, w1(), "test:look_over", w1(), none())
        .expect_err("nothing named");
    println!("#9990 look_over by a locker with a tray: {words}");
    assert!(words.starts_with("it needs thing ("), "{words}");
    assert!(!words.contains(TRAY), "{words}");
    w.run.stop();
}

/// #9990: what is driven from a place of its own is for whoever is in that place: with nobody there the asker is told to
/// sit there, with another there to ask them or wait, and the one there drives.
#[test]
fn i9990_what_is_driven_from_a_place_names_that_place() {
    let Json::Obj(mut all) = with_these() else {
        unreachable!("the entries")
    };
    let (_, hooks) = all.iter_mut().find(|(k, _)| k == PEGS).expect("the hooks");
    let Json::Obj(fields) = hooks else {
        unreachable!("an entry")
    };
    let vehicle = r#"{ "drive": "nook", "steer": "steer", "speed_mm_s": 1000, "ground": "level" }"#;
    fields.push(("vehicle".to_owned(), parse(vehicle).unwrap()));
    let steer = r#"{ "who": "holder", "starts": "act", "needs": [], "effects": [],
      "steps": [{ "step": "wait", "us": 50000 }] }"#;
    match fields.iter_mut().find(|(k, _)| k == "forms") {
        Some((_, Json::Obj(forms))) => {
            forms.push(("steer".to_owned(), parse(steer).unwrap()));
        }
        _ => unreachable!("its forms"),
    }
    let made = laid_out(false, &[], Vec::new());
    let mut w = Laid::of_kinds(made, Mem::with(Vec::new()), town, Json::Obj(all));
    let refused = |w: &mut Laid, from, to| {
        let (name, words) = w
            .one(from, to, w1(), "test:steer", pegs(), none())
            .expect_err("not in its place");
        println!("#9990 steer: {name}: {words}");
        assert_eq!(name, "not-permitted");
        let (who, next) = words.split_once("; next: ").expect(&words);
        assert!(who.contains("whoever sits in its nook"), "{words}");
        next.to_owned()
    };
    assert_eq!(refused(&mut w, 1, 40), "sit in its nook");
    w.one(41, 440, w2(), "test:lean", pegs(), none())
        .expect("the second Soul has the place");
    assert_eq!(
        refused(&mut w, 441, 480),
        "ask whoever sits in its nook, or wait until it is free"
    );
    w.one(481, 600, w2(), "test:steer", pegs(), none())
        .expect("it drives");
    w.run.stop();
}

/// #9990: a part that only an act with something to be given gives. The act is named with what it takes and an example,
/// not said to be impossible.
#[test]
fn i9990_an_act_that_gives_a_part_is_named_with_what_it_takes() {
    let talk = r#"{ "kind": "test:rack",
      "links": { "speaker": { "n": 1, "from": "body", "most": 1, "audience": { "rule": "everyone" } } },
      "state": { "running": { "n": 28, "type": "bool", "default": false, "audience": { "rule": "everyone" } },
        "topic": { "n": 29, "type": "text", "default": null, "audience": { "rule": "everyone" } } },
      "forms": {
        "begin": { "who": "anyone", "starts": "act", "takes": { "topic": { "type": "text" } }, "steps": [],
          "needs": [{ "need": "state", "field": "running", "is": false }],
          "effects": [{ "change": "link", "link": "speaker", "from": "actor", "event": "took_the_floor" },
            { "change": "set", "field": "topic", "to": { "arg": "topic" }, "event": "topic_named" },
            { "change": "set", "field": "running", "to": true, "event": "began" }] },
        "point": { "who": { "link": "speaker" }, "starts": "act", "needs": [], "effects": [],
          "steps": [{ "step": "wait", "us": 50000 }] } } }"#;
    let Json::Obj(mut all) = with_these() else {
        unreachable!("the entries")
    };
    all.retain(|(k, _)| k != RACK);
    all.push((RACK.into(), parse(talk).unwrap()));
    let rack = id(160);
    let more = vec![create(rack, RACK, ground(), spot(0, -3_000_000))];
    let made = laid_out(false, &[], more);
    let mut w = Laid::of_kinds(made, Mem::with(Vec::new()), town, Json::Obj(all));
    let (name, words) = (w.one(1, 40, w1(), "test:point", rack, none())).expect_err("no part yet");
    println!("#9990 nobody speaks: {name}: {words}");
    assert_eq!(name, "not-permitted");
    let way = "; begin makes you that; it needs topic (words of your own); next: begin with, for example, topic=hello";
    assert!(words.ends_with(way), "{words}");
    w.run.stop();
}

/// #9480: `walk to it, then ask again` says where to stand as a fact (field 9), and the world takes it: walked to that
/// node and point, the same act is no longer out of reach, and says what it sought. The words are the same with the
/// fact and without it. Where somebody stands there it is another side of the thing (#10315), which holds as well. It is
/// left out when no way on foot leads near the thing, and for a thing a closed container keeps from the asker, which is
/// answered as not there.
#[test]
fn i9480_walk_to_it_says_where_and_the_act_is_in_reach_from_there() {
    let kinds = || {
        let hand_in = parse(
            r#"{ "who": "anyone", "starts": "act", "steps": [], "effects": [], "needs": [],
              "takes": { "item": { "type": "thing", "select": { "of": "things", "kind": "test:tag", "in": "this",
                  "anchor": "me", "order": "nearest", "rank": 1 } } } }"#,
        )
        .unwrap();
        let Json::Obj(mut all) = with_these() else {
            unreachable!("the entries")
        };
        for (kind, entry) in &mut all {
            let Json::Obj(fields) = entry else { continue };
            if kind.as_str() != TRAY {
                continue;
            }
            match fields.iter_mut().find(|(k, _)| k == "forms") {
                Some((_, Json::Obj(forms))) => forms.push(("hand_in".into(), hand_in.clone())),
                _ => panic!("the tray's forms"),
            }
        }
        Json::Obj(all)
    };
    let tray = id(160);
    let world = |town: fn() -> (Town, Id), more: Vec<(Id, Change)>| {
        Laid::of_kinds(
            laid_out(false, &[], more),
            Mem::with(Vec::new()),
            town,
            kinds(),
        )
    };
    let ask = |w: &mut Laid, tick: i64| {
        let end = w.final_frame((tick, tick + 100), w1(), "test:hand_in", Some(tray), none());
        let Value::Map(m) = decode(&end).unwrap().value else {
            panic!("a frame")
        };
        let Some(Value::Map(a)) = m.get(&2) else {
            panic!("an answer")
        };
        let stand = a
            .get(&9)
            .map(|v| replica::intents::Stand::from_value(v).expect("a place to stand"));
        let got = (
            answer_in(&end).1.expect_err("refused"),
            detail_in(&end),
            stand,
        );
        println!("#9480 hand_in at {tick}: {got:?}");
        got
    };
    let words = "item: test:tag in it is told only within reach; next: walk to it, then ask again";
    let far = spot(0, 8_500_000);
    let mut w = world(town, vec![create(tray, TRAY, ground(), far)]);
    let (name, said, stand) = ask(&mut w, 1);
    assert_eq!((name.as_str(), said.as_str()), ("out-of-reach", words));
    let s = stand.expect("where to stand");
    assert!(s.again && !s.carried && s.on == ground(), "{s:?}");
    let to = |s: replica::intents::Stand| {
        let at = s.at.map(|n| {
            u64::try_from(n).map_or_else(|_| Value::Nint(n.unsigned_abs() - 1), Value::Uint)
        });
        BTreeMap::from([(1, Value::Array(at.to_vec()))])
    };
    // The asker takes the step: the walk is done, and the act asked again is in reach.
    w.one(200, 1_200, w1(), "test:walk", s.on, to(s))
        .expect("the world takes the walk it named");
    let (name, _, stand) = ask(&mut w, 1_300);
    assert_eq!(name, "thing.none-selected", "in reach from there");
    assert_eq!(stand, None);
    w.run.stop();
    // Somebody else goes to stand there: another side of it is named, and the act is in reach from there too.
    let mut w = world(town, vec![create(tray, TRAY, ground(), far)]);
    let (.., stand) = ask(&mut w, 1);
    assert_eq!(stand, Some(s), "the same place for the same ask");
    w.one(200, 1_200, w2(), "test:walk", s.on, to(s))
        .expect("the other walks to the place named");
    let (name, said, taken) = ask(&mut w, 1_300);
    assert_eq!((name.as_str(), said.as_str()), ("out-of-reach", words));
    let side = taken.expect("another side of it, where nobody stands");
    let apart = |k: usize| (side.at[k] - s.at[k]).pow(2);
    assert!(
        apart(0) + apart(2) > 500_000_i64.pow(2),
        "{side:?}, not {s:?}"
    );
    w.one(1_450, 2_400, w1(), "test:walk", side.on, to(side))
        .expect("the world takes the walk it named");
    let (name, ..) = ask(&mut w, 2_500);
    assert_eq!(name, "thing.none-selected", "in reach from that side");
    w.run.stop();
    // A block 5 m wide and deep round it, 8 m off: nowhere in reach of it to stand.
    let walled = || put_reach::walled(-6_000, [2_500, 2_500]);
    let mut w = world(
        walled,
        vec![create(tray, TRAY, ground(), spot(0, -6_000_000))],
    );
    let (name, said, stand) = ask(&mut w, 1);
    assert_eq!((name.as_str(), said.as_str()), ("out-of-reach", words));
    assert_eq!(stand, None, "no way near it");
    w.run.stop();
    // In a locker nobody opens to the asker: not in the world, and no place told.
    let mut w = world(
        town,
        vec![
            create(id(150), LOCKER, ground(), far),
            inside(tray, TRAY, id(150), 1),
        ],
    );
    let (name, said, stand) = ask(&mut w, 1);
    assert_eq!((name, said), gone(tray));
    assert_eq!(stand, None, "a hidden thing's place is not told");
    w.run.stop();
}

/// [`with_these`], with the rack's entry the bread board content ships, and the roll that board makes.
fn with_a_bread_board() -> Json {
    let Json::Obj(mut all) = with_these() else {
        unreachable!("the entries")
    };
    let board = include_str!("../../../../../content/kinds/food/bread_board.json")
        .replace("\"eden:bread_board\"", "\"test:rack\"");
    all.retain(|(k, _)| k != RACK);
    all.push((RACK.into(), parse(&board).unwrap()));
    let roll = include_str!("../../../../../content/kinds/food/bread_roll.json");
    for kind in [fullname("eden:bread_roll"), "eden:bread_roll".to_owned()] {
        all.push((kind, parse(roll).unwrap()));
    }
    Json::Obj(all)
}

/// #9480: a roll made at a bread board lies on it until somebody takes it. The next who prepares one is told what is in
/// the way and the act that takes it off, does that act, and then makes its own. Before, it was told to wait until the
/// place is free, which it never was.
#[test]
fn i9480_a_finished_roll_is_taken_off_the_board_and_the_next_is_made() {
    let board = id(160);
    let more = vec![create(board, RACK, ground(), spot(0, -3_000_000))];
    let made = laid_out(false, &[], more);
    let mut w = Laid::of_kinds(made, Mem::with(Vec::new()), town, with_a_bread_board());
    let first = w.one(1, 500, w1(), "test:prepare", board, none());
    assert_eq!(first, Ok(()), "the first roll is made");
    let rolls = |r: &Replica| r.children(board, None).unwrap_or_default();
    let roll = rolls(&w.now())[0];
    let (name, words) = (w.one(501, 1_000, w2(), "test:prepare", board, none()))
        .expect_err("the roll is in the way");
    println!("#9480 the next: {name}: {words}");
    assert_eq!(name, "slot_taken");
    let it = replica::world_model::show(roll);
    assert_eq!(
        words,
        format!("its out is taken by {it}; next: take on {it}, then ask again")
    );
    let taken = w.one(1_001, 1_400, w2(), "test:take", roll, none());
    assert_eq!(taken, Ok(()), "the act the words name");
    let again = w.one(1_401, 1_900, w2(), "test:prepare", board, none());
    assert_eq!(again, Ok(()), "asked again");
    let now = w.now();
    w.run.stop();
    assert_eq!(parent(&now, roll).0, Some(w2()), "the first is in its hand");
    let left = rolls(&now);
    assert!(
        left.len() == 1 && left[0] != roll,
        "its own is on the board: {left:?}"
    );
}

/// A world with a locker beside the first walker (owned by its Soul when `owned`) holding a tray on its shelf, and
/// `more`.
fn tray_in_locker(owned: bool, more: Vec<(Id, Change)>) -> Laid {
    let (locker, tray) = (id(150), id(160));
    let mut all = vec![
        create(locker, LOCKER, ground(), spot(-2_000_000, 2_200_000)),
        inside(tray, TRAY, locker, 1),
    ];
    if owned {
        all.push((
            locker,
            Change::Link {
                link: id(151),
                ty: Name::new(replica::audience::OWNS).unwrap(),
                ends: [w1(), locker],
                owner: replica::world_model::End::Second,
                audience: Audience::Everyone,
            },
        ));
    }
    all.extend(more);
    Laid::from(laid_out(false, &[], all), Mem::with(Vec::new()))
}

/// #8901, the first path: a bare act word (`stow` alone) never tries, names or counts a thing kept from the Soul in a
/// closed container. The hidden tray beside the Soul is passed over: the things in the open that offer it are tried
/// and named (the world's rack 18 m off, and a tray 6 m off when there is one), and the hidden one, nearer, is not. On
/// main the hidden tray was tried first, answered as not there, and named with its kind, id and distance. The locker's
/// owner is still offered it.
#[test]
fn i8901_a_bare_act_word_never_names_a_hidden_thing() {
    let (hidden, open) = (id(160), id(161));
    let bare = |owned: bool, more: Vec<(Id, Change)>| {
        let mut w = tray_in_locker(owned, more);
        let got = w.one_at((1, 600), w1(), "test:stow", None, none());
        w.run.stop();
        println!("#8901 bare stow, owned {owned}: {got:?}");
        got.expect_err("nothing held: no stow begins")
    };
    let shown = |t: Id| replica::world_model::show(t);
    let (name, words) = bare(false, Vec::new());
    assert_ne!(name, "thing-missing", "{words}");
    assert!(!words.contains(&shown(hidden)), "{words}");
    let far = || vec![create(open, TRAY, ground(), spot(0, -6_000_000))];
    let (name, words) = bare(false, far());
    assert_ne!(name, "thing-missing", "{words}");
    assert!(words.contains(&shown(open)), "{words}");
    assert!(!words.contains(&shown(hidden)), "{words}");
    // The owner sees in: the nearer tray is tried and named first.
    let (_, words) = bare(true, far());
    assert!(words.contains(&shown(hidden)), "{words}");
}

/// #8901, the second path: `hands:set-down` onto a place on a thing kept from the Soul in a closed container (the tray
/// in the locker) is answered as a thing not in the world, beside it or 8 m off, and the tag stays in the hand; so is
/// one onto an id that never was. On main it was judged on the tray (put on it beside it, refused with its distance
/// 8 m off). The locker's owner is never so answered.
#[test]
fn i8901_a_set_down_onto_a_hidden_thing_is_answered_as_not_there() {
    let (tray, tag) = (id(160), tags()[0]);
    let down = |owned: bool, far: bool, anchor: Id| {
        let at = if far {
            spot(0, -6_000_000)
        } else {
            spot(-2_000_000, 2_200_000)
        };
        let mut more = vec![
            create(id(150), LOCKER, ground(), at),
            inside(tray, TRAY, id(150), 1),
        ];
        if owned {
            more.push((
                id(150),
                Change::Link {
                    link: id(151),
                    ty: Name::new(replica::audience::OWNS).unwrap(),
                    ends: [w1(), id(150)],
                    owner: replica::world_model::End::Second,
                    audience: Audience::Everyone,
                },
            ));
        }
        let mut w = Laid::from(laid_out(false, &[], more), Mem::with(Vec::new()));
        w.one(1, 200, w1(), "test:take", tag, none())
            .expect("taken in the hand");
        let on = BTreeMap::from([
            (1, Value::Text(Name::new("place:on").unwrap())),
            (2, anchor.to_value()),
        ]);
        let got = w.one_at((201, 800), w1(), "hands:set-down", Some(tag), on);
        let held = parent(&w.now(), tag).0;
        w.run.stop();
        println!("#8901 set down on {anchor:?}, owned {owned}, far {far}: {got:?}");
        (got, held)
    };
    for far in [false, true] {
        let (got, held) = down(false, far, tray);
        assert_eq!(got.err(), Some(gone(tray)), "far {far}");
        assert_eq!(held, Some(w1()), "far {far}: still in the hand");
        let (got, _) = down(true, far, tray);
        assert_ne!(got.err(), Some(gone(tray)), "far {far}: the owner");
    }
    let never = id(999);
    assert_eq!(down(false, false, never).0.err(), Some(gone(never)));
}

/// The first walker's crew with the second (a carry proposed on the ground, both joined, started) in N2's test world,
/// with the plank in a closed locker owned by both walkers' Souls when `owned`, and kept private to the second walker
/// when `private`: the world, its walkers' clients, the crew, and the world as built.
fn crew_by_a_locker(owned: bool, private: bool) -> (Run, Client, Client, Id, Replica) {
    let locker = id(150);
    let mut changes: Vec<_> = built()
        .into_iter()
        .filter(|(_, c)| !matches!(c, Change::Create { node, .. } if *node == plank()))
        .collect();
    changes.push(create(
        locker,
        LOCKER,
        ground(),
        Vec3::new(at2().x + 1_350_000, 0, at2().z),
    ));
    let mut plank_in = inside(plank(), PLANK, locker, 1);
    if let Change::Create { fields, .. } = &mut plank_in.1
        && private
    {
        fields.insert(replica::who_may::F_OWNER, w2().to_value());
        fields.insert(replica::who_may::F_ACCESS, Value::Uint(2));
    }
    changes.push(plank_in);
    if owned {
        for (who, link) in [(w1(), id(151)), (w2(), id(152))] {
            changes.push((
                locker,
                Change::Link {
                    link,
                    ty: Name::new(replica::audience::OWNS).unwrap(),
                    ends: [who, locker],
                    owner: replica::world_model::End::Second,
                    audience: Audience::Everyone,
                },
            ));
        }
    }
    let made = world_of(zone_place(), changes);
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.bodies = Some(Box::new(|_: &worldd::bodies::Placed| bodies()));
    cfg.engine = Some((
        tree_rules(),
        vec![activity(CARRY, ["test:front", "test:back"])],
    ));
    // One socket each: two tests ask for the same crew at once, and the second's bind found the first's file.
    static CREWS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = CREWS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let (run, mut a, mut b) = serve_world(
        &format!("i8901-crew-{owned}-{private}-{n}"),
        made.frozen(),
        with_these(),
        cfg,
        Mem::with(Vec::new()),
    );
    let proposed = a
        .act(
            "activity:propose",
            Some(ground()),
            p(&[(1, Value::Text(name(&fullname(CARRY))))]),
        )
        .expect("proposed");
    let carry = run.created(&proposed, CARRY);
    let role = |r: &str| p(&[(1, Value::Text(name(r)))]);
    a.act("activity:join", Some(carry), role("test:front"))
        .expect("the front joins");
    b.act("activity:join", Some(carry), role("test:back"))
        .expect("the back joins");
    a.act("activity:start", Some(carry), BTreeMap::new())
        .expect("started");
    (run, a, b, carry, made)
}

/// One act by `c` and its answer: the refusal's name and words.
fn asked(
    c: &mut Client,
    verb: &str,
    on: Id,
    args: BTreeMap<u64, Value>,
) -> Result<(), (String, String)> {
    let got = c.act(verb, Some(on), args);
    let words = c.detail().unwrap_or_default();
    println!(
        "#8901 {verb} on {}: {got:?} {words}",
        replica::world_model::show(on)
    );
    got.map(|_| ()).map_err(|e| (e, words))
}

/// #8901, the second path's engine verbs: a crew's `carry:lift` of a plank kept from its Souls in a closed locker is
/// answered as a thing not in the world, and the plank stays where it is; so is one kept private to another as well,
/// not `object.private`, which would say it is there. On main the lift was judged on the plank
/// (`carry-grip-out-of-reach`, "not on the floor its carriers stand on"), and the private one answered
/// `object.private`. The locker's owners' crew is never so answered.
#[test]
fn i8901_a_lift_of_a_hidden_load_is_answered_as_not_there() {
    let lift = |owned: bool, private: bool| {
        let (run, mut a, _b, carry, made) = crew_by_a_locker(owned, private);
        let got = asked(&mut a, "carry:lift", carry, p(&[(1, plank().to_value())]));
        let on = parent(&run.replay_on(made), plank()).0;
        run.stop();
        (got, on)
    };
    let (got, on) = lift(false, false);
    assert_eq!(got.err(), Some(gone(plank())));
    assert_eq!(on, Some(id(150)), "it stays in the locker");
    let (got, _) = lift(false, true);
    assert_eq!(got.err(), Some(gone(plank())), "private and hidden");
    let (got, _) = lift(true, false);
    assert_ne!(got.err(), Some(gone(plank())), "the owners' crew");
}

/// #8901: what a crew's engine acts name, a thing kept from the Soul in a closed container or an id that never was, is
/// answered alike, in the words a thing not in the world gets: a lift's crew (a hidden plank is no crew either), a
/// proposal's place, a goal's bay and its load. On main the hidden one was judged (`not-a-carry` and
/// `child-not-admitted`, naming its kind; a goal's, `seating-off` in this world) while one that never was answered
/// `activity-missing`, `place-missing` or `goal.load-unknown`: whether a thing is there, told by the answer's name.
#[test]
fn i8901_a_hidden_thing_and_one_that_never_was_are_answered_alike() {
    let (run, mut a, _b, carry, _) = crew_by_a_locker(false, false);
    let (hidden, never) = (plank(), id(999));
    let kind = || p(&[(1, Value::Text(name(&fullname(CARRY))))]);
    let goal = |bay: Id, load: Option<Id>| {
        let mut g = BTreeMap::from([(1, bay.to_value()), (2, Value::Uint(1))]);
        if let Some(l) = load {
            g.insert(3, l.to_value());
        }
        g
    };
    let mut both =
        |verb: &str, on: &dyn Fn(Id) -> Id, args: &dyn Fn(Id) -> BTreeMap<u64, Value>| {
            [hidden, never].map(|t| (t, asked(&mut a, verb, on(t), args(t))))
        };
    let all = [
        both("carry:lift", &|t| t, &|_| p(&[(1, vessel().to_value())])),
        both("activity:propose", &|t| t, &|_| kind()),
        both("carry:goal", &|_| carry, &|t| goal(t, None)),
        both("carry:goal", &|_| carry, &|t| goal(ground(), Some(t))),
    ];
    run.stop();
    for answers in all {
        for (t, got) in answers {
            assert_eq!(
                got.err(),
                Some(gone(t)),
                "{}",
                replica::world_model::show(t)
            );
        }
    }
}

/// #3915: a put is aimed only at what its Soul may see. A body's own `put` (its entry from `content/kinds`) asked of a
/// body in a closed locker, whole or with an argument left out, is answered as one asked of an id that never was: every
/// field of the answer is the same, and the tag stays in the hand. Only the id its words name and how long the machine
/// took ([`replica::intents::ANSWER_TIMES`], another in every answer) are left out of that. Asked of a body in the open,
/// or by the locker's owner, the whole one is done and the other is told what the act needs.
#[test]
fn i3915_a_put_is_aimed_only_at_what_its_soul_may_see() {
    let (locker, kept, never, tag) = (id(150), id(181), id(999), tags()[0]);
    let body = parse(include_str!(
        "../../../../../content/kinds/body/humanoid.json"
    ))
    .unwrap();
    let put = (body.get("forms").and_then(|f| f.get("put"))).expect("a body's put");
    let kinds = || {
        let Json::Obj(mut all) = with_these() else {
            unreachable!("the entries")
        };
        for (kind, entry) in &mut all {
            if let (WALKER, Json::Obj(fields)) = (kind.as_str(), entry)
                && let Some((_, Json::Obj(forms))) = fields.iter_mut().find(|(k, _)| k == "forms")
            {
                forms.push(("put".to_owned(), put.clone()));
            }
        }
        Json::Obj(all)
    };
    let pair = |key: &str, v: Value| Value::Array(vec![Value::Bytes(key.into()), v]);
    let ask = |owned: bool, on: Id, whole: bool| {
        let mut more = vec![
            create(locker, LOCKER, ground(), spot(-2_000_000, 2_200_000)),
            inside(kept, WALKER, locker, 1),
        ];
        if owned {
            more.push((
                locker,
                Change::Link {
                    link: id(151),
                    ty: Name::new(replica::audience::OWNS).unwrap(),
                    ends: [w1(), locker],
                    owner: replica::world_model::End::Second,
                    audience: Audience::Everyone,
                },
            ));
        }
        let made = laid_out(false, &[], more);
        let mut w = Laid::of_kinds(made, Mem::with(Vec::new()), town, kinds());
        w.one(1, 200, w1(), "test:take", tag, none())
            .expect("taken in the hand");
        let mut args = vec![pair("thing", tag.to_value())];
        if whole {
            args.push(pair("at", Value::Bytes(b"here".to_vec())));
        }
        let args = BTreeMap::from([(1, Value::Array(args))]);
        let end = w.final_frame((201, 800), w1(), "test:put", Some(on), args);
        let held = parent(&w.now(), tag).0;
        w.run.stop();
        let got = answer_in(&end).1.map(|_| ());
        let got = got.map_err(|e| (e, detail_in(&end)));
        println!("#3915 put, owned {owned}, on {on:?}, whole {whole}: {got:?}; held by {held:?}");
        (got, held, end)
    };
    // The frame's fields and its answer's as they were sent, the id the words name put as "it", without the times.
    let sent = |frame: &[u8], on: Id| {
        let Value::Map(mut m) = decode(frame).unwrap().value else {
            panic!("a frame")
        };
        m.remove(&replica::intents::ANSWER_TIMES);
        let Some(Value::Map(mut a)) = m.remove(&2) else {
            panic!("an answer")
        };
        let words = detail_in(frame).replace(&replica::world_model::show(on), "it");
        a.insert(8, Value::Bytes(words.into_bytes()));
        [m, a]
    };
    for whole in [false, true] {
        let [a, b] = [kept, never].map(|on| {
            let (got, held, end) = ask(false, on, whole);
            assert_eq!(got.err(), Some(gone(on)), "whole {whole}");
            assert_eq!(held, Some(w1()), "whole {whole}: still in the hand");
            sent(&end, on)
        });
        for (what, a, b) in [("frame", &a[0], &b[0]), ("answer", &a[1], &b[1])] {
            let differ: Vec<_> = (a.keys().chain(b.keys()))
                .filter(|k| a.get(k) != b.get(k))
                .collect();
            assert!(
                differ.is_empty(),
                "whole {whole}: fields {differ:?} of the {what}"
            );
        }
        for (owned, on) in [(false, w2()), (true, kept)] {
            let (got, held, _) = ask(owned, on, whole);
            if whole {
                assert_eq!(got, Ok(()), "owned {owned}");
                assert_eq!(held, Some(ground()), "owned {owned}: put down");
            } else {
                let (name, words) = got.expect_err("an argument is left out");
                assert_eq!(name, "arg-missing", "owned {owned}: {words}");
                assert!(words.starts_with("it needs at ("), "{words}");
                assert_eq!(held, Some(w1()), "owned {owned}: still in the hand");
            }
        }
    }
}

/// #8901, the third path: what the first walker is told, and where the tag ends, when it walks to the second walker's
/// tag from 10 m off, and meanwhile the second walker picks the tag up and, through a sorting table beside it, puts it
/// on the shelf of its own closed locker, which the first walker's Soul does not see into. The answer of the walk, and
/// the tag's parent.
fn shut_away_mid_walk() -> (Result<(), (String, String)>, Option<Id>) {
    let verb = "test:walk";
    let (locker, tag, beside) = (id(150), tags()[1], id(170));
    let more = vec![
        create(locker, LOCKER, ground(), spot(2_900_000, 1_400_000)),
        create(beside, SORTER, ground(), spot(900_000, 1_600_000)),
        (
            locker,
            Change::Link {
                link: id(151),
                ty: Name::new(replica::audience::OWNS).unwrap(),
                ends: [w2(), locker],
                owner: replica::world_model::End::Second,
                audience: Audience::Everyone,
            },
        ),
    ];
    let mut w = Laid::from(laid_out(false, &[], more), Mem::with(Vec::new()));
    w.one_at(
        (1, 400),
        w1(),
        "test:walk",
        Some(ground()),
        point(spot(-10_000_000, 2_200_000)),
    )
    .expect("walked 10 m west");
    let send = |w: &mut Laid, tick: i64, soul: Id, verb: &str, on: Id| {
        w.sent += 1;
        let (tx, rx) = std::sync::mpsc::channel();
        let bytes = intent_bytes(soul, w.sent, verb, Some(on), none());
        w.run
            .world
            .events
            .send(answers::Event::ArrivalAt {
                tick,
                bytes,
                reply: tx,
            })
            .unwrap();
        rx
    };
    let run_to = |w: &mut Laid, tick: i64| {
        let (done, ran) = std::sync::mpsc::channel();
        w.run
            .world
            .events
            .send(answers::Event::RunTo { tick, done })
            .unwrap();
        ran.recv().unwrap();
    };
    let last = |rx: &std::sync::mpsc::Receiver<Vec<u8>>| -> Result<(), (String, String)> {
        let ends: Vec<_> = rx
            .try_iter()
            .filter(|f| answers::progress_of(f).is_none())
            .collect();
        assert_eq!(ends.len(), 1, "one final answer");
        answer_in(&ends[0])
            .1
            .map(|_| ())
            .map_err(|e| (e, detail_in(&ends[0])))
    };
    let first = send(&mut w, 401, w1(), verb, tag);
    let took = send(&mut w, 402, w2(), "test:take", tag);
    run_to(&mut w, 450);
    last(&took).expect("the second walker takes its tag");
    let stowed = send(&mut w, 451, w2(), "test:sort_away", beside);
    // Run on ten ticks at a time, noting the tick by which each act has its final answer.
    let (mut put, mut got) = (None, None);
    let mut tick = 451;
    while tick < 2_000 && (put.is_none() || got.is_none()) {
        tick += 10;
        run_to(&mut w, tick);
        for (rx, at) in [(&stowed, &mut put), (&first, &mut got)] {
            if at.is_none()
                && let Some(f) = rx.try_iter().find(|f| answers::progress_of(f).is_none())
            {
                let a = answer_in(&f).1.map(|_| ()).map_err(|e| (e, detail_in(&f)));
                *at = Some((tick, a));
            }
        }
    }
    let on = parent(&w.now(), tag).0;
    w.run.stop();
    println!(
        "#8901 {verb} while the tag is shut away: {got:?}; the put {put:?}; the tag on {on:?}"
    );
    let ((put_by, put), (got_by, got)) = (put.expect("the put ends"), got.expect("the act ends"));
    put.expect("put on the locker's shelf");
    assert!(
        put_by < got_by,
        "{verb}: shut away by tick {put_by}, before the act ended at {got_by}"
    );
    (got, on)
}

/// #8901, the third path: a container shut on a thing while a Soul walks to it (the second walker puts it in its own
/// closed locker). The walk ends refused by the name a walk to a node out of the Soul's copy gets (#8812), saying
/// nothing of where the thing is. A take cannot be overtaken so: its thing is kept for it while it walks
/// (`thing-reserved` to the second walker).
#[test]
fn i8901_a_thing_shut_away_mid_walk_ends_the_walk_with_a_true_reason() {
    let (got, on) = shut_away_mid_walk();
    assert_eq!(on, Some(id(150)), "the tag is in the locker");
    let (name, words) = got.expect_err("the thing is out of its sight");
    assert_eq!(name, "node-missing", "{words}");
    assert_eq!(
        words,
        replica::world_model::show(tags()[1]),
        "no distance, no place"
    );
}

/// What the first walker is told, and at which tick, when it asks `verb` on `on` from 10 m off and the second walker, two
/// ticks later, does `goes` to `holder` (none: it does nothing), one of `there`. The second walker owns the closed locker
/// `holder` may be shut away in.
fn asked_while_its_holder_goes(
    (verb, on, args): (&str, Id, BTreeMap<u64, Value>),
    (holder, there): (Id, Vec<(Id, Change)>),
    goes: Option<&str>,
) -> (i64, Result<(), (String, String)>) {
    let locker = id(150);
    let mut more = vec![
        create(locker, LOCKER, ground(), spot(2_900_000, 1_400_000)),
        (
            locker,
            Change::Link {
                link: id(151),
                ty: Name::new(replica::audience::OWNS).unwrap(),
                ends: [w2(), locker],
                owner: replica::world_model::End::Second,
                audience: Audience::Everyone,
            },
        ),
    ];
    more.extend(there);
    let mut w = Laid::from(laid_out(false, &[], more), Mem::with(Vec::new()));
    let west = point(spot(-10_000_000, 2_200_000));
    w.one_at((1, 400), w1(), "test:walk", Some(ground()), west)
        .expect("walked 10 m west");
    let send = |w: &Laid, tick: i64, soul: Id, verb: &str, on: Id, args| {
        let (reply, rx) = std::sync::mpsc::channel();
        let sequence = 10 + u64::try_from(tick).unwrap();
        let bytes = intent_bytes(soul, sequence, verb, Some(on), args);
        let event = answers::Event::ArrivalAt { tick, bytes, reply };
        w.run.world.events.send(event).unwrap();
        rx
    };
    let asked = send(&w, 401, w1(), verb, on, args);
    let went = goes.map(|goes| send(&w, 403, w2(), goes, holder, none()));
    let mut told = None;
    for tick in 404..2_000 {
        let (done, ran) = std::sync::mpsc::channel();
        let to = answers::Event::RunTo { tick, done };
        w.run.world.events.send(to).unwrap();
        ran.recv().unwrap();
        let end = asked.try_iter().find(|f| answers::progress_of(f).is_none());
        if let Some(f) = end {
            let a = answer_in(&f).1.map(|_| ()).map_err(|e| (e, detail_in(&f)));
            told = Some((tick, a));
            break;
        }
    }
    if let Some(went) = went {
        let f = went.try_iter().find(|f| answers::progress_of(f).is_none());
        let f = f.expect("the holder's own act ends");
        answer_in(&f)
            .1
            .unwrap_or_else(|e| panic!("{goes:?}: {e}: {}", detail_in(&f)));
    }
    w.run.stop();
    told.expect("the act ends")
}

/// #3915: a thing a Soul named that goes out of its sight while it walks up, in what holds it, is answered as one that is
/// gone since: the same words at the same tick, for the act's own thing and for a place on another. With what holds it
/// left where it is, the act is done.
#[test]
fn i3915_what_goes_out_of_sight_meanwhile_is_answered_as_what_is_gone() {
    let (tray, cart, sign) = (id(160), id(161), id(162));
    let on_ground = |holder, kind| create(holder, kind, ground(), spot(-100_000, 1_400_000));
    let with_sign = vec![on_ground(cart, CART), inside(sign, SIGN, cart, 1)];
    let on_tray = place("hook", tray, 2);
    for (what, (verb, on, args), holds, lost) in [
        (
            "its own thing",
            ("test:look_round", sign, none()),
            (cart, with_sign),
            sign,
        ),
        (
            "a place's thing",
            ("test:slide", tags()[0], on_tray),
            (tray, vec![on_ground(tray, TRAY)]),
            tray,
        ),
    ] {
        let ask = |goes| asked_while_its_holder_goes((verb, on, args.clone()), holds.clone(), goes);
        let shut = ask(Some("test:shut_away"));
        let discarded = ask(Some("test:discard"));
        println!("#3915 {what}: shut away {shut:?}; discarded {discarded:?}");
        assert_eq!(shut.1, Err(gone(lost)), "{what}");
        assert_eq!(shut, discarded, "{what}: one answer at one moment");
        assert_eq!(ask(None).1, Ok(()), "{what}, left there");
    }
}

/// #3915: a thing shown to one Soul alone is taken by that Soul; to another it is not in the world, near as it is.
#[test]
fn i3915_a_thing_shown_to_one_soul_alone_is_not_there_for_another() {
    let tag = id(153);
    for (who, then) in [(w1(), Err(gone(tag))), (w2(), Ok(()))] {
        let (at, mut its) = create(tag, TAG, ground(), spot(400_000, 1_900_000));
        if let Change::Create { audience, .. } = &mut its {
            *audience = Audience::Of(w2());
        }
        let made = laid_out(false, &[], vec![(at, its)]);
        let mut w = Laid::from(made, Mem::with(Vec::new()));
        let got = w.one(1, 400, who, "test:take", tag, none());
        w.run.stop();
        println!(
            "#3915 {} takes it: {got:?}",
            replica::world_model::show(who)
        );
        assert_eq!(got, then);
    }
}

/// #8921: a set-down next to a tray, and the tray shut away in a closed locker by the locker's owner, another Soul, after
/// the set-down was taken and before it commits (both asked at one tick: the set-down is checked off the clock and
/// commits at a later tick). The hiding rule is asked again at the commit: the set-down ends as a thing not in the
/// world, in the words it gets at intake, and the tag stays in the hand. On main it was asked only at intake, and the
/// tag was put down by the hidden tray. A Soul that owns the locker too still sees in: its tag is put down.
#[test]
fn i8921_a_set_down_by_a_thing_shut_away_before_its_commit_ends_as_not_there() {
    let (locker, tray, tag) = (id(150), id(160), tags()[0]);
    let down = |owned: bool| {
        let mut more = vec![
            create(locker, LOCKER, ground(), spot(-2_000_000, 2_200_000)),
            create(tray, TRAY, ground(), spot(-100_000, 1_400_000)),
        ];
        // The second walker owns it, so it sees the shelf free; the first only when `owned`.
        let owners = if owned { vec![w2(), w1()] } else { vec![w2()] };
        for (who, link) in owners.into_iter().zip([id(151), id(152)]) {
            more.push((
                locker,
                Change::Link {
                    link,
                    ty: Name::new(replica::audience::OWNS).unwrap(),
                    ends: [who, locker],
                    owner: replica::world_model::End::Second,
                    audience: Audience::Everyone,
                },
            ));
        }
        let mut w = Laid::from(laid_out(false, &[], more), Mem::with(Vec::new()));
        w.one(1, 200, w1(), "test:take", tag, none())
            .expect("taken in the hand");
        let on = BTreeMap::from([
            (1, Value::Text(Name::new("place:next_to").unwrap())),
            (2, tray.to_value()),
        ]);
        let got = w.acts(
            201,
            800,
            &[
                (w1(), "hands:set-down", tag, on),
                (w2(), "test:shut_away", tray, none()),
            ],
        );
        let now = w.now();
        let (held, shut) = (parent(&now, tag), parent(&now, tray));
        w.run.stop();
        println!("#8921 owned {owned}: {got:?}; the tag on {held:?}, the tray on {shut:?}");
        (got, held, shut)
    };
    let (got, held, shut) = down(false);
    assert_eq!(got[1], Ok(()), "the tray is shut away");
    assert_eq!(shut.0, Some(locker));
    assert_eq!(got[0].clone().err(), Some(gone(tray)));
    assert_eq!(held.0, Some(w1()), "the tag stays in the hand");
    let (got, held, shut) = down(true);
    assert_eq!(got, vec![Ok(()), Ok(())], "an owner");
    assert_ne!(held.0, Some(w1()), "put down");
    assert_eq!(shut.0, Some(locker));
}

/// #8920, path 1: a form's act on a thing that is private to another Soul and kept from the asker in a closed locker is
/// answered as a thing not in the world, in the words an id that never was gets, never `object.private`, which says it
/// is there and somebody's. On main the intake asked whose it is first. A private thing the Soul sees (in the open, or
/// in a locker it owns) is still answered `object.private`.
#[test]
fn i8920_a_private_thing_in_a_closed_container_is_answered_as_not_there() {
    let (locker, tag) = (id(150), id(153));
    let take = |shut: bool, owned: bool, on: Id| {
        let mut theirs = if shut {
            inside(tag, TAG, locker, 1)
        } else {
            create(tag, TAG, ground(), spot(-600_000, 2_200_000))
        };
        if let Change::Create { fields, .. } = &mut theirs.1 {
            fields.insert(replica::who_may::F_OWNER, w2().to_value());
            fields.insert(replica::who_may::F_ACCESS, Value::Uint(2));
        }
        let mut more = vec![
            create(locker, LOCKER, ground(), spot(-2_000_000, 2_200_000)),
            theirs,
        ];
        if owned {
            more.push((
                locker,
                Change::Link {
                    link: id(151),
                    ty: Name::new(replica::audience::OWNS).unwrap(),
                    ends: [w1(), locker],
                    owner: replica::world_model::End::Second,
                    audience: Audience::Everyone,
                },
            ));
        }
        let mut w = Laid::from(laid_out(false, &[], more), Mem::with(Vec::new()));
        let got = w.one(1, 600, w1(), "test:take", on, none());
        let on_now = parent(&w.now(), tag).0;
        w.run.stop();
        println!("#8920 take, shut {shut}, owned {owned}: {got:?}; the tag on {on_now:?}");
        (got.err(), on_now)
    };
    let (got, on) = take(true, false, tag);
    assert_eq!(got, Some(gone(tag)), "hidden and private");
    assert_eq!(on, Some(locker), "it stays in the locker");
    let never = id(999);
    assert_eq!(take(true, false, never).0, Some(gone(never)), "never was");
    for (shut, owned) in [(false, false), (true, true)] {
        let (got, _) = take(shut, owned, tag);
        let (name, _) = got.expect("another's thing");
        assert_eq!(name, "object.private", "shut {shut}, owned {owned}: seen");
    }
}

/// #8920, path 2, a crew's part verbs: what a raise, a lower, an unseat and a put name (the part, or where it goes) is
/// asked the hiding rule, and a thing kept from the Soul in a closed locker is answered exactly as an id that never
/// was, a thing not in the world. On main the part was looked up and judged, so a hidden part and one that never was
/// were told apart by the answer's name wherever the act reads the part before it refuses.
#[test]
fn i8920_a_crews_part_verbs_answer_a_hidden_thing_as_one_that_never_was() {
    let (run, mut a, _b, carry, made) = crew_by_a_locker(false, false);
    let (hidden, never) = (plank(), id(999));
    let part = |t: Id| p(&[(1, t.to_value())]);
    let place = |t: Id| p(&[(1, t.to_value()), (2, Value::Uint(1))]);
    let joins = |t: Id| {
        p(&[
            (1, ground().to_value()),
            (2, Value::Uint(1)),
            (4, Value::Array(vec![t.to_value()])),
        ])
    };
    type Args<'a> = &'a dyn Fn(Id) -> BTreeMap<u64, Value>;
    let asks: [(&str, Args); 5] = [
        ("part:raise", &part),
        ("part:lower", &part),
        ("part:unseat", &part),
        ("part:put", &place),
        ("part:put", &joins),
    ];
    let mut all = Vec::new();
    for (verb, args) in asks {
        for t in [hidden, never] {
            all.push((verb, t, asked(&mut a, verb, carry, args(t))));
        }
    }
    let on = parent(&run.replay_on(made), plank()).0;
    // Letting go is never refused for it: the member leaves its crew.
    let left = asked(&mut a, "activity:leave", carry, BTreeMap::new());
    run.stop();
    for (verb, t, got) in all {
        assert_eq!(
            got.err(),
            Some(gone(t)),
            "{verb} {}",
            replica::world_model::show(t)
        );
    }
    assert_eq!(on, Some(id(150)), "the plank stays in the locker");
    assert_eq!(left, Ok(()), "a leave is always taken");
}

/// #8920, path 2, joining: an activity and an offer whose node is in a closed locker (proposed there by the locker's
/// owner) are kept from a Soul that does not see in. Its join, its start and its accept are answered as for an id that
/// never was, a thing not in the world; on main the join was judged (taken, or refused with how far its opener
/// stands). A decline is never refused for it, and the owner joins as before.
#[test]
fn i8920_a_join_a_start_and_an_accept_of_a_hidden_activity_are_answered_as_not_there() {
    let locker = id(150);
    let mut changes = built();
    changes.push(create(
        locker,
        LOCKER,
        ground(),
        Vec3::new(at2().x, 0, at2().z + 1_500_000),
    ));
    changes.push((
        locker,
        Change::Link {
            link: id(151),
            ty: Name::new(replica::audience::OWNS).unwrap(),
            ends: [w2(), locker],
            owner: replica::world_model::End::Second,
            audience: Audience::Everyone,
        },
    ));
    let made = world_of(zone_place(), changes);
    // The locker takes an activity's node, as a place does.
    let mut rules = tree_rules();
    let kind = rules.kinds.get_mut(&fullname(LOCKER)).expect("the locker");
    kind.children.extend([PAIR.to_owned(), CARRY.to_owned()]);
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.bodies = Some(Box::new(|_: &worldd::bodies::Placed| bodies()));
    cfg.engine = Some((
        rules,
        vec![
            activity(PAIR, ["test:first", "test:second"]),
            activity(CARRY, ["test:front", "test:back"]),
        ],
    ));
    let (run, mut a, mut b) = serve_world(
        "i8920-hidden-activity",
        made.frozen(),
        with_these(),
        cfg,
        Mem::with(Vec::new()),
    );
    let of = |k: &str| (1, Value::Text(name(&fullname(k))));
    let role = |r: &str| p(&[(1, Value::Text(name(r)))]);
    let proposed = b
        .act("activity:propose", Some(locker), p(&[of(CARRY)]))
        .expect("the owner proposes at its locker");
    let carry = run.created(&proposed, CARRY);
    assert_eq!(parent(&run.replay_on(made.frozen()), carry).0, Some(locker));
    let never = id(999);
    let mut got = Vec::new();
    for t in [carry, never] {
        got.push((t, asked(&mut a, "activity:join", t, role("test:front"))));
        got.push((t, asked(&mut a, "activity:start", t, BTreeMap::new())));
    }
    let offered = b
        .act(
            "activity:offer",
            Some(locker),
            p(&[
                of(PAIR),
                (2, Value::Text(name("test:first"))),
                (3, Value::Array(vec![w1().to_value()])),
            ]),
        )
        .expect("the owner offers at its locker");
    let offer = run.created(&offered, PAIR);
    for t in [offer, never] {
        got.push((t, asked(&mut a, "activity:accept", t, BTreeMap::new())));
    }
    let declined = asked(&mut a, "activity:decline", offer, BTreeMap::new());
    let own = asked(&mut b, "activity:join", carry, role("test:back"));
    run.stop();
    for (t, answer) in got {
        assert_eq!(
            answer.err(),
            Some(gone(t)),
            "{}",
            replica::world_model::show(t)
        );
    }
    assert_eq!(own, Ok(()), "the owner joins its own");
    assert_ne!(
        declined.err(),
        Some(gone(offer)),
        "a decline is never asked"
    );
}

/// #8920 A: a set-down next to a tray 8 m off, and the tray shut away in a closed locker by the locker's owner at the
/// same tick, before the set-down's check is made. Whatever the check answered (here that the place is out of reach,
/// with how far it is, measured on a copy of the world in which the tray is already in the locker), the hiding rule is
/// asked at the commit of what the words named at the intake: the set-down ends as a thing not in the world and the
/// tag stays in the hand. On main a refused check was answered as it stood, with the distance to a thing out of
/// sight. A Soul that owns the locker too is told as before.
#[test]
fn i8920_a_refused_set_down_by_a_thing_shut_away_says_nothing_of_it() {
    let (locker, tray, tag) = (id(150), id(160), tags()[0]);
    let down = |owned: bool| {
        let mut more = vec![
            // Both 8 m from the first walker, so the tray is out of its hand's reach before and after it is shut away;
            // the second walks up to them first, to shut it away from within its own reach.
            create(locker, LOCKER, ground(), spot(2_500_000, -5_500_000)),
            create(tray, TRAY, ground(), spot(0, -6_000_000)),
        ];
        let owners = if owned { vec![w2(), w1()] } else { vec![w2()] };
        for (who, link) in owners.into_iter().zip([id(151), id(152)]) {
            more.push((
                locker,
                Change::Link {
                    link,
                    ty: Name::new(replica::audience::OWNS).unwrap(),
                    ends: [who, locker],
                    owner: replica::world_model::End::Second,
                    audience: Audience::Everyone,
                },
            ));
        }
        let mut w = Laid::from(laid_out(false, &[], more), Mem::with(Vec::new()));
        let by_the_tray = point(spot(900_000, -4_800_000));
        w.one_at((1, 600), w2(), "test:walk", Some(ground()), by_the_tray)
            .expect("the second walker walks up to the tray");
        w.one(601, 800, w1(), "test:take", tag, none())
            .expect("taken in the hand");
        let on = BTreeMap::from([
            (1, Value::Text(Name::new("place:next_to").unwrap())),
            (2, tray.to_value()),
        ]);
        let got = w.acts(
            801,
            1_400,
            &[
                (w1(), "hands:set-down", tag, on),
                (w2(), "test:shut_away", tray, none()),
            ],
        );
        let now = w.now();
        let (held, shut) = (parent(&now, tag), parent(&now, tray));
        w.run.stop();
        println!("#8920 A owned {owned}: {got:?}; the tag on {held:?}, the tray on {shut:?}");
        (got, held, shut)
    };
    let (got, held, shut) = down(false);
    assert_eq!(got[1], Ok(()), "the tray is shut away");
    assert_eq!(shut.0, Some(locker));
    assert_eq!(got[0].clone().err(), Some(gone(tray)));
    assert_eq!(held.0, Some(w1()), "the tag stays in the hand");
    let (got, _, shut) = down(true);
    assert_eq!(shut.0, Some(locker));
    assert_ne!(got[0].clone().err(), Some(gone(tray)), "an owner sees in");
}

/// #8920 C: a set-down next to a tray that is taken out of the world (not shut away) after the set-down was taken and
/// before it commits ends `thing-missing`, in the very words a tray shut away in a closed locker gets
/// ([`i8921_a_set_down_by_a_thing_shut_away_before_its_commit_ends_as_not_there`]): gone and hidden are told alike.
/// On main its check, made on a copy without the tray, was answered as it stood (`node-missing`, the id alone), so the
/// answer's name told a removed anchor from a hidden one.
#[test]
fn i8920_a_set_down_by_a_thing_removed_before_its_commit_ends_as_a_hidden_one_does() {
    let (tray, tag) = (id(160), tags()[0]);
    let more = vec![create(tray, TRAY, ground(), spot(-100_000, 1_400_000))];
    let mut w = Laid::from(laid_out(false, &[], more), Mem::with(Vec::new()));
    w.one(1, 200, w1(), "test:take", tag, none())
        .expect("taken in the hand");
    let on = BTreeMap::from([
        (1, Value::Text(Name::new("place:next_to").unwrap())),
        (2, tray.to_value()),
    ]);
    let got = w.acts(
        201,
        800,
        &[
            (w1(), "hands:set-down", tag, on),
            (w2(), "test:discard", tray, none()),
        ],
    );
    let now = w.now();
    let (held, there) = (parent(&now, tag), now.tree().handle(tray).is_some());
    w.run.stop();
    println!("#8920 C: {got:?}; the tag on {held:?}, the tray there {there}");
    assert_eq!(got[1], Ok(()), "the tray is removed");
    assert!(!there);
    assert_eq!(got[0].clone().err(), Some(gone(tray)));
    assert_eq!(held.0, Some(w1()), "the tag stays in the hand");
}

/// The third walker of [`lift_with_the_load_shut_away_at`], who owns the locker.
fn w3() -> Id {
    id(180)
}

/// #8920 B: a crew of two asks to lift its plank at tick 21, and a third Soul, who alone owns a closed locker, shuts
/// the plank away in it `after` ticks later. The world runs a tick at a time. Gives the tick and answer of the lift, of
/// the shutting away, what the plank is on at the end, and whether both carriers then left their crew.
#[allow(clippy::type_complexity)]
fn lift_with_the_load_shut_away_at(
    after: i64,
) -> (
    Option<(i64, Result<(), (String, String)>)>,
    Option<(i64, Result<(), (String, String)>)>,
    Option<Id>,
    Id,
    bool,
) {
    let (lifted, shut, on, carry, free, _) = lift_shut_away_and_fill((after, false), Fill::Nothing);
    (lifted, shut, on, carry, free)
}

/// The tick the act that fills the first walker's hand ended at, and its answer ([`lift_shut_away_and_fill`]).
type Took = Option<(i64, Result<(), (String, String)>)>;

/// What puts a thing in the first walker's hand in [`lift_shut_away_and_fill`]: its plank takes both, so the lift is
/// then refused `hands-full` (#8800).
#[derive(Clone, Copy, Debug)]
enum Fill {
    Nothing,
    /// It asks to take the vessel at this tick, from 13 (after the crew's start).
    Take(i64),
    /// It accepts a tag that a fourth walker beside it passes, right after the lift is asked, in the same tick: written
    /// after the lift's check, and a tick before the lift is.
    Pass,
    /// Nothing; and in place of the lift the second walker proposes at a tray on the ground, which is what is shut away.
    /// (A plank is solid: its move is written after its tick's other entries. A tray's is written with them.)
    Propose,
    /// Nothing; and in place of the shutting away the world's creator marks the plank as the third walker's alone.
    Mark,
}

/// [`lift_with_the_load_shut_away_at`], with the first walker, a carrier of the crew, filling a hand as `fill` says.
/// The shutting away is asked `after` ticks after the lift; `first`, it is asked before the lift where both come in one
/// tick, and `after` may be negative (to tick 13).
#[allow(clippy::type_complexity)]
fn lift_shut_away_and_fill(
    (after, first): (i64, bool),
    fill: Fill,
) -> (
    Option<(i64, Result<(), (String, String)>)>,
    Option<(i64, Result<(), (String, String)>)>,
    Option<Id>,
    Id,
    bool,
    Took,
) {
    let (locker, giver, gift) = (id(150), id(181), id(191));
    let beside = Vec3::new(at1().x + 700_000, 0, at1().z + 400_000);
    // 1.8 m south of the plank's middle: within the reach its shutting away is judged by, clear of its carriers.
    let third = Vec3::new(at2().x + 1_350_000, 0, at2().z - 1_800_000);
    let by = Vec3::new(at2().x + 700_000, 0, at2().z - 1_300_000);
    let aimed = if matches!(fill, Fill::Propose) {
        id(192)
    } else {
        plank()
    };
    let mut changes = built();
    changes.extend([
        create(w3(), WALKER, ground(), third),
        create(giver, WALKER, ground(), beside),
        inside(gift, TAG, giver, 1),
        create(id(192), TRAY, ground(), by),
        create(
            locker,
            LOCKER,
            ground(),
            Vec3::new(at2().x - 1_300_000, 0, at2().z - 3_000_000),
        ),
        (
            locker,
            Change::Link {
                link: id(151),
                ty: Name::new(replica::audience::OWNS).unwrap(),
                ends: [w3(), locker],
                owner: replica::world_model::End::Second,
                audience: Audience::Everyone,
            },
        ),
    ]);
    let made = world_of(zone_place(), changes);
    // The plank with the tray's own `shut_away`: into the nearest free shelf of a locker, at once.
    let Json::Obj(mut kinds) = with_these() else {
        unreachable!("the entries")
    };
    let shut_away = made_up()
        .into_iter()
        .find(|(k, _)| *k == TRAY)
        .and_then(|(_, e)| e.get("forms").and_then(|f| f.get("shut_away")).cloned())
        .expect("the tray's shut_away");
    for (kind, entry) in &mut kinds {
        if kind.as_str() == PLANK
            && let Json::Obj(fields) = entry
        {
            fields.push((
                "forms".into(),
                Json::Obj(vec![("shut_away".into(), shut_away.clone())]),
            ));
        }
    }
    let mut rules = tree_rules();
    rules.souls.extend([w3(), giver]);
    // The tray takes an activity's node, as a place does.
    let kind = rules.kinds.get_mut(&fullname(TRAY)).expect("the tray");
    kind.children.insert(PAIR.to_owned());
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.lockstep = true;
    cfg.edits = matches!(fill, Fill::Mark).then(|| replica::edit::World {
        creator: id(99),
        kinds: rules.kinds.clone(),
    });
    cfg.bodies = Some(Box::new(move |_: &worldd::bodies::Placed| {
        let (town, ground) = town();
        let on = |who: Id, p: Vec3| {
            let frame = Frame {
                node: ground,
                slot: None,
            };
            town.surfaces[&ground].place(who, frame, p, Quat::IDENTITY)
        };
        let placed = [
            on(w1(), at1())?,
            on(w2(), at2())?,
            on(w3(), third)?,
            on(giver, beside)?,
        ];
        let mut b = Bodies::new(town, 50_000)?;
        for p in placed {
            b.add_body(humanoid(), p)?;
        }
        Ok(b)
    }));
    cfg.engine = Some((
        rules,
        vec![
            activity(CARRY, ["test:front", "test:back"]),
            activity(PAIR, ["test:first", "test:second"]),
        ],
    ));
    let store = Mem::with(Vec::new());
    let world = answers::start(
        made.frozen(),
        Rules {
            kinds: Json::Obj(kinds).into(),
            moves: Json::Obj(Vec::new()),
        },
        store.clone(),
        cfg,
    )
    .expect("the world starts");
    let run = Run {
        world,
        store,
        path: std::path::PathBuf::new(),
    };
    let mut w = Laid { run, made, sent: 0 };
    let send =
        |w: &mut Laid, tick: i64, soul: Id, verb: &str, on: Id, args: BTreeMap<u64, Value>| {
            w.sent += 1;
            let (tx, rx) = std::sync::mpsc::channel();
            let bytes = intent_bytes(soul, w.sent, verb, Some(on), args);
            w.run
                .world
                .events
                .send(answers::Event::ArrivalAt {
                    tick,
                    bytes,
                    reply: tx,
                })
                .unwrap();
            rx
        };
    let run_to = |w: &mut Laid, tick: i64| {
        let (done, ran) = std::sync::mpsc::channel();
        w.run
            .world
            .events
            .send(answers::Event::RunTo { tick, done })
            .unwrap();
        ran.recv().unwrap();
    };
    let ended = |rx: &std::sync::mpsc::Receiver<Vec<u8>>| {
        rx.try_iter()
            .find(|f| answers::progress_of(f).is_none())
            .map(|f| (answer_in(&f).1, detail_in(&f)))
    };
    let kind = p(&[(1, Value::Text(name(&fullname(CARRY))))]);
    let role = |r: &str| p(&[(1, Value::Text(name(r)))]);
    let proposed = send(&mut w, 1, w1(), "activity:propose", ground(), kind);
    run_to(&mut w, 5);
    let entries = ended(&proposed).expect("answered").0.expect("proposed");
    let carry = w.run.created(&entries, CARRY);
    let joins = [
        send(&mut w, 6, w1(), "activity:join", carry, role("test:front")),
        send(&mut w, 6, w2(), "activity:join", carry, role("test:back")),
    ];
    run_to(&mut w, 12);
    for j in &joins {
        ended(j).expect("answered").0.expect("joined");
    }
    let started = send(&mut w, 13, w1(), "activity:start", carry, BTreeMap::new());
    let shut_away = |w: &mut Laid| match fill {
        Fill::Mark => {
            use replica::who_may::{F_ACCESS, F_OWNER};
            let marks = [(F_OWNER, w3().to_value()), (F_ACCESS, Value::Uint(2))];
            let marks = marks.map(|(field, to)| replica::edit::Op::Set {
                node: replica::edit::Ref::Node(aimed),
                field,
                to,
            });
            let asked = replica::edit::wire::parameters(&marks);
            creator_asks(w, (id(99), 1), asked, 21 + after)
        }
        _ => send(w, 21 + after, w3(), "test:shut_away", aimed, none()),
    };
    let mut shut = first.then(|| shut_away(&mut w));
    let mut filling = match fill {
        Fill::Take(t) => Some(send(&mut w, t, w1(), "test:take", vessel(), none())),
        _ => None,
    };
    let offer = p(&[
        (1, Value::Text(name(&fullname(PAIR)))),
        (2, Value::Text(name("test:first"))),
        (3, Value::Array(vec![w1().to_value()])),
        (4, gift.to_value()),
    ]);
    let offer = matches!(fill, Fill::Pass)
        .then(|| send(&mut w, 13, giver, "activity:offer", ground(), offer));
    let (mut took, mut shut_at) = (None, None);
    for tick in 13..=20 {
        run_to(&mut w, tick);
        for (rx, at) in [(&filling, &mut took), (&shut, &mut shut_at)] {
            if at.is_none()
                && let Some((a, words)) = rx.as_ref().and_then(&ended)
            {
                *at = Some((tick, a.map(|_| ()).map_err(|e| (e, words))));
            }
        }
    }
    ended(&started).expect("answered").0.expect("started");
    let load = p(&[(1, plank().to_value())]);
    let lift = if matches!(fill, Fill::Propose) {
        let kind = p(&[(1, Value::Text(name(&fullname(PAIR))))]);
        send(&mut w, 21, w2(), "activity:propose", aimed, kind)
    } else {
        send(&mut w, 21, w1(), "carry:lift", carry, load)
    };
    if let Some(offer) = offer {
        let made = ended(&offer).expect("answered").0.expect("offered");
        let offer = offered(&w.run, &made);
        filling = Some(send(&mut w, 21, w1(), "activity:accept", offer, none()));
    }
    if shut.is_none() {
        shut = Some(shut_away(&mut w));
    }
    let mut lifted = None;
    for tick in 21..=140 {
        run_to(&mut w, tick);
        for (rx, at) in [
            (Some(&lift), &mut lifted),
            (shut.as_ref(), &mut shut_at),
            (filling.as_ref(), &mut took),
        ] {
            if at.is_none()
                && let Some((a, words)) = rx.and_then(&ended)
            {
                *at = Some((tick, a.map(|_| ()).map_err(|e| (e, words))));
            }
        }
    }
    let on = parent(&w.now(), aimed).0;
    let leaves = [
        send(&mut w, 141, w1(), "activity:leave", carry, BTreeMap::new()),
        send(&mut w, 141, w2(), "activity:leave", carry, BTreeMap::new()),
    ];
    run_to(&mut w, 400);
    let left: Vec<_> = leaves.iter().map(ended).collect();
    println!(
        "#8920 B shut away {after} ticks after the lift was asked: lift {lifted:?}; shut {shut_at:?}; the plank on \
         {on:?}; leaves {left:?}; {fill:?}: {took:?}"
    );
    let free = left.iter().all(|l| matches!(l, Some((Ok(_), _))));
    w.run.stop();
    (lifted, shut_at, on, carry, free, took)
}

/// #8920 B: a load shut away in a closed container after its crew's lift was taken and before it is written is never
/// lifted, at whichever tick of that window it happens: while the lift waits for its way (the act is run again, #8921)
/// and while its part waits for the walkers' maps (the prepared lift, asked here just before its commit). The lift
/// ends as a thing not in the world, in the intake's words; the plank stays in the locker; the prepared carry is
/// cancelled, so both carriers leave their crew at once. On main a plank shut away while the lift's part was prepared
/// was still lifted, out of the locker. Shut away only after the lift was written, the lift stands.
///
/// Both make the walkers a new map, one after the other as they were asked (#10418): so the shutting away that comes first
/// is asked first, before the lift or in its tick.
#[test]
fn i8920_a_load_shut_away_before_its_prepared_lift_is_written_is_not_lifted() {
    let locker = id(150);
    // With no one shutting it away in time (300 ticks later), the lift is written: how many ticks that takes.
    let (lifted, _, _, _, _) = lift_with_the_load_shut_away_at(300);
    let (written, answer) = lifted.expect("the lift is answered");
    answer.expect("lifted");
    println!("#8920 B the lift alone is written at tick {written}");
    assert!(written > 21, "written a tick or more after it was asked");
    let mut in_window = 0;
    for after in -2..=(written - 21) {
        let (lifted, shut, on, carry, free, _) =
            lift_shut_away_and_fill((after, true), Fill::Nothing);
        let (lift_at, lift) = lifted.expect("the lift is answered");
        let (shut_at, shut) = shut.expect("the shutting away is answered");
        if shut.is_ok() && shut_at <= lift_at {
            // Not one told at its asking, when the plank was in the locker already.
            in_window += usize::from(lift_at > 21);
            assert_eq!(
                lift.err(),
                Some(gone(plank())),
                "shut away at tick {shut_at}, the lift answered at {lift_at}"
            );
            assert_eq!(on, Some(locker), "after {after}: the plank stays shut away");
            assert!(free, "after {after}: the crew holds nothing and leaves");
        } else {
            // The lift was written first: it stands.
            assert_eq!(lift, Ok(()), "after {after}: shut {shut:?} at {shut_at}");
            let _ = carry;
        }
    }
    assert!(
        in_window >= 1,
        "the plank was shut away between the lift's intake and its commit in {in_window} runs"
    );
}

/// A load made another Soul's alone after its crew's lift was taken and before it is written is not lifted, at whichever
/// tick of that window: refused by whose it is, as at the intake; the plank stays where it lay and both carriers leave.
#[test]
fn a_load_made_private_before_its_prepared_lift_is_written_is_not_lifted() {
    let alone = lift_shut_away_and_fill((300, false), Fill::Mark).0;
    let (written, answer) = alone.expect("the lift is answered");
    answer.expect("lifted");
    let mut in_window = 0;
    for after in -6..=(written - 21) {
        let (lifted, marked, on, _, free, _) =
            lift_shut_away_and_fill((after, after < 0), Fill::Mark);
        let (lift_at, lift) = lifted.expect("the lift is answered");
        let (marked_at, marked) = marked.expect("the marks are answered");
        println!("marked {after}: {marked:?} at {marked_at}, the lift {lift:?} at {lift_at}");
        if marked.is_ok() && marked_at < lift_at {
            in_window += i32::from(marked_at > 21);
            let (name, words) = lift.expect_err("somebody else's by then");
            assert_eq!(name, "object.private", "{words}");
            let whose = format!(
                "who may: {}: it is Soul {}'s and private; next: its owner joins this crew, in the place of one of you if \
                 its grips are taken",
                replica::world_model::show(plank()),
                replica::world_model::show(w3())
            );
            assert_eq!(words, whose);
            assert_eq!(on, Some(ground()), "after {after}: the plank lies there");
            assert!(free, "after {after}: the crew holds nothing and leaves");
        } else if marked_at > lift_at {
            assert_eq!(lift, Ok(()), "after {after}: written first");
        }
    }
    assert!(
        in_window >= 1,
        "marked between the lift's intake and its commit in {in_window} runs"
    );
}

/// #8969: the verbs that let go of an activity, an offer or a carrier, asked by a Soul that has no part in it (no
/// member, not asked, not aboard). An activity and an offer in a closed locker, made there by its owner, are kept from
/// such a Soul: its leave, its crew set-down and turn, its steering and its decline are answered exactly as for an id
/// that never was, a thing not in the world. On main each reached the engine, which said `not-a-member`,
/// `not-a-carrier ... moves on no course` or `not-asked` of the hidden one and `activity-missing`, the bare id or
/// `offer-missing` of the other. One with a part in it lets go as before: the owner, a member, leaves its crew, and
/// the body the offer asks declines it. An activity in the open still answers a stranger by the engine's own rules.
#[test]
fn i8969_letting_go_by_one_with_no_part_answers_a_hidden_thing_as_one_that_never_was() {
    leaving_a_closed_activity(false);
}

#[test]
fn i9373_a_private_closed_activity_still_hides_from_nonmembers() {
    leaving_a_closed_activity(true);
}

fn leaving_a_closed_activity(private: bool) {
    let (locker, third) = (id(150), id(180));
    let far = Vec3::new(at2().x, 0, at2().z - 4_000_000);
    let mut changes = built();
    let mut box_at = create(
        locker,
        LOCKER,
        ground(),
        Vec3::new(at2().x, 0, at2().z + 1_500_000),
    );
    if private {
        let Change::Create { fields, .. } = &mut box_at.1 else {
            panic!()
        };
        fields.insert(replica::who_may::F_OWNER, w2().to_value());
        fields.insert(replica::who_may::F_ACCESS, Value::Uint(2));
    }
    changes.extend([
        create(third, WALKER, ground(), far),
        box_at,
        (
            locker,
            Change::Link {
                link: id(151),
                ty: Name::new(replica::audience::OWNS).unwrap(),
                ends: [w2(), locker],
                owner: replica::world_model::End::Second,
                audience: Audience::Everyone,
            },
        ),
    ]);
    let made = world_of(zone_place(), changes);
    let mut rules = tree_rules();
    rules.souls.insert(third);
    let kind = rules.kinds.get_mut(&fullname(LOCKER)).expect("the locker");
    kind.children.extend([PAIR.to_owned(), CARRY.to_owned()]);
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.bodies = Some(Box::new(move |_: &worldd::bodies::Placed| {
        let (town, ground) = town();
        let on = |who: Id, p: Vec3| {
            let frame = Frame {
                node: ground,
                slot: None,
            };
            town.surfaces[&ground].place(who, frame, p, Quat::IDENTITY)
        };
        let placed = [on(w1(), at1())?, on(w2(), at2())?, on(third, far)?];
        let mut b = Bodies::new(town, 50_000)?;
        for p in placed {
            b.add_body(humanoid(), p)?;
        }
        Ok(b)
    }));
    cfg.engine = Some((
        rules,
        vec![
            activity(PAIR, ["test:first", "test:second"]),
            activity(CARRY, ["test:front", "test:back"]),
        ],
    ));
    let (run, mut a, mut b) = serve_world(
        if private {
            "i9373-closed"
        } else {
            "i8969-no-part"
        },
        made.frozen(),
        with_these(),
        cfg,
        Mem::with(Vec::new()),
    );
    let of = |k: &str| (1, Value::Text(name(&fullname(k))));
    let role = |r: &str| p(&[(1, Value::Text(name(r)))]);
    let offer_to = |who: Id| {
        p(&[
            of(PAIR),
            (2, Value::Text(name("test:first"))),
            (3, Value::Array(vec![who.to_value()])),
        ])
    };
    let proposed = b
        .act("activity:propose", Some(locker), p(&[of(CARRY)]))
        .expect("the owner proposes at its locker");
    let carry = run.created(&proposed, CARRY);
    asked(&mut b, "activity:join", carry, role("test:back")).expect("the owner joins its own");
    let offered = b
        .act("activity:offer", Some(locker), offer_to(third))
        .expect("the owner offers at its locker, to the third");
    let offer = run.created(&offered, PAIR);
    let now = run.replay_on(made.frozen());
    assert_eq!(parent(&now, carry).0, Some(locker));
    assert_eq!(parent(&now, offer).0, Some(locker));
    let never = id(999);
    let to = point(Vec3::new(at1().x + 1_000_000, 0, at1().z));
    let mut got = Vec::new();
    for t in [carry, offer, never] {
        for (verb, args) in [
            ("activity:leave", BTreeMap::new()),
            ("carry:set-down", BTreeMap::new()),
            ("carry:turn", BTreeMap::new()),
            ("carrier:steer", to.clone()),
            ("carrier:land", BTreeMap::new()),
            ("carrier:stop", BTreeMap::new()),
            ("activity:decline", BTreeMap::new()),
        ] {
            let answer = asked(&mut a, verb, t, args);
            println!("#8969 {verb} {}: {answer:?}", replica::world_model::show(t));
            got.push((verb, t, answer));
        }
    }
    // One with a part in it lets go: the body an offer asks declines it, and a member leaves its crew.
    let mine = b
        .act("activity:offer", Some(locker), offer_to(w1()))
        .expect("the owner offers to the first");
    let mine = run.created(&mine, PAIR);
    let declined = asked(&mut a, "activity:decline", mine, BTreeMap::new());
    let left = asked(&mut b, "activity:leave", carry, BTreeMap::new());
    // In the open, a stranger is answered by the engine's own rules.
    let open = b
        .act("activity:propose", Some(ground()), p(&[of(CARRY)]))
        .expect("proposed in the open");
    let open = run.created(&open, CARRY);
    let stranger = asked(&mut a, "carry:set-down", open, BTreeMap::new());
    run.stop();
    println!("#8969 asked declines {declined:?}; member leaves {left:?}; in the open {stranger:?}");
    for (verb, t, answer) in got {
        assert_eq!(
            answer.err(),
            Some(gone(t)),
            "{verb} {}",
            replica::world_model::show(t)
        );
    }
    assert_eq!(declined, Ok(()), "one who was asked declines");
    assert_eq!(left, Ok(()), "a member leaves");
    let (name, _) = stranger.expect_err("no member of it");
    assert_ne!(name, "thing-missing", "seen, so told why");
}

/// A link that makes `who`'s Soul an owner of `container`, one who sees into it when it is closed.
fn owns(who: Id, container: Id, link: Id) -> (Id, Change) {
    (
        container,
        Change::Link {
            link,
            ty: Name::new(replica::audience::OWNS).unwrap(),
            ends: [who, container],
            owner: replica::world_model::End::Second,
            audience: Audience::Everyone,
        },
    )
}

/// The offer the `souls:offer` event of `entries` names: a give's, which has no node of its own.
fn offered(run: &Run, entries: &[u64]) -> Id {
    let log = run.store.0.lock().unwrap().bytes.clone();
    recover(&log)
        .unwrap()
        .records
        .iter()
        .filter(|rec| !sim::recorder::is_input(rec))
        .flat_map(|rec| Part::read(rec).unwrap().effects)
        .filter(|e| entries.contains(&e.envelope.sequence))
        .flat_map(|e| e.events.into_iter().flatten())
        .find(|ev| ev.name.as_str() == replica::activity::OFFER)
        .and_then(|ev| {
            ev.fields
                .get(&1)
                .and_then(|v| replica::effects::read_id(v).ok())
        })
        .unwrap_or_else(|| panic!("no offer in {entries:?}"))
}

/// #8991 (from the read of #8969): a give's offer has no node of its own, so the hiding rule is asked of the place it
/// was made at. The second walker owns a closed locker and offers a tag it holds, at a tag on the locker's shelf, to a
/// third Soul: an accept and a decline of it by the first walker, never asked, are answered as a thing not in the
/// world, in the words an id that never was gets. The same give made in the open is told `not-asked` to the first
/// walker. With the place left out of the rule (a node-less offer passed over, as before #8969) the hidden one was
/// told `not-asked` as well: an answer that says it is there.
#[test]
fn i8991_an_offer_with_no_node_is_hidden_where_it_was_made() {
    let (locker, third, shelf_tag, gifts) = (id(150), id(180), id(190), [id(191), id(192)]);
    let far = Vec3::new(at2().x, 0, at2().z - 4_000_000);
    let mut changes = built();
    changes.extend([
        create(third, WALKER, ground(), far),
        create(
            locker,
            LOCKER,
            ground(),
            Vec3::new(at2().x, 0, at2().z + 1_500_000),
        ),
        owns(w2(), locker, id(151)),
        inside(shelf_tag, TAG, locker, 1),
        inside(gifts[0], TAG, w2(), 1),
        inside(gifts[1], TAG, w2(), 2),
    ]);
    let made = world_of(zone_place(), changes);
    let mut rules = tree_rules();
    rules.souls.insert(third);
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.bodies = Some(Box::new(move |_: &worldd::bodies::Placed| {
        let (town, ground) = town();
        let on = |who: Id, p: Vec3| {
            let frame = Frame {
                node: ground,
                slot: None,
            };
            town.surfaces[&ground].place(who, frame, p, Quat::IDENTITY)
        };
        let placed = [on(w1(), at1())?, on(w2(), at2())?, on(third, far)?];
        let mut b = Bodies::new(town, 50_000)?;
        for p in placed {
            b.add_body(humanoid(), p)?;
        }
        Ok(b)
    }));
    cfg.engine = Some((rules, vec![activity(PAIR, ["test:first", "test:second"])]));
    let (run, mut a, mut b) = serve_world(
        "i8991-no-node",
        made.frozen(),
        with_these(),
        cfg,
        Mem::with(Vec::new()),
    );
    let give = |gift: Id| {
        p(&[
            (1, Value::Text(name(&fullname(PAIR)))),
            (2, Value::Text(name("test:first"))),
            (3, Value::Array(vec![third.to_value()])),
            (4, gift.to_value()),
        ])
    };
    let made_there = b
        .act("activity:offer", Some(shelf_tag), give(gifts[0]))
        .expect("the owner offers a give at its locker's shelf");
    let hidden = offered(&run, &made_there);
    let made_open = b
        .act("activity:offer", Some(ground()), give(gifts[1]))
        .expect("the owner offers a give in the open");
    let open = offered(&run, &made_open);
    let now = run.replay_on(made.frozen());
    for o in [hidden, open] {
        assert!(now.tree().handle(o).is_none(), "a give's offer has no node");
    }
    let never = id(999);
    let mut got = Vec::new();
    for verb in ["activity:accept", "activity:decline"] {
        for t in [hidden, open, never] {
            got.push((verb, t, asked(&mut a, verb, t, BTreeMap::new())));
        }
    }
    run.stop();
    for (verb, t, answer) in got {
        let show = replica::world_model::show(t);
        if t == open {
            let (name, words) = answer.expect_err("never asked");
            assert_eq!(name, "not-asked", "{verb} {show}: {words}");
        } else {
            assert_eq!(answer.err(), Some(gone(t)), "{verb} {show}");
        }
    }
}

/// #8991 (from the read of #8969): the prepared lift's hiding check is asked last, so no later check's words are said
/// of a load out of sight. The first walker, a carrier of the crew, accepts a tag passed to it just after the crew's
/// lift is asked, in the same tick: the tag is written while the lift's part is prepared, so with nothing else the lift
/// is refused `hands-full` where it is written (#8800). With the plank also shut away in that window, the lift ends as a
/// thing not in the world, in the intake's words, never `hands-full`. With the hiding check back before the hands check
/// (as before #8969) those runs were answered `hands-full`, words about a load the Soul cannot see.
///
/// (Until #9223 a take written in the lift's own tick filled the hand: the lift's check now sees that one.) The shutting away
/// is asked before the lift, whose turn is after it (#10418).
#[test]
fn i8991_a_prepared_lift_with_full_hands_and_a_hidden_load_answers_the_hidden_load() {
    let (alone, ..) = lift_with_the_load_shut_away_at(300);
    let (written, answer) = alone.expect("the lift is answered");
    answer.expect("lifted");
    let (lifted, .., took) = lift_shut_away_and_fill((300, false), Fill::Pass);
    let (lift_at, lift) = lifted.expect("the lift is answered");
    assert_eq!(lift.err().map(|e| e.0).as_deref(), Some("hands-full"));
    assert_eq!(
        lift_at, written,
        "refused where it is written, not when asked"
    );
    assert_eq!(took.expect("answered").1, Ok(()), "the tag is in its hand");
    let mut both = 0;
    for after in -2..=(written - 21) {
        let (lifted, shut, on, _, _, took) = lift_shut_away_and_fill((after, true), Fill::Pass);
        let (lift_at, lift) = lifted.expect("the lift is answered");
        let (shut_at, shut) = shut.expect("the shutting away is answered");
        let (took_at, took) = took.expect("the accept is answered");
        if shut.is_ok() && shut_at <= lift_at {
            assert_eq!(
                lift.err(),
                Some(gone(plank())),
                "shut away at tick {shut_at}, the tag's {took:?} at {took_at}, the lift at {lift_at}"
            );
            assert_eq!(
                on,
                Some(id(150)),
                "after {after}: the plank stays shut away"
            );
            both += usize::from(took.is_ok() && lift_at > 21);
        }
    }
    println!("#8991 lift written at {written}: {both} runs with both in its window");
    assert!(
        both >= 1,
        "the tag and the shutting away both landed before the lift in {both} runs"
    );
}

/// #9223: the hiding rule and an engine's act read the same world, with what the act's own tick has written. A thing is
/// shut away at each tick about the one an act aims at it in: a crew's lift of the plank, and a proposal at a tray. The act
/// is done, or it ends as at a thing not in the world, or (with the vessel taken in that tick) the lift is refused
/// `hands-full`. Once the thing is in the locker nothing is done at it and no other words are said of it. With the rule
/// asked of the world before the tick, the proposal was accepted at the tray in the locker: it told that it is there.
#[test]
fn i9223_a_thing_shut_away_in_the_tick_an_act_aims_at_it_is_not_there() {
    for (fill, thing) in [
        (Fill::Nothing, plank()),
        (Fill::Take(15), plank()),
        (Fill::Propose, id(192)),
    ] {
        let (mut hidden, mut done) = (0, 0);
        for after in -3..=2 {
            let (acted, shut, on, ..) = lift_shut_away_and_fill((after, true), fill);
            let (at, act) = acted.expect("the act is answered");
            let (shut_at, shut) = shut.expect("the shutting away is answered");
            let when = format!("{fill:?}, {after}: at {at}, shut away at {shut_at}: {shut:?}");
            match act {
                Ok(()) => {
                    assert!(
                        shut_at > at || shut.is_err(),
                        "{when}: done at a hidden thing"
                    );
                    done += 1;
                }
                Err(e) if e == gone(thing) => {
                    assert_eq!(on, Some(id(150)), "{when}");
                    hidden += 1;
                }
                Err((why, words)) => {
                    let full = matches!(fill, Fill::Take(_)) && why == "hands-full";
                    assert!(full, "{when}: {why}: {words}");
                }
            }
        }
        println!("#9223 {fill:?}: {hidden} answered as not there, {done} done");
        assert!(hidden >= 2, "{fill:?}: {hidden} at a thing shut away");
    }
}

/// #8991 (from the read of #8969): a real carrier, a thing on a course (`replica::schedule::F_COURSE`) with a body seated
/// in it, kept in a closed locker that nobody owns. The first walker sits in it from the start (as a restart hands a
/// rider back its seat), so it is aboard a carrier its Soul cannot see: its stop, land and steer are answered by the
/// carrier's own rules (`not-aloft` while it stands at its boarding stop, `on-its-course`, no water to steer on). The
/// second walker, not aboard, is told of each that it is a thing not in the world, in the words an id that never was
/// gets. With one aboard not set apart (the rule asked of anyone with no part in an activity), the rider was told the
/// carrier is not there.
#[test]
fn i8991_one_aboard_a_hidden_carrier_steers_it_and_one_not_aboard_is_told_it_is_not_there() {
    use sim::courses::{Course, Shape, Station};
    let (locker, carrier) = (id(150), id(195));
    let locker_at = Vec3::new(at1().x - 2_000_000, 0, at1().z);
    // Its course in the locker's frame: standing at its home, its boarding stop, for thirty days, then a lap of a metre.
    // (A course is read at the world's time, which is the clock's: with ten minutes, a run could meet it on its lap.)
    let mut course = Course {
        stations: vec![
            Station {
                at: Vec3::ZERO,
                dwell: 30 * 86_400 * 1_000_000,
            },
            Station {
                at: Vec3::new(1_000_000, 0, 0),
                dwell: 0,
            },
        ],
        shape: Shape::Loop,
        speed: sim::courses::punts::ROWING,
        t0: 0,
        within: i64::MAX / 8,
        going: Default::default(),
    };
    course.within = course.load().expect("a lap").period;
    let mut changes: Vec<_> = built()
        .into_iter()
        .filter(|(_, c)| !matches!(c, Change::Create { node, .. } if *node == w1()))
        .collect();
    let mut on_shelf = inside(carrier, SOFA, locker, 1);
    if let Change::Create { fields, .. } = &mut on_shelf.1 {
        fields.insert(replica::schedule::F_COURSE, course.to_value());
    }
    changes.extend([
        create(locker, LOCKER, ground(), locker_at),
        on_shelf,
        inside(w1(), WALKER, carrier, 1),
    ]);
    let made = world_of(zone_place(), changes);
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.bodies = Some(Box::new(move |_: &worldd::bodies::Placed| {
        let (town, ground) = town();
        let on = |who: Id, p: Vec3| {
            let frame = Frame {
                node: ground,
                slot: None,
            };
            town.surfaces[&ground].place(who, frame, p, Quat::IDENTITY)
        };
        let placed = [on(w1(), at1())?, on(w2(), at2())?];
        let mut b = Bodies::new(town, 50_000)?;
        for p in placed {
            b.add_body(humanoid(), p)?;
        }
        b.add_place(sim::slots::PlaceAt {
            thing: carrier,
            place: replica::moves::Place {
                slot: 1,
                height: 450_000,
                stand: [0, 640_000],
            },
            point: Vec3::new(locker_at.x, 450_000, locker_at.z),
            facing: Quat::IDENTITY,
            floor: ground,
            more: Vec::new(),
            turns: Vec::new(),
            yaw: 0,
        })?;
        b.slots.restore(
            &mut b.runner.controller,
            w1(),
            (carrier, Some(1)),
            None,
            None,
            sim::controller::Stance::Sit,
            0,
        )?;
        Ok(b)
    }));
    cfg.engine = Some((tree_rules(), Vec::new()));
    let (run, mut a, mut b) = serve_world(
        "i8991-carrier",
        made.frozen(),
        with_these(),
        cfg,
        Mem::with(Vec::new()),
    );
    let to = point(Vec3::new(locker_at.x, 0, locker_at.z + 20_000_000));
    let verbs = [
        ("carrier:stop", BTreeMap::new()),
        ("carrier:land", BTreeMap::new()),
        ("carrier:steer", to),
    ];
    let never = id(999);
    let mut aboard = Vec::new();
    let mut not_aboard = Vec::new();
    for (verb, args) in &verbs {
        aboard.push((*verb, asked(&mut a, verb, carrier, args.clone())));
        for t in [carrier, never] {
            not_aboard.push((*verb, t, asked(&mut b, verb, t, args.clone())));
        }
    }
    let seat = parent(&run.replay_on(made.frozen()), w1());
    run.stop();
    println!("#8991 aboard {aboard:?}; the rider in {seat:?}");
    assert_eq!(seat, (Some(carrier), Some(1)), "the rider is still aboard");
    for (verb, answer) in aboard {
        let (name, words) = answer.expect_err("refused by the carrier's own rules");
        assert!(
            !["thing-missing", "not-aboard", "not-a-carrier"].contains(&name.as_str()),
            "{verb}: {name} {words}"
        );
        if verb == "carrier:stop" {
            assert_eq!(name, "not-aloft", "{words}");
        }
    }
    for (verb, t, answer) in not_aboard {
        assert_eq!(
            answer.err(),
            Some(gone(t)),
            "{verb} {}",
            replica::world_model::show(t)
        );
    }
}

/// #9076: the made-up world with a closed locker beside the walkers, owned by the second walker's Soul and by the
/// first's too when `owned`, and the second walker's tray in the open, which a body may sit by: a place of the tray's,
/// registered as a served world registers a body's place.
fn tray_to_sit_by(owned: bool) -> Laid {
    let (locker, tray) = (id(150), id(160));
    let mut more = vec![
        create(locker, LOCKER, ground(), spot(-2_000_000, 2_200_000)),
        create(tray, TRAY, ground(), spot(-100_000, 1_400_000)),
    ];
    let owners = if owned { vec![w2(), w1()] } else { vec![w2()] };
    for (who, link) in owners.into_iter().zip([id(151), id(152)]) {
        more.push((
            locker,
            Change::Link {
                link,
                ty: Name::new(replica::audience::OWNS).unwrap(),
                ends: [who, locker],
                owner: replica::world_model::End::Second,
                audience: Audience::Everyone,
            },
        ));
    }
    let made = laid_out(false, &[], more);
    let store = Mem::with(Vec::new());
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.lockstep = true;
    cfg.bodies = Some(Box::new(move |_: &worldd::bodies::Placed| {
        let (town, g) = town();
        let mut all = walkers((town, g))?;
        all.add_place(sim::slots::PlaceAt {
            thing: tray,
            place: replica::moves::Place {
                slot: 3,
                height: 0,
                stand: [0, 600_000],
            },
            point: spot(-100_000, 2_000_000),
            facing: Quat::IDENTITY,
            floor: g,
            more: Vec::new(),
            turns: Vec::new(),
            yaw: 0,
        })?;
        Ok(all)
    }));
    cfg.engine = Some((tree_rules(), Vec::new()));
    let rules = Rules {
        kinds: with_these().into(),
        moves: Json::Obj(Vec::new()),
    };
    let world = answers::start(made.frozen(), rules, store.clone(), cfg).expect("the world starts");
    let run = Run {
        world,
        store,
        path: std::path::PathBuf::new(),
    };
    Laid { run, made, sent: 0 }
}

/// #9076: the first walker, 10 m off, queues for the tray (`souls:queue`, to sit), its record for everyone as the tray
/// stands in the open; three ticks later, while it walks to its spot, the second walker shuts the tray away in its own
/// locker. Every entry of the world's log, and the order's intent.
fn queued_then_shut_away(owned: bool) -> (Vec<Effect>, Id) {
    let tray = id(160);
    let mut w = tray_to_sit_by(owned);
    w.one_at(
        (1, 400),
        w1(),
        "test:walk",
        Some(ground()),
        point(spot(-10_000_000, 2_200_000)),
    )
    .expect("walked 10 m west");
    w.sent += 1;
    let queue = Intent {
        actor: Actor::Soul(w1()),
        verb: name("souls:queue"),
        target: Some(Target::Node(tray)),
        parameters: BTreeMap::from([(1, Value::Text(name("eden:sit")))]),
        sequence: w.sent,
        basis: Version {
            lineage: LINEAGE,
            zone: Id::new(LINEAGE, 0).unwrap(),
            epoch: 1,
            sequence: 0,
        }
        .to_value(),
        // World time: a lockstep world's starts at 0, 50 ms a tick.
        expiry: 401 * 50_000 + 120_000_000,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body: None,
        reflex: false,
    };
    let (tx, _queued) = std::sync::mpsc::channel();
    w.run
        .world
        .events
        .send(answers::Event::ArrivalAt {
            tick: 401,
            bytes: encode(&queue.to_value()).unwrap(),
            reply: tx,
        })
        .unwrap();
    let shut = w.one_at((404, 420), w2(), "test:shut_away", Some(tray), none());
    assert_eq!(shut, Ok(()), "the tray is shut away");
    assert_eq!(parent(&w.now(), tray).0, Some(id(150)), "in the locker");
    let (done, ran) = std::sync::mpsc::channel();
    w.run
        .world
        .events
        .send(answers::Event::RunTo { tick: 900, done })
        .unwrap();
    ran.recv().unwrap();
    let store = w.run.store.clone();
    w.run.stop();
    let effects: Vec<Effect> = recover(&store.0.lock().unwrap().bytes)
        .unwrap()
        .records
        .into_iter()
        .filter(|rec| !sim::recorder::is_input(rec))
        .flat_map(|rec| Part::read(&rec).unwrap().effects)
        .collect();
    let record = effects
        .iter()
        .find(|e| {
            e.envelope.node == w1()
                && e.events
                    .iter()
                    .flatten()
                    .any(|ev| ev.name.as_str() == sim::host::restart::ORDER)
        })
        .expect("the queue's record");
    assert_eq!(
        record.envelope.audience,
        Audience::Everyone,
        "for everyone: the tray was in the open"
    );
    let Cause::Intent(order) = record.envelope.cause else {
        panic!("the record's cause is its intent")
    };
    (effects, order)
}

/// The names of the events an entry carries.
fn events_of(e: &Effect) -> Vec<&str> {
    e.events
        .iter()
        .flatten()
        .map(|ev| ev.name.as_str())
        .collect()
}

/// The sequence of the entry by which the tray leaves the ground for the locker.
fn shut_at(effects: &[Effect]) -> u64 {
    let tray = id(160);
    effects
        .iter()
        .filter(|e| match &e.body {
            Body::Changes(cs) => cs
                .iter()
                .any(|c| matches!(c.change, Change::Reparent { node, .. } if node == tray)),
            Body::Transfer(replica::effects::TransferRec::Leave { node, .. }) => *node == tray,
            _ => false,
        })
        .map(|e| e.envelope.sequence)
        .min()
        .expect("the shut-away's entry: the tray leaves the ground")
}

/// Every entry `order` caused after sequence `from` is the queueing body's own (#9076): the public stream, which holds
/// everyone's entries alone, has none of them. Their count.
fn none_public_after(effects: &[Effect], order: Id, from: u64) -> usize {
    let after: Vec<&Effect> = effects
        .iter()
        .filter(|e| e.envelope.cause == Cause::Intent(order) && e.envelope.sequence > from)
        .collect();
    for e in &after {
        assert_eq!(
            e.envelope.audience,
            Audience::Of(w1()),
            "{} {:?}: the queueing body's own",
            e.envelope.sequence,
            events_of(e)
        );
    }
    after.len()
}

/// #9076: a queue for a thing in the open, its record for everyone and naming it, and the thing then shut away in a
/// closed container. Where the queueing Soul does not see into it, the queue ends `souls:order-target-gone` at once,
/// as for a thing taken away, with no take. Where it does (it owns the locker too), the queue went on and took the
/// place; the rule of #8878, that nobody sits in there, is newer, and a queue for a place follows the same rule as
/// sitting there directly (#3915): it ends `souls:place-out-of-sight`, with no take.
/// Either way every entry the order writes after the shut is the queueing body's own: none is in the public stream to
/// tie the tray to the container.
#[test]
fn i9076_a_queued_thing_shut_away_ends_the_queue_and_nothing_public_ties_it_after() {
    let (effects, order) = queued_then_shut_away(false);
    let ours: Vec<&Effect> = effects
        .iter()
        .filter(|e| e.envelope.cause == Cause::Intent(order))
        .collect();
    for e in ours
        .iter()
        .filter(|e| !events_of(e).contains(&sim::orders::INPUT))
    {
        println!(
            "#9076 {} {:?} {:?}",
            e.envelope.sequence,
            e.envelope.audience,
            events_of(e)
        );
    }
    let ended: Vec<&&Effect> = ours
        .iter()
        .filter(|e| events_of(e).contains(&sim::host::restart::ORDER_ENDED))
        .collect();
    assert_eq!(ended.len(), 1, "it ends once");
    let reason = ended[0]
        .events
        .iter()
        .flatten()
        .find_map(sim::orders::end_reason);
    assert_eq!(
        reason,
        Some(sim::orders::TARGET_GONE),
        "as for a thing taken away"
    );
    let shut = shut_at(&effects);
    let end = ended[0].envelope.sequence;
    assert!(shut < end, "ended after the tray was shut away");
    assert!(
        ours.iter()
            .all(|e| !events_of(e).contains(&sim::orders::TAKE)),
        "no take"
    );
    let after: Vec<u64> = ours
        .iter()
        .filter(|e| e.envelope.sequence > end)
        .map(|e| e.envelope.sequence)
        .collect();
    assert!(
        after.is_empty(),
        "nothing of the order after its end: {after:?}"
    );
    let between: Vec<Vec<&str>> = ours
        .iter()
        .filter(|e| shut < e.envelope.sequence && e.envelope.sequence < end)
        .map(|e| events_of(e))
        .collect();
    assert!(
        between.iter().flatten().all(|n| *n == sim::orders::INPUT),
        "between the shut and the end, its walk's inputs alone: {between:?}"
    );
    none_public_after(&effects, order, shut);
    // An owner of the locker sees the tray in it, and is told that nobody sits there: that end is all its queue writes
    // after its walk's inputs, and nothing it writes after the shut is public.
    let (effects, order) = queued_then_shut_away(true);
    let shut = shut_at(&effects);
    let ends: Vec<&str> = effects
        .iter()
        .filter(|e| e.envelope.cause == Cause::Intent(order))
        .flat_map(|e| e.events.iter().flatten())
        .filter_map(sim::orders::end_reason)
        .collect();
    println!("#9076 an owner's queue ends {ends:?}");
    assert_eq!(ends, vec!["souls:place-out-of-sight"], "an owner's queue");
    assert!(
        effects
            .iter()
            .filter(|e| e.envelope.cause == Cause::Intent(order))
            .all(|e| !events_of(e).contains(&sim::orders::TAKE)),
        "no take"
    );
    let n = none_public_after(&effects, order, shut);
    println!("#9076 an owner's {n} entries after the shut, each its own");
}

/// #9680: the tray 0.8 m from the first walker, with a walk box (300 mm to each side, 400 mm high) when `boxed`: its
/// removal is then written in a part of its own, once the walkers' maps are ready (#7820).
fn worn_tray(boxed: bool) -> Replica {
    let (on, mut tray) = create(id(160), TRAY, ground(), spot(-100_000, 1_400_000));
    if let Change::Create { fields, .. } = &mut tray
        && boxed
    {
        let row = [0, 0, 300, 300, 0, 0, 400].map(Value::Uint).to_vec();
        fields.insert(
            sim::ground::scene::F_SOLIDS,
            Value::Array(vec![Value::Array(row)]),
        );
    }
    laid_out(false, &[], vec![(on, tray)])
}

/// The forms' runs in `run`'s log: how many started, each end's node and name, and the reservations left standing.
fn runs(run: &Run) -> (usize, Vec<(Id, String)>, usize) {
    let log = run.store.0.lock().unwrap().bytes.clone();
    let effects: Vec<Effect> = recover(&log)
        .unwrap()
        .records
        .iter()
        .filter(|rec| !sim::recorder::is_input(rec))
        .flat_map(|rec| Part::read(rec).unwrap().effects)
        .collect();
    let told = |event: &'static str| {
        effects.iter().flat_map(move |e| {
            (e.events.iter().flatten())
                .filter(move |v| v.name.as_str() == event)
                .map(|v| (e.envelope.node, v.fields.get(&3).cloned()))
        })
    };
    let ends = told("souls:form-ended")
        .map(|(node, how)| match how {
            Some(Value::Bytes(b)) => (node, String::from_utf8(b).unwrap()),
            other => panic!("how it ended: {other:?}"),
        })
        .collect();
    let left = sim::forms::reservations(&effects).len();
    (told("souls:form-started").count(), ends, left)
}

/// #9680: an act that takes its own thing out of the world is done, whether or not walkers go round the thing: at once
/// or after 3 s, the tray is gone, the run's end is in the log at the body, and nothing stays reserved, nor after a
/// restart. Before, a tray with a walk box was gone and its act refused `node-missing`: the end was written on the tray.
#[test]
fn i9680_an_act_that_uses_up_its_thing_is_done_with_walk_boxes_or_none() {
    let mut told = Vec::new();
    for (boxed, verb) in [
        (false, "test:discard"),
        (false, "test:wear_out"),
        (true, "test:discard"),
        (true, "test:wear_out"),
    ] {
        let mut w = Laid::from(worn_tray(boxed), Mem::with(Vec::new()));
        let got = w.one(1, 200, w1(), verb, id(160), none());
        let there = w.now().tree().handle(id(160)).is_some();
        let log = runs(&w.run);
        let next = w.one(201, 400, w1(), "test:take", tags()[0], none());
        let (store, all) = (w.run.store.clone(), runs(&w.run));
        w.run.stop();
        let mut w = Laid::from(worn_tray(boxed), store);
        let again = w.one(401, 600, w2(), "test:take", tags()[1], none());
        let after = runs(&w.run);
        w.run.stop();
        println!(
            "#9680 {verb}, boxed {boxed}: {got:?}; there {there}; {log:?}; {next:?} {again:?}; {after:?}"
        );
        told.push((boxed, verb, got, there, log, next, again, all, after));
    }
    for (boxed, verb, got, there, log, next, again, all, after) in told {
        let what = format!("{verb}, boxed {boxed}");
        assert_eq!(got, Ok(()), "{what}: done");
        assert!(!there, "{what}: the tray is gone");
        let ends = vec![(w1(), "souls:done".to_owned())];
        assert_eq!(log, (1, ends, 0), "{what}: its end at the body");
        assert_eq!((next, again), (Ok(()), Ok(())), "{what}: the world goes on");
        assert_eq!(all.1, after.1[..2], "{what}: a restart ends nothing more");
        assert_eq!((after.0, after.1.len(), after.2), (3, 3, 0), "{what}");
    }
}

/// [`removed_at`] of tray 160.
fn tray_removed(w: &Laid, creator: Id, at: i64) -> std::sync::mpsc::Receiver<Vec<u8>> {
    removed_at(w, creator, id(160), at)
}

/// The creator's edit, planned on `w` as it is now, that takes `node` out of the world: at tick `at`.
fn removed_at(w: &Laid, creator: Id, node: Id, at: i64) -> std::sync::mpsc::Receiver<Vec<u8>> {
    let remove = replica::edit::Op::Remove {
        node: replica::edit::Ref::Node(node),
    };
    let asked = replica::edit::wire::parameters(&[remove]);
    creator_asks(w, (creator, 1), asked, at)
}

/// The creator's edit intent of `parameters`, its `sequence`th, planned on `w` as it is now: at tick `at`.
fn creator_asks(
    w: &Laid,
    by: (Id, u64),
    parameters: BTreeMap<u64, Value>,
    at: i64,
) -> std::sync::mpsc::Receiver<Vec<u8>> {
    sent_at(w, at, edit_bytes(by, parameters, w.now().version()))
}

/// The same as it is sent, planned on a world at `version`.
pub(crate) fn edit_bytes(
    (creator, sequence): (Id, u64),
    parameters: BTreeMap<u64, Value>,
    version: u64,
) -> Vec<u8> {
    let asked = Intent {
        actor: Actor::Creator(creator),
        verb: name(replica::edit::wire::VERB),
        target: None,
        parameters,
        sequence,
        basis: Version {
            lineage: LINEAGE,
            zone: Id::new(LINEAGE, 0).unwrap(),
            epoch: 1,
            sequence: version,
        }
        .to_value(),
        expiry: i64::MAX,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body: None,
        reflex: false,
    };
    encode(&asked.to_value()).unwrap()
}

/// `bytes` sent to `w` for tick `tick`: where its answers come.
fn sent_at(w: &Laid, tick: i64, bytes: Vec<u8>) -> std::sync::mpsc::Receiver<Vec<u8>> {
    let (reply, rx) = std::sync::mpsc::channel();
    let event = answers::Event::ArrivalAt { tick, bytes, reply };
    w.run.world.events.send(event).unwrap();
    rx
}

/// `w` run to tick `tick`.
fn ran_to(w: &Laid, tick: i64) {
    let (done, ran) = std::sync::mpsc::channel();
    let to = answers::Event::RunTo { tick, done };
    w.run.world.events.send(to).unwrap();
    ran.recv().unwrap();
}

/// #9680: a tray the creator removes while a Soul is still wearing it out, or is about to mark it, was not worn out or
/// marked: the act is refused `thing-missing` in the words a missing thing gets, never done, and its run's end says so
/// at the body.
/// #10068: so is an act that only waits at the tray and changes nothing of it. Before, that one was told done.
#[test]
fn i9680_a_thing_the_creator_removes_in_between_is_told_as_missing_not_as_done() {
    let creator = id(99);
    let mut told = Vec::new();
    for (boxed, verb) in [
        (false, "test:wear_out"),
        (true, "test:wear_out"),
        (false, "test:mark"),
        (false, "test:look_over"),
    ] {
        let store = Mem::with(Vec::new());
        let made = worn_tray(boxed);
        let w = Laid::edited(made, store, town, with_these(), Some(creator));
        let worn = intent_bytes(w1(), 1, verb, Some(id(160)), none());
        let worn = sent_at(&w, 1, worn);
        ran_to(&w, 10);
        let removed = tray_removed(&w, creator, 11);
        ran_to(&w, 200);
        let [worn, removed] = [worn, removed].map(|rx| {
            let f = rx.try_iter().find(|f| answers::progress_of(f).is_none());
            let f = f.expect("a final answer");
            answer_in(&f).1.map(|_| ()).map_err(|e| (e, detail_in(&f)))
        });
        let there = w.now().tree().handle(id(160)).is_some();
        let log = runs(&w.run);
        w.run.stop();
        let what = format!("{verb}, boxed {boxed}");
        println!(
            "#9680 removed by the creator, {what}: {worn:?}; {removed:?}; there {there}; {log:?}"
        );
        told.push((what, worn, removed, there, log));
    }
    for (what, worn, removed, there, log) in told {
        assert_eq!(removed, Ok(()), "{what}: the creator's edit");
        assert!(!there, "{what}: the tray is gone");
        let (name, words) = worn.expect_err("nothing was done to it");
        assert_eq!(name, "thing-missing", "{what}: {words}");
        assert!(
            words.contains(&replica::world_model::show(id(160))) && words.contains("; next: "),
            "{what}: {words}"
        );
        let ends = vec![(w1(), "souls:thing-missing".to_owned())];
        assert_eq!(log, (1, ends, 0), "{what}: its end at the body");
    }
}

/// #9680: the world stops while an act runs on a tray the creator has removed. The restart ends the run `restart`, once,
/// at the body: the next restart finds it ended. Before, that end was written on the gone tray and refused each time.
#[test]
fn i9680_a_run_whose_thing_is_gone_is_ended_once_by_a_restart() {
    let creator = id(99);
    let store = Mem::with(Vec::new());
    let served = |store| Laid::edited(worn_tray(false), store, town, with_these(), Some(creator));
    let w = served(store);
    let worn = intent_bytes(w1(), 1, "test:wear_out", Some(id(160)), none());
    let _worn = sent_at(&w, 1, worn);
    ran_to(&w, 10);
    let _removed = tray_removed(&w, creator, 11);
    ran_to(&w, 14);
    let there = w.now().tree().handle(id(160)).is_some();
    let mut told = vec![runs(&w.run)];
    let mut store = w.run.store.clone();
    w.run.stop();
    for to in [30, 50] {
        let w = served(store);
        ran_to(&w, to);
        told.push(runs(&w.run));
        store = w.run.store.clone();
        w.run.stop();
    }
    println!("#9680 stopped with its thing gone, then two restarts: there {there}; {told:?}");
    assert!(!there, "the tray is gone while the act runs");
    assert_eq!((told[0].0, told[0].1.len()), (1, 0), "the run is open");
    let ended = (1, vec![(w1(), "souls:restart".to_owned())], 0);
    assert_eq!(told[1], ended, "ended at the body");
    assert_eq!(told[2], ended, "and not again");
}

/// The one final answer that came to `rx`: done, or its refusal's name and words.
fn last_word(rx: &std::sync::mpsc::Receiver<Vec<u8>>) -> Result<(), (String, String)> {
    let f = rx.try_iter().find(|f| answers::progress_of(f).is_none());
    let f = f.expect("a final answer");
    answer_in(&f).1.map(|_| ()).map_err(|e| (e, detail_in(&f)))
}

/// #9728: a leave is accepted also when a creator removes the thing in the middle of it. One who helps at a tray leaves
/// by a form that marks the tray too, and one who took a tag from it leaves by a form that takes the tag away: each is
/// told done and its run ends at the body. The tray's mark falls away with the tray; the tag goes. Before, both were
/// refused by the world with the tray's bare id.
#[test]
fn i9728_a_leave_goes_through_when_its_thing_is_removed_meanwhile() {
    let creator = id(99);
    let mut told = Vec::new();
    for (verb, tag) in [("test:stop_helping", false), ("test:bow_out", true)] {
        let mut made = worn_tray(false);
        if tag {
            let (on, tray) = create(id(160), TRAY, ground(), spot(-100_000, 1_400_000));
            made = laid_out(
                false,
                &[],
                vec![(on, tray), inside(id(161), TAG, id(160), 2)],
            );
        }
        let store = Mem::with(Vec::new());
        let mut w = Laid::edited(made, store, town, with_these(), Some(creator));
        if tag {
            w.one(1, 200, w1(), "test:take", id(161), none())
                .expect("the tag is taken from the tray");
            assert_eq!(parent(&w.now(), id(161)).0, Some(w1()), "in the hand");
        }
        w.one(201, 220, w1(), "test:help", id(160), none())
            .expect("helps at the tray");
        let before = runs(&w.run).1.len();
        w.sent += 1;
        let leave = intent_bytes(w1(), w.sent, verb, Some(id(160)), none());
        let leave = sent_at(&w, 221, leave);
        ran_to(&w, 230);
        let removed = tray_removed(&w, creator, 231);
        ran_to(&w, 300);
        let [leave, removed] = [leave, removed].map(|rx| last_word(&rx));
        let there = |n: u64| w.now().tree().handle(id(n)).is_some();
        let (tray, tag_there) = (there(160), there(161));
        let (_, ends, open) = runs(&w.run);
        w.run.stop();
        println!(
            "#9728 {verb} as the tray goes: {leave:?}; the edit {removed:?}; ends {:?}; open {open}; tag there {tag_there}",
            &ends[before..]
        );
        let ends = ends[before..].to_vec();
        told.push((verb, leave, removed, tray, tag_there, ends, open));
    }
    for (verb, leave, removed, tray, tag_there, ends, open) in told {
        assert_eq!(removed, Ok(()), "{verb}: the creator's edit");
        assert!(!tray && !tag_there, "{verb}: the tray and the tag are gone");
        assert_eq!(leave, Ok(()), "{verb}: a leave is accepted");
        let at_body = vec![(w1(), "souls:done".to_owned())];
        assert_eq!((ends, open), (at_body, 0), "{verb}: its end at the body");
    }
}

/// #9728: the same for one who stands off its place beside the hooks, by a form that marks the hooks too, whenever in
/// it a creator removes them. While the body still has its place the removal is refused `edit.in-use` and nothing moves;
/// once it has given it back and still steps off, the hooks go. (Asked for the very tick the leave marks them, the
/// removal is `edit.stale`.) Either way the leave is done and the body stands on the ground. Before, a leave whose
/// hooks went was refused.
#[test]
fn i9728_one_who_rises_is_let_out_whenever_its_place_is_removed() {
    let creator = id(99);
    let mut told = Vec::new();
    for after in (0..=27).step_by(3) {
        let store = Mem::with(Vec::new());
        let made = laid_out(false, &[], Vec::new());
        let mut w = Laid::edited(made, store, town, with_these(), Some(creator));
        w.one(1, 400, w2(), "test:lean", pegs(), none())
            .expect("the place beside the hooks");
        w.sent += 1;
        let off = intent_bytes(w2(), w.sent, "test:lean_off", Some(pegs()), none());
        let off = sent_at(&w, 401, off);
        ran_to(&w, 401 + after);
        let placed = parent(&w.now(), w2()).0 == Some(pegs());
        let removed = removed_at(&w, creator, pegs(), 402 + after);
        ran_to(&w, 700);
        let [off, removed] = [off, removed].map(|rx| last_word(&rx));
        let there = w.now().tree().handle(pegs()).is_some();
        let on = parent(&w.now(), w2());
        let ends = runs(&w.run).1;
        w.run.stop();
        println!(
            "#9728 the hooks removed {after} ticks into the leave (in its place {placed}): {off:?}; the edit {removed:?}; there {there}; {:?}",
            ends.last()
        );
        told.push((after, off, removed, there, on));
    }
    let got_in = told.iter().any(|t| !t.3);
    assert!(got_in, "a removal gets in while it steps off");
    for (after, off, removed, there, on) in told {
        assert_eq!(off, Ok(()), "{after}: the leave");
        assert_eq!(on, (Some(ground()), None), "{after}: out on the ground");
        assert_eq!(removed.is_err(), there, "{after}: refused, or gone");
        if let Err((name, _)) = removed {
            assert!(
                ["edit.in-use", "edit.stale"].contains(&name.as_str()),
                "{after}: {name}"
            );
        }
    }
}

/// Every entry this checkout ships, by its kind.
fn shipped() -> Vec<(String, Json)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
    let (mut dirs, mut all) = (vec![root], Vec::new());
    while let Some(dir) = dirs.pop() {
        for f in std::fs::read_dir(&dir).expect("the entries") {
            let path = f.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|x| x == "json") {
                let e = parse(&std::fs::read_to_string(&path).unwrap()).expect("an entry");
                if let Some(kind) = e.get("kind").and_then(Json::str) {
                    all.push((kind.to_owned(), e.clone()));
                }
            }
        }
    }
    all.sort_by(|a, b| a.0.cmp(&b.0));
    all
}

/// The parts of form `f` under `key` (its `steps`, `needs` or `effects`).
fn parts_of<'a>(f: &'a Json, key: &str) -> &'a [Json] {
    f.get(key).and_then(Json::arr).unwrap_or(&[])
}

/// Whether part `p` says `key` is `is`.
fn says(p: &Json, key: &str, is: &str) -> bool {
    p.get(key).and_then(Json::str) == Some(is)
}

/// Where form `f` moves its own actor: `None` when it does not, else whether that is out onto the ground (`here`).
fn lets_out(f: &Json) -> Option<bool> {
    parts_of(f, "effects")
        .iter()
        .find(|e| says(e, "change", "reparent") && says(e, "what", "actor"))
        .map(|e| says(e, "into", "here"))
}

/// A shipped form that lets its actor out of a thing's place and walks before it does: the entry's kind and the entry,
/// the form that puts a body on its feet into such a place, the leave, and the state both ask for.
struct WalksOut {
    kind: String,
    entry: Json,
    enter: String,
    leave: String,
    state: BTreeMap<u64, Value>,
}

/// Every such form of the shipped entries, found by what it does.
fn walks_out() -> Vec<WalksOut> {
    let mut all = Vec::new();
    for (kind, entry) in shipped() {
        let forms = entry.get("forms").and_then(Json::obj).unwrap_or(&[]);
        for (leave, f) in forms {
            let walks = parts_of(f, "steps")
                .iter()
                .any(|s| says(s, "step", "walk_to"));
            if !walks || lets_out(f) != Some(true) {
                continue;
            }
            // The form that gives the place, and the part the leave is for when it is for one.
            let part = f.get("who").and_then(|w| w.get("link")).and_then(Json::str);
            let enter = forms.iter().find(|(_, g)| {
                lets_out(g) == Some(false)
                    && !parts_of(g, "steps").iter().any(|s| says(s, "step", "sit"))
                    && part.is_none_or(|part| {
                        let mut effects = parts_of(g, "effects").iter();
                        effects.any(|e| says(e, "change", "link") && says(e, "link", part))
                    })
            });
            let (enter, g) = enter.unwrap_or_else(|| panic!("{kind} {leave}: no way in"));
            let state = [g, f]
                .into_iter()
                .flat_map(|f| parts_of(f, "needs"))
                .filter(|n| says(n, "need", "state"))
                .map(|n| {
                    let field = n.get("field").and_then(Json::str).unwrap();
                    let n_of = entry.get("state").and_then(|s| s.get(field)?.get("n"));
                    match (n_of, n.get("is")) {
                        (Some(Json::Int(k)), Some(Json::Bool(b))) => {
                            (u64::try_from(*k).unwrap(), Value::Uint(u64::from(*b)))
                        }
                        other => panic!("{kind} {leave}: a state this test cannot set: {other:?}"),
                    }
                })
                .collect();
            all.push(WalksOut {
                kind: kind.clone(),
                entry: entry.clone(),
                enter: enter.clone(),
                leave: leave.clone(),
                state,
            });
        }
    }
    all
}

/// The thing [`walks_out`]'s entries are tried on, on clear ground.
fn way_out() -> Id {
    id(170)
}
fn way_out_at() -> Vec3 {
    spot(0, 11_000_000)
}

/// A world with one thing of `it`'s entry, its body places as a served world registers them, the first walker in one.
fn in_its_place(it: &WalksOut, creator: Id) -> Laid {
    let (g, at) = (ground(), way_out_at());
    let more: Vec<_> = it.state.clone().into_iter().collect();
    let thing = borrowing(create(way_out(), "test:borrower", g, at), &it.kind, &more);
    let made = laid_out(false, &[], vec![thing]);
    let entries = [(it.kind.clone(), it.entry.clone())];
    let slots = import_eden::body_slots_of(way_out(), &it.kind, &BTreeMap::new(), &entries);
    let bodies = move |_: &worldd::bodies::Placed| {
        let mut all = walkers(town())?;
        for s in slots {
            all.add_place(sim::slots::PlaceAt {
                thing: s.thing,
                place: replica::moves::Place {
                    slot: s.slot,
                    height: s.at.y.max(0),
                    stand: [s.stand.x - s.at.x, s.stand.z - s.at.z],
                },
                point: Vec3::new(at.x + s.at.x, at.y + s.at.y, at.z + s.at.z),
                facing: Quat::IDENTITY,
                floor: g,
                more: s.more,
                turns: s.turns,
                yaw: s.yaw,
            })?;
        }
        Ok(all)
    };
    let Json::Obj(mut kinds) = with_these() else {
        unreachable!("the entries")
    };
    kinds.extend(entries);
    let store = Mem::with(Vec::new());
    let mut w = Laid::with_bodies(
        made,
        store,
        Box::new(bodies),
        Json::Obj(kinds),
        Some(creator),
    );
    w.one(
        1,
        600,
        w1(),
        &format!("eden:{}", it.enter),
        way_out(),
        none(),
    )
    .unwrap_or_else(|e| panic!("{} {}: {e:?}", it.kind, it.enter));
    assert_eq!(
        parent(&w.now(), w1()).0,
        Some(way_out()),
        "{}: in its place",
        it.kind
    );
    w
}

/// #9728: a stage's or a lectern's `step_down`, a wardrobe's `step_out`: every shipped leave that walks before it lets
/// go is done whenever in it a creator removes the thing, and the body stands on the ground, no run of it left. Before,
/// one whose thing went before its walk began ended `node-gone`.
#[test]
fn i9728_every_shipped_leave_that_walks_is_done_whenever_its_thing_is_removed() {
    let creator = id(99);
    let all = walks_out();
    let (mut bad, mut told) = (Vec::new(), Vec::new());
    for it in &all {
        let form = format!("{} {}", it.kind, it.leave);
        let mut gone = 0;
        // How long the leave takes with its thing left alone, then the thing removed in every third tick of it.
        let mut length = None;
        let mut after = 0;
        while length.is_none_or(|n| after < n) {
            let mut w = in_its_place(it, creator);
            let ends = runs(&w.run).1.len();
            w.sent += 1;
            let verb = format!("eden:{}", it.leave);
            let leave = intent_bytes(w1(), w.sent, &verb, Some(way_out()), none());
            let leave = sent_at(&w, 601, leave);
            if length.is_none() {
                let took = (1..400).find(|n| {
                    ran_to(&w, 601 + n);
                    runs(&w.run).1.len() > ends
                });
                let done = last_word(&leave);
                w.run.stop();
                println!("#9728 {form}: {took:?} ticks, {done:?}");
                assert_eq!(done, Ok(()), "{form}: its thing left alone");
                length = Some(took.expect("the leave ends"));
                continue;
            }
            ran_to(&w, 601 + after);
            let removed = removed_at(&w, creator, way_out(), 602 + after);
            ran_to(&w, 1_000);
            let [leave, removed] = [leave, removed].map(|rx| last_word(&rx));
            let there = w.now().tree().handle(way_out()).is_some();
            let on = parent(&w.now(), w1());
            let open = runs(&w.run).2;
            w.run.stop();
            gone += usize::from(!there);
            let refused = removed.as_ref().err().map(|(name, _)| name.as_str());
            println!("#9728 {form}, removed {after} ticks in: {leave:?}; the edit {refused:?}");
            let edit = if there {
                matches!(refused, Some("edit.in-use" | "edit.stale"))
            } else {
                refused.is_none()
            };
            if leave != Ok(()) || on != (Some(ground()), None) || open != 0 || !edit {
                bad.push((form.clone(), after, leave, removed, on, open));
            }
            after += 3;
        }
        told.push((form, length, gone));
    }
    println!("#9728 (leave, its ticks, removals that got in): {told:?}");
    assert!(
        all.len() >= 7,
        "the seven known when this was written are found"
    );
    assert!(
        told.iter().all(|t| t.2 > 1),
        "a removal gets in during each"
    );
    assert!(bad.is_empty(), "{bad:#?}");
}

/// #9728: a creator takes back the tray it placed while a Soul looks it over, in each tick around the end of that act.
/// The act's end is in the log once, at a node that is there, whenever the undo comes: in the tick the act ends in, the
/// undo is refused `edit.stale`, and done when it is asked again. Before, that undo was done and the act's end was lost.
#[test]
fn i9728_an_undo_that_takes_a_thing_back_loses_no_act_that_ends_at_it() {
    use replica::edit::{Op, Ref, Spot, wire};
    let creator = id(99);
    let (g, on) = (ground(), spot(-100_000, 1_400_000));
    let place = Op::Place {
        name: 1,
        kind: name(&fullname(TRAY)),
        parent: Ref::Node(g),
        at: Spot {
            slot: None,
            position: on,
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: g,
                height: 0,
            },
        },
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let undo = || wire::parameters_of(&wire::Asked::Undo);
    // The tray placed, and the Soul's act at it sent for tick 101.
    let begun = || {
        let made = laid_out(false, &[], Vec::new());
        let store = Mem::with(Vec::new());
        let mut w = Laid::edited(made, store, town, with_these(), Some(creator));
        let before = w.now().children(g, None).unwrap_or_default();
        let ask = wire::parameters(std::slice::from_ref(&place));
        let placed = creator_asks(&w, (creator, 1), ask, 1);
        ran_to(&w, 100);
        assert_eq!(last_word(&placed), Ok(()), "the tray is placed");
        let now = w.now().children(g, None).unwrap_or_default();
        let tray = now.into_iter().find(|c| !before.contains(c));
        let tray = tray.expect("the tray");
        w.sent += 1;
        let look = intent_bytes(w1(), w.sent, "test:look_over", Some(tray), none());
        let look = sent_at(&w, 101, look);
        (w, tray, look)
    };
    let (w, _, look) = begun();
    let took = (1..200).find(|n| {
        ran_to(&w, 101 + n);
        !runs(&w.run).1.is_empty()
    });
    w.run.stop();
    assert_eq!(last_word(&look), Ok(()), "its thing left alone");
    let took = took.expect("the act ends");
    let mut told = Vec::new();
    for after in took - 6..=took + 2 {
        let (w, tray, look) = begun();
        ran_to(&w, 101 + after);
        let undone = creator_asks(&w, (creator, 2), undo(), 102 + after);
        ran_to(&w, 300);
        let mut undone = vec![last_word(&undone)];
        if undone[0].is_err() {
            let again = creator_asks(&w, (creator, 3), undo(), 301);
            ran_to(&w, 400);
            undone.push(last_word(&again));
        }
        let there = w.now().tree().handle(tray).is_some();
        let (started, ends, open) = runs(&w.run);
        w.run.stop();
        let look = last_word(&look);
        println!("#9728 undone {after} of {took} ticks in: {look:?}; {undone:?}; {ends:?}");
        told.push((after, look, undone, there, (started, ends.len(), open)));
    }
    let mut held = 0;
    for (after, look, undone, there, log) in told {
        assert_eq!(log, (1, 1, 0), "{after}: its end is in the log");
        assert!(
            !matches!(&look, Err((name, _)) if name == "node-missing"),
            "{after}: {look:?}"
        );
        assert_eq!((undone.last(), there), (Some(&Ok(())), false), "{after}");
        if let Err((name, _)) = &undone[0] {
            assert_eq!(name, "edit.stale", "{after}: {undone:?}");
            held += 1;
        }
    }
    assert!(held > 0, "an undo came in the tick the act ends in");
}
