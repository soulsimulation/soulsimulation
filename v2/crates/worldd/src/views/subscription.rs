//! Subscriptions (Engine v2 R4, #2698; `v2/docs/views.md` rules 6 and 7): a client holds a set of scopes, asks for
//! a level and declares a byte budget a world second. In a crowd it receives the bodies that matter to it in full and
//! the rest as counts by cell, and never more than its budget in any world second.
//!
//! 1. **A set of scopes, never one.** A scope is a node held for good ([`Scope::Node`]) or the room a body stands in
//!    ([`Scope::Follow`]). When the body changes room the new node is added (and its counts sent) before the old one
//!    is dropped, both named in the stream. E1's world-wide index and a scope of one named Soul join this set later.
//! 2. **The interest set is a fact of the world** (`interest.rs`): the same under any load and any budget. Only what
//!    is sent of it changes with the level: `full` every entry of a body in the set, on the tick it is read; `sampled`
//!    one entry a body a world second, and every one that is not a plain motion sample or hands motion off; `outline`
//!    who entered and left the set; `counts` nothing of it.
//!    An entry is of the bodies it changes; one that changes nothing, of the first body an event names in field 1 (a
//!    move's start and end). What an order tells its own Soul (`sim::orders::TO_ITS_SOUL`: its record, its place in
//!    a line, what it is offered, its end) names the order there and no body: it is the entry of the body it is
//!    written on, sent to that body's Soul alone, whoever stands near (#9143), at any level: it goes in rule 5's queue
//!    (#9271). Any other entry that names no body is sent to nobody as an entry.
//! 3. **The rest of a scope's node** is sent once a world second: counts by cell at `full`, `sampled` and `outline`,
//!    the node's one count at `counts`. Each node's is encoded once for every subscriber. The counts by cell go as
//!    the cells that changed since the last world second ([`Kind::Changes`]); the whole table ([`Kind::Cells`]) only
//!    when the node is added, after a second whose counts were not sent (a resync), or when the grid's size changes
//!    (#3151). The grid is [`GRID`] times N16's cells.
//! 4. **The budget holds in every world second.** Each second the hub reckons what every level would have cost; at the
//!    second's end it grants the highest level, from the one asked for down, whose busiest second of the last
//!    [`WINDOW`] fits the budget (T7's [`grant`]), and names a change in the stream: `{1: level}`, or with `2: level
//!    asked, 3: "souls:over-budget"` when lowered. Within a second, detail that would pass the budget is not sent:
//!    the next second opens with a marked gap, `{1: 8, 2: second, 3: items not sent}`.
//! 5. **Addressed events have their own queue** ([`Hub::address`]: a receipt, an utterance to this Soul, from inside
//!    the set or from outside it, E13): sent first, never merged and never dropped. One that does not fit this second
//!    waits for the next. Grants, scope changes and gaps travel in the same queue, and so does what an order tells
//!    its own Soul (#9271): as an entry (`{1: 1, 2: entry}`), to each subscription of that Soul that follows the body,
//!    and never as detail too, so it arrives once at every level, a crowd's `outline` and `counts` included. An utterance (`souls:said`, B11) is
//!    addressed by the hub itself from the log's part (#3231): its whole entry, to each subscription that follows one
//!    of the hearers the entry records, and to no other; nothing is worked out again. It goes as `{1: 9, 2: entry, 3:
//!    words}`, the words read from K16 for that subscriber's audiences, and left out when it may not read them (C6,
//!    #3390). An entry that records no hearers (a `say` on a world whose tick does not work them out yet, C5 #3369) is
//!    heard by the bodies within its reach in the tier's own index, the one interest sets read. Who hears a public
//!    `say` is the activity, not distance (#5880): one by a member of an activity that holds another member is heard
//!    by the members of its activities within `words::CIRCLE_REACH_MM` (30 m, over the floor they share) and by no one
//!    else, however near; a member is a body holding a `souls:member` link to the activity, or one of an activity
//!    kind's role links on its thing (B10: a lecture's speaker and listeners, written by its forms, [`Hub::roles`]);
//!    whoever the world recorded near it at write (the sim's `speech::said_by` Talk rule, by distance, which stays the
//!    entry's public record). One in no such activity (a hail, an asker alone in its pending offer) is heard by the
//!    hearers recorded, or within the say's reach when none are, and by those who sit facing it (#12145,
//!    [`Hub::round`]). A turn into an activity (recorded hearers, the say's
//!    reach) is heard by those of its hearers within the circle's reach of the speaker's floor node, so a member on
//!    another floor or farther hears it no more. Shouts and whispers keep their reach. The record itself stays public:
//!    its entry is in the log whoever heard it. The speaker's own copy always comes back to it, even off any floor, and
//!    counts the others who heard it (`4: count`, [`replica::speech::HEARD_BY`]). #8719: a public line said to a
//!    named Soul (the addressee its entry records, `replica::speech::addressee`) also reaches that Soul when it is
//!    within the say's reach, member or not, and nobody else besides; the speaker's own copy then says whether it did
//!    (`5: 1|0`, [`replica::speech::HEARD_TO`]). Of a Soul hidden in a closed container that only naming it reached,
//!    it counts nothing and says "not heard", as of one far off, kept out or not there; a hidden Soul the line reaches
//!    without its name (a member of the speaker's circle, counted already) reads "heard", as a visible one does. So for
//!    open and hidden speakers alike, naming a Soul never tells whether it hides (#8962). A private turn takes no addressee. An offer goes to the
//!    bodies asked, its answer to the asker, and its lapse to the bodies it names too
//!    (`replica::activity::addressed`); an activity's join, start, leave, end and carry set-down
//!    (and why its load may not come down yet, #8109, or it or a member's leave waits, #9545:
//!    `replica::activity::TO_MEMBERS`, 0.135) to its members wherever they stand: those it held as the entry was
//!    written and those the entry joins, and its end to those who left it before too. Why a load may not come down
//!    goes to the bodies it names in the way as well, where everybody may see the load (#10083). A word for one member (that it
//!    holds nothing of its crew's part, that its hold is kept, #9552: `replica::activity::to_one`) goes to that one.
//!
//! 6. **Audience** (T7 rule 5, T8): a subscriber is sent the public entries and those of the audience ids it is in
//!    ([`Hub::subscribe_as`]; the gateway resolves them for its grant), never another audience's. An activity's
//!    audience (a turn into it, E26a #3504) is read by the subscribers one of whose ids is a member's body at that
//!    point of the log: the hub keeps the `souls:member` links (B5) from the log's parts and the world as built, so a
//!    subscriber reads it while it is a member and stops when it leaves, and a replay reads the same.
//! 7. **A creator's change near a followed body** (#8824, [`edited`]): one notice an edit to each subscriber whose
//!    followed body is near a thing it moved, added or removed, naming at most [`edited::NAMED_MOST`] and counting the
//!    rest; urgent, as an addressed event. Hidden things name nothing. Nothing is written: the log is unchanged.
//!    A Soul's own body that a creator moved, or took out of the world, is no thing near it: the entry that did it is
//!    addressed to that body (5, as an activity's news is to its members), and to no other (#11585).
//!
//! Every item is a map whose field 1 names it ([`Kind`]). The hub reads only the log's parts; the view tier's thread
//! runs it, never the clock thread (`served.rs`, fed by the world's committed parts once they are on the disk).
//!
//! Not here: the socket and its request format (gatewayd), the world-wide index and finding a Soul (E1), speech and
//! who hears (B11's `sim::speech`, E13), words beside references (K16).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use replica::activity::{MEMBER, RoleLink};
use replica::effects::{Actor, Body, Change, Effect, Part, Refusal, read_id};
use replica::encode::{Value, encode};
use replica::ids::Id;
use replica::pose::Vec3;
use replica::speech::{HEARD_BY, HEARD_TO, HEARD_WORDS, SAID, Said, addressee};
use replica::tree::Tree;
use replica::views::{Grant, Level, ORDER, SAMPLE_US, Scope as ViewScope, Subscription, grant};
use replica::world_model::{Audience, End};
use sim::text::Store;

use super::edited::{self, Edits, Private};
use super::interest::{Interest, Places, Table};
use crate::round::Round;
use crate::words::{CIRCLE_REACH_MM, SAY_REACH_MM};

type R<T> = Result<T, Refusal>;

/// Who may read an item, as the hub read it: `None` everyone; else the ids one of which a subscriber must be in, its
/// audience id and, when that is an activity, the bodies that were its members at that point of the log.
type Readers = Option<Arc<BTreeSet<Id>>>;
/// A tick's entries of each body: its index in the part (an entry of several bodies is in each one's list, and is sent
/// once, in log order, by it), encoded once, whether `sampled` keeps it in any second, and who may read it.
type ByBody = BTreeMap<Id, Vec<(u32, Copies, bool, Readers)>>;
/// An entry encoded once for all who are told the same of it (#9226): what everyone is, none when nothing of it is
/// left for them, and what each Soul is that is told more, as the entry names its own hidden body.
#[derive(Clone)]
struct Copies {
    told: Option<Arc<[u8]>>,
    own: Vec<(Id, Option<Arc<[u8]>>)>,
}

impl Copies {
    fn of(&self, s: &Sub) -> Option<&Arc<[u8]>> {
        let own = self.own.iter().find(|(soul, _)| s.audiences.contains(soul));
        own.map_or(self.told.as_ref(), |(_, b)| b.as_ref())
    }
}
/// What an order tells its own Soul (#9271): the body it is written on, who reads it, and its item.
type Told = (Id, Readers, Arc<[u8]>);
/// An utterance of a tick: its entry encoded once, its hearers, who may read it, its words' reference (none for
/// an offer, addressed like speech: C2), its speaker (none for an offer or an activity's news) and the node its line
/// was said to (#8719; none when it names no one).
type Utterance = (
    Copies,
    BTreeSet<Id>,
    Readers,
    Option<Id>,
    Option<Id>,
    Option<Named>,
);

/// The node a public line was said to, for the speaker's own copy (#8719).
#[derive(Clone, Copy)]
struct Named {
    node: Id,
    /// A body in a closed container, which the speaker does not see: its copy must not tell that it is there.
    hidden: bool,
    /// It hears the line only because it was named.
    added: bool,
}

/// The budget a client starts with, bytes a world second.
pub const START_BUDGET: u64 = 8_000;
/// How many world seconds a grant looks back over for the busiest.
pub const WINDOW: usize = 10;
/// How many times coarser than N16's cells the counts by cell are, by side: chosen by measured bytes (#3151, the
/// `subscription` bench's table of forms).
pub const GRID: i64 = 4;

fn fault(name: &'static str, detail: impl Into<String>) -> Refusal {
    Refusal {
        name,
        detail: detail.into(),
    }
}

fn bytes_of(v: Value) -> R<Arc<[u8]>> {
    encode(&v)
        .map(Arc::from)
        .map_err(|e| fault("encoding", e.to_string()))
}

/// A signed integer as CBOR writes it.
fn int(n: i64) -> Value {
    if n >= 0 {
        Value::Uint(n as u64)
    } else {
        Value::Nint((-1 - n) as u64)
    }
}

fn map(pairs: Vec<(u64, Value)>) -> Value {
    Value::Map(pairs.into_iter().collect())
}

/// Whether entry `e` is an activity's end told at a member's body (sim's `ENDED`, written once its activity is gone).
fn ended_at_body(e: &Effect) -> bool {
    e.events
        .iter()
        .flatten()
        .any(|ev| ev.name.as_str() == "souls:activity-ended")
        && !matches!(&e.body, Body::Changes(cs) if !cs.is_empty())
        && e.events.iter().flatten().any(|ev| {
            ev.fields
                .get(&1)
                .and_then(|v| read_id(v).ok())
                .is_some_and(|a| a != e.envelope.node)
        })
}

/// Whether entry `e` is the world's word to a member that it was not let out at an end (#8306), at that member's body.
fn not_released(e: &Effect) -> bool {
    matches!(e.envelope.actor, replica::effects::Actor::World)
        && e.events
            .iter()
            .flatten()
            .any(|ev| ev.name.as_str() == replica::activity::NOT_RELEASED)
}

/// The one member entry `e` is for, when its word is said to one at a time (#9552, [`replica::activity::to_one`]);
/// `None` inside when it names nobody.
fn for_one(e: &Effect) -> Option<Option<Id>> {
    e.events
        .iter()
        .flatten()
        .find_map(|ev| replica::activity::to_one(ev.name.as_str(), &ev.fields))
}

/// Whether entry `e` removes node `n`.
fn removes(e: &Effect, n: Id) -> bool {
    matches!(&e.body, Body::Changes(cs) if cs.iter().any(|c| matches!(c.change, Change::Remove { node } if node == n)))
}

/// The nodes that entry `e` moves or removes, when a creator wrote it.
fn moved_by_a_creator(e: &Effect) -> impl Iterator<Item = Id> + '_ {
    let changes = match (&e.envelope.actor, &e.body) {
        (Actor::Creator(_), Body::Changes(cs)) => cs.as_slice(),
        _ => &[],
    };
    changes.iter().filter_map(|c| match c.change {
        Change::Reparent { node, .. } | Change::Remove { node } => Some(node),
        _ => None,
    })
}

/// What a client holds a scope of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// A node, for as long as the subscription lasts.
    Node(Id),
    /// The room this body stands in, which moves with it; its interest set comes with it.
    Follow(Id),
}

/// What a client asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub scopes: Vec<Scope>,
    pub level: Level,
    pub budget: u64,
}

impl Request {
    /// Reads a request as a client sends it: `{1: [scope, ...], 2: level number, 3: budget}`, a scope `{1: node}`
    /// held for good or `{2: body}` followed.
    pub fn from_value(v: &Value) -> R<Request> {
        let bad = |d: &str| fault("subscribe-unread", d.to_owned());
        let Value::Map(m) = v else {
            return Err(bad("not a map"));
        };
        let Some(Value::Array(scopes)) = m.get(&1) else {
            return Err(bad("field 1 is not an array of scopes"));
        };
        let scopes = scopes
            .iter()
            .map(|s| match s {
                Value::Map(s) if s.len() == 1 => match s.iter().next() {
                    Some((1, id)) => Ok(Scope::Node(read_id(id)?)),
                    Some((2, id)) => Ok(Scope::Follow(read_id(id)?)),
                    _ => Err(bad("a scope is {1: node} or {2: body}")),
                },
                _ => Err(bad("a scope is {1: node} or {2: body}")),
            })
            .collect::<R<Vec<Scope>>>()?;
        let (Some(Value::Uint(level)), Some(Value::Uint(budget))) = (m.get(&2), m.get(&3)) else {
            return Err(bad("fields 2 and 3 are a level number and a budget"));
        };
        Ok(Request {
            scopes,
            level: Level::from_number(*level)?,
            budget: *budget,
        })
    }
}

/// What an item of the stream is: its field 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// 1: a log entry of a body in the interest set, or what an order tells its own Soul (#9271), `{1: 1, 2: entry}`.
    Entry = 1,
    /// 2: who entered and left the set, `{1: 2, 2: [id, ...], 3: [id, ...]}`.
    Members = 2,
    /// 3: a node's bodies by cell, the whole table, `{1: 3, 2: node, 3: second, 4: [[i, j, bodies], ...], 5: cell
    /// size µm}`.
    Cells = 3,
    /// 4: a node's bodies, `{1: 4, 2: node, 3: second, 4: bodies}`.
    Count = 4,
    /// 5: the level granted, `{1: 5, 2: grant}` (T7's grant form).
    Grant = 5,
    /// 6: a node added to the scopes, `{1: 6, 2: node}`.
    Added = 6,
    /// 7: a node dropped from the scopes, `{1: 7, 2: node}`.
    Dropped = 7,
    /// 8: detail not sent in a second for the budget, `{1: 8, 2: second, 3: items}`.
    Gap = 8,
    /// 9: an event addressed to this subscriber, `{1: 9, 2: bytes}`.
    Addressed = 9,
    /// 10: the cells of a node whose count changed since the last world second, on the grid of the last whole table,
    /// `{1: 10, 2: node, 3: second, 4: [[i, j, bodies], ...]}` (0 bodies: the cell emptied).
    Changes = 10,
    /// 11: things a creator moved, added or removed near the followed body (#8824, [`edited`]), `{1: 11, 2: the
    /// edit's first sequence, 3: creator, 4: [moved], 5: [added], 6: [removed], 7: how many more near it}`.
    Edited = 11,
    /// 12: what was addressed to this subscriber since the second it asked for has been sent (#9515), `{1: 12, 2: that
    /// second, 3: 1 when that is all of it, 0 when some of it is no longer kept here}`.
    Again = 12,
    /// 13: some of what is being sent again is no longer kept here (#9515), `{1: 13, 2: the second it asked from}`: told
    /// once, as soon as it is known, and before anything said after what is missing. The end is told all the same
    /// ([`Kind::Again`]).
    Lost = 13,
}

/// How many utterances the hub keeps to send again to one who missed them (#9515): some twenty minutes of 20 Souls
/// talking, about 2 MB.
const SAID_KEPT: usize = 2_048;
/// Of how many bodies the hub notes since when an inbox listens for them (#9515): as many as a gateway keeps inboxes.
const LISTENS_KEPT: usize = 4_096;

/// One item sent, and its bytes (shared with every subscriber sent the same).
#[derive(Clone, Debug)]
pub struct Out {
    pub kind: Kind,
    pub bytes: Arc<[u8]>,
}

/// What one subscription has been sent.
#[derive(Clone, Debug, Default)]
pub struct Stats {
    /// The most bytes sent in one world second.
    pub most: u64,
    /// World seconds closed.
    pub seconds: u64,
    /// Addressed events handed in, and sent.
    pub addressed_in: u64,
    pub addressed_out: u64,
    /// At `full`: entries of the set read, and of them sent on the tick they were read.
    pub due: u64,
    pub on_tick: u64,
    /// Detail items not sent for the budget, and the gaps that named them.
    pub dropped: u64,
    pub gaps: u64,
    /// Grants sent that lowered the level below the one asked for.
    pub lowered: u64,
}

fn rank(l: Level) -> usize {
    ORDER
        .iter()
        .position(|o| *o == l)
        .unwrap_or(ORDER.len() - 1)
}

/// How far a subscriber has come in what it is sent again (#9515).
struct Behind {
    /// The utterance to go on with, counted from the hub's first.
    next: u64,
    /// The second it asked from, and whether the hub still has all it heard since.
    since: i64,
    whole: bool,
    /// It was told that some is missing ([`Kind::Lost`]).
    told: bool,
}

struct Sub {
    scopes: Vec<Scope>,
    /// The audience ids it is in, besides everyone.
    audiences: BTreeSet<Id>,
    /// The nodes held now, in the order added.
    held: Vec<Id>,
    /// The node held for the followed body, if any.
    follow: Option<(Id, Id)>,
    asked: Level,
    budget: u64,
    grant: Grant,
    interest: Interest,
    /// The world second each body of the set was last sent at `sampled`.
    sampled: BTreeMap<Id, i64>,
    /// The held nodes whose whole table this subscriber has, kept up to date by every second's changes since.
    tables: BTreeSet<Id>,
    /// Counts by cell were not sent this second: every table is sent whole next second.
    resync: bool,
    urgent: VecDeque<Out>,
    /// The first inbox to listen for its body in this run, or no inbox at all (#9515, [`Hub::again`]).
    new: bool,
    /// What it asked to be sent again and was not yet ([`Hub::again`]): until it has it all, what is said to it now waits
    /// its turn in the hub too.
    behind: Option<Behind>,
    out: Vec<Out>,
    spent: u64,
    /// What this second cost, or would have, at each level ([`ORDER`]), urgent items included.
    cost: [u64; 4],
    history: VecDeque<[u64; 4]>,
    dropped: u64,
    stats: Stats,
}

impl Sub {
    fn sees(&self, r: &Readers) -> bool {
        match r {
            None => true,
            Some(ids) => ids.iter().any(|id| self.audiences.contains(id)),
        }
    }

    fn address(&mut self, bytes: &[u8]) -> R<()> {
        self.stats.addressed_in += 1;
        self.push_urgent(
            Kind::Addressed,
            map(vec![(1, Value::Uint(9)), (2, Value::Bytes(bytes.to_vec()))]),
        )
    }

    /// An utterance this subscriber heard, with its words when it may read them: `{1: 9, 2: entry, 3: words}`; on the
    /// speaker's own copy, `4: how many others heard it` (#5880).
    fn address_said(
        &mut self,
        bytes: &[u8],
        words: Option<Vec<u8>>,
        heard_by: Option<u64>,
        heard_to: Option<bool>,
    ) -> R<()> {
        self.stats.addressed_in += 1;
        let mut v = vec![(1, Value::Uint(9)), (2, Value::Bytes(bytes.to_vec()))];
        v.extend(words.map(|w| (HEARD_WORDS, Value::Bytes(w))));
        v.extend(heard_by.map(|n| (HEARD_BY, Value::Uint(n))));
        v.extend(heard_to.map(|h| (HEARD_TO, Value::Uint(u64::from(h)))));
        self.push_urgent(Kind::Addressed, map(v))
    }

    fn push_urgent(&mut self, kind: Kind, v: Value) -> R<()> {
        let bytes = bytes_of(v)?;
        self.urgent.push_back(Out { kind, bytes });
        Ok(())
    }

    fn add(&mut self, node: Id) -> R<()> {
        if !self.held.contains(&node) {
            self.held.push(node);
            self.push_urgent(
                Kind::Added,
                map(vec![(1, Value::Uint(6)), (2, node.to_value())]),
            )?;
        }
        Ok(())
    }

    fn drop_node(&mut self, node: Id) -> R<()> {
        let still = self.scopes.contains(&Scope::Node(node));
        if !still && let Some(i) = self.held.iter().position(|h| *h == node) {
            self.held.remove(i);
            self.tables.remove(&node);
            self.push_urgent(
                Kind::Dropped,
                map(vec![(1, Value::Uint(7)), (2, node.to_value())]),
            )?;
        }
        Ok(())
    }

    /// Queues what it is sent again, as much as its second has room for (#9515): read and put together only as it is
    /// sent, so that hundreds who ask at once cost what they are sent, not all they missed. Then whether that was all.
    /// `gone`: how many utterances the hub has let go, before those of `said`.
    fn catch_up(
        &mut self,
        said: &VecDeque<(i64, Utterance)>,
        gone: u64,
        store: Option<&Store>,
    ) -> R<()> {
        let Some(mut b) = self.behind.take() else {
            return Ok(());
        };
        let bytes = |s: &Sub, from: usize| -> u64 {
            let queued = s.urgent.iter().skip(from);
            queued.map(|o| o.bytes.len() as u64).sum()
        };
        if b.next < gone {
            (b.next, b.whole) = (gone, false);
        }
        if !b.whole && !std::mem::replace(&mut b.told, true) {
            self.push_urgent(
                Kind::Lost,
                map(vec![(1, Value::Uint(13)), (2, int(b.since))]),
            )?;
        }
        let mut full = self.spent + bytes(self, 0);
        // One more than fits, which goes first the next second.
        while full <= self.budget {
            let at = usize::try_from(b.next - gone).unwrap_or(usize::MAX);
            let Some((_, u)) = said.get(at) else {
                return self.push_urgent(
                    Kind::Again,
                    map(vec![
                        (1, Value::Uint(12)),
                        (2, int(b.since)),
                        (3, Value::Uint(u64::from(b.whole))),
                    ]),
                );
            };
            let before = self.urgent.len();
            tell(self, store, u)?;
            full += bytes(self, before);
            b.next += 1;
        }
        self.behind = Some(b);
        Ok(())
    }

    /// Sends what is queued and fits, urgent first; detail that does not fit is dropped and counted.
    fn send(&mut self, detail: Vec<Out>) {
        while let Some(o) = self.urgent.front() {
            let n = o.bytes.len() as u64;
            if self.spent + n > self.budget {
                break;
            }
            self.spent += n;
            self.cost.iter_mut().for_each(|c| *c += n);
            let o = self.urgent.pop_front().expect("a front");
            if o.kind == Kind::Addressed {
                self.stats.addressed_out += 1;
            }
            self.out.push(o);
        }
        let blocked = !self.urgent.is_empty();
        for o in detail {
            let n = o.bytes.len() as u64;
            if blocked || self.spent + n > self.budget {
                self.dropped += 1;
                self.resync |= matches!(o.kind, Kind::Cells | Kind::Changes);
                continue;
            }
            self.spent += n;
            if o.kind == Kind::Entry && self.grant.level == Level::Full {
                self.stats.on_tick += 1;
            }
            self.out.push(o);
        }
    }

    /// Ends a world second: keeps its costs, grants the level for the next, and names a gap and a new grant.
    fn close(&mut self, second: i64) -> R<()> {
        self.stats.most = self.stats.most.max(self.spent);
        self.stats.seconds += 1;
        self.history.push_back(self.cost);
        while self.history.len() > WINDOW {
            self.history.pop_front();
        }
        let peak = |l: Level| self.history.iter().map(|c| c[rank(l)]).max().unwrap_or(0);
        let ask = Subscription {
            scope: ViewScope::Nodes(self.held.clone()),
            level: self.asked,
            budget: self.budget,
        };
        let g = grant(&ask, self.held.len().max(1) as u64, peak)?;
        if self.dropped > 0 {
            self.stats.dropped += self.dropped;
            self.stats.gaps += 1;
            let v = map(vec![
                (1, Value::Uint(8)),
                (2, int(second)),
                (3, Value::Uint(self.dropped)),
            ]);
            self.push_urgent(Kind::Gap, v)?;
        }
        if g != self.grant {
            if g.level != g.asked && rank(g.level) > rank(self.grant.level) {
                self.stats.lowered += 1;
            }
            self.grant = g;
            self.push_urgent(
                Kind::Grant,
                map(vec![(1, Value::Uint(5)), (2, g.to_value())]),
            )?;
        }
        self.spent = 0;
        self.cost = [0; 4];
        self.dropped = 0;
        Ok(())
    }
}

/// A node's items for one world second, encoded once.
struct NodeSecond {
    cells: Arc<[u8]>,
    /// The changes since the last second, unless the node is new or its grid's size changed.
    changes: Option<Arc<[u8]>>,
    count: Arc<[u8]>,
}

/// A kind's name without its revision (`eden:hall_lecture@…` is `eden:hall_lecture`).
fn plain(kind: &str) -> &str {
    kind.split('@').next().unwrap_or(kind)
}

/// A role link's (holder, thing): the thing owns it (B10).
fn role_ends(ends: [Id; 2], owner: End) -> (Id, Id) {
    match owner {
        End::First => (ends[1], ends[0]),
        End::Second => (ends[0], ends[1]),
    }
}

/// The `souls:member` links held now (B5, E26a), indexed by body and by activity (#5880): a speaker's circles and
/// their members are read from the index, never by scanning every link.
#[derive(Default)]
struct Members {
    /// link → (body, activity).
    links: BTreeMap<Id, (Id, Id)>,
    /// body → activity → how many of its links hold it.
    of_body: BTreeMap<Id, BTreeMap<Id, u32>>,
    /// activity → body → how many links hold it.
    of_activity: BTreeMap<Id, BTreeMap<Id, u32>>,
}

/// Takes one link of `inner` off `map[outer]`, forgetting what no link holds any more.
fn let_go(map: &mut BTreeMap<Id, BTreeMap<Id, u32>>, outer: Id, inner: Id) {
    let Some(m) = map.get_mut(&outer) else { return };
    if let Some(n) = m.get_mut(&inner) {
        *n -= 1;
        if *n == 0 {
            m.remove(&inner);
        }
    }
    if m.is_empty() {
        map.remove(&outer);
    }
}

impl Members {
    fn insert(&mut self, link: Id, body: Id, activity: Id) {
        if let Some((b, a)) = self.links.insert(link, (body, activity)) {
            let_go(&mut self.of_body, b, a);
            let_go(&mut self.of_activity, a, b);
        }
        *self
            .of_body
            .entry(body)
            .or_default()
            .entry(activity)
            .or_default() += 1;
        *self
            .of_activity
            .entry(activity)
            .or_default()
            .entry(body)
            .or_default() += 1;
    }

    fn remove(&mut self, link: Id) -> Option<(Id, Id)> {
        let (b, a) = self.links.remove(&link)?;
        let_go(&mut self.of_body, b, a);
        let_go(&mut self.of_activity, a, b);
        Some((b, a))
    }

    /// Lets go of every link whose (body, activity) `keep` refuses.
    fn retain(&mut self, keep: impl Fn(Id, Id) -> bool) {
        let gone: Vec<Id> = self
            .links
            .iter()
            .filter(|(_, (b, a))| !keep(*b, *a))
            .map(|(l, _)| *l)
            .collect();
        for l in gone {
            self.remove(l);
        }
    }

    fn get(&self, link: &Id) -> Option<&(Id, Id)> {
        self.links.get(link)
    }

    /// The bodies that are members of `activity` now, in id order.
    fn of(&self, activity: Id) -> impl Iterator<Item = Id> + '_ {
        self.of_activity
            .get(&activity)
            .into_iter()
            .flat_map(|m| m.keys().copied())
    }

    fn any_of(&self, activity: Id) -> bool {
        self.of_activity.contains_key(&activity)
    }

    /// The activities `body` is a member of now, in id order.
    fn circles(&self, body: Id) -> impl Iterator<Item = Id> + '_ {
        self.of_body
            .get(&body)
            .into_iter()
            .flat_map(|m| m.keys().copied())
    }
}

/// The note since when an inbox listens for `body`, made with `at` if there is none. Past [`LISTENS_KEPT`] the one that
/// listens longest is let go: without its note it is told, when it asks, that words may be missing.
fn noted(listens: &mut BTreeMap<Id, i64>, body: Id, at: i64) -> &mut i64 {
    if listens.len() >= LISTENS_KEPT
        && !listens.contains_key(&body)
        && let Some((oldest, _)) = listens.iter().min_by_key(|(_, at)| **at)
    {
        let oldest = *oldest;
        listens.remove(&oldest);
    }
    listens.entry(body).or_insert(at)
}

/// Queues an utterance for one subscriber, if it hears it and may read it.
fn tell(s: &mut Sub, store: Option<&Store>, u: &Utterance) -> R<()> {
    let (bytes, hearers, readers, words, speaker, to) = u;
    // The speaker's own copy counts the others who heard it (#5880), and says whether the Soul its line was
    // said to heard it (#8719). Of one hidden in a closed container that only its name added, it says "not
    // heard" and counts as if it had not been named: the same answer as for one far off, kept out or not
    // there. One hidden that the line reaches without its name (a member of the speaker's circle) is in the
    // count already, so it reads "heard", as a visible one does. Either way the copy reads as it would were
    // the Soul in the open, so naming a Soul never tells whether it hides (#8962). A node that is no body is
    // always "not heard", wherever it is.
    let unseen = to.is_some_and(|t| t.hidden && t.added);
    let others = speaker
        .map(|sp| hearers.len() as u64 - u64::from(hearers.contains(&sp)) - u64::from(unseen));
    let heard_to = to.map(|t| hearers.contains(&t.node) && !(t.hidden && t.added));
    let hears = s.sees(readers)
        && s.scopes
            .iter()
            .any(|sc| matches!(sc, Scope::Follow(b) if hearers.contains(b)));
    let own = speaker.is_some_and(|sp| {
        s.scopes
            .iter()
            .any(|sc| matches!(sc, Scope::Follow(b) if *b == sp))
    });
    if hears && let Some(bytes) = bytes.of(s) {
        // Its words as this subscriber may read them (T8 rule 6): none when it may not, or none are kept. A
        // member reads an activity's words as its audience (E26a).
        let reader: Vec<Id> = s
            .audiences
            .iter()
            .chain(readers.iter().flat_map(|r| r.iter()))
            .copied()
            .collect();
        let text = store.and_then(|t| t.read((*words)?, &reader).ok());
        s.address_said(
            bytes,
            text,
            others.filter(|_| own),
            heard_to.filter(|_| own),
        )?;
    }
    Ok(())
}

/// The subscriptions of one zone, run by the view tier on the log's parts.
#[derive(Default)]
pub struct Hub {
    /// Closed containers and what is in them (#3915): such an entry is sent to its actor alone, and a line said in
    /// one to those its audience lets see inside (#8937).
    inside: crate::closed::Inside,
    places: Places,
    /// As the world last told it ([`Hub::round`]).
    round: Round,
    subs: Vec<Option<Sub>>,
    second: Option<i64>,
    /// The newest world second any tick reached. The log's order is not its times' order: speech is written at the
    /// moment, a tick's motion at when it was due, so after a second began an entry of the one before may follow.
    reached: i64,
    /// The newest utterances in log order, each with the newest second reached when it was read (never less than one
    /// whose counts were sent before it), at most [`SAID_KEPT`] (#9515).
    said: VecDeque<(i64, Utterance)>,
    /// How many utterances were let go before those.
    gone: u64,
    /// The first world second of which every utterance is in `said`; none before the first tick.
    said_from: Option<i64>,
    /// The runs of seconds since then of which no tick was read, first and last (#9515): the world stood still, or did
    /// not run. Nobody heard of one from this log, so who asks from one heard of it before the world went back to an
    /// older state. At most [`SAID_KEPT`].
    holes: VecDeque<(i64, i64)>,
    /// The newest second of the log this run began with ([`Hub::log_ends`]; the least there is, if no record of it was
    /// read), and for each body the newest second reached when a Soul's inbox first listened for it since (#9515): it
    /// has heard nothing of this run before that. At most [`LISTENS_KEPT`].
    log_end: Option<i64>,
    /// How many words had been kept when that log ended, those let go included: the first after them is this run's.
    log_said: u64,
    listens: BTreeMap<Id, i64>,
    nodes: BTreeMap<Id, NodeSecond>,
    /// Every node's counts by cell at the last world second, and the grid's size.
    tables: BTreeMap<Id, (i64, Table)>,
    /// K16's text store, where an utterance's words are read for each subscriber that hears it (C6).
    words: Option<Arc<Store>>,
    /// The `souls:member` links held now, by body and by activity (B5, E26a, #5880).
    members: Members,
    /// The role links held now (B10): a body's link of an activity kind's role on the thing it is offered at, by body
    /// and by thing (#5880). A lecture's speaker and listeners hold these, written by its forms, with no member link.
    roles: Members,
    /// The tree types of those role links, each with the plain kinds of thing that declare it, from the world's
    /// activity kinds ([`Hub::roles`]): a link of the type on a thing of another kind is no role.
    role_types: BTreeMap<String, BTreeSet<String>>,
    /// The things of those kinds, and each one's plain kind.
    role_things: BTreeMap<Id, String>,
    /// The bodies that left each activity still standing (0.135): its end is told to them too, so the first of two
    /// to leave a touch that finishes hears that it ended. Forgotten with the activity.
    former: BTreeMap<Id, BTreeSet<Id>>,
    /// Authoritative C3 links, indexed both ways; multiple owners fail closed.
    owner_links: BTreeMap<Id, (Id, Id)>,
    body_owners: BTreeMap<Id, BTreeMap<Id, Id>>,
    /// The private nodes and every node's parent (#8824): a creator's change under a private node is no one's news.
    private: Private,
}

impl Hub {
    pub fn new() -> Hub {
        Hub::default()
    }

    /// A hub that sends an utterance's words with it, read from `words` for each subscriber's audiences (C6, #3390).
    pub fn with_words(words: Arc<Store>) -> Hub {
        Hub {
            words: Some(words),
            ..Hub::default()
        }
    }

    /// The world's activity kinds' role links (B10, #5880): a body that holds one on a thing is in that thing's circle,
    /// as a member is in its activity's. A role held by a Soul rather than its body is not counted. Called before
    /// [`Hub::seed`].
    pub fn roles<'a>(&mut self, links: impl IntoIterator<Item = &'a RoleLink>) {
        self.role_types.clear();
        for l in links.into_iter().filter(|l| !l.soul) {
            self.role_types
                .entry(l.ty.as_str().to_owned())
                .or_default()
                .insert(plain(&l.on).to_owned());
        }
    }

    /// Notes `node` when its kind declares a role link, so its role links count (#5880).
    fn note_kind(&mut self, node: Id, kind: &str) {
        let kind = plain(kind);
        if self.role_types.values().any(|ks| ks.contains(kind)) {
            self.role_things.insert(node, kind.to_owned());
        }
    }

    /// A link that is a role of an activity kind on its own thing: (holder, thing). None for any other link, a
    /// same-named one on a thing of another kind included.
    fn role_of(&self, ty: &str, ends: [Id; 2], owner: End) -> Option<(Id, Id)> {
        let kinds = self.role_types.get(ty)?;
        let (holder, thing) = role_ends(ends, owner);
        self.role_things
            .get(&thing)
            .is_some_and(|k| kinds.contains(k))
            .then_some((holder, thing))
    }

    /// The world's closed kinds (#3915): an entry that puts a thing into one, or touches one in it, is sent to its
    /// actor alone. Called before [`Hub::seed`].
    pub fn closed(&mut self, closed: &crate::closed::Closed) {
        self.inside = crate::closed::Inside::new(closed);
    }

    /// Enters the bodies of the world as built, which no record creates (C6), and its activities' members (E26a).
    pub fn seed(&mut self, tree: &Tree) {
        self.inside.seed(tree);
        self.places.seed(tree);
        self.private.seed(tree);
        let mut todo = vec![tree.root()];
        while let Some(h) = todo.pop() {
            todo.extend(tree.children(h).unwrap_or_default());
            if let Some(n) = tree.node(h) {
                self.note_kind(n.id(), n.kind().as_str());
            }
            for e in tree.links_of(h).unwrap_or_default() {
                if let Some((ty, ends, owner, _)) = tree.link(e.link) {
                    if ty.as_str() == MEMBER {
                        self.members.insert(e.link, ends[0], ends[1]);
                    } else if let Some((holder, thing)) = self.role_of(ty.as_str(), ends, owner) {
                        self.roles.insert(e.link, holder, thing);
                    } else if ty.as_str() == "souls:body-of" {
                        self.ownership(e.link, ends, owner);
                    }
                }
            }
        }
    }

    fn unown(&mut self, link: Id) {
        if let Some((body, _)) = self.owner_links.remove(&link)
            && let Some(owners) = self.body_owners.get_mut(&body)
        {
            owners.remove(&link);
            if owners.is_empty() {
                self.body_owners.remove(&body);
            }
        }
    }

    fn ownership(&mut self, link: Id, ends: [Id; 2], owner: End) {
        self.unown(link);
        if owner != End::First || ends[0] == ends[1] || !self.places.is_body(ends[0]) {
            return;
        }
        self.owner_links.insert(link, (ends[0], ends[1]));
        self.body_owners
            .entry(ends[0])
            .or_default()
            .insert(link, ends[1]);
    }

    /// Keeps the membership links an entry makes and ends (E26a).
    fn members_apply(&mut self, e: &Effect) {
        let Body::Changes(cs) = &e.body else { return };
        for c in cs {
            match &c.change {
                Change::Link { link, ty, ends, .. } if ty.as_str() == MEMBER => {
                    self.members.insert(*link, ends[0], ends[1]);
                    // One who joins another activity is no longer told the end of one it left.
                    for f in self.former.values_mut() {
                        f.remove(&ends[0]);
                    }
                }
                Change::Create { node, kind, .. } => self.note_kind(*node, kind.as_str()),
                Change::Link {
                    link,
                    ty,
                    ends,
                    owner,
                    ..
                } if self.role_of(ty.as_str(), *ends, *owner).is_some() => {
                    if let Some((holder, thing)) = self.role_of(ty.as_str(), *ends, *owner) {
                        self.roles.insert(*link, holder, thing);
                    }
                }
                Change::Link {
                    link,
                    ty,
                    ends,
                    owner,
                    ..
                } if ty.as_str() == "souls:body-of" => {
                    self.ownership(*link, *ends, *owner);
                }
                Change::Unlink { link } => {
                    self.roles.remove(*link);
                    if let Some((body, activity)) = self.members.remove(*link) {
                        self.former.entry(activity).or_default().insert(body);
                    }
                    self.unown(*link);
                }
                Change::Remove { node } => {
                    self.members.retain(|b, a| b != *node && a != *node);
                    self.roles.retain(|b, a| b != *node && a != *node);
                    self.role_things.remove(node);
                    self.former.remove(node);
                    let gone: Vec<_> = self
                        .owner_links
                        .iter()
                        .filter(|(_, (b, principal))| b == node || principal == node)
                        .map(|(link, _)| *link)
                        .collect();
                    for link in gone {
                        self.unown(link);
                    }
                }
                _ => {}
            }
        }
    }

    /// The activity an entry tells its members of ([`replica::activity::TO_MEMBERS`]): the one its own membership
    /// links name (a second taker of a two-member offer joins a new pair, while field 1 names the offer), else its
    /// event's field 1, else the node it is written at.
    fn told_activity(&self, e: &Effect) -> Option<Id> {
        let ev = e
            .events
            .iter()
            .flatten()
            .find(|ev| replica::activity::to_members(ev.name.as_str()))?;
        let linked = match &e.body {
            Body::Changes(cs) => cs.iter().find_map(|c| match &c.change {
                Change::Link { ty, ends, .. } if ty.as_str() == MEMBER => Some(ends[1]),
                Change::Unlink { link } => self.members.get(link).map(|(_, a)| *a),
                _ => None,
            }),
            _ => None,
        };
        Some(linked.unwrap_or_else(|| {
            ev.fields
                .get(&1)
                .and_then(|v| read_id(v).ok())
                .unwrap_or(e.envelope.node)
        }))
    }

    /// The bodies entry `e` names in the way of a crew's load ([`replica::activity::in_loads_way`]), the world's own or
    /// one of who asks to leave; none when that load is private or in a closed container.
    fn in_loads_way(&self, e: &Effect) -> BTreeSet<Id> {
        (e.events.iter().flatten())
            .filter_map(|ev| replica::activity::in_loads_way(ev.name.as_str(), &ev.fields))
            .filter(|(load, _)| !self.private.hides(*load) && !self.inside.hides(*load))
            .flat_map(|(_, who)| who)
            .filter(|b| self.places.is_body(*b))
            .collect()
    }

    /// The bodies that are members of `activity` now.
    fn members_of(&self, activity: Id) -> BTreeSet<Id> {
        self.members.of(activity).collect()
    }

    /// Who may read what audience `a` holds now ([`Readers`]).
    fn readers(&self, a: Audience) -> Readers {
        let Audience::Of(id) = a else { return None };
        let mut ids: BTreeSet<Id> = self.members.of(id).collect();
        ids.insert(id);
        let principals: Vec<_> = ids
            .iter()
            .filter_map(|body| {
                let owners = self.body_owners.get(body)?;
                (owners.len() == 1).then(|| *owners.values().next().unwrap())
            })
            .collect();
        ids.extend(principals);
        Some(Arc::new(ids))
    }

    /// The bodies within `reach_mm` of `speaker` on the node it stands on, itself included: who hears an utterance
    /// that records no hearers (C6; until the world records them in its tick, C5 #3369).
    fn within_reach(&self, speaker: Id, reach_mm: u64) -> BTreeSet<Id> {
        // Measured over the floor the bodies are on (#5788): a speaker at a lectern and a listener on a bench rest in
        // their things' slots, so each is carried down to the hall's floor (`Places::on_floor`), not left on its
        // thing's node where no other body is.
        let Some((node, p)) = self.places.on_floor(speaker) else {
            return BTreeSet::new();
        };
        let reach = i64::try_from(reach_mm.saturating_mul(1_000)).unwrap_or(i64::MAX);
        let mut near: BTreeSet<Id> = self
            .places
            .index()
            .bodies_within(node, p, reach)
            .into_iter()
            .filter(|&(_, d)| d <= reach)
            .map(|(id, _)| id)
            .collect();
        let r2 = i128::from(reach) * i128::from(reach);
        near.extend(self.places.slotted().iter().copied().filter(|&b| {
            self.places.on_floor(b).is_some_and(|(n, q)| {
                let (dx, dz) = (i128::from(q[0] - p[0]), i128::from(q[1] - p[1]));
                n == node && dx * dx + dz * dz <= r2
            })
        }));
        near
    }

    /// Of `bodies`, those within [`CIRCLE_REACH_MM`] of `speaker` over the floor they share, and the speaker itself
    /// wherever it is (#5880): measured body by body from the places' index, never a crowd query.
    fn in_circle_reach(&self, speaker: Id, bodies: impl IntoIterator<Item = Id>) -> BTreeSet<Id> {
        let mut near = BTreeSet::from([speaker]);
        let Some((node, p)) = self.places.on_floor(speaker) else {
            return near;
        };
        let reach = i128::from(CIRCLE_REACH_MM) * 1_000;
        let r2 = reach * reach;
        near.extend(bodies.into_iter().filter(|&b| {
            self.places.on_floor(b).is_some_and(|(n, q)| {
                let (dx, dz) = (i128::from(q[0] - p[0]), i128::from(q[1] - p[1]));
                n == node && dx * dx + dz * dz <= r2
            })
        }));
        near
    }

    /// Whether `body` is a body within `reach_mm` of `speaker` over the floor they share (#8719), as `within_reach`
    /// measures it: a thing, or a body with no place or gone, is not.
    fn reaches(&self, speaker: Id, body: Id, reach_mm: u64) -> bool {
        if !self.places.is_body(body) {
            return false;
        }
        let reach = i128::from(reach_mm) * 1_000;
        match (self.places.on_floor(speaker), self.places.on_floor(body)) {
            (Some((n, p)), Some((m, q))) => {
                let (dx, dz) = (i128::from(q[0] - p[0]), i128::from(q[1] - p[1]));
                n == m && dx * dx + dz * dz <= reach * reach
            }
            _ => false,
        }
    }

    /// Who hears a public `say` by `speaker` (#5880): when it is a member of an activity
    /// that holds another member, those activities' members within [`CIRCLE_REACH_MM`] and nobody else, however near;
    /// `None` when it is in no such activity (one alone in an offer it made, or in none), which hails as before.
    fn circle_of(&self, speaker: Id) -> Option<BTreeSet<Id>> {
        let others: BTreeSet<Id> = self
            .members
            .circles(speaker)
            .flat_map(|a| self.members.of(a))
            .chain(self.roles.circles(speaker).flat_map(|t| self.roles.of(t)))
            .filter(|&b| b != speaker)
            .collect();
        (!others.is_empty()).then(|| self.in_circle_reach(speaker, others))
    }

    pub fn places(&self) -> &Places {
        &self.places
    }

    /// Where the places bodies are held in are now, as the world tells it with a tick (#9150): the next ticks measure a
    /// body in one from there.
    pub fn placed(&mut self, at: Arc<super::placed::PlacesAt>) {
        self.places.placed(at);
    }

    /// Who hears each who says something in the next tick while it sits, besides those within its reach: they sit
    /// facing it (#12145, [`crate::round`]), as the world tells it with the tick.
    pub fn round(&mut self, round: Round) {
        self.round = round;
    }

    /// Subscribes to the public entries alone; the subscription's number. A budget below the least for its scopes is
    /// refused (`budget-below-minimum`); an accepted one is never dropped.
    pub fn subscribe(&mut self, r: Request) -> R<usize> {
        self.subscribe_as(r, BTreeSet::new())
    }

    /// Subscribes as one who is in `audiences` (besides everyone): it is sent their entries and the public ones.
    pub fn subscribe_as(&mut self, r: Request, audiences: BTreeSet<Id>) -> R<usize> {
        if r.scopes.is_empty() {
            return Err(fault("no-scope", "a subscription holds at least one scope"));
        }
        let views = r.scopes.len() as u64;
        let ask = Subscription {
            scope: ViewScope::Nodes(Vec::new()),
            level: r.level,
            budget: r.budget,
        };
        let g = grant(&ask, views, |_| 0)?;
        let mut s = Sub {
            scopes: r.scopes.clone(),
            audiences,
            held: Vec::new(),
            follow: None,
            asked: r.level,
            budget: r.budget,
            grant: g,
            interest: Interest::default(),
            sampled: BTreeMap::new(),
            tables: BTreeSet::new(),
            resync: false,
            urgent: VecDeque::new(),
            new: true,
            behind: None,
            out: Vec::new(),
            spent: 0,
            cost: [0; 4],
            history: VecDeque::new(),
            dropped: 0,
            stats: Stats::default(),
        };
        s.push_urgent(
            Kind::Grant,
            map(vec![(1, Value::Uint(5)), (2, g.to_value())]),
        )?;
        for sc in &r.scopes {
            match *sc {
                Scope::Node(n) => s.add(n)?,
                Scope::Follow(body) => {
                    if let Some((room, _)) = self.places.of(body) {
                        s.add(room)?;
                        s.follow = Some((body, room));
                    }
                }
            }
        }
        // So a Soul's kept inbox listens: for its body alone, at counts.
        if let [Scope::Follow(body)] = s.scopes[..]
            && s.asked == Level::Counts
        {
            s.new = !self.listens.contains_key(&body);
            noted(&mut self.listens, body, self.reached);
        }
        // Initial grants and scopes use the same urgent budget without waiting for another world commit.
        s.send(Vec::new());
        // An ended one's number is used again: the list is as long as the most held at once (#8107).
        if let Some(i) = self.subs.iter().position(Option::is_none) {
            self.subs[i] = Some(s);
            return Ok(i);
        }
        self.subs.push(Some(s));
        Ok(self.subs.len() - 1)
    }

    /// Sends `sub` again what was addressed to it from world second `since` on, what it hears and may read of it as when
    /// it was said, then whether that is all of it (#9515): as much as its budget has room for now, and on from there
    /// each second. For the gateway alone, which asks for a subscription it let go of: what a client sends never reaches
    /// here.
    ///
    /// A second this world has not reached was heard of it before it went back to an older state: what it has is sent
    /// from the first, and is not all. Nor is it all from a second it has no tick of, though it is past it by now; nor
    /// from one after the end of the log this run began with, for an inbox that has not listened in this run, whatever
    /// was written then (a world that starts runs the ticks it owes at their own past times): it heard that second of a
    /// world that is no more, and is sent all that was said since the log's end.
    pub fn again(&mut self, sub: usize, since: i64) -> R<()> {
        let ahead = since > self.reached;
        let hole = self.holes.iter().any(|(a, b)| (*a..=*b).contains(&since));
        let Some(s) = self.subs.get_mut(sub).and_then(Option::as_mut) else {
            return Ok(());
        };
        // From when it listened: a word it had may be of the second before, and is heard up to the one before that.
        let listened = match s.scopes[..] {
            [Scope::Follow(body)] if !s.new => self.listens.get(&body).map(|at| at - 2),
            _ => None,
        };
        let gone = |end: &i64| since > *end && listened.is_none_or(|at| since < at);
        let end = self.log_end.filter(gone);
        if let (Some(_), [Scope::Follow(body)]) = (end, &s.scopes[..]) {
            // Asked again before it could note that, it is told again; and at each ask while this world has yet to pass
            // the second it asked from, though it may have heard one since: that errs on the safe side.
            let at = noted(&mut self.listens, *body, since);
            *at = (*at).max(since.saturating_add(3));
        }
        let whole =
            !ahead && !hole && end.is_none() && self.said_from.is_some_and(|from| from <= since);
        let first = match end {
            _ if ahead => 0,
            // Told by their number: this run's first words may be of the very second its log ended in, as the ticks it
            // owes go on from there (#11282).
            Some(_) => usize::try_from(self.log_said.saturating_sub(self.gone)).unwrap_or(0),
            // Each is kept with the newest second reached, so their seconds never go back.
            None => self.said.partition_point(|(s, _)| *s < since),
        };
        s.behind = Some(Behind {
            next: self.gone + first as u64,
            since,
            whole,
            told: false,
        });
        s.catch_up(&self.said, self.gone, self.words.as_deref())?;
        s.send(Vec::new());
        Ok(())
    }

    /// The log this run began with has been read: what is read from now on is of this run (#9515).
    pub fn log_ends(&mut self) {
        self.log_end = Some(self.said_from.map_or(i64::MIN, |_| self.reached));
        self.log_said = self.gone + self.said.len() as u64;
    }

    /// Ends a subscription.
    pub fn unsubscribe(&mut self, sub: usize) {
        if let Some(s) = self.subs.get_mut(sub) {
            *s = None;
        }
    }

    /// Queues an event addressed to subscriber `sub` (a receipt, an utterance): sent ahead of any detail, never merged
    /// or dropped.
    pub fn address(&mut self, sub: usize, bytes: &[u8]) -> R<()> {
        self.sub_mut(sub)?.address(bytes)
    }

    fn sub_mut(&mut self, sub: usize) -> R<&mut Sub> {
        self.subs
            .get_mut(sub)
            .and_then(Option::as_mut)
            .ok_or_else(|| fault("no-subscription", format!("subscription {sub}")))
    }

    fn sub(&self, sub: usize) -> Option<&Sub> {
        self.subs.get(sub).and_then(Option::as_ref)
    }

    /// The items sent to `sub` since the last drain, in order.
    pub fn drain(&mut self, sub: usize) -> Vec<Out> {
        self.subs
            .get_mut(sub)
            .and_then(Option::as_mut)
            .map(|s| std::mem::take(&mut s.out))
            .unwrap_or_default()
    }

    /// The interest set of `sub` now.
    pub fn interest(&self, sub: usize) -> Option<&BTreeSet<Id>> {
        self.sub(sub).map(|s| &s.interest.set)
    }

    /// The nodes `sub` holds now, in the order added.
    pub fn held(&self, sub: usize) -> Option<&[Id]> {
        self.sub(sub).map(|s| s.held.as_slice())
    }

    pub fn granted(&self, sub: usize) -> Option<Grant> {
        self.sub(sub).map(|s| s.grant)
    }

    pub fn stats(&self, sub: usize) -> Option<&Stats> {
        self.sub(sub).map(|s| &s.stats)
    }

    /// Reads one tick's part of the log.
    pub fn tick(&mut self, part: &Part) -> R<()> {
        let Some(at) = part.effects.last().map(|e| e.envelope.at) else {
            return Ok(());
        };
        let second = at.div_euclid(SAMPLE_US);
        // The entries of bodies, each encoded once: (bytes, whether `sampled` keeps it whatever the second).
        let mut by_body: ByBody = BTreeMap::new();
        // The utterances: each entry's bytes, its hearers, its audience and its words' reference.
        let mut said: Vec<Utterance> = Vec::new();
        // What orders tell their own Souls (#9271), in log order.
        let mut orders: Vec<Told> = Vec::new();
        // A creator's edits of this part (#8824): told to the subscribers whose followed body is near what they changed.
        let mut edits = Edits::default();
        // The Souls' bodies a creator moves or takes out in this part (#11585), by who they were as it began: an edit
        // may let go of a body's Soul before it takes the body out.
        let of_souls: BTreeSet<Id> = part
            .effects
            .iter()
            .flat_map(moved_by_a_creator)
            .filter(|n| self.body_owners.contains_key(n))
            .collect();
        for (index, e) in (0u32..).zip(&part.effects) {
            // Where what a creator's entry moves or removes was, read before it applies.
            let creator = match e.envelope.actor {
                Actor::Creator(c) => Some((c, edited::before(&self.places, &self.private, e))),
                _ => None,
            };
            let mut own: Vec<(Id, _)> = moved_by_a_creator(e)
                .filter(|n| of_souls.contains(n))
                .map(|n| (n, self.places.on_floor(n)))
                .collect();
            self.places.apply(e);
            self.private.apply(e);
            // One turned round where it stands is not told.
            own.retain(|(n, was)| removes(e, *n) || self.places.on_floor(*n) != *was);
            // 0.135: an activity's join, start, leave, end and carry set-down go to its members wherever they stand:
            // those it held as the entry was written (one who leaves hears its own leave) and those the entry joins.
            let told = self.told_activity(e);
            let one = told.and_then(|_| for_one(e));
            let mut members = BTreeSet::new();
            match told {
                // `souls:activity-ended` is written at each member's body, its activity already gone with the thing
                // it was under (whose removal named the thing alone): to that body, and its membership let go here.
                Some(a) if ended_at_body(e) => {
                    let body = e.envelope.node;
                    members.insert(body);
                    self.members.retain(|b, act| !(b == body && act == a));
                    if !self.members.any_of(a) {
                        self.former.remove(&a);
                    }
                }
                // #8306: `souls:not-released` is written at the body of the one member not let out: to that body alone.
                Some(_) if not_released(e) => {
                    members.insert(e.envelope.node);
                }
                // #9552: a word for one member: to that one alone.
                Some(a) if one.is_some() => {
                    let to = one.flatten();
                    members.extend(to.filter(|b| self.members_of(a).contains(b)));
                }
                Some(a) => {
                    members = self.members_of(a);
                    // Its end (the entry removes it): to those who left it before, too.
                    if removes(e, a) {
                        members.extend(self.former.get(&a).into_iter().flatten().copied());
                    }
                }
                None => {}
            }
            self.members_apply(e);
            if let Some(a) = told.filter(|_| !ended_at_body(e) && !not_released(e) && one.is_none())
            {
                members.extend(self.members_of(a));
            }
            let mut readers = self.readers(e.envelope.audience);
            // Who may read the entry by its own audience, before a closed container narrows it.
            let written_for = readers.clone();
            // The hidden bodies an entry is about (#7471): it is each one's entry too, so the body's own Soul is sent
            // one about what it holds wherever its actor stands.
            let mut hidden_bodies = Vec::new();
            // Whether the entry is kept to its actor and the bodies it is about, as one at a thing in a closed
            // container (#8861), and the nodes inside it is about: then what it says is heard only by those every
            // closed container above each of them shows its contents to (#8937).
            let mut kept_inside: Option<Vec<Id>> = None;
            if let Some(about) = self.inside.apply_about(e) {
                kept_inside = Some(about.clone());
                // A thing hidden in a closed container (#3915): its entry goes to its actor alone, and a body hidden in
                // one goes to its own Soul too (#7375), as its sync copy keeps it ([`crate::closed`]).
                let mut actor: BTreeSet<Id> = match e.envelope.actor {
                    replica::effects::Actor::Soul(id) | replica::effects::Actor::Creator(id) => {
                        BTreeSet::from([id])
                    }
                    replica::effects::Actor::World => BTreeSet::new(),
                };
                for node in about {
                    if let Some(owners) = self.body_owners.get(&node)
                        && owners.len() == 1
                    {
                        actor.extend(owners.values().copied());
                    }
                    if self.places.is_body(node) {
                        hidden_bodies.push(node);
                    }
                }
                let kept = match &readers {
                    None => actor,
                    Some(r) => actor.intersection(r).copied().collect(),
                };
                readers = Some(Arc::new(kept));
            }
            // #10083: who is in the way of a crew's load is told so, member or not, where everybody may see that load.
            if e.envelope.audience == Audience::Everyone && kept_inside.is_none() {
                members.extend(self.in_loads_way(e));
            }
            // #11585: a body that a creator moved or took out hears it, wherever it is now.
            members.extend(own.iter().map(|(n, _)| *n));
            if let Some((c, was)) = &creator {
                // A private thing's entry, or one kept to its actor in a closed container, names nothing (#8824).
                let shown = e.envelope.audience == Audience::Everyone && kept_inside.is_none();
                edits.note(*c, e, was, shown, &self.places, &self.private);
            }
            // An entry is each body's it changes (#7239): one that stops several walkers reaches a Soul near any of
            // them, not only one near the first. Encoded once; `serve` sends it once to a set that holds two, in log order.
            let mut bodies = self.bodies_of(e);
            let of_none = bodies.is_empty();
            for b in hidden_bodies {
                if !bodies.iter().any(|(x, _)| *x == b) {
                    bodies.push((b, true));
                }
            }
            // #9226: what its values and events name in a closed container is told to nobody it is hidden from.
            let named = self
                .inside
                .named(e, kept_inside.as_deref().unwrap_or_default());
            let copies = |wrap: &dyn Fn(&Effect) -> Value| self.copies(e, &named, wrap);
            // #9143: what an order tells its own Soul (its record, its place in a line, what it is offered, its end)
            // names the order in field 1, so it is no body's above and was sent to nobody. It is its body's entry,
            // for that body's own Soul alone, whoever stands near, and goes in the queue of things addressed to it
            // (#9271), so not as a body's detail too. Only these: another entry on a body that names nobody stays
            // unsent (#8306 chose the words a body's Soul is sent).
            if of_none && let Some(told) = self.own_alone(e, &readers, &named)? {
                orders.push(told);
                bodies.clear();
            }
            if !bodies.is_empty() {
                let bytes = copies(&|e| map(vec![(1, Value::Uint(1)), (2, e.to_value())]))?;
                for (body, keep) in bodies {
                    by_body.entry(body).or_default().push((
                        index,
                        bytes.clone(),
                        keep,
                        readers.clone(),
                    ));
                }
            }
            for ev in e.events.iter().flatten() {
                if ev.name.as_str() == SAID {
                    let s = Said::read(&ev.to_value(), e.envelope.audience)?;
                    let speaker = e.envelope.node;
                    // #5880: who hears is the speaker's activity, not distance. A public say (the say's reach) by a
                    // member of an activity with another member reaches those members within the circle's reach
                    // alone, whoever the world recorded near it at write (the sim's `said_by`, by distance); a say
                    // by one in no circle (a hail) reaches the hearers recorded, or those within its reach when none
                    // are. A turn into an activity (recorded hearers, the say's reach) reaches its members within
                    // the circle's reach. Shouts and whispers are as before. The speaker's own copy of a say always
                    // comes back to it. #8719: a public line said to a named Soul (the addressee its entry records)
                    // reaches that Soul too when it is within the say's reach, member or not; nobody else is added.
                    let say = s.reach_mm == SAY_REACH_MM;
                    let mut to = addressee(ev).map(|node| Named {
                        node,
                        hidden: self.places.is_body(node) && self.inside.hides(node),
                        added: false,
                    });
                    let hearers = if say && s.audience == Audience::Everyone {
                        let mut h = match self.circle_of(speaker) {
                            Some(circle) => circle,
                            None if s.hearers.is_empty() => {
                                let mut near = self.within_reach(speaker, s.reach_mm);
                                near.extend(self.round.get(&speaker).into_iter().flatten());
                                near
                            }
                            None => s.hearers,
                        };
                        if let Some(t) = to.as_mut()
                            && self.reaches(speaker, t.node, s.reach_mm)
                        {
                            t.added = h.insert(t.node);
                        }
                        h.insert(speaker);
                        h
                    } else if s.hearers.is_empty() {
                        self.within_reach(speaker, s.reach_mm)
                    } else if say
                        && matches!(s.audience, Audience::Of(a) if !s.hearers.contains(&a))
                    {
                        // Of those recorded, the ones still in it: one who left since is not counted.
                        let held: BTreeSet<Id> = match s.audience {
                            Audience::Of(a) => self.members.of(a).chain(self.roles.of(a)).collect(),
                            Audience::Everyone => BTreeSet::new(),
                        };
                        self.in_circle_reach(speaker, s.hearers.intersection(&held).copied())
                    } else {
                        s.hearers
                    };
                    // Said from inside a closed container (#8861, #8937): of those who would hear it, only the bodies
                    // whose Soul the container's audience lets see inside do, and the speaker. Its own copy counts
                    // those, and says of the Soul it was said to only whether it heard.
                    let mut said_to = readers.clone();
                    let (hearers, to) = match &kept_inside {
                        None => (hearers, to),
                        Some(about) => {
                            match self.heard_inside(speaker, about, &hearers, &written_for) {
                                // Its copy says the one it named did not hear, as any other's would (#8962).
                                None => (
                                    BTreeSet::from([speaker]),
                                    to.map(|t| Named { added: false, ..t }),
                                ),
                                Some((heard, souls)) => {
                                    if !souls.is_empty() {
                                        let kept = said_to.iter().flat_map(|r| r.iter()).copied();
                                        said_to = Some(Arc::new(kept.chain(souls).collect()));
                                    }
                                    // One who was named and is kept out was not added, so the count stays whole.
                                    let to = to.map(|t| Named {
                                        added: t.added && heard.contains(&t.node),
                                        ..t
                                    });
                                    (heard, to)
                                }
                            }
                        }
                    };
                    if !hearers.is_empty() {
                        let b = copies(&Effect::to_value)?;
                        said.push((b, hearers, said_to, Some(s.words), Some(speaker), to));
                    }
                } else if let Some(to) = replica::activity::addressed(ev.name.as_str(), &ev.fields)
                    && !to.is_empty()
                {
                    // An offer to each body asked, its decline to the asker, its lapse to the asker and those it names (E8,
                    // C2): addressed like speech.
                    said.push((
                        copies(&Effect::to_value)?,
                        to,
                        readers.clone(),
                        None,
                        None,
                        None,
                    ));
                }
            }
            if !members.is_empty() {
                said.push((
                    copies(&Effect::to_value)?,
                    members,
                    readers.clone(),
                    None,
                    None,
                    None,
                ));
            }
        }
        let new_second = self.second != Some(second);
        if new_second {
            if let Some(prev) = self.second {
                for s in self.subs.iter_mut().flatten() {
                    s.close(prev)?;
                }
            }
            self.second = Some(second);
            self.nodes = self.node_seconds(second)?;
        }
        for u in &said {
            // One still sent what it missed is told of this in its turn.
            let there = self.subs.iter_mut().flatten();
            for s in there.filter(|s| s.behind.is_none()) {
                tell(s, self.words.as_deref(), u)?;
            }
        }
        // A word is heard up to the second before its own ([`Hub::again`]), so that one is no hole.
        let first = part.effects.iter().map(|e| e.envelope.at).min();
        let last = first.map_or(second, |at| at.div_euclid(SAMPLE_US)) - 2;
        if self.said_from.is_some() && self.reached < last {
            self.holes.push_back((self.reached + 1, last));
            if self.holes.len() > SAID_KEPT
                && let Some((_, gone)) = self.holes.pop_front()
            {
                self.said_from = self.said_from.max(Some(gone + 1));
            }
        }
        // The hub's first second may have begun before it did.
        self.reached = self.reached.max(second);
        let reached = self.reached;
        self.said_from.get_or_insert(reached + 1);
        for u in said {
            self.said.push_back((reached, u));
            if self.said.len() > SAID_KEPT
                && let Some((gone, _)) = self.said.pop_front()
            {
                self.gone += 1;
                self.said_from = self.said_from.max(Some(gone + 1));
            }
        }
        while let Some((_, last)) = self.holes.front()
            && Some(*last) < self.said_from
        {
            self.holes.pop_front();
        }
        for s in self.subs.iter_mut().flatten() {
            s.catch_up(&self.said, self.gone, self.words.as_deref())?;
        }
        // #9271: what an order tells its own Soul is urgent, whatever the level of its view: a line forms in a crowd,
        // where the level is lowered to one that sends no entry, and an offer stands for seconds.
        for (body, readers, bytes) in &orders {
            for s in self.subs.iter_mut().flatten() {
                if s.sees(readers) && s.scopes.contains(&Scope::Follow(*body)) {
                    s.urgent.push_back(Out {
                        kind: Kind::Entry,
                        bytes: bytes.clone(),
                    });
                }
            }
        }
        // A creator's edits near each subscriber's followed bodies (#8824): urgent, like an addressed event.
        if !edits.is_empty() {
            // Encoded once for every subscriber told the same things.
            let mut encoded: BTreeMap<edited::Told, Arc<[u8]>> = BTreeMap::new();
            for s in self.subs.iter_mut().flatten() {
                let at: Vec<_> = s
                    .scopes
                    .iter()
                    .filter_map(|sc| match sc {
                        Scope::Follow(b) => self.places.on_floor(*b),
                        Scope::Node(_) => None,
                    })
                    .collect();
                for key in edits.near(&at) {
                    let bytes = match encoded.get(&key) {
                        Some(b) => b.clone(),
                        None => {
                            let b = bytes_of(edits.notice(&key))?;
                            encoded.insert(key, b.clone());
                            b
                        }
                    };
                    s.urgent.push_back(Out {
                        kind: Kind::Edited,
                        bytes,
                    });
                }
            }
        }
        for i in 0..self.subs.len() {
            self.serve(i, second, new_second, &by_body)?;
        }
        Ok(())
    }

    /// Entry `e` as each is told it, `wrap` making the item sent (#9226): as it is when it names nothing hidden
    /// (`named`, [`crate::closed::Inside::named`]); else without that, but for the Soul of a hidden body it names, told
    /// of its own, and for the one who says a line, whose copy says who heard it as before (#8962).
    ///
    /// A field the entry writes that its node's kind keeps to some ([`crate::closed::Inside::writes_kept`]) is told to
    /// the Souls of its rule's audience at the node now, and to the creator who wrote it; everyone else is told the
    /// entry without it, or not at all when nothing of it is left.
    fn copies(
        &self,
        e: &Effect,
        named: &BTreeSet<Id>,
        wrap: &dyn Fn(&Effect) -> Value,
    ) -> R<Copies> {
        let kept = self.inside.writes_kept(e);
        if named.is_empty() && !kept {
            let told = Some(bytes_of(wrap(e))?);
            return Ok(Copies {
                told,
                own: Vec::new(),
            });
        }
        let encoded = |e: Option<Effect>| e.map(|e| bytes_of(wrap(&e))).transpose();
        if kept {
            return self.copies_kept(e, named, &encoded);
        }
        let soul_of = |body: &Id| match self.body_owners.get(body) {
            Some(owners) if owners.len() == 1 => owners.values().next().copied(),
            _ => None,
        };
        let said = e.events.iter().flatten().any(|ev| ev.name.as_str() == SAID);
        let speaker = soul_of(&e.envelope.node).filter(|_| said);
        let mut own = Vec::new();
        for soul in named.iter().filter_map(soul_of).collect::<BTreeSet<Id>>() {
            if Some(soul) != speaker {
                own.push((soul, encoded(self.inside.told(e, named, Some(soul)))?));
            }
        }
        if let Some(speaker) = speaker {
            own.push((speaker, encoded(Some(e.clone()))?));
        }
        Ok(Copies {
            told: encoded(self.inside.told(e, named, None))?,
            own,
        })
    }

    /// [`Hub::copies`] of an entry that writes a kept field: each reader's copy is cut by both rules, the kept fields
    /// first.
    fn copies_kept(
        &self,
        e: &Effect,
        named: &BTreeSet<Id>,
        encoded: &dyn Fn(Option<Effect>) -> R<Option<Arc<[u8]>>>,
    ) -> R<Copies> {
        let cut = |soul: Option<Id>| {
            let e = self.inside.told_kept(e, soul)?;
            match named.is_empty() {
                true => Some(e),
                false => self.inside.told(&e, named, soul),
            }
        };
        let soul_of = |body: &Id| match self.body_owners.get(body) {
            Some(owners) if owners.len() == 1 => owners.values().next().copied(),
            _ => None,
        };
        // Who says a line reads its own entry with the names it said (#8962), cut by the kept fields alone.
        let said = e.events.iter().flatten().any(|ev| ev.name.as_str() == SAID);
        let speaker = soul_of(&e.envelope.node).filter(|_| said);
        let mut souls: BTreeSet<Id> = named.iter().filter_map(soul_of).collect();
        souls.extend(self.inside.kept_told(e));
        souls.extend(speaker);
        let mut own = Vec::new();
        // The creator whose entry it is reads what it wrote: a creator sees every field.
        if let replica::effects::Actor::Creator(c) = e.envelope.actor {
            own.push((c, encoded(Some(e.clone()))?));
        }
        for soul in souls {
            let copy = match Some(soul) == speaker {
                true => self.inside.told_kept(e, Some(soul)),
                false => cut(Some(soul)),
            };
            own.push((soul, encoded(copy)?));
        }
        Ok(Copies {
            told: encoded(cut(None))?,
            own,
        })
    }

    /// Of `hearers`, who hears a line `speaker` says in an entry about the nodes `about` in closed containers (#8937):
    /// the speaker, and each body whose one Soul every closed container above the speaker and above each of those
    /// nodes shows its contents to, by the containers' own rule ([`crate::closed::Inside::shows_to`]) as the log
    /// stands at this entry. With them, those bodies' Souls: the entry's readers besides its actor. Only a Soul the
    /// entry was written for (`written_for`) is counted. `None` when the speaker is itself in the open (its entry
    /// touches a thing inside): it alone hears, as before. Closed, never open, on a doubt: a body with no Soul, or
    /// with two, hears nothing, and nobody hears when a node the entry is about is gone with it.
    fn heard_inside(
        &self,
        speaker: Id,
        about: &[Id],
        hearers: &BTreeSet<Id>,
        written_for: &Readers,
    ) -> Option<(BTreeSet<Id>, BTreeSet<Id>)> {
        if !self.inside.hides(speaker) {
            return None;
        }
        let (mut heard, mut souls) = (BTreeSet::from([speaker]), BTreeSet::new());
        for &body in hearers {
            let soul = match self.body_owners.get(&body) {
                Some(owners) if owners.len() == 1 => owners.values().next().copied(),
                _ => None,
            };
            let Some(soul) = soul.filter(|_| body != speaker) else {
                continue;
            };
            if written_for.as_ref().is_none_or(|r| r.contains(&soul))
                && self.inside.shows_to(speaker, soul)
                && about.iter().all(|n| self.inside.shows_to(*n, soul))
            {
                heard.insert(body);
                souls.insert(soul);
            }
        }
        Some((heard, souls))
    }

    /// An entry of an order that tells its own Soul something ([`sim::orders::TO_ITS_SOUL`]: its record, its place in
    /// a line, what it is offered, its end), written on its body with no changes, when it is nobody's by
    /// [`Hub::bodies_of`] (#9143): that body, who reads it (the body and its one Soul, of those `readers` lets read
    /// it), and the entry as that Soul is told it, without the things hidden from it that it names (`named`, #9226): a
    /// thing in a closed container that shows it to this Soul stays named (#9271). `None` for any other entry, which
    /// stays nobody's, and when nothing of it is left. Every event of the entry must be one of those words: an order's
    /// entry is written with one event, and one given a second, unlisted event would go to nobody, unsaid.
    fn own_alone(&self, e: &Effect, readers: &Readers, named: &BTreeSet<Id>) -> R<Option<Told>> {
        let body = e.envelope.node;
        let told = |name: &str| sim::orders::TO_ITS_SOUL.contains(&name);
        let of_order = matches!(&e.body, Body::Changes(cs) if cs.is_empty())
            && e.events
                .as_ref()
                .is_some_and(|evs| !evs.is_empty() && evs.iter().all(|ev| told(ev.name.as_str())));
        if !of_order || !self.places.is_body(body) {
            return Ok(None);
        }
        let soul = match self.body_owners.get(&body) {
            Some(owners) if owners.len() == 1 => owners.values().next().copied(),
            _ => None,
        };
        let own: BTreeSet<Id> = std::iter::once(body).chain(soul).collect();
        let own = match readers {
            None => own,
            Some(r) => own.intersection(r).copied().collect(),
        };
        let entry = if named.is_empty() {
            Some(e.to_value())
        } else {
            self.inside.told(e, named, soul).map(|e| e.to_value())
        };
        entry
            .map(|e| {
                let item = bytes_of(map(vec![(1, Value::Uint(1)), (2, e)]))?;
                Ok((body, Some(Arc::new(own)), item))
            })
            .transpose()
    }

    /// The bodies an entry is of, each once, and whether `sampled` keeps it in any second for that body (all but a
    /// plain motion sample). An entry that changes no body but names one in an event's field 1 is that body's, kept: a
    /// move's start and end (`souls:move-started`, `souls:move-ended`, written on the zone with no changes), which a
    /// Soul near it reads as that body arriving (0.134 I3).
    fn bodies_of(&self, e: &Effect) -> Vec<(Id, bool)> {
        let Body::Changes(cs) = &e.body else {
            return if self.places.is_body(e.envelope.node) {
                vec![(e.envelope.node, true)]
            } else {
                Vec::new()
            };
        };
        if cs.is_empty() {
            return e
                .events
                .iter()
                .flatten()
                .filter_map(|ev| read_id(ev.fields.get(&1)?).ok())
                .find(|b| self.places.is_body(*b))
                .map(|b| vec![(b, true)])
                .unwrap_or_default();
        }
        let mut out: Vec<(Id, bool)> = Vec::new();
        for c in cs {
            let (node, keep) = match &c.change {
                Change::Motion(h) => (h.node, h.from != h.to || h.linear == Vec3::ZERO),
                Change::Create { node, .. }
                | Change::Remove { node }
                | Change::Reparent { node, .. }
                | Change::Set { node, .. }
                | Change::Rows { node, .. } => (*node, true),
                _ => continue,
            };
            if !self.places.is_body(node) {
                continue;
            }
            match out.iter_mut().find(|(b, _)| *b == node) {
                Some(o) => o.1 |= keep,
                None => out.push((node, keep)),
            }
        }
        out
    }

    /// Every node's items for a new world second, and its counts by cell kept for the next.
    fn node_seconds(&mut self, second: i64) -> R<BTreeMap<Id, NodeSecond>> {
        let mut now = self.places.cells(GRID);
        // A node whose last body left keeps an empty table, so its cells go as emptied and then as no changes.
        for (node, (size, _)) in &self.tables {
            now.entry(*node).or_insert_with(|| (*size, Table::new()));
        }
        let mut out = BTreeMap::new();
        for (node, t) in &now {
            out.insert(*node, node_second(*node, second, t, self.tables.get(node))?);
        }
        self.tables = now;
        Ok(out)
    }

    fn serve(&mut self, i: usize, second: i64, new_second: bool, by_body: &ByBody) -> R<()> {
        let places = &self.places;
        let nodes = &self.nodes;
        let Some(s) = self.subs[i].as_mut() else {
            return Ok(());
        };
        // 1. The followed room: a new one is added, its counts sent, before the old is dropped.
        let mut extra: Vec<Out> = Vec::new();
        for sc in s.scopes.clone() {
            let Scope::Follow(body) = sc else { continue };
            let now = places.of(body).map(|(n, _)| n);
            let was = s.follow.map(|(_, n)| n);
            if now != was {
                if let Some(n) = now {
                    s.add(n)?;
                    // Its counts as they are now, before the old room goes (a change of room is rare: one pass).
                    // Built from mid-second, so not a table the next second's changes apply to: that one is whole.
                    let t = places.cells(GRID).remove(&n).unwrap_or_default();
                    s.urgent.push_back(Out {
                        kind: Kind::Cells,
                        bytes: node_second(n, second, &t, None)?.cells,
                    });
                }
                if let Some(o) = was {
                    s.drop_node(o)?;
                }
                s.follow = now.map(|n| (body, n));
            }
            // 2. The interest set, the same whatever the level or the budget.
            let before = s.interest.set.clone();
            if s.interest.update(places, body) {
                let entered: Vec<Value> = s
                    .interest
                    .set
                    .difference(&before)
                    .map(|id| id.to_value())
                    .collect();
                let left: Vec<Value> = before
                    .difference(&s.interest.set)
                    .map(|id| id.to_value())
                    .collect();
                let v = map(vec![
                    (1, Value::Uint(2)),
                    (2, Value::Array(entered)),
                    (3, Value::Array(left)),
                ]);
                extra.push(Out {
                    kind: Kind::Members,
                    bytes: bytes_of(v)?,
                });
            }
        }
        // 3. What each level would send this tick, and its cost.
        // Each level's entries by their index in the part (#7278): an entry of two bodies in the set goes once, and a
        // Soul gets its entries in log order, so a body's walk never comes after its later stop.
        let mut full: BTreeMap<u32, Out> = BTreeMap::new();
        let mut sampled: BTreeMap<u32, Out> = BTreeMap::new();
        for id in &s.interest.set {
            for (index, bytes, keep, readers) in by_body.get(id).into_iter().flatten() {
                if !s.sees(readers) {
                    continue;
                }
                let Some(bytes) = bytes.of(s) else {
                    continue;
                };
                let o = || Out {
                    kind: Kind::Entry,
                    bytes: bytes.clone(),
                };
                if !sampled.contains_key(index) && (*keep || s.sampled.get(id) != Some(&second)) {
                    s.sampled.insert(*id, second);
                    sampled.insert(*index, o());
                }
                full.entry(*index).or_insert_with(o);
            }
        }
        let full: Vec<Out> = full.into_values().collect();
        let sampled: Vec<Out> = sampled.into_values().collect();
        s.sampled.retain(|id, _| s.interest.set.contains(id));
        let mut cells: Vec<Out> = Vec::new();
        let mut counts: Vec<Out> = Vec::new();
        if new_second {
            // A table is kept only while every second's changes reach the client.
            if s.resync || s.grant.level == Level::Counts {
                s.tables.clear();
                s.resync = false;
            }
            for n in &s.held {
                let built;
                let ns = match nodes.get(n) {
                    Some(ns) => ns,
                    None => {
                        built = node_second(*n, second, &(0, Table::new()), None)?;
                        &built
                    }
                };
                let changes = ns.changes.clone().filter(|_| s.tables.contains(n));
                cells.push(match changes {
                    Some(bytes) => Out {
                        kind: Kind::Changes,
                        bytes,
                    },
                    None => {
                        s.tables.insert(*n);
                        Out {
                            kind: Kind::Cells,
                            bytes: ns.cells.clone(),
                        }
                    }
                });
                counts.push(Out {
                    kind: Kind::Count,
                    bytes: ns.count.clone(),
                });
            }
        }
        let size = |v: &[Out]| v.iter().map(|o| o.bytes.len() as u64).sum::<u64>();
        let (members, cells_n) = (size(&extra), size(&cells));
        s.cost[0] += size(&full) + members + cells_n;
        s.cost[1] += size(&sampled) + members + cells_n;
        s.cost[2] += members + cells_n;
        s.cost[3] += size(&counts);
        if s.grant.level == Level::Full {
            s.stats.due += full.len() as u64;
        }
        // 4. Send: urgent first, then the granted level's detail, the summary of the rest first.
        let detail = match s.grant.level {
            Level::Full => [cells, extra, full].concat(),
            Level::Sampled => [cells, extra, sampled].concat(),
            Level::Outline => [cells, extra].concat(),
            Level::Counts => counts,
        };
        s.send(detail);
        Ok(())
    }
}

/// A node's items for world second `second`: its whole table (`now`, with its grid's size), the cells changed since
/// `prev` (unless there is none or its grid's size differs), and its one count.
fn node_second(
    node: Id,
    second: i64,
    now: &(i64, Table),
    prev: Option<&(i64, Table)>,
) -> R<NodeSecond> {
    let (size, t) = now;
    let total: u64 = t.values().map(|n| u64::from(*n)).sum();
    let row =
        |(i, j): (i64, i64), n: u32| Value::Array(vec![int(i), int(j), Value::Uint(n.into())]);
    let head = |k: u64| vec![(1, Value::Uint(k)), (2, node.to_value()), (3, int(second))];
    let mut cells = head(3);
    cells.push((
        4,
        Value::Array(t.iter().map(|(c, n)| row(*c, *n)).collect()),
    ));
    cells.push((5, int(*size)));
    let changes = match prev {
        Some((was_size, was)) if was_size == size => {
            let mut rows = Vec::new();
            for c in t.keys().chain(was.keys().filter(|c| !t.contains_key(c))) {
                let n = t.get(c).copied().unwrap_or(0);
                if was.get(c) != Some(&n) {
                    rows.push((*c, n));
                }
            }
            rows.sort_unstable();
            let mut v = head(10);
            v.push((
                4,
                Value::Array(rows.into_iter().map(|(c, n)| row(c, n)).collect()),
            ));
            Some(bytes_of(map(v))?)
        }
        _ => None,
    };
    let mut count = head(4);
    count.push((4, Value::Uint(total)));
    Ok(NodeSecond {
        cells: bytes_of(map(cells))?,
        changes,
        count: bytes_of(map(count))?,
    })
}

/// The bytes of a node's counts by cell in one world second, whole and as changes since `prev`: for measuring the
/// forms (the `subscription` bench).
pub fn cell_bytes(
    node: Id,
    second: i64,
    now: &(i64, Table),
    prev: Option<&(i64, Table)>,
) -> R<(usize, Option<usize>)> {
    let ns = node_second(node, second, now, prev)?;
    Ok((ns.cells.len(), ns.changes.map(|c| c.len())))
}

#[cfg(test)]
mod ownership_tests {
    use super::*;
    use replica::effects::{Actor, Cause, ChangeRec, Envelope, Header, Rest, schema_hash};
    use replica::encode::Name;
    use replica::ids::{Hash, Purpose, Scope as IdScope};
    use replica::pose::{Frame, Pose, Quat, Support};

    fn id(n: u64) -> Id {
        Id::new(IdScope([0x65; 16]), n).unwrap()
    }
    fn name(s: &str) -> Name {
        Name::new(s).unwrap()
    }
    fn effect(changes: Vec<Change>) -> Effect {
        Effect {
            envelope: Envelope {
                sequence: 0,
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node: id(1),
            },
            body: Body::Changes(
                changes
                    .into_iter()
                    .map(|change| ChangeRec {
                        change,
                        rest: Rest::new(),
                    })
                    .collect(),
            ),
            events: None,
            rest: Rest::new(),
        }
    }
    fn owned(link: Id, soul: Id, owner: End) -> Change {
        Change::Link {
            link,
            ty: name("souls:body-of"),
            ends: [id(2), soul],
            owner,
            audience: Audience::Everyone,
        }
    }

    #[test]
    fn ownership_replays_and_never_comes_from_follow_targets() {
        let body_kind = name(&format!("souls:body@1220{}", "00".repeat(32)));
        let ground_kind = name(&format!("test:ground@1220{}", "00".repeat(32)));
        let mut kinds = vec![body_kind.clone(), ground_kind.clone()];
        kinds.sort();
        let header = Header::read(
            &encode(&Value::Map(BTreeMap::from([
                (
                    1,
                    Value::Bytes(Hash::of(Purpose::Fixture, b"c30/ownership").to_bytes()),
                ),
                (2, Value::Bytes(schema_hash().to_bytes())),
                (3, Value::Bytes(id(1).scope().0.to_vec())),
                (4, id(1).to_value()),
                (5, Value::Uint(0)),
                (
                    6,
                    Value::Array(kinds.into_iter().map(Value::Text).collect()),
                ),
                (7, Value::Array(vec![])),
            ])))
            .unwrap(),
        )
        .unwrap();
        let mut tree = Tree::start(id(1), ground_kind);
        let mut live = Hub::new();
        live.seed(&tree);
        let birth = effect(vec![
            Change::Create {
                node: id(2),
                kind: body_kind,
                pose: Pose {
                    frame: Frame {
                        node: id(1),
                        slot: None,
                    },
                    position: Vec3::ZERO,
                    orientation: Quat::IDENTITY,
                    support: Support::Surface {
                        surface: id(1),
                        height: 0,
                    },
                },
                audience: Audience::Everyone,
                fields: BTreeMap::new(),
            },
            owned(id(3), id(4), End::First),
        ]);
        let part = replica::views::entry_part(&header, &birth).unwrap();
        tree.apply(&header, &part).unwrap();
        live.tick(&part).unwrap();
        let mut replay = Hub::new();
        replay.seed(&tree);
        assert_eq!(
            live.readers(Audience::Of(id(2))),
            replay.readers(Audience::Of(id(2)))
        );
        let reader = |h: &mut Hub, principal| {
            let sub = h
                .subscribe_as(
                    Request {
                        scopes: vec![Scope::Follow(id(2))],
                        level: Level::Full,
                        budget: 10_000_000,
                    },
                    BTreeSet::from([principal]),
                )
                .unwrap();
            h.subs[sub]
                .as_ref()
                .unwrap()
                .sees(&h.readers(Audience::Of(id(2))))
        };
        assert!(
            reader(&mut live, id(4)),
            "the body's owner reads its private audience"
        );
        assert!(
            !reader(&mut live, id(5)),
            "following another body confers no private authority"
        );
        assert!(
            reader(&mut live, id(2)),
            "legacy direct body audiences remain valid"
        );
        live.members_apply(&effect(vec![owned(id(6), id(5), End::First)]));
        assert!(
            !reader(&mut live, id(4)) && !reader(&mut live, id(5)),
            "ambiguous ownership fails closed"
        );
        live.members_apply(&effect(vec![Change::Unlink { link: id(3) }]));
        assert!(
            !reader(&mut live, id(4)) && reader(&mut live, id(5)),
            "replacement revokes the prior principal"
        );
        live.members_apply(&effect(vec![owned(id(6), id(4), End::Second)]));
        assert!(
            !reader(&mut live, id(4)) && !reader(&mut live, id(5)),
            "invalid ownership revokes aliases"
        );
        live.members_apply(&effect(vec![owned(id(7), id(4), End::First)]));
        live.members_apply(&effect(vec![Change::Remove { node: id(2) }]));
        assert!(!reader(&mut live, id(4)), "removal revokes the alias");
    }
}

#[cfg(test)]
mod seed_speech_tests {
    use super::*;
    use replica::effects::{Actor, Cause, ChangeRec, Envelope, Event, Header, Rest, schema_hash};
    use replica::encode::{Name, decode};
    use replica::ids::{Hash, Purpose, Scope as IdScope};
    use replica::pose::{Frame, Pose, Quat, Support};
    use replica::speech::heard;

    fn id(n: u64) -> Id {
        Id::new(IdScope([0x58; 16]), n).unwrap()
    }
    fn name(s: &str) -> Name {
        Name::new(s).unwrap()
    }
    fn pinned(kind: &str) -> Name {
        name(&format!("{kind}@1220{}", "00".repeat(32)))
    }
    fn on_ground(x: i64) -> Pose {
        Pose {
            frame: Frame {
                node: id(1),
                slot: None,
            },
            position: Vec3::new(x, 0, 0),
            orientation: Quat::IDENTITY,
            support: Support::Surface {
                surface: id(1),
                height: 0,
            },
        }
    }
    fn effect(node: Id, changes: Vec<Change>, events: Option<Vec<Event>>) -> Effect {
        Effect {
            envelope: Envelope {
                sequence: 0,
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node,
            },
            body: Body::Changes(
                changes
                    .into_iter()
                    .map(|change| ChangeRec {
                        change,
                        rest: Rest::new(),
                    })
                    .collect(),
            ),
            events,
            rest: Rest::new(),
        }
    }

    /// #5880: a world started again from its checkpoint (`Hub::seed`, no part replayed) knows its lectures' circles.
    /// A tree holding a hall lecture's role links, the speaker's and the back row's at 11 m: a say reaches the back
    /// row and not the outsider 2 m away whom the world recorded near.
    #[test]
    fn a_seeded_lectures_role_links_are_its_circle() {
        let (body, ground, hall) = (
            pinned("souls:body"),
            pinned("test:ground"),
            pinned("eden:hall_lecture"),
        );
        let mut kinds = vec![body.clone(), ground.clone(), hall.clone()];
        kinds.sort();
        let header = Header::read(
            &encode(&Value::Map(BTreeMap::from([
                (
                    1,
                    Value::Bytes(Hash::of(Purpose::Fixture, b"5880/seed").to_bytes()),
                ),
                (2, Value::Bytes(schema_hash().to_bytes())),
                (3, Value::Bytes(id(1).scope().0.to_vec())),
                (4, id(1).to_value()),
                (5, Value::Uint(0)),
                (
                    6,
                    Value::Array(kinds.into_iter().map(Value::Text).collect()),
                ),
                (7, Value::Array(vec![])),
            ])))
            .unwrap(),
        )
        .unwrap();
        let (lecture, speaker, back, outsider) = (id(50), id(10), id(12), id(13));
        let create = |node, kind: &Name, x| Change::Create {
            node,
            kind: kind.clone(),
            pose: on_ground(x),
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        };
        let role = |link, holder, ty: &str| Change::Link {
            link,
            ty: name(ty),
            ends: [holder, lecture],
            owner: End::Second,
            audience: Audience::Everyone,
        };
        let mut tree = Tree::start(id(1), ground);
        for (i, mut e) in [
            effect(id(1), vec![create(lecture, &hall, 0)], None),
            effect(id(1), vec![create(speaker, &body, 0)], None),
            effect(id(1), vec![create(back, &body, 11_000_000)], None),
            effect(id(1), vec![create(outsider, &body, -2_000_000)], None),
            effect(lecture, vec![role(id(60), speaker, "eden:speaker")], None),
            effect(lecture, vec![role(id(62), back, "eden:listener")], None),
        ]
        .into_iter()
        .enumerate()
        {
            e.envelope.sequence = u64::try_from(i).unwrap();
            let part = replica::views::entry_part(&header, &e).unwrap();
            tree.apply(&header, &part).unwrap();
        }
        let links = ["eden:speaker", "eden:listener"].map(|t| RoleLink {
            ty: name(t),
            soul: false,
            on: "eden:hall_lecture".into(),
            most: None,
        });
        let mut hub = Hub::new();
        hub.roles(&links);
        hub.seed(&tree);
        let follow = |h: &mut Hub, b: Id| {
            h.subscribe_as(
                Request {
                    scopes: vec![Scope::Follow(b)],
                    level: Level::Full,
                    budget: 10_000_000,
                },
                BTreeSet::from([b]),
            )
            .unwrap()
        };
        let (sb, so) = (follow(&mut hub, back), follow(&mut hub, outsider));
        let said = Said {
            words: id(90),
            reach_mm: SAY_REACH_MM,
            audience: Audience::Everyone,
            hearers: BTreeSet::from([speaker, outsider]),
            length: 1_000_000,
        };
        let mut say = effect(speaker, Vec::new(), Some(vec![said.event()]));
        say.envelope.sequence = 6;
        hub.tick(&replica::views::entry_part(&header, &say).unwrap())
            .unwrap();
        let lines = |h: &mut Hub, s: usize| {
            h.drain(s)
                .iter()
                .filter(|o| heard(&o.bytes).ok().flatten().is_some())
                .count()
        };
        assert_eq!(lines(&mut hub, sb), 1, "the back row hears after a restart");
        assert_eq!(lines(&mut hub, so), 0, "the outsider does not");
    }

    #[test]
    fn i8107_an_ended_subscriptions_number_is_used_again() {
        let mut hub = Hub::new();
        let follow = |hub: &mut Hub, body: u64| {
            hub.subscribe_as(
                Request {
                    scopes: vec![Scope::Follow(id(body))],
                    level: Level::Full,
                    budget: 1_000_000,
                },
                BTreeSet::from([id(body)]),
            )
            .unwrap()
        };
        let kept = follow(&mut hub, 2);
        for _ in 0..100 {
            let sub = follow(&mut hub, 3);
            assert_ne!(sub, kept);
            assert!(!hub.drain(sub).is_empty(), "a new one's grant is its own");
            hub.unsubscribe(sub);
            assert!(hub.drain(sub).is_empty());
        }
        assert_eq!(hub.subs.len(), 2, "as long as the most held at once");
        assert_eq!(
            hub.subs[kept].as_ref().unwrap().scopes,
            [Scope::Follow(id(2))]
        );
    }

    /// A whisper to body `to`, in a tick of its own at world second `second`.
    fn whisper(hub: &mut Hub, second: i64, sequence: u64, to: u64) {
        let audience = Audience::Of(id(to));
        let said = Said {
            words: id(90),
            reach_mm: 1_000,
            audience,
            hearers: BTreeSet::from([id(to)]),
            length: 500_000,
        };
        let mut e = effect(id(4), Vec::new(), Some(vec![said.event()]));
        e.envelope.audience = audience;
        e.envelope.sequence = sequence;
        e.envelope.at = second * SAMPLE_US;
        let part = map(vec![
            (
                1,
                Value::Bytes(Hash::of(Purpose::Fixture, b"9515").to_bytes()),
            ),
            (2, Value::Array(vec![e.to_value()])),
        ]);
        hub.tick(&Part::read(&encode(&part).unwrap()).unwrap())
            .unwrap();
    }

    /// #9515: one who missed what was addressed to it is sent it again from the second it asks for, only what it hears
    /// and may read, and told whether that is all of it.
    #[test]
    fn i9515_what_was_addressed_to_it_is_sent_again_from_a_second() {
        let mut hub = Hub::new();
        // What a new subscriber following `body` is sent again since `second`: the sequences, and whether it is all.
        let again = |hub: &mut Hub, body: u64, second: i64| {
            let r = Request {
                scopes: vec![Scope::Follow(id(body))],
                level: Level::Counts,
                budget: 1_000_000,
            };
            let sub = hub.subscribe_as(r, BTreeSet::from([id(body)])).unwrap();
            hub.again(sub, second).unwrap();
            let out = hub.drain(sub);
            hub.unsubscribe(sub);
            let sequences: Vec<u64> = out
                .iter()
                .filter_map(|o| heard(&o.bytes).unwrap())
                .map(|h| h.sequence)
                .collect();
            let last = decode(&out.last().unwrap().bytes).unwrap().value;
            let whole = |all: u64| {
                map(vec![
                    (1, Value::Uint(12)),
                    (2, int(second)),
                    (3, Value::Uint(all)),
                ])
            };
            assert!(last == whole(1) || last == whole(0), "{last:?}");
            // That some is missing is told before what there is.
            let lost = out.iter().position(|o| o.kind == Kind::Lost);
            let word = out.iter().position(|o| heard(&o.bytes).unwrap().is_some());
            assert_eq!(lost.is_some(), last == whole(0));
            assert!(lost.is_none_or(|at| word.is_none_or(|word| at < word)));
            (sequences, last == whole(1))
        };
        assert_eq!(again(&mut hub, 2, 5), (vec![], false), "nothing is known");
        for (second, sequence, to) in [(10, 1, 2), (11, 2, 2), (11, 3, 3), (12, 4, 2)] {
            whisper(&mut hub, second, sequence, to);
        }
        assert_eq!(again(&mut hub, 2, 11), (vec![2, 4], true));
        assert_eq!(again(&mut hub, 3, 11), (vec![3], true), "its own alone");
        assert_eq!(again(&mut hub, 2, 12), (vec![4], true));
        // A second it has not reached: it is back from an older state, and what it has since then is new to who asks.
        assert_eq!(again(&mut hub, 2, 13), (vec![1, 2, 4], false));
        assert_eq!(again(&mut hub, 3, 99), (vec![3], false), "its own alone");
        // The hub may have begun within its first second.
        assert_eq!(again(&mut hub, 2, 10), (vec![1, 2, 4], false));
        // Said after the counts of second 13 with a time in second 12: one who heard those counts and lost it is sent it.
        whisper(&mut hub, 13, 5, 3);
        whisper(&mut hub, 12, 6, 2);
        assert_eq!(again(&mut hub, 2, 13), (vec![6], true));
        // Past the bound the oldest are let go, and one who asks from them is told so.
        for n in 0..SAID_KEPT as u64 {
            whisper(&mut hub, 14, 100 + n, 3);
        }
        assert_eq!(hub.said.len(), SAID_KEPT);
        // One who was cut off for all of it is sent it within its own budget, as anything else.
        let r = Request {
            scopes: vec![Scope::Follow(id(3))],
            level: Level::Counts,
            budget: 8_000,
        };
        let sub = hub.subscribe_as(r, BTreeSet::from([id(3)])).unwrap();
        hub.again(sub, 14).unwrap();
        let sent: usize = hub.drain(sub).iter().map(|o| o.bytes.len()).sum();
        assert!((1..=8_000).contains(&sent), "{sent} bytes at once");
        hub.unsubscribe(sub);
        assert_eq!(again(&mut hub, 2, 13), (vec![], false));
        assert_eq!(again(&mut hub, 2, 14), (vec![], true));
        // A log that ends with second 14, and a world that goes on from it in second 40. Who heard up to 25 heard it from
        // a world that is no more, and is told so though this one is past 25; who heard a word of 40 heard up to 39.
        let mut hub = Hub::new();
        whisper(&mut hub, 13, 4_998, 2);
        whisper(&mut hub, 14, 4_999, 2);
        whisper(&mut hub, 40, 5_000, 2);
        whisper(&mut hub, 41, 5_001, 2);
        for (second, sent, whole) in [
            (14, vec![4_999, 5_000, 5_001], true),
            (15, vec![5_000, 5_001], false),
            (25, vec![5_000, 5_001], false),
            (38, vec![5_000, 5_001], false),
            (39, vec![5_000, 5_001], true),
            (40, vec![5_000, 5_001], true),
            (41, vec![5_001], true),
        ] {
            assert_eq!(again(&mut hub, 2, second), (sent, whole), "{second}");
        }
        // A quiet world has many such runs: no more are held than words, and who asks from before the oldest is told that
        // it is not all.
        assert_eq!(hub.holes, [(15, 38)]);
        let runs = SAID_KEPT as i64;
        for n in 1..=runs {
            let mut e = effect(id(4), Vec::new(), None);
            e.envelope.at = (41 + 10 * n) * SAMPLE_US;
            let part = map(vec![
                (
                    1,
                    Value::Bytes(Hash::of(Purpose::Fixture, b"9515").to_bytes()),
                ),
                (2, Value::Array(vec![e.to_value()])),
            ]);
            hub.tick(&Part::read(&encode(&part).unwrap()).unwrap())
                .unwrap();
        }
        assert_eq!(hub.holes.len(), SAID_KEPT);
        assert!(!again(&mut hub, 2, 14).1, "before the oldest run held");
        assert!(again(&mut hub, 2, 41).1);
        assert!(again(&mut hub, 2, 41 + 10 * runs).1);
        // The same log, and a world that starts from it in second 40: it writes first what it owed (its sky changed in
        // second 25). It is told where the log ended: no inbox heard it after that, whatever was written there.
        let restarted = || {
            let mut hub = Hub::new();
            whisper(&mut hub, 13, 4_998, 2);
            whisper(&mut hub, 14, 4_999, 2);
            hub.log_ends();
            whisper(&mut hub, 25, 5_000, 4);
            whisper(&mut hub, 40, 5_001, 2);
            whisper(&mut hub, 41, 5_002, 2);
            hub
        };
        for second in [15, 23, 24, 25, 26, 38, 39, 40, 41] {
            let mut hub = restarted();
            // Told so again when it asks again, having lost what it was sent; then it hears this run.
            for _ in 0..2 {
                let sent = vec![5_001, 5_002];
                assert_eq!(again(&mut hub, 2, second), (sent, false), "{second}");
            }
            whisper(&mut hub, 50, 5_003, 2);
            assert_eq!(again(&mut hub, 2, 50), (vec![5_003], true), "{second}");
        }
        // #11282: the ticks it owes go on from the log's last second. A word said in that second, after the log's end,
        // is this run's too, and one said before it is not sent.
        let mut hub = Hub::new();
        whisper(&mut hub, 14, 4_999, 2);
        hub.log_ends();
        whisper(&mut hub, 14, 5_000, 2);
        whisper(&mut hub, 40, 5_001, 2);
        assert_eq!(again(&mut hub, 2, 16), (vec![5_000, 5_001], false));
        let mut hub = restarted();
        assert_eq!(again(&mut hub, 2, 14), (vec![4_999, 5_001, 5_002], true));
        // It listened from second 41 on, and may have had a word of second 40, so all before that.
        assert_eq!(again(&mut hub, 2, 39), (vec![5_001, 5_002], true));
        assert_eq!(again(&mut hub, 3, 39), (vec![], false), "its own alone");
        // Nothing of the log was read, as after a checkpoint: nothing is known of any second before this run.
        for second in [24, 25, 26, 40] {
            let mut hub = Hub::new();
            hub.log_ends();
            whisper(&mut hub, 25, 5_000, 4);
            whisper(&mut hub, 40, 5_001, 2);
            assert_eq!(again(&mut hub, 2, second), (vec![5_001], false), "{second}");
        }
    }

    /// #9515: no more inboxes are noted than the bound. The one that listens longest is let go first, and is told that
    /// words may be missing when it asks.
    #[test]
    fn i9515_so_many_inboxes_are_noted_and_no_more() {
        let mut hub = Hub::new();
        whisper(&mut hub, 14, 1, 2);
        hub.log_ends();
        whisper(&mut hub, 40, 2, 2);
        // An inbox for `body` that asks from second `since`, if it does: whether it is told that it has everything.
        let listens = |hub: &mut Hub, body: u64, since: Option<i64>| {
            let r = Request {
                scopes: vec![Scope::Follow(id(body))],
                level: Level::Counts,
                budget: 1_000_000,
            };
            let sub = hub.subscribe_as(r, BTreeSet::from([id(body)])).unwrap();
            if let Some(since) = since {
                hub.again(sub, since).unwrap();
            }
            let sent = hub.drain(sub);
            hub.unsubscribe(sub);
            let mark = sent.iter().find(|o| o.kind == Kind::Again)?;
            let Value::Map(m) = decode(&mark.bytes).unwrap().value else {
                panic!("a map");
            };
            Some(m[&3] == Value::Uint(1))
        };
        assert_eq!(listens(&mut hub, 2, None), None);
        whisper(&mut hub, 41, 3, 2);
        let others = 1_000..1_000 + LISTENS_KEPT as u64;
        for body in others.clone().skip(1) {
            listens(&mut hub, body, None);
        }
        assert_eq!(listens(&mut hub, 2, Some(41)), Some(true), "still noted");
        listens(&mut hub, others.start, None);
        assert_eq!(hub.listens.len(), LISTENS_KEPT);
        assert_eq!(listens(&mut hub, 2, Some(41)), Some(false), "let go");
        assert_eq!(hub.listens.len(), LISTENS_KEPT);
    }

    /// #9515: one who missed more than its budget holds is sent it over the seconds that follow, in order and each once,
    /// with what is said to it meanwhile; no more waits in memory than its second has room for; and it is told that it
    /// was all, or that the hub let some go before their turn.
    #[test]
    fn i9515_much_that_was_missed_is_read_only_as_it_is_sent() {
        const BUDGET: u64 = 8_000;
        // One line a second goes on, and in the second case a flood of them comes first.
        for (flood, whole) in [(1, true), (SAID_KEPT as u64 / 2, false)] {
            let mut hub = Hub::new();
            let mut sequence = 0;
            let mut says = |hub: &mut Hub, second: i64, lines: u64| {
                for _ in 0..lines {
                    sequence += 1;
                    whisper(hub, second, sequence, 3);
                }
                sequence
            };
            says(&mut hub, 10, 1);
            says(&mut hub, 11, SAID_KEPT as u64 - 100);
            let r = Request {
                scopes: vec![Scope::Follow(id(3))],
                level: Level::Counts,
                budget: BUDGET,
            };
            let sub = hub.subscribe_as(r, BTreeSet::from([id(3)])).unwrap();
            hub.again(sub, 11).unwrap();
            let (mut got, mut told) = (Vec::new(), None);
            // How many it had when it was told that some is missing.
            let mut lost = None;
            let mut last = 0;
            for second in 12..200 {
                let queued: usize = {
                    let s = hub.subs[sub].as_ref().unwrap();
                    s.urgent.iter().map(|o| o.bytes.len()).sum()
                };
                assert!(queued as u64 <= BUDGET, "{queued} bytes wait");
                let out = hub.drain(sub);
                let sent: usize = out.iter().map(|o| o.bytes.len()).sum();
                assert!(sent as u64 <= BUDGET, "{sent} bytes in second {second}");
                for o in &out {
                    if let Some(h) = heard(&o.bytes).unwrap() {
                        got.push(h.sequence);
                    } else if o.kind == Kind::Again {
                        let Value::Map(m) = decode(&o.bytes).unwrap().value else {
                            panic!("a map");
                        };
                        assert_eq!(told, None, "told once");
                        told = Some(m[&3] == Value::Uint(1));
                    } else if o.kind == Kind::Lost {
                        assert_eq!((lost, told), (None, None), "once, before the end");
                        lost = Some(got.len());
                    }
                }
                if told.is_some() && got.last() == Some(&last) {
                    break;
                }
                last = says(&mut hub, second, if second < 14 { flood } else { 1 });
            }
            assert_eq!(told, Some(whole));
            assert!(got.is_sorted_by(|a, b| a < b), "in order, each once");
            let all = 2..=last;
            assert_eq!(all.eq(got.iter().copied()), whole, "{} sent", got.len());
            // It is told just where the missing ones would have been.
            let hole = got.windows(2).position(|w| w[0] + 1 != w[1]);
            assert_eq!(lost, hole.map(|at| at + 1));
        }
    }
}
