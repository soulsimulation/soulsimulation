//! #8297: players who leave content's card table (`content/kinds/games/card_table.json`, read as written, as
//! `test:wheel`, its hand a `test:can`) without its `leave`, on a served world (lockstep, 50 ms a tick). Three Souls sit
//! in, each drawing a hand. One who stands up by the body's own rise (and walks off), or by taking a cup from the ground (a
//! form of another thing, which walks it there), leaves the table as its own `leave` would, in the tick it leaves its
//! seat: its hand is taken back and `turn` and `top` go to the next player, so those who stay play on. Two, or all, who
//! stand up in one tick leave no link with one who has gone. When the world refuses to write such a leave, every link is
//! still taken down.
//! `cargo test -p worldd --test acts table_leave -- --nocapture`.
use super::*;

/// The table's links, by the name each has in the entry.
const LINKS: [&str; 3] = [":player", ":turn", ":top"];

pub(super) fn member(k: usize) -> Id {
    id(720 + k as u64)
}

/// Who may edit the world of the table as shipped ([`Game::shipped`]).
fn creator() -> Id {
    id(99)
}

/// The Soul whose body member `k` is, in a world of Souls ([`Game::of_souls`]).
fn soul(k: usize) -> Id {
    id(830 + k as u64)
}

pub(super) fn table_at() -> Vec3 {
    Vec3::new(sofa_at().x, 0, sofa_at().z + 4_000_000)
}

/// #9210: a table hand nobody holds, on the ground off the table.
pub(super) fn loose_hand() -> Id {
    id(765)
}

/// #8934: a second card table of the same kind, 4 m west of the first ([`Game::two_tables`]).
pub(super) fn second_table() -> Id {
    id(760)
}

/// #9143: the conference's question stand, 5 m east of the table ([`Game::with_stand`]).
pub(super) fn question_stand() -> Id {
    id(790)
}

pub(super) fn stand_at() -> Vec3 {
    Vec3::new(table_at().x + 5_000_000, 0, table_at().z)
}

pub(super) fn second_at() -> Vec3 {
    Vec3::new(table_at().x - 4_000_000, 0, table_at().z)
}

/// Where each player starts, 2.5 m off the table.
pub(super) fn start_of(k: usize) -> Vec3 {
    let t = table_at();
    match k {
        0 => Vec3::new(t.x, 0, t.z - 2_500_000),
        1 => Vec3::new(t.x + 2_500_000, 0, t.z),
        _ => Vec3::new(t.x, 0, t.z + 2_500_000),
    }
}

/// The table's hands `body` holds (things of the can's kind), by id.
pub(super) fn held_by(r: &Replica, body: Id) -> Vec<Id> {
    let t = r.tree();
    let hand = fullname(CAN);
    t.children(t.handle(body).expect("the body"))
        .unwrap_or(&[])
        .iter()
        .filter_map(|c| t.node(*c))
        .filter(|n| n.kind().as_str() == hand)
        .map(|n| n.id())
        .collect()
}

pub(super) fn seated(r: &Replica, body: Id) -> bool {
    let t = r.tree();
    t.handle(body)
        .and_then(|h| t.node(h))
        .expect("the body")
        .parent()
        == Some(wheel())
}

/// Who holds the table's link `ty`, of the first three players.
pub(super) fn holders(r: &Replica, ty: &str) -> Vec<usize> {
    (0..3)
        .filter(|k| link_of(r, wheel(), ty, member(*k)).is_some())
        .collect()
}

/// An act: who, what, at what, with what.
pub(super) type Sent<'a> = (usize, &'a str, Option<Id>, BTreeMap<u64, Value>);

/// The events a subscriber was sent, each with the node its entry is written on, and every body that was in its
/// interest set at some tick ([`Game::views`]).
pub(super) type Seen = (Vec<(Id, String, BTreeMap<u64, Value>)>, BTreeSet<Id>);

/// What the view tier sends the Soul of each of `bodies` of the whole log in `store` ([`Game::views`]), once it was told
/// where each body of `born` started. `addressed`: also what is addressed to it wherever it is, as an activity's news is.
pub(super) fn sent_to_each(
    store: &Mem,
    born: &[(Id, Vec3)],
    bodies: &[Id],
    level: replica::views::Level,
    addressed: bool,
) -> Vec<Seen> {
    use worldd::views::subscription::{Hub, Request, Scope as Held};
    let part_of = |effects: Vec<Value>| {
        let v = Value::Map(BTreeMap::from([
            (
                1,
                Value::Bytes(Hash::of(Purpose::Fixture, b"9143-view").to_bytes()),
            ),
            (2, Value::Array(effects)),
        ]));
        Part::read(&encode(&v).unwrap()).expect("a part")
    };
    let mut hub = Hub::new();
    let born: Vec<Value> = born
        .iter()
        .enumerate()
        .map(|(k, (body, start))| {
            let (node, change) = create(*body, BODY, ground(), *start);
            Effect {
                envelope: Envelope {
                    sequence: k as u64,
                    at: 0,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience: Audience::Everyone,
                    node,
                },
                body: Body::Changes(vec![ChangeRec {
                    change,
                    rest: Rest::new(),
                }]),
                events: None,
                rest: Rest::new(),
            }
            .to_value()
        })
        .collect();
    hub.tick(&part_of(born)).expect("the bodies");
    let subs: Vec<usize> = bodies
        .iter()
        .map(|b| {
            hub.subscribe_as(
                Request {
                    scopes: vec![Held::Follow(*b)],
                    level,
                    budget: 100_000_000,
                },
                BTreeSet::from([*b]),
            )
            .expect("subscribed")
        })
        .collect();
    let mut out: Vec<Seen> = vec![(Vec::new(), BTreeSet::new()); bodies.len()];
    for rec in recover(&store.0.lock().unwrap().bytes).unwrap().records {
        if sim::recorder::is_input(&rec) {
            continue;
        }
        hub.tick(&Part::read(&rec).unwrap()).expect("a part");
        for (k, sub) in subs.iter().enumerate() {
            out[k]
                .1
                .extend(hub.interest(*sub).into_iter().flatten().copied());
            for o in hub.drain(*sub) {
                let Value::Map(mut item) = decode(&o.bytes).unwrap().value else {
                    continue;
                };
                // One near it, or one addressed to it, whose entry is bytes.
                let e = match (item.remove(&1), item.remove(&2)) {
                    (Some(Value::Uint(1)), Some(e)) => e,
                    (Some(Value::Uint(9)), Some(Value::Bytes(b))) if addressed => {
                        decode(&b).unwrap().value
                    }
                    _ => continue,
                };
                // The entry, read as a part of one reads it.
                let p = part_of(vec![e]);
                for e in &p.effects {
                    for ev in e.events.iter().flatten() {
                        out[k].0.push((
                            e.envelope.node,
                            ev.name.as_str().to_owned(),
                            ev.fields.clone(),
                        ));
                    }
                }
            }
        }
    }
    out
}

/// #8136: each end (`souls:activity-ended`) about `thing` that the Soul of each body of `born` is sent: why.
pub(crate) fn ends_sent(store: &Mem, born: &[(Id, Vec3)], thing: Id) -> Vec<Vec<Value>> {
    let bodies: Vec<Id> = born.iter().map(|(b, _)| *b).collect();
    sent_to_each(store, born, &bodies, replica::views::Level::Full, true)
        .into_iter()
        .map(|(events, _)| {
            (events.into_iter())
                .filter(|(_, name, f)| {
                    name == "souls:activity-ended" && f.get(&1) == Some(&thing.to_value())
                })
                .filter_map(|(_, _, f)| f.get(&2).cloned())
                .collect()
        })
        .collect()
}

/// The table's world, its three players seated.
pub(super) struct Game {
    pub(super) world: answers::World,
    initial: Replica,
    pub(super) store: Mem,
    seq: Vec<u64>,
    t: i64,
    /// Where each player stands as built, and whether the world has the closed locker ([`Game::standing`]).
    pub(super) starts: Vec<Vec3>,
    locker: bool,
    /// What else stands in the world.
    more: More,
    /// Where it saves itself, if it does ([`Game::saving`]).
    saves: Option<std::path::PathBuf>,
}

/// What stands beside the table.
#[derive(Clone, Copy, PartialEq, Eq)]
enum More {
    /// #9298: nothing, and the table and its hand have only the forms content gives them.
    Shipped,
    Nothing,
    /// #8934: a second table ([`Game::two_tables`]).
    Table,
    /// #9214: content's band ([`Game::band`]).
    Band,
    /// #9143: content's question stand ([`Game::with_stand`]).
    Stand,
    /// #9214: content's bed ([`Game::with_bed`]).
    Bed,
    /// #8122: nothing, and the table is a ballot too ([`Game::ballot`]).
    Ballot,
    /// #9214: one thing of content's with places of its own ([`Game::with_one`]).
    One(One),
    /// #9211: one, and a second of its kind near it ([`Game::with_two`]).
    Two(One),
    /// #9211: one, of a kind the world's own log defines ([`Game::with_stored`]).
    Stored(One),
    /// Nothing, and each member is the body of a Soul of its own, which can leave the world ([`Game::of_souls`]).
    Souls,
    /// #12224: one, and each member is the body of a Soul of its own ([`Game::with_one_of_souls`]).
    OneOfSouls(One),
}

impl More {
    /// The one the test names, read as `test:circle`.
    fn one(self) -> Option<One> {
        match self {
            More::One(one) | More::Two(one) | More::OneOfSouls(one) => Some(one),
            _ => None,
        }
    }

    /// Whether each member is the body of a Soul of its own.
    fn souls(self) -> bool {
        matches!(self, More::Souls | More::OneOfSouls(_))
    }
}

/// #9214: an entry of content's, read as written but for the words swapped, and its places by slot: each at its point
/// in the thing's frame, with the stand point it is taken from, all in mm.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct One {
    pub(super) entry: &'static str,
    pub(super) kind: &'static str,
    pub(super) swaps: &'static [(&'static str, &'static str)],
    /// The slot, its point and its stand point (x and z).
    pub(super) places: &'static [(u64, [i64; 3], [i64; 2])],
}

impl One {
    /// The entry as the test world reads it, as `test:circle`.
    fn read(&self) -> Json {
        let named = self
            .entry
            .replace(&format!("\"{}\"", self.kind), "\"test:circle\"");
        let read = self.swaps.iter().fold(named, |e, (was, is)| {
            assert!(e.contains(was), "{} says {was}", self.kind);
            e.replace(was, is)
        });
        parse(&read).unwrap()
    }
}

/// #9214: content's band (`content/kinds/music/band.json`, read as written, as `test:circle`), its players' two
/// places slots 1 and 2, its leader's slot 3; the table's seats are its listeners'. It stands off the table's middle, so
/// no two seats are as near it.
pub(super) fn band() -> Id {
    id(770)
}

pub(super) fn band_at() -> Vec3 {
    Vec3::new(table_at().x - 6_000_000, 0, table_at().z - 1_500_000)
}

/// #9211: the second of the kind that stands in [`band`]'s place, 2 m from it ([`Game::with_two`]).
pub(super) fn second_band() -> Id {
    id(771)
}

/// #9211: [`band`] as a thing of `one`'s kind by the name `yard:<its own>`, and the definition of that kind as a world
/// holds one a creator made: a node with the kind's record, which no check of a new definition is asked about.
fn stored(one: One, on: Id) -> [(Id, Change); 2] {
    use replica::kinds::defined;
    let named = one.kind.replace("eden:", "yard:");
    let entry = one.entry.replace(one.kind, &named);
    let read = defined::read(entry.as_bytes(), &|_| false).expect("a record a world holds");
    let mut made = [
        create(id(772), CIRCLE, zone_place(), Vec3::ZERO),
        create(band(), CIRCLE, on, band_at()),
    ];
    let [
        (_, Change::Create { kind, fields, .. }),
        (_, Change::Create { kind: its, .. }),
    ] = &mut made
    else {
        unreachable!()
    };
    *kind = name(&defined::kind().0);
    *fields = BTreeMap::from([
        (defined::NAME, Value::Text(name(&read.full))),
        (defined::ENTRY, Value::Bytes(read.bytes)),
    ]);
    *its = name(&read.full);
    made
}

/// #8941: a closed container whose owners alone see into it ([`Game::standing`]).
pub(super) const LOCKER: &str = "test:locker";
static OWNERS: [usize; 3] = [0, 1, 2];
/// The closed node of a [`Shut`] world and the players who own it, if any.
type Closing = Option<(Id, &'static [usize])>;

/// #8941: what of [`Game::standing`]'s world is a closed container ([`LOCKER`]), and which players own it (see into it).
#[derive(Clone, Copy)]
pub(super) enum Shut {
    /// Nothing.
    Open,
    /// The open ground and all on it but the table are in a locker player `k` owns: the others may not see it, so it
    /// and any other are kept from each other.
    GroundIn(usize),
    /// The ground itself is a locker those players own; the table stands outside it.
    GroundIs(&'static [usize]),
    /// The sofa itself is a locker player `k` owns, on the open ground.
    SofaIs(usize),
    /// #9344: nothing, and the ground is a private house of player `k`, its table and sofa open to all.
    House(usize),
    /// #9143: the question stand stands in a locker those players own, on the open ground.
    StandIn(&'static [usize]),
}
pub(super) fn locker() -> Id {
    id(750)
}

/// #9210: `sit_and_count`, a form only these tests' table has: its `sit_in`, which also counts a card onto the pile, so
/// the world holds the whole table for it from the walk on (as it did for content's `sit_in` while that dealt a hand).
fn sit_and_count() -> String {
    r#"    "sit_and_count": {
      "who": "anyone", "starts": "act",
      "takes": { "seat": { "type": "slot", "select": { "of": "free_slots", "in": "this", "anchor": "me", "order": "nearest", "rank": 1 } } },
      "needs": [{ "need": "unlinked", "link": "player", "end": "actor" }, { "need": "slot_free", "slot": { "arg": "seat" } }],
      "steps": [{ "step": "walk_to", "point": { "arg": "seat" } }, { "step": "sit", "slot": { "arg": "seat" } }],
      "effects": [
        { "change": "link", "link": "player", "from": "actor", "event": "joined_the_game" },
        { "change": "reparent", "what": "actor", "into": { "arg": "seat" }, "event": "sat_down" },
        { "change": "set", "field": "pile", "by": 1, "event": "counted" }
      ]
    },
"#
    .to_owned()
}

/// #9214: forms only these tests' table has. `sit_if_clear` seats the actor and needs nobody's card on top;
/// `sit_on_top` seats it and puts it on top, as a seat's form that takes nothing else of the table; `clear_away` takes
/// the table out of the world; `tidy_up` sets the pile after 15 s where the actor stands, and needs nobody's card on
/// top; `leave_if_clear` is a leave with that need. `keep_shuffling` is a move that repeats for a minute, as a dance does.
/// `keep_tally` ties the actor by a link it keeps only while near ([`TALLIER`]), and `drop_tally` is that link's leave.
fn walkers_forms() -> String {
    let sit = |name: &str, need: &str, link: &str| {
        format!(
            r#"    "{name}": {{
      "who": "anyone", "starts": "act",
      "takes": {{ "seat": {{ "type": "slot", "select": {{ "of": "free_slots", "in": "this", "anchor": "me", "order": "nearest", "rank": 1 }} }} }},
      "needs": [{need}{{ "need": "slot_free", "slot": {{ "arg": "seat" }} }}],
      "steps": [{{ "step": "walk_to", "point": {{ "arg": "seat" }} }}, {{ "step": "sit", "slot": {{ "arg": "seat" }} }}],
      "effects": [
        {{ "change": "link", "link": "{link}", "from": "actor", "event": "joined_the_game" }},
        {{ "change": "reparent", "what": "actor", "into": {{ "arg": "seat" }}, "event": "sat_down" }}
      ]
    }},
"#
        )
    };
    let clear = r#"{ "need": "unlinked", "link": "top" }, "#;
    let away = r#"    "clear_away": {
      "who": "anyone", "starts": "act", "needs": [], "steps": [],
      "effects": [{ "change": "remove", "what": "this", "event": "cleared_away" }]
    },
"#;
    let tidy = format!(
        r#"    "tidy_up": {{
      "who": "anyone", "starts": "act", "needs": [{}],
      "steps": [{{ "step": "wait", "us": 15000000 }}],
      "effects": [{{ "change": "set", "field": "pile", "to": 1, "event": "tidied_up" }}]
    }},
    "leave_if_clear": {{
      "who": {{ "link": "player" }}, "starts": "act", "needs": [{}],
      "steps": [{{ "step": "rise" }}],
      "effects": [
        {{ "change": "unlink", "link": "player", "from": "actor", "event": "left_the_game" }},
        {{ "change": "reparent", "what": "actor", "into": "here", "event": "stood_up" }}
      ]
    }},
"#,
        clear.trim_end_matches(", "),
        clear.trim_end_matches(", ")
    );
    let on = r#"    "keep_shuffling": {
      "who": "anyone", "starts": "act", "needs": [], "steps": [{ "step": "move", "move": "play_card", "for_s": 60 }],
      "effects": [{ "change": "set", "field": "pile", "to": 1, "event": "shuffled" }]
    },
    "keep_tally": {
      "who": "anyone", "starts": "act", "needs": [{ "need": "unlinked", "link": "tallier" }], "steps": [],
      "effects": [
        { "change": "link", "link": "tallier", "from": "actor", "event": "took_up_the_tally" },
        { "change": "set", "field": "pile", "to": 2, "event": "tallied" }
      ]
    },
    "drop_tally": {
      "who": { "link": "tallier" }, "starts": "act", "needs": [], "steps": [],
      "effects": [
        { "change": "set", "field": "pile", "to": 0, "event": "tally_cleared" },
        { "change": "unlink", "link": "tallier", "from": "actor", "event": "dropped_the_tally" }
      ]
    },
"#;
    [
        tidy,
        on.to_owned(),
        sit("sit_if_clear", clear, "player"),
        sit("sit_on_top", "", "top"),
        away.to_owned(),
    ]
    .concat()
}

/// The link of `keep_tally` ([`walkers_forms`]).
const TALLIER: &str = r#"  "links": {
    "tallier": {"n": 9, "from": "soul", "most": 1, "within_mm": 8000, "audience": {"rule": "everyone"}},
"#;

/// The table's world on `store`'s log, from `initial`, its players standing at `starts` as built, with the closed
/// locker's entry when `locker`, and checkpoints in `saves`.
fn opened(
    initial: &Replica,
    store: &Mem,
    starts: &[Vec3],
    locker: bool,
    more: More,
    saves: Option<&std::path::Path>,
) -> answers::World {
    const STAND: &str =
        include_str!("../../../../../content/kinds/conference/conference_question.json");
    const TABLE: &str = include_str!("../../../../../content/kinds/games/card_table.json");
    const HAND: &str = include_str!("../../../../../content/kinds/games/table_hand.json");
    const BAND: &str = include_str!("../../../../../content/kinds/music/band.json");
    const BED: &str = include_str!("../../../../../content/kinds/rest/bed.json");
    // #8122: the ballot's count, its owner's alone to read, and its vote.
    const VOTES: &str = r#"  "state": {
    "votes": {"n": 40, "type": "int", "unit": "count", "default": 0, "min": 0, "max": 9, "audience": {"rule": "owner"}},
"#;
    const VOTE: &str = r#"    "vote": { "who": "anyone", "starts": "act", "needs": [], "steps": [],
      "effects": [{ "change": "set", "field": "votes", "by": 1, "event": "voted" }] },
"#;
    let at = table_at();
    let hand = fullname(CAN);
    let table = parse(
        &TABLE
            .replace("\"eden:card_table\"", "\"test:wheel\"")
            .replace(
                "\"create\", \"kind\": \"eden:table_hand\"",
                &format!("\"create\", \"kind\": \"{hand}\""),
            )
            .replace("\"eden:table_hand\"", "\"test:can\"")
            .replace(
                "  \"state\": {\n",
                match more {
                    More::Ballot => VOTES,
                    _ => "  \"state\": {\n",
                },
            )
            .replace(
                "  \"links\": {\n",
                match more {
                    More::Shipped => "  \"links\": {\n",
                    _ => TALLIER,
                },
            )
            .replace(
                "    \"draw_a_hand\": {",
                &match more {
                    More::Shipped => "    \"draw_a_hand\": {".to_owned(),
                    _ => format!(
                        "{}{}{}    \"draw_a_hand\": {{",
                        if more == More::Ballot { VOTE } else { "" },
                        sit_and_count(),
                        walkers_forms()
                    ),
                },
            ),
    )
    .unwrap();
    // #9210: the hand with a take in no steps, a form only these tests' hand has.
    const TAKEN: &str = r#""forms": { "pick_it_up": { "who": "anyone", "starts": "act", "needs": [{ "need": "hand", "free": true }], "steps": [],
      "effects": [{ "change": "reparent", "what": "this", "into": "actor_hand", "event": "picked_up" }] } }"#;
    let held = parse(
        &HAND.replace("\"eden:table_hand\"", "\"test:can\"").replace(
            "\"forms\": {}",
            match more {
                More::Shipped => "\"forms\": {}",
                _ => TAKEN,
            },
        ),
    )
    .unwrap();
    let Json::Obj(mut rules) = entries() else {
        unreachable!()
    };
    // #9143: content's question stand, read as written, as `test:planter`.
    let asked = parse(&STAND.replace("\"eden:conference_question\"", "\"test:planter\"")).unwrap();
    for (kind, e) in &mut rules {
        if kind == PLANTER && more == More::Stand {
            *e = asked.clone();
        } else if kind == WHEEL {
            *e = table.clone();
        } else if kind == CAN {
            *e = held.clone();
        } else if kind == CIRCLE && more == More::Band {
            *e = parse(&BAND.replace("\"eden:band\"", "\"test:circle\"")).unwrap();
        } else if kind == CIRCLE && more == More::Bed {
            *e = parse(&BED.replace("\"eden:bed\"", "\"test:circle\"")).unwrap();
        } else if kind == CIRCLE
            && let Some(one) = more.one()
        {
            *e = one.read();
        }
    }
    // The table's `create` names the hand by its full name; all else in an entry names a kind plainly.
    rules.push((hand, held));
    // #10388: what the shared meal's cook and its diners take with their places.
    const LADLE: &str = include_str!("../../../../../content/kinds/food/ladle.json");
    rules.push((fullname("eden:ladle"), parse(LADLE).unwrap()));
    const SPOON: &str = include_str!("../../../../../content/kinds/food/spoon.json");
    rules.push((fullname("eden:spoon"), parse(SPOON).unwrap()));
    // #12207: and what a toast's guests take with their role.
    const GLASS: &str = include_str!("../../../../../content/kinds/kitchen/glass.json");
    rules.push((fullname("eden:glass"), parse(GLASS).unwrap()));
    // #12224: what a band's player takes from beside the stand.
    const GUITAR: &str = include_str!("../../../../../content/kinds/music/band_guitar.json");
    rules.push((fullname("eden:band_guitar"), parse(GUITAR).unwrap()));
    if locker {
        const SHUT: &str = r#"{ "format": "souls-entry/1", "kind": "test:locker", "owner": "thing",
                  "closed": { "audience": { "rule": "owner" }, "fields": [] },
                  "geometry": { "bounds_mm": [1600, 1800, 1000] } }"#;
        // #9211: with a shelf a thing is put on, where the test's own things are shut away.
        const SHELF: &str = r#""points": { "front": { "role": "stand", "at_mm": [0, 0, 900], "yaw_mdeg": 180000 } },
                  "slots": { "shelf": { "admits": "thing", "most": 1, "at_mm": [0, 1000, 0], "stand": "front" } },
                  "closed""#;
        let entry = match more {
            More::Two(_) => SHUT.replacen("\"closed\"", SHELF, 1),
            _ => SHUT.to_owned(),
        };
        rules.push((LOCKER.to_owned(), parse(&entry).unwrap()));
    }
    let souls: Vec<Id> = (0..starts.len()).map(soul).collect();
    let starts = starts.to_vec();
    let mut cfg = Config::new(LINEAGE, 1);
    cfg.lockstep = true;
    cfg.checkpoints = saves.map(|d| (d.to_path_buf(), 4_096));
    cfg.bodies = Some(Box::new(move |_: &worldd::bodies::Placed| {
        let (town, ground) = town();
        let frame = Frame {
            node: ground,
            slot: None,
        };
        let mut placed = Vec::new();
        for (k, at) in starts.iter().enumerate() {
            placed.push(town.surfaces[&ground].place(member(k), frame, *at, Quat::IDENTITY)?);
        }
        let mut b = Bodies::new(town, 50_000)?;
        for p in placed {
            b.add_body(humanoid(), p)?;
        }
        // The table's four seats (north, east, south, west: slots 1 to 4), as a served world registers them; the second
        // table's too, when there is one.
        let tables = [(wheel(), at), (second_table(), second_at())];
        for ((thing, at), (slot, dx, dz)) in tables[..if more == More::Table { 2 } else { 1 }]
            .iter()
            .flat_map(|t| {
                [
                    (1, 0, -620_000),
                    (2, 620_000, 0),
                    (3, 0, 620_000),
                    (4, -620_000, 0),
                ]
                .map(|s| (*t, s))
            })
        {
            b.add_place(sim::slots::PlaceAt {
                thing,
                place: replica::moves::Place {
                    slot,
                    height: 460_000,
                    stand: [0, 640_000],
                },
                point: Vec3::new(at.x + dx, 460_000, at.z + dz),
                facing: Quat::IDENTITY,
                floor: ground,
                more: Vec::new(),
                turns: Vec::new(),
                yaw: 0,
            })?;
        }
        // #9143: the question stand's standing place, 150 mm behind its `front` stand point.
        if more == More::Stand {
            let at = stand_at();
            b.add_place(sim::slots::PlaceAt {
                thing: question_stand(),
                place: replica::moves::Place {
                    slot: 1,
                    height: 0,
                    stand: [0, 150_000],
                },
                point: Vec3::new(at.x, 0, at.z + 750_000),
                facing: Quat::IDENTITY,
                floor: ground,
                more: Vec::new(),
                turns: Vec::new(),
                yaw: 0,
            })?;
        }
        if more == More::Band {
            let at = band_at();
            for (slot, dx, dz) in [
                (1, -150_000, 750_000),
                (2, -600_000, -1_500_000),
                (3, 0, -500_000),
            ] {
                b.add_place(sim::slots::PlaceAt {
                    thing: band(),
                    place: replica::moves::Place {
                        slot,
                        height: 0,
                        stand: [0, 0],
                    },
                    point: Vec3::new(at.x + dx, 0, at.z + dz),
                    facing: Quat::IDENTITY,
                    floor: ground,
                    more: Vec::new(),
                    turns: Vec::new(),
                    yaw: 0,
                })?;
            }
        }
        // #9214: the bed's two sides (slots 1 and 2), each got into from beside it.
        if more == More::Bed {
            for (slot, side) in [(1, -1), (2, 1)] {
                let at = band_at();
                b.add_place(sim::slots::PlaceAt {
                    thing: band(),
                    place: replica::moves::Place {
                        slot,
                        height: 500_000,
                        stand: [side * 675_000, 0],
                    },
                    point: Vec3::new(at.x + side * 360_000, 500_000, at.z - 100_000),
                    facing: Quat::IDENTITY,
                    floor: ground,
                    more: Vec::new(),
                    turns: Vec::new(),
                    yaw: 0,
                })?;
            }
        }
        if let Some(one) = more.one() {
            let at = band_at();
            for &(slot, [x, y, z], stand) in one.places {
                b.add_place(sim::slots::PlaceAt {
                    thing: band(),
                    place: replica::moves::Place {
                        slot,
                        height: y * 1_000,
                        stand: [(stand[0] - x) * 1_000, (stand[1] - z) * 1_000],
                    },
                    point: Vec3::new(at.x + x * 1_000, y * 1_000, at.z + z * 1_000),
                    facing: Quat::IDENTITY,
                    floor: ground,
                    more: Vec::new(),
                    turns: Vec::new(),
                    yaw: 0,
                })?;
            }
        }
        // The sofa's two places, 4 m south of the table, for a bare sit (#8853).
        for p in sofa_places(ground) {
            b.add_place(p)?;
        }
        // #9211: a Soul that does nothing for a minute here is asleep two or three minutes later.
        if let More::Two(_) = more {
            let s = replica::time::MICROS_PER_SECOND;
            let soon = skills::wind_down::Knobs {
                wander: 60 * s,
                zombie: 20 * s,
                leg_min: 4 * s,
                leg_max: 6 * s,
                bound: 90 * s,
                ..skills::wind_down::KNOBS
            };
            b.wind.set_knobs(soon, 0);
        }
        Ok(b)
    }));
    let mut trees = tree_rules();
    if more.souls() {
        trees.souls.extend(souls);
        cfg.join = Some(answers::Join {
            entry: (ground(), table_at()),
            family: humanoid(),
            kind: name(&fullname(WALKER)),
            per_tick: 8,
        });
    }
    if more == More::Shipped {
        cfg.edits = Some(replica::edit::World {
            creator: creator(),
            kinds: tree_rules().kinds,
        });
    }
    cfg.engine = Some((trees, Vec::new()));
    // #9143: the stand's world, and that of one thing and its Souls, takes a Soul whose client is away 1 s as gone, once
    // a test tells it who is here (a world nobody tells takes nobody out).
    if matches!(more, More::Stand | More::OneOfSouls(_)) {
        cfg.gone_after = 1_000_000;
    }
    answers::start(
        initial.frozen(),
        Rules {
            kinds: Json::Obj(rules).into(),
            moves: Json::Obj(Vec::new()),
        },
        store.clone(),
        cfg,
    )
    .expect("the world starts")
}

/// The words an answer `f` carries with its refusal.
fn words_of(f: &[u8]) -> String {
    let Ok(Value::Map(m)) = decode(f).map(|d| d.value) else {
        return String::new();
    };
    match m.get(&2) {
        Some(Value::Map(a)) => match a.get(&8) {
            Some(Value::Bytes(b)) => String::from_utf8_lossy(b).into_owned(),
            _ => String::new(),
        },
        _ => String::new(),
    }
}

impl Game {
    /// With `private_top`, the first player's card is on top from the start by a link in an audience of its own: the
    /// table's `leave` passes it on in an entry for everyone, which the world refuses (`audience-mismatch`).
    pub(super) fn new(private_top: bool) -> Game {
        let mut game = Game::empty(private_top);
        for k in 0..3 {
            game.sit(k, 200);
        }
        let r = game.now();
        for k in 0..3 {
            assert!(seated(&r, member(k)), "{k} sits at the table");
            assert_eq!(held_by(&r, member(k)).len(), 1, "{k} holds its hand");
        }
        game
    }

    /// The table with nobody at it yet, the three standing off it.
    pub(super) fn empty(private_top: bool) -> Game {
        Game::holding(private_top, BTreeMap::new())
    }

    /// [`Game::empty`], the table's fields as built `fields` (none: its defaults).
    pub(super) fn holding(private_top: bool, fields: BTreeMap<u64, Value>) -> Game {
        Game::built(
            private_top,
            fields,
            vec![start_of(0), start_of(1), start_of(2)],
            Shut::Open,
            More::Nothing,
        )
    }

    /// #8934: [`Game::holding`] with a second table of the kind, as built (a full pack), 4 m west ([`second_table`]).
    pub(super) fn two_tables(fields: BTreeMap<u64, Value>) -> Game {
        Game::built(
            false,
            fields,
            vec![start_of(0), start_of(1), start_of(2)],
            Shut::Open,
            More::Table,
        )
    }

    /// #8941: the table with nobody at it, each player standing at `starts` as built, and what is closed ([`Shut`]).
    pub(super) fn standing(starts: [Vec3; 3], shut: Shut) -> Game {
        Game::built(false, BTreeMap::new(), starts.to_vec(), shut, More::Nothing)
    }

    /// #9210: the table with nobody at it, as many players as `starts` has standing there as built, all open.
    pub(super) fn from(starts: Vec<Vec3>) -> Game {
        Game::built(false, BTreeMap::new(), starts, Shut::Open, More::Nothing)
    }

    /// #8122: [`Game::holding`], and anyone may `vote` at the table, counted where only its owner may read it.
    pub(super) fn ballot() -> Game {
        let starts = vec![start_of(0), start_of(1), start_of(2)];
        Game::built(false, BTreeMap::new(), starts, Shut::Open, More::Ballot)
    }

    /// #9298: [`Game::new`] at the table as shipped: content's entries under these tests' names, with no form added.
    pub(super) fn shipped() -> Game {
        let starts = vec![start_of(0), start_of(1), start_of(2)];
        let mut game = Game::built(false, BTreeMap::new(), starts, Shut::Open, More::Shipped);
        for k in 0..3 {
            game.sit(k, 200);
        }
        game
    }

    /// #9214: [`Game::from`] with content's band beside the table ([`band`]).
    pub(super) fn band(starts: Vec<Vec3>) -> Game {
        Game::built(false, BTreeMap::new(), starts, Shut::Open, More::Band)
    }

    /// #9214: [`Game::from`] with content's bed where the band would be, read as written, as `test:circle`.
    pub(super) fn with_bed(starts: Vec<Vec3>) -> Game {
        Game::built(false, BTreeMap::new(), starts, Shut::Open, More::Bed)
    }

    /// #9214: [`Game::from`] with `one` where the band would be ([`band`]).
    pub(super) fn with_one(one: One, starts: Vec<Vec3>) -> Game {
        Game::built(false, BTreeMap::new(), starts, Shut::Open, More::One(one))
    }

    /// #12224: [`Game::with_one`], each member the body of a Soul of its own ([`soul`]): it can leave the world for good, and
    /// its client can go away ([`Game::away`]).
    pub(super) fn with_one_of_souls(one: One, starts: Vec<Vec3>) -> Game {
        let more = More::OneOfSouls(one);
        Game::built(false, BTreeMap::new(), starts, Shut::Open, more)
    }

    /// #12224: the world is told that every member's client is here but `k`'s, and run `ticks` on.
    pub(super) fn away(&mut self, k: usize, ticks: i64) {
        let rows = (0..self.starts.len()).map(|n| (self.actor(n), n != k));
        let report = answers::Event::Presence(1, rows.collect(), true);
        self.world.events.send(report).unwrap();
        self.t += ticks;
        let _ = ran(&self.world, self.t);
    }

    /// #9211: [`Game::with_one`], and a thing ([`question_stand`]) in a closed container the players `owners` own.
    pub(super) fn with_one_shut(one: One, starts: Vec<Vec3>, owners: &'static [usize]) -> Game {
        let shut = Shut::StandIn(owners);
        Game::built(false, BTreeMap::new(), starts, shut, More::One(one))
    }

    /// #9211: [`Game::with_one`] with a second of its kind ([`second_band`]), and a closed container with a shelf the
    /// players `owners` own; a Soul that does nothing for a minute winds down.
    pub(super) fn with_two(one: One, starts: Vec<Vec3>, owners: &'static [usize]) -> Game {
        Game::built(
            false,
            BTreeMap::new(),
            starts,
            Shut::StandIn(owners),
            More::Two(one),
        )
    }

    /// #9211: [`Game::with_one`], `one` of a kind the world's own log defines, as a creator's is ([`stored`]).
    pub(super) fn with_stored(one: One, starts: Vec<Vec3>) -> Game {
        Game::built(
            false,
            BTreeMap::new(),
            starts,
            Shut::Open,
            More::Stored(one),
        )
    }

    /// [`Game::from`], each member the body of a Soul of its own ([`soul`]), as a joined Soul's is: it can leave the world
    /// for good (`life:leave`).
    pub(super) fn of_souls(starts: Vec<Vec3>) -> Game {
        Game::built(false, BTreeMap::new(), starts, Shut::Open, More::Souls)
    }

    /// [`Game::of_souls`] in a world an engine before #10978 saved: a Soul that has left it for good still holds
    /// `keep_tally`'s link at the table, whose count is as that act set it.
    pub(super) fn with_a_link_left(starts: Vec<Vec3>) -> Game {
        let mut g = Game::built(
            false,
            BTreeMap::from([(30, Value::Uint(2))]),
            starts,
            Shut::Open,
            More::Souls,
        );
        let left = (id(741), "test:tallier", soul(9));
        write_link(&mut g.initial, left, Audience::Everyone);
        g.afresh()
    }

    /// #11331: [`Game::of_souls`] in a world saved while the first two players were each at the table in an act, begun so
    /// long before that its log no longer tells of it: only their links are left.
    pub(super) fn with_acts_left(starts: Vec<Vec3>) -> Game {
        let mut g = Game::of_souls(starts);
        for k in 0..2 {
            let ty = ["souls:reserves", "souls:moves-at"][k];
            let left = (id(741 + k as u64), ty, member(k));
            write_link(&mut g.initial, left, Audience::Everyone);
        }
        g.afresh()
    }

    /// The world, saving itself in `dir` (a checkpoint each 4 KiB of its log): started again, it reads its log from the
    /// newest one on.
    pub(super) fn saving(mut self, dir: std::path::PathBuf) -> Game {
        self.saves = Some(dir);
        self.afresh()
    }

    /// The world stopped, and opened again on what it holds as built and an empty log.
    fn afresh(mut self) -> Game {
        self.world.stop();
        self.store = Mem::with(Vec::new());
        let saves = self.saves.as_deref();
        self.world = opened(
            &self.initial,
            &self.store,
            &self.starts,
            self.locker,
            self.more,
            saves,
        );
        self
    }

    /// Every change the log holds, in order.
    pub(super) fn changes(&self) -> Vec<Change> {
        let log = recover(&self.store.0.lock().unwrap().bytes).unwrap();
        let told = log
            .records
            .iter()
            .filter(|rec| !sim::recorder::is_input(rec));
        told.flat_map(|rec| Part::read(rec).unwrap().effects)
            .flat_map(|e| e.changes().to_vec())
            .map(|c| c.change)
            .collect()
    }

    /// The record of the log its newest checkpoint stands at, and how many the log has.
    pub(super) fn saved(&self) -> (usize, usize) {
        let names = (self.saves.iter()).flat_map(|d| std::fs::read_dir(d).unwrap().flatten());
        let at = names.filter_map(|f| f.file_name().to_str()?.strip_prefix("ckpt-")?.parse().ok());
        let log = recover(&self.store.0.lock().unwrap().bytes).unwrap();
        (at.max().unwrap_or(0), log.records.len())
    }

    /// Who acts for member `k`: its Soul, where it has one ([`Game::of_souls`]).
    fn actor(&self, k: usize) -> Id {
        match self.more.souls() {
            true => soul(k),
            false => member(k),
        }
    }

    /// #9143: [`Game::from`] with the conference's question stand 5 m east of the table ([`question_stand`]).
    pub(super) fn with_stand(starts: Vec<Vec3>) -> Game {
        Game::built(false, BTreeMap::new(), starts, Shut::Open, More::Stand)
    }

    /// #9143: [`Game::with_stand`], the stand in a closed container the first three players own.
    pub(super) fn with_stand_shut(starts: Vec<Vec3>) -> Game {
        Game::built(
            false,
            BTreeMap::new(),
            starts,
            Shut::StandIn(&OWNERS),
            More::Stand,
        )
    }

    fn built(
        private_top: bool,
        fields: BTreeMap<u64, Value>,
        starts: Vec<Vec3>,
        shut: Shut,
        more: More,
    ) -> Game {
        let at = table_at();
        let g = ground();
        // The closed node and who owns it (an owner link each).
        let (mut built, closed): (Vec<(Id, Change)>, Closing) = match shut {
            Shut::Open => (vec![create(g, OPEN_GROUND, zone_place(), Vec3::ZERO)], None),
            Shut::House(k) => {
                let mut house = create(g, OPEN_GROUND, zone_place(), Vec3::ZERO);
                if let Change::Create { fields, .. } = &mut house.1 {
                    fields.extend(crate::marks(member(k), 2));
                }
                (vec![house], None)
            }
            Shut::GroundIn(k) => (
                vec![
                    create(locker(), LOCKER, zone_place(), Vec3::ZERO),
                    create(g, OPEN_GROUND, locker(), Vec3::ZERO),
                ],
                Some((locker(), &OWNERS[k..=k])),
            ),
            Shut::GroundIs(ks) => (
                vec![create(g, LOCKER, zone_place(), Vec3::ZERO)],
                Some((g, ks)),
            ),
            Shut::SofaIs(k) => (
                vec![
                    create(g, OPEN_GROUND, zone_place(), Vec3::ZERO),
                    create(sofa(), LOCKER, g, sofa_at()),
                ],
                Some((sofa(), &OWNERS[k..=k])),
            ),
            Shut::StandIn(ks) => (
                vec![
                    create(g, OPEN_GROUND, zone_place(), Vec3::ZERO),
                    create(locker(), LOCKER, g, stand_at()),
                ],
                Some((locker(), ks)),
            ),
        };
        // A table in a closed container takes nobody (`place-out-of-sight`): with the ground closed it stands outside
        // it, on the zone's place over the ground (both at the origin, so at the same point).
        let on = match shut {
            Shut::GroundIn(_) | Shut::GroundIs(_) => zone_place(),
            Shut::Open | Shut::House(_) | Shut::SofaIs(_) | Shut::StandIn(_) => g,
        };
        built.push(create(wheel(), WHEEL, on, at));
        if let Some((_, Change::Create { fields: f, .. })) = built.last_mut() {
            *f = fields;
            if let Shut::House(k) = shut {
                f.extend(crate::marks(member(k), 1));
            }
        }
        match more {
            More::Nothing | More::Shipped | More::Ballot | More::Souls => {}
            More::Table => built.push(create(second_table(), WHEEL, on, second_at())),
            More::Band | More::Bed | More::One(_) | More::OneOfSouls(_) => {
                built.push(create(band(), CIRCLE, on, band_at()));
            }
            More::Two(_) => {
                let at = band_at();
                built.push(create(band(), CIRCLE, on, at));
                let near = Vec3::new(at.x, 0, at.z - 2_000_000);
                built.push(create(second_band(), CIRCLE, on, near));
            }
            More::Stored(one) => built.extend(stored(one, on)),
            More::Stand => built.push(match shut {
                Shut::StandIn(_) => create(question_stand(), PLANTER, locker(), Vec3::ZERO),
                _ => create(question_stand(), PLANTER, on, stand_at()),
            }),
        }
        // #9211: beside one thing of a test's own, a thing in the closed container.
        if let (More::One(_), Shut::StandIn(_)) = (more, shut) {
            built.push(create(question_stand(), PLANTER, locker(), Vec3::ZERO));
        }
        for (k, at) in starts.iter().enumerate() {
            // The band's are Souls' bodies, which a line may be said to by name (#12088).
            let kind = if more == More::Band { BODY } else { WALKER };
            built.push(create(member(k), kind, g, *at));
        }
        if more.souls() {
            built.extend((0..starts.len()).map(|k| {
                let body_of = Change::Link {
                    link: id(840 + k as u64),
                    ty: name("souls:body-of"),
                    ends: [member(k), soul(k)],
                    owner: replica::world_model::End::First,
                    audience: Audience::Everyone,
                };
                (member(k), body_of)
            }));
        }
        for (n, (node, k)) in closed
            .iter()
            .flat_map(|(node, ks)| ks.iter().map(move |k| (*node, *k)))
            .enumerate()
        {
            built.push((
                node,
                Change::Link {
                    link: id(751 + n as u64),
                    ty: name(replica::audience::OWNS),
                    ends: [member(k), node],
                    owner: replica::world_model::End::Second,
                    audience: Audience::Everyone,
                },
            ));
        }
        // A cup on the ground, off the table.
        built.push(create(
            vessel(),
            VESSEL,
            g,
            Vec3::new(at.x - 1_000_000, 0, at.z - 3_500_000),
        ));
        // #9210: a table hand lying by it.
        built.push(create(
            loose_hand(),
            CAN,
            g,
            Vec3::new(at.x - 1_300_000, 0, at.z - 3_500_000),
        ));
        let mut initial = world_of(zone_place(), built);
        if private_top {
            private_link(&mut initial);
        }
        let store = Mem::with(Vec::new());
        Game {
            world: opened(&initial, &store, &starts, closed.is_some(), more, None),
            initial,
            store,
            seq: vec![0; starts.len()],
            t: 0,
            starts,
            locker: closed.is_some(),
            more,
            saves: None,
        }
    }

    /// The world stopped, and started again on its own log.
    pub(super) fn reopen(self) -> Game {
        self.world.stop();
        Game {
            world: opened(
                &self.initial,
                &self.store,
                &self.starts,
                self.locker,
                self.more,
                self.saves.as_deref(),
            ),
            initial: self.initial,
            store: self.store,
            seq: self.seq,
            t: self.t + 5,
            starts: self.starts,
            locker: self.locker,
            more: self.more,
            saves: self.saves,
        }
    }

    /// `what` read on the world as built and after every part of its log (what is written in one step is in one part).
    pub(super) fn after_each_part<T>(&self, what: impl Fn(&Replica) -> T) -> Vec<T> {
        let mut r = self.initial.frozen();
        let mut out = vec![what(&r)];
        for rec in recover(&self.store.0.lock().unwrap().bytes)
            .unwrap()
            .records
        {
            if sim::recorder::is_input(&rec) {
                continue;
            }
            let p = Part::read(&rec).unwrap();
            if !p.effects.is_empty() {
                r.apply(&p).expect("the log replays");
                out.push(what(&r));
            }
        }
        out
    }

    /// The acts `sent` all arriving at the next tick, the world then run `ticks` on:
    /// their final answers.
    pub(super) fn all(&mut self, sent: Vec<Sent>, ticks: i64) -> Vec<Result<Vec<u64>, String>> {
        self.answered(sent, ticks, false)
    }

    /// [`Game::all`], each refusal its reason and then, after `": "`, the words the world sends with it.
    pub(super) fn all_said(
        &mut self,
        sent: Vec<Sent>,
        ticks: i64,
    ) -> Vec<Result<Vec<u64>, String>> {
        self.answered(sent, ticks, true)
    }

    fn answered(
        &mut self,
        sent: Vec<Sent>,
        ticks: i64,
        said: bool,
    ) -> Vec<Result<Vec<u64>, String>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let n = sent.len();
        for (k, verb, target, args) in sent {
            self.seq[k] += 1;
            self.world
                .events
                .send(answers::Event::ArrivalAt {
                    tick: self.t + 1,
                    bytes: intent_bytes(self.actor(k), self.seq[k], verb, target, args),
                    reply: tx.clone(),
                })
                .unwrap();
        }
        self.t += ticks;
        let _ = ran(&self.world, self.t);
        let out: Vec<_> = rx
            .try_iter()
            .filter(|f| answers::progress_of(f).is_none())
            .map(|f| match answer_in(&f).1 {
                Err(why) if said => Err(format!("{why}: {}", words_of(&f))),
                r => r,
            })
            .collect();
        assert_eq!(out.len(), n, "every act answered: {out:?}");
        out
    }

    /// #9020: player `k` queues for `thing` to `act` (a standing order, `souls:queue`), arriving at the next tick and
    /// ending `secs` s of world time after it, the world then run `ticks` on: its answers. Its expiry is in world time
    /// (a lockstep world's starts at 0, 50 ms a tick): [`Game::all`]'s, 60 s past the machine's clock, is further off
    /// than an order may run (`order-expiry-too-long`).
    pub(super) fn queue(
        &mut self,
        k: usize,
        thing: Id,
        act: &str,
        secs: i64,
        ticks: i64,
    ) -> Vec<Result<Vec<u64>, String>> {
        self.queue_for(k, thing, act, None, secs, ticks)
    }

    /// #9143: [`Game::queue`], waiting for `role`: its link's name on the tree and how many it takes (parameters 2
    /// and 3).
    pub(super) fn queue_for(
        &mut self,
        k: usize,
        thing: Id,
        act: &str,
        role: Option<(&str, u64)>,
        secs: i64,
        ticks: i64,
    ) -> Vec<Result<Vec<u64>, String>> {
        let mut parameters = BTreeMap::from([(1, Value::Text(name(act)))]);
        if let Some((link, most)) = role {
            parameters.insert(2, Value::Text(name(link)));
            parameters.insert(3, Value::Uint(most));
        }
        self.seq[k] += 1;
        let i = Intent {
            actor: Actor::Soul(self.actor(k)),
            verb: name("souls:queue"),
            target: Some(Target::Node(thing)),
            parameters,
            sequence: self.seq[k],
            basis: Version {
                lineage: LINEAGE,
                zone: Id::new(LINEAGE, 0).unwrap(),
                epoch: 1,
                sequence: 0,
            }
            .to_value(),
            expiry: (self.t + 1) * 50_000 + secs * 1_000_000,
            resources: Vec::new(),
            fallbacks: Vec::new(),
            replaces: None,
            body: None,
            reflex: false,
        };
        let (tx, rx) = std::sync::mpsc::channel();
        self.world
            .events
            .send(answers::Event::ArrivalAt {
                tick: self.t + 1,
                bytes: encode(&i.to_value()).unwrap(),
                reply: tx,
            })
            .unwrap();
        self.t += ticks;
        let _ = ran(&self.world, self.t);
        rx.try_iter()
            .filter(|f| answers::progress_of(f).is_none())
            .map(|f| answer_in(&f).1)
            .collect()
    }

    /// `first` arriving at the next tick and `then` `gap` ticks after it, the world then run `ticks` on: each one's
    /// final answer, with who it answers, in the order they were answered.
    pub(super) fn one_then(
        &mut self,
        first: Sent,
        gap: i64,
        then: Sent,
        ticks: i64,
    ) -> Vec<(usize, Result<Vec<u64>, String>)> {
        self.each_at(vec![(0, first), (gap, then)], ticks)
    }

    /// Each of `sent` arriving its own number of ticks after the next tick, the world then run `ticks` past the last:
    /// each one's final answer, with who it answers, in the order they were sent. A `souls:cancel` stops the act its
    /// sender sent last.
    pub(super) fn each_at(
        &mut self,
        sent: Vec<(i64, Sent)>,
        ticks: i64,
    ) -> Vec<(usize, Result<Vec<u64>, String>)> {
        let mut out = Vec::new();
        let mut rxs = Vec::new();
        let last = sent.iter().map(|(gap, _)| *gap).max().unwrap_or(0);
        for (gap, (k, verb, target, args)) in sent {
            let (tx, rx) = std::sync::mpsc::channel();
            self.seq[k] += 1;
            let (who, n) = (self.actor(k), self.seq[k]);
            let bytes = match verb {
                "souls:cancel" => cancel_bytes(who, n, n - 1),
                _ => intent_bytes(who, n, verb, target, args),
            };
            self.world
                .events
                .send(answers::Event::ArrivalAt {
                    tick: self.t + 1 + gap,
                    bytes,
                    reply: tx,
                })
                .unwrap();
            rxs.push((k, rx));
        }
        self.t += last + ticks;
        let _ = ran(&self.world, self.t);
        for (k, rx) in rxs {
            for f in rx.try_iter().filter(|f| answers::progress_of(f).is_none()) {
                out.push((k, answer_in(&f).1));
            }
        }
        out
    }

    /// #9214: `k`'s act `verb` at the table arriving at the next tick, the world then run `ticks` on, its answer not
    /// awaited: what the act was answered with by the time the one returned is asked, a refusal with its words.
    pub(super) fn sent(
        &mut self,
        k: usize,
        verb: &str,
        ticks: i64,
    ) -> impl Fn() -> Vec<Result<(), String>> + use<> {
        self.sent_to(k, verb, Some(wheel()), BTreeMap::new(), ticks)
    }

    /// [`Game::sent`], at `target` with `args`.
    pub(super) fn sent_to(
        &mut self,
        k: usize,
        verb: &str,
        target: Option<Id>,
        args: BTreeMap<u64, Value>,
        ticks: i64,
    ) -> impl Fn() -> Vec<Result<(), String>> + use<> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.seq[k] += 1;
        self.world
            .events
            .send(answers::Event::ArrivalAt {
                tick: self.t + 1,
                bytes: intent_bytes(self.actor(k), self.seq[k], verb, target, args),
                reply: tx,
            })
            .unwrap();
        self.t += ticks;
        let _ = ran(&self.world, self.t);
        move || {
            rx.try_iter()
                .filter(|f| answers::progress_of(f).is_none())
                .map(|f| match answer_in(&f).1 {
                    Err(why) => Err(format!("{why}: {}", words_of(&f))),
                    Ok(_) => Ok(()),
                })
                .collect()
        }
    }

    /// #9143: what the view tier sends the Soul of each of `bodies` of the whole log, each subscribed as its own body
    /// (the audience a gateway gives a Soul) at the level and with a budget that keeps every entry: the events of
    /// the entries it is sent, each with the node its entry is written on. The tier reads every part of the served
    /// world's own log. It knows a body by its kind's name, and this world's walkers are of a test kind, so it is
    /// first told of each of `bodies` where it started, as a body; of the rest of the world it is told nothing, and
    /// needs nothing here.
    pub(super) fn views(&self, bodies: &[Id], level: replica::views::Level) -> Vec<Seen> {
        let born = (0..self.starts.len())
            .filter(|k| bodies.contains(&member(*k)))
            .map(|k| (member(k), self.starts[k]));
        sent_to_each(&self.store, &born.collect::<Vec<_>>(), bodies, level, false)
    }

    /// Every event named `name` the log holds: the node it is written on, its fields, and its entry's sequence.
    pub(super) fn events(&self, name: &str) -> Vec<(Id, BTreeMap<u64, Value>, u64)> {
        let mut out = Vec::new();
        for rec in recover(&self.store.0.lock().unwrap().bytes)
            .unwrap()
            .records
        {
            if sim::recorder::is_input(&rec) {
                continue;
            }
            for e in Part::read(&rec).unwrap().effects {
                for ev in e.events.iter().flatten() {
                    if ev.name.as_str() == name {
                        out.push((e.envelope.node, ev.fields.clone(), e.envelope.sequence));
                    }
                }
            }
        }
        out
    }

    /// #9055: who each entry carrying an event named `name` is for, with the node it is written on, in log order.
    pub(super) fn audiences(&self, name: &str) -> Vec<(Id, Audience)> {
        let mut out = Vec::new();
        for rec in recover(&self.store.0.lock().unwrap().bytes)
            .unwrap()
            .records
        {
            if sim::recorder::is_input(&rec) {
                continue;
            }
            for e in Part::read(&rec).unwrap().effects {
                if e.events.iter().flatten().any(|ev| ev.name.as_str() == name) {
                    out.push((e.envelope.node, e.envelope.audience));
                }
            }
        }
        out
    }

    /// #9076: how many entries carrying an event named `name` the world's view for each of `audiences` holds (its root,
    /// at the full level) on the world's own log: everyone's is what the public stream writes, and a Soul's stream is
    /// everyone's and its own audience's.
    pub(super) fn seen(&self, name: &str, audiences: &[Audience]) -> Vec<usize> {
        use replica::views::{Key, Level, Redactions};
        let parts: Vec<Part> = recover(&self.store.0.lock().unwrap().bytes)
            .unwrap()
            .records
            .into_iter()
            .filter(|rec| !sim::recorder::is_input(rec))
            .map(|rec| Part::read(&rec).unwrap())
            .collect();
        let header = self.initial.header();
        let state = self.initial.tree().to_state();
        let keys: Vec<Key> = audiences
            .iter()
            .map(|a| Key {
                node: state.root,
                level: Level::Full,
                audience: *a,
            })
            .collect();
        let views = replica::views::build(&state, header, &parts, &keys, &Redactions::default())
            .expect("the views");
        let names = |r: &Value| {
            let v = Value::Map(
                [
                    (1, header.hash().to_value()),
                    (2, Value::Array(vec![r.clone()])),
                ]
                .into(),
            );
            Part::read(&encode(&v).unwrap())
                .expect("an entry")
                .effects
                .iter()
                .flat_map(|e| e.events.iter().flatten())
                .any(|ev| ev.name.as_str() == name)
        };
        views
            .iter()
            .map(|v| v.records.iter().filter(|(_, r)| names(r)).count())
            .collect()
    }

    /// `k`'s act at the table, done.
    pub(super) fn ok(&mut self, k: usize, verb: &str, ticks: i64) {
        let a = self.all(vec![(k, verb, Some(wheel()), BTreeMap::new())], ticks);
        assert!(a[0].is_ok(), "{k} {verb}: {a:?}");
    }

    /// `k` sits in, the world run `ticks` on, and draws the table's hand (#9210).
    pub(super) fn sit(&mut self, k: usize, ticks: i64) {
        self.ok(k, "test:sit_in", ticks);
        self.ok(k, "test:draw_a_hand", 20);
    }

    /// Every one of `who` stands up by its body's own rise, all asked in one tick.
    pub(super) fn rise(&mut self, who: &[usize]) {
        let sent = who
            .iter()
            .map(|k| (*k, "eden:rise", None, BTreeMap::new()))
            .collect();
        let a = self.all(sent, 200);
        assert!(a.iter().all(Result::is_ok), "stood up: {a:?}");
    }

    /// The ticks the world has run.
    pub(super) fn ticks(&self) -> i64 {
        self.t
    }

    pub(super) fn now(&self) -> Replica {
        replay(&self.initial, &self.store)
    }

    /// The world time of the last entry that turned `what` from false to true.
    pub(super) fn when(&self, what: impl Fn(&Replica) -> bool) -> Micros {
        let mut r = self.initial.frozen();
        let mut was = what(&r);
        let mut at = None;
        for rec in recover(&self.store.0.lock().unwrap().bytes)
            .unwrap()
            .records
        {
            if sim::recorder::is_input(&rec) {
                continue;
            }
            let p = Part::read(&rec).unwrap();
            if p.effects.is_empty() {
                continue;
            }
            r.apply(&p).expect("the log replays");
            let is = what(&r);
            if is && !was {
                at = p.effects.iter().map(|e| e.envelope.at).max();
            }
            was = is;
        }
        at.expect("it came to be")
    }
}

/// Writes the first player's `top` link on `r`, in an audience of its own.
fn private_link(r: &mut Replica) {
    write_link(r, (id(741), "test:top", member(0)), Audience::Of(id(740)));
}

/// Writes `link`, a `ty` from `who` at the table, on `r`, in `audience`.
fn write_link(r: &mut Replica, (link, ty, who): (Id, &str, Id), audience: Audience) {
    let effect = Effect {
        envelope: Envelope {
            sequence: r.version(),
            at: 0,
            cause: Cause::World,
            actor: Actor::World,
            audience,
            node: wheel(),
        },
        body: Body::Changes(vec![ChangeRec {
            change: Change::Link {
                link,
                ty: name(ty),
                ends: [who, wheel()],
                owner: replica::world_model::End::Second,
                audience,
            },
            rest: Rest::new(),
        }]),
        events: None,
        rest: Rest::new(),
    };
    let part = encode(&Value::Map(BTreeMap::from([
        (1, Value::Bytes(r.header().hash().to_bytes())),
        (2, Value::Array(vec![effect.to_value()])),
    ])))
    .unwrap();
    r.apply(&Part::read(&part).unwrap())
        .expect("the link is written");
}

/// Four cards go 0, 1, 2, 0, so the first player's is on top, the pile is full and the turn is still its own (#9298). It
/// then goes: in the tick it leaves its seat its hand is gone and `top` and the turn are the second's, who takes the pile; a new round
/// is dealt, and the one who left sits in again and draws a new hand. Before, it kept its hand, `top` was only taken down
/// and the round stuck: `play_card` refused (the pile full) and `deal` refused (the turn held).
#[test]
fn i8297_a_player_who_rises_or_takes_a_thing_elsewhere_gives_its_hand_back_and_passes_the_card_on_top()
 {
    for how in ["rise", "take"] {
        let mut g = Game::new(false);
        g.ok(0, "test:deal", 20);
        for k in [0, 1, 2] {
            g.ok(k, "test:play_card", 60);
        }
        g.ok(0, "test:play_fourth_card", 60);
        let r = g.now();
        assert_eq!(holders(&r, ":top"), vec![0], "{how}: 0's card on top");
        assert_eq!(holders(&r, ":turn"), vec![0], "{how}: and its turn");
        let full = g.all(
            vec![(0, "test:play_card", Some(wheel()), BTreeMap::new())],
            20,
        );
        assert!(full[0].is_err(), "{how}: the pile is full: {full:?}");

        if how == "rise" {
            g.rise(&[0]);
            let off = (0, "eden:walk", Some(ground()), point(start_of(0)));
            let walked = g.all(vec![off], 400);
            assert!(walked[0].is_ok(), "walked off: {walked:?}");
        } else {
            let cup = (0, "test:take", Some(vessel()), BTreeMap::new());
            let took = g.all(vec![cup], 600);
            assert!(took[0].is_ok(), "took the cup: {took:?}");
        }
        let r = g.now();
        assert!(held_by(&r, member(0)).is_empty(), "{how}: its hand is back");
        for k in [1, 2] {
            assert_eq!(held_by(&r, member(k)).len(), 1, "{how}: {k} keeps its hand");
        }
        assert_eq!(holders(&r, ":player"), vec![1, 2], "{how}");
        assert_eq!(holders(&r, ":top"), vec![1], "{how}: on top is 1's");
        assert_eq!(holders(&r, ":turn"), vec![1], "{how}: and the turn");
        let off = g.when(|r| !seated(r, member(0)));
        let back = g.when(|r| !seated(r, member(0)) && held_by(r, member(0)).is_empty());
        let passed = g.when(|r| !seated(r, member(0)) && holders(r, ":top") == vec![1]);
        println!("#8297 {how}: off its seat at {off}, hand back at {back}, top passed at {passed}");
        assert_eq!((back, passed), (off, off), "{how}: in the tick it leaves");

        g.ok(1, "test:take_the_pile", 20);
        g.ok(2, "test:deal", 20);
        g.sit(0, 400);
        assert_eq!(held_by(&g.now(), member(0)).len(), 1, "{how}: a new hand");
        g.world.stop();
    }
}

/// The first player's card is on top and the turn is the second's. Both stand up in one tick: the third has both, plays
/// on alone, and once it has gone too the table is free for a new round.
#[test]
fn i8297_two_who_rise_in_one_tick_leave_the_turn_and_the_card_on_top_with_the_one_who_stays() {
    let mut g = Game::new(false);
    g.ok(0, "test:deal", 20);
    g.ok(0, "test:play_card", 60);
    g.rise(&[0, 1]);
    assert_eq!(
        g.when(|r| !seated(r, member(0))),
        g.when(|r| !seated(r, member(1))),
        "both left in one tick"
    );
    let r = g.now();
    for ty in LINKS {
        assert_eq!(holders(&r, ty), vec![2], "{ty} is with the one who stays");
    }
    for k in [0, 1] {
        assert!(held_by(&r, member(k)).is_empty(), "{k}'s hand is back");
    }
    g.ok(2, "test:play_card", 60);
    g.rise(&[2]);
    g.ok(0, "test:sit_in", 400);
    g.ok(0, "test:deal", 20);
    g.world.stop();
}

/// All three stand up in one tick, the turn and the card on top held: no link is left, and a new round can be dealt.
#[test]
fn i8297_all_who_rise_in_one_tick_leave_the_table_free() {
    let mut g = Game::new(false);
    g.ok(0, "test:deal", 20);
    g.ok(0, "test:play_card", 60);
    g.rise(&[0, 1, 2]);
    let r = g.now();
    for ty in LINKS {
        assert_eq!(holders(&r, ty), Vec::<usize>::new(), "{ty} is nobody's");
    }
    g.ok(1, "test:sit_in", 400);
    g.ok(1, "test:deal", 20);
    g.world.stop();
}

/// Two stand up in one tick and the world refuses to write the first one's leave: both are still out of the table, every
/// link they held taken down, and the one who stays can deal.
#[test]
fn i8297_a_leave_the_world_refuses_still_takes_every_link_down() {
    let mut g = Game::new(true);
    g.rise(&[0, 1]);
    let r = g.now();
    assert_eq!(holders(&r, ":player"), vec![2], "only the one who stays");
    assert_eq!(holders(&r, ":top"), Vec::<usize>::new(), "nobody's on top");
    assert_eq!(held_by(&r, member(0)).len(), 1, "the leave was not written");
    g.ok(2, "test:deal", 20);
    g.world.stop();
}

/// #10068: a player leaves the table as shipped while a creator takes the table out of the world. While it is still in
/// its seat the table is in use and stays, and its cards go back; once it is out of the seat and steps off, the table
/// goes, its pack with it, and the hand it dealt goes too. Whenever the edit comes the leave is done and the player has
/// its hands free. Before, the hand stayed: it still held cards, and there was no pack left for them.
#[test]
fn i10068_a_hand_of_cards_goes_with_the_table_it_is_from() {
    let mut told = Vec::new();
    // The leave ends 21 ticks in.
    for after in (0..=21).step_by(3) {
        let mut g = Game::shipped();
        // The other two leave first, so that nobody else keeps the table in use.
        g.ok(1, "test:leave", 200);
        g.ok(2, "test:leave", 200);
        let hand = held_by(&g.now(), member(0));
        assert_eq!(hand.len(), 1, "{after}: it was dealt a hand");
        g.seq[0] += 1;
        let (seq, no) = (g.seq[0], BTreeMap::new());
        let leave = intent_bytes(member(0), seq, "test:leave", Some(wheel()), no);
        let sent = |g: &Game, tick, bytes| {
            let (reply, rx) = std::sync::mpsc::channel();
            let arrives = answers::Event::ArrivalAt { tick, bytes, reply };
            g.world.events.send(arrives).unwrap();
            rx
        };
        let leave = sent(&g, g.t + 1, leave);
        g.t += 1 + after;
        let _ = ran(&g.world, g.t);
        let gone = replica::edit::Op::Remove {
            node: replica::edit::Ref::Node(wheel()),
        };
        let gone = replica::edit::wire::parameters(&[gone]);
        let at = g.now().version();
        let edit = crate::place_on_another::edit_bytes((creator(), 1), gone, at);
        let edit = sent(&g, g.t + 1, edit);
        g.t += 300;
        let _ = ran(&g.world, g.t);
        let [left, edit] = [leave, edit].map(|rx| {
            let f = rx.try_iter().find(|f| answers::progress_of(f).is_none());
            let f = f.expect("a final answer");
            answer_in(&f).1.map(|_| ()).map_err(|e| (e, words_of(&f)))
        });
        let r = g.now();
        let there = |n: Id| r.tree().handle(n).is_some();
        let (table, card) = (there(wheel()), there(hand[0]));
        let holds = held_by(&r, member(0)).len();
        g.world.stop();
        println!(
            "#10068 the table removed {after} ticks into the leave: {left:?}; the edit {edit:?}; table there {table}, hand there {card}"
        );
        told.push((after, left, edit, table, card, holds));
    }
    assert!(told.iter().any(|t| !t.3), "a removal gets in as it leaves");
    for (after, left, edit, table, card, holds) in told {
        assert_eq!(left, Ok(()), "{after}: the leave");
        assert_eq!((card, holds), (false, 0), "{after}: its hands are free");
        assert_eq!(edit.is_err(), table, "{after}: refused, or gone: {edit:?}");
    }
}
