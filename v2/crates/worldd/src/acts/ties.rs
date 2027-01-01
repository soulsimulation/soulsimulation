//! Ties between a body and what it holds, sits in or rides, and what each leaves behind.

use super::*;

/// #9046: the place-classes jobs out on the edit checker, oldest first, each the things it judges again. The checker
/// takes them in order and answers each once (`Event::PlacesNoneTake`), so each answer is the front job's.
#[derive(Debug, Default)]
pub(super) struct PlacesOut(std::collections::VecDeque<BTreeSet<Id>>);

impl PlacesOut {
    pub(super) fn sent(&mut self, touched: &BTreeSet<Id>) {
        self.0.push_back(touched.clone());
    }

    /// The front job is back, or (`all`, the edit checker gone) none will come back.
    pub(super) fn back(&mut self, all: bool) {
        match all {
            true => self.0.clear(),
            false => _ = self.0.pop_front(),
        }
    }

    /// Whether a job out judges `thing` again.
    pub(super) fn judging(&self, thing: Id) -> bool {
        self.0.iter().any(|t| t.contains(&thing))
    }
}

/// A form's links from a body that sat it on a seat of another thing (E14b: a lecture's listener on the hall's
/// bench): the form's node, the seat (its thing and slot), the links' types, and whether the body was seen in it.
#[derive(Clone, Debug)]
pub(super) struct Tie {
    pub(super) node: Id,
    pub(super) on: Id,
    pub(super) slot: u64,
    pub(super) links: Vec<String>,
    /// #7417: the body's Soul (the body itself without joins): a form's link `from` the Soul ends at it, not at the
    /// body, and is the tie's as much as one from the body.
    pub(super) soul: Id,
    pub(super) seated: bool,
    /// #5774: held standing in a standing slot a `reparent` of the actor handed it into (no `sit` or `lie` step).
    pub(super) stand: bool,
    /// #5774: it left the seat by a form of the tie's own thing (a pool player's `rack` walks it to the table's end),
    /// whose standing hold keeps its links.
    pub(super) own: bool,
    /// #6608: the fields the thing's own leave by rising sets (a piano's `stop`: `music` back to silent), each its
    /// number and value: written when the body leaves the seat by another act and no holder of its links is left.
    pub(super) sets: Vec<(u64, replica::encode::Value)>,
    /// #7943: how near the thing its members belong, µm, when every link the form makes is a role whose places are
    /// near the thing in no slot of its own ([`skills::form_runner::role_within`]: a guest about the party table). Such
    /// a member who leaves its seat by another act (it stands to use a thing there) keeps its links while its body
    /// stays that near; farther, they end as E14b ends any other. #8136: so does one whose link itself says how far
    /// (`within_mm`: a dancer a few steps off the floor). None: the seat is the place, as before.
    pub(super) near: Option<i64>,
    /// #8136: it has no place of its own at the thing (a toast's guest), so its reach counts from where it was let in too:
    /// a join is done within reach of a large thing's side, which may be far from its middle.
    pub(super) placeless: bool,
    /// Where a `placeless` member stood when its join was done, or at a restart.
    pub(super) began: Option<(Id, Vec3)>,
}

/// #11276: the vehicle an act steers and the way it is asked; #11936: or, for one that names no place, its form and its
/// place argument.
pub type Steered = (
    Id,
    BTreeMap<u64, replica::encode::Value>,
    Option<(String, String)>,
);

/// #9221: a link a body holds only while it is about the thing: its type says how far it may be (`within_mm`, a
/// question's asker at its stand). The world ends it once the body is farther or its Soul is away.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct AboutLink {
    pub(super) body: Id,
    pub(super) node: Id,
    pub(super) ty: String,
    /// Where the body stood when the world first saw it hold the link, its node and its point there. A walk to a thing
    /// may end a little off it, beside whoever is in the way ([`HELD_BESIDE_MM`]), and be done: that body is not
    /// dropped where it was let in, however near the thing `within_mm` is (#10978).
    pub(super) began: Option<(Id, Vec3)>,
    /// The body had the thing in its hands then: it walked to nothing, so nothing beyond `within_mm` is let pass once
    /// it has set the thing down or handed it on (#11939).
    pub(super) in_hand: bool,
}

/// How far beyond its link's reach a walk to the thing may still end and be done, beside whoever stands in its way, µm.
pub(super) const LET_IN_BESIDE: i64 = crate::bodies::HELD_BESIDE_MM as i64 * 1_000;

/// A body this near where it began to hold the link stands there still, µm (a walker's goal tolerance).
pub(super) const STOOD: i64 = crate::bodies::STOPPED_SHORT_MM as i64 * 1_000;

/// How far from its thing one end of the link `name` of `entry` may be and keep it, µm ([`AboutLink`]); none when its
/// type says no distance.
pub(super) fn link_within(entry: &Json, name: &str) -> Option<i64> {
    let def = entry.get("links")?.get(name)?;
    if name == "owner"
        || !membership::public(def)
        || !matches!(def.get("from")?.str()?, "body" | "soul")
    {
        return None;
    }
    // A kind's own check holds it to 100 km (`replica::kinds::defined`). Any here fits in µm.
    match def.get("within_mm")? {
        Json::Int(n) if (1..=9_007_199_254_740_991).contains(n) => {
            i64::try_from(*n).ok()?.checked_mul(1000)
        }
        _ => None,
    }
}

impl AboutLink {
    // Re-read the declaration for a held link just as on restart. Keep only
    // the watched pair and type in memory, never a previous entry's limits.
    pub(super) fn current(
        &self,
        kinds: &Json,
        tree: &Tree,
    ) -> Option<(i64, Option<membership::Membership>)> {
        let node = tree.node(tree.handle(self.node)?)?;
        if node.audience() != replica::world_model::Audience::Everyone {
            return None;
        }
        let entry = entry_as_written(kinds, tree, &node)?;
        let name = self.ty.split_once(':')?.1;
        let kind = entry.get("kind")?.str()?;
        if replica::audience::link_type(kind, name) != self.ty {
            return None;
        }
        Some((
            link_within(&entry, name)?,
            membership::Membership::read(&entry, name),
        ))
    }

    /// What the thing's own leave sets for this link ([`about_leave_sets`]), read from its entry as it is now.
    pub(super) fn leave_sets(
        &self,
        kinds: &Json,
        tree: &Tree,
    ) -> Vec<(u64, replica::encode::Value)> {
        let entry = tree
            .handle(self.node)
            .and_then(|h| tree.node(h))
            .and_then(|n| entry_as_written(kinds, tree, &n));
        match (entry, self.ty.split_once(':')) {
            (Some(entry), Some((_, name))) => about_leave_sets(&entry, name),
            _ => Vec::new(),
        }
    }
}

/// Puts the sets a form's code hatch answers (`sets`) in place of the form's own sets of those fields.
pub(super) fn answer_by(
    effects: &mut Vec<skills::form_runner::Effect>,
    sets: Vec<skills::form_runner::Effect>,
) {
    let answered = |field: &u64| {
        sets.iter()
            .any(|s| matches!(s, skills::form_runner::Effect::Set { field: f, .. } if f == field))
    };
    effects.retain(
        |e| !matches!(e, skills::form_runner::Effect::Set { field, .. } if answered(field)),
    );
    effects.extend(sets);
}

/// The links form `form` of `entry`, the thing `node`'s, makes from its actor that name a distance ([`AboutLink`]).
pub(super) fn about_links(entry: &Json, form: &str, node: Id, body: Id) -> Vec<AboutLink> {
    let Some(kind) = entry.get("kind").and_then(Json::str) else {
        return Vec::new();
    };
    entry
        .get("forms")
        .and_then(|f| f.get(form))
        .and_then(|f| f.get("effects"))
        .and_then(Json::arr)
        .unwrap_or(&[])
        .iter()
        .filter(|e| {
            e.get("change").and_then(Json::str) == Some("link")
                && e.get("from").and_then(Json::str) == Some("actor")
        })
        .filter_map(|e| {
            let name = e.get("link").and_then(Json::str)?;
            link_within(entry, name)?;
            Some(AboutLink {
                body,
                node,
                ty: replica::audience::link_type(kind, name),
                began: None,
                in_hand: false,
            })
        })
        .collect()
}

/// What [`Acts::untie`] ends this tick (E14b, #6608).
#[derive(Default)]
pub struct Untied {
    /// Each link to take down, `(node, link)`, those [`Untied::written`] takes down among them.
    pub links: Vec<(Id, Id)>,
    /// Each thing whose holder left by another act than its own leave by rising, with what that leave sets.
    pub leaves: Vec<Leave>,
    /// #7943, #8136: whose body held each of [`Untied::links`] that is told why it ended (`souls:activity-ended`), and
    /// why: it went beyond the link's reach of the thing ([`OUT_OF_REACH`]), or its Soul was away ([`AWAY`]). #9221: so
    /// is a link held only about the thing. None for one who gave its place up by an act of its own and is no farther.
    pub why: BTreeMap<Id, (Id, &'static str)>,
    /// #8297: the world's entries for each thing whose own leave does more than take links down ([`more_than_unlinks`]),
    /// left as that leave would leave it ([`sim::forms::leave_links`]): its links passed on to the next holder and what
    /// it removes from the actor's hands removed. Refused, [`Untied::links`] alone still ends every link.
    pub written: Vec<Effect>,
}

/// #7943: why a near role's link ended when its member went beyond the role's reach of the thing.
pub const OUT_OF_REACH: &str = "souls:out-of-reach";

/// #9221: why a link held only about a thing ended when its Soul's client was away too long.
pub const AWAY: &str = "souls:away";

/// #6608: a thing a holder left by another act than its own leave (by rising, or for a link held only about the thing,
/// [`AboutLink`]): `sets` are written at `node` once none of its `links` (their full types) is left there, as its own leave by the last holder leaves it.
pub struct Leave {
    pub node: Id,
    pub links: Vec<String>,
    pub sets: Vec<(u64, replica::encode::Value)>,
}

impl Leave {
    /// The world's entry that writes the sets, once no link of the leave's is left at the thing but those `gone` takes
    /// down; `None` while another holds one. In the thing's own audience, as its own leave writes it (a set in another
    /// is refused).
    pub fn written(self, tree: &Tree, gone: &BTreeSet<Id>, at: Micros) -> Option<Effect> {
        if tree
            .links_at(self.node)
            .iter()
            .any(|e| !gone.contains(&e.link) && self.links.iter().any(|t| t == tree.ty(e).as_str()))
        {
            return None;
        }
        let audience = tree
            .handle(self.node)
            .and_then(|h| tree.node(h))?
            .audience();
        let sets = self
            .sets
            .into_iter()
            .map(|(field, to)| replica::effects::Change::Set {
                node: self.node,
                field,
                to,
                by: None,
            });
        Some(by_world(self.node, audience, sets.collect(), at))
    }
}

/// `changes` as one entry of the world's own at `node`.
pub(super) fn by_world(
    node: Id,
    audience: replica::world_model::Audience,
    changes: Vec<replica::effects::Change>,
    at: Micros,
) -> Effect {
    Effect {
        envelope: replica::effects::Envelope {
            sequence: 0,
            at,
            cause: replica::effects::Cause::World,
            actor: Actor::World,
            audience,
            node,
        },
        body: Body::Changes(
            changes
                .into_iter()
                .map(|change| replica::effects::ChangeRec {
                    change,
                    rest: replica::effects::Rest::new(),
                })
                .collect(),
        ),
        events: None,
        rest: replica::effects::Rest::new(),
    }
}

impl Tie {
    /// What becomes of the tie of `body` this tick: kept (`None`) while the body holds its seat, or a form of the
    /// tie's own thing runs on it, or it never reached the seat and a form still runs on it; else ended, with its
    /// links (`Some(true)`) when the body left a seat it was seen in by any act but a form of the tie's own thing (a
    /// walk, a rise, a form of another thing, an activity's place walk, a carry, a restart's eject), or the world
    /// stood it up because its Soul was away, or the seat was not a standing one. Its links end the tick it leaves.
    /// #7943: `near`, asked only once the body is in neither its seat nor a form of the tie's own thing: whether it
    /// stands within the tie's [`Tie::near`] of its thing in its place, its links still held. A member of a role near
    /// the thing who left its seat is kept then, unless it was stood up because it is away.
    pub(super) fn settle(
        &mut self,
        body: Id,
        b: &Bodies,
        at: Option<Id>,
        stood_away: bool,
        near: impl FnOnce(&Tie) -> bool,
    ) -> Option<bool> {
        // One of the slot's places (#5774: a pétanque circle holds six).
        if b.slots.holders_in(self.on, self.slot).contains(&body) {
            self.seated = true;
            return None;
        }
        match at {
            // The tie's own thing's form: one that ends the links itself (the lecture's `leave`, the dance floor's
            // `leave_the_dance`) is never written twice; a standing hold it walks off keeps them (#5774).
            Some(node) if node == self.node => {
                self.own |= self.seated;
                return None;
            }
            Some(_) if !self.seated => return None,
            _ => {}
        }
        if self.seated && self.near.is_some() && !stood_away && near(self) {
            return None;
        }
        Some(self.seated && (!self.stand || stood_away || !self.own))
    }
}

/// #7943: whether `body` stands within tie `t`'s reach of its thing in its place ([`crate::parts::placed_near`]), a
/// link of the tie still held there. #8136: one whose place is a slot of the thing's own gives it up by taking a seat of
/// another thing, however near: nobody sits on a bench while the world counts it on the dance floor.
pub(super) fn near(tree: &Tree, b: &Bodies, body: Id, t: &Tie) -> bool {
    let now = b.pose(body);
    let own = t.on == t.node && t.slot != NO_SLOT;
    if own
        && b.slots
            .seated()
            .iter()
            .any(|(who, on, _)| *who == body && *on != t.on)
    {
        return false;
    }
    tie_reaches(tree, now, body, t) == Some(true)
        && ends_at(tree, body, t.soul).any(|l| {
            l.other == t.node
                && tree
                    .link(l.link)
                    .is_some_and(|(ty, ..)| t.links.iter().any(|n| n == ty.as_str()))
        })
}

/// Whether `body`, at `now`, is within tie `t`'s reach of its thing, or of where it was let in; `None` for a tie that
/// has no reach but its place.
pub(super) fn tie_reaches(tree: &Tree, now: Option<(Id, Vec3)>, body: Id, t: &Tie) -> Option<bool> {
    let beside = |r: i64| {
        let gap = |x: i64, y: i64| i128::from(x - y).pow(2);
        t.began.zip(now).is_some_and(|((from, was), (on, at))| {
            from == on && gap(was.x, at.x) + gap(was.z, at.z) <= i128::from(r).pow(2)
        })
    };
    t.near
        .map(|r| beside(r) || crate::parts::placed_near(tree, now, body, t.node, r))
}

/// Each thing that owns a link `soul` or its body `body` holds, once, in id order.
pub(super) fn linked_things(tree: &Tree, soul: Id, body: Id) -> Vec<Id> {
    let mut nodes: Vec<Id> = tree
        .links_at(soul)
        .iter()
        .chain(tree.links_at(body).iter())
        .filter(|l| {
            tree.link(l.link)
                .is_some_and(|(_, ends, owner, _)| owning(ends, owner) == l.other)
        })
        .map(|l| l.other)
        .collect();
    nodes.sort();
    nodes.dedup();
    nodes
}

/// The end that owns a link between `ends`.
fn owning(ends: [Id; 2], owner: replica::world_model::End) -> Id {
    match owner {
        replica::world_model::End::First => ends[0],
        replica::world_model::End::Second => ends[1],
    }
}

/// The links of `tree` that `written` takes down, `(node, link)`: the plain unlinks that end them should it be refused.
pub(crate) fn ends_taken(tree: &Tree, written: &[Effect]) -> Vec<(Id, Id)> {
    unlinked(written)
        .into_iter()
        .filter_map(|link| {
            let (_, ends, owner, _) = tree.link(link)?;
            Some((owning(ends, owner), link))
        })
        .collect()
}

/// The links `written` takes down.
pub(crate) fn unlinked(written: &[Effect]) -> BTreeSet<Id> {
    written
        .iter()
        .flat_map(|e| match &e.body {
            Body::Changes(c) => c
                .iter()
                .filter_map(|r| match r.change {
                    replica::effects::Change::Unlink { link } => Some(link),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        })
        .collect()
}

/// #7417: `body`'s Soul by its `souls:body-of` link; a body with none (a world without joins) is its own.
pub(super) fn soul_of_body(tree: &Tree, body: Id) -> Id {
    tree.links_at(body)
        .iter()
        .find(|e| plain(tree.ty(e)) == "souls:body-of")
        .map_or(body, |e| e.other)
}

/// #7417: the links at `body` and, when it has one of its own, at its Soul `soul`: each end a tie's links may have.
pub(super) fn ends_at<'t>(
    tree: &'t Tree,
    body: Id,
    soul: Id,
) -> impl Iterator<Item = &'t replica::tree::Entry> + 't {
    let souls = if soul == body {
        &[][..]
    } else {
        tree.links_at(soul)
    };
    tree.links_at(body).iter().chain(souls.iter())
}

/// The tie form `form` of `entry` makes when it starts with arguments `all`: a slot of another thing the actor is
/// seated in (a `sit` or `lie` step's slot, or a `reparent` of the actor into it), the links it makes from the actor,
/// and those the thing's own leave for them takes down from the actor too. #8136: a form that takes no seat makes one
/// too when its roles say how near the thing they are held (a toast's guest): it is in its place wherever it stands
/// there. `None` when it makes no such link, or takes no seat and says no distance.
pub(super) fn tie_of(
    entry: &Json,
    form: &str,
    all: &skills::form_runner::Args,
    node: Id,
    soul: Id,
) -> Option<Tie> {
    let f = entry.get("forms")?.get(form)?;
    fn arg(v: Option<&Json>) -> Option<&str> {
        v.and_then(|v| v.get("arg")).and_then(Json::str)
    }
    let steps = f.get("steps").and_then(Json::arr).unwrap_or(&[]);
    let effects = f.get("effects").and_then(Json::arr).unwrap_or(&[]);
    let sits = || {
        steps
            .iter()
            .filter(|s| matches!(s.get("step").and_then(Json::str), Some("sit" | "lie")))
    };
    let sat = sits().find_map(|s| arg(s.get("slot")));
    // #6608: a seat of the thing's own, named (a piano's `bench`): its number is its place among the entry's slots.
    let own_seat = sat
        .is_none()
        .then(|| sits().find_map(|s| s.get("slot").and_then(Json::str)))
        .flatten()
        .and_then(|n| {
            let i = entry
                .get("slots")
                .and_then(Json::obj)?
                .iter()
                .position(|(m, _)| m == n)?;
            Some((node, u64::try_from(i).ok()? + 1))
        });
    let stand = sat.is_none() && own_seat.is_none();
    let seat_key = sat.or_else(|| {
        effects
            .iter()
            .filter(|e| {
                e.get("change").and_then(Json::str) == Some("reparent")
                    && e.get("what").and_then(Json::str) == Some("actor")
            })
            .find_map(|e| arg(e.get("into")))
    });
    let seatless = seat_key.is_none() && own_seat.is_none();
    let (on, slot) = match (seat_key, own_seat) {
        (_, Some(at)) => at,
        (Some(seat_key), None) => match all.get(seat_key)? {
            &skills::form_runner::Arg::Slot(on, slot) => (on, slot),
            // #5774: a slot of the form's own thing, named (the lecture's `lectern`, picked from its free slots): its
            // number is its place among the entry's slots, as the pick numbers them. #7417: a seat as much as a standing
            // place (a table's own seat a `sit` takes): before, a sit there made no tie, and its links outlived it.
            skills::form_runner::Arg::Name(n) => {
                let names = entry.get("slots").and_then(Json::obj)?;
                let i = names.iter().position(|(m, _)| m == n)?;
                (node, u64::try_from(i).ok()? + 1)
            }
            _ => return None,
        },
        (None, None) => (node, NO_SLOT),
    };
    let kind = entry.get("kind").and_then(Json::str)?;
    let mine = |e: &&Json, change: &str| {
        e.get("change").and_then(Json::str) == Some(change)
            && e.get("from").and_then(Json::str) == Some("actor")
    };
    let made: Vec<&str> = effects
        .iter()
        .filter(|e| mine(e, "link"))
        .filter_map(|e| e.get("link").and_then(Json::str))
        // One that takes no seat and whose link says how far is watched as held about the thing ([`AboutLink`]): not twice.
        .filter(|l| !seatless || link_within(entry, l).is_none())
        .collect();
    // The thing's own leave for one of those links (a form for it that stands the actor `here`: the panel's
    // `step_down`) takes down every link of the actor's it unlinks (the panel's `floor` too): leaving the place by
    // another act ends the same ones.
    let left = entry
        .get("forms")
        .and_then(Json::obj)
        .unwrap_or(&[])
        .iter()
        .filter(|(_, g)| {
            let who = g.get("who").and_then(|w| w.get("link")).and_then(Json::str);
            let effects = g.get("effects").and_then(Json::arr).unwrap_or(&[]);
            who.is_some_and(|w| made.contains(&w))
                && effects.iter().any(|e| {
                    e.get("change").and_then(Json::str) == Some("reparent")
                        && e.get("what").and_then(Json::str) == Some("actor")
                        && e.get("into").and_then(Json::str) == Some("here")
                })
        })
        .flat_map(|(_, g)| g.get("effects").and_then(Json::arr).unwrap_or(&[]))
        .filter(|e| mine(e, "unlink"))
        .filter_map(|e| e.get("link").and_then(Json::str));
    let mut links: Vec<String> = Vec::new();
    for l in made.iter().copied().chain(left) {
        let ty = replica::audience::link_type(kind, l);
        if !links.contains(&ty) {
            links.push(ty);
        }
    }
    let sets = leave_sets(entry, &made);
    // #7943: every link it makes a role whose members belong near the thing: the nearest of their reaches
    let near = made
        .iter()
        .map(|l| held_within(entry, l))
        .collect::<Option<Vec<i64>>>()
        .and_then(|r| r.into_iter().min());
    (!made.is_empty() && (!seatless || near.is_some())).then_some(Tie {
        node,
        on,
        slot,
        links,
        soul,
        seated: seatless,
        stand: stand && !seatless,
        own: false,
        sets,
        near,
        placeless: seatless,
        began: None,
    })
}

/// The slot of a tie whose member has no place of its own ([`Tie::slot`]): slots count from 1.
pub(super) const NO_SLOT: u64 = 0;

/// How far from its thing a member by link `link` of `entry` may go and stay one, µm: what the role's places say
/// ([`skills::form_runner::role_within`]), or the link itself ([`link_within`]).
pub(super) fn held_within(entry: &Json, link: &str) -> Option<i64> {
    skills::form_runner::role_within(entry, link).or_else(|| link_within(entry, link))
}

/// Whether a form of `entry` makes `link` from its actor: a place one takes by an act at the thing, never a crew's.
pub(super) fn taken_by_form(entry: &Json, link: &str) -> bool {
    let forms = entry.get("forms").and_then(Json::obj).unwrap_or(&[]);
    forms.iter().any(|(_, f)| {
        let effects = f.get("effects").and_then(Json::arr).unwrap_or(&[]);
        effects.iter().any(|e| {
            e.get("change").and_then(Json::str) == Some("link")
                && e.get("link").and_then(Json::str) == Some(link)
                && e.get("from").and_then(Json::str) == Some("actor")
        })
    })
}

/// #7028: how many times the world's write of an away member's leave ([`Acts::away_leaves`]) may be refused before it
/// passes nothing on and only takes the member's links down: a turn never stays with one who has gone.
pub const AWAY_TRIES: u32 = 6;

/// The bound effects of `entry`'s own leave for one of the links `held` (their full types) when it does more than take
/// links down: a form whose `who` is one of them, which only takes the actor out (every step a rise, every effect an
/// unlink of the actor's own, its stand `here` or a removal of what it holds of a kind, #8219), and passes a link on
/// (`unlink` with `to: {next: <role>}`, a turn, #6485) or makes such a removal (a table's hand, #8297). A Soul that
/// leaves the thing by another way (a walk off, a rise, going away, a retire) leaves it as that leave would
/// ([`Acts::untie`], [`Acts::away_leaves`], [`Acts::retire_leaves`]). `None` when it has none: a leave that only takes
/// links down is left to each way's own unlinks.
pub(super) fn more_than_unlinks(
    entry: &Json,
    kind: &str,
    held: &[String],
) -> Option<Vec<skills::form_runner::Effect>> {
    use skills::form_runner::Effect as E;
    entry
        .get("forms")
        .and_then(Json::obj)
        .unwrap_or(&[])
        .iter()
        .find_map(|(form, g)| {
            let who = g
                .get("who")
                .and_then(|w| w.get("link"))
                .and_then(Json::str)?;
            if !held.contains(&replica::audience::link_type(kind, who)) {
                return None;
            }
            let effects = skills::form_runner::bind_effects(entry, form).ok()?;
            let rises = g
                .get("steps")
                .and_then(Json::arr)
                .unwrap_or(&[])
                .iter()
                .all(|s| s.get("step").and_then(Json::str) == Some("rise"));
            let only_out = effects.iter().all(|e| {
                matches!(
                    e,
                    E::Unlink { all: false, .. }
                        | E::Here
                        | E::RemoveHeld { .. }
                        | E::TransferHeld { .. }
                )
            });
            let more = effects.iter().any(|e| {
                matches!(
                    e,
                    E::Unlink { to: Some(_), .. } | E::RemoveHeld { .. } | E::TransferHeld { .. }
                )
            });
            (rises && only_out && more).then_some(effects)
        })
}

/// #6608: the fields the thing's own leave by rising sets, for links `made`: each form for one of them that only rises
/// (every step a rise) and stands the actor `here` (a piano's `stop`, a drum kit's), its `set`s to plain values. Leaving
/// the seat by another act (the body's own rise, a walk off, a form of another thing) leaves the thing as its own
/// leave would, so a played thing falls silent when its player has gone.
pub(super) fn leave_sets(entry: &Json, made: &[&str]) -> Vec<(u64, replica::encode::Value)> {
    let mut out: Vec<(u64, replica::encode::Value)> = Vec::new();
    for (form, g) in entry.get("forms").and_then(Json::obj).unwrap_or(&[]) {
        let who = g.get("who").and_then(|w| w.get("link")).and_then(Json::str);
        let steps = g.get("steps").and_then(Json::arr).unwrap_or(&[]);
        let effects = g.get("effects").and_then(Json::arr).unwrap_or(&[]);
        let rises = !steps.is_empty()
            && steps
                .iter()
                .all(|s| s.get("step").and_then(Json::str) == Some("rise"));
        let here = effects.iter().any(|e| {
            e.get("change").and_then(Json::str) == Some("reparent")
                && e.get("what").and_then(Json::str) == Some("actor")
                && e.get("into").and_then(Json::str) == Some("here")
        });
        if !(rises && here && who.is_some_and(|w| made.contains(&w))) {
            continue;
        }
        for e in skills::form_runner::bind_effects(entry, form).unwrap_or_default() {
            if let skills::form_runner::Effect::Set { field, to } = e
                && !out.iter().any(|(f, _)| *f == field)
            {
                out.push((field, to));
            }
        }
    }
    out
}

/// The fields the thing's own leave sets for the link `name`, held only about the thing ([`AboutLink`]): the one form
/// for that link's holder that takes no step and ends the link (a music stand's `stop`), its `set`s to plain values. The
/// world writes them when the holder walks off, so a thing left is as its own leave leaves it. A thing with two such
/// leaves (a question is withdrawn, or marked answered) does not say which a Soul meant by walking off: nothing is set.
/// Nor when that one leave does anything else (it pays, makes, or takes another link down): it is never done by half.
pub(super) fn about_leave_sets(entry: &Json, name: &str) -> Vec<(u64, replica::encode::Value)> {
    let mut leaves = entry
        .get("forms")
        .and_then(Json::obj)
        .unwrap_or(&[])
        .iter()
        .filter(|(_, g)| {
            let who = g.get("who").and_then(|w| w.get("link")).and_then(Json::str);
            let steps = g.get("steps").and_then(Json::arr).unwrap_or(&[]);
            let effects = g.get("effects").and_then(Json::arr).unwrap_or(&[]);
            who == Some(name)
                && steps.is_empty()
                && effects.iter().any(|e| {
                    e.get("change").and_then(Json::str) == Some("unlink")
                        && e.get("link").and_then(Json::str) == Some(name)
                })
        });
    let (Some((form, _)), None) = (leaves.next(), leaves.next()) else {
        return Vec::new();
    };
    let Some(kind) = entry.get("kind").and_then(Json::str) else {
        return Vec::new();
    };
    let own = replica::audience::link_type(kind, name);
    let mut sets = Vec::new();
    for e in skills::form_runner::bind_effects(entry, form).unwrap_or_default() {
        match e {
            skills::form_runner::Effect::Set { field, to } => sets.push((field, to)),
            skills::form_runner::Effect::Unlink {
                ty,
                all: false,
                to: None,
                ..
            } if ty.as_str() == own => {}
            _ => return Vec::new(),
        }
    }
    sets
}
