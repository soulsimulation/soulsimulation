//! Orders the agent wrote (Engine v2 B7, #2726; `v2/docs/intents.md` rules 5 and 7): a held stance, follow, and
//! standing in a queue. The world keeps doing the one thing an order names, and nothing the agent did not write.
//!
//! - **One intent starts one.** [`Orders::accept`] reads an order intent and starts its skill (`skills::orders`) on
//!   the body under a driver of its own, claiming what the skill's shape claims (B1, T9). Its record is an entry on
//!   the body carrying K13b's [`ORDER`] event (`{1: intent, 2: verb, 3: target node, 4: [0, 0, 0], 5: expiry}`) with
//!   the intent itself as field 6, so the log alone hands it back after a restart ([`Orders::resume`]). It is for
//!   everyone, but where its target may not be named ([`Where::thing_named`]: a closed container, a thing in one, or
//!   one not shown to everyone) it is for the ordering body alone (#9055); the world's log keeps it whole either way.
//!   So is every entry the order writes once its target may not be named, its end among them, whenever that is found
//!   (#9076).
//! - **Ends, each a named effect** (K13b's [`ORDER_ENDED`]): [`EXPIRED`] at its expiry, [`CANCELLED`] by a
//!   `souls:cancel` naming its sequence, [`REPLACED`] by an intent whose field 10 names it, [`TARGET_GONE`] when the
//!   leader or the slot is gone (a queue's thing or a follow's leader in a closed container its Soul does not see into
//!   is gone for it, #9076, #3915), [`OUT_OF_SIGHT`] when a queue is to sit or lie where a sit asked directly is
//!   refused by that name ([`Where::rests_on`]), and [`DISPLACED`] when another claim took what it held (B2's cancel
//!   rules: a body that walks away has left its queue). A queue's head that took its slot ends [`DONE`].
//! - **Every input it produces is logged** as an entry on the body whose cause is the order's intent and whose actor
//!   is the order's Soul: each controller input of its skill when it changes ([`INPUT`]), the stance a hold sets, and
//!   the act a queue's head takes ([`TAKE`]).
//! - **Refused by name:** an order with no expiry ([`NO_EXPIRY`]: 0 or the end of time), one longer than [`LONGEST`],
//!   any verb outside the closed list (`order-unknown`: there is no order that waits for a time or a condition), and
//!   a parameter the order's kind does not have (`order-parameter-unknown`, a condition smuggled as one among them).
//!
//! **The line** (standing in a queue). One line per slot, owned by the world: bodies in arrival order (the order in
//! which their intents were accepted, never by id), each at its own spot, [`PITCH`] apart, going back from the slot's
//! stand point away from the slot. As N9's places, a spot is kept only on walkable ground ([`Ground::stand`]) and
//! never in a doorway or on a stair ([`Ground::passage`]). The world gives each body its spot in the field
//! [`F_LINE`]; when one leaves, the rest move up. When the slot frees, the world says so ([`Orders::freed`]): that
//! change wakes the line, nothing polls the slot. The head then walks onto the stand point and takes the slot by the
//! act its order names, once ([`Take`]); the world commits it (B3) and the next body is the head. A bare queue (no act
//! named) keeps the head spot and takes nothing: what to do there is the agent's.
//!
//! **A line for a role** (#9143). The act at the head may be one the world does not commit itself (any verb but a
//! slot's sit or lie: a role's join, an entry's form). Such an order names the role it waits for, the link whose
//! holders fill it, and how many it takes (parameters 2 and 3; the world checks both against the thing's entry before
//! the order is read). The world says when the role has room ([`Orders::freed`]); the head is then *offered* the act:
//! [`TAKE`] is written once with the act and the time the offer stands until ([`OFFER`], or the order's expiry if
//! sooner), and the head keeps its place. Its Soul's own act takes the role, through the ordinary path, and the world
//! then ends the order [`DONE`] ([`Orders::end_by`]). A head that has not taken it when the offer lapses is ended
//! [`LAPSED`], and the next is the head: one that does not answer costs the line that long and no more. Each body of
//! such a line is told its place ([`PLACE`]) when it joins and whenever it changes. One thing has one such line: an
//! order for another role of a thing others already wait at is refused `order-line-role`.
//!
//! Not here: the gateway's path from an arriving intent (I4 hands an order here), ranked fallbacks (I5), plans (I9),
//! reflexes (R9), a ride's boarding point (E7).

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use replica::effects::{
    Actor, Body as Entry, Cause, Effect, Envelope, Event, Part, Refusal, Rest, read_id,
};
use replica::encode::{Name, Value, encode};
use replica::host::{Answer, Ask, Seen, Skill};
use replica::ids::{Id, Minter, Scope};
use replica::intents::{CANCEL, Intent, Kind, Target as Aim};
use replica::pose::{ControllerInput, Vec3};
use replica::time::Micros;
use replica::tree::Tree;
use replica::world_model::{Audience, show};
use skills::close::{FELL_BACK, FollowArrival};
use skills::orders::{F_LINE, FOLLOW, HOLD, Hold, QUEUE, Queue, follow};

use crate::controller::{Controller, Driver, Part as Set, Stance};
use crate::host::restart::{self, ORDER, ORDER_ENDED};
use crate::host::{Geometry, Run, hand_on, step};
use crate::spots::{Ground, PITCH};
use crate::walk::node_of;

type R<T> = Result<T, Refusal>;

/// The longest an order may run, µs of world time: one hour, the silence after which the world winds a body down
/// (B16). `v2/docs/intents.md` states none; proposed here.
pub const LONGEST: Micros = 3_600_000_000;
/// A follow's band when the intent names none, µm: the gap it keeps (nearest) and the bound past which it catches
/// up (furthest), along the leader's trail (#7183).
pub const BAND: (i64, i64) = (1_200_000, 2_500_000);
/// The least gap a follow may keep, µm: the walking clearance, two bodies' room and the slack a step keeps on top
/// (`skills::route`). A nearer gap is refused (#7183).
pub const GAP_LEAST: i64 = 2 * skills::route::ROOM + skills::route::SLACK;
/// The farthest a follow's place may be from its leader, µm, beside or at an offset on either axis: well past a crew's
/// widest span, and far from where a step's sum could overflow.
pub const PLACE_MOST: i64 = 20_000_000;
/// The farthest a turning follow's goal may be from the frame's origin on either axis, µm (about 137 km): past any
/// world, and where the swing's sums stay in range.
pub const GOAL_MOST: u64 = 1 << 37;
/// A queue's head counts as on the stand point this near, µm.
pub const ARRIVED: i64 = 50_000;
/// The most spots tried along a line.
pub const LINE_MOST: i64 = 512;

/// The refusal of an order with no expiry.
pub const NO_EXPIRY: &str = "order-without-expiry";
/// The ends of an order, each the reason of its [`ORDER_ENDED`] effect.
pub const EXPIRED: &str = "souls:order-expired";
pub const CANCELLED: &str = "souls:order-cancelled";
pub const REPLACED: &str = "souls:order-replaced";
pub const TARGET_GONE: &str = "souls:order-target-gone";
pub const DISPLACED: &str = "souls:order-displaced";
/// A sit or a lie at a thing not everyone may see, refused (#8878): a queue for a place follows the same rule as sitting
/// there directly (#3915), and ends by this name.
pub const OUT_OF_SIGHT: &str = "place-out-of-sight";
/// A queue with no supported way to its spot: the planner refused the route, or the body is on another floor (B7c).
pub const NO_WAY: &str = "souls:no-way";
/// A queue's head took its slot.
pub const DONE: &str = "souls:done";
/// #9143: how long the head of a line for a role is offered the role, µs of world time.
pub const OFFER: Micros = 20_000_000;
/// #9143: the head of a line for a role did not take the role while it was offered: its order's end, by name.
pub const LAPSED: &str = "souls:order-offer-lapsed";
/// #9143: the Soul of a body in a line for a role has been away too long: its order's end, by name.
pub const AWAY: &str = "souls:order-away";
/// #9143: what an order tells the Soul whose order it is, and nobody else: its record, its place in a line, what it
/// is offered and its end. Each names the order, not a body, in field 1, so a view sends it by this list
/// (`worldd::views::subscription`), whatever the level of that Soul's view (#9271). An order's other entries (its
/// inputs, its waits) are for the log.
pub const TO_ITS_SOUL: [&str; 4] = [
    crate::host::restart::ORDER,
    crate::host::restart::ORDER_ENDED,
    PLACE,
    TAKE,
];
/// #9143: a body's place in a line for a role, written when it joins and when it changes: `{1: intent, 2: place}`,
/// 1 the head.
pub const PLACE: &str = "souls:order-place";

/// Whether the world itself commits `act` when a line's head takes its slot: a slot's sit or lie. Any other act is
/// the head's Soul's own to send once it is offered (#9143).
pub fn commits(act: &Name) -> bool {
    matches!(act.as_str().rsplit(':').next(), Some("sit" | "lie"))
}
/// An input an order produced: `{1: intent, 2: velocity [x, y, z] µm/s}` or `{1: intent, 3: stance}`.
pub const INPUT: &str = "souls:order-input";
/// The act a queue's head took: `{1: intent, 2: slot's thing, 3: act}`; 2 only where [`Where::thing_named`] (#9020).
/// For an act the world does not commit (#9143) it is the offer of that act to the head, with `5: until`, the world
/// time the offer stands until.
pub const TAKE: &str = "souls:order-take";
/// A queue's head on the stand point of its freed slot whose sit would be refused for its way (P4e R1: a body still
/// in it, `place-way-taken`, or crossing it, `place-way-crossing`): it waits at the head of its line and is offered the
/// slot again each tick, once the way is clear. `{1: intent, 2: slot's thing, 3: the refusal's name (`souls:` before
/// it, as `souls:place-way-taken`: a world takes text only as a namespaced name), 4: its words}`,
/// written when the reason changes: the order's last reason, for the log ([`TO_ITS_SOUL`]). Where the thing
/// may not be named ([`Where::thing_named`], #9020), 2 is left out and the words begin with who is in the way.
pub const WAITS: &str = "souls:order-waits";
/// A body standing still in the way of a queue's head is told so (#8853): the stalled walk's event, written where
/// [`WAITS`] is.
pub const MAKE_WAY: &str = "souls:make-way";

fn refuse<T>(name: &'static str, detail: impl Into<String>) -> R<T> {
    Err(Refusal {
        name,
        detail: detail.into(),
    })
}

fn named(t: &str) -> Name {
    Name::new(t).unwrap_or_else(|| unreachable!("a fixed name"))
}

fn int(n: i64) -> Value {
    match u64::try_from(n) {
        Ok(u) => Value::Uint(u),
        Err(_) => Value::Nint(n.unsigned_abs() - 1),
    }
}

fn read_int(v: &Value) -> Option<i64> {
    match v {
        Value::Uint(u) => i64::try_from(*u).ok(),
        Value::Nint(n) => i64::try_from(*n).ok().map(|n| -1 - n),
        _ => None,
    }
}

fn xyz(p: Vec3) -> Value {
    Value::Array(vec![int(p.x), int(p.y), int(p.z)])
}

/// What an order keeps doing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    /// Hold `stance` (parameter 1: 1 stand, 2 sit, 3 lie) and the hands named (parameter 2).
    Hold { stance: Stance, hands: Vec<Name> },
    /// Follow `leader` (the target) within `band` µm (parameters 1 and 2), or keep a place `beside` it, that many µm
    /// to its side (parameter 3, 0.135 R1: walking hand in hand), or a place `at` an offset from it on the plan
    /// (parameter 4, `[x, z]` µm: carrying together, `v2/docs/moving-group.md` rule 3), turning as the leader nears
    /// its goal when parameter 5 names it and the offset there (`[goal x, goal z, x, z]` µm: a crew turned with its
    /// front).
    Follow {
        leader: Id,
        band: (i64, i64),
        beside: Option<i64>,
        at: Option<[i64; 2]>,
        turn: Option<([i64; 2], [i64; 2])>,
    },
    /// Stand in line for the slot of `slot` (the target), and take it at the head by `act` (parameter 1), if named.
    /// `role` (#9143, parameters 2 and 3): the link whose holders fill the role waited for, and how many it takes.
    Queue {
        slot: Id,
        act: Option<Name>,
        role: Option<(Name, u64)>,
    },
}

/// An order as accepted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Order {
    pub intent: Id,
    pub actor: Actor,
    pub sequence: u64,
    pub body: Id,
    pub what: What,
    pub expires: Micros,
    /// The intent as received, kept in the order's record.
    pub source: Intent,
}

/// A slot where it is, as a line reads it: its floor, its stand point and its own point (µm, the floor's frame).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotAt {
    pub floor: Id,
    pub stand: Vec3,
    pub point: Vec3,
}

/// The world as orders read it: N9's ground, and the slots that are there.
pub trait Where: Ground {
    /// Where `body` aims next on the town's supported way to `to` (its floor's frame): the existing planner's corner,
    /// prepared for this body's class and this exact goal. None is no supported way (the queue ends `souls:no-way`).
    fn toward(&self, body: Id, to: Vec3) -> Option<Vec3>;
    fn slot(&self, thing: Id) -> Option<SlotAt>;
    /// What `body`'s sit into `thing` would be refused for its way now (P4e R1), if anything: its queue waits while it
    /// would (`sim::slots::Slots::way_refused`). None by default.
    fn way(&self, _c: &Controller, _body: Id, _thing: Id) -> Option<Refusal> {
        None
    }
    /// The body standing still in the way [`Where::way`] refuses for (#8853), if it is a still one. None by default.
    fn way_still(&self, _c: &Controller, _body: Id, _thing: Id) -> Option<Id> {
        None
    }
    /// What the make-way for [`Where::way_still`]'s body may name of `body`'s way into `thing` (#8995), as a waiting
    /// sit's does: whether the thing (field 4), and the place its line runs to (field 6: the floor it is reached from
    /// and the point in that floor's frame, µm), each only where the world's hiding rule lets anyone read it. By
    /// default the thing, and no place.
    fn way_named(&self, _c: &Controller, _body: Id, _thing: Id) -> (bool, Option<(Id, Vec3)>) {
        (true, None)
    }
    /// Whether a queue's own public entries may name the thing its line is for (#9020): [`WAITS`]' field 2 and its
    /// words (field 4), and [`TAKE`]'s field 2, by the rule [`Where::way_named`] names its thing by. Asked of any
    /// order's target too: where it says no, the order's own record ([`ORDER`]) is written for the ordering body alone
    /// (#9055). By default yes.
    fn thing_named(&self, _thing: Id) -> bool {
        true
    }
    /// Whether `thing` is kept from the Soul of `body` (#9076, #3915): for that body, a thing that is not there. A
    /// queue's thing kept from it while the queue is open ends it [`TARGET_GONE`], as a thing taken away does; a queue
    /// whose Soul may see it goes on, its entries its body's own. By default, whenever it may not be named: closed, on a
    /// doubt.
    fn kept_from(&self, thing: Id, _body: Id) -> bool {
        !self.thing_named(thing)
    }
    /// Whether a body may sit or lie on `thing` ([`OUT_OF_SIGHT`]), by the rule a sit asked directly follows. By default
    /// yes.
    fn rests_on(&self, _thing: Id) -> bool {
        true
    }
}

/// Who an order's entry is for: everyone, or its body alone where it is private (#9055, #9076).
fn audience(o: &Order, private: bool) -> Audience {
    if private {
        Audience::Of(o.body)
    } else {
        Audience::Everyone
    }
}

/// A queue's head taking its slot by the act its order names: the world commits it (B3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Take {
    pub intent: Id,
    pub body: Id,
    pub slot: Id,
    pub act: Name,
}

struct Open {
    arrival: FollowArrival,
    order: Order,
    driver: Driver,
    last: Option<ControllerInput>,
    /// The way refusal its queue last waited for (P4e), so [`WAITS`] is written when it changes.
    waits: Option<Refusal>,
    /// The still bodies its queue's wait has told (#8853): each once.
    told: BTreeSet<Id>,
    /// A follow the world has paused while it walks the body after its leader by a planned walk (#7183): no skill
    /// runs and no driver holds the legs; its record stays open until the world takes it up again or ends it.
    paused: bool,
    /// #9076: its target may not be named ([`Where::thing_named`]) since it began or since a tick found it so: every
    /// entry it writes from then on, its end among them, is its body's own, as its record is (#9055). It stays so.
    private: bool,
    /// #9143: the head of a line for a role is offered the role until this world time.
    offered: Option<Micros>,
    /// #9143: the place in its line it was last told ([`PLACE`]); 0, none yet.
    placed: usize,
}

/// What an order names as its target: the leader of a follow, the thing a queue is for, the body itself for a hold.
fn target(o: &Order) -> Id {
    match &o.what {
        What::Hold { .. } => o.body,
        What::Follow { leader, .. } => *leader,
        What::Queue { slot, .. } => *slot,
    }
}

struct Line {
    at: SlotAt,
    /// In arrival order; the first is the head.
    bodies: Vec<Id>,
    /// The slot freed and no one has taken it since.
    free: bool,
}

/// Reads an order from `intent` (minted `id`) at world time `now`, or refuses it by name.
pub fn read(intent: &Intent, id: Id, now: Micros) -> R<Order> {
    let verb = intent.verb.as_str();
    match intent.kind()? {
        Kind::Order => {}
        _ => return refuse("order-unknown", verb.to_owned()),
    }
    if intent.expiry <= 0 || intent.expiry == Micros::MAX {
        return refuse(NO_EXPIRY, "an order ends at a world time");
    }
    if intent.expiry <= now {
        return refuse("order-expired", format!("at {} µs", intent.expiry));
    }
    if intent.expiry - now > LONGEST {
        return refuse(
            "order-expiry-too-long",
            format!("at most {LONGEST} µs from now"),
        );
    }
    let body = match (intent.actor, intent.body) {
        (Actor::Soul(s), b) => b.unwrap_or(s),
        (Actor::Creator(_), Some(b)) => b,
        _ => return refuse("order-without-body", verb.to_owned()),
    };
    let p = &intent.parameters;
    let has = |keys: &[u64]| match p.keys().find(|k| !keys.contains(k)) {
        Some(k) => refuse(
            "order-parameter-unknown",
            format!("{verb} has no parameter {k}; an order holds no time and no condition"),
        ),
        None => Ok(()),
    };
    let bad = |what: &str| refuse("order-parameter-bad", format!("{verb}: {what}"));
    let node = || match &intent.target {
        Some(Aim::Node(n)) => Ok(*n),
        _ => refuse("order-target-not-a-node", verb.to_owned()),
    };
    let what = match verb {
        HOLD => {
            has(&[1, 2])?;
            let stance = match p.get(&1) {
                None | Some(Value::Uint(1)) => Stance::Stand,
                Some(Value::Uint(2)) => Stance::Sit,
                Some(Value::Uint(3)) => Stance::Lie,
                _ => return bad("a stance is 1, 2 or 3"),
            };
            let hands = match p.get(&2) {
                None => Vec::new(),
                Some(Value::Array(a)) => {
                    let mut hands = Vec::new();
                    for h in a {
                        match h {
                            Value::Text(n) => hands.push(n.clone()),
                            _ => return bad("a hand is a resource's name"),
                        }
                    }
                    hands
                }
                _ => return bad("hands are a list"),
            };
            What::Hold { stance, hands }
        }
        FOLLOW => {
            has(&[1, 2, 3, 4, 5])?;
            let near = p.get(&1).map_or(Some(BAND.0), read_int);
            let far = p.get(&2).map_or(Some(BAND.1), read_int);
            let beside = match p.get(&3).map(read_int) {
                None => None,
                Some(Some(w)) if w > 0 && w <= PLACE_MOST => Some(w),
                Some(_) => return bad("a place beside is a width over 0, µm, at most 20 m"),
            };
            let at = match p.get(&4) {
                None => None,
                Some(Value::Array(a)) => match a.iter().map(read_int).collect::<Option<Vec<_>>>() {
                    Some(v)
                        if v.len() == 2
                            && beside.is_none()
                            && v.iter()
                                .all(|c| c.unsigned_abs() <= PLACE_MOST.unsigned_abs()) =>
                    {
                        Some([v[0], v[1]])
                    }
                    _ => {
                        return bad(
                            "a place at is [x, z] µm from the leader, each at most 20 m, and not beside",
                        );
                    }
                },
                Some(_) => return bad("a place at is [x, z] µm from the leader"),
            };
            let turn = match p.get(&5) {
                None => None,
                Some(Value::Array(a)) => match a.iter().map(read_int).collect::<Option<Vec<_>>>() {
                    Some(v)
                        if v.len() == 4
                            && at.is_some()
                            && v[0].unsigned_abs() <= GOAL_MOST
                            && v[1].unsigned_abs() <= GOAL_MOST
                            && v[2].unsigned_abs() <= PLACE_MOST.unsigned_abs()
                            && v[3].unsigned_abs() <= PLACE_MOST.unsigned_abs() =>
                    {
                        Some(([v[0], v[1]], [v[2], v[3]]))
                    }
                    _ => {
                        return bad(
                            "a turn is [goal x, goal z, x, z] µm, the place at the goal at most 20 m from the leader, with a place at",
                        );
                    }
                },
                Some(_) => return bad("a turn is [goal x, goal z, x, z] µm"),
            };
            // A gap is kept along the trail only: beside or at a place, the band is not read (#7183).
            if beside.is_none() && at.is_none() && near.is_some_and(|n| n < GAP_LEAST) {
                return bad("a gap is at least the walking clearance, 315000 µm");
            }
            match (near, far) {
                (Some(n), Some(f)) if 0 <= n && n <= f => What::Follow {
                    leader: node()?,
                    band: (n, f),
                    beside,
                    at,
                    turn,
                },
                _ => return bad("a band is 0 <= nearest <= furthest, µm"),
            }
        }
        QUEUE => {
            has(&[1, 2, 3])?;
            let act = match p.get(&1) {
                None => None,
                Some(Value::Text(n)) => Some(n.clone()),
                _ => return bad("the act at the head is a verb"),
            };
            let role = match (p.get(&2), p.get(&3)) {
                (None, None) => None,
                (Some(Value::Text(link)), Some(Value::Uint(most))) if *most > 0 => {
                    Some((link.clone(), *most))
                }
                _ => return bad("a role is its link's name (2) and how many it takes (3)"),
            };
            if act.as_ref().is_some_and(|a| !commits(a)) && role.is_none() {
                return bad("an act the world does not commit names the role it waits for");
            }
            What::Queue {
                slot: node()?,
                act,
                role,
            }
        }
        _ => return refuse("order-unknown", verb.to_owned()),
    };
    Ok(Order {
        intent: id,
        actor: intent.actor,
        sequence: intent.sequence,
        body,
        what,
        expires: intent.expiry,
        source: intent.clone(),
    })
}

/// The open orders, their skills, the lines, and the order effects written, in order.
pub struct Orders {
    open: BTreeMap<Id, Open>,
    runs: Vec<Run>,
    lines: BTreeMap<Id, Line>,
    /// #9143: by thing, the body that was offered its role and has sent the act that takes it.
    taking: BTreeMap<Id, Taking>,
    /// Each queueing body's spot ([`F_LINE`]), as its skill reads it.
    fields: BTreeMap<Id, BTreeMap<u64, Value>>,
    /// The effects written, in order: each order's record, inputs and end.
    pub log: Vec<Effect>,
    sequence: u64,
    tree: Tree,
    minter: Minter,
    /// Each body's last ended order: its intent and the reason it ended by (#8776). Not kept over a restart.
    ended: BTreeMap<Id, (Id, String)>,
    /// The most a follower closes up at in this world, µm a second ([`crate::gaits::Paces::closing`], #8641).
    closing: i64,
    /// #12134: the followers that made no way this tick and asked for a route ([`FELL_BACK`]).
    held: BTreeSet<Id>,
}

/// #9143: the head of a line for a role has sent the act that takes it: its order is done, and until the role's link
/// is its own, or [`OFFER`] has passed, the role is offered to nobody else.
struct Taking {
    body: Id,
    soul: Option<Id>,
    link: Name,
    most: u64,
    until: Micros,
}

impl Default for Orders {
    fn default() -> Orders {
        Orders::new()
    }
}

/// The world a tick's order skills read: the controller's bodies and the lines' fields.
struct Seeing<'a> {
    c: &'a Controller,
    fields: &'a BTreeMap<Id, BTreeMap<u64, Value>>,
    world: &'a dyn Where,
}

impl Geometry for Seeing<'_> {
    /// A queue's way to its spot is the town's supported route ([`Where::toward`]), never a straight line (B7c).
    fn ask(&self, body: Id, ask: &Ask) -> Option<Answer> {
        match ask {
            Ask::Toward { from, to } if *from == body => {
                self.world.toward(body, *to).map(Answer::Point)
            }
            _ => None,
        }
    }

    fn read(&self, node: Id) -> Option<Seen> {
        let (b, _) = self.c.seen(node)?;
        Some(Seen {
            id: node,
            kind: named("souls:body"),
            parent: Some(node_of(b)),
            position: b.pose.position,
            fields: self.fields.get(&node).cloned().unwrap_or_default(),
        })
    }
}

fn isqrt(n: i128) -> i128 {
    if n <= 0 { 0 } else { n.isqrt() }
}

pub(crate) fn apart(a: Vec3, b: Vec3) -> i64 {
    let (dx, dz) = (i128::from(b.x - a.x), i128::from(b.z - a.z));
    i64::try_from(isqrt(dx * dx + dz * dz)).unwrap_or(i64::MAX)
}

impl Orders {
    pub fn new() -> Orders {
        let mut minter = Minter::new(Scope([0xb7; 16]));
        let root = minter
            .mint()
            .unwrap_or_else(|_| unreachable!("a fresh scope"));
        Orders {
            open: BTreeMap::new(),
            runs: Vec::new(),
            lines: BTreeMap::new(),
            taking: BTreeMap::new(),
            fields: BTreeMap::new(),
            log: Vec::new(),
            sequence: 0,
            tree: Tree::start(root, named("souls:orders")),
            minter,
            ended: BTreeMap::new(),
            closing: crate::gaits::Paces::default().closing(),
            held: BTreeSet::new(),
        }
    }

    /// The follows begun from now on close up as a world of `paces` has it (#8641): set once, at the world's start.
    pub fn set_paces(&mut self, paces: &crate::gaits::Paces) {
        self.closing = paces.closing();
    }

    /// The last order that ended on `body`: its intent, and the reason it ended by.
    pub fn ended(&self, body: Id) -> Option<(Id, &str)> {
        self.ended.get(&body).map(|(i, r)| (*i, r.as_str()))
    }

    /// The open order on `body`, if any.
    pub fn open(&self, body: Id) -> Option<&Order> {
        self.open.get(&body).map(|o| &o.order)
    }

    /// Every open order, by body.
    pub fn opened(&self) -> impl Iterator<Item = &Order> {
        self.open.values().map(|o| &o.order)
    }

    /// Whether `body`'s open order is a follow the world has paused ([`Orders::pause`]).
    pub fn paused(&self, body: Id) -> bool {
        self.open.get(&body).is_some_and(|o| o.paused)
    }

    /// #12134: whether the follower `body` said in this tick's step that it is held: it makes no way toward its leader
    /// (a table, a fence, somebody between them) and has no route of its own.
    pub fn held(&self, body: Id) -> bool {
        self.held.contains(&body)
    }

    /// Pauses `body`'s open follow along a trail or beside its leader (not at a place) while the world walks the body
    /// after its leader by a planned walk, the leader standing on another node (#7183: through a doorway, up a stair,
    /// which a follow never crosses; #9121: hand in hand too) or the follower held ([`Orders::held`], #12134). Its
    /// skill stops and its legs are released for the walk; its record stays open, so expiry, a leader gone and a cancel
    /// still end it. False, and nothing changed, for any other order: a place at an offset is a carry crew's, whose way
    /// through a door is its carry's.
    pub fn pause(&mut self, c: &mut Controller, body: Id) -> bool {
        let Some(o) = self.open.get_mut(&body) else {
            return false;
        };
        if o.paused || !matches!(o.order.what, What::Follow { at: None, .. }) {
            return false;
        }
        o.paused = true;
        o.last = None;
        let driver = o.driver;
        self.runs
            .retain(|r| !(r.body == body && r.driver == driver));
        let _ = c.release(body, driver);
        true
    }

    /// Takes `body`'s paused follow up again from where the body stands, its trail begun afresh under a new driver
    /// (#7183). A claim refused (another skill holds the legs) is returned and leaves it paused.
    pub fn unpause(&mut self, c: &mut Controller, body: Id) -> R<()> {
        let Some(o) = self.open.get(&body).filter(|o| o.paused) else {
            return refuse("order-not-paused", show(body));
        };
        let What::Follow {
            leader,
            band,
            beside,
            at,
            turn,
        } = o.order.what.clone()
        else {
            return refuse("order-not-paused", show(body));
        };
        let skill: Box<dyn Skill> = Box::new(
            follow(leader, band, beside, at, turn, o.order.expires)
                .closing(self.closing)
                .with_arrival(o.arrival),
        );
        let driver = c.claim(body, &skill.shape())?;
        if let Some(o) = self.open.get_mut(&body) {
            o.paused = false;
            o.driver = driver;
        }
        self.runs.push(Run {
            body,
            driver,
            skill,
        });
        Ok(())
    }

    /// Ends `body`'s open order by `reason` (the world's own end of a paused follow whose walk after its leader was
    /// refused or ended short, #7183): its [`ORDER_ENDED`] effect names the reason.
    pub fn end_by(
        &mut self,
        c: &mut Controller,
        w: &dyn Where,
        body: Id,
        reason: &str,
        now: Micros,
    ) {
        self.end(c, w, body, reason, now);
    }

    /// The line for the slot of `slot`, head first.
    pub fn line(&self, slot: Id) -> Vec<Id> {
        self.lines
            .get(&slot)
            .map(|l| l.bodies.clone())
            .unwrap_or_default()
    }

    /// Each queueing body whose order is running on its line's floor, with its spot: the goals the world asks the
    /// existing planner's way to, before the tick's skills step (B7c).
    pub fn approaches<'a>(
        &'a self,
        c: &'a Controller,
        now: Micros,
    ) -> impl Iterator<Item = (&'a crate::mover::Body, Option<Vec3>)> + 'a {
        self.open.iter().filter_map(move |(id, open)| {
            let What::Queue { slot, .. } = &open.order.what else {
                return None;
            };
            let body = c.body(*id)?;
            let line = self.lines.get(slot)?;
            (now < open.order.expires
                && node_of(body) == line.at.floor
                && c.claims(*id)?.running().contains_key(&open.driver))
            .then(|| (body, self.spot(*id)))
        })
    }

    /// The spot `body` was given in its line, if any (µm, its floor's frame).
    pub fn spot(&self, body: Id) -> Option<Vec3> {
        let Value::Array(a) = self.fields.get(&body)?.get(&F_LINE)? else {
            return None;
        };
        match a.iter().filter_map(read_int).collect::<Vec<_>>()[..] {
            [x, y, z] => Some(Vec3::new(x, y, z)),
            _ => None,
        }
    }

    fn write(&mut self, o: &Order, at: Micros, name: &str, fields: Vec<(u64, Value)>) {
        let ev = Event {
            name: named(name),
            fields: fields.into_iter().collect(),
            changes: Vec::new(),
            rest: Rest::new(),
        };
        self.entry(o, at, ev);
    }

    /// [`Orders::entry_for`], for everyone, or for `o`'s body alone while it is open and private (#9076).
    fn entry(&mut self, o: &Order, at: Micros, ev: Event) {
        let private = self
            .open
            .get(&o.body)
            .is_some_and(|x| x.order.intent == o.intent && x.private);
        self.entry_for(o, at, ev, audience(o, private));
    }

    /// [`Orders::entry`], for `audience`.
    fn entry_for(&mut self, o: &Order, at: Micros, ev: Event, audience: Audience) {
        // #9056: a text a world refuses (rule 10, `text-not-a-name`: a bare refusal name) would make it refuse the tick's
        // whole batch of order effects, dropping every other order's end, take and input with it, and no sim test
        // commits a batch to see that. Every text an order effect logs is a name, and a sim test that writes one that
        // is not fails here.
        debug_assert_eq!(
            std::iter::once(&Value::Text(ev.name.clone()))
                .chain(ev.fields.values())
                .find_map(replica::effects::not_a_name),
            None,
            "a text in {} that a world refuses (#9056)",
            ev.name.as_str()
        );
        self.log.push(Effect {
            envelope: Envelope {
                sequence: self.sequence,
                at,
                cause: Cause::Intent(o.intent),
                actor: o.actor,
                audience,
                node: o.body,
            },
            body: Entry::Changes(Vec::new()),
            events: Some(vec![ev]),
            rest: Rest::new(),
        });
        self.sequence += 1;
    }

    /// Accepts `intent` (minted `id`) at `now`: a cancel ends the actor's order it names (`order-not-open` when none
    /// is open); an order is read ([`read`]), ends the one its field 10 names, and starts. A refusal changes nothing.
    pub fn accept(
        &mut self,
        c: &mut Controller,
        w: &dyn Where,
        intent: &Intent,
        id: Id,
        now: Micros,
    ) -> R<()> {
        self.accept_with_arrival(c, w, intent, id, now, FollowArrival::Ordinary)
    }

    /// Trusted internal completion profile; the public Follow parameter schema is unchanged.
    pub fn accept_precise_follow(
        &mut self,
        c: &mut Controller,
        w: &dyn Where,
        intent: &Intent,
        id: Id,
        now: Micros,
        tick: Micros,
    ) -> R<()> {
        if tick <= 0 || intent.verb.as_str() != FOLLOW {
            return refuse(
                "order-follow-arrival",
                "a Follow with a positive actual controller tick",
            );
        }
        self.accept_with_arrival(c, w, intent, id, now, FollowArrival::Exact { tick })
    }

    pub fn follow_arrival(&self, body: Id) -> FollowArrival {
        self.open
            .get(&body)
            .map_or(FollowArrival::Ordinary, |o| o.arrival)
    }

    #[allow(clippy::too_many_arguments)]
    fn accept_with_arrival(
        &mut self,
        c: &mut Controller,
        w: &dyn Where,
        intent: &Intent,
        id: Id,
        now: Micros,
        arrival: FollowArrival,
    ) -> R<()> {
        let named_open = |s: &Orders, seq: Option<u64>| {
            s.open
                .values()
                .find(|o| o.order.actor == intent.actor && Some(o.order.sequence) == seq)
                .map(|o| o.order.body)
        };
        if intent.verb.as_str() == CANCEL {
            let Some(body) = named_open(self, intent.replaces) else {
                return refuse("order-not-open", format!("sequence {:?}", intent.replaces));
            };
            self.end(c, w, body, CANCELLED, now);
            return Ok(());
        }
        let order = read(intent, id, now)?;
        if matches!(arrival, FollowArrival::Exact { .. })
            && !matches!(
                order.what,
                What::Follow {
                    at: Some(_),
                    beside: None,
                    ..
                }
            )
        {
            return refuse(
                "order-follow-arrival",
                "exact completion requires an offset Follow",
            );
        }
        self.check(c, w, &order)?;
        if let Some(body) = named_open(self, intent.replaces) {
            self.end(c, w, body, REPLACED, now);
        }
        self.begin(c, w, order, now, true, arrival)
    }

    /// What must hold for `o` to start: its target is there.
    fn check(&self, c: &Controller, w: &dyn Where, o: &Order) -> R<()> {
        if c.body(o.body).is_none() {
            return refuse("body-unknown", show(o.body));
        }
        match &o.what {
            What::Follow { leader, .. } if c.body(*leader).is_none() => {
                refuse("order-target-gone", show(*leader))
            }
            What::Queue { slot, .. } if w.slot(*slot).is_none() => {
                refuse("order-target-gone", show(*slot))
            }
            // #9143: one thing has one line for one role.
            What::Queue { slot, role, .. }
                if self.lines.get(slot).is_some_and(|l| {
                    l.bodies.first().and_then(|b| self.open.get(b)).is_some_and(
                        |o| !matches!(&o.order.what, What::Queue { role: r, .. } if r == role),
                    )
                }) =>
            {
                refuse(
                    "order-line-role",
                    "others wait at this thing for another role, or for a place to sit on it",
                )
            }
            _ => Ok(()),
        }
    }

    fn begin(
        &mut self,
        c: &mut Controller,
        w: &dyn Where,
        order: Order,
        now: Micros,
        record: bool,
        arrival: FollowArrival,
    ) -> R<()> {
        let (body, until) = (order.body, order.expires);
        let skill: Box<dyn Skill> = match &order.what {
            What::Hold { hands, .. } => Box::new(Hold {
                hands: hands.clone(),
                until,
            }),
            What::Follow {
                leader,
                band,
                beside,
                at,
                turn,
            } => Box::new(
                follow(*leader, *band, *beside, *at, *turn, until)
                    .closing(self.closing)
                    .with_arrival(arrival),
            ),
            What::Queue { .. } => Box::new(Queue { until }),
        };
        let driver = c.claim(body, &skill.shape())?;
        let to = target(&order);
        let private = to != body && !w.thing_named(to);
        if record {
            let mut ev = restart::Order {
                intent: order.intent,
                body,
                skill: order.source.verb.clone(),
                to,
                goal: Vec3::ZERO,
                expires: until,
            }
            .event();
            let mut source = order.source.clone();
            if matches!(source.actor, Actor::Soul(_)) {
                source.body = None;
            }
            ev.fields.insert(6, source.to_value());
            if let FollowArrival::Exact { tick } = arrival {
                ev.fields
                    .insert(7, Value::Array(vec![Value::Uint(1), int(tick)]));
            }
            // #9055: its 3 and its intent (6) name the target, so where that may not be named the record is the
            // ordering body's own, as an act's words are. The world keeps it whole: a restart reads its own log
            // whatever an entry's audience.
            self.entry_for(&order, now, ev, audience(&order, private));
        }
        // The claim cancelled any order this body held before (B2): it ends now, displaced.
        self.sweep(c, w, now);
        if let What::Hold { stance, .. } = &order.what {
            c.set(body, driver, Set::Stance(*stance))?;
            let n = match stance {
                Stance::Stand => 1,
                Stance::Sit => 2,
                Stance::Lie => 3,
            };
            self.write(
                &order,
                now,
                INPUT,
                vec![(1, order.intent.to_value()), (3, Value::Uint(n))],
            );
        }
        if let What::Queue { slot, .. } = &order.what {
            let slot = *slot;
            if let Some(at) = w.slot(slot) {
                self.lines
                    .entry(slot)
                    .or_insert(Line {
                        at,
                        bodies: Vec::new(),
                        free: false,
                    })
                    .bodies
                    .push(body);
                self.place(w, slot);
            }
        }
        self.runs.push(Run {
            body,
            driver,
            skill,
        });
        self.open.insert(
            body,
            Open {
                arrival,
                order,
                driver,
                last: None,
                waits: None,
                told: BTreeSet::new(),
                paused: false,
                private,
                offered: None,
                placed: 0,
            },
        );
        Ok(())
    }

    /// Gives each body in the slot's line its spot: back from the stand point, away from the slot, a pitch apart, on
    /// walkable ground and never in a doorway or on a stair. A head walking in to take the slot keeps the stand point.
    fn place(&mut self, w: &dyn Where, slot: Id) {
        let Some(l) = self.lines.get(&slot) else {
            return;
        };
        let SlotAt {
            floor,
            stand,
            point,
        } = l.at;
        let (dx, dz) = (i128::from(stand.x - point.x), i128::from(stand.z - point.z));
        let len = isqrt(dx * dx + dz * dz);
        let (ux, uz) = if len == 0 { (0, 1) } else { (dx, dz) };
        let len = len.max(1);
        let mut spots = Vec::new();
        let mut k = 1;
        while spots.len() < l.bodies.len() && k <= LINE_MOST {
            let d = i128::from(PITCH) * i128::from(k);
            let off = |u: i128| i64::try_from(u * d / len).unwrap_or(0);
            let p = Vec3::new(stand.x + off(ux), stand.y, stand.z + off(uz));
            if !w.passage(floor, p)
                && let Some((on, _)) = w.stand(floor, p)
            {
                spots.push(on);
            }
            k += 1;
        }
        let walking_in = l.free && self.head_takes(slot);
        for (i, b) in l.bodies.clone().into_iter().enumerate() {
            let to = if i == 0 && walking_in {
                Some(stand)
            } else {
                spots.get(i).copied()
            };
            let f = self.fields.entry(b).or_default();
            match to {
                Some(p) => f.insert(F_LINE, xyz(p)),
                None => f.remove(&F_LINE),
            };
        }
    }

    /// Whether the slot's head has an act the world commits to take it by: it walks onto the stand point for it. A
    /// head offered an act of its own (#9143) keeps its place in the line.
    fn head_takes(&self, slot: Id) -> bool {
        let Some(head) = self.lines.get(&slot).and_then(|l| l.bodies.first()) else {
            return false;
        };
        matches!(
            self.open.get(head).map(|o| &o.order.what),
            Some(What::Queue { act: Some(a), .. }) if commits(a)
        )
    }

    /// #9143: each line for a role: its thing, the role's link, how many it takes, and whether the world last said
    /// it has room ([`Orders::freed`]).
    pub fn role_lines(&self) -> Vec<(Id, Name, u64, bool)> {
        self.lines
            .iter()
            .filter_map(|(thing, l)| {
                let head = self.open.get(l.bodies.first()?)?;
                match &head.order.what {
                    What::Queue {
                        role: Some((link, most)),
                        ..
                    } => Some((*thing, link.clone(), *most, l.free)),
                    _ => None,
                }
            })
            .collect()
    }

    /// #9143: whether `body` is the head of the line at `thing` and is offered its role now.
    pub fn offered(&self, body: Id, thing: Id) -> bool {
        self.lines
            .get(&thing)
            .is_some_and(|l| l.bodies.first() == Some(&body))
            && self.open.get(&body).is_some_and(|o| o.offered.is_some())
    }

    /// #9143: the role waited for at `thing`, its link and how many it takes: its line's, or the one a body is
    /// taking there.
    pub fn role_at(&self, thing: Id) -> Option<(Name, u64)> {
        let line = self
            .lines
            .get(&thing)
            .and_then(|l| self.open.get(l.bodies.first()?))
            .and_then(|o| match &o.order.what {
                What::Queue { role, .. } => role.clone(),
                _ => None,
            });
        line.or_else(|| self.taking.get(&thing).map(|t| (t.link.clone(), t.most)))
    }

    /// #9143: the offered head `body` of the line at `thing` has sent the act that takes its role: its order ends
    /// [`DONE`] and the role is kept for it ([`Orders::taker`]) until its link is seen ([`Orders::settled`]) or
    /// [`OFFER`] has passed. False, and nothing done: it is not that line's offered head.
    pub fn took(
        &mut self,
        c: &mut Controller,
        w: &dyn Where,
        body: Id,
        thing: Id,
        now: Micros,
    ) -> bool {
        if !self.offered(body, thing) {
            return false;
        }
        let Some((link, most)) = self.role_at(thing) else {
            return false;
        };
        let soul = match self.open.get(&body).map(|o| o.order.actor) {
            Some(Actor::Soul(s)) => Some(s),
            _ => None,
        };
        self.end(c, w, body, DONE, now);
        self.taking.insert(
            thing,
            Taking {
                body,
                soul,
                link,
                most,
                until: now.saturating_add(OFFER),
            },
        );
        true
    }

    /// #9143: the body the role at `thing` is kept for, and its Soul.
    pub fn taker(&self, thing: Id) -> Option<(Id, Option<Id>)> {
        self.taking.get(&thing).map(|t| (t.body, t.soul))
    }

    /// #9143: each thing whose role is kept for a body that is taking it, with the role's link.
    pub fn takings(&self) -> Vec<(Id, Name)> {
        self.taking
            .iter()
            .map(|(thing, t)| (*thing, t.link.clone()))
            .collect()
    }

    /// #9143: the body taking the role at `thing` holds it now (or the role is gone): nothing is kept for it.
    pub fn settled(&mut self, thing: Id) {
        self.taking.remove(&thing);
    }

    /// Ends `body`'s open order by `reason`, written as its [`ORDER_ENDED`] effect: its skill stops, its driver is
    /// released, and it leaves its line, the rest moving up.
    fn end(&mut self, c: &mut Controller, w: &dyn Where, body: Id, reason: &str, now: Micros) {
        let Some(o) = self.open.remove(&body) else {
            return;
        };
        self.ended.insert(body, (o.order.intent, reason.to_owned()));
        self.runs
            .retain(|r| !(r.body == body && r.driver == o.driver));
        let _ = c.release(body, o.driver);
        if let What::Queue { slot, .. } = o.order.what {
            if let Some(f) = self.fields.get_mut(&body) {
                f.remove(&F_LINE);
            }
            if let Some(l) = self.lines.get_mut(&slot) {
                l.bodies.retain(|b| *b != body);
                if l.bodies.is_empty() {
                    self.lines.remove(&slot);
                } else {
                    self.place(w, slot);
                }
            }
        }
        let ev = restart::ended(o.order.intent, reason);
        self.entry_for(&o.order, now, ev, audience(&o.order, o.private));
    }

    /// Ends each order whose driver no longer holds its claim: another claim took it (B2).
    fn sweep(&mut self, c: &mut Controller, w: &dyn Where, now: Micros) {
        let gone: Vec<Id> = self
            .open
            .iter()
            .filter(|(b, o)| {
                !o.paused
                    && !c
                        .claims(**b)
                        .is_some_and(|cl| cl.running().contains_key(&o.driver))
            })
            .map(|(b, _)| *b)
            .collect();
        for b in gone {
            self.end(c, w, b, DISPLACED, now);
        }
    }

    /// The slot of `slot` freed: the line wakes, and its head walks onto the stand point to take it.
    pub fn freed(&mut self, w: &dyn Where, slot: Id) {
        if let Some(l) = self.lines.get_mut(&slot) {
            l.free = true;
            self.place(w, slot);
        }
    }

    /// The slot of `slot` was taken by someone outside the line: the head goes back to its spot.
    pub fn taken(&mut self, w: &dyn Where, slot: Id) {
        if let Some(l) = self.lines.get_mut(&slot) {
            l.free = false;
            // #9143: an offer does not outlive the room it was for; the head is offered again when there is room.
            for b in l.bodies.clone() {
                if let Some(o) = self.open.get_mut(&b) {
                    o.offered = None;
                }
            }
            self.place(w, slot);
        }
    }

    /// One tick of the orders at `now`, before the controller steps: the ends that are due (expiry, displacement,
    /// target gone), the heads that take their freed slots, then each order's skill stepped and its inputs handed to
    /// the controller and logged. Returns the takes, for the world to commit.
    pub fn step(&mut self, c: &mut Controller, w: &dyn Where, now: Micros) -> Vec<Take> {
        let (takes, staged) = self.stage(c, w, now);
        self.finish(c, &staged, now);
        takes
    }

    /// #9076: an order whose target may no longer be named writes its body's own entries from here on. Asked at the start
    /// of a world's tick of its orders, and by [`Orders::stage`].
    pub fn keep_own(&mut self, w: &dyn Where) {
        for o in self.open.values_mut() {
            let to = target(&o.order);
            o.private |= to != o.order.body && !w.thing_named(to);
        }
    }

    /// How the queue of `body` ends this tick by the rule of sitting there directly (#3915), if it does: [`TARGET_GONE`]
    /// for a thing kept from its Soul (#9076), as for one taken away, else [`OUT_OF_SIGHT`] where it waits to sit or lie
    /// on what not everyone may see. A follow, along a trail, beside its leader or at an offset, ends by the rule it is
    /// accepted by.
    pub fn unseen(&self, w: &dyn Where, body: Id) -> Option<&'static str> {
        let gone = |to: Id| !w.thing_named(to) && w.kept_from(to, body);
        match &self.open.get(&body)?.order.what {
            What::Queue { slot, .. } if gone(*slot) => Some(TARGET_GONE),
            What::Queue { slot, act, .. } => {
                (act.as_ref().is_some_and(commits) && !w.rests_on(*slot)).then_some(OUT_OF_SIGHT)
            }
            What::Follow { leader, .. } => gone(*leader).then_some(TARGET_GONE),
            What::Hold { .. } => None,
        }
    }

    /// Step the same orders and their due ends, leaving inputs staged for the world's movement guard.
    /// Call `finish` once after checking inputs, before the controller's single physical step.
    pub fn stage(
        &mut self,
        c: &mut Controller,
        w: &dyn Where,
        now: Micros,
    ) -> (Vec<Take>, crate::host::Staged) {
        self.keep_own(w);
        self.sweep(c, w, now);
        // #9143: a role is kept for the one taking it no longer than an offer stands.
        self.taking.retain(|_, t| now < t.until);
        let due: Vec<(Id, &'static str)> = self
            .open
            .iter()
            .filter_map(|(b, o)| {
                let gone = match &o.order.what {
                    What::Hold { .. } => false,
                    What::Follow { leader, .. } => c.body(*leader).is_none(),
                    What::Queue { slot, .. } => w.slot(*slot).is_none(),
                };
                // A body on another floor than its line's has no way to it on this one (B7c): ended by name.
                let elsewhere = match &o.order.what {
                    What::Queue { slot, .. } => c.body(*b).is_some_and(|body| {
                        self.lines
                            .get(slot)
                            .is_some_and(|l| node_of(body) != l.at.floor)
                    }),
                    _ => false,
                };
                let unseen = self.unseen(w, *b);
                if now >= o.order.expires {
                    Some((*b, EXPIRED))
                } else if o.offered.is_some_and(|until| now >= until) {
                    // #9143: the head did not take the role it was offered: the next is the head.
                    Some((*b, LAPSED))
                } else if gone {
                    Some((*b, TARGET_GONE))
                } else if let Some(reason) = unseen {
                    Some((*b, reason))
                } else if elsewhere {
                    Some((*b, NO_WAY))
                } else {
                    None
                }
            })
            .collect();
        for (b, reason) in due {
            self.end(c, w, b, reason, now);
        }
        let mut takes = Vec::new();
        let free: Vec<Id> = self
            .lines
            .iter()
            .filter(|(_, l)| l.free)
            .map(|(s, _)| *s)
            .collect();
        for slot in free {
            let Some((head, floor, stand)) = self
                .lines
                .get(&slot)
                .and_then(|l| Some((*l.bodies.first()?, l.at.floor, l.at.stand)))
            else {
                continue;
            };
            let Some(Open { order, .. }) = self.open.get(&head) else {
                continue;
            };
            let What::Queue { act: Some(act), .. } = &order.what else {
                continue;
            };
            if !commits(act) {
                // #9143: the head is offered the act, once, where it stands; its Soul sends it. Not while the one
                // before it is still taking the role.
                let offered = self.open.get(&head).is_some_and(|o| o.offered.is_some());
                if !offered && !self.taking.contains_key(&slot) {
                    let (order, act) = (order.clone(), act.clone());
                    let until = order.expires.min(now.saturating_add(OFFER));
                    let mut fields = vec![(1, order.intent.to_value())];
                    if w.thing_named(slot) {
                        fields.push((2, slot.to_value()));
                    }
                    fields.push((3, Value::Text(act)));
                    fields.push((5, Value::Uint(u64::try_from(until).unwrap_or(0))));
                    self.write(&order, now, TAKE, fields);
                    if let Some(o) = self.open.get_mut(&head) {
                        o.offered = Some(until);
                    }
                }
                continue;
            }
            let there = c
                .body(head)
                .is_some_and(|b| node_of(b) == floor && apart(b.pose.position, stand) <= ARRIVED);
            if !there {
                continue;
            }
            // A head whose sit would be refused for its way waits at the head of its line, legs still held, and is
            // offered the slot again the next tick (P4e R1, main 29 Nov): never dropped by a refused take.
            // #9020: the entries below are public and logged, so a thing that is a closed container or in one is named
            // in none of them, by the rule the make-way names it by (field 4 there, [`Where::way_named`]).
            let shown = w.thing_named(slot);
            if let Some(r) = w.way(c, head, slot) {
                let order = order.clone();
                let again = self
                    .open
                    .get(&head)
                    .is_some_and(|o| o.waits.as_ref() == Some(&r));
                if !again {
                    // The words begin with the thing (`<thing>: <who> stands in the way; ...`): left off when it is not
                    // named. Words that name it elsewhere are said without it.
                    let thing = show(slot);
                    let words = match r.detail.strip_prefix(&format!("{thing}: ")) {
                        _ if shown => r.detail.as_str(),
                        Some(rest) => rest,
                        None if r.detail.contains(&thing) => {
                            "its way is not clear; it waits at the head of its line until it is"
                        }
                        None => r.detail.as_str(),
                    };
                    let mut fields = vec![(1, order.intent.to_value())];
                    if shown {
                        fields.push((2, slot.to_value()));
                    }
                    // A world takes text only as a namespaced name (`text-not-a-name`): the refusal's own name under
                    // `souls:`, as an order's end names its reason ([`restart::ended`]). Bare, the world refused the
                    // whole batch, this wait and the make-way written with it.
                    let reason = match r.name.contains(':') {
                        true => r.name.to_owned(),
                        false => format!("souls:{}", r.name),
                    };
                    fields.push((3, Value::Text(named(&reason))));
                    fields.push((4, Value::Bytes(words.as_bytes().to_vec())));
                    self.write(&order, now, WAITS, fields);
                    // #8853: a body standing still in the head's way is told so, by the event a stalled walk and a
                    // waiting sit tell one by, on the one who waits: 1 the head, 2 its order, 3 the still body, 4 the
                    // thing, 5 until (its order's expiry: the head waits at most that long), 6 the place its line
                    // runs to (#8995). 4 and 6 only where the world's hiding rule lets anyone read them
                    // ([`Where::way_named`]). The head's wait is its order's, unchanged.
                    if let Some(by) = w.way_still(c, head, slot)
                        && self.open.get_mut(&head).is_some_and(|o| o.told.insert(by))
                    {
                        let (thing, to) = w.way_named(c, head, slot);
                        let mut fields = vec![
                            (1, head.to_value()),
                            (2, order.intent.to_value()),
                            (3, by.to_value()),
                        ];
                        if thing {
                            fields.push((4, slot.to_value()));
                        }
                        fields.push((5, Value::Uint(u64::try_from(order.expires).unwrap_or(0))));
                        if let Some((on, p)) = to {
                            let stand = replica::intents::Stand {
                                on,
                                at: [p.x, p.y, p.z],
                                again: false,
                                carried: false,
                            };
                            fields.push((6, stand.to_value()));
                        }
                        self.write(&order, now, MAKE_WAY, fields);
                    }
                }
                if let Some(o) = self.open.get_mut(&head) {
                    o.waits = Some(r);
                }
                continue;
            }
            let (order, act) = (order.clone(), act.clone());
            let mut fields = vec![(1, order.intent.to_value())];
            if shown {
                fields.push((2, slot.to_value()));
            }
            fields.push((3, Value::Text(act.clone())));
            self.write(&order, now, TAKE, fields);
            if let Some(l) = self.lines.get_mut(&slot) {
                l.free = false;
            }
            self.end(c, w, head, DONE, now);
            takes.push(Take {
                intent: order.intent,
                body: head,
                slot,
                act,
            });
        }
        let staged = {
            let seeing = Seeing {
                c,
                fields: &self.fields,
                world: w,
            };
            step(
                &self.tree,
                &seeing,
                now,
                1,
                &mut self.minter,
                &mut self.runs,
            )
        };
        let fell_back = |e: &&crate::host::Emit| {
            (e.meaning.as_ref()).is_some_and(|m| m.name.as_str() == FELL_BACK)
        };
        self.held = (staged.emits.iter().filter(fell_back))
            .map(|e| e.body)
            .collect();
        for (b, p) in &staged.ended {
            let reason = match p {
                replica::host::Progress::Failed(n) => n.as_str().to_owned(),
                _ => EXPIRED.to_owned(),
            };
            self.end(c, w, *b, &reason, now);
        }
        // #9143: each body of a line for a role is told its place when it joins and when it changes.
        let mut tell = Vec::new();
        for l in self.lines.values() {
            for (i, b) in l.bodies.iter().enumerate() {
                let waits = self.open.get(b).filter(|o| {
                    matches!(&o.order.what, What::Queue { role: Some(_), .. }) && o.placed != i + 1
                });
                if waits.is_some() {
                    tell.push((*b, i + 1));
                }
            }
        }
        for (b, place) in tell {
            let Some(o) = self.open.get_mut(&b) else {
                continue;
            };
            o.placed = place;
            let order = o.order.clone();
            let fields = vec![
                (1, order.intent.to_value()),
                (2, Value::Uint(u64::try_from(place).unwrap_or(0))),
            ];
            self.write(&order, now, PLACE, fields);
        }
        (takes, staged)
    }

    /// Hand the checked staged inputs to the controller and log those exact inputs under their original orders.
    pub fn finish(&mut self, c: &mut Controller, staged: &crate::host::Staged, now: Micros) {
        let _ = hand_on(staged, c);
        for (b, d, input) in &staged.controls {
            let Some(o) = self.open.get_mut(b) else {
                continue;
            };
            if o.driver != *d || o.last == Some(*input) {
                continue;
            }
            o.last = Some(*input);
            let order = o.order.clone();
            self.write(
                &order,
                now,
                INPUT,
                vec![(1, order.intent.to_value()), (2, xyz(input.velocity))],
            );
        }
    }

    /// After a restart: each order of the three kinds that `parts` (the log, in order) hold as accepted and not ended
    /// is handed to its skill again from where its body stands, in log order (so a line keeps its arrival order), or
    /// ended by name: expired by `now`, or its start refused. Returns the intents handed back.
    pub fn resume(
        &mut self,
        c: &mut Controller,
        w: &dyn Where,
        parts: &[Part],
        now: Micros,
    ) -> R<Vec<Id>> {
        let mut sources: BTreeMap<Id, Intent> = BTreeMap::new();
        let mut precise = BTreeSet::new();
        for e in parts.iter().flat_map(|p| &p.effects) {
            for ev in e.events.iter().flatten() {
                if ev.name.as_str() != ORDER {
                    continue;
                }
                let (Some(id), Some(v)) = (ev.fields.get(&1), ev.fields.get(&6)) else {
                    continue;
                };
                let bytes = encode(v).map_err(|e| Refusal {
                    name: "order-bad",
                    detail: e.to_string(),
                })?;
                let id = read_id(id)?;
                if ev.fields.contains_key(&7) {
                    precise.insert(id);
                }
                sources.insert(id, Intent::read(&bytes)?);
            }
        }
        let mut back = Vec::new();
        for o in restart::active(parts)? {
            let Some(intent) = sources.get(&o.intent) else {
                continue;
            };
            let mut order = match read(intent, o.intent, now) {
                Ok(order) => order,
                Err(r) => {
                    let gone = Order {
                        intent: o.intent,
                        actor: intent.actor,
                        sequence: intent.sequence,
                        body: o.body,
                        what: What::Hold {
                            stance: Stance::Stand,
                            hands: Vec::new(),
                        },
                        expires: o.expires,
                        source: intent.clone(),
                    };
                    let reason = if o.expires <= now { EXPIRED } else { r.name };
                    let ev = restart::ended(o.intent, reason);
                    self.entry(&gone, now, ev);
                    continue;
                }
            };
            order.body = o.body; // The trusted logged body, not a client-selected wire field.
            if precise.contains(&o.intent) {
                let ev = restart::ended(o.intent, "souls:follow-arrival-restart");
                self.entry(&order, now, ev);
                continue;
            }
            let started = self.check(c, w, &order).and_then(|()| {
                self.begin(c, w, order.clone(), now, false, FollowArrival::Ordinary)
            });
            match started {
                Ok(()) => back.push(o.intent),
                Err(r) => {
                    let ev = restart::ended(o.intent, r.name);
                    self.entry(&order, now, ev);
                }
            }
        }
        Ok(back)
    }
}

/// The reason an [`ORDER_ENDED`] event names, if `ev` is one.
pub fn end_reason(ev: &Event) -> Option<&str> {
    if ev.name.as_str() != ORDER_ENDED {
        return None;
    }
    match ev.fields.get(&2) {
        Some(Value::Text(n)) => Some(n.as_str()),
        _ => None,
    }
}
