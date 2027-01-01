//! Offers (Engine v2 E8, #2779): "do this with me" as B5's proposal with an audience and an expiry. Bodies touch only
//! inside an activity both joined; an offer is how the other one is asked.
//!
//! - **An offer is one effect, however many it asks.** It writes the activity's node, proposed, with the asker already
//!   in its role, and the event `souls:offer` listing the bodies asked (`replica::activity::OFFER`), resolved when it
//!   is written (T8): one Soul, several, or everyone in a room at that instant ([`present`]); one who comes in later
//!   was not asked. The view tier addresses it to each body asked (R4). The kind's first role takes one place
//!   ([`ActivityKind::offerer`], #6373); one whose first role takes several is only proposed. The offer expires after
//!   the kind's `proposal_lasts`.
//! - **An accept keeps a group's offer open** (the Mars Lab crew of six, 26 Nov): for a kind that takes more than two,
//!   while some body asked has not answered, each accept renews the offer's lapse to the kind's `proposal_lasts` from
//!   that accept, never past [`OPEN_MOST`] times it from the offer, so a crew whose agents each take a while still
//!   forms and an abandoned offer still lapses. The offer says both (fields 7 and 8); each join names the lapse it set
//!   (`souls:activity-joined` field 2), and a crew not started yet holds it as its node's expiry, with the wait of its
//!   first pair renewed to it. All of it is world time, fired on the world's ticks, never the wall clock.
//! - **Accepting is joining**, an ordinary intent of the Soul asked ([`Activities::accept`]). Each acceptor makes a
//!   pair with the asker, with its own expiry: the first one joins the offer's own node, each later one a new node.
//!   Each starts when its bodies are free: at once, or by itself in the tick after the last of them has come free,
//!   whatever held it ([`Activities::begin_agreed`], #8136). Of those that can begin the earliest yes goes first; one
//!   that can't yet keeps no other waiting. What was said last counts: an order given after the yes goes before the
//!   agreement, one older than the yes gives way to it. Whatever waits tells its members why, from the first tick on.
//!   Its node says that it was agreed to (`replica::activity::F_AGREED`), so it waits on over a restart.
//! - **A kind that takes more than two** (`most`, 0.134 T3: a dance offered to several): the first accept makes the
//!   pair as above, and each later one joins that same activity, taking its role's claims at once if it has started.
//!   Each accept takes the role [`ActivityKind::next_role`] gives: a free place, the fewest members, then the kind's
//!   order (#6373). An offer may be made in any role of a kind that is offered; the accepts fill the others.
//! - **A build the world gives its members their work in** ([`Activities::works_on`], #11433) makes no pair: the first
//!   accept joins the offer's own activity, as every later one does, and the world begins it as it begins a proposed
//!   one, once the roles it needs are filled.
//! - **Declining is an intent** ([`Activities::decline`]) and **a lapse is a timer** ([`Activities::lapse`]). Each
//!   reaches the asker as a named outcome, `souls:offer-declined` or `souls:offer-lapsed`. An offer that every body
//!   asked declined, or that nobody accepted in time, ends: its node goes, unless it has begun or somebody besides the
//!   asker is in it (joined without an accept, #11433): then only the invitation ends. A pair that waited past its own
//!   expiry lapses the same way and goes, its lapse naming each who accepted it (a crew's later joiners too), so none is
//!   left in it.
//! - **Two who offer each other something at once** (#12146). The same activity offered back at the same place, to the
//!   one whose offer of it is open and to nobody else, is a yes to that offer ([`Activities::offered_back`]): the engine
//!   runs it as an accept, so there is one activity and not two. It is none where the yes would give the one who offers
//!   back other movements than it asked for, nor for a follow. Of two different ones both stand; a yes to one that goes
//!   on until somebody leaves it ends the yes-sayer's own offer to that one alone ([`Activities::ends_with_yes`]), in the
//!   same part, named by `souls:activity-joined` (field 3), and a yes to that one after it is answered with
//!   [`ALREADY`] while the two are together.
//! - **Standing consent is not here.** A Soul that accepts some offers with no model turn does so by a reflex rule in
//!   its own client (R9, soul's `src/reflex/consent.mjs`), which sends the same accept. With that client stopped
//!   nothing answers, and the offer lapses. The engine holds no setting that fires when an offer arrives (TRUNK T10).
//!
//! - **A give** (0.133 R4, the smallest part of E24 #2793) is an offer that names a thing the asker holds: accepting
//!   it moves that thing from the asker's hand to a free hand of the one who accepts (T1's leave and arrive, one part),
//!   then ends the offer with [`GIVEN`]. A give makes no activity node: its offer is the `souls:offer` event alone
//!   (field 6 the thing), so nothing but the event and the thing's move reaches the world's stream. At the accept the world checks again: the asker still holds it
//!   (`give.not-held`), the two stand on the same floor within [`GIVE_REACH`], or the one who accepts sits in a thing
//!   on the floor the asker stands on within it (`give.too-far`, saying how far they are), and the one who accepts
//!   has a free hand, two for a two-handed thing (`give.no-free-hand`). A refused accept leaves the offer open: free a
//!   hand or come closer, and accept again. A decline or a lapse is any offer's. Once the give is written the two turn
//!   to each other ([`Activities::gives_written`], #11243).
//! - **A step of an activity may make its actor's give** (#10932, `sim::forms::Offered`): the same offer, answered the
//!   same way. It alone asks first whom it may ask ([`Activities::may_be_handed`]): there is one open give between two
//!   at a time, and one who said no, or let it lapse, is not asked again for that giver for [`ASK_AGAIN`]. And it counts
//!   while both are in their roles there ([`Within`]): once one has left, a yes is refused `offer-withdrawn` and the
//!   giver keeps the thing. A Soul's own give is held to none of the three.
//!
//! Not here: lasting groups, a gesture at someone who did not join (E11), swapping and lending (E24's rest), the
//! gateway's verbs for an accept and a decline (I7), charging an offer per body asked (I8), offers still open to
//! answers across a restart.

use std::collections::{BTreeMap, BTreeSet};

use replica::activity::{
    ALREADY, ActivityKind, F_AGREED, F_EXPIRES, MEMBER, Member, Node, OFFER, OFFER_DECLINED,
    OFFER_LAPSED, State,
};
use replica::effects::{Actor, Cause, Change, Refusal};
use replica::encode::{Name, Value};
use replica::ids::{Id, Minter};
use replica::pose::{Frame, Quat, Vec3};
use replica::time::Micros;
use replica::tree::Tree;
use replica::world_model::{Audience, End, plain, show};

use super::{Activities, Ask, Bound, Live, R, Turn, create, minted, name, refuse, shape_of};
use crate::controller::{Controller, Driver, facing_toward};
use crate::slots::hands::{free_hands, hands, transfer};
use crate::timers::{DueList, Timer};

/// The event of a give accepted: `{1: offer, 2: the thing, 3: the giver's body, 4: the taker's body}`.
pub const GIVEN: &str = "souls:given";
/// How far apart, µm, two bodies may stand on one floor for a give: an arm's length each.
pub const GIVE_REACH: i64 = 1_500_000;
/// The least turn a line makes (#12088): the cosine of half of it, in millionths. Half a radian, about 29 degrees, the
/// turn from which the page has a body step round; for less only the head turns.
pub const TURN_LEAST: i128 = 968_912;

/// The give's kind, by its plain name (`replica/fixtures/activities/give.diag`): what a step of an activity offers by.
const GIVE: &str = "souls:give";
/// How long a step of an activity leaves one alone who said no to its giver, or let the give lapse, µs (#10932).
pub const ASK_AGAIN: Micros = 60_000_000;

/// How long an offer stays open at most, as a count of its kind's `proposal_lasts` from the offer: the bound on the
/// renewals its accepts make, so an offer no one finishes answering still lapses.
pub const OPEN_MOST: i64 = 5;

/// Why an agreed activity does not begin yet: what its members are told, and whom it waits for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waits {
    pub why: Refusal,
    pub who: Vec<Id>,
}

/// An agreed activity as the world judges it ([`Ready`]).
#[derive(Clone, Copy, Debug)]
pub struct Agreed<'a> {
    pub kind: &'a ActivityKind,
    pub members: &'a [Member],
    /// Who asked for it, and the intent of the first yes to it: what the asker ordered before that is older than what
    /// was agreed.
    pub asker: Id,
    pub yes: Id,
}

impl Agreed<'_> {
    /// The intent that made it agreed for `m`: its own yes, or, for who asked, the first yes it got.
    pub fn since(&self, m: &Member) -> Id {
        match m.body == self.asker {
            true => self.yes,
            false => m.intent,
        }
    }
}

/// The world's word on whether the members of an agreed activity may begin it now ([`Activities::begin_agreed`]).
pub type Ready<'a> = dyn FnMut(&Tree, &Controller, Agreed<'_>) -> Result<(), Waits> + 'a;

/// What [`Activities::begin_agreed`] found: each activity that began, by whose yes, and each that waits, why.
pub type Looked = (Vec<(Id, Ask)>, Vec<(Id, Waits)>);

/// The due list's name for an offer's expiry.
const OFFER_TIMER: &str = "souls:offer-lapse";
/// The due list's name for an accepted pair's own expiry.
const PAIR_TIMER: &str = "souls:offer-pair-lapse";

fn at(m: Micros) -> Value {
    Value::Uint(u64::try_from(m).unwrap_or(0))
}

fn ids<'a>(xs: impl IntoIterator<Item = &'a Id>) -> Value {
    Value::Array(xs.into_iter().map(|x| x.to_value()).collect())
}

/// An offer still open to answers.
/// Between whom a give of an activity's step counts (#10932): one in the role `by` and one in the role `to` of the thing
/// `at`, by their link types.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Within {
    pub at: Id,
    pub by: Name,
    pub to: Name,
}

impl Within {
    /// The one of the two that is no longer in its role.
    fn left(&self, tree: &Tree, giver: Id, taker: Id) -> Option<Id> {
        let here = tree.links_at(self.at);
        let is = |body: Id, role: &Name| here.iter().any(|l| l.other == body && tree.ty(l) == role);
        let both = [(giver, &self.by), (taker, &self.to)];
        both.into_iter().find(|(b, r)| !is(*b, r)).map(|(b, _)| b)
    }
}

#[derive(Clone)]
pub(super) struct Open {
    kind: Name,
    /// The asker's body and Soul, and the intent that made the offer.
    asker: Id,
    asker_soul: Id,
    intent: Id,
    /// The asker's role and the one an acceptor takes.
    role: Name,
    other: Name,
    place: Id,
    audience: Audience,
    /// The offer's effect: the cause of its lapse.
    sequence: u64,
    asked: BTreeSet<Id>,
    answered: BTreeSet<Id>,
    /// When it was made, and when it lapses unless an accept renews it.
    made: Micros,
    expires: Micros,
    timer: Id,
    /// Whether the offer's own node has its pair.
    taken: bool,
    /// The thing a give hands over: held by the asker when offered.
    given: Option<Id>,
    /// Between whom it counts, for a give of an activity's step ([`Activities::give_within`]).
    within: Option<Within>,
}

/// A pair accepted and not yet started.
pub(super) struct Pair {
    offer: Id,
    asker: Id,
    body: Id,
    soul: Id,
    /// The intent of the first yes.
    yes: Id,
    expires: Micros,
    /// Its lapse. None for one a restart brought back ([`Activities::agreed_before`]): that one ends at its node's
    /// expiry, as any activity no offer waits on.
    timer: Option<Id>,
    sequence: u64,
}

/// Every open offer and waiting pair of a zone.
#[derive(Default)]
pub(super) struct Offers {
    pub(super) open: BTreeMap<Id, Open>,
    /// Pairs accepted and not started, by their activity.
    pub(super) pairs: BTreeMap<Id, Pair>,
    /// What each timer is for: an offer or a pair, by its activity.
    pub(super) timers: BTreeMap<Id, Id>,
    /// Why each waiting pair's last start was refused, by its activity: said when a member asks it to act.
    pub(super) why: BTreeMap<Id, Refusal>,
    /// What the members of each waiting pair were last told it waits for, by its activity: the reason's name, and whom.
    told: BTreeMap<Id, (&'static str, Vec<Id>)>,
    /// The waiting pairs whose start was refused though nothing named here kept them: tried again once a member has come
    /// free.
    refused: BTreeSet<Id>,
    /// #7343: the offers that ended because their kind was withdrawn ([`Activities::end_withdrawn_offers`]): an
    /// answer to one is refused `kind-withdrawn`. With the bodies it asked (#8969): to anyone else it is an offer that
    /// is not there, as one that never was. Each is kept until the offer's lapse time and dropped then (#8991): its
    /// lapse timer is kept for that, so the memory never outgrows the offers still within their time.
    pub(super) withdrawn: BTreeMap<Id, BTreeSet<Id>>,
    /// #12146: the offers that ended with their asker's yes to something else ([`Activities::ends_with_yes`]): the
    /// activity it joined instead, and whom the offer asked. Kept until the offer's lapse time, as the withdrawn are.
    instead: BTreeMap<Id, (Id, BTreeSet<Id>)>,
    /// #8867: each give accepted and not yet written, by the accept's intent: its offer as it was, and its node's
    /// activity, put back if the give is refused where it is written ([`Activities::give_unwritten`]); and who turns
    /// once it is written (#11243).
    giving: BTreeMap<Id, (Id, Open, Option<super::Live>, Turn)>,
    /// #10932: until when each who did not want a give is left alone by the steps of its giver's activities, by giver and
    /// taker ([`ASK_AGAIN`]). Those past their time go whenever one is added, so it holds a minute's answers at most.
    unwanted: BTreeMap<(Id, Id), Micros>,
    /// #10932: the gives offered since the last entries were written, by the intent that made each: one whose entries are
    /// refused there was never told to anybody, and is none ([`Activities::give_unwritten`]).
    fresh: Vec<(Id, Id)>,
}

impl Offers {
    /// `taker` said no to a give of `giver` at `now`, or let it lapse.
    fn not_wanted(&mut self, giver: Id, taker: Id, now: Micros) {
        self.unwanted.retain(|_, until| *until > now);
        let until = now.saturating_add(ASK_AGAIN);
        self.unwanted.insert((giver, taker), until);
    }
}

/// The bodies in `room` at this instant: its children that the controller drives. An offer to a room asks these.
pub fn present(tree: &Tree, c: &Controller, room: Id) -> BTreeSet<Id> {
    let Some(children) = tree.handle(room).and_then(|h| tree.children(h)) else {
        return BTreeSet::new();
    };
    children
        .iter()
        .filter_map(|h| tree.node(*h).map(|n| n.id()))
        .filter(|id| c.claims(*id).is_some())
        .collect()
}

/// Whether two facings are [`TURN_LEAST`] or more apart.
fn apart(a: Quat, b: Quat) -> bool {
    let both = a.parts().into_iter().zip(b.parts());
    let dot: i128 = both.map(|(a, b)| i128::from(a) * i128::from(b)).sum();
    dot.abs() * 1_000_000 <= TURN_LEAST << 60
}

impl Activities {
    /// `ask.soul` offers an activity of `kind` with `body` in `role`, under `place`, to the bodies `asked` (resolved by
    /// the caller as they are now: one, several, or [`present`] in a room). One effect: the node with the asker in its
    /// role, its membership link and `souls:offer`; its lapse is set for the kind's `proposal_lasts`.
    /// `activity-kind-unknown`, `offer-kind-proposed-only` (its first role takes several places), `role-unknown`,
    /// `offer-to-nobody`, `place-missing`, `activity-open-here` (#10278).
    #[allow(clippy::too_many_arguments)]
    pub fn offer(
        &mut self,
        tree: &mut Tree,
        mint: &mut Minter,
        due: &mut DueList,
        ask: Ask,
        body: Id,
        kind: &Name,
        role: &Name,
        place: Id,
        mut asked: BTreeSet<Id>,
        given: Option<Id>,
    ) -> R<Id> {
        if let Some(thing) = given
            && holder(tree, thing) != Some(body)
        {
            return refuse(
                "give.not-held",
                format!("{} holds no {}", show(body), show(thing)),
            );
        }
        let Some(k) = self
            .kinds
            .get(kind)
            .filter(|_| !self.withdrawn.contains(kind))
        else {
            return refuse("activity-kind-unknown", kind.as_str());
        };
        // #10278: an offer opens its activity as it is made; a give opens none.
        if given.is_none() {
            self.no_second(tree, kind, place, ask.at)?;
        }
        if k.offerer().is_none() {
            let first = k.roles.first().map_or_else(
                || "none".to_owned(),
                |r| format!("{}, takes {} places", r.name.as_str(), k.places(r)),
            );
            return refuse(
                "offer-kind-proposed-only",
                format!(
                    "{}: its first role, {first}; propose it instead",
                    kind.as_str()
                ),
            );
        }
        if k.role(role).is_none() {
            return refuse("role-unknown", role.as_str());
        }
        // #11180: neither its own role nor the one it offers has a word this version doesn't know.
        self.readable(kind, role)?;
        let named_only = self.by_name_only(kind);
        // #6373: the first accept takes the role one more member would, with the asker in its own.
        let Some(other) = k
            .next_role(|r| match named_only.contains(r) {
                // #5434: a role apart from the crew is taken by name only, never by an accept.
                true => usize::MAX,
                false => usize::from(r == role),
            })
            .map(|r| r.name.clone())
        else {
            let full = Refusal {
                name: "activity-full",
                detail: kind.as_str().to_owned(),
            };
            return Err(self.no_role(kind, full));
        };
        asked.remove(&body);
        if asked.is_empty() {
            return refuse("offer-to-nobody", show(body));
        }
        // B10: only a body is asked (a node of a kind of the `family` owner, as a Soul's body is).
        if let Some(not) = asked.iter().find(|b| {
            tree.handle(**b)
                .and_then(|h| tree.node(h))
                .and_then(|n| self.rules.kinds.get(n.kind().as_str()))
                .is_none_or(|k| k.owner != "family")
        }) {
            return refuse("offer-asked-not-a-body", show(*not));
        }
        let audience = tree
            .handle(place)
            .and_then(|h| tree.node(h))
            .map(|n| n.audience())
            .ok_or_else(|| Refusal {
                name: "place-missing",
                detail: show(place),
            })?;
        let expires = ask.at.saturating_add(k.proposal_lasts);
        let latest = ask
            .at
            .saturating_add(k.proposal_lasts.saturating_mul(OPEN_MOST));
        let revision = k.revision;
        let (id, link, timer) = (minted(mint)?, minted(mint)?, minted(mint)?);
        let node = Node {
            revision,
            state: State::Proposed,
            expires,
            pairs: Vec::new(),
            members: vec![Member {
                role: role.clone(),
                body,
                soul: ask.soul,
                link,
                intent: ask.intent,
            }],
        };
        // A give makes no activity node: the offer is its event, and the accept moves the thing (see the notes).
        let changes = match given {
            Some(_) => Vec::new(),
            None => vec![
                create(&self.rules, id, kind, place, audience, &node),
                Change::Link {
                    link,
                    ty: name(MEMBER),
                    ends: [body, id],
                    owner: End::Second,
                    audience,
                },
            ],
        };
        let mut fields = BTreeMap::from([
            (1, id.to_value()),
            (2, Value::Text(kind.clone())),
            (3, ids(&asked)),
            (4, at(expires)),
            (5, body.to_value()),
        ]);
        if let Some(thing) = given {
            fields.insert(6, thing.to_value());
        } else if super::crew_most(k, &self.apart) > 2 && asked.len() > 1 {
            // A group's offer to several: how long each accept keeps it open, µs, and the latest it stays open.
            fields.insert(7, at(k.proposal_lasts));
            fields.insert(8, at(latest));
        }
        // #10932: an asker in another role than the kind's own for asking says so: one asked reads what each side does
        // before its yes, and may not have the offer's node by then.
        if k.offerer().is_some_and(|r| r.name != *role) {
            fields.insert(9, Value::Text(role.clone()));
        }
        // B10: the asker's role link on the activity's thing, when it is offered at one.
        let bound: Vec<Bound> = match given {
            Some(_) => Vec::new(),
            None => self
                .role_link(tree, mint, kind, place, &node.members[0])?
                .into_iter()
                .collect(),
        };
        let sequence = self.next;
        let by = (ask.at, Actor::Soul(ask.soul), Cause::Intent(ask.intent));
        self.emit_with(tree, place, audience, by, OFFER, fields, changes, bound)?;
        if given.is_none() {
            let bound = self.binds(tree, kind, place);
            self.live.insert(
                id,
                Live {
                    kind: kind.clone(),
                    audience,
                    node,
                    drivers: BTreeMap::new(),
                    moves: BTreeMap::new(),
                    bound,
                    under: place,
                    under_kind: super::kind_of(tree, place),
                },
            );
        }
        due.set(Timer {
            node: body,
            id: timer,
            due: expires,
            name: name(OFFER_TIMER),
        })?;
        self.offers.timers.insert(timer, id);
        if given.is_some() {
            self.offers.fresh.push((ask.intent, id));
        }
        self.offers.open.insert(
            id,
            Open {
                kind: kind.clone(),
                asker: body,
                asker_soul: ask.soul,
                intent: ask.intent,
                role: role.clone(),
                other,
                place,
                audience,
                sequence,
                asked,
                answered: BTreeSet::new(),
                made: ask.at,
                expires,
                timer,
                taken: false,
                given,
                within: None,
            },
        );
        Ok(id)
    }

    /// Whether `id` is an activity or an offer these rules know, with a node in the world or without: a live activity,
    /// an open offer (one has no node of its own until a pair is made of it), or an offer that ended because its kind
    /// was withdrawn (#7343) or its asker joined another instead (#12146). What is asked of one has an answer of its
    /// own here (`kind-withdrawn`, `offer-expired`), which a Soul needs; an id none of these know is one that never was.
    pub fn knows(&self, id: Id) -> bool {
        self.live.contains_key(&id)
            || self.offers.open.contains_key(&id)
            || self.offers.withdrawn.contains_key(&id)
            || self.offers.instead.contains_key(&id)
    }

    /// #8969: whether `body` has a part in activity or offer `id`: a member of it, the body that made the offer, or
    /// one it asks or (ended with its withdrawn kind, or for another) asked. Such a body may always let go of it.
    pub fn has_part(&self, id: Id, body: Id) -> bool {
        self.live
            .get(&id)
            .is_some_and(|l| l.node.members.iter().any(|m| m.body == body))
            || self
                .offers
                .open
                .get(&id)
                .is_some_and(|o| o.asker == body || o.asked.contains(&body))
            || self
                .offers
                .withdrawn
                .get(&id)
                .is_some_and(|asked| asked.contains(&body))
            || self
                .offers
                .instead
                .get(&id)
                .is_some_and(|(_, asked)| asked.contains(&body))
    }

    /// #8969: the place an open offer was made at: where it is, for one with no node of its own.
    pub fn offered_at(&self, offer: Id) -> Option<Id> {
        self.offers.open.get(&offer).map(|o| o.place)
    }

    /// The kind and the asking body of `offer` while it is open (0.134 T1: the engine checks a touch's reach before
    /// an accept starts it).
    pub fn offered(&self, offer: Id) -> Option<(&ActivityKind, Id)> {
        let o = self.offers.open.get(&offer)?;
        Some((self.kinds.get(&o.kind)?, o.asker))
    }

    /// The asker's role in `offer` and the one an acceptor takes, while it is open: a pair's members in order.
    pub fn offered_roles(&self, offer: Id) -> Option<[&Name; 2]> {
        let o = self.offers.open.get(&offer)?;
        Some([&o.role, &o.other])
    }

    /// #12146: the open offer that `body` says yes to by offering the same back: one of `kind` at `place` that asks it,
    /// made by `to`, whose yes gives `body` the movements of the `role` it asks for itself; the newest of several. None
    /// for a follow, in which each asks to go behind the other, and for a conversation, which their clients join.
    pub fn offered_back(
        &self,
        (kind, role, place): (&Name, &Name, Id),
        body: Id,
        to: Id,
        now: Micros,
    ) -> Option<Id> {
        let k = self.kinds.get(kind);
        let k = k.filter(|k| k.follows.is_none() && !super::talk(kind))?;
        let does = |r: &Name| k.role(r).map(|r| r.moves().collect::<Vec<_>>());
        let same = |o: &Open| {
            let at = o.kind == *kind && o.asker == to && o.place == place;
            at && o.given.is_none() && does(&o.other) == does(role)
        };
        let mut open = self.offers.open.iter().rev();
        open.find(|(id, o)| same(o) && self.answerable(**id, body, now).is_ok())
            .map(|(id, _)| *id)
    }

    /// #12146: the offers of `body` that end with its yes to `offer`, when what it then joins goes on until somebody
    /// leaves it: those that ask the same one alone and that nobody has joined. No give and no conversation, which go on
    /// beside it, and none for a yes to one of these.
    pub fn ends_with_yes(&self, offer: Id, body: Id) -> Vec<Id> {
        let beside = |o: &Open| o.given.is_some() || super::talk(&o.kind);
        let Some(to) = self.offers.open.get(&offer).filter(|o| !beside(o)) else {
            return Vec::new();
        };
        let alone = |o: &Open| o.asker == body && o.asked.iter().eq([&to.asker]);
        (self.offers.open.iter())
            .filter(|(id, o)| alone(o) && !beside(o) && !o.taken && self.only_offered(**id, o))
            .map(|(id, _)| *id)
            .collect()
    }

    /// #12146: what `body` is in already with the asker of `offer`, asked by its yes: the offer's own activity, or the
    /// one the asker joined instead of waiting for it ([`Activities::ends_with_yes`]).
    pub fn together_already(&self, offer: Id, body: Id) -> Option<Id> {
        let (on, asked) = match self.offers.instead.get(&offer) {
            Some((on, asked)) => (*on, asked),
            None => (offer, &self.offers.open.get(&offer)?.asked),
        };
        let all = &self.live.get(&on)?.node.members;
        let is_in = all.iter().any(|m| m.body == body);
        (asked.contains(&body) && is_in && all.len() > 1).then_some(on)
    }

    /// Writes that `ask.soul` is in `activity` already, as to its yes to `offer` ([`ALREADY`]).
    pub fn say_already(&mut self, tree: &mut Tree, ask: Ask, activity: Id, offer: Id) -> R<()> {
        let Some(audience) = self.live.get(&activity).map(|l| l.audience) else {
            return refuse("activity-missing", show(activity));
        };
        let fields = BTreeMap::from([(1, activity.to_value()), (2, offer.to_value())]);
        let by = (ask.at, Actor::Soul(ask.soul), Cause::Intent(ask.intent));
        self.emit(tree, activity, audience, by, ALREADY, fields, Vec::new())
    }

    /// The kind a give is made of and its giver's role (#10932): what a step of an activity offers by.
    pub fn give_kind(&self) -> Option<(Name, Name)> {
        let k = (self.kinds.values()).find(|k| plain(k.name.as_str()) == GIVE)?;
        Some((k.name.clone(), k.roles.first()?.name.clone()))
    }

    /// Those of `to` a step of an activity may offer something of `giver`'s at `now` (#10932): none with whom a give is
    /// open, either way, and none who said no to `giver`, or let its give lapse, in the last [`ASK_AGAIN`].
    pub fn may_be_handed(&self, giver: Id, mut to: BTreeSet<Id>, now: Micros) -> BTreeSet<Id> {
        let waits = |from: Id, of: Id| {
            self.offers.open.values().any(|o| {
                o.given.is_some()
                    && o.asker == from
                    && o.asked.contains(&of)
                    && !o.answered.contains(&of)
            })
        };
        to.retain(|taker| {
            let left_alone = self.offers.unwanted.get(&(giver, *taker));
            *taker != giver
                && left_alone.is_none_or(|until| *until <= now)
                && !waits(giver, *taker)
                && !waits(*taker, giver)
        });
        to
    }

    /// The give just offered by the act `intent` is a step's (#10932): it counts only `within`.
    pub fn give_within(&mut self, intent: Id, within: Within) {
        for (by, offer) in &self.offers.fresh {
            if *by == intent
                && let Some(o) = self.offers.open.get_mut(offer)
            {
                o.within.get_or_insert_with(|| within.clone());
            }
        }
    }

    /// The thing that `body` is handed when it says yes to `offer` at `now`, if it may.
    pub fn gives_to(&self, offer: Id, body: Id, now: Micros) -> Option<Id> {
        self.answerable(offer, body, now).ok()?.given
    }

    fn answerable(&self, offer: Id, body: Id, now: Micros) -> R<Open> {
        // #8969: only a body it asked is told an offer ended with its kind; to anyone else it is not there.
        if self
            .offers
            .withdrawn
            .get(&offer)
            .is_some_and(|asked| asked.contains(&body))
        {
            return refuse(
                "kind-withdrawn",
                format!(
                    "{} ended: its kind was withdrawn (a creator undid its definition)",
                    show(offer)
                ),
            );
        }
        let instead = self.offers.instead.get(&offer);
        if instead.is_some_and(|(_, asked)| asked.contains(&body)) {
            return refuse(
                "offer-withdrawn",
                format!(
                    "{}: its asker said yes to something else instead",
                    show(offer)
                ),
            );
        }
        let Some(o) = self.offers.open.get(&offer) else {
            return refuse("offer-missing", show(offer));
        };
        // #8969: who was asked comes before why it ended.
        if !o.asked.contains(&body) {
            return refuse("not-asked", show(body));
        }
        // Withdrawn at a commit earlier in this tick, its offers not yet ended ([`Activities::end_withdrawn_offers`]).
        if self.withdrawn.contains(&o.kind) {
            return refuse(
                "kind-withdrawn",
                format!(
                    "{} ended: its kind was withdrawn (a creator undid its definition)",
                    show(offer)
                ),
            );
        }
        if o.answered.contains(&body) {
            return refuse("offer-answered", show(body));
        }
        if now >= o.expires {
            return refuse("offer-expired", show(offer));
        }
        if o.given.is_none() && !o.taken && !self.live.contains_key(&offer) {
            return refuse("offer-withdrawn", show(offer));
        }
        Ok(o.clone())
    }

    /// `ask.soul`, asked with `body`, accepts `offer` in time: its pair with the asker, the offer's own node for the
    /// first to accept and a new one for each after, expiring after the kind's `proposal_lasts`. The pair
    /// starts when both bodies are free, perhaps now. Returns the pair's
    /// activity. `offer-missing`, `not-asked`, `offer-answered`, `offer-expired`, `offer-withdrawn`.
    #[allow(clippy::too_many_arguments)]
    pub fn accept(
        &mut self,
        tree: &mut Tree,
        mint: &mut Minter,
        c: &mut Controller,
        due: &mut DueList,
        ask: Ask,
        body: Id,
        offer: Id,
    ) -> R<Id> {
        self.accept_instead(tree, mint, c, due, ask, body, offer, &[])
    }

    /// [`Activities::accept`], with which the offers `over` of `body` end ([`Activities::ends_with_yes`]): in the same
    /// part, and named by its event.
    #[allow(clippy::too_many_arguments)]
    pub fn accept_instead(
        &mut self,
        tree: &mut Tree,
        mint: &mut Minter,
        c: &mut Controller,
        due: &mut DueList,
        ask: Ask,
        body: Id,
        offer: Id,
        over: &[Id],
    ) -> R<Id> {
        let o = self.answerable(offer, body, ask.at)?;
        if let Some(thing) = o.given {
            return self.give(tree, mint, c, due, ask, body, offer, &o, thing);
        }
        let k = &self.kinds[&o.kind];
        // #11180: an offer made under a newer version, of a role this one can't read.
        if !o.taken {
            self.readable(&o.kind, &o.other)?;
        }
        // #11433: one whose members the world gives their work: one activity whoever comes, and no pair.
        let worked = self.works_on(&o.kind, super::kind_of(tree, o.place).as_ref());
        let own = self.first_role(offer, &o);
        if own.is_none() && (worked || super::crew_most(k, &self.apart) > 2) {
            return self.join_offer(tree, mint, c, due, ask, body, offer, &o, over);
        }
        let expires = ask.at.saturating_add(k.proposal_lasts);
        let revision = k.revision;
        let first = own.is_some();
        let link = minted(mint)?;
        let me = Member {
            role: own.unwrap_or_else(|| o.other.clone()),
            body,
            soul: ask.soul,
            link,
            intent: ask.intent,
        };
        let joins = |pair: Id| Change::Link {
            link,
            ty: name(MEMBER),
            ends: [body, pair],
            owner: End::Second,
            audience: o.audience,
        };
        let (pair, node, changes) = if first {
            let mut node = self.live[&offer].node.clone();
            node.members.push(me);
            node.expires = expires;
            let mut changes = vec![joins(offer)];
            changes.extend(self.members_set(&o.kind, offer, &mut node));
            changes.push(Change::Set {
                node: offer,
                field: F_EXPIRES,
                to: at(expires),
                by: None,
            });
            if !worked {
                changes.push(Change::Set {
                    node: offer,
                    field: F_AGREED,
                    to: Value::Uint(1),
                    by: None,
                });
            }
            (offer, node, changes)
        } else {
            let (pair, asker_link) = (minted(mint)?, minted(mint)?);
            let mut node = Node {
                revision,
                state: State::Proposed,
                expires,
                pairs: Vec::new(),
                members: vec![
                    Member {
                        role: o.role.clone(),
                        body: o.asker,
                        soul: o.asker_soul,
                        link: asker_link,
                        intent: o.intent,
                    },
                    me,
                ],
            };
            self.pair(&o.kind, &mut node);
            let mut made = create(&self.rules, pair, &o.kind, o.place, o.audience, &node);
            if let Change::Create { fields, .. } = &mut made {
                fields.insert(F_AGREED, Value::Uint(1));
            }
            let changes = vec![
                made,
                Change::Link {
                    link: asker_link,
                    ty: name(MEMBER),
                    ends: [o.asker, pair],
                    owner: End::Second,
                    audience: o.audience,
                },
                joins(pair),
            ];
            (pair, node, changes)
        };
        // B10: the role links of the pair's members on the activity's thing (the asker's is there already).
        let mut bound: Vec<Bound> = Vec::new();
        for m in &node.members {
            bound.extend(self.role_link(tree, mint, &o.kind, o.place, m)?);
        }
        let renewed = self.renewed(offer, &o, body, ask.at);
        let mut fields = BTreeMap::from([(1, offer.to_value())]);
        if let Some(to) = renewed {
            fields.insert(2, at(to));
        }
        bound.extend(self.ended_too(tree, over, &mut fields));
        let sequence = self.next;
        let by = (ask.at, Actor::Soul(ask.soul), Cause::Intent(ask.intent));
        self.emit_with(
            tree,
            if first { offer } else { o.place },
            o.audience,
            by,
            "souls:activity-joined",
            fields,
            changes,
            bound,
        )?;
        self.joined_instead(over, pair);
        let bound = self.binds(tree, &o.kind, o.place);
        let under_kind = super::kind_of(tree, o.place);
        self.live
            .entry(pair)
            .and_modify(|l| l.node = node.clone())
            .or_insert_with(|| Live {
                kind: o.kind.clone(),
                audience: o.audience,
                node,
                drivers: BTreeMap::new(),
                moves: BTreeMap::new(),
                bound,
                under: o.place,
                under_kind,
            });
        self.crew_again(pair);
        if let Some(open) = self.offers.open.get_mut(&offer) {
            open.answered.insert(body);
            open.taken = true;
        }
        if let Some(to) = renewed {
            self.renew(due, offer, to)?;
        }
        if worked {
            return Ok(pair);
        }
        let timer = minted(mint)?;
        due.set(Timer {
            node: body,
            id: timer,
            due: expires,
            name: name(PAIR_TIMER),
        })?;
        self.offers.timers.insert(timer, pair);
        self.offers.pairs.insert(
            pair,
            Pair {
                offer,
                asker: o.asker,
                body,
                soul: ask.soul,
                yes: ask.intent,
                expires,
                timer: Some(timer),
                sequence,
            },
        );
        // What waited for either before this yes is looked at with the tick's others, each by its own turn.
        self.freed.extend([body, o.asker]);
        self.begin_at_yes(tree, c, due, pair, None, ask.at);
        Ok(pair)
    }

    /// The role the first accept of `offer` (open as `o`) takes in the offer's own activity: the asker's other, or, when
    /// somebody has joined it without an accept (#11433), the one a member more takes. None when the accept makes no
    /// pair there: one has accepted already, it has begun, or it has no free place.
    fn first_role(&self, offer: Id, o: &Open) -> Option<Name> {
        let node = &self.live.get(&offer)?.node;
        if o.taken || node.state != State::Proposed {
            return None;
        }
        if node.members.iter().all(|m| m.body == o.asker) {
            return Some(o.other.clone());
        }
        let k = &self.kinds[&o.kind];
        let next = super::next_in_crew(k, &self.by_name_only(&o.kind), &node.members);
        next.map(|r| r.name.clone())
    }

    /// Whether `offer`'s activity (open as `o`) goes with the offer when nobody has accepted it: it has not begun and
    /// nobody but the asker is in it. Otherwise it goes on without the offer (#11433).
    fn only_offered(&self, offer: Id, o: &Open) -> bool {
        let live = self.live.get(&offer);
        live.is_some_and(|l| {
            l.node.state == State::Proposed && l.node.members.iter().all(|m| m.body == o.asker)
        })
    }

    /// A later accept of an offer whose kind takes more than two (0.134 T3: a dance, offered to several): `body`
    /// joins the offer's own activity in the role [`ActivityKind::next_role`] gives, its role's claims taken now if it
    /// has started (else at its start, with every member's). Returns the activity. `activity-full`, `already-member`,
    /// `body-in-activity`, T9's refusals by name.
    #[allow(clippy::too_many_arguments)]
    fn join_offer(
        &mut self,
        tree: &mut Tree,
        mint: &mut Minter,
        c: &mut Controller,
        due: &mut DueList,
        ask: Ask,
        body: Id,
        offer: Id,
        o: &Open,
        over: &[Id],
    ) -> R<Id> {
        let k = &self.kinds[&o.kind];
        let Some(l) = self.live.get(&offer) else {
            return refuse("offer-withdrawn", show(offer));
        };
        if l.node.members.len() >= k.most {
            return refuse(
                "activity-full",
                format!("{}: {} members", show(offer), k.most),
            );
        }
        if l.node.members.iter().any(|m| m.body == body) {
            return refuse("already-member", show(body));
        }
        let link = minted(mint)?;
        // #6373: each later accept takes the role one more member would.
        let next = super::next_in_crew(k, &self.by_name_only(&o.kind), &l.node.members);
        let Some(role) = next.map(|r| r.name.clone()) else {
            let full = Refusal {
                name: "activity-full",
                detail: format!("{}: {} members", show(offer), l.node.members.len()),
            };
            return Err(self.no_role(&o.kind, full));
        };
        let me = Member {
            role,
            body,
            soul: ask.soul,
            link,
            intent: ask.intent,
        };
        // B10: its role link on the activity's thing, refused (`role-taken`) before anything is claimed.
        let mut bound: Vec<Bound> = self
            .role_link(tree, mint, &o.kind, o.place, &me)?
            .into_iter()
            .collect();
        let mut node = l.node.clone();
        let driver = self.claim_joiner(c, offer, body, &me.role)?;
        node.members.push(me);
        let mut changes = vec![Change::Link {
            link,
            ty: name(MEMBER),
            ends: [body, offer],
            owner: End::Second,
            audience: o.audience,
        }];
        changes.extend(self.members_set(&o.kind, offer, &mut node));
        let mut fields = BTreeMap::from([(1, offer.to_value())]);
        // The crew is still forming: its node, not started yet, holds the offer's renewed lapse as its expiry.
        let renewed = self.renewed(offer, o, body, ask.at);
        if let Some(to) = renewed {
            if node.state == State::Proposed {
                node.expires = to;
                changes.push(Change::Set {
                    node: offer,
                    field: F_EXPIRES,
                    to: at(to),
                    by: None,
                });
            }
            fields.insert(2, at(to));
        }
        bound.extend(self.ended_too(tree, over, &mut fields));
        let by = (ask.at, Actor::Soul(ask.soul), Cause::Intent(ask.intent));
        if let Err(r) = self.emit_with(
            tree,
            offer,
            o.audience,
            by,
            "souls:activity-joined",
            fields,
            changes,
            bound,
        ) {
            if let Some(d) = driver {
                let _ = c.release(body, d);
            }
            return Err(r);
        }
        self.joined_instead(over, offer);
        if let Some(l) = self.live.get_mut(&offer) {
            l.node = node;
        }
        self.crew_again(offer);
        // 0.135 G3: one who joins a started activity takes its place too; #423: its members face their new middle.
        self.seat_joiner(offer, body, driver);
        if let Some(open) = self.offers.open.get_mut(&offer) {
            open.answered.insert(body);
            open.taken = true;
        }
        if let Some(to) = renewed {
            self.renew(due, offer, to)?;
            // Its first pair, still waiting for a body held elsewhere, waits as long as the crew forms.
            if let Some(p) = self.offers.pairs.get_mut(&offer)
                && to > p.expires
                && let Some(timer) = p.timer
            {
                due.cancel((p.expires, timer));
                due.set(Timer {
                    node: p.body,
                    id: timer,
                    due: to,
                    name: name(PAIR_TIMER),
                })?;
                p.expires = to;
            }
        }
        // #6373: a role a later accept takes may be one the start needs (a game of three, each one): its pair, still
        // waiting, starts now if it can.
        if self
            .live
            .get(&offer)
            .is_some_and(|l| l.node.state == State::Proposed)
        {
            self.freed.insert(body);
            self.begin_at_yes(tree, c, due, offer, Some(body), ask.at);
        }
        Ok(offer)
    }

    /// The ends of the offers `over`, each at its own node, for the entry of the yes they end with, whose `fields` name
    /// them (3).
    fn ended_too(&self, tree: &Tree, over: &[Id], fields: &mut BTreeMap<u64, Value>) -> Vec<Bound> {
        if over.is_empty() {
            return Vec::new();
        }
        fields.insert(3, ids(over));
        let mut out: Vec<Bound> = Vec::new();
        for offer in over {
            if let Some(l) = self.live.get(offer) {
                out.push((*offer, l.audience, self.withdraw(*offer)));
                out.extend(self.role_unlinks(tree, *offer));
            }
        }
        out
    }

    /// The offers `over` have ended with their asker's joining `activity` instead. Their timers stay, to forget them.
    fn joined_instead(&mut self, over: &[Id], activity: Id) {
        for offer in over {
            self.live.remove(offer);
            if let Some(o) = self.offers.open.remove(offer) {
                self.offers.instead.insert(*offer, (activity, o.asked));
            }
        }
    }

    /// The lapse an accept by `body` at `now` renews `offer` (open as `o`) to, when its kind takes more than two, the
    /// accept leaves a place in its activity and some other body asked has still to answer: the kind's
    /// `proposal_lasts` from now, never past [`OPEN_MOST`] of them from the offer, never earlier than it was. None when
    /// `body` is the last to answer or fills the activity (nothing is left to wait for), or the kind is a pair's.
    fn renewed(&self, offer: Id, o: &Open, body: Id, now: Micros) -> Option<Micros> {
        let k = self.kinds.get(&o.kind)?;
        let lasts = k.proposal_lasts;
        // Only a group forms from several accepts; a pair kind's offer to several makes a pair of each.
        // #5434: the crew's places and the crew's members: a place apart from the crew keeps no offer open.
        let most = super::crew_most(k, &self.apart);
        let room = self.members(offer).is_some_and(|ms| ms.len() + 1 < most);
        let waiting = most > 2
            && room
            && o.asked
                .iter()
                .any(|b| *b != body && !o.answered.contains(b));
        let latest = o.made.saturating_add(lasts.saturating_mul(OPEN_MOST));
        waiting.then(|| now.saturating_add(lasts).min(latest).max(o.expires))
    }

    /// Moves `offer`'s lapse to `to` when that is later: its timer cancelled and set again under its own id.
    fn renew(&mut self, due: &mut DueList, offer: Id, to: Micros) -> R<()> {
        let Some(o) = self.offers.open.get_mut(&offer) else {
            return Ok(());
        };
        if to <= o.expires {
            return Ok(());
        }
        due.cancel((o.expires, o.timer));
        due.set(Timer {
            node: o.asker,
            id: o.timer,
            due: to,
            name: name(OFFER_TIMER),
        })?;
        o.expires = to;
        Ok(())
    }

    /// A give's accept (see the module's notes): the thing from the asker's hand to a free hand of `body`, then the
    /// offer's node ended with [`GIVEN`]. Returns the offer. `give.not-held`, `give.too-far`, `give.no-free-hand`.
    #[allow(clippy::too_many_arguments)]
    fn give(
        &mut self,
        tree: &mut Tree,
        mint: &mut Minter,
        c: &Controller,
        due: &mut DueList,
        ask: Ask,
        body: Id,
        offer: Id,
        o: &Open,
        thing: Id,
    ) -> R<Id> {
        if let Some(gone) = (o.within.as_ref()).and_then(|w| w.left(tree, o.asker, body)) {
            return refuse(
                "offer-withdrawn",
                format!(
                    "{} has left, so this offer is over; {} keeps {}",
                    show(gone),
                    show(o.asker),
                    show(thing)
                ),
            );
        }
        if holder(tree, thing) != Some(o.asker) {
            return refuse(
                "give.not-held",
                format!("{} no longer holds {}", show(o.asker), show(thing)),
            );
        }
        // The square of the distance between the two on the ground plane, µm²: on one floor, or the taker seated in a
        // slot of a thing on the floor the giver stands on (its place carried down by the poses between).
        let apart = match (standing(tree, o.asker), standing(tree, body)) {
            (Some((fa, pa)), Some((fb, pb))) if fa == fb => Some((pa, pb)),
            (Some((fa, pa)), Some((thing, _))) if seated(tree, body) && !seated(tree, o.asker) => {
                standing(tree, thing)
                    .filter(|(floor, _)| *floor == fa && !seated(tree, thing))
                    .and_then(|_| {
                        seated_on_floor(tree, body, fa, self.slot_points.as_deref(), ask.at)
                    })
                    .map(|pb| (pa, pb))
            }
            _ => None,
        }
        .map(|(pa, pb)| {
            let (dx, dz) = (i128::from(pa.x - pb.x), i128::from(pa.z - pb.z));
            dx * dx + dz * dz
        });
        let reach = i128::from(GIVE_REACH) * i128::from(GIVE_REACH);
        if apart.is_none_or(|d| d > reach) {
            return refuse(
                "give.too-far",
                match apart {
                    Some(d) => format!(
                        "{} is {} m away; a give reaches {} m",
                        show(body),
                        metres(d),
                        metres(reach)
                    ),
                    None => format!(
                        "{} is not on the floor {} stands on; a give reaches {} m",
                        show(body),
                        show(o.asker),
                        metres(reach)
                    ),
                },
            );
        }
        let all = c
            .claims(body)
            .map(|b| hands(b.family()))
            .unwrap_or_default();
        let free = free_hands(tree, &self.rules, body, &all);
        let audience = tree
            .handle(thing)
            .and_then(|h| tree.node(h))
            .map(|n| n.audience())
            .ok_or_else(|| Refusal {
                name: "give.not-held",
                detail: format!("{} is gone", show(thing)),
            })?;
        let needs = usize::from(self.rules.hands_of(tree, thing).unwrap_or(1).max(1));
        let Some(hand) = free.first().filter(|_| free.len() >= needs) else {
            // #8867: a hand on a crew's load is not free either; leaving the crew frees it.
            let detail = match crate::slots::hands::on_load(tree, body) {
                Some(on) => crate::slots::hands::hands_on_load(body, on).detail,
                None => format!("{} has no free hand", show(body)),
            };
            return refuse("give.no-free-hand", detail);
        };
        let to = Frame {
            node: body,
            slot: Some(hand.slot),
        };
        let moved = transfer(&self.header, thing, audience, to, minted(mint)?);
        let fields = BTreeMap::from([
            (1, offer.to_value()),
            (2, thing.to_value()),
            (3, o.asker.to_value()),
            (4, body.to_value()),
        ]);
        let changes = self.withdraw(offer);
        let by = (ask.at, Actor::Soul(ask.soul), Cause::Intent(ask.intent));
        let node = if self.live.contains_key(&offer) {
            offer
        } else {
            o.place
        };
        // The thing first, as a hand's take is written (its own part: the public stream reads a transfer that way),
        // then the offer's end with the event, as a decline ends it. Every check is made before either is written.
        self.emit_part(tree, by, moved.to_vec())?;
        self.emit(tree, node, o.audience, by, GIVEN, fields, changes)?;
        // #8867: kept until the give is written; refused there, the offer stands as it was.
        let live = self.live.remove(&offer);
        let members = vec![o.asker, body];
        let turn = Turn {
            bodies: (members.iter().copied())
                .filter(|b| !self.at_something(c, *b))
                .collect(),
            members,
            middle: None,
        };
        if let Some(open) = self.offers.open.remove(&offer) {
            let given = (offer, open, live, turn);
            self.offers.giving.insert(ask.intent, given);
        }
        self.offers.timers.remove(&o.timer);
        due.cancel((o.expires, o.timer));
        Ok(offer)
    }

    /// Whether `body` is at something it keeps its facing for as it gives or is given a thing (#11243): a skill has a
    /// hand of it (a form's move, a handshake), or it has its place in a started activity (in a dance's ring, with a
    /// crew's load). What drives its legs is asked where it turns.
    fn at_something(&self, c: &Controller, body: Id) -> bool {
        let hand = c.claims(body).is_some_and(|b| {
            let mut all = hands(b.family()).into_iter();
            all.any(|h| b.holder(&h.resource).is_some())
        });
        hand || self.live.values().any(|l| {
            let kind = &self.kinds[&l.kind];
            l.node.state == State::Started
                && l.node.members.iter().any(|m| m.body == body)
                && (kind.places_anyone() || !super::turners(kind, l).contains(&body))
        })
    }

    /// `speaker` said a line to `to` by name, on its floor and closer than `reach` µm: `to` turns to who speaks (#12088) as
    /// the two of a give do, but only with both hands free and in no started activity, and not for less than
    /// [`TURN_LEAST`]. Of two lines in one tick the first turns it. What drives its legs keeps them.
    pub fn spoken_to(&mut self, tree: &Tree, c: &Controller, (speaker, to): (Id, Id), reach: i64) {
        let (Some((a, p)), Some((b, q)), Some(input)) =
            (c.near().body(speaker), c.near().body(to), c.input(to))
        else {
            return;
        };
        let d = [p[0] - q[0], p[1] - q[1]].map(|d| i128::from(d).pow(2));
        if a != b || speaker == to || d[0] + d[1] >= i128::from(reach).pow(2) {
            return;
        }
        let [at, them] = [q, p].map(|p| Vec3::new(p[0], 0, p[1]));
        if facing_toward(at, them).is_none_or(|f| !apart(input.facing, f))
            || self.gave.iter().any(|t| t.bodies.contains(&to))
        {
            return;
        }
        let all = c.claims(to).map(|b| hands(b.family())).unwrap_or_default();
        let in_one = |l: &Live| {
            l.node.state == State::Started && l.node.members.iter().any(|m| m.body == to)
        };
        if free_hands(tree, &self.rules, to, &all).len() == all.len()
            && !self.live.values().any(in_one)
            && !self.at_something(c, to)
        {
            self.gave.push(Turn {
                bodies: vec![to],
                members: vec![speaker, to],
                middle: None,
            });
        }
    }

    /// The gives accepted since the last call are written (#8867): their offers are over, and the two of each turn to
    /// each other (#11243), but whoever is `acting`: one who waits in the middle of an act (tea that steeps) has neither
    /// hand nor legs at it, and stays turned to its thing.
    pub fn gives_written(&mut self, acting: impl Fn(Id) -> bool) {
        for (.., mut turn) in std::mem::take(&mut self.offers.giving).into_values() {
            turn.bodies.retain(|b| !acting(*b));
            if !turn.bodies.is_empty() {
                self.gave.push(turn);
            }
        }
        self.offers.fresh.clear();
    }

    /// The give accepted by `intent` was refused where it is written (#8867): nothing of it was written, so its offer
    /// stands as it was, open to the bodies asked until it lapses at its own time. A give `intent` offered since the last
    /// entries were written goes with them (#10932): nobody was asked.
    pub fn give_unwritten(&mut self, due: &mut DueList, intent: Id) -> R<()> {
        for (by, offer) in std::mem::take(&mut self.offers.fresh) {
            if by != intent {
                self.offers.fresh.push((by, offer));
            } else if let Some(o) = self.offers.open.remove(&offer) {
                self.offers.timers.remove(&o.timer);
                due.cancel((o.expires, o.timer));
            }
        }
        let Some((offer, open, live, _)) = self.offers.giving.remove(&intent) else {
            return Ok(());
        };
        self.offers.timers.insert(open.timer, offer);
        if let Some(live) = live {
            self.live.insert(offer, live);
        }
        let timer = Timer {
            node: open.asker,
            id: open.timer,
            due: open.expires,
            name: name(OFFER_TIMER),
        };
        self.offers.open.insert(offer, open);
        due.set(timer)
    }

    /// `ask.soul`, asked with `body`, declines `offer`: `souls:offer-declined`, addressed to the asker. When every body
    /// asked has answered and none accepted, the offer ends in the same effect, unless its activity goes on without it
    /// ([`Activities::only_offered`]). Refused as [`Activities::accept`].
    pub fn decline(
        &mut self,
        tree: &mut Tree,
        due: &mut DueList,
        ask: Ask,
        body: Id,
        offer: Id,
    ) -> R<()> {
        let o = self.answerable(offer, body, ask.at)?;
        let all = o.answered.len() + 1 == o.asked.len();
        let ended = all && !o.taken && (o.given.is_some() || self.only_offered(offer, &o));
        let (changes, bound) = match ended {
            true => (self.withdraw(offer), self.role_unlinks(tree, offer)),
            false => (Vec::new(), Vec::new()),
        };
        let fields = BTreeMap::from([
            (1, offer.to_value()),
            (2, o.asker.to_value()),
            (3, ids([&body])),
        ]);
        let node = if self.live.contains_key(&offer) {
            offer
        } else {
            o.place
        };
        let by = (ask.at, Actor::Soul(ask.soul), Cause::Intent(ask.intent));
        self.emit_with(
            tree,
            node,
            o.audience,
            by,
            OFFER_DECLINED,
            fields,
            changes,
            bound,
        )?;
        if ended {
            self.live.remove(&offer);
            self.offers.open.remove(&offer);
            self.offers.timers.remove(&o.timer);
            due.cancel((o.expires, o.timer));
        } else if let Some(open) = self.offers.open.get_mut(&offer) {
            open.answered.insert(body);
        }
        if o.given.is_some() {
            self.offers.not_wanted(o.asker, body, ask.at);
        }
        Ok(())
    }

    /// The changes that end an offer's node while only its asker is in it.
    fn withdraw(&self, offer: Id) -> Vec<Change> {
        let Some(l) = self.live.get(&offer) else {
            return Vec::new();
        };
        let mut out: Vec<Change> = l
            .node
            .members
            .iter()
            .map(|m| Change::Unlink { link: m.link })
            .collect();
        out.push(Change::Remove { node: offer });
        out
    }

    /// Runs a timer the due list handed back: `None` when it is not an offer's or a waiting pair's. An offer's lapse
    /// writes `souls:offer-lapsed` naming the bodies that did not answer, addressed to the asker, and ends the offer's
    /// node if nobody accepted. A pair's lapse, when it has not started, ends its node the same way, and the asker's
    /// next pair may start.
    pub fn lapse(&mut self, tree: &mut Tree, t: &Timer) -> Option<R<()>> {
        let pair = match t.name.as_str() {
            OFFER_TIMER => false,
            PAIR_TIMER => true,
            _ => return None,
        };
        let target = self.offers.timers.remove(&t.id)?;
        Some(if pair {
            self.lapse_pair(tree, target, t.due)
        } else {
            self.lapse_offer(tree, target, t.due)
        })
    }

    /// #7343: whether an open offer of a withdrawn kind is still to be ended ([`Activities::end_withdrawn_offers`]).
    pub fn offers_withdrawing(&self) -> bool {
        self.offers
            .open
            .values()
            .any(|o| self.withdrawn.contains(&o.kind))
    }

    /// #7343: each open offer of a withdrawn kind ends now, not at its lapse: no answer to it is taken again (refused
    /// `kind-withdrawn`), so neither a give nor a later accept's new pair is made of a kind the world no longer knows.
    /// One with its own node still live is told by that node's end ([`Activities::end_withdrawn`]); any other is told
    /// here, at its place, by the world: `souls:activity-ended` why [`super::KIND_WITHDRAWN`]. Its lapse timer is
    /// kept: at the offer's lapse time it drops the offer from the withdrawn ones ([`Activities::lapse`], #8991).
    pub fn end_withdrawn_offers(&mut self, tree: &mut Tree, at: Micros) {
        let ended: Vec<Id> = self
            .offers
            .open
            .iter()
            .filter(|(_, o)| self.withdrawn.contains(&o.kind))
            .map(|(id, _)| *id)
            .collect();
        for offer in ended {
            let Some(o) = self.offers.open.remove(&offer) else {
                continue;
            };
            self.offers.withdrawn.insert(offer, o.asked.clone());
            if self.live.contains_key(&offer) {
                continue;
            }
            let fields = BTreeMap::from([
                (1, offer.to_value()),
                (2, Value::Text(name(super::KIND_WITHDRAWN))),
            ]);
            let by = (at, Actor::World, Cause::World);
            if let Err(r) = self.emit(
                tree,
                o.place,
                o.audience,
                by,
                super::ENDED,
                fields,
                Vec::new(),
            ) {
                eprintln!("a withdrawn offer's end was not told: {r}");
            }
        }
    }

    fn lapse_offer(&mut self, tree: &mut Tree, offer: Id, now: Micros) -> R<()> {
        let Some(o) = self.offers.open.remove(&offer) else {
            // #8991: one ended with its withdrawn kind is forgotten at its lapse time, as one that never was.
            self.offers.withdrawn.remove(&offer);
            self.offers.instead.remove(&offer);
            return Ok(());
        };
        let unanswered: Vec<&Id> = o.asked.difference(&o.answered).collect();
        if o.given.is_some() {
            for body in &unanswered {
                self.offers.not_wanted(o.asker, **body, now);
            }
        }
        let ended = !o.taken && self.only_offered(offer, &o);
        let (changes, bound) = match ended {
            true => (self.withdraw(offer), self.role_unlinks(tree, offer)),
            false => (Vec::new(), Vec::new()),
        };
        if unanswered.is_empty() && changes.is_empty() {
            return Ok(());
        }
        let fields = BTreeMap::from([
            (1, offer.to_value()),
            (2, o.asker.to_value()),
            (3, ids(unanswered)),
        ]);
        let node = if self.live.contains_key(&offer) {
            offer
        } else {
            o.place
        };
        let by = (now, Actor::World, Cause::Effect(o.sequence));
        self.emit_with(
            tree,
            node,
            o.audience,
            by,
            OFFER_LAPSED,
            fields,
            changes,
            bound,
        )?;
        if ended {
            self.live.remove(&offer);
        }
        Ok(())
    }

    fn lapse_pair(&mut self, tree: &mut Tree, pair: Id, now: Micros) -> R<()> {
        let Some(p) = self.offers.pairs.remove(&pair) else {
            return Ok(());
        };
        self.no_longer_waits(pair);
        let waiting = self
            .live
            .get(&pair)
            .is_some_and(|l| l.node.state == State::Proposed);
        if waiting {
            let l = &self.live[&pair];
            let audience = l.audience;
            // Each who accepted and waited is let go and told: the pair's acceptor, and a crew's later joiners.
            let waited: Vec<&Id> = l
                .node
                .members
                .iter()
                .map(|m| &m.body)
                .filter(|b| **b != p.asker)
                .collect();
            let fields = BTreeMap::from([
                (1, p.offer.to_value()),
                (2, p.asker.to_value()),
                (3, ids(waited)),
                (4, pair.to_value()),
            ]);
            let changes = self.withdraw(pair);
            let bound = self.role_unlinks(tree, pair);
            let by = (now, Actor::World, Cause::Effect(p.sequence));
            self.emit_with(
                tree,
                pair,
                audience,
                by,
                OFFER_LAPSED,
                fields,
                changes,
                bound,
            )?;
            self.live.remove(&pair);
        }
        Ok(())
    }

    /// Starts `pair` with the yes just said to it. Left to the tick's look ([`Activities::begin_agreed`]) where another
    /// one agreed to earlier may begin with one of its members, and where `joined`, the last of several to say yes, began
    /// none of this before and somebody is at something: what it ordered since its own yes goes before.
    fn begin_at_yes(
        &mut self,
        tree: &mut Tree,
        c: &mut Controller,
        due: &mut DueList,
        pair: Id,
        joined: Option<Id>,
        now: Micros,
    ) {
        if self.earlier_may_begin(pair) || joined.is_some_and(|body| self.would_cut(c, pair, body))
        {
            return;
        }
        if let Err(w) = self.stops(pair) {
            self.offers.why.insert(pair, w.why);
        } else if let Err(r) = self.begin_pair(tree, c, due, pair, now) {
            self.offers.why.insert(pair, r);
        }
    }

    /// Whether another pair, agreed to before `pair`, has a member of it and neither lacks one nor is held elsewhere.
    fn earlier_may_begin(&self, pair: Id) -> bool {
        let Some((p, l)) = self.offers.pairs.get(&pair).zip(self.live.get(&pair)) else {
            return false;
        };
        let mine = |b: Id| l.node.members.iter().any(|m| m.body == b);
        self.offers.pairs.iter().any(|(other, o)| {
            o.sequence < p.sequence
                && (self.live.get(other))
                    .is_some_and(|l| l.node.members.iter().any(|m| mine(m.body)))
                && self.stops(*other).is_ok()
        })
    }

    /// Whether a start of `pair` would end what a member other than `but` is at: a walk, an act of its own.
    fn would_cut(&self, c: &Controller, pair: Id, but: Id) -> bool {
        let Some(l) = self.live.get(&pair) else {
            return false;
        };
        let kind = &self.kinds[&l.kind];
        l.node.members.iter().filter(|m| m.body != but).any(|m| {
            let Some((role, claims)) = kind.role(&m.role).zip(c.claims(m.body)) else {
                return false;
            };
            let taken = claims.plan(Driver::MAX, &shape_of(kind, role, l.bound));
            taken.is_ok_and(|t| !t.cancelled.is_empty())
        })
    }

    /// `pair` waits no more: it began, or is gone.
    pub(super) fn no_longer_waits(&mut self, pair: Id) -> Option<Pair> {
        self.offers.why.remove(&pair);
        self.offers.told.remove(&pair);
        self.offers.refused.remove(&pair);
        self.offers.pairs.remove(&pair)
    }

    /// What keeps waiting `pair` from beginning, whatever its members are at: a role nobody has, or members another
    /// activity holds. Who still makes its last move in one it has left is not free yet: its hand would be missing.
    fn stops(&self, pair: Id) -> Result<(), Waits> {
        let Some(l) = self.live.get(&pair).filter(|l| !l.node.members.is_empty()) else {
            let why = Refusal {
                name: "activity-missing",
                detail: show(pair),
            };
            return Err(Waits { why, who: vec![] });
        };
        self.filled(l).map_err(|why| Waits { why, who: vec![] })?;
        let held = self.holds_of(&l.kind);
        let elsewhere =
            |b: &Id| held.contains_key(b) || self.leaving.values().any(|lv| lv.body == *b);
        let who: Vec<Id> = (l.node.members.iter().map(|m| m.body))
            .filter(elsewhere)
            .collect();
        let Some(first) = who.first() else {
            return Ok(());
        };
        let detail = match held.get(first) {
            Some(other) => format!("{} is held by {}", show(*first), show(*other)),
            None => format!("{} ends its last move in the one it left", show(*first)),
        };
        let why = Refusal {
            name: "body-in-activity",
            detail,
        };
        Err(Waits { why, who })
    }

    /// The same, and then what `ready` says of its members.
    fn waits_for(
        &self,
        tree: &Tree,
        c: &Controller,
        pair: Id,
        ready: &mut Ready<'_>,
    ) -> Result<(), Waits> {
        self.stops(pair)?;
        let Some((p, l)) = self.offers.pairs.get(&pair).zip(self.live.get(&pair)) else {
            return Ok(());
        };
        let agreed = Agreed {
            kind: &self.kinds[&l.kind],
            members: &l.node.members,
            asker: p.asker,
            yes: p.yes,
        };
        ready(tree, c, agreed)
    }

    /// Starts `pair`, which nothing keeps waiting: asked by who said the first yes, or, once that one has left, by one
    /// still in it.
    fn begin_pair(
        &mut self,
        tree: &mut Tree,
        c: &mut Controller,
        due: &mut DueList,
        pair: Id,
        now: Micros,
    ) -> R<Ask> {
        let Some((p, l)) = self.offers.pairs.get(&pair).zip(self.live.get(&pair)) else {
            return refuse("activity-missing", show(pair));
        };
        let members = &l.node.members;
        let Some(by) = (members.iter().find(|m| m.soul == p.soul)).or_else(|| members.first())
        else {
            return refuse("roles-unfilled", show(pair));
        };
        let ask = Ask {
            soul: by.soul,
            intent: by.intent,
            at: now,
        };
        self.start(tree, c, ask, pair)?;
        if let Some(p) = self.no_longer_waits(pair)
            && let Some(timer) = p.timer
        {
            self.offers.timers.remove(&timer);
            due.cancel((p.expires, timer));
        }
        Ok(ask)
    }

    /// Whether any agreed activity waits for somebody: whom ([`Activities::begin_agreed`] asks what each is at).
    pub fn agreed_members(&self) -> BTreeSet<Id> {
        let waiting = self.offers.pairs.keys().filter_map(|p| self.live.get(p));
        waiting
            .flat_map(|l| l.node.members.iter().map(|m| m.body))
            .collect()
    }

    /// Whether somebody an agreed activity waits for has come free since [`Activities::begin_agreed`] last ran (#8136):
    /// let go by any driver ([`Controller::take_freed`]) or by an activity. Nothing to look at while nobody has.
    pub fn agreed_free(&self, c: &Controller) -> bool {
        let free = |b: &Id| self.freed.contains(b) || c.freed().contains(b);
        self.offers.pairs.keys().any(|pair| {
            (self.live.get(pair)).is_some_and(|l| l.node.members.iter().any(|m| free(&m.body)))
        })
    }

    /// Whether the tick has something to do for an agreed activity though nobody has come free: nothing keeps it waiting
    /// any more, or something else than its members were last told.
    pub fn agreed_changed(&self, tree: &Tree, c: &Controller, ready: &mut Ready<'_>) -> bool {
        self.offers.pairs.keys().any(|pair| {
            if (self.live.get(pair)).is_none_or(|l| l.node.state == State::Started) {
                return true;
            }
            match self.waits_for(tree, c, *pair, ready) {
                Ok(()) => !self.offers.refused.contains(pair),
                Err(w) => !self.was_told(*pair, &w),
            }
        })
    }

    /// Whether the members of `pair` were last told that it waits for `w`: for that reason, and for those.
    fn was_told(&self, pair: Id, w: &Waits) -> bool {
        (self.offers.told.get(&pair))
            .is_some_and(|(name, who)| *name == w.why.name && *who == w.who)
    }

    /// Nobody waits for any of those who have come free: they are forgotten.
    pub fn none_waited(&mut self, c: &mut Controller) {
        self.freed.clear();
        c.take_freed();
    }

    /// Looks at every agreed activity that waits, the earliest yes first, and starts each that nothing keeps waiting
    /// (#8136): one that can't begin yet keeps no other from it. The one place that answers a body's coming free,
    /// however it did: an activity left (with a move running, once that has ended), ended or taken away, an act of its
    /// own over. The world asks once a tick, after the tick's leaves and ends: one taken out of several activities at
    /// once is out of all of them by then, and begins none.
    ///
    /// `ready` is the world's word on the members of one: none is at something it ordered after its yes, and each is
    /// where its yes would be taken. Answers what began, by whose yes, and each that waits for something else than its
    /// members were last told, to be told.
    pub fn begin_agreed(
        &mut self,
        tree: &mut Tree,
        c: &mut Controller,
        due: &mut DueList,
        now: Micros,
        ready: &mut Ready<'_>,
    ) -> Looked {
        let mut freed = std::mem::take(&mut self.freed);
        freed.extend(c.take_freed());
        let (mut begun, mut waits) = (Vec::new(), Vec::new());
        let mut turns: Vec<(u64, Id)> = (self.offers.pairs.iter())
            .map(|(pair, p)| (p.sequence, *pair))
            .collect();
        turns.sort_unstable();
        for (_, pair) in turns {
            let Some(l) = self
                .live
                .get(&pair)
                .filter(|l| l.node.state != State::Started)
            else {
                // Gone, or started another way.
                self.no_longer_waits(pair);
                continue;
            };
            let free = l.node.members.iter().any(|m| freed.contains(&m.body));
            if let Err(w) = self.waits_for(tree, c, pair, ready) {
                self.offers.refused.remove(&pair);
                self.offers.why.insert(pair, w.why.clone());
                if !self.was_told(pair, &w) {
                    let told = (w.why.name, w.who.clone());
                    self.offers.told.insert(pair, told);
                    waits.push((pair, w));
                }
                continue;
            }
            if self.offers.refused.contains(&pair) && !free {
                continue;
            }
            match self.begin_pair(tree, c, due, pair, now) {
                Ok(ask) => begun.push((pair, ask)),
                Err(r) => {
                    self.offers.why.insert(pair, r.clone());
                    self.offers.refused.insert(pair);
                    let w = Waits {
                        why: r,
                        who: vec![],
                    };
                    if !self.was_told(pair, &w) {
                        self.offers.told.insert(pair, (w.why.name, vec![]));
                        waits.push((pair, w));
                    }
                }
            }
        }
        // What a start that was refused had taken and let go again frees nobody.
        c.take_freed();
        (begun, waits)
    }

    /// #8136: the activities of `agreed`, read from a checkpoint and not started, wait again for their members to be
    /// free, in the order of their first yes, and are looked at with the first [`Activities::begin_agreed`]. Their offers
    /// are not restored: nobody more says yes, and each ends at its own expiry ([`Activities::expire`]).
    pub(super) fn agreed_before(&mut self, agreed: Vec<Id>) {
        let mut pairs = Vec::new();
        for pair in agreed {
            let Some(node) = self.live.get(&pair).map(|l| &l.node) else {
                continue;
            };
            let Some(asker) = node.members.first() else {
                continue;
            };
            let yes = node.members.get(1).unwrap_or(asker);
            let p = Pair {
                offer: pair,
                asker: asker.body,
                body: yes.body,
                soul: yes.soul,
                yes: yes.intent,
                expires: node.expires,
                timer: None,
                sequence: 0,
            };
            pairs.push((yes.link, pair, p));
        }
        pairs.sort_by_key(|(link, pair, _)| (*link, *pair));
        // Before every yes said from here on, whose order is its entry's in the log.
        for (turn, (_, pair, mut p)) in (0..).zip(pairs) {
            p.sequence = turn;
            self.freed.insert(p.asker);
            self.offers.pairs.insert(pair, p);
        }
    }

    /// Whether a waiting pair stands for `a` with a lapse of its own: not one a restart brought back.
    pub(super) fn pair_lapses(&self, a: Id) -> bool {
        (self.offers.pairs.get(&a)).is_some_and(|p| p.timer.is_some())
    }
}

/// The body (or node) whose slot `thing` is in: what holds it.
fn holder(tree: &Tree, thing: Id) -> Option<Id> {
    tree.handle(thing)
        .and_then(|h| tree.node(h))
        .filter(|n| n.slot().is_some())
        .and_then(|n| n.parent())
}

/// Whether `body` (a body, or a thing) is in a slot of a thing (seated or lying, or held), not standing on a floor.
fn seated(tree: &Tree, body: Id) -> bool {
    tree.handle(body)
        .and_then(|h| tree.node(h))
        .is_some_and(|n| n.slot().is_some())
}

/// #8844: where `body`, seated in a slot of a thing standing on `floor`, is in `floor`'s frame: its place as
/// [`crate::setdown::body_on`] says (the slot's point from the thing or, where the thing lists none, from the world's
/// entries `points`), carried down by the thing's pose. `None` when that is not known: no point anywhere, or the thing
/// away on its own course. A give reads it only for a seat standing right on the giver's floor.
fn seated_on_floor(
    tree: &Tree,
    body: Id,
    floor: Id,
    points: Option<&crate::setdown::SlotPoints>,
    now: replica::time::Micros,
) -> Option<replica::pose::Vec3> {
    let n = tree.node(tree.handle(body)?)?;
    let frame = replica::pose::Frame {
        node: n.parent()?,
        slot: n.slot(),
    };
    if crate::setdown::carried_away(tree, frame, now) {
        return None;
    }
    let given = |thing: Id, slot: u64| points.and_then(|f| f(tree, thing, slot));
    let at = crate::setdown::body_on(tree, frame, n.place()?.position, &given, now).ok()?;
    let x =
        crate::ground::scene::xform_to(tree, tree.handle(frame.node)?, tree.handle(floor)?).ok()?;
    x.point(at).ok()
}

/// A distance from its square in µm², in metres to one decimal (`1.9`), by whole numbers.
fn metres(square: i128) -> String {
    let dm = (u128::try_from(square).unwrap_or(0).isqrt() + 50_000) / 100_000;
    format!("{}.{}", dm / 10, dm % 10)
}

/// The floor (its parent) a body stands on, and where on it.
fn standing(tree: &Tree, body: Id) -> Option<(Id, replica::pose::Vec3)> {
    let n = tree.handle(body).and_then(|h| tree.node(h))?;
    Some((n.parent()?, n.place()?.position))
}
