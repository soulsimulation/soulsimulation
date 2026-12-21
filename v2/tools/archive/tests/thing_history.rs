//! What the public event index says of a thing (#8801): each change of its holder once, under the thing, by whoever
//! did it, a crew's by each carrier; and nothing of what the public may not see, judged as the world stood when it
//! happened, live and when the index is made again from the archive. #8837: that holds for every sort of row, a
//! creator's edits and an act's events among them.

use std::collections::BTreeMap;
use std::sync::Arc;

use archive::changes::Changes;
use archive::script;
use archive::{
    Archiver, bundle_body, fetch, rebuild_bundles, rebuild_bundles_with_redactions,
    rebuild_views_with_redactions, seek, stored_bundles,
};
use directoryd::directory::store::{Memory, Store, When};
use replica::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Event, Header, Part, Refusal, Rest,
    State, TransferRec,
};
use replica::encode::{Name, Value, encode};
use replica::history::events::{ClosedKinds, EventIndex};
use replica::history::public_snapshot;
use replica::history::shown::Shown;
use replica::ids::{Id, Scope};
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::views::Redactions;
use replica::world_model::{Audience, End};

const PREFIX: &str = "worlds/things/";

/// A log written part by part, its kinds unchecked: the index reads what a log says, not what a kind allows.
struct Log {
    header: Header,
    kinds: BTreeMap<&'static str, Name>,
    ground: Id,
    next: u64,
    ids: u64,
    at: i64,
    parts: Vec<Vec<u8>>,
}

fn name(s: &str) -> Name {
    Name::new(s).expect("a name")
}

fn soul(n: u64) -> Id {
    Id::new(Scope([0x50; 16]), n).expect("a Soul")
}

fn pose(node: Id, slot: Option<u64>) -> Pose {
    Pose {
        frame: Frame { node, slot },
        position: Vec3::ZERO,
        orientation: Quat::IDENTITY,
        support: slot.map_or(
            Support::Surface {
                surface: node,
                height: 0,
            },
            |_| Support::Slot,
        ),
    }
}

impl Log {
    fn new() -> Log {
        let w = script::world(0, 0, None);
        Log {
            header: w.header.clone(),
            kinds: w.kinds.clone(),
            ground: w.tree.node(w.tree.root()).expect("the root").id(),
            next: 0,
            ids: 0,
            at: 0,
            parts: Vec::new(),
        }
    }

    fn id(&mut self) -> Id {
        self.ids += 1;
        Id::new(Scope([0x77; 16]), self.ids).expect("an id")
    }

    /// One part a second after the last: `(node, actor, audience, body, event)` each.
    fn part(&mut self, entries: Vec<(Id, Actor, Audience, Body, Option<Event>)>) {
        self.at += 1_000_000;
        let effects: Vec<Value> = entries
            .into_iter()
            .map(|(node, actor, audience, body, event)| {
                self.next += 1;
                Effect {
                    envelope: Envelope {
                        sequence: self.next - 1,
                        at: self.at,
                        cause: Cause::World,
                        actor,
                        audience,
                        node,
                    },
                    body,
                    events: event.map(|e| vec![e]),
                    rest: Rest::new(),
                }
                .to_value()
            })
            .collect();
        let bytes = encode(&Value::Map(BTreeMap::from([
            (1, Value::Bytes(self.header.hash().to_bytes())),
            (2, Value::Array(effects)),
        ])))
        .expect("bytes");
        Part::read(&bytes).expect("a part");
        self.parts.push(bytes);
    }

    /// `actor` makes a thing of `kind` in `parent`.
    fn make(&mut self, kind: &str, parent: Id, audience: Audience, actor: Actor) -> Id {
        let node = self.id();
        let create = Change::Create {
            node,
            kind: self.kinds[kind].clone(),
            pose: pose(parent, None),
            audience,
            fields: BTreeMap::new(),
        };
        self.part(vec![(parent, actor, audience, changes(vec![create]), None)]);
        node
    }

    /// The body of Soul `n`.
    fn body(&mut self, n: u64) -> Id {
        let (node, link) = (self.id(), self.id());
        let create = Change::Create {
            node,
            kind: self.kinds["souls:body"].clone(),
            pose: pose(self.ground, None),
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        };
        let of = Change::Link {
            link,
            ty: name("souls:body-of"),
            ends: [node, soul(n)],
            owner: End::First,
            audience: Audience::Everyone,
        };
        let by = Actor::Soul(soul(n));
        let body = changes(vec![create, of]);
        self.part(vec![(self.ground, by, Audience::Everyone, body, None)]);
        node
    }

    /// `thing` from its holder to `to`, as the engine writes it: a leave with `event`, an arrive, and `more` after.
    fn carry(
        &mut self,
        thing: Id,
        to: (Id, Option<u64>),
        actor: Actor,
        event: Option<Event>,
        more: Vec<(Id, Actor, Audience, Body, Option<Event>)>,
    ) {
        let transfer = self.id();
        let leave = Body::Transfer(TransferRec::Leave {
            transfer,
            node: thing,
            lineage: self.header.lineage,
            zone: self.header.zone,
            pose: pose(to.0, to.1),
        });
        let arrive = Body::Transfer(TransferRec::Arrive {
            transfer,
            carried: Vec::new(),
        });
        let mut entries = vec![
            (thing, actor, Audience::Everyone, leave, event),
            (to.0, actor, Audience::Everyone, arrive, None),
        ];
        entries.extend(more);
        self.part(entries);
    }
}

fn changes(list: Vec<Change>) -> Body {
    Body::Changes(
        list.into_iter()
            .map(|change| ChangeRec {
                change,
                rest: Rest::new(),
            })
            .collect(),
    )
}

fn event(what: &str, fields: BTreeMap<u64, Value>) -> Event {
    Event {
        name: name(what),
        fields,
        changes: Vec::new(),
        rest: Rest::new(),
    }
}

/// A form's key on the effect it commits: a take's or a put's.
fn key() -> Option<Event> {
    Some(event("souls:effect", BTreeMap::from([(1, Value::Uint(0))])))
}

/// The crew's word of who holds which grip of `load`, in the part that moves it.
fn grips(crew: Id, load: Id, by: &[Id]) -> Vec<(Id, Actor, Audience, Body, Option<Event>)> {
    let holds = by
        .iter()
        .map(|b| Value::Map(BTreeMap::from([(1, b.to_value())])))
        .collect();
    let fields = BTreeMap::from([
        (1, crew.to_value()),
        (2, load.to_value()),
        (6, Value::Array(holds)),
    ]);
    vec![(
        crew,
        Actor::Soul(soul(1)),
        Audience::Everyone,
        changes(Vec::new()),
        Some(event("souls:carry-grips", fields)),
    )]
}

/// The index the archiver writes of `log` as it runs, checked equal to the one made again from its store, as rows of
/// seconds, kind, node and actor.
fn indexed(log: &Log, closed: ClosedKinds) -> Vec<(i64, String, Id, Actor)> {
    let store = Memory::default();
    let kind = log.kinds["souls:place"].clone();
    let mut a = Archiver::open(&store, PREFIX, &log.header, log.ground, kind)
        .expect("opens")
        .keeping(closed.clone());
    for (n, p) in log.parts.iter().enumerate() {
        a.push(n as u64, p.clone()).expect("archives");
    }
    a.flush().expect("flushes");
    let fetched = fetch(&store, PREFIX).expect("fetched");
    let again =
        rebuild_views_with_redactions(&fetched, Redactions::default(), closed).expect("made again");
    let mut rows = Vec::new();
    for (k, v) in &again {
        let stored = store.get(&format!("{PREFIX}{k}")).expect("get");
        assert_eq!(&stored.expect("there").bytes, v, "{k} made again");
        if k.contains("/events/") {
            rows.extend(EventIndex::read(v).expect("an index").rows);
        }
    }
    rows.into_iter()
        .map(|r| {
            (
                r.at / 1_000_000,
                r.kind.as_str().to_owned(),
                r.node,
                r.actor,
            )
        })
        .collect()
}

/// What the index says of `thing`: each row's kind and actor.
fn of(rows: &[(i64, String, Id, Actor)], thing: Id) -> Vec<(&str, Actor)> {
    rows.iter()
        .filter(|r| r.2 == thing)
        .map(|r| (r.1.as_str(), r.3))
        .collect()
}

#[test]
fn each_change_of_holder_is_one_row_under_the_thing_by_who_did_it() {
    let mut l = Log::new();
    let ground = l.ground;
    let (ada, bo) = (Actor::Soul(soul(1)), Actor::Soul(soul(2)));
    let god = Actor::Creator(Id::new(Scope([0xc0; 16]), 0).expect("an id"));
    let (a, b) = (l.body(1), l.body(2));
    let table = l.make("souls:cup", ground, Audience::Everyone, Actor::World);
    let cup = l.make("souls:cup", ground, Audience::Everyone, Actor::World);
    let crates = l.make("souls:cup", ground, Audience::Everyone, Actor::World);
    let crew = l.make("souls:cup", ground, Audience::Everyone, Actor::World);

    l.carry(cup, (a, Some(1)), ada, key(), vec![]);
    l.carry(cup, (table, None), ada, None, vec![]);
    l.carry(cup, (b, Some(2)), bo, key(), vec![]);
    l.carry(cup, (a, Some(1)), bo, None, vec![]);
    l.carry(cup, (table, Some(1)), ada, key(), vec![]);
    l.carry(cup, (ground, None), Actor::World, None, vec![]);
    let held = grips(crew, crates, &[a, b]);
    l.carry(crates, (crew, Some(1)), ada, None, held.clone());
    l.carry(crates, (ground, None), ada, None, held.clone());
    // Broken off: the world writes it, and the hands that let go are still the two.
    l.carry(crates, (crew, Some(1)), bo, None, held.clone());
    l.carry(crates, (ground, None), Actor::World, None, held);
    let lamp = l.make("souls:cup", ground, Audience::Everyone, god);

    let rows = indexed(&l, ClosedKinds::default());
    assert_eq!(
        of(&rows, cup),
        [
            ("souls:taken", ada),
            ("souls:set-down", ada),
            ("souls:taken", bo),
            ("souls:given", bo),
            ("souls:put", ada),
            ("souls:set-down", Actor::World),
        ]
    );
    let crew_of_two = |kind| [(kind, ada), (kind, bo)];
    let (up, down) = (crew_of_two("souls:lifted"), crew_of_two("souls:set-down"));
    assert_eq!(of(&rows, crates), [up, down, up, down].concat());
    assert_eq!(of(&rows, lamp), [("souls:made", god)]);
    for n in [a, b, table, ground] {
        assert_eq!(of(&rows, n), [], "a body, what the world made, the holder");
    }
}

#[test]
fn nothing_is_said_of_what_the_public_may_not_see_judged_as_the_world_stood() {
    let mut l = Log::new();
    let ground = l.ground;
    let (ada, everyone) = (Actor::Soul(soul(1)), Audience::Everyone);
    let private = Audience::Of(Id::new(Scope([0xa0; 16]), 1).expect("an id"));
    let a = l.body(1);
    let chest = l.make("souls:room", ground, everyone, Actor::World);
    let shelf = l.make("souls:cup", chest, everyone, Actor::World);
    let drawer = l.make("souls:cup", ground, private, Actor::World);
    let [ring, note, secret] =
        [everyone, everyone, private].map(|who| l.make("souls:cup", ground, who, Actor::World));

    let mut shown = Vec::new();
    for (thing, inside) in [(ring, (chest, Some(1))), (note, (drawer, None))] {
        l.carry(thing, (a, Some(1)), ada, key(), vec![]);
        shown.push((l.at / 1_000_000, "souls:taken".to_owned(), thing, ada));
        // In, out of sight: no row, whether or not the log names an event.
        l.carry(thing, inside, ada, key(), vec![]);
        if thing == ring {
            l.carry(thing, (shelf, None), ada, None, vec![]);
        }
        // Out again, in everyone's sight: who holds it now, and nothing of the moves inside.
        l.carry(thing, (a, Some(1)), ada, key(), vec![]);
        shown.push((l.at / 1_000_000, "souls:taken".to_owned(), thing, ada));
        l.carry(thing, (ground, None), ada, None, vec![]);
        shown.push((l.at / 1_000_000, "souls:set-down".to_owned(), thing, ada));
        // And in for good: what was said before stays, the last move is not said.
        l.carry(thing, inside, ada, None, vec![]);
    }
    let made_inside = l.make("souls:cup", chest, everyone, ada);
    let made_private = l.make("souls:cup", ground, private, ada);

    let closed: ClosedKinds = Arc::new(["souls:room".to_owned()].into());
    let rows = indexed(&l, closed);
    assert_eq!(rows, shown);
    for id in [chest, shelf, drawer, secret, made_inside, made_private] {
        assert_eq!(of(&rows, id), [], "never named");
    }
}

/// A store that writes a public file over the one there, as a served world's does on a restart: a remake writes over
/// what the last run left.
#[derive(Clone, Copy)]
struct Served<'a>(&'a Memory);

impl Store for Served<'_> {
    fn get(&self, key: &str) -> Result<Option<directoryd::directory::store::Object>, Refusal> {
        self.0.get(key)
    }
    fn put(&self, key: &str, bytes: &[u8], when: When) -> Result<String, Refusal> {
        match self.0.put(key, bytes, when) {
            Err(e) if e.name == "precondition-failed" && when == When::Absent => {
                match self.0.get(key)? {
                    Some(old) if old.bytes == bytes => Ok(old.etag),
                    Some(old) if !key.contains("/archive/") => {
                        self.0.put(key, bytes, When::Is(&old.etag))
                    }
                    _ => Err(e),
                }
            }
            other => other,
        }
    }
    fn list(&self, prefix: &str) -> Result<Vec<String>, Refusal> {
        self.0.list(prefix)
    }
    fn delete(&self, key: &str) -> Result<(), Refusal> {
        self.0.delete(key)
    }
}

/// Archives all of `log` into `store` as a world starting again does, from part 0, its index to keep `closed`.
fn started(store: &Memory, log: &Log, closed: ClosedKinds) {
    let kind = log.kinds["souls:place"].clone();
    let mut a = Archiver::open(Served(store), PREFIX, &log.header, log.ground, kind)
        .expect("opens")
        .keeping(closed);
    for (n, p) in log.parts.iter().enumerate() {
        a.push(n as u64, p.clone()).expect("archives");
    }
    a.flush().expect("flushes");
}

/// A public file's key, and a node one of its rows names or a kind it counts.
type Said<T> = Vec<(String, T)>;

/// Every row of every public index file in `store`, and the kinds each count file counts.
fn public_files(store: &Memory) -> (Said<Id>, Said<String>) {
    let (mut rows, mut counted) = (Vec::new(), Vec::new());
    for key in store.list(&format!("{PREFIX}history/")).expect("lists") {
        let bytes = store.get(&key).expect("get").expect("there").bytes;
        if key.contains("/events/") {
            for r in EventIndex::read(&bytes).expect("an index").rows {
                rows.push((key.clone(), r.node));
            }
        } else if key.contains("/counts/") {
            let c = replica::history::events::Counts::read(&bytes).expect("counts");
            for (_, kind) in c.counts.keys() {
                counted.push((key.clone(), kind.as_str().to_owned()));
            }
        }
    }
    (rows, counted)
}

/// #8870: a world whose index was made by an older rule, started with one that keeps a closed container's contents:
/// once the remake has passed them, no public file it did not write again still says what went inside.
#[test]
fn a_remade_index_leaves_no_old_file_that_says_what_went_inside() {
    let mut l = Log::new();
    let (ground, ada) = (l.ground, Actor::Soul(soul(1)));
    let a = l.body(1);
    let chest = l.make("souls:room", ground, Audience::Everyone, Actor::World);
    let cup = l.make("souls:cup", ground, Audience::Everyone, Actor::World);
    l.carry(cup, (a, Some(1)), ada, key(), vec![]);
    // The next world day: the cup goes into the chest, and nothing else happens that day.
    l.at += replica::history::DAY;
    l.carry(cup, (chest, None), ada, key(), vec![]);
    // An hour busy enough for a file of its own, all of it at the cup in the chest.
    let busy = (0..1_000).map(|_| entry(cup, ada, "souls:form-move", vec![]));
    l.part(busy.collect());
    // The day after: a mug is made in the open, so the remake passes the day the cup went in.
    l.at += replica::history::DAY;
    let mug = l.make("souls:cup", ground, Audience::Everyone, ada);

    let store = Memory::default();
    started(&store, &l, ClosedKinds::default());
    let (rows, _) = public_files(&store);
    let said = |rows: &[(String, Id)]| {
        rows.iter()
            .filter(|(_, n)| *n == cup)
            .map(|(k, _)| k.clone())
            .collect::<Vec<_>>()
    };
    let day = |d: i64| format!("{PREFIX}history/everyone/events/{d:08}");
    let hour = format!("{}/00", day(1));
    // The old rule said both moves of the cup, and the busy hour had a file of its own.
    let mut old = said(&rows);
    old.dedup();
    assert_eq!(old, [day(0), hour.clone()], "the old rule's index");

    started(&store, &l, closed());
    let (rows, counted) = public_files(&store);
    assert_eq!(said(&rows), [day(0)], "only the take in the open is said");
    assert!(
        store.get(&hour).expect("get").is_some(),
        "the hour's file is there"
    );
    assert!(!rows.iter().any(|(k, _)| *k == hour), "and empty");
    assert!(
        rows.iter().any(|(k, n)| *k == day(2) && *n == mug),
        "{rows:?}"
    );
    let day_one: Vec<_> = counted
        .iter()
        .filter(|(k, _)| k.ends_with("/counts/day/00000001"))
        .collect();
    assert_eq!(day_one, Vec::<&(String, String)>::new(), "nothing counted");
    // Started once more, the files are the same: a blank file is not written again.
    let before = store.list(PREFIX).expect("lists");
    let bytes = |s: &Memory| -> Vec<Vec<u8>> {
        before
            .iter()
            .map(|k| s.get(k).unwrap().unwrap().bytes)
            .collect()
    };
    let was = bytes(&store);
    started(&store, &l, closed());
    assert_eq!(bytes(&store), was);
}

/// An event that explains every one of `n` changes, as an edit's and a form's do.
fn says(what: &str, n: u64) -> Option<Event> {
    Some(Event {
        changes: (0..n).collect(),
        ..event(what, BTreeMap::new())
    })
}

type Entry = (Id, Actor, Audience, Body, Option<Event>);

/// An entry at `node`, for everyone, of `list` and the event that says it.
fn entry(node: Id, by: Actor, what: &str, list: Vec<Change>) -> Entry {
    let said = says(what, list.len() as u64);
    (node, by, Audience::Everyone, changes(list), said)
}

fn set(node: Id) -> Change {
    Change::Set {
        node,
        field: 1,
        to: Value::Uint(1),
        by: None,
    }
}

fn god() -> Actor {
    Actor::Creator(Id::new(Scope([0xc0; 16]), 0).expect("an id"))
}

/// The closed kind of these worlds.
fn closed() -> ClosedKinds {
    Arc::new(["souls:room".to_owned()].into())
}

/// `(kind, node, actor)` of every row.
fn told(rows: &[(i64, String, Id, Actor)]) -> Vec<(&str, Id, Actor)> {
    rows.iter().map(|r| (r.1.as_str(), r.2, r.3)).collect()
}

#[test]
fn a_creators_edits_are_told_in_the_open_and_not_of_what_is_out_of_sight() {
    let mut l = Log::new();
    let (ground, everyone, world) = (l.ground, Audience::Everyone, Actor::World);
    let private = Audience::Of(Id::new(Scope([0xa0; 16]), 1).expect("an id"));
    let table = l.make("souls:cup", ground, everyone, world);
    let chest = l.make("souls:room", ground, everyone, world);
    let shelf = l.make("souls:cup", chest, everyone, world);
    let drawer = l.make("souls:cup", ground, private, world);
    let mut shown = Vec::new();
    for place in [chest, shelf, drawer, table] {
        let cup = l.id();
        let create = Change::Create {
            node: cup,
            kind: l.kinds["souls:cup"].clone(),
            pose: pose(place, None),
            audience: everyone,
            fields: BTreeMap::new(),
        };
        let slide = Change::Reparent {
            node: cup,
            from: pose(place, None).frame,
            pose: pose(place, Some(1)),
        };
        let gone = Change::Remove { node: cup };
        for (what, at, change) in [
            ("souls:placed", place, create.clone()),
            ("souls:undone", cup, gone.clone()),
            ("souls:redone", place, create.clone()),
            ("souls:moved", cup, slide),
            ("souls:changed", cup, set(cup)),
            ("souls:removed", cup, gone.clone()),
        ] {
            let made = matches!(change, Change::Create { .. });
            l.part(vec![entry(at, god(), what, vec![change])]);
            if place == table {
                shown.push((what, at, god()));
                shown.extend(made.then_some(("souls:made", cup, god())));
            }
        }
        // What the world takes away itself, its time up.
        l.part(vec![entry(place, world, "souls:refreshed", vec![create])]);
        l.part(vec![entry(cup, world, "souls:expired", vec![gone])]);
        if place == table {
            shown.push(("souls:refreshed", table, world));
            shown.push(("souls:expired", cup, world));
        }
    }
    // The container's own doings are told as before.
    l.part(vec![entry(chest, god(), "souls:changed", vec![set(chest)])]);
    shown.push(("souls:changed", chest, god()));
    l.part(vec![entry(
        chest,
        god(),
        "souls:removed",
        vec![Change::Remove { node: chest }],
    )]);
    shown.push(("souls:removed", chest, god()));
    assert_eq!(told(&indexed(&l, closed())), shown);
}

#[test]
fn an_acts_events_are_told_in_the_open_and_not_of_what_is_out_of_sight() {
    let mut l = Log::new();
    let (ground, everyone, world) = (l.ground, Audience::Everyone, Actor::World);
    let private = Audience::Of(Id::new(Scope([0xa0; 16]), 1).expect("an id"));
    let (ada, bo) = (Actor::Soul(soul(1)), Actor::Soul(soul(2)));
    let (a, b) = (l.body(1), l.body(2));
    let chest = l.make("souls:room", ground, everyone, world);
    let shelf = l.make("souls:cup", chest, everyone, world);
    let drawer = l.make("souls:cup", ground, private, world);
    let mut shown = Vec::new();
    for place in [chest, shelf, drawer, ground] {
        let cup = l.make("souls:cup", place, everyone, world);
        let hold = Change::Link {
            link: l.id(),
            ty: name("souls:reserves"),
            ends: [cup, a],
            owner: End::First,
            audience: everyone,
        };
        for (what, by, list) in [
            ("souls:form-started", ada, vec![hold]),
            ("souls:form-move", ada, vec![]),
            ("souls:effect", ada, vec![set(cup)]),
            ("souls:form-ended", ada, vec![]),
            ("souls:timer-refused", world, vec![]),
        ] {
            l.part(vec![entry(cup, by, what, list)]);
            if place == ground {
                shown.push((what, cup, by));
            }
        }
    }
    // What an act says at the ground names nothing that is hidden, nor does the container's own event.
    l.part(vec![entry(ground, ada, "souls:act-ended", vec![])]);
    shown.push(("souls:act-ended", ground, ada));
    l.part(vec![entry(chest, ada, "souls:opened", vec![set(chest)])]);
    shown.push(("souls:opened", chest, ada));
    // A body in there is out of sight too, whatever it does, until it comes out.
    let effect = ("souls:effect", b, bo);
    l.carry(b, (chest, Some(1)), bo, key(), vec![]);
    l.part(vec![entry(b, bo, "souls:order", vec![])]);
    l.part(vec![entry(b, bo, "souls:said", vec![])]);
    l.carry(b, (ground, None), bo, key(), vec![]);
    l.part(vec![entry(b, bo, "souls:order", vec![])]);
    shown.extend([effect, ("souls:order", b, bo)]);
    assert_eq!(told(&indexed(&l, closed())), shown);
}

/// One part can take a thing out, or put one in, between two events at it: each is judged at its own moment, and so is
/// what is removed, and what an earlier part sent on its way.
#[test]
fn each_event_of_a_part_is_judged_as_the_world_stands_at_it() {
    let mut l = Log::new();
    let (ground, everyone, world) = (l.ground, Audience::Everyone, Actor::World);
    let ada = Actor::Soul(soul(1));
    let a = l.body(1);
    let chest = l.make("souls:room", ground, everyone, world);
    let (lineage, zone) = (l.header.lineage, l.header.zone);
    let leave = |transfer, node, to: (Id, Option<u64>)| {
        Body::Transfer(TransferRec::Leave {
            transfer,
            node,
            lineage,
            zone,
            pose: pose(to.0, to.1),
        })
    };
    let arrive = |transfer| {
        Body::Transfer(TransferRec::Arrive {
            transfer,
            carried: Vec::new(),
        })
    };
    let at = |node, what| entry(node, ada, what, vec![]);
    let mut shown = Vec::new();

    let ring = l.make("souls:cup", chest, everyone, world);
    let hand = (a, Some(1));
    for (to, first, kind, last) in [
        (hand, false, "souls:taken", true),
        ((chest, None), true, "souls:put", false),
        (hand, false, "souls:taken", true),
    ] {
        let t = l.id();
        l.part(vec![
            at(ring, "souls:form-started"),
            (ring, ada, everyone, leave(t, ring, to), key()),
            (to.0, ada, everyone, arrive(t), None),
            at(ring, "souls:form-ended"),
        ]);
        shown.extend(first.then_some(("souls:form-started", ring, ada)));
        shown.extend(last.then_some((kind, ring, ada)));
        shown.extend(last.then_some(("souls:form-ended", ring, ada)));
    }
    // In and gone within one part, and out and gone.
    for (to, seen) in [((chest, None), false), ((ground, None), true)] {
        let cup = l.make(
            "souls:cup",
            if seen { chest } else { ground },
            everyone,
            world,
        );
        let t = l.id();
        l.part(vec![
            (cup, ada, everyone, leave(t, cup, to), None),
            (to.0, ada, everyone, arrive(t), None),
            entry(
                cup,
                ada,
                "souls:removed",
                vec![Change::Remove { node: cup }],
            ),
        ]);
        shown.extend(seen.then_some(("souls:removed", cup, ada)));
    }
    // On its way over the end of a part, with what it holds: into the chest, back to where it was in there, and out.
    let bag = l.make("souls:cup", ground, everyone, world);
    let coin = l.make("souls:cup", bag, everyone, world);
    for (to, lands, seen) in [
        (chest, true, false),
        (ground, false, false),
        (ground, true, true),
    ] {
        let t = l.id();
        l.part(vec![(bag, ada, everyone, leave(t, bag, (to, None)), None)]);
        let (writer, ends) = if lands {
            (to, arrive(t))
        } else {
            let back = TransferRec::Return {
                transfer: t,
                reason: name("souls:refused"),
            };
            (chest, Body::Transfer(back))
        };
        l.part(vec![
            (writer, ada, everyone, ends, None),
            at(coin, "souls:form-move"),
        ]);
        shown.extend(seen.then_some(("souls:form-move", coin, ada)));
    }
    assert_eq!(told(&indexed(&l, closed())), shown);
}

/// An activity a Soul starts is no thing made: its own event tells it. What a form of the Soul's makes is.
#[test]
fn an_activity_that_starts_is_not_told_as_a_thing_made() {
    let mut l = Log::new();
    let (ground, ada) = (l.ground, Actor::Soul(soul(1)));
    let mut made = |what| {
        let node = l.id();
        let create = Change::Create {
            node,
            kind: l.kinds["souls:cup"].clone(),
            pose: pose(ground, None),
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        };
        l.part(vec![entry(ground, ada, what, vec![create])]);
        node
    };
    made("souls:activity-proposed");
    let cup = made("souls:effect");
    assert_eq!(
        told(&indexed(&l, closed())),
        [
            ("souls:activity-proposed", ground, ada),
            ("souls:effect", ground, ada),
            ("souls:made", cup, ada),
        ]
    );
}

/// Whether `node` is in a closed container in `state`, walked here by hand.
fn shut(state: &State, closed: &ClosedKinds, node: Id) -> bool {
    let mut at = state.nodes[&node].parent;
    while let Some(p) = at {
        let n = &state.nodes[&p];
        if closed.contains(replica::world_model::plain(n.kind.as_str())) {
            return true;
        }
        at = n.parent;
    }
    false
}

/// #8861: the saved bundles of `log`, checked equal to those made again from its store, and each moment of them the
/// world as it stood without what is in a closed container. Gives every bundle's bytes.
fn bundled(log: &Log, closed: &ClosedKinds) -> Vec<Vec<u8>> {
    let store = Memory::default();
    let kind = log.kinds["souls:place"].clone();
    let mut a = Archiver::open(&store, PREFIX, &log.header, log.ground, kind.clone())
        .expect("opens")
        .keeping(closed.clone());
    for (n, p) in log.parts.iter().enumerate() {
        a.push(n as u64, p.clone()).expect("archives");
    }
    a.flush().expect("flushes");
    let fetched = fetch(&store, PREFIX).expect("fetched");
    let stored = stored_bundles(&store, PREFIX, &fetched).expect("stored");
    // As the archive tool makes them again (#8939): with the world's closed kinds.
    let again = rebuild_bundles(&fetched, closed.clone());
    assert_eq!(stored, again.expect("made again"));
    let mut world = State::start(log.ground, kind);
    for p in &log.parts {
        let part = Part::read(p).expect("a part");
        for e in &part.effects {
            world.apply_entry(&log.header, e).expect("applies");
        }
        let at = part.effects.last().expect("an entry").envelope.at;
        let mut open = world.clone();
        open.nodes.retain(|n, _| !shut(&world, closed, *n));
        let inside = |n: &Id| world.nodes.contains_key(n) && shut(&world, closed, *n);
        open.links.retain(|_, l| !l.ends.iter().any(inside));
        let got = seek(&store, PREFIX, &log.header, at)
            .expect("the moment")
            .state;
        let seen = |s: &State| public_snapshot(s, &Redactions::default());
        assert_eq!(seen(&got), seen(&open), "the world at {} s", at / 1_000_000);
    }
    stored.iter().map(|b| b.bytes().to_vec()).collect()
}

fn names(bytes: &[u8], id: Id) -> bool {
    let id = encode(&id.to_value()).expect("bytes");
    bytes.windows(id.len()).any(|w| w == id)
}

/// #8861: a thing put in a closed container goes from the bundles where it lands, and is back, with what it holds,
/// where it is taken out; what stays in there is in none, whatever is done at it, beside it or in one edit with it.
#[test]
fn a_saved_bundle_tells_nothing_of_what_is_in_a_closed_container() {
    let mut l = Log::new();
    let (ground, everyone, world) = (l.ground, Audience::Everyone, Actor::World);
    let ada = Actor::Soul(soul(1));
    let a = l.body(1);
    let chest = l.make("souls:room", ground, everyone, world);
    let ring = l.make("souls:cup", chest, everyone, world);
    let bag = l.make("souls:cup", ground, everyone, world);
    let coin = l.make("souls:cup", bag, everyone, world);
    let tie = l.id();
    let tied = Change::Link {
        link: tie,
        ty: name("souls:seen-with"),
        ends: [bag, coin],
        owner: End::First,
        audience: everyone,
    };
    l.part(vec![entry(bag, ada, "souls:tied", vec![tied])]);
    let set = |node| Change::Set {
        node,
        field: 7,
        to: Value::Uint(3),
        by: None,
    };
    for _ in 0..2 {
        l.carry(bag, (a, Some(1)), ada, key(), vec![]);
        l.carry(bag, (chest, None), ada, key(), vec![]);
        // What is done at what is inside, what an edit makes in there and out here, and a link to it.
        l.part(vec![entry(coin, ada, "souls:form-move", vec![])]);
        l.part(vec![entry(ring, ada, "souls:effect", vec![set(ring)])]);
        let (cup, hidden) = (l.id(), l.id());
        let create = |node, parent: Id| Change::Create {
            node,
            kind: l.kinds["souls:cup"].clone(),
            pose: pose(parent, None),
            audience: everyone,
            fields: BTreeMap::new(),
        };
        let both = vec![create(cup, ground), create(hidden, cup)];
        l.part(vec![entry(ground, world, "souls:made-two", both)]);
        l.carry(cup, (chest, None), world, None, vec![]);
        let link = l.id();
        let to_ring = Change::Link {
            link,
            ty: name("souls:reserves"),
            ends: [a, ring],
            owner: End::First,
            audience: everyone,
        };
        l.part(vec![entry(a, ada, "souls:reached", vec![to_ring])]);
        l.part(vec![entry(
            a,
            ada,
            "souls:let-go",
            vec![Change::Unlink { link }],
        )]);
        // Over a window's edge, so that a bundle starts with the bag in there.
        l.at += 60_000_000;
        l.part(vec![entry(chest, ada, "souls:opened", vec![set(chest)])]);
        l.carry(bag, (a, Some(1)), ada, key(), vec![]);
        l.carry(bag, (ground, None), ada, None, vec![]);
        l.part(vec![entry(coin, ada, "souls:effect", vec![set(coin)])]);
    }
    // The chest itself goes elsewhere, with what is in it.
    l.carry(chest, (a, Some(2)), ada, key(), vec![]);
    l.carry(chest, (ground, None), ada, None, vec![]);

    let told = bundled(&l, &closed());
    assert!(told.len() > 2, "more than one window");
    assert!(!told.iter().any(|b| names(b, ring)), "the ring is in one");
    assert!(told.iter().any(|b| names(b, coin)), "the coin is in none");
    // A world that closes nothing tells it all.
    let open = bundled(&l, &ClosedKinds::default());
    assert!(open.iter().all(|b| names(b, ring)));
}

/// #8870 (4): an event that explains one change in the open and one inside is told; one that explains only the change
/// inside is not, whatever else its entry changes.
#[test]
fn an_event_is_judged_by_the_changes_it_explains() {
    let mut l = Log::new();
    let (ground, everyone, world) = (l.ground, Audience::Everyone, Actor::World);
    let chest = l.make("souls:room", ground, everyone, world);
    // A cup made in the chest, and a change to the chest itself, in the open.
    let mut made = || Change::Create {
        node: l.id(),
        kind: l.kinds["souls:cup"].clone(),
        pose: pose(chest, None),
        audience: everyone,
        fields: BTreeMap::new(),
    };
    let (one, two) = (made(), made());
    l.part(vec![entry(
        chest,
        god(),
        "souls:both",
        vec![one, set(chest)],
    )]);
    let first = Some(Event {
        changes: vec![0],
        ..event("souls:inside-only", BTreeMap::new())
    });
    let list = changes(vec![two, set(chest)]);
    l.part(vec![(chest, god(), everyone, list, first)]);
    let told_now = indexed(&l, closed());
    assert_eq!(told(&told_now), [("souls:both", chest, god())]);
}

/// #8870 (4): a thing that leaves for the chest and comes back within one part is in the open for the rest of it; one
/// that went over the end of a part is judged where it lands, at the time it lands.
#[test]
fn a_return_and_a_landing_are_judged_where_the_thing_ends_up() {
    let mut l = Log::new();
    let (ground, everyone, world) = (l.ground, Audience::Everyone, Actor::World);
    let ada = Actor::Soul(soul(1));
    l.body(1);
    let chest = l.make("souls:room", ground, everyone, world);
    let cup = l.make("souls:cup", ground, everyone, world);
    let (lineage, zone) = (l.header.lineage, l.header.zone);
    let leave = |transfer, node, to: Id| {
        Body::Transfer(TransferRec::Leave {
            transfer,
            node,
            lineage,
            zone,
            pose: pose(to, None),
        })
    };
    let back = |transfer| {
        Body::Transfer(TransferRec::Return {
            transfer,
            reason: name("souls:refused"),
        })
    };
    let t = l.id();
    l.part(vec![
        (cup, ada, everyone, leave(t, cup, chest), None),
        (ground, ada, everyone, back(t), None),
        entry(cup, ada, "souls:form-move", vec![]),
    ]);
    let mut shown = vec![(l.at / 1_000_000, "souls:form-move".to_owned(), cup, ada)];
    // Over the end of a part: into the chest, back into it from a leave for the ground, and out to the ground.
    let bag = l.make("souls:cup", ground, everyone, world);
    let coin = l.make("souls:cup", bag, everyone, world);
    for (to, lands, seen) in [
        (chest, true, false),
        (ground, false, false),
        (ground, true, true),
    ] {
        let t = l.id();
        l.part(vec![(bag, ada, everyone, leave(t, bag, to), None)]);
        let ends = if lands {
            let arrive = TransferRec::Arrive {
                transfer: t,
                carried: Vec::new(),
            };
            (to, ada, everyone, Body::Transfer(arrive), None)
        } else {
            (chest, ada, everyone, back(t), None)
        };
        l.part(vec![ends, entry(coin, ada, "souls:form-move", vec![])]);
        if seen {
            shown.push((l.at / 1_000_000, "souls:form-move".to_owned(), coin, ada));
        }
    }
    assert_eq!(indexed(&l, closed()), shown);
}

/// #8870: a remake blanks only the old files whose span it has reached.
#[test]
fn a_remake_blanks_only_files_it_has_passed() {
    let mut l = Log::new();
    let (ground, ada) = (l.ground, Actor::Soul(soul(1)));
    let a = l.body(1);
    let chest = l.make("souls:room", ground, Audience::Everyone, Actor::World);
    let cup = l.make("souls:cup", ground, Audience::Everyone, Actor::World);
    l.carry(cup, (a, Some(1)), ada, key(), vec![]);
    let day_0 = l.parts.len();
    l.at += replica::history::DAY;
    l.carry(cup, (chest, None), ada, key(), vec![]);
    l.at += replica::history::DAY;
    l.make("souls:cup", ground, Audience::Everyone, ada);

    let store = Memory::default();
    started(&store, &l, ClosedKinds::default());
    let day_1 = format!("{PREFIX}history/everyone/events/00000001");
    let old = store.get(&day_1).expect("get").expect("there").bytes;
    let kind = l.kinds["souls:place"].clone();
    let open = || {
        Archiver::open(Served(&store), PREFIX, &l.header, l.ground, kind.clone())
            .expect("opens")
            .keeping(closed())
    };
    // Half the log: the day the cup went in is not reached, so its file keeps its bytes.
    let mut half = open();
    for (n, p) in l.parts.iter().take(day_0).enumerate() {
        half.push(n as u64, p.clone()).expect("archives");
    }
    half.publish_open().expect("publishes");
    assert_eq!(
        store.get(&day_1).unwrap().unwrap().bytes,
        old,
        "not reached"
    );
}

/// #8939: every bundle object in `store` (not the day indexes), and its bytes.
fn bundle_objects(store: &Memory) -> Vec<(String, Vec<u8>)> {
    let keys = store.list(&format!("{PREFIX}bundles/")).expect("lists");
    keys.into_iter()
        .filter(|k| !k.ends_with("/index"))
        .map(|k| {
            let stored = store.get(&k).expect("get").expect("there").bytes;
            (k, bundle_body(&stored).expect("a bundle"))
        })
        .collect()
}

/// #8939: every row of every day index in `store`, by the index's key.
fn day_rows(store: &Memory) -> Vec<(String, String)> {
    let keys = store.list(&format!("{PREFIX}bundles/")).expect("lists");
    let mut rows = Vec::new();
    for k in keys.into_iter().filter(|k| k.ends_with("/index")) {
        let bytes = store.get(&k).expect("get").expect("there").bytes;
        let ix = replica::history::DayIndex::read(&bytes).expect("a day index");
        rows.extend(ix.bundles.into_iter().map(|(_, key, _)| (k.clone(), key)));
    }
    rows
}

/// #8939: a world whose bundles were made by an older rule, started with one that keeps a closed container's contents:
/// a window that now tells nothing is gone from its day's index and from the store, on a day the remake writes again
/// and on a day it writes nothing at all.
#[test]
fn a_remade_history_keeps_no_old_bundle_of_what_went_inside() {
    let mut l = Log::new();
    let (ground, ada) = (l.ground, Actor::Soul(soul(1)));
    l.body(1);
    let chest = l.make("souls:room", ground, Audience::Everyone, Actor::World);
    let cup = l.make("souls:cup", chest, Audience::Everyone, Actor::World);
    // Two minutes on, a change at the cup in the chest and nothing else: a window of its own.
    l.at += 120_000_000;
    l.part(vec![entry(cup, ada, "souls:effect", vec![set(cup)])]);
    // The next world day, the same and nothing else that day.
    l.at += replica::history::DAY;
    l.part(vec![entry(cup, ada, "souls:effect", vec![set(cup)])]);
    // The day after: a mug is made in the open, so the remake passes both.
    l.at += replica::history::DAY;
    l.make("souls:cup", ground, Audience::Everyone, ada);

    let store = Memory::default();
    started(&store, &l, ClosedKinds::default());
    let naming = |store: &Memory| -> Vec<String> {
        bundle_objects(store)
            .into_iter()
            .filter(|(_, b)| names(b, cup))
            .map(|(k, _)| k)
            .collect()
    };
    let day_1 = format!("{PREFIX}bundles/00000001/");
    let old = naming(&store);
    assert!(
        old.len() >= 3,
        "the old rule told the cup in each window: {old:?}"
    );
    assert!(
        day_rows(&store)
            .iter()
            .any(|(ix, _)| ix.starts_with(&day_1)),
        "and day 1 had a row"
    );

    started(&store, &l, closed());
    assert_eq!(
        naming(&store),
        Vec::<String>::new(),
        "no bundle left tells the cup"
    );
    let objects: Vec<String> = bundle_objects(&store).into_iter().map(|(k, _)| k).collect();
    let rows = day_rows(&store);
    assert!(
        !rows.iter().any(|(ix, _)| ix.starts_with(&day_1)),
        "day 1's index names nothing: {rows:?}"
    );
    for (_, key) in &rows {
        assert!(objects.contains(key), "{key} is named and there");
    }
    assert_eq!(rows.len(), objects.len(), "every bundle there is named");
    // Made again from the archive, the same bundles; started once more, the same store.
    let fetched = fetch(&store, PREFIX).expect("fetched");
    let stored = stored_bundles(&store, PREFIX, &fetched).expect("stored");
    let again = rebuild_bundles_with_redactions(&fetched, Redactions::default(), closed());
    assert_eq!(stored, again.expect("made again"));
    let before = store.list(PREFIX).expect("lists");
    started(&store, &l, closed());
    assert_eq!(store.list(PREFIX).expect("lists"), before);
}

fn reserves(link: Id, ends: [Id; 2]) -> Change {
    Change::Link {
        link,
        ty: name("souls:reserves"),
        ends,
        owner: End::First,
        audience: Audience::Everyone,
    }
}

/// #8938 (3): a link a body in the open owns to a thing, made before the thing went into a closed container or while
/// it was in there, is in the saved bundles again from where the thing is taken out, and ends there as any link.
#[test]
fn a_link_owned_in_the_open_is_in_the_bundles_again_when_its_end_comes_out() {
    let mut l = Log::new();
    let (ground, everyone, world) = (l.ground, Audience::Everyone, Actor::World);
    let ada = Actor::Soul(soul(1));
    let a = l.body(1);
    let chest = l.make("souls:room", ground, everyone, world);
    let mug = l.make("souls:cup", ground, everyone, world);
    let (before, during) = (l.id(), l.id());
    let reach = |link| entry(a, ada, "souls:reached", vec![reserves(link, [a, mug])]);
    l.part(vec![reach(before)]);
    l.carry(mug, (chest, None), ada, key(), vec![]);
    l.part(vec![reach(during)]);
    l.carry(mug, (ground, None), ada, None, vec![]);
    // Over a window's edge, so that a bundle starts with both links.
    l.at += 60_000_000;
    let ends = vec![
        Change::Unlink { link: before },
        Change::Unlink { link: during },
    ];
    l.part(vec![entry(a, ada, "souls:let-go", ends)]);

    let told = bundled(&l, &closed());
    assert!(told.len() > 1, "more than one window");
    let last = told.last().expect("a bundle");
    assert!(names(last, before) && names(last, during));
}

/// #8938 (1): a mug the public saw leave for a bag, when the bag lands in a closed container before the mug does, and
/// a coin it saw leave a bag that comes back to the bag in there: the bundler goes on, and tells neither inside.
#[test]
fn a_flight_whose_ends_went_into_a_closed_container_does_not_stop_the_bundler() {
    let mut l = Log::new();
    let (ground, everyone, world) = (l.ground, Audience::Everyone, Actor::World);
    let ada = Actor::Soul(soul(1));
    l.body(1);
    let chest = l.make("souls:room", ground, everyone, world);
    let (lineage, zone) = (l.header.lineage, l.header.zone);
    let leave = |transfer, node, to: Id| {
        let pose = pose(to, None);
        Body::Transfer(TransferRec::Leave {
            transfer,
            node,
            lineage,
            zone,
            pose,
        })
    };
    let arrive = |transfer| {
        let carried = Vec::new();
        Body::Transfer(TransferRec::Arrive { transfer, carried })
    };
    let back = |transfer| {
        let reason = name("souls:refused");
        Body::Transfer(TransferRec::Return { transfer, reason })
    };
    for returns in [false, true] {
        let bag = l.make("souls:cup", ground, everyone, world);
        let thing = l.make(
            "souls:cup",
            if returns { bag } else { ground },
            everyone,
            world,
        );
        let (t, b) = (l.id(), l.id());
        let (to, ends) = if returns {
            (ground, back(t))
        } else {
            (bag, arrive(t))
        };
        l.part(vec![
            (thing, ada, everyone, leave(t, thing, to), None),
            (bag, ada, everyone, leave(b, bag, chest), None),
            (chest, ada, everyone, arrive(b), None),
            (bag, ada, everyone, ends, None),
        ]);
    }
    assert!(!bundled(&l, &closed()).is_empty());
}

/// #8938 (2): an arrive from another zone that carries a closed container, a thing in it and that thing's link to the
/// container does not stop the bundler, and no bundle holds the thing's id.
#[test]
fn a_carried_link_with_an_end_inside_does_not_stop_the_bundler() {
    let mut l = Log::new();
    let (ground, everyone, world) = (l.ground, Audience::Everyone, Actor::World);
    let (chest, ring, link, transfer) = (l.id(), l.id(), l.id(), l.id());
    let create = |node, kind: &str, parent: Id| Change::Create {
        node,
        kind: l.kinds[kind].clone(),
        pose: pose(parent, None),
        audience: everyone,
        fields: BTreeMap::new(),
    };
    let carried = vec![
        create(chest, "souls:room", ground),
        create(ring, "souls:cup", chest),
        reserves(link, [ring, chest]),
    ];
    let Body::Changes(carried) = changes(carried) else {
        unreachable!()
    };
    let arrive = Body::Transfer(TransferRec::Arrive { transfer, carried });
    l.part(vec![(ground, world, everyone, arrive, None)]);
    let told = bundled(&l, &closed());
    assert!(!told.iter().any(|b| names(b, ring)));
}

/// What the public's copy must be of `world`, flights or not (#8938): every node in the open as the world has it; no
/// node that is inside; every link of a node in the open whose ends the copy has; no link the world lacks or with an
/// end inside; no flight the world has ended.
fn whole(world: &State, public: &State, closed: &ClosedKinds, at: &str) {
    let flying = |n: &Id| world.in_flight.values().any(|f| f.nodes.contains_key(n));
    let open = |n: &Id| world.nodes.contains_key(n) && !shut(world, closed, *n);
    for (id, n) in world.nodes.iter().filter(|(id, _)| open(id)) {
        assert_eq!(public.nodes.get(id), Some(n), "{at}: a node in the open");
    }
    for id in public.nodes.keys() {
        assert!(open(id) || flying(id), "{at}: the copy has {id:?}");
    }
    for (id, l) in world.links.iter() {
        let owner = l.ends[usize::from(l.owner == End::Second)];
        let has =
            |n: &Id| public.nodes.contains_key(n) || !(world.nodes.contains_key(n) || flying(n));
        if open(&owner) && l.ends.iter().all(has) {
            assert_eq!(public.links.get(id), Some(l), "{at}: a link in the open");
        }
    }
    for (id, l) in public.links.iter() {
        let carried = |f: &replica::effects::Flight| f.links.get(id) == Some(l);
        let there = world.links.get(id) == Some(l) || world.in_flight.values().any(carried);
        let inside = |n: &Id| world.nodes.contains_key(n) && !open(n);
        assert!(
            there && !l.ends.iter().any(inside),
            "{at}: the copy has link {id:?}"
        );
    }
    for t in public.in_flight.keys() {
        assert!(
            world.in_flight.contains_key(t),
            "{at}: the copy has flight {t:?}"
        );
    }
}

/// #8938: random histories with a closed kind, links, returns and flights over the ends of parts, fed as the bundler
/// feeds them: the public's copy refuses nothing it is told, and after each part is the world without what is inside.
#[test]
fn random_histories_never_stop_the_public_copy_nor_part_it_from_the_world() {
    let runs = [1, 2, 3, 4].map(|s| (s, false));
    for (seed, private) in runs.into_iter().chain([1, 4, 5, 8].map(|s| (s, true))) {
        let w = script::world(2, 5, None);
        let kinds = ["souls:body", "souls:cup", "souls:room"].map(|k| w.kinds[k].clone());
        let mut tree = w.tree;
        archive::changes::base(&w.header, &mut tree).expect("a base");
        let (mut shown, mut public) = Shown::new(tree.to_state(), closed());
        let mut history = Changes::new(seed, w.header.clone(), tree, kinds.to_vec());
        if private {
            history = history.private();
        }
        for n in 0..300 {
            let at = format!("seed {seed}, private {private}, part {n}");
            let part = Part::read(&history.next_part()).expect("a part");
            for e in &part.effects {
                let told = shown.follow(&w.header, e, &public).expect("followed");
                for t in told.as_deref().unwrap_or(std::slice::from_ref(e)) {
                    public.next = t.envelope.sequence;
                    let taken = public.apply_entry(&w.header, t);
                    taken.unwrap_or_else(|r| {
                        panic!("{at}: the copy refuses, {}: {}", r.name, r.detail)
                    });
                }
                public.next = e.envelope.sequence + 1;
            }
            whole(shown.world(), &public, &closed(), &at);
        }
    }
}

/// #8870 (2): a damaged record, two things each made inside the other, ends with the state's named refusal: the
/// archiver's walk up the containers ends at a node it passed (#8907) and never hangs. What came before it stays
/// archived: the archiver flushes and its index is the one made again from its store.
#[test]
fn a_record_of_two_things_each_inside_the_other_is_refused_by_name() {
    let mut log = Log::new();
    let ground = log.ground;
    let room = log.make("souls:room", ground, Audience::Everyone, god());
    let (a, b) = (log.id(), log.id());
    let inside = |node: Id, parent: Id| Change::Create {
        node,
        kind: log.kinds["souls:cup"].clone(),
        pose: pose(parent, None),
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let both = changes(vec![inside(a, b), inside(b, a)]);
    log.part(vec![(
        room,
        god(),
        Audience::Everyone,
        both,
        says("souls:made", 2),
    )]);
    let store = Memory::default();
    let kind = log.kinds["souls:place"].clone();
    let mut archiver = Archiver::open(&store, PREFIX, &log.header, log.ground, kind)
        .expect("opens")
        .keeping(closed());
    archiver.push(0, log.parts[0].clone()).expect("the room");
    let refused = archiver
        .push(1, log.parts[1].clone())
        .expect_err("the damaged record");
    println!("#8870: two things each made inside the other: {refused:?}");
    assert_eq!(refused.name, "not-own-node", "{refused:?}");
    archiver.flush().expect("what came before is archived");
    let fetched = fetch(&store, PREFIX).expect("fetched");
    let again = rebuild_views_with_redactions(&fetched, Redactions::default(), closed())
        .expect("made again");
    assert!(!again.is_empty(), "the room's part is indexed");
}
