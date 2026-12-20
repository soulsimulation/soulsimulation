//! A seeded history of things that change hands while links come and go (#8851): what the archiver is compared on,
//! one build against another and live against made again. Links of a body to its Soul and of a member to its crew are
//! made, taken away, made again under the same id and dropped with the node at their end; things go between a Soul, a
//! crew, the ground and one another, some over the end of a part, some back again.

use std::collections::BTreeMap;
use std::sync::Arc;

use directoryd::directory::store::{Memory, Store};
use replica::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Event, Header, Part, Rest, TransferRec,
};
use replica::encode::{Name, Value, encode};
use replica::history::events::{ClosedKinds, EventIndex};
use replica::ids::{Id, Scope, Version, sha256};
use replica::pose::{Frame, Pose, Quat, Support, Vec3};
use replica::tree::Tree;
use replica::views::Redactions;
use replica::world_model::{Audience, End, plain};

use crate::{Archiver, Base, R, Shared, fetch, rebuild_views_with_redactions, refuse};

const PREFIX: &str = "worlds/changes/";

/// The types its links are of: the two the index reads, plain and pinned to a revision, and one it does not.
const TYPES: [&str; 5] = [
    "souls:body-of",
    "souls:member",
    "souls:owns",
    "souls:body-of@1220abababababababababababababababababababababababababababababababab",
    "souls:member@1220abababababababababababababababababababababababababababababababab",
];

pub struct Changes {
    seed: u64,
    ids: u64,
    at: i64,
    header: Header,
    /// The world as the history leaves it.
    pub tree: Tree,
    kinds: Vec<Name>,
    root: Id,
    bodies: Vec<Id>,
    things: Vec<Id>,
    crews: Vec<Id>,
    links: Vec<Change>,
    /// Links that are gone, to be made again as they were.
    gone: Vec<Change>,
    /// Transfers an earlier part began: each one's id, where it came from and where it goes.
    flights: Vec<(Id, Id, Id)>,
    /// Whether some things are made for one audience, not everyone (#8908): what is public of them, in a flight whose
    /// root is not, is archived among the opaque nodes and links.
    private: bool,
    /// Flights begun whose root is not public and that hold a public node: what the archive keeps as opaque.
    pub opaque: usize,
}

/// The audience a private history makes some things for.
fn private() -> Audience {
    Audience::Of(Id::new(Scope([0x7b; 16]), 1).expect("an id"))
}

type Entry = (Id, Body, Option<Event>);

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

pub fn pose(node: Id, slot: Option<u64>) -> Pose {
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

pub fn soul(n: u64) -> Id {
    Id::new(Scope([0x50; 16]), n).expect("a Soul")
}

/// One part's bytes, `entries` in order from `next`, by `actor` at `at`, for everyone.
pub fn part(header: &Header, next: u64, at: i64, actor: Actor, entries: Vec<Entry>) -> Vec<u8> {
    let entries = entries.into_iter().map(|e| (e, Audience::Everyone));
    part_for(header, next, at, actor, entries.collect())
}

/// One part's bytes, `entries` in order from `next`, by `actor` at `at`, each for its audience.
pub fn part_for(
    header: &Header,
    next: u64,
    at: i64,
    actor: Actor,
    entries: Vec<(Entry, Audience)>,
) -> Vec<u8> {
    let effects = entries.into_iter().zip(next..);
    let effects = effects.map(|(((node, body, event), audience), sequence)| {
        let envelope = Envelope {
            sequence,
            at,
            cause: Cause::World,
            actor,
            audience,
            node,
        };
        let e = Effect {
            envelope,
            body,
            events: event.map(|e| vec![e]),
            rest: Rest::new(),
        };
        e.to_value()
    });
    encode(&Value::Map(BTreeMap::from([
        (1, Value::Bytes(header.hash().to_bytes())),
        (2, Value::Array(effects.collect())),
    ])))
    .expect("bytes")
}

/// The crew's word, at the crew, of whose body holds which grip of `load`.
pub fn grips(crew: Id, load: Id, by: &[Id]) -> Entry {
    let holds = by
        .iter()
        .map(|b| Value::Map(BTreeMap::from([(1, b.to_value())])))
        .collect();
    let event = Event {
        name: Name::new("souls:carry-grips").expect("a name"),
        fields: BTreeMap::from([
            (1, crew.to_value()),
            (2, load.to_value()),
            (6, Value::Array(holds)),
        ]),
        changes: Vec::new(),
        rest: Rest::new(),
    };
    (crew, changes(Vec::new()), Some(event))
}

impl Changes {
    /// A history that goes on from `tree`, what it makes of `kinds`, the same for the same `seed`.
    pub fn new(seed: u64, header: Header, tree: Tree, kinds: Vec<Name>) -> Changes {
        let root = tree.node(tree.root()).expect("the root").id();
        Changes {
            seed: seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1,
            ids: 0,
            at: 0,
            header,
            tree,
            kinds,
            root,
            bodies: Vec::new(),
            things: Vec::new(),
            crews: Vec::new(),
            links: Vec::new(),
            gone: Vec::new(),
            flights: Vec::new(),
            private: false,
            opaque: 0,
        }
    }

    /// The same history, with some things made for one audience.
    pub fn private(mut self) -> Changes {
        self.private = true;
        self
    }

    /// `node`'s audience in the world as it stands; everyone's for one not in it.
    fn audience(&self, node: Id) -> Audience {
        let n = self.tree.handle(node).and_then(|h| self.tree.node(h));
        n.map_or(Audience::Everyone, |n| n.audience())
    }

    /// The audience of the entry `node` writes, `body`: what the tree checks it against.
    fn entry_audience(&self, node: Id, body: &Body) -> Audience {
        match body {
            Body::Changes(cs) => match cs.first().map(|c| &c.change) {
                Some(Change::Create { audience, .. } | Change::Link { audience, .. }) => *audience,
                Some(Change::Unlink { link }) => {
                    self.tree.link(*link).map_or(Audience::Everyone, |l| l.3)
                }
                Some(Change::Remove { node }) => self.audience(*node),
                _ => Audience::Everyone,
            },
            Body::Transfer(TransferRec::Leave { node, .. }) => self.audience(*node),
            Body::Transfer(TransferRec::Arrive { transfer, .. }) => self
                .tree
                .flight(*transfer)
                .and_then(|f| f.nodes.get(&f.root).map(|n| n.audience))
                .unwrap_or(Audience::Everyone),
            _ => self.audience(node),
        }
    }

    fn below(&mut self, n: usize) -> usize {
        self.seed ^= self.seed >> 12;
        self.seed ^= self.seed << 25;
        self.seed ^= self.seed >> 27;
        (self.seed.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 33) as usize % n
    }

    /// A new id, not in order: the first of two links at a body is not always the older.
    fn id(&mut self) -> Id {
        self.ids += 1;
        let high = self.below(1 << 20) as u64;
        Id::new(Scope([0x78; 16]), high << 24 | self.ids).expect("an id")
    }

    fn pick(&mut self, of: &[Id]) -> Id {
        match of.len() {
            0 => self.root,
            n => of[self.below(n)],
        }
    }

    fn node(&mut self) -> Id {
        let all = [&self.bodies[..], &self.things[..], &self.crews[..]].concat();
        self.pick(&all)
    }

    fn create(&mut self, parent: Id) -> (Id, Change) {
        self.create_for(parent, Audience::Everyone)
    }

    fn create_for(&mut self, parent: Id, audience: Audience) -> (Id, Change) {
        let (node, n) = (self.id(), self.kinds.len());
        let create = Change::Create {
            node,
            kind: self.kinds[self.ids as usize % n].clone(),
            pose: pose(parent, None),
            audience,
            fields: BTreeMap::new(),
        };
        (node, create)
    }

    fn link(&mut self, ty: &str, ends: [Id; 2], owner: End) -> Change {
        // A private history's link is its owning node's audience, as the tree asks of the entry that makes it.
        let audience = if self.private {
            self.audience(ends[usize::from(owner == End::Second)])
        } else {
            Audience::Everyone
        };
        Change::Link {
            link: self.id(),
            ty: Name::new(ty).expect("a name"),
            ends,
            owner,
            audience,
        }
    }

    /// The link's id and the node that owns it.
    fn owned(link: &Change) -> (Id, Id) {
        match link {
            Change::Link {
                link, ends, owner, ..
            } => (*link, ends[usize::from(*owner == End::Second)]),
            _ => unreachable!("a link"),
        }
    }

    /// The history's next part, as the log holds it. One the tree refuses (a node put into itself, a link whose node
    /// is gone) is passed over for another.
    pub fn next_part(&mut self) -> Vec<u8> {
        for _ in 0..100_000 {
            let actor = match self.below(8) {
                0 => Actor::World,
                1 => Actor::Creator(Id::new(Scope([0xc0; 16]), 0).expect("an id")),
                n => Actor::Soul(soul(n as u64 % 4)),
            };
            let entries = self.propose();
            let entries = entries
                .into_iter()
                .map(|e| {
                    let a = self.entry_audience(e.0, &e.1);
                    (e, a)
                })
                .collect();
            let bytes = part_for(
                &self.header,
                self.tree.next(),
                self.at + 1_000_000,
                actor,
                entries,
            );
            let read = Part::read(&bytes).expect("a part");
            if self.tree.apply(&self.header, &read).is_ok() {
                self.at += 1_000_000;
                self.follow(&read);
                return bytes;
            }
        }
        panic!("seed {}: the tree took none of 100,000 parts", self.seed)
    }

    fn propose(&mut self) -> Vec<Entry> {
        match self.below(16) {
            0 => {
                let (body, create) = self.create(self.root);
                let n = self.below(6) as u64;
                let of = self.link(TYPES[0], [body, soul(n)], End::First);
                vec![(self.root, changes(vec![create, of]), None)]
            }
            1 | 2 => {
                let mut parent = if self.below(3) == 0 {
                    self.node()
                } else {
                    self.root
                };
                let audience = if !self.private {
                    Audience::Everyone
                } else if self.below(3) == 0 {
                    private()
                } else {
                    // A public thing in a private one, now and then: a flight of the private one holds it.
                    let hidden: Vec<Id> = (self.things.iter())
                        .filter(|t| self.audience(**t) != Audience::Everyone)
                        .copied()
                        .collect();
                    if !hidden.is_empty() && self.below(2) == 0 {
                        parent = self.pick(&hidden);
                    }
                    Audience::Everyone
                };
                let (_, create) = self.create_for(parent, audience);
                vec![(parent, changes(vec![create]), None)]
            }
            3 => {
                let (crew, create) = self.create(self.root);
                let mut out = vec![(self.root, changes(vec![create]), None)];
                for _ in 0..2 {
                    let bodies = self.bodies.clone();
                    let body = self.pick(&bodies);
                    let member = self.link(TYPES[1], [body, crew], End::First);
                    out.push((body, changes(vec![member]), None));
                }
                out
            }
            4 | 5 => {
                let (a, n) = (self.node(), self.below(6) as u64);
                let b = if self.below(2) == 0 {
                    soul(n)
                } else {
                    self.node()
                };
                let ty = TYPES[self.below(TYPES.len())];
                let (ends, owner) = if self.below(2) == 0 {
                    ([a, b], End::First)
                } else {
                    ([b, a], End::Second)
                };
                vec![(a, changes(vec![self.link(ty, ends, owner)]), None)]
            }
            6 | 7 if !self.links.is_empty() => {
                let n = self.below(self.links.len());
                let (link, owner) = Self::owned(&self.links[n]);
                vec![(owner, changes(vec![Change::Unlink { link }]), None)]
            }
            8 if !self.gone.is_empty() => {
                let n = self.below(self.gone.len());
                let again = self.gone[n].clone();
                vec![(Self::owned(&again).1, changes(vec![again]), None)]
            }
            9 => {
                let node = self.node();
                vec![(node, changes(vec![Change::Remove { node }]), None)]
            }
            10 if !self.flights.is_empty() => {
                let n = self.below(self.flights.len());
                let (transfer, from, to) = self.flights[n];
                if self.below(3) == 0 {
                    let reason = Name::new("souls:refused").expect("a name");
                    let back = TransferRec::Return { transfer, reason };
                    vec![(from, Body::Transfer(back), None)]
                } else {
                    vec![(to, arrive(transfer), None)]
                }
            }
            _ => self.carry(),
        }
    }

    /// A thing, or now and then a body, to a body, a crew, the ground or another thing; by a crew, with its word of
    /// who holds it; or only on its way, to land in a later part.
    fn carry(&mut self) -> Vec<Entry> {
        let things = if self.below(8) == 0 {
            self.bodies.clone()
        } else {
            self.things.clone()
        };
        let (node, transfer) = (self.pick(&things), self.id());
        let to = match self.below(8) {
            0..=2 => self.pick(&self.bodies.clone()),
            3 | 4 => self.pick(&self.crews.clone()),
            5 => self.node(),
            _ => self.root,
        };
        let slot = (to != self.root && self.below(5) > 0).then_some(1 + self.ids);
        let leave = Body::Transfer(TransferRec::Leave {
            transfer,
            node,
            lineage: self.header.lineage,
            zone: self.header.zone,
            pose: pose(to, slot),
        });
        let mut out = vec![(node, leave, None)];
        if self.below(10) > 0 {
            out.push((to, arrive(transfer), None));
            if self.below(3) == 0 {
                let (crews, bodies) = (self.crews.clone(), self.bodies.clone());
                let crew = if self.crews.contains(&to) {
                    to
                } else {
                    self.pick(&crews)
                };
                let by = [self.pick(&bodies), self.pick(&bodies)];
                out.push(grips(crew, node, &by));
            }
        }
        out
    }

    /// Keeps what there is to change next in step with the tree, which has taken `part`.
    fn follow(&mut self, part: &Part) {
        for e in &part.effects {
            match &e.body {
                Body::Changes(list) => {
                    for c in list {
                        match &c.change {
                            Change::Create { node, .. } => {
                                let made = |ty: &str| {
                                    let mut all = part.effects.iter().flat_map(|e| match &e.body {
                                        Body::Changes(l) => l.as_slice(),
                                        _ => &[],
                                    });
                                    all.any(|c| {
                                        matches!(&c.change, Change::Link { ty: t, ends, .. }
                                            if t.as_str() == ty && ends.contains(node))
                                    })
                                };
                                if made(TYPES[0]) {
                                    self.bodies.push(*node);
                                } else if made(TYPES[1]) {
                                    self.crews.push(*node);
                                } else {
                                    self.things.push(*node);
                                }
                            }
                            link @ Change::Link { .. } => self.links.push(link.clone()),
                            _ => {}
                        }
                    }
                }
                Body::Transfer(TransferRec::Leave {
                    transfer,
                    node,
                    pose,
                    ..
                }) => {
                    let state = self.tree.to_state();
                    let from = state.in_flight.get(transfer).and_then(|f| {
                        let root = f.nodes.get(node)?;
                        root.parent
                    });
                    if let Some(f) = state.in_flight.get(transfer)
                        && f.nodes
                            .get(node)
                            .is_some_and(|n| n.audience != Audience::Everyone)
                        && f.nodes.values().any(|n| n.audience == Audience::Everyone)
                    {
                        self.opaque += 1;
                    }
                    self.flights
                        .extend(from.map(|from| (*transfer, from, pose.frame.node)));
                }
                _ => {}
            }
        }
        let state = self.tree.to_state();
        let flying = |id: &Id| state.in_flight.values().any(|f| f.nodes.contains_key(id));
        for list in [&mut self.bodies, &mut self.things, &mut self.crews] {
            list.retain(|id| state.nodes.contains_key(id) || flying(id));
        }
        self.flights.retain(|f| state.in_flight.contains_key(&f.0));
        let here = |l: &Change| {
            let id = Self::owned(l).0;
            let aloft = state.in_flight.values().any(|f| f.links.contains_key(&id));
            state.links.contains_key(&id) || aloft
        };
        let (kept, gone): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.links).into_iter().partition(here);
        self.links = kept;
        self.gone.retain(|l| !here(l));
        self.gone.extend(gone);
    }
}

pub fn arrive(transfer: Id) -> Body {
    Body::Transfer(TransferRec::Arrive {
        transfer,
        carried: Vec::new(),
    })
}

/// `tree` as a saved state an archive opens from.
pub fn base(header: &Header, tree: &mut Tree) -> R<Base> {
    static DIRS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = DIRS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("archive-changes-{}-{n}", std::process::id()));
    let version = Version {
        lineage: header.lineage,
        zone: header.zone,
        epoch: header.epoch,
        sequence: tree.next(),
    };
    let mut saved = sim::checkpoint::Checkpoints::open(&dir, 1, Default::default())?;
    saved.take(tree, version, 0, b"changes")?;
    saved.wait()?;
    let bytes = std::fs::read(dir.join(format!("ckpt-{:020}", 0)));
    let _ = std::fs::remove_dir_all(&dir);
    Base::read(
        header.stored(),
        &bytes.or_else(|e| refuse("io", e.to_string()))?,
    )
}

/// What an archive of a history is: the SHA-256 of every key and object in its store, and how many rows of each kind
/// its event index has.
#[derive(Debug, PartialEq, Eq)]
pub struct Archived {
    pub sum: String,
    /// The same of the store without its bundles: what the archiver writes, but not what the bundler does (#8907).
    pub plain: String,
    pub rows: BTreeMap<String, usize>,
    /// Flights begun whose root is not public and that hold a public node.
    pub opaque: usize,
}

/// Archives `parts` parts of the history of `seed` from the saved state of `tree`, opened again half-way as a restart
/// does. The last of `kinds` is a closed container. The index made again from the store must be the live one.
pub fn archived(
    seed: u64,
    header: &Header,
    tree: Tree,
    kinds: Vec<Name>,
    parts: u64,
) -> R<Archived> {
    archived_with(seed, header, tree, kinds, parts, false)
}

/// [`archived`] of a history in which some things are made for one audience, not everyone (#8908).
pub fn archived_private(
    seed: u64,
    header: &Header,
    tree: Tree,
    kinds: Vec<Name>,
    parts: u64,
) -> R<Archived> {
    archived_with(seed, header, tree, kinds, parts, true)
}

fn archived_with(
    seed: u64,
    header: &Header,
    mut tree: Tree,
    kinds: Vec<Name>,
    parts: u64,
    private: bool,
) -> R<Archived> {
    let base = base(header, &mut tree)?;
    let closed: ClosedKinds = Arc::new(
        kinds
            .last()
            .map(|k| plain(k.as_str()).to_owned())
            .into_iter()
            .collect(),
    );
    let mut world = Changes::new(seed, header.clone(), tree, kinds);
    if private {
        world = world.private();
    }
    let store = Shared(Arc::new(Memory::default()));
    let none = Redactions::default;
    let open = || {
        Archiver::open_based_with_redactions(store.clone(), PREFIX, &base, none(), closed.clone())
    };
    let mut a = open()?;
    for n in 0..parts {
        if n == parts / 2 {
            a.flush()?;
            a = open()?;
        }
        a.push(n, world.next_part())?;
    }
    a.flush()?;
    let again = rebuild_views_with_redactions(&fetch(&store, PREFIX)?, none(), closed.clone())?;
    let mut rows = BTreeMap::new();
    for (key, bytes) in &again {
        let live = store.get(&format!("{PREFIX}{key}"))?.map(|o| o.bytes);
        if live.as_ref() != Some(bytes) {
            return refuse("index-differs", format!("{key} made again"));
        }
        if key.contains("/events/") {
            for r in EventIndex::read(bytes)?.rows {
                *rows.entry(r.kind.as_str().to_owned()).or_default() += 1;
            }
        }
    }
    let (mut all, mut plain) = (Vec::new(), Vec::new());
    for key in store.0.keys() {
        let bytes = store.get(&key)?.map(|o| o.bytes).unwrap_or_default();
        let mut one = key.as_bytes().to_vec();
        one.extend((bytes.len() as u64).to_le_bytes());
        one.extend(bytes);
        if !key.contains("/bundles/") {
            plain.extend(&one);
        }
        all.extend(one);
    }
    Ok(Archived {
        sum: replica::encode::to_hex(&sha256(&all)),
        plain: replica::encode::to_hex(&sha256(&plain)),
        rows,
        opaque: world.opaque,
    })
}
