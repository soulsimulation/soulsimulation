//! What a closed container holds stays with its audience (hide-and-seek parity, #3915; SA-F8 section 9, E22's rule
//! for a sync). A kind whose entry declares `closed` (`{"audience": rule, "fields": [...]}`) keeps its children
//! out of every other Soul's copy: the sync thread answers a record under one with empty bytes, as for a node not
//! granted, so the asker's copy never holds its id, kind, name or place.
//!
//! - **Who sees in.** The rule's audience, resolved at the container now: `owner` the Souls at the far end of its
//!   `souls:owns` links, `{linked, link: L}` those of its `<namespace>:L` links (a body end counted as its Soul by
//!   `souls:body-of`), `creator` the world's creator. Also the Soul that put the thing in (the hider), and the world's
//!   creator always. A thing deeper inside (a ring in a bag in the stump) goes by the same rule. Who put it in is
//!   asked of the thing itself: a bag somebody put in shows them the ring that was in it then, not one another Soul
//!   puts in the bag later, and a ring put in a bag that was there shows its Soul the ring, not the bag.
//! - **A link to a thing inside** (#9213) is left out of the record of the thing in the open that lists it, for the same
//!   askers: that thing's own record would name the hidden one. It is listed again once the thing is taken out.
//! - **A field that names a thing inside** (#9226: an activity's members, a crew's load) is given to the same askers
//!   without it, as `replica::unnamed` has it by the value's shape; so are an entry's values and events
//!   ([`Inside::told`]), and a refusal's words and ids ([`unsaid`]). The world's own node keeps it: a member that
//!   hides stays a member.
//! - **A body hidden inside** (#7375): a body in a place of a closed thing (a standing slot inside its bounds, entered
//!   by the kind's own form) is its child, so it is kept from everyone else as a thing is. Its own Soul always sees
//!   it and what it holds, and is sent its entries: the hand-off into the place is the world's entry, not the Soul's.
//! - **Who put it in** is read from the log as the sync copy applies it: a Soul's entry that moves a node so that it
//!   lands in a closed container, at any depth, with all the node holds then. Only this process's run is known: after
//!   a restart the hider sees it again once it takes it out, and until then it is withheld from the hider too (closed,
//!   never open, on a doubt).
//! - **The rule never reads a kind's words or a clock,** only the entries' `closed` sections, the tree and the log.
//! - **What is said inside** (#8937): a line a hidden body says reaches, of those who would hear it, the Souls every
//!   closed container above it shows its contents to by its rule, and nobody else. The view tier holds no tree, so it
//!   asks the same rule ([`keeps_from`]) of the links its log reader has followed ([`Inside::shows_to`]).
//!
//! The public stream on disk (V1, #3948) asks as nobody: what is in a closed container is out of its state
//! ([`Closed::hidden`], [`Closed::hides`]) and its entries ([`Inside`]) until it is taken out (`view_out`).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

pub mod kept;
mod named;
mod operator;

pub(crate) use operator::Unseen;
use replica::effects::{Actor, Body, Change, Effect, Part, Refusal, TransferRec, read_id};
use replica::encode::{Value, decode, encode, to_hex};
use replica::ids::{Hash, Id, Purpose};
use replica::rules::json::Value as Json;
use replica::tree::{Handle, Tree};
use replica::world_model::{Audience, End, plain};
use sim::forms::amounts::{gone_now, kind_now, parent_now};

/// The `souls:body-of` link that names a body's Soul.
const BODY_OF: &str = "souls:body-of";
/// The one owner relation (T8 rule 2).
const OWNS: &str = "souls:owns";
/// The link that makes a Soul one of an audience (T8 rule 1).
const MEMBER: &str = "souls:member";

/// Who sees into a closed container besides the hider and the creator.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Rule {
    /// Nobody else (the world's creator).
    Creator,
    /// The Souls at the far end of `souls:owns` at the container.
    Owner,
    /// The Souls at the far end of this link type at the container.
    Linked(String),
}

/// What the audience rule reads of a world: the tree itself ([`Seen`]), or the same facts as a log's reader has
/// followed them ([`Inside`]). One rule ([`keeps_from`], [`hides_from`]) asks both, so the view tier, which holds no
/// tree, keeps a line said inside a closed container to exactly those the sync copy shows the speaker to (#8937).
trait Facts {
    /// The node `id` is in.
    fn above(&self, id: Id) -> Option<Id>;
    /// The audience rule of `id` when it is a closed container.
    fn rule(&self, id: Id) -> Option<&Rule>;
    /// Whether a link of plain type `ty` at `container` has `soul` at its far end, a body there counted as its Soul.
    fn linked(&self, container: Id, ty: &str, soul: Id) -> bool;
    /// A body's Soul by its `souls:body-of` link; any other id (a Soul, which is no node) is its own.
    fn soul_of(&self, id: Id) -> Id;
}

/// Whether `soul` is in the container's rule's audience now.
fn in_audience(f: &impl Facts, container: Id, rule: &Rule, soul: Id) -> bool {
    let ty = match rule {
        Rule::Creator => return false,
        Rule::Owner => OWNS,
        Rule::Linked(l) => l.as_str(),
    };
    f.linked(container, ty, soul)
}

/// The most nodes a walk up a parent chain visits, the node it starts at counted. A parent chain is the tree's, so it
/// ends; the bound only guards against a log that loops. A node more than this many deep is read as if nothing were
/// above the last node visited: a closed container farther up is not counted (no world nests so deep).
const MOST_ABOVE: usize = 4096;

/// Whether `thing` is a closed container, or in one at any depth, whose rule's audience leaves out `soul`: every
/// closed container on the way up counts, up to [`MOST_ABOVE`] nodes from `thing`.
fn keeps_from(f: &impl Facts, thing: Id, soul: Id) -> bool {
    std::iter::successors(Some(thing), |id| f.above(*id))
        .take(MOST_ABOVE)
        .any(|id| f.rule(id).is_some_and(|r| !in_audience(f, id, r, soul)))
}

/// Whether `id` is in a closed container that keeps it from the Soul of body `body` ([`Closed::hides_from`]).
fn hides_from(f: &impl Facts, id: Id, body: Id) -> bool {
    f.above(id)
        .is_some_and(|up| keeps_from(f, up, f.soul_of(body)))
}

/// The rule's facts read from the tree, as the entries written since leave it: none, but where an act of a tick is
/// judged by what that tick's acts wrote before it.
struct Seen<'a>(&'a Closed, &'a Tree, &'a [Effect]);

impl Facts for Seen<'_> {
    fn above(&self, id: Id) -> Option<Id> {
        if !self.2.is_empty() {
            return parent_now(self.1, self.2, id);
        }
        self.1.node(self.1.handle(id)?)?.parent()
    }

    fn rule(&self, id: Id) -> Option<&Rule> {
        if !self.2.is_empty() {
            let kind = kind_now(self.1, self.2, id)?;
            return self.0.kinds.get(plain(kind.as_str()));
        }
        self.0.rule(self.1, id)
    }

    fn linked(&self, container: Id, ty: &str, soul: Id) -> bool {
        let tree = self.1;
        if !self.2.is_empty() {
            let ends = self.ends(container, ty);
            return ends.into_iter().any(|other| self.soul_of(other) == soul);
        }
        tree.links_at(container)
            .iter()
            .filter(|e| plain(tree.ty(e).as_str()) == ty)
            .any(|e| soul_of(tree, e.other) == soul)
    }

    fn soul_of(&self, id: Id) -> Id {
        if self.2.is_empty() {
            return soul_of(self.1, id);
        }
        // (a Soul is no node: its own links name its bodies)
        match kind_now(self.1, self.2, id) {
            Some(_) => self.ends(id, BODY_OF).first().copied().unwrap_or(id),
            None => id,
        }
    }
}

impl<'a> Seen<'a> {
    /// Whether `id` is no node of the world, or no more.
    fn gone(&self, id: Id) -> bool {
        match self.2.is_empty() {
            true => self.1.handle(id).is_none(),
            false => gone_now(self.1, self.2, id),
        }
    }

    /// Each change of the entries written since the tree.
    fn changes(&self) -> impl Iterator<Item = &Change> {
        let of = |e: &'a Effect| match &e.body {
            Body::Changes(cs) => cs.as_slice(),
            _ => &[],
        };
        self.2.iter().flat_map(of).map(|c| &c.change)
    }

    /// The far ends of the links of plain type `ty` at `id`, the entries written since counted: one made in them, and
    /// none that they end, by itself or with the node at either end.
    fn ends(&self, id: Id, ty: &str) -> Vec<Id> {
        let tree = self.1;
        // (a Soul is no node, and never gone)
        let gone = |n: Id| kind_now(tree, self.2, n).is_some() && gone_now(tree, self.2, n);
        if gone(id) {
            return Vec::new();
        }
        let cut = |link: Id| {
            self.changes()
                .any(|c| matches!(c, Change::Unlink { link: l } if *l == link))
        };
        let there = (tree.links_at(id).iter())
            .filter(|e| plain(tree.ty(e).as_str()) == ty)
            .map(|e| (e.link, e.other));
        let made = self.changes().filter_map(|c| match c {
            Change::Link {
                link, ty: t, ends, ..
            } if plain(t.as_str()) == ty && ends.contains(&id) => {
                Some((*link, ends[usize::from(ends[0] == id)]))
            }
            _ => None,
        });
        there
            .chain(made)
            .filter(|(link, other)| !cut(*link) && !gone(*other))
            .map(|(_, other)| other)
            .collect()
    }

    /// Whether what is shown to the audience of `id` alone is shown to `soul`: to everyone, to it or a body of its, or
    /// to a group it or a body of its is a member of.
    fn given(&self, id: Id, soul: Id) -> bool {
        let made = || {
            self.changes().find_map(|c| match c {
                Change::Create { node, audience, .. } if *node == id => Some(*audience),
                _ => None,
            })
        };
        let node = self.1.handle(id).and_then(|h| self.1.node(h));
        match node.map(|n| n.audience()).or_else(made) {
            None | Some(Audience::Everyone) => true,
            Some(Audience::Of(of)) => {
                of == soul || self.soul_of(of) == soul || self.linked(of, MEMBER, soul)
            }
        }
    }
}

/// Whether the audience of `id` itself lets `soul` see it, as the tree and the entries written since leave it: the part of
/// [`Closed::sight`] that the world's own pick asks of what holds a thing, having its own word for closed containers.
pub(crate) fn given((tree, out): (&Tree, &[Effect]), id: Id, soul: Id) -> bool {
    Seen(&Closed::default(), tree, out).given(id, soul)
}

/// Whether `id` and all it is in are for everyone by their audiences. One not in `tree` is. Lookups up the tree only.
pub(crate) fn shown_to_all(tree: &Tree, id: Id) -> bool {
    let node = |id: Id| tree.node(tree.handle(id)?);
    std::iter::successors(node(id), |n| node(n.parent()?))
        .take(MOST_ABOVE)
        .all(|n| n.audience() == Audience::Everyone)
}

/// What a Soul may see of a thing ([`Closed::sight`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum InView {
    Shown,
    /// It is there, and that is not told: whoever answers the Soul says what it says of one that is gone.
    Kept,
    /// Gone, or never there.
    Gone,
}

/// A world's entries by kind, and the closed kinds read from them once: for what asks both, so that nothing reads the
/// closed kinds from every entry at each question.
#[derive(Clone, Copy, Debug)]
pub struct Entries<'a> {
    pub kinds: &'a Json,
    pub closed: &'a Closed,
}

impl<'a> Entries<'a> {
    pub fn of(kinds: &'a Json, closed: &'a Closed) -> Entries<'a> {
        Entries { kinds, closed }
    }
}

/// The closed kinds of a world's entries, by plain kind (`namespace:name`).
#[derive(Clone, Debug, Default)]
pub struct Closed {
    kinds: BTreeMap<String, Rule>,
    /// The fields a kind keeps to some, by plain kind and field number, each with who is told it: a `state` field
    /// whose `audience` is not everyone's, and each field the `closed` section names, by that section's audience.
    kept: Kept,
    /// What ties people to a thing and what locks it: neither is an operator's to change.
    rights: operator::Rights,
}

/// Who a field's `audience` keeps it to; none when it is everyone's. Closed, never open, on a doubt: a rule this
/// build does not know, one with no link, or none at all keeps the field to the world's creator.
fn kept_to(kind: &str, audience: Option<&Json>) -> Option<Rule> {
    // Only a written rule keeps: a field with no audience written is told to everyone, as it always was.
    let a = audience?;
    // A rule written as its name alone is read as the rule of that name.
    let rule = a.str().or_else(|| a.get("rule").and_then(Json::str));
    Some(match rule {
        Some("everyone") => return None,
        Some("owner") => Rule::Owner,
        Some("linked") => match a.get("link").and_then(Json::str) {
            Some(l) => Rule::Linked(format!("{}:{l}", kind.split(':').next().unwrap_or(kind))),
            None => Rule::Creator,
        },
        _ => Rule::Creator,
    })
}

/// A table of kept fields, by plain kind and field number.
type Kept = BTreeMap<String, BTreeMap<u64, Rule>>;

/// Adds to `kept` the kept fields of a kind a creator defined in the world (`replica::kinds::defined`), from the
/// fields of its definition's node, of kind `kind`: nothing for any other node, or a record that does not read (no
/// thing can be of it). Its revisions share a plain name: a field that two of them keep to different readers is kept
/// to the creator, and one that any of them keeps stays kept.
///
/// `names`, when given, gets the plain name of every kind so defined, whether or not it keeps a field: a later
/// revision may.
fn learn(
    kept: &mut Kept,
    names: Option<&mut BTreeSet<String>>,
    kind: &str,
    fields: &BTreeMap<u64, Value>,
) {
    use replica::kinds::defined;
    if !defined::is_definition(kind) {
        return;
    }
    let Some(Value::Bytes(bytes)) = fields.get(&defined::ENTRY) else {
        return;
    };
    if bytes.is_empty() {
        return;
    }
    let d = match defined::named(fields) {
        Some(full) => defined::stored(full, bytes),
        None => defined::read(bytes, &|_| false)
            .ok()
            .map(std::sync::Arc::new),
    };
    let Some(d) = d else { return };
    let name = plain(&d.full);
    if let Some(names) = names {
        names.insert(name.to_owned());
    }
    let new = kept_fields(name, &d.entry);
    if new.is_empty() {
        return;
    }
    let held = kept.entry(name.to_owned()).or_default();
    for (n, rule) in new {
        if held.get(&n).is_some_and(|r| *r != rule) {
            held.insert(n, Rule::Creator);
        } else {
            held.entry(n).or_insert(rule);
        }
    }
}

/// [`learn`] for each definition `part` makes.
fn learn_part(kept: &mut Kept, part: &Part) {
    for e in &part.effects {
        learn_entry(kept, None, e);
    }
}

fn learn_entry(
    kept: &mut Kept,
    mut names: Option<&mut BTreeSet<String>>,
    e: &replica::effects::Effect,
) {
    let Body::Changes(cs) = &e.body else { return };
    for c in cs {
        if let Change::Create { kind, fields, .. } = &c.change {
            learn(kept, names.as_deref_mut(), kind.as_str(), fields);
        }
    }
}

/// [`learn`] for each definition `tree` holds.
fn learn_tree(kept: &mut Kept, mut names: Option<&mut BTreeSet<String>>, tree: &Tree) {
    for &h in tree.children(tree.root()).unwrap_or_default() {
        if let Some(n) = tree.node(h) {
            learn(kept, names.as_deref_mut(), n.kind().as_str(), n.fields());
        }
    }
}

/// The kept fields of one kind's `entry` ([`Closed::of`]), as `replica::rules` reads a field's audience: the `closed`
/// section's for a field it names, else the field's own.
fn kept_fields(kind: &str, entry: &Json) -> BTreeMap<u64, Rule> {
    let mut out = BTreeMap::new();
    for (n, audience) in replica::unnamed::field_audiences(entry) {
        if let Some(rule) = kept_to(kind, audience) {
            out.insert(n, rule);
        }
    }
    out
}

/// Whether the state field named `field` in `entry`, the entry of plain kind `kind` that node `id` goes by, is kept
/// from Soul `soul` (none: one with no Soul) as the tree is now: its audience is not everyone's ([`kept_fields`]: a
/// written rule this build does not know keeps it to the creator) and the Soul is not of it. A name the entry gives no
/// field is not kept: there is no value of it to tell.
pub(crate) fn field_kept(
    tree: &Tree,
    (kind, entry): (&str, &Json),
    field: &str,
    id: Id,
    soul: Option<Id>,
) -> bool {
    let n = entry.get("state").and_then(|s| s.get(field));
    let Some(Json::Int(n)) = n.and_then(|d| d.get("n")) else {
        return false;
    };
    let Ok(n) = u64::try_from(*n) else {
        return false;
    };
    let none = Closed::default();
    kept_fields(kind, entry).get(&n).is_some_and(|rule| {
        !soul.is_some_and(|s| in_audience(&Seen(&none, tree, &[]), id, rule, s))
    })
}

impl Closed {
    /// The closed sections of `entries` (`(kind, entry)`); an entry with none, or an audience rule outside the
    /// closed list, adds nothing.
    ///
    /// A kind with no entry among them goes by the rule that stands for it ([`kept`]).
    pub fn of(entries: &[(String, Json)]) -> Closed {
        Closed::with(entries, kept::standing())
    }

    /// [`Closed::of`], with `standing` for the kinds that have no entry; of one that has, for the fields it does not.
    fn with(entries: &[(String, Json)], standing: &[(String, Json)]) -> Closed {
        let mut kinds = BTreeMap::new();
        let mut kept = BTreeMap::new();
        let none = |k: &str| !entries.iter().any(|(e, _)| plain(e) == k);
        for (kind, entry) in entries
            .iter()
            .chain(standing.iter().filter(|(k, _)| none(k)))
        {
            let fields = kept_fields(kind, entry);
            if !fields.is_empty() {
                kept.insert(plain(kind).to_owned(), fields);
            }
            let Some(a) = entry.get("closed").and_then(|c| c.get("audience")) else {
                continue;
            };
            let rule = match a.get("rule").and_then(Json::str) {
                Some("creator") => Rule::Creator,
                Some("owner") => Rule::Owner,
                Some("linked") => match a.get("link").and_then(Json::str) {
                    Some(l) => {
                        let ns = kind.split(':').next().unwrap_or(kind);
                        Rule::Linked(format!("{ns}:{l}"))
                    }
                    None => continue,
                },
                // `everyone` keeps nothing apart.
                _ => continue,
            };
            kinds.insert(kind.clone(), rule);
        }
        for (kind, rule) in standing.iter().filter(|(k, _)| !none(k)) {
            for (n, to) in kept_fields(kind, rule) {
                let of = kept.entry(plain(kind).to_owned()).or_default();
                of.entry(n).or_insert(to);
            }
        }
        let mut rights = operator::Rights::default();
        for (kind, entry) in entries {
            rights.learn(kind, entry);
        }
        Closed {
            kinds,
            kept,
            rights,
        }
    }

    /// Whether no kind is a closed container. A world with none may still keep fields ([`Closed::keeps_none`]).
    pub fn is_empty(&self) -> bool {
        self.kinds.is_empty()
    }

    /// Whether no kind keeps a field to some.
    pub fn keeps_none(&self) -> bool {
        self.kept.is_empty()
    }

    /// The kept fields of a node of kind `kind` (plain or pinned), each with who is told it.
    fn kept_of(&self, kind: &str) -> Option<&BTreeMap<u64, Rule>> {
        self.kept.get(plain(kind))
    }

    /// The fields of node `id` that `asker` is not told, of those its kind keeps to some: all of them for nobody, none
    /// for the world's creator, and for a Soul each whose rule's audience at the node itself leaves it out now.
    pub(crate) fn kept_from(&self, tree: &Tree, asker: Option<Actor>, id: Id) -> Vec<u64> {
        if self.kept.is_empty() {
            return Vec::new();
        }
        let Some(n) = tree.handle(id).and_then(|h| tree.node(h)) else {
            return Vec::new();
        };
        let Some(kept) = self.kept_of(n.kind().as_str()) else {
            return Vec::new();
        };
        let told = |rule: &Rule| match asker {
            Some(Actor::Creator(_) | Actor::World) => true,
            Some(Actor::Soul(s)) => in_audience(&Seen(self, tree, &[]), id, rule, s),
            None => false,
        };
        let kept = kept.iter().filter(|(_, rule)| !told(rule));
        kept.map(|(n, _)| *n).collect()
    }

    /// The kept fields by plain kind, for the public's saved history (`replica::history::shown`): nobody's there.
    pub fn kept_names(&self) -> replica::history::events::KeptFields {
        let fields = |f: &BTreeMap<u64, Rule>| f.keys().copied().collect();
        let kept = self.kept.iter().map(|(k, f)| (k.clone(), fields(f)));
        std::sync::Arc::new(kept.collect())
    }

    /// The closed kinds by plain name, for the public event index (`replica::history::events`, #8801).
    pub fn names(&self) -> replica::history::events::ClosedKinds {
        std::sync::Arc::new(self.kinds.keys().cloned().collect())
    }

    /// One hash of what is kept from the public: the closed kinds and the kept fields.
    pub fn digest(&self) -> String {
        let all = format!("{:?} {:?}", self.names(), self.kept_names());
        replica::encode::to_hex(&replica::ids::sha256(all.as_bytes()))
    }

    /// Whether `entry`'s kind is a closed container, as [`Closed::of`] reads it: what is in it is kept from the public.
    pub fn closes(entry: &Json) -> bool {
        !Closed::with(&[(String::from("k:k"), entry.clone())], &[]).is_empty()
    }

    fn rule(&self, tree: &Tree, id: Id) -> Option<&Rule> {
        let n = tree.node(tree.handle(id)?)?;
        self.kinds.get(plain(n.kind().as_str()))
    }

    /// The closed container `id` is in, and the child of it that holds `id` (`id` itself when directly in it).
    fn container_of(&self, tree: &Tree, id: Id) -> Option<(Id, Id)> {
        let mut child = id;
        let mut at = tree.node(tree.handle(id)?)?.parent();
        while let Some(p) = at {
            if self.rule(tree, p).is_some() {
                return Some((p, child));
            }
            child = p;
            at = tree.node(tree.handle(p)?)?.parent();
        }
        None
    }

    /// Each closed container `id` is in, the nearest first.
    fn containers_above(&self, tree: &Tree, id: Id) -> Vec<Id> {
        let next = |at: Id| self.container_of(tree, at).map(|(c, _)| c);
        std::iter::successors(next(id), |c| next(*c)).collect()
    }

    /// Whether `id` is in a closed container: what [`Withhold::withheld`] answers an asker who is nobody, the public.
    pub fn hides(&self, tree: &Tree, id: Id) -> bool {
        !self.kinds.is_empty() && self.container_of(tree, id).is_some()
    }

    /// Whether `id` is one that what goes to everyone does not name (#3915): in a closed container, or not shown to all
    /// ([`shown_to_all`]).
    pub(crate) fn hidden_from_all(&self, tree: &Tree, id: Id) -> bool {
        self.hides(tree, id) || !shown_to_all(tree, id)
    }

    /// Whether `id` is kept from somebody who may see `by`: what keeps it from anybody ([`Closed::hidden_from_all`])
    /// does not keep `by` too. Two in one private house are told of each other; who hides in a chest is told to nothing
    /// outside it, nor to the chest.
    pub(crate) fn hidden_beside(&self, tree: &Tree, id: Id, by: Id) -> bool {
        if !self.hidden_from_all(tree, id) {
            return false;
        }
        let up = |id: Id| {
            let node = |id: Id| tree.node(tree.handle(id)?);
            std::iter::successors(node(id), move |n| node(n.parent()?)).take(MOST_ABOVE)
        };
        let above: Vec<Id> = up(by).map(|n| n.id()).collect();
        up(id).any(|n| {
            let (at, inside) = (n.id(), n.id() != id && self.rule(tree, n.id()).is_some());
            (n.audience() != Audience::Everyone && !above.contains(&at))
                || (inside && !above.iter().skip(1).any(|a| *a == at))
        })
    }

    /// Whether what is in `parent` is in a closed container: `parent` is one, or is in one at any depth (#8862).
    pub fn holds(&self, tree: &Tree, parent: Id) -> bool {
        !self.kinds.is_empty() && (self.rule(tree, parent).is_some() || self.hides(tree, parent))
    }

    /// Whether the places of `thing` are inside a closed container, itself one or in one at any depth, whose rule's
    /// audience leaves out `soul` (#8745). The hider and the world's creator, whom only the sync thread knows
    /// ([`Withhold`]), are left out too: closed, never open, on a doubt.
    pub(crate) fn keeps_places_from(&self, tree: &Tree, thing: Id, soul: Id) -> bool {
        !self.kinds.is_empty() && keeps_from(&Seen(self, tree, &[]), thing, soul)
    }

    /// Whether `id` is in a closed container whose rule's audience leaves out the Soul of body `body` (#8812). Every
    /// closed container above it counts, whichever it is directly in; the one who put it there is left out as in
    /// [`Closed::keeps_places_from`]. The containers' part of [`Closed::sight`] and [`Closed::tells_of`] alone.
    fn hides_from(&self, tree: &Tree, id: Id, body: Id) -> bool {
        !self.kinds.is_empty() && hides_from(&Seen(self, tree, &[]), id, body)
    }

    /// Whether `soul` (a Soul, or a body that has none) may see `id` in the world as `tree` and the entries `out` written
    /// since leave it. This is the one question for what a Soul names or is told of; what the world picks by itself
    /// is not held to it (a search of a place closed to whoever searches it finds what is in it).
    ///
    /// - Its own body, and what that holds at any depth, always, wherever the body hides.
    /// - Not one in a closed container, at any depth, whose rule leaves the Soul out. Who put a thing in only the sync
    ///   thread knows ([`Withhold`]), so this keeps a thing from its hider that its hider's copy has.
    /// - Not one shown to somebody else alone, or in such a thing: a node's audience ([`Seen::given`]).
    ///
    /// Not asked here: who may use it (a private mark), how far it is, and what is in the places of a closed container
    /// that itself is in the open ([`Closed::keeps_places_from`]). Lookups up the tree only, and with entries a pass
    /// over them for each.
    pub(crate) fn sight(&self, (tree, out): (&Tree, &[Effect]), id: Id, soul: Id) -> InView {
        let f = Seen(self, tree, out);
        if f.gone(id) {
            return InView::Gone;
        }
        let up = || std::iter::successors(Some(id), |n| f.above(*n)).take(MOST_ABOVE);
        let kept =
            !self.kinds.is_empty() && hides_from(&f, id, soul) || !up().all(|n| f.given(n, soul));
        match kept && !up().any(|n| f.soul_of(n) == soul) {
            true => InView::Kept,
            false => InView::Shown,
        }
    }

    /// Whether `id` is in the world and kept from `soul` ([`Closed::sight`]).
    pub(crate) fn hidden_from_soul(&self, tree: &Tree, id: Id, soul: Id) -> bool {
        self.sight((tree, &[]), id, soul) == InView::Kept
    }

    /// The same of the Soul of body `body`, or of the body itself where it has none: what a walk, an order and a crew's
    /// way ask, as an act does.
    pub(crate) fn hidden_from(&self, tree: &Tree, id: Id, body: Id) -> bool {
        self.hidden_from_soul(tree, id, soul_of(tree, body))
    }

    /// Whether an answer may name the body `id`, and say how far it is, to the Soul of body `to`, or with none to
    /// everybody (a note in the log). Its own body always; any other where it and all it is in are open to the reader
    /// and no closed container keeps it from them: what the reader's own copy of the world shows by name. Where this is
    /// false the answer says "somebody". A private mark says who may use a thing, not who may see who stands there, so
    /// one reader is told of the others in a private house; a note many read leaves out a body private to anybody, as a
    /// wait's members are told (#9545). One not in `tree` is hidden by nothing here.
    /// Lookups up the tree only.
    pub(crate) fn tells_of(&self, tree: &Tree, id: Id, to: Option<Id>) -> bool {
        use replica::world_model::Audience;
        let node = |id: Id| tree.node(tree.handle(id)?);
        if node(id).is_none() {
            return true;
        }
        let soul = to.map(|b| soul_of(tree, b));
        if to.is_some() && (to == Some(id) || soul == Some(soul_of(tree, id))) {
            return true;
        }
        let member = |of: Id| soul.is_some_and(|s| Seen(self, tree, &[]).linked(of, MEMBER, s));
        let open =
            std::iter::successors(node(id), |n| node(n.parent()?)).all(|n| match n.audience() {
                Audience::Everyone => true,
                Audience::Of(of) => Some(of) == soul || Some(of) == to || member(of),
            });
        let kept = match to {
            Some(body) => self.hides_from(tree, id, body),
            None => self.hides(tree, id),
        };
        let private = || matches!(replica::who_may::ownership(tree, id), Some((_, true, _)));
        open && !kept && (to.is_some() || !private())
    }

    /// Whether each of the bodies `a` and `b` may be told of the other ([`Closed::tells_of`]): else the one who waits for
    /// the other reads "somebody", and no make-way, which names both, is written (#8853).
    pub(crate) fn tells_both(&self, tree: &Tree, a: Id, b: Id) -> bool {
        self.tells_of(tree, a, Some(b)) && self.tells_of(tree, b, Some(a))
    }

    /// Whether a refusal's next step names a thing or a body kept from `soul` ([`Closed::hidden_from_soul`], #9480): as
    /// what it is done on or in an argument, whoever chose it. That Soul is told no such step.
    pub(crate) fn step_names_hidden(
        &self,
        tree: &Tree,
        step: &replica::intents::NextStep,
        soul: Id,
    ) -> bool {
        step.ids().any(|id| self.hidden_from_soul(tree, id, soul))
    }

    /// Every node of `tree` in a closed container, at any depth: those [`Closed::hides`].
    pub fn hidden(&self, tree: &Tree) -> BTreeSet<Id> {
        let mut out = BTreeSet::new();
        if self.kinds.is_empty() {
            return out;
        }
        let mut todo = vec![(tree.root(), false)];
        while let Some((h, under)) = todo.pop() {
            let Some(n) = tree.node(h) else { continue };
            if under {
                out.insert(n.id());
            }
            let container = self.kinds.contains_key(plain(n.kind().as_str()));
            for &c in tree.children(h).unwrap_or_default() {
                todo.push((c, under || container));
            }
        }
        out
    }
}

/// What words say in place of a thing or a body their reader is not told of (#9226).
pub(crate) const UNSEEN: &str = "something you cannot see";
/// The same of a Soul, in place of the word for it too.
const UNSEEN_SOUL: &str = "somebody you cannot see";

/// The ids in `words`, `<scope>:<number>`, each with where it stands: its scope's bytes in hex, the first alone
/// (`world_model::show`) or all sixteen.
fn ids_said(words: &str) -> Vec<(std::ops::Range<usize>, Vec<u8>, u64)> {
    let hex = |b: &&u8| b.is_ascii_digit() || (b'a'..=b'f').contains(*b);
    let bytes = words.as_bytes();
    let apart = |b: Option<&u8>| b.is_none_or(|b| !b.is_ascii_alphanumeric() && *b != b':');
    let mut out = Vec::new();
    for (colon, _) in words.match_indices(':') {
        let digits = bytes[colon + 1..].iter();
        let end = colon + 1 + digits.take_while(|b| b.is_ascii_digit()).count();
        let from = colon - bytes[..colon].iter().rev().take_while(hex).count();
        let before = from.checked_sub(1).map(|i| &bytes[i]);
        if !matches!(colon - from, 2 | 32) || !apart(before) || !apart(bytes.get(end)) {
            continue;
        }
        let scope: Result<Vec<u8>, _> = (from..colon)
            .step_by(2)
            .map(|i| u8::from_str_radix(&words[i..i + 2], 16))
            .collect();
        if let (Ok(scope), Ok(n)) = (scope, words[colon + 1..end].parse()) {
            out.push((from..end, scope, n));
        }
    }
    out
}

/// `words` with what `say` gives, when it gives something, in place of each id in them, asked by its scope's first bytes
/// and its number ([`ids_said`]).
pub(crate) fn said_as(
    words: &str,
    say: &mut dyn FnMut(&[u8], u64) -> Option<&'static str>,
) -> String {
    let mut out = String::with_capacity(words.len());
    let mut from = 0;
    for (at, scope, n) in ids_said(words) {
        if let Some(instead) = say(&scope, n) {
            out.push_str(&words[from..at.start]);
            out.push_str(instead);
            from = at.end;
        }
    }
    out.push_str(&words[from..]);
    out
}

/// The closed containers of the world's own tree, and the nodes shown to one audience alone, kept as its parts apply
/// (#9226): what is hidden now is found from them, never by walking the whole tree for each refusal.
#[derive(Debug, Default)]
pub(crate) struct Containers {
    closed: Vec<Id>,
    private: Vec<Id>,
}

impl Containers {
    /// Those of `tree`, read whole once.
    pub(crate) fn of(closed: &Closed, tree: &Tree) -> Containers {
        let mut out = Containers::default();
        let mut todo = vec![tree.root()];
        while let Some(h) = todo.pop() {
            todo.extend(tree.children(h).unwrap_or_default());
            let Some(n) = tree.node(h) else { continue };
            if closed.kinds.contains_key(plain(n.kind().as_str())) {
                out.closed.push(n.id());
            }
            if n.audience() != Audience::Everyone {
                out.private.push(n.id());
            }
        }
        out
    }

    /// Whether nothing in the world may be hidden from anybody: there is no such container and no such node.
    pub(crate) fn is_empty(&self) -> bool {
        self.closed.is_empty() && self.private.is_empty()
    }

    /// Follows `part`, applied to `tree`: those it made. One taken out is let go when the next is made, and holds nothing
    /// until then.
    pub(crate) fn applied(&mut self, closed: &Closed, tree: &Tree, part: &Part) {
        let add = |to: &mut Vec<Id>, node: Id| {
            to.retain(|c| *c != node && tree.handle(*c).is_some());
            to.push(node);
        };
        for e in &part.effects {
            let changes = match &e.body {
                Body::Changes(cs) => cs,
                Body::Transfer(TransferRec::Arrive { carried, .. }) => carried,
                _ => continue,
            };
            for c in changes {
                let Change::Create {
                    node,
                    kind,
                    audience,
                    ..
                } = &c.change
                else {
                    continue;
                };
                if closed.kinds.contains_key(plain(kind.as_str())) {
                    add(&mut self.closed, *node);
                }
                if *audience != Audience::Everyone {
                    add(&mut self.private, *node);
                }
            }
        }
    }

    /// Every node in a container now, at any depth, those [`Closed::hides`], and every one shown to one audience alone,
    /// with all it holds. One that is in two of them is given twice.
    fn inside<'a>(&'a self, tree: &'a Tree) -> impl Iterator<Item = Id> + 'a {
        let mut todo: Vec<Handle> = Vec::new();
        for c in self.closed.iter().filter_map(|c| tree.handle(*c)) {
            todo.extend(tree.children(c).unwrap_or_default());
        }
        todo.extend(self.private.iter().filter_map(|c| tree.handle(*c)));
        std::iter::from_fn(move || {
            let h = todo.pop()?;
            todo.extend(tree.children(h).unwrap_or_default());
            Some(tree.node(h)?.id())
        })
    }
}

/// Whether every id in `words` is one of `ids`.
pub(crate) fn says_only(words: &str, ids: impl Iterator<Item = Id> + Clone) -> bool {
    ids_said(words)
        .iter()
        .all(|(_, scope, n)| (ids.clone()).any(|id| is_said(&id, scope, *n)))
}

/// Whether `id` is one said by its scope's first bytes and its counter ([`ids_said`]).
pub(crate) fn is_said(id: &Id, scope: &[u8], n: u64) -> bool {
    id.counter() == n && id.scope().0.starts_with(scope)
}

/// `words` with each id in them that is of a node `hidden` says is replaced by [`UNSEEN`], or with the word "Soul" before
/// it by [`UNSEEN_SOUL`]; none when they name none.
/// Said by its scope's first byte an id can be more than one node's: hidden when one of them is (closed, never open, on
/// a doubt). An id `given` by the reader itself is said back, hidden or not: that it is replaced would tell its asker
/// that the thing is there, where an id that never was comes back as it is. Only what is in a closed container now, or
/// shown to one audience alone (`containers`), is asked of, and only for words that say an id not given.
pub(crate) fn unsaid(
    tree: &Tree,
    containers: &Containers,
    words: &str,
    given: &[Id],
    hidden: &impl Fn(Id) -> bool,
) -> Option<String> {
    let mut said = ids_said(words);
    said.retain(|(_, scope, n)| !given.iter().any(|id| is_said(id, scope, *n)));
    if said.is_empty() {
        return None;
    }
    let mut unseen = vec![false; said.len()];
    for id in containers.inside(tree) {
        for (gone, (_, scope, n)) in unseen.iter_mut().zip(&said) {
            *gone |= !*gone && is_said(&id, scope, *n) && hidden(id);
        }
    }
    let mut out = words.to_owned();
    for ((at, ..), _) in said.iter().zip(&unseen).rev().filter(|(_, gone)| **gone) {
        out.replace_range(at.clone(), UNSEEN);
    }
    let out = out.replace(&format!("Soul {UNSEEN}"), UNSEEN_SOUL);
    unseen.contains(&true).then_some(out)
}

/// A body's Soul by its `souls:body-of` link; any other id (a Soul, which is no node of the tree) is its own.
fn soul_of(tree: &Tree, id: Id) -> Id {
    if tree.handle(id).is_none() {
        return id;
    }
    tree.links_at(id)
        .iter()
        .find(|e| plain(tree.ty(e).as_str()) == BODY_OF)
        .map_or(id, |e| e.other)
}

/// The most records of askers' past redactions kept, oldest let go first: for a descent that spans versions. A Soul's
/// current redaction keeps its own records, which nothing lets go while it is current.
pub(crate) const MADE_MOST: usize = 4096;

/// One asker's view of the sealed tree with the closed contents it may not see left out: each container that holds
/// some has a record without their hashes, each thing in the open that lists a link to one a record without that link
/// (#9213), and so has each ancestor up to its top, each with its own hash, so the asker's copy checks every record
/// against the hash that named it and never holds a withheld child's hash or id.
#[derive(Default)]
pub(crate) struct Redaction {
    /// Each rewritten node's hash for this asker.
    hashes: BTreeMap<Id, Hash>,
    /// The real hashes of the rewritten records: never served to this asker.
    replaced: BTreeSet<Vec<u8>>,
    /// The rewritten records by their hash.
    records: BTreeMap<Vec<u8>, Arc<Vec<u8>>>,
}

/// What a redaction leaves out, all that it goes by: the things its asker is not told of, each with all it holds, and
/// by node the fields kept from the asker.
type KeptFrom = (BTreeSet<Id>, BTreeMap<Id, Vec<u64>>);

/// The sync thread's side: the closed kinds, who put each thing in, and the records rewritten for askers.
#[derive(Default)]
pub(crate) struct Withhold {
    closed: Closed,
    /// A thing in closed containers, at any depth: by each container above it, the Soul whose entry put it in there,
    /// itself or in what held it.
    put_by: BTreeMap<Id, BTreeMap<Id, Id>>,
    /// The closed containers of the tree at a version, and the nodes of a kind that keeps a field to some.
    containers: Option<(u64, Vec<Id>, Vec<Id>)>,
    /// The nodes whose fields name another, read from the tree when first asked for and followed from then (#9226).
    named: Option<named::Named>,
    /// Each Soul's redaction at a version, until its Soul has gone ([`Withhold::keep`]).
    redactions: BTreeMap<Option<Id>, (u64, Arc<Redaction>)>,
    /// The redactions made at the newest version asked for, by what they leave out: Souls from whom the same is kept
    /// read one (#8109).
    shared: (u64, BTreeMap<KeptFrom, Arc<Redaction>>),
    /// Rewritten records by their hash, as made for any asker (a record with less in it shows no one more), and the
    /// order they were made in.
    made: BTreeMap<Vec<u8>, Arc<Vec<u8>>>,
    made_order: VecDeque<Vec<u8>>,
    /// The records of single fields that did not read, each left out of what every Soul is told, and named once.
    left_out: BTreeSet<Vec<u8>>,
}

impl Withhold {
    pub(crate) fn new(closed: Closed) -> Withhold {
        Withhold {
            closed,
            ..Withhold::default()
        }
    }

    /// The kinds a creator defined in `tree`, the world as the sync copy starts with it: their kept fields.
    pub(crate) fn seed(&mut self, tree: &Tree) {
        learn_tree(&mut self.closed.kept, None, tree);
    }

    /// After `part` applied to `tree`: each node a Soul's entry moved into a closed container is that Soul's, with all
    /// it holds. What another entry of the part moved goes by that entry. One the creator moves about inside is no
    /// Soul's any more, as one another Soul moves is that Soul's; what it holds stays whose it was. The world's moves
    /// change nothing.
    pub(crate) fn applied(&mut self, tree: &Tree, part: &Part) {
        learn_part(&mut self.closed.kept, part);
        if self.closed.is_empty() {
            return;
        }
        if let Some(named) = &mut self.named {
            named.applied(tree, part);
        }
        // Each node moved or made, and whose entry did it. (`went`: a node has another holder only by a transfer, as a
        // `Reparent` keeps it.)
        let mut moved: BTreeMap<Id, Actor> = BTreeMap::new();
        let mut went = false;
        for e in &part.effects {
            let actor = e.envelope.actor;
            match &e.body {
                Body::Transfer(t) => {
                    went = true;
                    if let TransferRec::Leave { node, .. } = t {
                        moved.insert(*node, actor);
                    }
                }
                Body::Changes(cs) => {
                    for c in cs {
                        match &c.change {
                            Change::Reparent { node, .. } | Change::Create { node, .. } => {
                                moved.insert(*node, actor);
                            }
                            Change::Remove { .. } => went = true,
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        let closed = &self.closed;
        if went {
            // A thing no longer in a closed container is forgotten there.
            self.put_by.retain(|n, by| {
                let above = closed.containers_above(tree, *n);
                by.retain(|c, _| above.contains(c));
                !by.is_empty()
            });
        }
        for (&node, actor) in &moved {
            let soul = match *actor {
                Actor::Soul(soul) => soul,
                Actor::Creator(_) => {
                    self.put_by.remove(&node);
                    continue;
                }
                Actor::World => continue,
            };
            for c in closed.containers_above(tree, node) {
                let by = self.put_by.entry(node).or_default();
                if by.insert(c, soul).is_some() {
                    // It was in there already: what it holds was too, or came by an entry of its own.
                    continue;
                }
                let mut todo: Vec<Handle> = tree.handle(node).into_iter().collect();
                while let Some(h) = todo.pop() {
                    for &k in tree.children(h).unwrap_or_default() {
                        let Some(kid) = tree.node(k).map(|n| n.id()) else {
                            continue;
                        };
                        if !moved.contains_key(&kid) {
                            let by = self.put_by.entry(kid).or_default();
                            by.entry(c).or_insert(soul);
                            todo.push(k);
                        }
                    }
                }
            }
        }
    }

    /// Whether `asker` (the gateway's actor key) may not see node `id`. Each closed container above it is asked, from
    /// the nearest up, by its rule and by who put `id` in it: one that keeps it from `asker` is enough.
    pub(crate) fn withheld(&self, tree: &Tree, asker: Option<Actor>, id: Id) -> bool {
        let soul = match asker {
            Some(Actor::Creator(_) | Actor::World) => return false,
            Some(Actor::Soul(s)) => s,
            None => return self.closed.hides(tree, id),
        };
        let put = self.put_by.get(&id);
        let mut at = id;
        while let Some((container, child)) = self.closed.container_of(tree, at) {
            // A body in the container's own place (a Soul hiding inside it, #7375) with what it holds: never withheld
            // from that body's own Soul, whoever's entry handed it in, wherever the container is.
            if soul_of(tree, child) == soul {
                return false;
            }
            // The hider: of what it put in this container, itself or in what held it, not of what that stands on.
            let hider = put.and_then(|by| by.get(&container)) == Some(&soul);
            let rule = self.closed.rule(tree, container);
            let seen = Seen(&self.closed, tree, &[]);
            if !hider && !rule.is_some_and(|r| in_audience(&seen, container, r, soul)) {
                return true;
            }
            at = container;
        }
        false
    }

    /// Whether the record's node (its field 1) is withheld from `asker`: closed, never open, on a doubt, so a record
    /// that does not read, or one of a node no longer in the tree (a past place), is withheld too.
    pub(crate) fn withholds_record(
        &self,
        tree: &Tree,
        asker: Option<Actor>,
        record: &[u8],
    ) -> bool {
        if self.closed.is_empty() && self.closed.keeps_none() {
            return false;
        }
        let (id, chunk, ties, held) = match decode(record).map(|d| d.value) {
            Ok(Value::Map(m)) => {
                // What its links end at, and what its fields name.
                let mut ties = m.get(&9).map(ends_of).unwrap_or_default();
                let mut held = Vec::new();
                if let Some(fields) = m.get(&6) {
                    replica::unnamed::ids(fields, &mut |id| ties.push(id));
                    if let Value::Map(f) = fields {
                        held.extend(f.keys().copied());
                    }
                }
                // A field in blocks: each of its records holds some of it, or names what does. Its rows name no node.
                held.extend(replica::tree::field_of(&m));
                (
                    m.get(&1).and_then(|v| read_id(v).ok()),
                    !m.contains_key(&1) && m.contains_key(&10),
                    ties,
                    held,
                )
            }
            _ => (None, false, Vec::new(), Vec::new()),
        };
        match id {
            // A chunk of a node's children (#6675, `tree::CHUNK`) holds only their hashes: each child is withheld or
            // not when it is asked for, and a closed container's chunks are rewritten for an asker it withholds from
            // (`rewritten`), the real ones never served to it.
            None => !chunk,
            Some(id) if tree.handle(id).is_none() => true,
            // One made before a thing it lists a link to was hidden, asked for since by its hash (#9213), or before
            // one a field of it names was (#9226).
            // Also a record that holds a field its node's kind keeps from this asker: the node's own from before a
            // link of the asker's ended, or a field's held apart. The one made for it without the field is served.
            Some(id) => {
                self.withheld(tree, asker, id)
                    || ties.into_iter().any(|e| self.withheld(tree, asker, e))
                    || (!held.is_empty() && {
                        let kept = self.closed.kept_from(tree, asker, id);
                        held.iter().any(|n| kept.contains(n))
                    })
            }
        }
    }

    /// The closed containers of `tree` at `version`, and the nodes of a kind that keeps a field to some, found once a
    /// version.
    fn containers(&mut self, tree: &Tree, version: u64) -> (Vec<Id>, Vec<Id>) {
        if let Some((v, c, k)) = &self.containers
            && *v == version
        {
            return (c.clone(), k.clone());
        }
        let (mut out, mut keepers) = (Vec::new(), Vec::new());
        let mut todo = vec![tree.root()];
        while let Some(h) = todo.pop() {
            todo.extend(tree.children(h).unwrap_or_default());
            let Some(n) = tree.node(h) else { continue };
            let kind = plain(n.kind().as_str());
            if self.closed.kinds.contains_key(kind) {
                out.push(n.id());
            }
            if self.closed.kept.contains_key(kind) {
                keepers.push(n.id());
            }
        }
        self.containers = Some((version, out.clone(), keepers.clone()));
        (out, keepers)
    }

    /// Makes `asker`'s redaction of `tree` at `version` when it has none, and once a version when `fresh`, reading
    /// records from `records`. Refused when a record it needs does not read: nothing is kept of it then.
    pub(crate) fn prepare(
        &mut self,
        tree: &Tree,
        version: u64,
        asker: Option<Actor>,
        fresh: bool,
        records: &mut dyn FnMut(&[u8]) -> Option<Vec<u8>>,
    ) -> Result<(), Refusal> {
        let Some(reader) = self.reader(asker) else {
            return Ok(());
        };
        let held = self.redactions.get(&reader).map(|(v, _)| *v);
        if held.is_none_or(|v| fresh && v != version) {
            let r = self.redact(tree, version, asker, records)?;
            if let Some((_, old)) = self.redactions.insert(reader, (version, r)) {
                self.keep_past(&old.records);
            }
        }
        Ok(())
    }

    /// `asker`'s redaction as last made ([`Withhold::prepare`]), none for one who has none to be made. Refused, never
    /// none, for one whose redaction is not held.
    pub(crate) fn redaction(&self, asker: Option<Actor>) -> Result<Option<&Redaction>, Refusal> {
        let Some(reader) = self.reader(asker) else {
            return Ok(None);
        };
        match self.redactions.get(&reader) {
            Some((_, r)) => Ok(Some(r.as_ref())),
            None => Err(unread()),
        }
    }

    /// Whether `asker`'s next answer waits for its redaction to be made.
    pub(crate) fn lacks(&self, asker: Option<Actor>) -> bool {
        self.redaction(asker).is_err()
    }

    /// Holds the redactions of the Souls `keeps` names, and nobody's; any other is made again at its Soul's next ask of
    /// any kind.
    pub(crate) fn keep(&mut self, keeps: impl Fn(&Id) -> bool) {
        (self.redactions).retain(|soul, _| soul.as_ref().is_none_or(&keeps));
    }

    /// The records left out since they do not read ([`Withhold::redact`]).
    pub(crate) fn left_out(&self) -> &BTreeSet<Vec<u8>> {
        &self.left_out
    }

    /// How many askers' redactions are held.
    pub(crate) fn held(&self) -> usize {
        self.redactions.len()
    }

    /// Whose redaction `asker` reads: a Soul's own, and nobody's (an asker with no name) the one made for nobody, in
    /// a world that keeps a field to some: its record of a thing is the thing's without the field, never no record.
    /// None for the creator and the world, who are told all, for nobody in a world that keeps no field, and for all in
    /// a world that keeps nothing from anyone.
    fn reader(&self, asker: Option<Actor>) -> Option<Option<Id>> {
        if self.closed.is_empty() && self.closed.keeps_none() {
            return None;
        }
        match asker {
            Some(Actor::Soul(soul)) => Some(Some(soul)),
            None if !self.closed.keeps_none() => Some(None),
            _ => None,
        }
    }

    fn redact(
        &mut self,
        tree: &Tree,
        version: u64,
        asker: Option<Actor>,
        records: &mut dyn FnMut(&[u8]) -> Option<Vec<u8>>,
    ) -> Result<Arc<Redaction>, Refusal> {
        let mut out = Redaction::default();
        // Every record read here is one the tree names. A node's or a chunk's that is not held stops every sync that
        // comes to it, whoever asks, so no redaction is made then. One of a single field is left out ([`unnamed`]).
        let mut missed: BTreeSet<Vec<u8>> = BTreeSet::new();
        let mut left_out: Vec<Vec<u8>> = Vec::new();
        let records: &mut dyn FnMut(&[u8]) -> Option<Vec<u8>> = &mut |h| {
            let r = records(h);
            if r.is_none() {
                missed.insert(h.to_vec());
            }
            r
        };
        // The hashes to leave out, and the nodes whose records change: each container, or thing in one, holding some,
        // and its ancestors that share its audience (whose hashes cover it), by depth.
        let mut gone: BTreeSet<Vec<u8>> = BTreeSet::new();
        let mut changed: BTreeMap<Id, u32> = BTreeMap::new();
        // #9213: the things in the containers the asker is not told of, each with all it holds.
        let mut hidden: Vec<Handle> = Vec::new();
        let (mut holding, keepers) = self.containers(tree, version);
        // And each thing in one that the asker put there: another can have put something on it since.
        if let Some(Actor::Soul(soul)) = asker {
            let put = self
                .put_by
                .iter()
                .filter(|(_, by)| by.values().any(|s| *s == soul));
            holding.extend(
                put.map(|(n, _)| *n)
                    .filter(|n| !self.withheld(tree, asker, *n)),
            );
        }
        for p in holding {
            let Some(ph) = tree.handle(p) else { continue };
            let Some(pn) = tree.node(ph) else { continue };
            let mut any = false;
            for &k in tree.children(ph).unwrap_or_default() {
                let Some(kn) = tree.node(k) else { continue };
                if !self.withheld(tree, asker, kn.id()) {
                    continue;
                }
                hidden.push(k);
                if kn.audience() == pn.audience() {
                    if let Some(h) = kn.sealed() {
                        gone.insert(h.to_bytes());
                    }
                    any = true;
                }
            }
            if any {
                rewrites(tree, p, &mut changed);
            }
        }
        // The nodes that hold a field their kind keeps from the asker: each one's record goes without it.
        let mut unkept: BTreeMap<Id, Vec<u64>> = BTreeMap::new();
        for k in keepers {
            let Some(n) = tree.handle(k).and_then(|h| tree.node(h)) else {
                continue;
            };
            let mut kept = self.closed.kept_from(tree, asker, k);
            kept.retain(|f| n.fields().contains_key(f));
            if !kept.is_empty() {
                unkept.insert(k, kept);
            }
        }
        // Souls from whom the same is kept read one redaction: a busy world is sealed four times a second, and each
        // made its own, the ground's record of megabytes in it (#8109).
        let ids = hidden.iter().filter_map(|h| Some(tree.node(*h)?.id()));
        let unseen: KeptFrom = (ids.collect(), unkept);
        if self.shared.0 != version {
            self.shared = (version, BTreeMap::new());
        }
        if let Some(r) = self.shared.1.get(&unseen) {
            return Ok(Arc::clone(r));
        }
        let (within, untied) = untied(tree, hidden);
        for owner in untied.values() {
            rewrites(tree, *owner, &mut changed);
        }
        // #9226: the nodes in the open one of whose fields names one of them.
        let holders = match within.is_empty() {
            true => BTreeSet::new(),
            false => self
                .named
                .get_or_insert_with(|| named::Named::new(tree))
                .holders(tree, &within),
        };
        for holder in &holders {
            rewrites(tree, *holder, &mut changed);
        }
        for k in unseen.1.keys().filter(|k| !within.contains(k)) {
            rewrites(tree, *k, &mut changed);
        }
        let mut order: Vec<(u32, Id)> = changed.into_iter().map(|(id, d)| (d, id)).collect();
        order.sort_by(|a, b| b.cmp(a));
        let mut new_of: BTreeMap<Vec<u8>, Vec<u8>> = BTreeMap::new();
        for (_, id) in order {
            let Some(old) = tree
                .handle(id)
                .and_then(|h| tree.node(h))
                .and_then(|n| n.sealed())
            else {
                return Err(unread());
            };
            let old = old.to_bytes();
            let Some(Ok(Value::Map(mut m))) = records(&old).map(|b| decode(&b).map(|d| d.value))
            else {
                return Err(unread());
            };
            if let Some(Value::Array(kids)) = m.get(&10) {
                let kids = rewritten(kids, &gone, &new_of, records, &mut out);
                m.insert(10, Value::Array(kids));
            }
            if let Some(Value::Array(links)) = m.get_mut(&9) {
                links.retain(|l| !link_id(l).is_some_and(|l| untied.contains_key(&l)));
            }
            if holders.contains(&id) {
                left_out.extend(unnamed(&mut m, &within, records, &mut out));
            }
            if let Some(kept) = unseen.1.get(&id).filter(|_| !within.contains(&id)) {
                without_kept(&mut m, kept, &mut out);
            }
            let Some((h, bytes)) = hashed(m) else {
                return Err(unread());
            };
            let hb = h.to_bytes();
            out.records.insert(hb.clone(), Arc::new(bytes));
            new_of.insert(old.clone(), hb);
            out.replaced.insert(old);
            out.hashes.insert(id, h);
        }
        for h in left_out {
            missed.remove(&h);
            if self.left_out.insert(h.clone()) {
                let h = to_hex(&h);
                eprintln!("worldd: a field's record does not read, left out for every Soul: {h}");
            }
        }
        if !missed.is_empty() {
            return Err(unread());
        }
        let out = Arc::new(out);
        self.shared.1.insert(unseen, Arc::clone(&out));
        Ok(out)
    }

    /// Keeps a past redaction's records, at most [`MADE_MOST`], oldest let go first.
    fn keep_past(&mut self, records: &BTreeMap<Vec<u8>, Arc<Vec<u8>>>) {
        for (h, b) in records {
            if self.made.insert(h.clone(), Arc::clone(b)).is_none() {
                self.made_order.push_back(h.clone());
            }
        }
        while self.made_order.len() > MADE_MOST {
            if let Some(k) = self.made_order.pop_front() {
                self.made.remove(&k);
            }
        }
    }

    /// A record made for `asker`, by its hash: from its current redaction, which is never let go while current, else
    /// from the past ones kept. One that `asker` may not see now (it lists a link to a thing hidden since, #9213) is
    /// answered empty, as a real one is: its current redaction too can be older than the tree, between a sync's hashes
    /// and the next.
    pub(crate) fn made(&self, tree: &Tree, asker: Option<Actor>, hash: &[u8]) -> Option<Vec<u8>> {
        let past = self
            .redaction(asker)
            .ok()
            .flatten()
            .and_then(|r| r.records.get(hash))
            .or_else(|| self.made.get(hash))?;
        if self.withholds_record(tree, asker, past) {
            return Some(Vec::new());
        }
        Some(past.to_vec())
    }

    /// How many redactions were made at the newest version asked for (tests).
    #[cfg(test)]
    pub(crate) fn made_now(&self) -> usize {
        self.shared.1.len()
    }

    /// `soul` put `thing` in `container` (tests).
    #[cfg(test)]
    pub(crate) fn put_in(&mut self, thing: Id, container: Id, soul: Id) {
        self.put_by
            .entry(thing)
            .or_default()
            .insert(container, soul);
    }

    /// Fills the store of past records with `n` records no asker needs (tests).
    #[cfg(test)]
    pub(crate) fn fill_past(&mut self, n: usize) {
        let filler = (0..n)
            .map(|i| (format!("filler {i}").into_bytes(), Arc::new(vec![0u8])))
            .collect();
        self.keep_past(&filler);
    }
}

/// The refusal of an answer whose asker's redaction is not made: nothing is told, and the asker asks again.
fn unread() -> Refusal {
    Refusal {
        name: "sync-not-sealed",
        detail: "the asker's copy is not made".into(),
    }
}

/// Adds node `id` to the nodes whose records change for an asker, and its ancestors that share its audience (whose
/// hashes cover it), by depth; those above one already there are there too.
fn rewrites(tree: &Tree, id: Id, changed: &mut BTreeMap<Id, u32>) {
    let mut at = tree.handle(id).and_then(|h| tree.node(h));
    while let Some(n) = at {
        if changed.insert(n.id(), n.depth()).is_some() {
            return;
        }
        at = n
            .parent()
            .and_then(|p| tree.node(tree.handle(p)?))
            .filter(|p| p.audience() == n.audience());
    }
}

/// #9213: each link with one end in `hidden` (nodes an asker is not told of, with all they hold) and the node at its
/// other end that lists it, itself not among them: that node's record would name the hidden end. Read from the hidden
/// nodes' own links, so what it costs goes by those, not by the world. With them, the ids of all those nodes.
fn untied(tree: &Tree, hidden: Vec<Handle>) -> (BTreeSet<Id>, BTreeMap<Id, Id>) {
    let (mut within, mut ties) = (BTreeSet::new(), Vec::new());
    let mut todo = hidden;
    while let Some(h) = todo.pop() {
        let Some(n) = tree.node(h) else { continue };
        if !within.insert(n.id()) {
            continue;
        }
        todo.extend(tree.children(h).unwrap_or_default());
        ties.extend(tree.links_of(h).unwrap_or_default().iter().map(|e| e.link));
    }
    let untied = ties
        .into_iter()
        .filter_map(|l| {
            let (_, ends, owner, _) = tree.link(l)?;
            Some((l, ends[usize::from(owner == End::Second)]))
        })
        .filter(|(_, owner)| !within.contains(owner))
        .collect();
    (within, untied)
}

/// #9226: a record's fields (6) without what is `within`, and each field it holds as a record of its own (0: `[[field,
/// hash], ...]`, `tree::BIG_FIELD`) whose value names one the same, its new record kept with the redaction's. Gives
/// the hashes of those that do not read, left out: closed, never open, on a doubt.
fn unnamed(
    m: &mut BTreeMap<u64, Value>,
    within: &BTreeSet<Id>,
    records: &mut dyn FnMut(&[u8]) -> Option<Vec<u8>>,
    out: &mut Redaction,
) -> Vec<Vec<u8>> {
    let mut unread = Vec::new();
    let hidden = |id: Id| within.contains(&id);
    if let Some(Value::Map(fields)) = m.get_mut(&6) {
        *fields = replica::unnamed::fields(fields, &hidden);
    }
    let Some(Value::Array(apart)) = m.remove(&0) else {
        return unread;
    };
    let mut kept = Vec::with_capacity(apart.len());
    for item in apart {
        let held = match &item {
            Value::Array(pair) => match pair.as_slice() {
                [n, Value::Bytes(h)] => Some((n.clone(), h.clone())),
                _ => None,
            },
            _ => None,
        };
        let Some((n, old)) = held else {
            continue;
        };
        let read = records(&old).and_then(|b| decode(&b).ok());
        let Some(Value::Map(mut r)) = read.map(|d| d.value) else {
            // Nor given to one who asks for it by its hash.
            out.replaced.insert(old.clone());
            unread.push(old);
            continue;
        };
        let Some(Value::Map(fields)) = r.get_mut(&6) else {
            // A field of tiles in blocks: its rows hold numbers and bytes alone (`replica::tree::blocks`), and an id is
            // a list, so it names no one and stays as it is.
            if replica::tree::is_index(&r) {
                kept.push(item);
            }
            continue;
        };
        if !fields.values().any(|v| replica::unnamed::names(v, &hidden)) {
            kept.push(item);
            continue;
        }
        *fields = replica::unnamed::fields(fields, &hidden);
        out.replaced.insert(old);
        if fields.is_empty() {
            continue;
        }
        if let Some((h, bytes)) = hashed(r) {
            out.records.insert(h.to_bytes(), Arc::new(bytes));
            kept.push(Value::Array(vec![n, Value::Bytes(h.to_bytes())]));
        }
    }
    if !kept.is_empty() {
        m.insert(0, Value::Array(kept));
    }
    unread
}

/// A record's fields (6) without those `kept` from its asker, and without each of them it holds as a record of its own
/// (0: `[[field, hash], ...]`): that record holds the one field, so it goes whole and is never served to this asker.
fn without_kept(m: &mut BTreeMap<u64, Value>, kept: &[u64], out: &mut Redaction) {
    if let Some(Value::Map(fields)) = m.get_mut(&6) {
        fields.retain(|n, _| !kept.contains(n));
    }
    let Some(Value::Array(apart)) = m.get_mut(&0) else {
        return;
    };
    apart.retain(|item| {
        let Value::Array(pair) = item else {
            return false;
        };
        match pair.as_slice() {
            [Value::Uint(n), Value::Bytes(h)] if kept.contains(n) => {
                out.replaced.insert(h.clone());
                false
            }
            [Value::Uint(_), Value::Bytes(_)] => true,
            // One that does not read is left out: closed, never open, on a doubt.
            _ => false,
        }
    });
    if apart.is_empty() {
        m.remove(&0);
    }
}

/// A rewritten record's bytes and its hash, under its own audience's purpose (its field 5).
fn hashed(m: BTreeMap<u64, Value>) -> Option<(Hash, Vec<u8>)> {
    let public = matches!(m.get(&5), Some(Value::Map(a)) if a.get(&1) == Some(&Value::Uint(1)));
    let bytes = encode(&Value::Map(m)).ok()?;
    let purpose = if public {
        Purpose::StatePublic
    } else {
        Purpose::StatePrivate
    };
    Some((Hash::of(purpose, &bytes), bytes))
}

/// The ends of every link in a record's list of links (field 9: `[link, {2: [end, end], ..}]` each).
fn ends_of(links: &Value) -> Vec<Id> {
    let Value::Array(links) = links else {
        return Vec::new();
    };
    links
        .iter()
        .filter_map(|l| match l {
            Value::Array(pair) => match pair.get(1)? {
                Value::Map(m) => m.get(&2),
                _ => None,
            },
            _ => None,
        })
        .filter_map(|ends| match ends {
            Value::Array(ends) => Some(ends.iter().filter_map(|e| read_id(e).ok())),
            _ => None,
        })
        .flatten()
        .collect()
}

/// The link's id in an item of a record's list of links (field 9: `[link, value]`).
fn link_id(item: &Value) -> Option<Id> {
    match item {
        Value::Array(pair) => read_id(pair.first()?).ok(),
        _ => None,
    }
}

/// A record's child list (field 10) for a redaction: each withheld hash left out, each rewritten one named by its new
/// hash. A list of chunks (#6675: `{5: audience, 10: [hash, ...]}`, no id) has each chunk that holds either rewritten
/// the same way, its new record kept with the redaction's. A list is all chunks or none: its first record tells which.
fn rewritten(
    list: &[Value],
    gone: &BTreeSet<Vec<u8>>,
    new_of: &BTreeMap<Vec<u8>, Vec<u8>>,
    records: &mut dyn FnMut(&[u8]) -> Option<Vec<u8>>,
    out: &mut Redaction,
) -> Vec<Value> {
    let chunks = match list.first() {
        Some(Value::Bytes(b)) if !gone.contains(b) && !new_of.contains_key(b) => {
            chunk_of(records, b).is_some()
        }
        _ => false,
    };
    if !chunks {
        return list
            .iter()
            .filter_map(|k| match k {
                Value::Bytes(b) if gone.contains(b) => None,
                Value::Bytes(b) => Some(Value::Bytes(new_of.get(b).unwrap_or(b).clone())),
                other => Some(other.clone()),
            })
            .collect();
    }
    let mut kept = Vec::with_capacity(list.len());
    for k in list {
        let chunk = match k {
            Value::Bytes(b) => chunk_of(records, b).map(|m| (b, m)),
            _ => None,
        };
        let Some((b, mut m)) = chunk else {
            kept.push(k.clone());
            continue;
        };
        let Some(Value::Array(inner)) = m.get(&10) else {
            kept.push(k.clone());
            continue;
        };
        let inner_new = rewritten(inner, gone, new_of, records, out);
        if &inner_new == inner {
            kept.push(k.clone());
            continue;
        }
        m.insert(10, Value::Array(inner_new));
        let Some((h, bytes)) = hashed(m) else {
            kept.push(k.clone());
            continue;
        };
        let hb = h.to_bytes();
        out.records.insert(hb.clone(), Arc::new(bytes));
        out.replaced.insert(b.clone());
        kept.push(Value::Bytes(hb));
    }
    kept
}

/// The chunk record (no id) `hash` names, decoded; none for a node's record or one not held.
fn chunk_of(
    records: &mut dyn FnMut(&[u8]) -> Option<Vec<u8>>,
    hash: &[u8],
) -> Option<BTreeMap<u64, Value>> {
    match decode(&records(hash)?).ok()?.value {
        Value::Map(m) if !m.contains_key(&1) => Some(m),
        _ => None,
    }
}

impl Redaction {
    /// The node's hash for this asker, where its record was rewritten.
    pub(crate) fn hash(&self, id: Id) -> Option<Hash> {
        self.hashes.get(&id).copied()
    }

    /// Whether `hash` is the real hash of a record rewritten for this asker.
    pub(crate) fn replaced(&self, hash: &[u8]) -> bool {
        self.replaced.contains(hash)
    }
}

/// The actor a gateway's key names (`gatewayd::token::actor_key`): `{1: 1, 2: soul}`, `{1: 2, 2: creator}` or
/// `{1: 3}`.
pub(crate) fn actor_of_key(key: &Value) -> Option<Actor> {
    let Value::Bytes(b) = key else { return None };
    let Value::Map(m) = decode(b).ok()?.value else {
        return None;
    };
    match m.get(&1)? {
        Value::Uint(1) => Some(Actor::Soul(read_id(m.get(&2)?).ok()?)),
        Value::Uint(2) => Some(Actor::Creator(read_id(m.get(&2)?).ok()?)),
        Value::Uint(3) => Some(Actor::World),
        _ => None,
    }
}

/// What the view tier's hub needs to keep a hiding place's contents to their audience in its streams (#3915): which
/// nodes are closed containers, and each node's parent, from the world as built and then the log. A node is in a
/// closed container when one is above it, at any depth (#7471): a thing a hidden Soul holds, a bag's contents put in a
/// stump. What leaves one, with everything under it, is seen as usual again. The same rule as the sync copy's and the
/// public state's ([`Closed::hidden`]).
#[derive(Default)]
pub struct Inside {
    /// The closed kinds, and the closed containers there are, each with its audience rule.
    kinds: BTreeMap<String, Rule>,
    containers: BTreeMap<Id, Rule>,
    /// Each node's parent, and each parent's children (for a removal's subtree), as the log has them: the frame of a
    /// create's pose, and of a transfer's leave (a reparent keeps its parent).
    parent: BTreeMap<Id, Id>,
    children: BTreeMap<Id, BTreeSet<Id>>,
    /// Each transfer in flight, the node it moves and the parent it left: its arrival is kept to the same readers when
    /// it lands in a closed container, a returned one goes back where it was, and a settled one is gone from here.
    transfers: BTreeMap<Id, (Id, Option<Id>)>,
    /// Each link made with an end in a closed container, in the world as built or by the log, and its ends: nobody
    /// standing by was told of it, so its ending is kept as its making was while an end is still inside (#8938). Once
    /// its ends are in the open the public's state has it, and its ending is told as any link's.
    /// One goes from here with a removed end. One whose end settles in another zone stays until it is ended, if ever.
    unseen: BTreeMap<Id, [Id; 2]>,
    /// The links a container's audience is read from (#8937), as the tree holds them: each link with an end at a
    /// closed container, and each `souls:body-of` link, with its plain type and its ends; and the same by end. One
    /// ends with its `Unlink`, or with either end removed or settled in another zone.
    links: BTreeMap<Id, (String, [Id; 2])>,
    links_at: BTreeMap<Id, BTreeSet<Id>>,
    /// The fields each kind keeps to some ([`Closed::of`]), and each node there is of such a kind, with its plain kind:
    /// the links at one are kept above, as a closed container's are, to tell who is told a field it writes.
    kept: Kept,
    keepers: BTreeMap<Id, String>,
    /// The plain names of the kinds a creator defined in the world ([`learn`]).
    defined: BTreeSet<String>,
}

/// The rule's facts as the log's reader has followed them. A body with two Souls by its links is nobody's: closed,
/// never open, on a doubt; so is a body in flight (#8962).
impl Facts for Inside {
    fn above(&self, id: Id) -> Option<Id> {
        self.parent.get(&id).copied()
    }

    fn rule(&self, id: Id) -> Option<&Rule> {
        self.containers.get(&id)
    }

    fn linked(&self, container: Id, ty: &str, soul: Id) -> bool {
        self.far_ends(container, ty)
            .any(|other| self.soul_of(other) == soul)
    }

    fn soul_of(&self, id: Id) -> Id {
        // A body in flight, or under one, is no node of the tree until it lands, and the link naming its Soul left with
        // it: nobody's, as the tree has it (#8962). An opener whose body is handed to another zone sees in no more.
        if !self.parent.contains_key(&id) || self.in_flight(id) {
            return id;
        }
        let mut souls = self.far_ends(id, BODY_OF);
        match (souls.next(), souls.next()) {
            (Some(soul), None) => soul,
            _ => id,
        }
    }
}

impl Inside {
    pub fn new(closed: &Closed) -> Inside {
        Inside {
            kinds: closed.kinds.clone(),
            kept: closed.kept.clone(),
            ..Inside::default()
        }
    }

    /// The far ends of the links of plain type `ty` kept at `end`, each link's once.
    fn far_ends<'a>(&'a self, end: Id, ty: &'a str) -> impl Iterator<Item = Id> + 'a {
        let links = self.links_at.get(&end).into_iter().flatten();
        links
            .filter_map(|l| self.links.get(l))
            .filter(move |(t, _)| t == ty)
            .map(move |(_, ends)| ends[usize::from(ends[0] == end)])
    }

    /// Keeps a link the audience rule may read: one at a closed container, or one that names a body's Soul.
    fn link(&mut self, link: Id, ty: &str, ends: [Id; 2]) {
        let ty = plain(ty);
        let read = |n: &Id| self.containers.contains_key(n) || self.keepers.contains_key(n);
        if ty != BODY_OF && !ends.iter().any(read) {
            return;
        }
        self.unlink(link);
        self.links.insert(link, (ty.to_owned(), ends));
        for end in ends {
            self.links_at.entry(end).or_default().insert(link);
        }
    }

    fn unlink(&mut self, link: Id) {
        let Some((_, ends)) = self.links.remove(&link) else {
            return;
        };
        for end in ends {
            if let Some(at) = self.links_at.get_mut(&end) {
                at.remove(&link);
                if at.is_empty() {
                    self.links_at.remove(&end);
                }
            }
        }
    }

    /// Whether `node` is in a closed container that keeps it from the Soul of body `body`: [`Closed::hides_from`]'s
    /// rule, asked of the log as followed so far (#8937). A node in the open is hidden from nobody.
    #[cfg(test)]
    fn hides_from(&self, node: Id, body: Id) -> bool {
        hides_from(self, node, body)
    }

    /// Whether `node` is in a closed container, and every closed container above it shows what it holds to `soul`: who
    /// besides its speaker is sent a line said from inside (#8937). The rule's audience alone, as
    /// [`Closed::hides_from`] has it: the one who put a thing in and the world's creator are the sync thread's to
    /// know, and are not counted here.
    pub fn shows_to(&self, node: Id, soul: Id) -> bool {
        self.hides(node)
            && self
                .above(node)
                .is_some_and(|up| !keeps_from(self, up, soul))
    }

    /// Whether `node` is in a transfer's flight, or under the node that is: left, and not yet arrived, settled or
    /// returned. Up to [`MOST_ABOVE`] nodes from `node` are asked.
    fn in_flight(&self, node: Id) -> bool {
        if self.transfers.is_empty() {
            return false;
        }
        std::iter::successors(Some(node), |id| self.parent.get(id).copied())
            .take(MOST_ABOVE)
            .any(|at| self.transfers.values().any(|(n, _)| *n == at))
    }

    /// How many nodes are between `node` (counted) and the closed container above it; `None` when none is, or none
    /// within [`MOST_ABOVE`] nodes.
    fn depth(&self, node: Id) -> Option<usize> {
        let mut at = node;
        for n in 1..=MOST_ABOVE {
            let p = *self.parent.get(&at)?;
            if self.containers.contains_key(&p) {
                return Some(n);
            }
            at = p;
        }
        None
    }

    /// Whether `node` is in a closed container now, at any depth: hidden from a Soul standing by, as [`Closed::hides`].
    pub fn hides(&self, node: Id) -> bool {
        self.depth(node).is_some()
    }

    /// Adds `node` and each node above it below the closed container that holds it, nearest first, to `about`;
    /// whether a closed container is above it. Nothing is gathered for a node in the open.
    fn under(&self, node: Id, about: &mut Vec<Id>) -> bool {
        let Some(n) = self.depth(node) else {
            return false;
        };
        let mut at = node;
        about.push(at);
        for _ in 1..n {
            at = self.parent[&at];
            about.push(at);
        }
        true
    }

    fn set_parent(&mut self, node: Id, parent: Option<Id>) {
        if let Some(old) = self.parent.remove(&node)
            && let Some(c) = self.children.get_mut(&old)
        {
            c.remove(&node);
            if c.is_empty() {
                self.children.remove(&old);
            }
        }
        if let Some(p) = parent {
            self.parent.insert(node, p);
            self.children.entry(p).or_default().insert(node);
        }
    }

    /// Lets go of `node` and everything under it: the nodes let go.
    fn forget(&mut self, node: Id) -> BTreeSet<Id> {
        let mut todo = vec![node];
        let mut gone = BTreeSet::new();
        while let Some(n) = todo.pop() {
            gone.insert(n);
            todo.extend(self.children.remove(&n).into_iter().flatten());
            if let Some(p) = self.parent.remove(&n)
                && let Some(c) = self.children.get_mut(&p)
            {
                c.remove(&n);
                if c.is_empty() {
                    self.children.remove(&p);
                }
            }
            self.containers.remove(&n);
            self.keepers.remove(&n);
            // Its links go with it, as the tree ends a removed node's; a body settled elsewhere is no Soul's here.
            for l in self.links_at.get(&n).cloned().into_iter().flatten() {
                self.unlink(l);
            }
        }
        gone
    }

    /// The closed containers of a world as built, and every node's parent.
    pub fn seed(&mut self, tree: &Tree) {
        learn_tree(&mut self.kept, Some(&mut self.defined), tree);
        if self.kinds.is_empty() && self.kept.is_empty() && self.defined.is_empty() {
            return;
        }
        let mut todo = vec![tree.root()];
        while let Some(h) = todo.pop() {
            let Some(n) = tree.node(h) else { continue };
            if let Some(rule) = self.kinds.get(plain(n.kind().as_str())) {
                self.containers.insert(n.id(), rule.clone());
            }
            self.keeper(n.id(), n.kind().as_str());
            for &c in tree.children(h).unwrap_or_default() {
                if let Some(child) = tree.node(c) {
                    self.set_parent(child.id(), Some(n.id()));
                }
                todo.push(c);
            }
        }
        // The links the audience rule reads, as the world was built: every node's are offered, and `link` keeps those
        // at a closed container and those that name a body's Soul.
        for node in self.parent.keys().copied().collect::<Vec<Id>>() {
            for e in tree.links_at(node) {
                self.link(e.link, tree.ty(e).as_str(), [node, e.other]);
            }
        }
        // The links at what is inside as the world was built: the public's copy began without them.
        let hidden = self.parent.keys().copied().filter(|n| self.hides(*n));
        for node in hidden.collect::<Vec<Id>>() {
            for e in tree.links_at(node) {
                self.unseen.insert(e.link, [node, e.other]);
            }
        }
    }

    /// Follows one entry of the log: whether it puts a thing into a closed container, touches one in it, links to one
    /// or is at one, so that only its actor is sent it.
    pub fn apply(&mut self, e: &replica::effects::Effect) -> bool {
        self.apply_about(e).is_some()
    }

    /// [`Inside::apply`], naming the nodes in a closed container the entry moves or touches, each with the nodes above
    /// it below the container (`None`: none). A body among them is its own Soul's to be told of as well as the actor's
    /// (#7375): the world's hand-off of a Soul's body into a closed thing's place is the world's entry, not the Soul's,
    /// and a thing it holds there is kept to the same readers as the body (#7471).
    pub fn apply_about(&mut self, e: &replica::effects::Effect) -> Option<Vec<Id>> {
        learn_entry(&mut self.kept, Some(&mut self.defined), e);
        if self.kinds.is_empty() && self.kept.is_empty() && self.defined.is_empty() {
            return None;
        }
        let mut about = Vec::new();
        let mut hit = false;
        match &e.body {
            Body::Changes(cs) => {
                for c in cs {
                    hit |= self.change(&c.change, &mut about);
                }
            }
            Body::Transfer(TransferRec::Leave {
                transfer,
                node,
                pose,
                ..
            }) => {
                // Into a closed container: kept to the same readers. Taken out, with what it holds: from here on it is
                // seen as usual, unless it comes back (a return).
                let from = self.parent.get(node).copied();
                self.set_parent(*node, Some(pose.frame.node));
                self.transfers.insert(*transfer, (*node, from));
                hit |= self.under(*node, &mut about);
            }
            Body::Transfer(TransferRec::Arrive { transfer, carried }) => {
                // From this log's leave, or from another zone with its subtree as creates (root first).
                if let Some((node, _)) = self.transfers.remove(transfer) {
                    hit |= self.under(node, &mut about);
                }
                for c in carried {
                    hit |= self.change(&c.change, &mut about);
                }
            }
            Body::Transfer(TransferRec::Settle { transfer }) => {
                // The other zone has it: the subtree is gone from here.
                if let Some((node, _)) = self.transfers.remove(transfer) {
                    hit |= self.under(node, &mut about);
                    let _ = self.forget(node);
                }
            }
            Body::Transfer(TransferRec::Return { transfer, .. }) => {
                // The arrive was refused: the subtree is back where it was, in a closed container if it left one.
                if let Some((node, from)) = self.transfers.remove(transfer) {
                    self.set_parent(node, from);
                    hit |= self.under(node, &mut about);
                }
            }
            _ => {}
        }
        // An entry at a thing inside (an event said there, a timer of its own) is about it too, as the history's rule
        // has it (#8861): it tells that something happened there, and to what.
        if !hit {
            hit = self.under(e.envelope.node, &mut about);
        }
        hit.then_some(about)
    }

    /// The nodes in a closed container that the values and events of `e`, an entry just followed, name, those it is
    /// `about` ([`Inside::apply_about`]) left out: who is not told of one is sent the entry without it (#9226,
    /// [`Inside::told`]).
    pub fn named(&self, e: &replica::effects::Effect, about: &[Id]) -> BTreeSet<Id> {
        let mut out = BTreeSet::new();
        if !self.containers.is_empty() {
            replica::unnamed::entry_ids(e, &mut |id| {
                if !about.contains(&id) && self.hides(id) {
                    out.insert(id);
                }
            });
        }
        out
    }

    /// Entry `e`, which names `named` ([`Inside::named`]), as `soul` is told it, or with none as everyone else is:
    /// without those kept from it. None when nothing of it is left. A Soul is told of its own body and what that holds,
    /// and of what every closed container above shows it ([`Inside::shows_to`]).
    pub fn told(
        &self,
        e: &replica::effects::Effect,
        named: &BTreeSet<Id>,
        soul: Option<Id>,
    ) -> Option<replica::effects::Effect> {
        let own = |id: Id, soul: Id| {
            std::iter::successors(Some(id), |id| self.parent.get(id).copied())
                .take(MOST_ABOVE)
                .any(|n| self.soul_of(n) == soul)
        };
        let shown = |id: Id| soul.is_some_and(|s| own(id, s) || self.shows_to(id, s));
        replica::unnamed::entry(e, &|id| named.contains(&id) && !shown(id))
    }

    /// Notes `node` when its kind keeps a field to some, or is one a creator defined in the world: a later revision
    /// of it may keep one, and the things made before it are then cut as those made after.
    fn keeper(&mut self, node: Id, kind: &str) {
        let kind = plain(kind);
        if self.kept.contains_key(kind) || self.defined.contains(kind) {
            self.keepers.insert(node, kind.to_owned());
        }
    }

    /// Whether no kind keeps a field to some, a creator's own kinds counted.
    pub fn keeps_none(&self) -> bool {
        self.kept.is_empty()
    }

    /// `fields`, a node's of kind `kind`, as nobody is told them (the public): without each its kind keeps to some.
    pub fn unkept(&self, kind: &str, fields: &mut BTreeMap<u64, Value>) {
        if let Some(kept) = self.kept.get(plain(kind)) {
            fields.retain(|n, _| !kept.contains_key(n));
        }
    }

    /// Who is told field `field` of `node`, when its kind keeps it to some: the rule, read at the node itself.
    fn kept_rule(&self, node: Id, field: u64) -> Option<&Rule> {
        self.kept.get(self.keepers.get(&node)?)?.get(&field)
    }

    /// Whether `e`, an entry just followed, writes a field its node's kind keeps to some.
    pub fn writes_kept(&self, e: &replica::effects::Effect) -> bool {
        if self.keepers.is_empty() {
            return false;
        }
        let mut any = false;
        replica::unnamed::entry_writes(e, &mut |node, field| {
            any |= self.kept_rule(node, field).is_some();
        });
        any
    }

    /// The Souls told a kept field `e` writes ([`Inside::writes_kept`]): those at the far end of its rule's link at
    /// the node now, a body there counted as its Soul. The world's creator is the sync thread's to know.
    pub fn kept_told(&self, e: &replica::effects::Effect) -> BTreeSet<Id> {
        let mut out = BTreeSet::new();
        replica::unnamed::entry_writes(e, &mut |node, field| {
            let ty = match self.kept_rule(node, field) {
                Some(Rule::Owner) => OWNS,
                Some(Rule::Linked(l)) => l.as_str(),
                Some(Rule::Creator) | None => return,
            };
            out.extend(self.far_ends(node, ty).map(|other| self.soul_of(other)));
        });
        out
    }

    /// Entry `e` as `soul` is told it, or with none as everyone else and the public are: without each field it writes
    /// that its node's kind keeps from that reader. None when nothing of it is left.
    pub fn told_kept(
        &self,
        e: &replica::effects::Effect,
        soul: Option<Id>,
    ) -> Option<replica::effects::Effect> {
        replica::unnamed::entry_unkept(e, &|node, field| {
            self.kept_rule(node, field)
                .is_some_and(|rule| !soul.is_some_and(|s| in_audience(self, node, rule, s)))
        })
    }

    /// Follows one change: whether it touches a node in a closed container, whose chain it adds to `about`.
    fn change(&mut self, c: &Change, about: &mut Vec<Id>) -> bool {
        match c {
            Change::Create {
                node, kind, pose, ..
            } => {
                if let Some(rule) = self.kinds.get(plain(kind.as_str())) {
                    self.containers.insert(*node, rule.clone());
                }
                self.keeper(*node, kind.as_str());
                self.set_parent(*node, Some(pose.frame.node));
                self.under(*node, about)
            }
            Change::Remove { node } => {
                let hit = self.under(*node, about);
                let gone = self.forget(*node);
                if !self.unseen.is_empty() {
                    let left = |ends: &[Id; 2]| !ends.iter().any(|n| gone.contains(n));
                    self.unseen.retain(|_, ends| left(ends));
                }
                hit
            }
            Change::Reparent { node, .. }
            | Change::Set { node, .. }
            | Change::Rows { node, .. } => self.under(*node, about),
            Change::Motion(m) => self.under(m.node, about),
            // A link with an end inside names that end (#8861).
            Change::Link { link, ty, ends, .. } => {
                self.link(*link, ty.as_str(), *ends);
                let hit = ends
                    .iter()
                    .fold(false, |hit, n| self.under(*n, about) | hit);
                if hit {
                    self.unseen.insert(*link, *ends);
                }
                hit
            }
            // The end of a link nobody was told of names the link, which is all it says: kept as its making was, and
            // about whichever of its ends is still inside (#8938).
            Change::Unlink { link } => {
                self.unlink(*link);
                let ends = self.unseen.remove(link);
                let ends = ends.iter().flatten();
                ends.fold(false, |hit, n| self.under(*n, about) | hit)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::effects::{
        Cause, ChangeRec, Effect, Envelope, FIXTURE_HEADER, FIXTURES, Header, Rest, fixture_bytes,
    };
    use replica::encode::Name;
    use replica::ids::Scope;
    use replica::pose::{Frame, HandOff, Owner, Pose, Quat, Support, Vec3};
    use replica::world_model::{Audience, End, show};

    /// The fixture's generic container, made closed here: any enclosed place a body may stand in (a wardrobe, a tent).
    const BOX: &str =
        "souls:crate@122090fbc4c3f786f2765b16b6014480381b4618c4ff6a429d4873ef92cf68440426";
    const BODY: &str =
        "souls:body@1220ee1ad75a34f067112ef6d2a095fe5bd3e121a75611a1a95ba85198efcb131cb2";
    const THING: &str =
        "souls:key@1220781d89e0ae5ff74f79e61f020201f2128268af10ffa77355868f6c8497442ae1";

    fn header() -> Header {
        Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap()
    }

    fn pose(frame: Id, slot: Option<u64>) -> Pose {
        Pose {
            frame: Frame { node: frame, slot },
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: match slot {
                Some(_) => Support::Slot,
                None => Support::Surface {
                    surface: frame,
                    height: 0,
                },
            },
        }
    }

    fn entry(node: Id, body: Body) -> Effect {
        Effect {
            envelope: Envelope {
                sequence: 0,
                at: 0,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node,
            },
            body,
            events: None,
            rest: Rest::new(),
        }
    }

    fn changes(node: Id, cs: Vec<Change>) -> Effect {
        entry(
            node,
            Body::Changes(
                cs.into_iter()
                    .map(|change| ChangeRec {
                        change,
                        rest: Rest::new(),
                    })
                    .collect(),
            ),
        )
    }

    /// A part of `effects` numbered on from `first`.
    fn part(h: &Header, first: u64, effects: Vec<Effect>) -> Part {
        let mut effects = effects;
        for (i, e) in effects.iter_mut().enumerate() {
            e.envelope.sequence = first + i as u64;
        }
        let v = Value::Map(
            [
                (1, Value::Bytes(h.hash().to_bytes())),
                (
                    2,
                    Value::Array(effects.iter().map(Effect::to_value).collect()),
                ),
            ]
            .into(),
        );
        Part::read(&encode(&v).unwrap()).unwrap()
    }

    #[test]
    /// #7375: a body in a closed thing's place, handed in by the world (not by its Soul), is withheld from every other
    /// Soul and the public, never from its own Soul; a thing in the same container stays withheld from that Soul. The
    /// view tier's rule names the body, so its own Soul is told of the hand-off as well.
    fn a_body_hidden_in_a_closed_place_is_withheld_from_all_but_its_own_soul() {
        let h = header();
        let root = h
            .kinds
            .iter()
            .find(|k| k.as_str().starts_with("souls:place@"))
            .unwrap()
            .clone();
        let mut tree = Tree::start(h.zone, root);
        let base = Part::read(
            &fixture_bytes(FIXTURES.iter().find(|(n, _)| *n == "0-base").unwrap().1).unwrap(),
        )
        .unwrap();
        tree.apply(&h, &base).unwrap();
        let id = |n: u64| Id::new(h.zone.scope(), 7_375_000 + n).unwrap();
        let (place, body, thing, link) = (id(1), id(2), id(3), id(4));
        let to_thing = id(6);
        let (hider, seeker) = (
            Id::new(Scope([9; 16]), 1).unwrap(),
            Id::new(Scope([9; 16]), 2).unwrap(),
        );
        let create = |node, kind: &str, pose| Change::Create {
            node,
            kind: Name::new(kind).unwrap(),
            pose,
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        };
        let zone = h.zone;
        tree.apply(
            &h,
            &part(
                &h,
                tree.next(),
                vec![changes(
                    zone,
                    vec![
                        create(place, BOX, pose(zone, None)),
                        create(body, BODY, pose(zone, None)),
                        create(thing, THING, pose(place, Some(1))),
                        Change::Link {
                            link,
                            ty: Name::new("souls:body-of").unwrap(),
                            ends: [body, hider],
                            owner: End::First,
                            audience: Audience::Everyone,
                        },
                        Change::Link {
                            link: to_thing,
                            ty: Name::new("souls:owns").unwrap(),
                            ends: [zone, thing],
                            owner: End::First,
                            audience: Audience::Everyone,
                        },
                    ],
                )],
            ),
        )
        .unwrap();
        let entry_json = replica::rules::json::parse(
            r#"{"closed": {"audience": {"rule": "creator"}, "fields": []}}"#,
        )
        .unwrap();
        let closed = Closed::of(&[("souls:crate".to_owned(), entry_json)]);
        let mut inside = Inside::new(&closed);
        inside.seed(&tree);
        let w = Withhold::new(closed.clone());
        let soul = |s| Some(Actor::Soul(s));
        assert!(
            !w.withheld(&tree, soul(seeker), body),
            "a body standing free is seen"
        );
        // #9480: whether a step done on `on`, given `with`, names what is kept from the Soul.
        let named = |tree: &Tree, on: Id, with: Id, s: Id| {
            let name = |n: &str| Name::new(n).unwrap();
            let args = BTreeMap::from([(name("to"), replica::intents::StepArg::Thing(with))]);
            let (act, this) = (name("give"), on);
            let step = replica::intents::NextStep::Act { act, this, args };
            closed.step_names_hidden(tree, &step, s)
        };
        assert!(!named(&tree, place, body, seeker), "one standing free");
        // #9344: who an answer names, and to whom: in the open, to all.
        let told = |tree: &Tree, to| closed.tells_of(tree, body, to);
        assert!(
            told(&tree, Some(seeker)) && told(&tree, None),
            "in the open"
        );
        for (access, says) in [(2, "private to its Soul"), (1, "public")] {
            let mut marked = tree.frozen();
            let set = |field, to| Change::Set {
                node: body,
                field,
                to,
                by: None,
            };
            let marks = vec![
                set(replica::who_may::F_OWNER, hider.to_value()),
                set(replica::who_may::F_ACCESS, Value::Uint(access)),
            ];
            let at = marked.next();
            marked
                .apply(&h, &part(&h, at, vec![changes(body, marks)]))
                .unwrap();
            assert!(told(&marked, Some(seeker)), "{says}: a mark hides nobody");
            assert_eq!(told(&marked, None), access == 1, "{says}, to all");
            assert!(told(&marked, Some(hider)), "{says}, to itself");
        }
        // One whose audience is its own Soul's.
        let mut apart = tree.frozen();
        let lone = id(7);
        let mut made = create(lone, BODY, pose(zone, None));
        if let Change::Create { audience, .. } = &mut made {
            *audience = Audience::Of(hider);
        }
        let mut own = changes(zone, vec![made]);
        own.envelope.audience = Audience::Of(hider);
        let at = apart.next();
        apart.apply(&h, &part(&h, at, vec![own])).unwrap();
        for (to, says) in [(Some(hider), true), (Some(seeker), false), (None, false)] {
            assert_eq!(closed.tells_of(&apart, lone, to), says, "{to:?}");
        }
        // The world's hand-off of the body into the box's place: a leave and an arrive, the world's entries.
        let transfer = id(5);
        let leave = entry(
            body,
            Body::Transfer(TransferRec::Leave {
                transfer,
                node: body,
                lineage: h.lineage,
                zone,
                pose: pose(place, Some(2)),
            }),
        );
        let arrive = entry(
            place,
            Body::Transfer(TransferRec::Arrive {
                transfer,
                carried: Vec::new(),
            }),
        );
        assert_eq!(inside.apply_about(&leave), Some(vec![body]));
        // #8938: a link to a thing inside as the world was built was never told, and neither is its end.
        let ended = changes(zone, vec![Change::Unlink { link: to_thing }]);
        assert_eq!(inside.apply_about(&ended), Some(vec![thing]));
        assert_eq!(inside.apply_about(&ended), None, "let go of");
        assert_eq!(
            inside.apply_about(&arrive),
            Some(vec![body]),
            "the arrive names the body its leave moved"
        );
        let first = tree.next();
        tree.apply(&h, &part(&h, first, vec![leave, arrive]))
            .unwrap();
        let in_place = tree.node(tree.handle(body).unwrap()).unwrap().parent();
        assert_eq!(
            in_place,
            Some(place),
            "the body is the closed thing's child"
        );
        assert!(closed.hides(&tree, body), "kept from the public");
        assert!(!told(&tree, Some(seeker)) && !told(&tree, None), "#9344");
        assert!(told(&tree, Some(hider)), "#9344: its own body is");
        for (on, with) in [(place, body), (body, place), (place, thing)] {
            assert!(named(&tree, on, with, seeker), "#9480: never named");
        }
        assert!(!named(&tree, place, body, hider), "its own body is");
        assert!(named(&tree, body, thing, hider), "what the box holds not");
        assert!(w.withheld(&tree, None, body), "kept from nobody's ask");
        assert!(
            w.withheld(&tree, soul(seeker), body),
            "kept from another Soul"
        );
        assert!(
            !w.withheld(&tree, soul(hider), body),
            "never from its own Soul"
        );
        assert!(
            w.withheld(&tree, soul(hider), thing),
            "what else the box holds stays the box's audience's"
        );
        let motion = changes(
            body,
            vec![Change::Motion(HandOff {
                node: body,
                at: 0,
                from: Owner::Mover,
                to: Owner::Mover,
                pose: pose(place, Some(2)),
                linear: Vec3::ZERO,
                angular: Vec3::ZERO,
            })],
        );
        assert_eq!(inside.apply_about(&motion), Some(vec![body]));
        let elsewhere = changes(zone, vec![Change::Unlink { link: id(99) }]);
        assert_eq!(
            inside.apply_about(&elsewhere),
            None,
            "nothing hidden touched"
        );
    }

    #[test]
    /// #7471: a subtree that arrives from another zone into a closed container (its creates carried) is hidden at any
    /// depth; one that leaves for another zone and settles there is let go of, with everything under it.
    fn an_arrival_from_another_zone_is_hidden_and_a_settled_one_let_go() {
        let id = |n| Id::new(Scope([0x71; 16]), n).unwrap();
        let (room, crate_, bag, ring) = (id(1), id(2), id(3), id(4));
        let entry_json = replica::rules::json::parse(
            r#"{"closed": {"audience": {"rule": "creator"}, "fields": []}}"#,
        )
        .unwrap();
        let mut inside = Inside::new(&Closed::of(&[("souls:crate".to_owned(), entry_json)]));
        let create = |node: Id, kind: &str, parent: Id| ChangeRec {
            change: Change::Create {
                node,
                kind: Name::new(kind).unwrap(),
                pose: pose(parent, None),
                audience: Audience::Everyone,
                fields: BTreeMap::new(),
            },
            rest: Rest::new(),
        };
        assert_eq!(
            inside.apply_about(&changes(room, vec![create(crate_, BOX, room).change])),
            None
        );
        let arrive = entry(
            crate_,
            Body::Transfer(TransferRec::Arrive {
                transfer: id(9),
                carried: vec![create(bag, THING, crate_), create(ring, THING, bag)],
            }),
        );
        assert_eq!(inside.apply_about(&arrive), Some(vec![bag, ring, bag]));
        let set = |node| {
            changes(
                node,
                vec![Change::Set {
                    node,
                    field: 40,
                    to: Value::Uint(1),
                    by: None,
                }],
            )
        };
        assert_eq!(inside.apply_about(&set(ring)), Some(vec![ring, bag]));
        // The bag leaves for another zone and settles there: nothing of it is kept.
        let h = header();
        let leave = entry(
            bag,
            Body::Transfer(TransferRec::Leave {
                transfer: id(10),
                node: bag,
                lineage: h.lineage,
                zone: id(50),
                pose: pose(id(51), None),
            }),
        );
        assert_eq!(inside.apply_about(&leave), None, "taken out: seen as usual");
        let settle = entry(
            bag,
            Body::Transfer(TransferRec::Settle { transfer: id(10) }),
        );
        assert_eq!(inside.apply_about(&settle), None);
        assert!(!inside.parent.contains_key(&bag) && !inside.parent.contains_key(&ring));
        assert!(!inside.children.contains_key(&bag) && !inside.children.contains_key(&id(51)));
        assert!(inside.transfers.is_empty());
    }

    #[test]
    /// #8861: an entry that changes nothing inside, but is at a thing inside (an event said there) or links to one, is
    /// about that thing; one at the container itself or linking two things in the open is not.
    fn an_entry_at_a_thing_inside_or_linking_to_one_is_about_it() {
        let id = |n| Id::new(Scope([0x86; 16]), n).unwrap();
        let (room, crate_, key, other) = (id(1), id(2), id(3), id(4));
        let entry_json = replica::rules::json::parse(
            r#"{"closed": {"audience": {"rule": "creator"}, "fields": []}}"#,
        )
        .unwrap();
        let mut inside = Inside::new(&Closed::of(&[("souls:crate".to_owned(), entry_json)]));
        let create = |node: Id, kind: &str, parent: Id| Change::Create {
            node,
            kind: Name::new(kind).unwrap(),
            pose: pose(parent, None),
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        };
        let made = changes(
            room,
            vec![create(crate_, BOX, room), create(other, THING, room)],
        );
        assert_eq!(inside.apply_about(&made), None);
        assert_eq!(
            inside.apply_about(&changes(crate_, vec![create(key, THING, crate_)])),
            Some(vec![key])
        );
        let link = |ends: [Id; 2]| Change::Link {
            link: id(9),
            ty: Name::new("souls:owns").unwrap(),
            ends,
            owner: End::First,
            audience: Audience::Everyone,
        };
        let unlink = |at| changes(at, vec![Change::Unlink { link: id(9) }]);
        assert_eq!(inside.apply_about(&unlink(key)), Some(vec![key]), "at it");
        assert_eq!(
            inside.apply_about(&unlink(crate_)),
            None,
            "at its container"
        );
        assert_eq!(
            inside.apply_about(&changes(room, vec![link([other, key])])),
            Some(vec![key]),
            "a link to it"
        );
        assert_eq!(
            inside.apply_about(&changes(room, vec![link([other, crate_])])),
            None,
            "a link to its container"
        );
        // #8938: the end of the link nobody was told of is not told, though the entry is at a node in the open and
        // names only the link; a link's end that was told is.
        assert_eq!(
            inside.apply_about(&unlink(room)),
            Some(vec![key]),
            "its end"
        );
        assert_eq!(inside.apply_about(&unlink(room)), None, "known no more");
        // One made while the key was inside, after the key is taken out and put back: kept again.
        let h = header();
        let moved = |transfer, to| {
            entry(
                key,
                Body::Transfer(TransferRec::Leave {
                    transfer: id(transfer),
                    node: key,
                    lineage: h.lineage,
                    zone: room,
                    pose: pose(to, None),
                }),
            )
        };
        let hidden = changes(room, vec![link([other, key])]);
        assert!(inside.apply(&hidden));
        assert_eq!(inside.apply_about(&moved(10, room)), None, "taken out");
        assert_eq!(inside.apply_about(&moved(11, crate_)), Some(vec![key]));
        assert_eq!(inside.apply_about(&unlink(room)), Some(vec![key]));
        // Ended after the key is taken out: the public's state has had it since then, so its end is told.
        assert!(inside.apply(&hidden));
        assert_eq!(inside.apply_about(&moved(12, room)), None, "taken out");
        assert_eq!(inside.apply_about(&unlink(room)), None);
        // One whose end is removed goes with it.
        assert_eq!(inside.apply_about(&moved(13, crate_)), Some(vec![key]));
        assert!(inside.apply(&hidden));
        assert!(inside.apply(&changes(key, vec![Change::Remove { node: key }])));
        assert!(inside.unseen.is_empty());
        assert_eq!(inside.apply_about(&unlink(room)), None);
    }

    /// A tree and the log's reader fed the same parts, for the one audience rule asked of each (#8937).
    struct Both {
        h: Header,
        tree: Tree,
        closed: Closed,
        inside: Inside,
    }

    impl Both {
        /// A world whose crates show their contents to their `souls:opener` links and whose keys, closed too, to
        /// their owners.
        fn new() -> Both {
            let h = header();
            let root = h
                .kinds
                .iter()
                .find(|k| k.as_str().starts_with("souls:place@"));
            let mut tree = Tree::start(h.zone, root.unwrap().clone());
            let base = FIXTURES.iter().find(|(n, _)| *n == "0-base").unwrap().1;
            tree.apply(&h, &Part::read(&fixture_bytes(base).unwrap()).unwrap())
                .unwrap();
            let rule = |r: &str| {
                let json = format!(r#"{{"closed": {{"audience": {r}, "fields": []}}}}"#);
                replica::rules::json::parse(&json).unwrap()
            };
            let closed = Closed::of(&[
                (
                    "souls:crate".to_owned(),
                    rule(r#"{"rule": "linked", "link": "opener"}"#),
                ),
                ("souls:key".to_owned(), rule(r#"{"rule": "owner"}"#)),
            ]);
            let mut inside = Inside::new(&closed);
            inside.seed(&tree);
            Both {
                h,
                tree,
                closed,
                inside,
            }
        }

        /// One part of `effects`, to the tree and, entry by entry, to the log's reader.
        fn apply(&mut self, effects: Vec<Effect>) -> Part {
            let p = part(&self.h, self.tree.next(), effects);
            for e in &p.effects {
                self.inside.apply(e);
            }
            self.tree.apply(&self.h, &p).unwrap();
            p
        }

        /// The tree's answer and the log reader's to [`Closed::hides_from`] are the same for every pair of `ids`, and
        /// so is the answer of a reader begun from the tree as it stands (a world resumed).
        fn agree(&self, ids: &[Id], when: &str) {
            let mut seeded = Inside::new(&self.closed);
            seeded.seed(&self.tree);
            for &node in ids {
                for &body in ids {
                    let want = self.closed.hides_from(&self.tree, node, body);
                    let pair = format!("{when}: {} from {}", show(node), show(body));
                    assert_eq!(self.inside.hides_from(node, body), want, "{pair}");
                    assert_eq!(seeded.hides_from(node, body), want, "{pair}, seeded");
                    let soul = soul_of(&self.tree, body);
                    let shown = self.closed.hides(&self.tree, node) && !want;
                    assert_eq!(self.inside.shows_to(node, soul), shown, "{pair}, shown");
                }
            }
        }
    }

    fn make(node: Id, kind: &str, pose: Pose) -> Change {
        Change::Create {
            node,
            kind: Name::new(kind).unwrap(),
            pose,
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        }
    }

    fn link(link: Id, ty: &str, ends: [Id; 2]) -> Change {
        Change::Link {
            link,
            ty: Name::new(ty).unwrap(),
            ends,
            owner: End::First,
            audience: Audience::Everyone,
        }
    }

    /// The world's hand-off of `node` to `to`: its leave and its arrive.
    fn hand(h: &Header, transfer: Id, node: Id, to: Pose) -> Vec<Effect> {
        let leave = TransferRec::Leave {
            transfer,
            node,
            lineage: h.lineage,
            zone: h.zone,
            pose: to,
        };
        let arrive = TransferRec::Arrive {
            transfer,
            carried: Vec::new(),
        };
        vec![
            entry(node, Body::Transfer(leave)),
            entry(to.frame.node, Body::Transfer(arrive)),
        ]
    }

    #[test]
    /// #8937: who a closed container shows a hidden body to follows its links as the log makes and ends them, and the
    /// log's reader answers as the tree does at every step. One looks in by its body, a second by its Soul; the first
    /// stops; the first looks again, its body leaves for another zone and comes back (#8962), and is removed; the
    /// hider steps out and hides again; a third looks in from a carrier that leaves and settles in another zone.
    fn the_logs_reader_answers_who_sees_inside_as_the_tree_does_while_the_audience_changes() {
        let mut b = Both::new();
        let zone = b.h.zone;
        let id = |n: u64| Id::new(zone.scope(), 8_937_000 + n).unwrap();
        let soul = |n: u64| Id::new(Scope([9; 16]), n).unwrap();
        let (crate_, hider, first, second) = (id(1), id(2), id(3), id(4));
        let all = [
            crate_,
            hider,
            first,
            second,
            soul(1),
            soul(2),
            soul(3),
            zone,
        ];
        b.apply(vec![changes(
            zone,
            vec![
                make(crate_, BOX, pose(zone, None)),
                make(hider, BODY, pose(zone, None)),
                make(first, BODY, pose(zone, None)),
                make(second, BODY, pose(zone, None)),
                link(id(11), BODY_OF, [hider, soul(1)]),
                link(id(12), BODY_OF, [first, soul(2)]),
                link(id(13), BODY_OF, [second, soul(3)]),
            ],
        )]);
        b.agree(&all, "in the open");
        assert!(!b.inside.shows_to(hider, soul(2)), "nothing is inside");
        b.apply(hand(&b.h, id(20), hider, pose(crate_, Some(2))));
        b.agree(&all, "hidden");
        assert!(b.inside.hides_from(hider, first) && b.inside.hides_from(hider, second));
        b.apply(vec![changes(
            crate_,
            vec![link(id(30), "souls:opener", [crate_, first])],
        )]);
        b.agree(&all, "the first looks in");
        assert!(b.inside.shows_to(hider, soul(2)) && !b.inside.shows_to(hider, soul(3)));
        b.apply(vec![changes(
            crate_,
            vec![link(id(31), "souls:opener", [crate_, soul(3)])],
        )]);
        b.agree(&all, "the second looks in");
        assert!(b.inside.shows_to(hider, soul(2)) && b.inside.shows_to(hider, soul(3)));
        b.apply(vec![changes(crate_, vec![Change::Unlink { link: id(30) }])]);
        b.agree(&all, "the first stops");
        assert!(!b.inside.shows_to(hider, soul(2)) && b.inside.shows_to(hider, soul(3)));
        // A link of another type at the container shows nobody anything.
        b.apply(vec![changes(
            crate_,
            vec![link(id(32), OWNS, [crate_, first])],
        )]);
        b.agree(&all, "the first owns it");
        assert!(!b.inside.shows_to(hider, soul(2)));
        // The first looks again, and its body is removed: its link went with it.
        b.apply(vec![changes(
            crate_,
            vec![link(id(33), "souls:opener", [crate_, first])],
        )]);
        b.agree(&all, "the first looks again");
        assert!(b.inside.shows_to(hider, soul(2)));
        // #8962: the first's body leaves for another zone and is in flight, not yet arrived: the tree holds it as no
        // node, and its link to its Soul went with it, so its Soul sees in no more. The arrive is refused and the body
        // comes back: its Soul sees in again.
        let away = |n: u64| Id::new(Scope([0x62; 16]), n).unwrap();
        let leave = TransferRec::Leave {
            transfer: id(23),
            node: first,
            lineage: b.h.lineage,
            zone: away(1),
            pose: pose(away(2), None),
        };
        b.apply(vec![entry(first, Body::Transfer(leave))]);
        b.agree(&all, "the first is in flight");
        assert!(!b.inside.shows_to(hider, soul(2)), "in flight: nobody's");
        let back = TransferRec::Return {
            transfer: id(23),
            reason: Name::new("souls:arrive-refused").unwrap(),
        };
        b.apply(vec![entry(zone, Body::Transfer(back))]);
        b.agree(&all, "the first is back");
        assert!(b.inside.shows_to(hider, soul(2)));
        b.apply(vec![changes(first, vec![Change::Remove { node: first }])]);
        b.agree(&all, "the first is gone");
        assert!(!b.inside.shows_to(hider, soul(2)) && !b.inside.links_at.contains_key(&first));
        // Out and in again: in the open nobody is asked, and the second still looks in after.
        b.apply(hand(&b.h, id(21), hider, pose(zone, None)));
        b.agree(&all, "stepped out");
        assert!(
            !b.inside.shows_to(hider, soul(3)),
            "in the open, not inside"
        );
        b.apply(hand(&b.h, id(22), hider, pose(crate_, Some(2))));
        b.apply(vec![changes(crate_, vec![Change::Unlink { link: id(31) }])]);
        b.agree(&all, "hidden again, shut");
        assert!(!b.inside.shows_to(hider, soul(3)));
        // #8962: a body under one in flight is in flight too. A third looks in from where it rests on a carrier, and
        // the carrier leaves for another zone with it: its Soul sees in no more. The carrier settles there.
        let (carrier, third) = (id(5), id(6));
        let more = [carrier, third, soul(4)];
        let all: Vec<Id> = all.into_iter().chain(more).collect();
        b.apply(vec![
            changes(
                zone,
                vec![
                    make(carrier, BODY, pose(zone, None)),
                    make(third, BODY, pose(carrier, Some(1))),
                    link(id(14), BODY_OF, [third, soul(4)]),
                ],
            ),
            changes(crate_, vec![link(id(34), "souls:opener", [crate_, third])]),
        ]);
        b.agree(&all, "the third looks in from a carrier");
        assert!(b.inside.shows_to(hider, soul(4)));
        let leave = TransferRec::Leave {
            transfer: id(24),
            node: carrier,
            lineage: b.h.lineage,
            zone: away(1),
            pose: pose(away(2), None),
        };
        b.apply(vec![entry(carrier, Body::Transfer(leave))]);
        b.agree(&all, "the carrier is in flight");
        assert!(!b.inside.shows_to(hider, soul(4)), "under one in flight");
        let settle = TransferRec::Settle { transfer: id(24) };
        b.apply(vec![entry(zone, Body::Transfer(settle))]);
        // The tree keeps the crate's own link to the settled third's id, which is no Soul and no node here; the log's
        // reader lets it go with the third. Every Soul and every node still here is answered alike.
        let here: Vec<Id> = all
            .into_iter()
            .filter(|n| ![carrier, third].contains(n))
            .collect();
        b.agree(&here, "the carrier settled elsewhere");
        assert!(!b.inside.shows_to(hider, soul(4)) && !b.inside.links_at.contains_key(&third));
    }

    #[test]
    /// #8937: every closed container above a thing counts. A body in a closed key in a crate is shown only to a Soul
    /// both show their contents to; the log's reader answers as the tree does.
    fn the_logs_reader_asks_every_closed_container_above() {
        let mut b = Both::new();
        let zone = b.h.zone;
        let id = |n: u64| Id::new(zone.scope(), 8_937_100 + n).unwrap();
        let soul = |n: u64| Id::new(Scope([9; 16]), n).unwrap();
        let (crate_, key, hider, looker) = (id(1), id(2), id(3), id(4));
        let all = [crate_, key, hider, looker, soul(1), soul(2), zone];
        b.apply(vec![changes(
            zone,
            vec![
                make(crate_, BOX, pose(zone, None)),
                make(key, THING, pose(crate_, Some(1))),
                make(hider, BODY, pose(key, Some(1))),
                make(looker, BODY, pose(zone, None)),
                link(id(11), BODY_OF, [hider, soul(1)]),
                link(id(12), BODY_OF, [looker, soul(2)]),
                link(id(30), "souls:opener", [crate_, looker]),
            ],
        )]);
        b.agree(&all, "the outer shows");
        assert!(b.inside.shows_to(key, soul(2)), "the key itself is shown");
        assert!(
            !b.inside.shows_to(hider, soul(2)),
            "what the key holds is not"
        );
        b.apply(vec![changes(key, vec![link(id(31), OWNS, [key, looker])])]);
        b.agree(&all, "both show");
        assert!(b.inside.shows_to(hider, soul(2)));
        b.apply(vec![changes(crate_, vec![Change::Unlink { link: id(30) }])]);
        b.agree(&all, "the inner alone shows");
        assert!(!b.inside.shows_to(hider, soul(2)));
    }

    #[test]
    /// #3915: what a Soul may see is one question with one answer, over every pair of a thing and a Soul, whatever a tick
    /// writes: asked of the tree with that tick's entries it is what it is of the tree they leave. It is what the
    /// closed containers above, the audience of each node above and the Soul's own body say; and what a Soul may see the
    /// sync copy does not withhold from it.
    fn what_a_soul_may_see_is_one_answer_before_and_after_the_ticks_entries_land() {
        let mut b = Both::new();
        let zone = b.h.zone;
        let id = |n: u64| Id::new(zone.scope(), 3_915_000 + n).unwrap();
        let soul = |n: u64| Id::new(Scope([9; 16]), n).unwrap();
        let kind = |plain: &str| {
            let mut kinds = b.h.kinds.iter().map(Name::as_str);
            let full = kinds.find(|k| k.split('@').next() == Some(plain));
            full.expect("a kind of the fixture").to_owned()
        };
        let plain_kind = kind("souls:sofa");
        let (crate_, key, thing, inner, group) = (id(1), id(2), id(3), id(4), id(5));
        let (one, two, three, nobody) = (id(11), id(12), id(13), id(14));
        let (ones, twos_body, groups, held) = (id(21), id(22), id(23), id(24));
        let (later, in_later) = (id(31), id(32));
        let things = [
            crate_, key, thing, inner, group, one, two, three, nobody, ones, twos_body, groups,
            held, later, in_later,
        ];
        let souls = [soul(1), soul(2), soul(3), nobody];
        // What is shown to one audience is written by an entry of that audience.
        let shown_to = |node: Id, of: Id| {
            let mut c = make(node, &plain_kind, pose(zone, None));
            if let Change::Create { audience, .. } = &mut c {
                *audience = Audience::Of(of);
            }
            let mut e = changes(zone, vec![c]);
            e.envelope.audience = Audience::Of(of);
            e
        };
        let at = |node: Id, c: Change| vec![changes(node, vec![c])];
        let opener = |n: u64, ends: [Id; 2]| link(id(n), "souls:opener", ends);
        let everything = changes(
            zone,
            vec![
                make(crate_, BOX, pose(zone, None)),
                make(key, THING, pose(zone, None)),
                make(thing, &plain_kind, pose(zone, None)),
                make(inner, &plain_kind, pose(crate_, Some(1))),
                make(group, &plain_kind, pose(zone, None)),
                make(one, BODY, pose(zone, None)),
                make(two, BODY, pose(zone, None)),
                make(three, BODY, pose(zone, None)),
                make(nobody, BODY, pose(zone, None)),
                make(held, &plain_kind, pose(two, Some(1))),
                link(id(41), BODY_OF, [one, soul(1)]),
                link(id(42), BODY_OF, [two, soul(2)]),
                link(id(43), BODY_OF, [three, soul(3)]),
            ],
        );
        let private = vec![
            shown_to(ones, soul(1)),
            shown_to(twos_body, two),
            shown_to(groups, group),
        ];
        let made_and_filled = vec![changes(
            zone,
            vec![
                make(later, BOX, pose(zone, None)),
                make(in_later, &plain_kind, pose(later, Some(1))),
                opener(52, [later, two]),
            ],
        )];
        let h = &b.h.clone();
        let ticks = [
            ("all made", vec![everything]),
            ("things shown to one audience alone", private),
            (
                "a thing put in",
                hand(h, id(60), thing, pose(crate_, Some(2))),
            ),
            ("the first looks in", at(crate_, opener(51, [crate_, one]))),
            (
                "a closed one put in",
                hand(h, id(61), key, pose(crate_, Some(3))),
            ),
            (
                "the thing put in that",
                hand(h, id(62), thing, pose(key, Some(1))),
            ),
            (
                "the first owns that",
                at(key, link(id(53), OWNS, [key, soul(1)])),
            ),
            (
                "the second hides in it",
                hand(h, id(63), two, pose(key, Some(2))),
            ),
            (
                "and takes the thing",
                hand(h, id(64), thing, pose(two, Some(2))),
            ),
            ("one made, filled and looked into", made_and_filled),
            (
                "the third joins the group",
                at(group, link(id(54), MEMBER, [group, soul(3)])),
            ),
            (
                "the first looks in no more",
                at(crate_, Change::Unlink { link: id(51) }),
            ),
            (
                "the second steps out",
                hand(h, id(65), two, pose(zone, None)),
            ),
            ("a thing is gone", at(inner, Change::Remove { node: inner })),
            ("a body is gone", at(two, Change::Remove { node: two })),
            (
                "a container is gone with all in it",
                at(crate_, Change::Remove { node: crate_ }),
            ),
        ];
        let mut said: BTreeMap<InView, usize> = BTreeMap::new();
        let mut changed = 0;
        for (tick, effects) in ticks {
            let look = |b: &Both, out: &[Effect]| -> Vec<InView> {
                let of = |t: Id| souls.map(|s| b.closed.sight((&b.tree, out), t, s));
                things.iter().flat_map(|t| of(*t)).collect()
            };
            let (before, with) = (look(&b, &[]), look(&b, &effects));
            b.apply(effects);
            let after = look(&b, &[]);
            changed += before.iter().zip(&after).filter(|(a, b)| a != b).count();
            let withhold = Withhold::new(b.closed.clone());
            let tree = &b.tree;
            let pairs = things.iter().flat_map(|t| souls.map(|s| (*t, s)));
            for (i, (t, s)) in pairs.enumerate() {
                let pair = format!("{tick}: {} for {}", show(t), show(s));
                assert_eq!(with[i], after[i], "{pair}");
                let node = |n: Id| tree.node(tree.handle(n)?);
                let up = || std::iter::successors(node(t), |n| node(n.parent()?));
                let member = |of: Id| {
                    let mut links = tree.links_at(of).iter();
                    links.any(|e| tree.ty(e).as_str() == MEMBER && e.other == s)
                };
                let own = up().any(|n| soul_of(tree, n.id()) == s);
                let private = up().any(|n| match n.audience() {
                    Audience::Everyone => false,
                    Audience::Of(of) => of != s && soul_of(tree, of) != s && !member(of),
                });
                let want = match node(t) {
                    None => InView::Gone,
                    Some(_) if own => InView::Shown,
                    Some(_) if private || b.closed.hides_from(tree, t, s) => InView::Kept,
                    Some(_) => InView::Shown,
                };
                assert_eq!(after[i], want, "{pair}");
                if want == InView::Shown {
                    assert!(!withhold.withheld(tree, Some(Actor::Soul(s)), t), "{pair}");
                }
                *said.entry(want).or_default() += 1;
            }
            let sees = |t: Id, n: u64| b.closed.sight((tree, &[]), t, soul(n));
            // What goes to everyone names what a Soul nobody has told of anything may see, and no more.
            let containers = Containers::of(&b.closed, tree);
            for t in things.into_iter().filter(|t| tree.handle(*t).is_some()) {
                let named = !b.closed.hidden_from_all(tree, t);
                assert_eq!(named, sees(t, 99) == InView::Shown, "{tick}: {}", show(t));
                let words = format!("{} is near", show(t));
                let kept = |id| b.closed.hidden_from_all(tree, id);
                let said = unsaid(tree, &containers, &words, &[], &kept);
                let unseen = format!("{UNSEEN} is near");
                assert_eq!(said, (!named).then_some(unseen), "{tick}: {words}");
            }
            match tick {
                "things shown to one audience alone" => {
                    assert!(b.closed.hidden_from_all(tree, ones));
                    assert_eq!(
                        [1, 2, 3].map(|n| sees(ones, n) == InView::Shown),
                        [true, false, false]
                    );
                    assert_eq!(
                        [1, 2, 3].map(|n| sees(twos_body, n) == InView::Shown),
                        [false, true, false]
                    );
                    assert_eq!([1, 2, 3].map(|n| sees(groups, n)), [InView::Kept; 3]);
                }
                "the first looks in" => {
                    assert_eq!(
                        [1, 2, 3].map(|n| sees(thing, n) == InView::Shown),
                        [true, false, false]
                    );
                }
                "the thing put in that" => {
                    assert_eq!(sees(thing, 1), InView::Kept, "both are asked")
                }
                "and takes the thing" => {
                    assert_eq!(
                        [1, 2, 3].map(|n| sees(thing, n) == InView::Shown),
                        [true, true, false]
                    );
                }
                "the third joins the group" => assert_eq!(sees(groups, 3), InView::Shown),
                _ => {}
            }
        }
        println!("#3915: {said:?} pairs, {changed} changed by a tick's entries");
        assert!(said.len() == 3 && changed > 20);
        assert_eq!(
            b.closed.sight((&b.tree, &[]), id(999), soul(1)),
            InView::Gone,
            "one that never was"
        );
    }

    #[test]
    /// #8937: on a doubt, closed. A body two Souls are linked to as theirs is nobody's to the log's reader, so a link
    /// to it shows nobody the contents.
    fn a_body_of_two_souls_sees_into_nothing() {
        let id = |n| Id::new(Scope([0x89; 16]), n).unwrap();
        let (room, crate_, key, body, one, two) = (id(1), id(2), id(3), id(4), id(5), id(6));
        let rule =
            r#"{"closed": {"audience": {"rule": "linked", "link": "opener"}, "fields": []}}"#;
        let rule = replica::rules::json::parse(rule).unwrap();
        let mut inside = Inside::new(&Closed::of(&[("souls:crate".to_owned(), rule)]));
        let made = vec![
            make(crate_, BOX, pose(room, None)),
            make(key, THING, pose(crate_, Some(1))),
            make(body, BODY, pose(room, None)),
            link(id(11), BODY_OF, [body, one]),
            link(id(20), "souls:opener", [crate_, body]),
        ];
        inside.apply(&changes(room, made));
        assert!(inside.shows_to(key, one));
        inside.apply(&changes(room, vec![link(id(12), BODY_OF, [body, two])]));
        assert!(!inside.shows_to(key, one) && !inside.shows_to(key, two));
        inside.apply(&changes(room, vec![Change::Unlink { link: id(11) }]));
        assert!(inside.shows_to(key, two) && !inside.shows_to(key, one));
    }

    #[test]
    /// #9226: an activity in the open with a member that hides in a crate the looker does not see into, and one it
    /// does. Its fields name the member still; what everyone is told of an entry that writes them does not, and the
    /// hider is told of its own body. The index of what fields name follows the log, and a refusal's words name only
    /// what their reader sees.
    fn a_member_that_hides_is_named_to_nobody_it_is_hidden_from() {
        let mut b = Both::new();
        let zone = b.h.zone;
        let id = |n: u64| Id::new(zone.scope(), 9_226_000 + n).unwrap();
        let soul = |n: u64| Id::new(Scope([9; 16]), n).unwrap();
        let (crate_, hider, other, looker, ring) = (id(1), id(2), id(3), id(4), id(5));
        let set = |field, to| Change::Set {
            node: ring,
            field,
            to,
            by: None,
        };
        let members = |of: &[(u64, Id)]| {
            let row = |(n, body): &(u64, Id)| {
                Value::Array(vec![Value::Uint(1), body.to_value(), soul(*n).to_value()])
            };
            Value::Array(of.iter().map(row).collect())
        };
        let mut index = named::Named::new(&b.tree);
        let mut containers = Containers::of(&b.closed, &b.tree);
        let first = vec![
            make(crate_, BOX, pose(zone, None)),
            make(hider, BODY, pose(zone, None)),
            make(other, THING, pose(zone, None)),
            make(looker, BODY, pose(zone, None)),
            make(ring, THING, pose(zone, None)),
            link(id(11), BODY_OF, [hider, soul(1)]),
            link(id(12), BODY_OF, [other, soul(2)]),
            link(id(13), BODY_OF, [looker, soul(3)]),
            link(id(14), "souls:opener", [crate_, looker]),
        ];
        let wrote = changes(ring, vec![set(204, members(&[(1, hider), (2, other)]))]);
        let part = b.apply(vec![changes(zone, first), wrote]);
        index.applied(&b.tree, &part);
        containers.applied(&b.closed, &b.tree, &part);
        let hiding = BTreeSet::from([hider]);
        assert_eq!(index.holders(&b.tree, &hiding), BTreeSet::from([ring]));
        assert!(index.as_read(&b.tree));

        let both = changes(ring, vec![set(204, members(&[(1, hider), (2, other)]))]);
        assert!(b.inside.named(&both, &[]).is_empty(), "in the open");
        let part = b.apply(hand(&b.h, id(20), hider, pose(crate_, Some(1))));
        index.applied(&b.tree, &part);
        let named = b.inside.named(&both, &[]);
        assert_eq!(named, hiding);
        assert!(b.inside.named(&both, &[hider]).is_empty(), "it is about it");
        let without = changes(ring, vec![set(204, members(&[(2, other)]))]);
        let told = |soul| b.inside.told(&both, &named, soul);
        assert_eq!(told(None), Some(without.clone()), "everyone");
        assert_eq!(told(Some(soul(2))), Some(without), "the other member");
        assert_eq!(told(Some(soul(1))), Some(both.clone()), "its own Soul");
        assert_eq!(told(Some(soul(3))), Some(both.clone()), "one who sees in");
        let alone = changes(ring, vec![set(205, hider.to_value())]);
        assert_eq!(b.inside.told(&alone, &named, None), None, "nothing is left");

        // The words of a refusal: the hider's id by its scope's first byte, twice, and whole; the other member's.
        let whole = |i: Id| {
            let hex = replica::encode::to_hex(&i.scope().0);
            format!("{hex}:{}", i.counter())
        };
        let said = |a: String, b: String| {
            format!("role:one by {a}; {a}, {b}; {} at 12:30 (x{a})", show(other))
                .replace(&format!("x{a}"), &format!("x{}", show(hider)))
        };
        let words = said(show(hider), whole(hider));
        let read = |s: Id| {
            let hidden = |i: Id| b.closed.hidden_from_soul(&b.tree, i, s);
            unsaid(&b.tree, &containers, &words, &[], &hidden)
        };
        let unseen = said(UNSEEN.to_owned(), UNSEEN.to_owned());
        assert_eq!(read(soul(2)), Some(unseen));
        assert_eq!(read(soul(1)), None, "its own body");
        assert_eq!(read(soul(3)), None, "seen into");
        // Given by the reader itself it is said back, by its short form or whole, and only it; so is one that never was.
        let hidden = |i: Id| b.closed.hidden_from_soul(&b.tree, i, soul(2));
        let to = |words: &str, given: &[Id]| unsaid(&b.tree, &containers, words, given, &hidden);
        assert_eq!(to(&words, &[hider]), None, "its own words");
        let never = id(999);
        assert_eq!(to(&show(never), &[never]), None, "one that never was");
        assert_eq!(
            to(&format!("{} by {}", show(never), show(hider)), &[never]),
            Some(format!("{} by {UNSEEN}", show(never))),
            "the one not given"
        );
        // What is asked of is what is hidden, from the containers followed as from those read whole.
        for kept in [&containers, &Containers::of(&b.closed, &b.tree)] {
            let inside: BTreeSet<Id> = kept.inside(&b.tree).collect();
            assert_eq!(inside, b.closed.hidden(&b.tree));
            assert!(inside.contains(&hider));
        }

        // One shown to a Soul alone, made later, is as unsaid to another, and said to that Soul (#3915).
        let note = id(77);
        let mut own = make(note, THING, pose(zone, None));
        if let Change::Create { audience, .. } = &mut own {
            *audience = Audience::Of(soul(1));
        }
        let mut own = changes(zone, vec![own]);
        own.envelope.audience = Audience::Of(soul(1));
        let part = b.apply(vec![own]);
        containers.applied(&b.closed, &b.tree, &part);
        for kept in [&containers, &Containers::of(&b.closed, &b.tree)] {
            let read = |s: Id| {
                let hidden = |i: Id| b.closed.hidden_from_soul(&b.tree, i, s);
                unsaid(&b.tree, kept, &show(note), &[], &hidden)
            };
            assert_eq!(read(soul(2)), Some(UNSEEN.to_owned()));
            assert_eq!(read(soul(1)), None);
        }

        // The activity's node removed: the index lets go of it.
        let part = b.apply(vec![changes(ring, vec![Change::Remove { node: ring }])]);
        index.applied(&b.tree, &part);
        assert!(index.holders(&b.tree, &hiding).is_empty() && index.as_read(&b.tree));
    }

    #[test]
    /// What an operator of the site may write, by the effects of an undo or a redo and by the operations of an edit: in
    /// the open all, a whole container among it, and else nothing. The creator is held to none of it.
    fn an_operator_writes_nothing_that_is_not_in_the_open() {
        use replica::edit::claims::F_CLAIMS;
        use replica::edit::{Op, Ref};
        let mut b = Both::new();
        let zone = b.h.zone;
        let id = |n: u64| Id::new(zone.scope(), 9_990_000 + n).unwrap();
        let (crate_, inside, open, tie) = (id(1), id(2), id(3), id(4));
        // (the fixture's world has no groups of its own)
        let group = id(11);
        let groups = format!(
            "{}@1220{}",
            replica::audience::AUDIENCE_KIND,
            "0".repeat(64)
        );
        (b.h.kinds).push(Name::new(&groups).unwrap());
        b.apply(vec![changes(
            zone,
            vec![
                make(crate_, BOX, pose(zone, None)),
                make(inside, THING, pose(crate_, Some(1))),
                make(open, THING, pose(zone, None)),
                make(group, &groups, pose(zone, None)),
                link(tie, "souls:owns", [open, inside]),
            ],
        )]);
        let person = Id::new(Scope([9; 16]), 1).unwrap();
        let creator = Actor::Creator(person);
        let actor = Actor::Creator(replica::operator::of_principal(person).unwrap());
        let set = |node, field| Change::Set {
            node,
            field,
            to: Value::Uint(1),
            by: None,
        };
        let moved = |node, from, to| Change::Reparent {
            node,
            from: Frame {
                node: from,
                slot: None,
            },
            pose: to,
        };
        let mut kept_to_one = make(id(9), THING, pose(zone, None));
        if let Change::Create { audience, .. } = &mut kept_to_one {
            *audience = Audience::Of(person);
        }
        let not_open = Err("operator.not-in-the-open");
        let brought = vec![
            make(id(7), BOX, pose(zone, None)),
            make(id(8), THING, pose(id(7), Some(1))),
            link(id(10), "souls:owns", [open, id(8)]),
        ];
        for (what, wrote, says) in [
            (
                "into it",
                vec![make(id(9), THING, pose(crate_, Some(2)))],
                not_open,
            ),
            (
                "under it",
                vec![make(id(9), THING, pose(inside, Some(1)))],
                not_open,
            ),
            ("kept to one", vec![kept_to_one], not_open),
            (
                "beside it",
                vec![make(id(9), THING, pose(zone, None))],
                Ok(()),
            ),
            ("a container with what it holds", brought, Ok(())),
            ("a thing in it", vec![set(inside, 30)], not_open),
            ("a thing in the open", vec![set(open, 30)], Ok(())),
            (
                "the claims",
                vec![set(zone, F_CLAIMS)],
                Err("operator.claims"),
            ),
            (
                "put in",
                vec![moved(open, zone, pose(crate_, Some(2)))],
                not_open,
            ),
            (
                "moved in it",
                vec![moved(inside, crate_, pose(crate_, Some(2)))],
                not_open,
            ),
            ("moved", vec![moved(open, zone, pose(zone, None))], Ok(())),
            ("out of it", vec![Change::Remove { node: inside }], not_open),
            (
                "a group elsewhere",
                vec![moved(group, zone, pose(zone, None))],
                not_open,
            ),
            (
                "a group away",
                vec![Change::Remove { node: group }],
                not_open,
            ),
            (
                "the container",
                vec![Change::Remove { node: crate_ }],
                Ok(()),
            ),
            (
                "tied to it",
                vec![link(id(9), "souls:owns", [open, inside])],
                not_open,
            ),
            ("let go of it", vec![Change::Unlink { link: tie }], not_open),
        ] {
            let effects = [changes(zone, wrote)];
            for turned in [true, false] {
                // Only what an undo or a redo brings back whole comes with what it held.
                let says = match what {
                    "a container with what it holds" if !turned => not_open,
                    _ => says,
                };
                let asked = |a| b.closed.open_to_operator(a, &b.tree, &effects, turned);
                assert_eq!(asked(actor).map_err(|r| r.name), says, "{what}, {turned}");
                assert_eq!(asked(creator), Ok(()), "{what}, by the creator");
            }
        }
        // What no edit writes is no operator's, whatever it is.
        let mut other = changes(zone, Vec::new());
        other.body = Body::Time(Vec::new());
        let asked =
            |a| (b.closed).open_to_operator(a, &b.tree, std::slice::from_ref(&other), false);
        assert_eq!(asked(actor).map_err(|r| r.name), not_open);
        assert_eq!(asked(creator), Ok(()));

        // An edit checked while its thing stood in the open, the thing put away before the tick that writes it.
        let away = [Op::Remove {
            node: Ref::Node(open),
        }];
        let still = |b: &Both, a| b.closed.still_open(a, &b.tree, &away).map_err(|r| r.name);
        assert_eq!(still(&b, actor), Ok(()));
        b.apply(hand(&b.h, id(20), open, pose(crate_, Some(2))));
        assert_eq!(still(&b, actor), not_open);
        assert_eq!(still(&b, creator), Ok(()));
    }

    #[test]
    /// The ways round what an operator may not write, each by the operation asked for and by the effects about to be
    /// written: a link's row, a link that ties somebody to a thing, a lock, a mark, a borrowed entry, a kind that a creator
    /// defined, a new revision of one, a thing placed with it, a Soul's body and its hands. The creator is held to none
    /// of it.
    fn an_operator_changes_who_may_by_no_side_way() {
        use replica::edit::claims::F_CLAIMS;
        use replica::edit::{Op, Ref, Spot};
        use replica::kinds::defined;
        use replica::tree::F_BORROWS;
        use replica::who_may::{F_ACCESS, F_OWNER};
        const LOCKED: u64 = 40;
        const NOTES: u64 = 41;
        const COINS: u64 = 28;
        const OPEN: u64 = 60;
        let mut b = Both::new();
        let shut = r#"{"closed": {"audience": {"rule": "linked", "link": "opener"}, "fields": []},
            "state": {"locked": {"n": 40, "type": "bool", "audience": {"rule": "everyone"}},
                "notes": {"n": 41, "type": "list", "audience": {"rule": "linked", "link": "organizer"}}}}"#;
        let entry = replica::rules::json::parse(shut).unwrap();
        b.closed = Closed::of(&[("souls:crate".to_owned(), entry)]);
        let zone = b.h.zone;
        let id = |n: u64| Id::new(zone.scope(), 9_980_000 + n).unwrap();
        let (chest, post, other, purse) = (id(1), id(2), id(3), id(4));
        let (looks, keeps, plain_tie, body) = (id(5), id(6), id(7), id(8));
        let (held, by_body) = (id(10), id(11));
        // A creator's kind: its coins are its treasurer's to see, and it has a lock and a keeper.
        let record = |coins: &str, more: &str| {
            format!(
                r#"{{"format":"souls-entry/1","kind":"garden:purse","owner":"thing","state":{{
                    "coins":{{"n":28,"type":"int","unit":"count","default":0,"min":0,"max":99,"audience":{coins}}},
                    "locked":{{"n":29,"type":"bool","default":false,"audience":{{"rule":"everyone"}}}}{more}}},
                    "links":{{"treasurer":{{"n":1,"from":"soul","most":1,"audience":{{"rule":"everyone"}}}},
                        "keeper":{{"n":2,"from":"body","most":1,"audience":{{"rule":"everyone"}}}}}},
                    "geometry":{{"bounds_mm":[200,200,200]}},"text":{{"name":"purse"}}}}"#
            )
        };
        let define = |node: Id, record: &str| {
            let d = defined::read(record.as_bytes(), &|_| false).expect("a record");
            let fields = [
                (defined::NAME, Value::Text(Name::new(&d.full).unwrap())),
                (defined::ENTRY, Value::Bytes(d.bytes.clone())),
            ];
            let made = Change::Create {
                node,
                kind: Name::new(&defined::kind().0).unwrap(),
                pose: pose(zone, None),
                audience: Audience::Everyone,
                fields: fields.into(),
            };
            (made, d.full)
        };
        let (first, full) = define(
            id(20),
            &record(r#"{"rule":"linked","link":"treasurer"}"#, ""),
        );
        b.apply(vec![changes(zone, vec![first])]);
        b.apply(vec![changes(
            zone,
            vec![
                make(chest, BOX, pose(zone, None)),
                make(post, THING, pose(zone, None)),
                make(other, THING, pose(zone, None)),
                make(purse, &full, pose(zone, None)),
                link(looks, "souls:opener", [chest, post]),
                link(keeps, "garden:keeper", [purse, post]),
                link(plain_tie, "garden:beside", [post, other]),
                make(body, BODY, pose(zone, None)),
                link(id(9), BODY_OF, [body, Id::new(Scope([9; 16]), 2).unwrap()]),
                make(held, THING, pose(body, Some(1))),
                link(by_body, "garden:beside", [other, body]),
            ],
        )]);
        let person = Id::new(Scope([9; 16]), 1).unwrap();
        let actor = Actor::Creator(replica::operator::of_principal(person).unwrap());
        let (closed, claims, rights) = (
            Err("operator.not-in-the-open"),
            Err("operator.claims"),
            Err("operator.rights"),
        );

        let node = Ref::Node;
        let set = |id: Id, field: u64, to: Value| Op::Set {
            node: node(id),
            field,
            to,
        };
        let tie = |ty: &str, ends: [Ref; 2], field: Option<u64>| Op::Link {
            name: 9,
            ty: Name::new(ty).unwrap(),
            ends,
            owner: End::First,
            field: field.unwrap_or(0),
            row: field.map(|_| Value::Uint(1)).into_iter().collect(),
            door: None,
            bare: field.is_none(),
        };
        let here = Spot {
            slot: None,
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::None,
        };
        let place = |kind: &str, fields: &[(u64, Value)]| Op::Place {
            name: 1,
            kind: Name::new(kind).unwrap(),
            parent: node(zone),
            at: here,
            audience: Audience::Everyone,
            fields: fields.iter().cloned().collect(),
        };
        let (no, one) = (Value::Uint(0), Value::Uint(1));
        let entry = |k: &str| Value::Text(Name::new(k).unwrap());
        let (mug, crate_) = (entry("eden:coffee_mug"), entry("souls:crate"));
        let row = || vec![Value::Array(vec![one.clone(), one.clone()])];
        let new = Ref::New(1);
        for (what, asked, says) in [
            (
                "the claims, by a link's row",
                vec![tie(
                    "garden:beside",
                    [node(zone), node(post)],
                    Some(F_CLAIMS),
                )],
                claims,
            ),
            (
                "a kept field, by a link's row",
                vec![tie("garden:beside", [node(chest), node(post)], Some(NOTES))],
                closed,
            ),
            (
                "a kept field of its own, by a link's row",
                vec![
                    place(BOX, &[]),
                    tie("garden:beside", [new, node(post)], Some(NOTES)),
                ],
                closed,
            ),
            (
                "an open field, by a link's row",
                vec![tie("garden:beside", [node(post), node(chest)], Some(OPEN))],
                Ok(()),
            ),
            (
                "one who sees in",
                vec![tie("souls:opener", [node(chest), node(post)], None)],
                closed,
            ),
            (
                "one who will see into its own",
                vec![
                    place(BOX, &[]),
                    tie("souls:opener", [new, node(post)], None),
                ],
                closed,
            ),
            (
                "one who reads a kept field",
                vec![tie("garden:treasurer", [node(purse), node(post)], None)],
                closed,
            ),
            (
                "one who may unlock",
                vec![tie("garden:keeper", [node(purse), node(post)], None)],
                rights,
            ),
            (
                "a thing to a thing",
                vec![tie("garden:beside", [node(post), node(chest)], None)],
                Ok(()),
            ),
            ("unlocked", vec![set(chest, LOCKED, no.clone())], rights),
            (
                "unlocked, a creator's kind",
                vec![set(purse, 29, no.clone())],
                rights,
            ),
            ("given away", vec![set(post, F_OWNER, one.clone())], rights),
            (
                "made public",
                vec![set(post, F_ACCESS, one.clone())],
                rights,
            ),
            (
                "another entry on a chest",
                vec![set(chest, F_BORROWS, mug.clone())],
                rights,
            ),
            (
                "another entry on a post",
                vec![set(post, F_BORROWS, mug.clone())],
                Ok(()),
            ),
            (
                "a chest's entry on a post",
                vec![set(post, F_BORROWS, crate_.clone())],
                rights,
            ),
            (
                "what a creator's kind keeps",
                vec![set(purse, COINS, one.clone())],
                closed,
            ),
            (
                "a kept field, by rows",
                vec![Op::Rows {
                    node: node(chest),
                    field: NOTES,
                    rows: row(),
                }],
                closed,
            ),
            (
                "a kept field, by rows out",
                vec![Op::RowsOut {
                    node: node(chest),
                    field: NOTES,
                    rows: row(),
                }],
                closed,
            ),
            (
                "a new thing with a kept field",
                vec![place(BOX, &[(NOTES, one.clone())])],
                closed,
            ),
            (
                "a new thing, then its kept field",
                vec![
                    place(BOX, &[]),
                    Op::Set {
                        node: new,
                        field: NOTES,
                        to: one.clone(),
                    },
                ],
                closed,
            ),
            (
                "a new thing, locked and marked",
                vec![place(
                    BOX,
                    &[(LOCKED, one.clone()), (F_ACCESS, one.clone())],
                )],
                Ok(()),
            ),
            (
                "a Soul's body away",
                vec![Op::Remove { node: node(body) }],
                rights,
            ),
            (
                "a Soul's body elsewhere",
                vec![Op::Move {
                    node: node(body),
                    at: here,
                }],
                rights,
            ),
            (
                "a field of a Soul's body",
                vec![set(body, OPEN, one.clone())],
                rights,
            ),
            (
                "a field of what a Soul holds",
                vec![set(held, OPEN, one.clone())],
                rights,
            ),
            (
                "a thing to a Soul's body",
                vec![tie("garden:beside", [node(post), node(body)], None)],
                rights,
            ),
            (
                "a thing to what a Soul holds",
                vec![tie("garden:beside", [node(post), node(held)], None)],
                rights,
            ),
            (
                "into a Soul's hand",
                vec![Op::Place {
                    name: 1,
                    kind: Name::new(THING).unwrap(),
                    parent: node(body),
                    at: here,
                    audience: Audience::Everyone,
                    fields: BTreeMap::new(),
                }],
                rights,
            ),
            (
                "out of a Soul's hand",
                vec![Op::Remove { node: node(held) }],
                rights,
            ),
            (
                "a list of who is told",
                vec![place(replica::audience::AUDIENCE_KIND, &[])],
                closed,
            ),
        ] {
            let sent = b.closed.unseen_to_operator(&b.tree, &mut asked.clone());
            assert_eq!(sent.map(|_| ()).map_err(|r| r.name), says, "{what}");
        }

        // The same by what is about to be written, whichever operation or turn it comes from.
        let wrote = |node: Id, field: u64, to: &Value| Change::Set {
            node,
            field,
            to: to.clone(),
            by: None,
        };
        let (made, ends) = (id(30), Change::Remove { node: chest });
        let soul = Id::new(Scope([9; 16]), 3).unwrap();
        for (what, effects, says) in [
            ("the claims", vec![wrote(zone, F_CLAIMS, &one)], claims),
            ("a kept field", vec![wrote(chest, NOTES, &one)], closed),
            (
                "what a creator's kind keeps",
                vec![wrote(purse, COINS, &one)],
                closed,
            ),
            ("a lock", vec![wrote(chest, LOCKED, &no)], rights),
            ("a mark", vec![wrote(post, F_ACCESS, &one)], rights),
            ("another entry", vec![wrote(chest, F_BORROWS, &mug)], rights),
            (
                "a chest's entry",
                vec![wrote(post, F_BORROWS, &crate_)],
                rights,
            ),
            (
                "a Soul's body away",
                vec![
                    Change::Unlink { link: id(9) },
                    Change::Remove { node: body },
                ],
                rights,
            ),
            (
                "a Soul's body elsewhere",
                vec![Change::Reparent {
                    node: body,
                    from: pose(zone, None).frame,
                    pose: pose(zone, None),
                }],
                rights,
            ),
            (
                "a Soul's body back",
                vec![make(made, BODY, pose(zone, None))],
                rights,
            ),
            (
                "a Soul's body back, in what it was in",
                vec![
                    make(made, THING, pose(zone, None)),
                    make(id(32), BODY, pose(made, None)),
                ],
                rights,
            ),
            (
                "a thing back as a Soul's",
                vec![
                    make(made, THING, pose(zone, None)),
                    link(id(31), BODY_OF, [made, soul]),
                ],
                rights,
            ),
            (
                "into a Soul's hand",
                vec![make(made, THING, pose(body, Some(2)))],
                rights,
            ),
            (
                "a field of what a Soul holds",
                vec![wrote(held, OPEN, &one)],
                rights,
            ),
            (
                "out of a Soul's hand",
                vec![Change::Remove { node: held }],
                rights,
            ),
            (
                "a thing to a Soul's body",
                vec![link(id(31), "garden:beside", [post, body])],
                rights,
            ),
            (
                "a thing from a Soul's body",
                vec![Change::Unlink { link: by_body }],
                rights,
            ),
            (
                "one who sees in",
                vec![link(id(31), "souls:opener", [chest, other])],
                closed,
            ),
            (
                "one who sees in no more",
                vec![Change::Unlink { link: looks }],
                closed,
            ),
            (
                "one who may unlock",
                vec![link(id(31), "garden:keeper", [purse, other])],
                rights,
            ),
            (
                "one who may unlock no more",
                vec![Change::Unlink { link: keeps }],
                rights,
            ),
            (
                "a thing from a thing",
                vec![Change::Unlink { link: plain_tie }],
                Ok(()),
            ),
            (
                "a chest brought back, with who saw in",
                vec![
                    make(made, BOX, pose(zone, None)),
                    link(id(31), "souls:opener", [made, post]),
                ],
                Ok(()),
            ),
            (
                "a chest taken away, with who saw in",
                vec![Change::Unlink { link: looks }, ends],
                Ok(()),
            ),
        ] {
            let effects = [changes(zone, effects)];
            for turned in [true, false] {
                // Only what an undo or a redo brings back whole comes with its ties.
                let says = match what {
                    "a chest brought back, with who saw in" if !turned => closed,
                    _ => says,
                };
                let asked = |a| b.closed.open_to_operator(a, &b.tree, &effects, turned);
                assert_eq!(asked(actor).map_err(|r| r.name), says, "{what}, {turned}");
                let creator = Actor::Creator(person);
                assert_eq!(asked(creator), Ok(()), "{what}, by the creator");
            }
        }

        // Another revision of the creator's kind, which would show the coins to all, opens nothing.
        let (second, _) = define(
            id(21),
            &record(
                r#"{"rule":"everyone"}"#,
                r#","shown":{"n":30,"type":"bool","default":true,"audience":{"rule":"everyone"}}"#,
            ),
        );
        b.apply(vec![changes(zone, vec![second])]);
        let mut stranger = Withhold::new(b.closed.clone());
        stranger.seed(&b.tree);
        let told = stranger.closed.kept_from(&b.tree, None, purse);
        assert_eq!(told, [COINS], "the coins stay the treasurer's");
        let sent = |b: &Both, field: u64| {
            let mut ops = [set(purse, field, one.clone())];
            let sent = b.closed.unseen_to_operator(&b.tree, &mut ops);
            sent.map(|_| ()).map_err(|r| r.name)
        };
        assert_eq!(sent(&b, COINS), closed);

        // One with its lock in another field leaves the lock of what stands where it is.
        let elsewhere = record(r#"{"rule":"linked","link":"treasurer"}"#, "")
            .replace(r#""locked":{"n":29"#, r#""locked":{"n":35"#);
        let (third, _) = define(id(22), &elsewhere);
        b.apply(vec![changes(zone, vec![third])]);
        for field in [29, 35] {
            assert_eq!(sent(&b, field), rights, "{field}");
            let wrote = [changes(zone, vec![wrote(purse, field, &no)])];
            let judged = b.closed.open_to_operator(actor, &b.tree, &wrote, true);
            assert_eq!(judged.map_err(|r| r.name), rights, "{field}");
        }
    }

    #[test]
    /// A field its kind keeps to some is told to them alone, on each way out: the sync copy's records, an entry sent
    /// live, and what nobody (the public) is told. The creator is told all; a rule this build does not know keeps the
    /// field to the creator; the link as it is now decides, so one who lets go is told no more and one who takes hold
    /// is. A world with no such field has nothing left out, and no closed kind is needed for any of it.
    fn a_field_kept_to_some_is_told_to_them_alone() {
        let h = header();
        let root = h
            .kinds
            .iter()
            .find(|k| k.as_str().starts_with("souls:place@"))
            .unwrap()
            .clone();
        let mut tree = Tree::start(h.zone, root);
        let base = Part::read(
            &fixture_bytes(FIXTURES.iter().find(|(n, _)| *n == "0-base").unwrap().1).unwrap(),
        )
        .unwrap();
        tree.apply(&h, &base).unwrap();
        let id = |n: u64| Id::new(h.zone.scope(), 9_500_000 + n).unwrap();
        let (thing, body, of, owns, owns_next) = (id(1), id(2), id(3), id(4), id(5));
        let (player, other) = (
            Id::new(Scope([9; 16]), 1).unwrap(),
            Id::new(Scope([9; 16]), 2).unwrap(),
        );
        let entry_json = replica::rules::json::parse(
            r#"{"state": {
                "kept": {"n": 30, "audience": {"rule": "owner"}},
                "open": {"n": 31, "audience": {"rule": "everyone"}},
                "odd": {"n": 32, "audience": {"rule": "friends"}},
                "inside": {"n": 33, "audience": {"rule": "everyone"}},
                "named": {"n": 34, "audience": "everyone"},
                "unwritten": {"n": 35}},
              "closed": {"audience": {"rule": "everyone"}, "fields": ["inside"]}}"#,
        )
        .unwrap();
        let closed = Closed::of(&[("souls:key".to_owned(), entry_json)]);
        assert!(closed.is_empty(), "no closed container in this world");
        assert!(!closed.keeps_none());
        // Only a written rule keeps, and `everyone` by its name alone is everyone's.
        let table = closed.kept_of("souls:key").unwrap();
        assert_eq!(table.keys().copied().collect::<Vec<_>>(), vec![30, 32]);
        let zone = h.zone;
        let create = |node, kind: &str, fields: &[(u64, u64)]| Change::Create {
            node,
            kind: Name::new(kind).unwrap(),
            pose: pose(zone, None),
            audience: Audience::Everyone,
            fields: fields.iter().map(|(n, v)| (*n, Value::Uint(*v))).collect(),
        };
        let link = |link, ty: &str, ends| Change::Link {
            link,
            ty: Name::new(ty).unwrap(),
            ends,
            owner: End::First,
            audience: Audience::Everyone,
        };
        let made = |fields: &[(u64, u64)]| {
            changes(
                zone,
                vec![
                    create(thing, THING, fields),
                    create(body, BODY, &[]),
                    link(of, "souls:body-of", [body, player]),
                    link(owns, "souls:owns", [thing, body]),
                ],
            )
        };
        let mut inside = Inside::new(&closed);
        inside.seed(&tree);
        let written = made(&[(30, 5), (31, 1), (32, 2), (33, 3)]);
        assert_eq!(inside.apply_about(&written), None, "nothing is closed");
        tree.apply(&h, &part(&h, tree.next(), vec![made(&[])]))
            .unwrap();
        let soul = |s| Some(Actor::Soul(s));
        let god = Some(Actor::Creator(other));
        // One field asked by its name, as a refusal's words are decided: kept from all but the owner's Soul; a rule
        // not known, from every Soul; an open one, one with no rule written, and a name that is no field, from none.
        let entry_again = replica::rules::json::parse(
            r#"{"state": {"kept": {"n": 30, "audience": {"rule": "owner"}},
                "open": {"n": 31, "audience": {"rule": "everyone"}},
                "odd": {"n": 32, "audience": {"rule": "friends"}},
                "unwritten": {"n": 35}}}"#,
        )
        .unwrap();
        let asked =
            |field, soul| field_kept(&tree, ("souls:key", &entry_again), field, thing, soul);
        assert!(!asked("kept", Some(player)));
        assert!(asked("kept", Some(other)) && asked("kept", None));
        assert!(asked("odd", Some(player)) && asked("odd", Some(other)));
        for open in ["open", "unwritten", "no_field"] {
            assert!(!asked(open, Some(other)) && !asked(open, None), "{open}");
        }
        assert_eq!(closed.kept_from(&tree, soul(player), thing), vec![32]);
        assert_eq!(closed.kept_from(&tree, soul(other), thing), vec![30, 32]);
        assert_eq!(closed.kept_from(&tree, None, thing), vec![30, 32]);
        assert!(closed.kept_from(&tree, god, thing).is_empty());
        assert!(closed.kept_from(&tree, None, body).is_empty());
        // A record of the thing that holds the field, asked for by its hash.
        let w = Withhold::new(closed.clone());
        let record = |fields: &[u64]| {
            let fields = fields.iter().map(|n| (*n, Value::Uint(1))).collect();
            let m = [(1, thing.to_value()), (6, Value::Map(fields))];
            encode(&Value::Map(m.into())).unwrap()
        };
        assert!(w.withholds_record(&tree, soul(other), &record(&[30, 31])));
        assert!(w.withholds_record(&tree, None, &record(&[30, 31])));
        // And a block of the field, or an index over its blocks (`replica::tree`), which name it in key 12.
        for keys in [[14, 15], [10, 11]] {
            let part = |field: u64| {
                let mut m = BTreeMap::from([(1, thing.to_value()), (12, Value::Uint(field))]);
                m.extend(keys.map(|k| (k, Value::Array(Vec::new()))));
                encode(&Value::Map(m)).unwrap()
            };
            assert!(w.withholds_record(&tree, soul(other), &part(30)));
            assert!(w.withholds_record(&tree, None, &part(30)));
            assert!(!w.withholds_record(&tree, soul(player), &part(30)));
            assert!(!w.withholds_record(&tree, soul(other), &part(31)));
        }
        assert!(!w.withholds_record(&tree, soul(player), &record(&[30, 31])));
        assert!(!w.withholds_record(&tree, god, &record(&[30, 31, 32])));
        assert!(!w.withholds_record(&tree, soul(other), &record(&[31, 33])));
        // An entry sent live, and the public's.
        let set = |field, to| Change::Set {
            node: thing,
            field,
            to: Value::Uint(to),
            by: Some(1),
        };
        let fields_of = |e: &Effect| {
            let mut out = Vec::new();
            replica::unnamed::entry_writes(e, &mut |n, f| out.push((n, f)));
            out
        };
        let both = changes(thing, vec![set(30, 6), set(31, 2)]);
        let only = changes(thing, vec![set(30, 7)]);
        assert_eq!(inside.apply_about(&both), None);
        assert!(inside.writes_kept(&both));
        assert_eq!(inside.kept_told(&both), BTreeSet::from([player]));
        assert_eq!(inside.told_kept(&both, Some(player)), Some(both.clone()));
        let cut = inside
            .told_kept(&both, Some(other))
            .expect("the open field");
        assert_eq!(fields_of(&cut), vec![(thing, 31)]);
        assert_eq!(inside.told_kept(&both, None), Some(cut));
        assert_eq!(inside.told_kept(&only, Some(other)), None);
        assert_eq!(inside.told_kept(&only, None), None);
        assert_eq!(inside.told_kept(&only, Some(player)), Some(only.clone()));
        let public = inside.told_kept(&written, None).expect("the things");
        assert_eq!(fields_of(&public), vec![(thing, 31), (thing, 33)]);
        let mut seen = BTreeMap::from([(30, Value::Uint(5)), (31, Value::Uint(1))]);
        inside.unkept(THING, &mut seen);
        assert_eq!(seen.keys().copied().collect::<Vec<_>>(), vec![31]);
        // The link ends: its Soul is told no more. Another takes hold: that one is.
        let ended = changes(thing, vec![Change::Unlink { link: owns }]);
        assert_eq!(inside.apply_about(&ended), None);
        tree.apply(&h, &part(&h, tree.next(), vec![ended])).unwrap();
        assert_eq!(closed.kept_from(&tree, soul(player), thing), vec![30, 32]);
        assert_eq!(inside.told_kept(&only, Some(player)), None);
        assert!(inside.kept_told(&only).is_empty());
        assert!(w.withholds_record(&tree, soul(player), &record(&[30])));
        let taken = changes(thing, vec![link(owns_next, "souls:owns", [thing, other])]);
        assert_eq!(inside.apply_about(&taken), None);
        tree.apply(&h, &part(&h, tree.next(), vec![taken])).unwrap();
        assert_eq!(closed.kept_from(&tree, soul(other), thing), vec![32]);
        assert_eq!(inside.told_kept(&only, Some(other)), Some(only.clone()));
        assert_eq!(inside.kept_told(&only), BTreeSet::from([other]));
        assert!(!w.withholds_record(&tree, soul(other), &record(&[30])));
        // A world whose kinds keep no field: nothing is left out, and nothing is followed.
        let open = Closed::of(&[]);
        assert!(open.keeps_none());
        let mut plain_world = Inside::new(&open);
        plain_world.seed(&tree);
        assert_eq!(plain_world.apply_about(&written), None);
        assert!(!plain_world.writes_kept(&both));
        assert_eq!(plain_world.told_kept(&both, None), Some(both));
        assert!(plain_world.parent.is_empty(), "nothing followed");
        assert!(open.kept_from(&tree, None, thing).is_empty());
        assert!(!Withhold::new(open).withholds_record(&tree, None, &record(&[30])));
    }

    #[test]
    /// A node's record rewritten for a field that names a hidden thing keeps the node's field of tiles, which is an
    /// index of blocks and no record with fields of its own: a Soul whose ground were rewritten so had no ground.
    fn a_record_rewritten_for_a_name_keeps_the_nodes_field_of_tiles() {
        use replica::tree::BIG_FIELD;
        let h = header().beginning(1).unwrap();
        let zone = h.zone;
        let id = |n: u64| Id::new(zone.scope(), 10_197_000 + n).unwrap();
        let (ground, thing) = (id(1), id(2));
        let mut replica = replica::apply::Replica::start(h.stored()).unwrap();
        let tree = replica.tree_for_seal();
        let tile = |k: u64| {
            let rows = vec![k as u8; 2_000];
            Value::Array(vec![
                Value::Uint(k % 8),
                Value::Uint(k / 8),
                Value::Bytes(rows),
            ])
        };
        let names = |n: u64| Value::Array((0..n).map(|_| thing.to_value()).collect());
        let mut made = make(ground, BOX, pose(zone, None));
        if let Change::Create { fields, .. } = &mut made {
            fields.insert(25, Value::Array((0..64).map(tile).collect()));
            fields.insert(26, names(1));
            // One of the same size that names the thing in every row: its record is rewritten.
            fields.insert(27, names(4_000));
        }
        tree.apply(&h, &part(&h, tree.next(), vec![changes(zone, vec![made])]))
            .unwrap();
        let sealed = tree.seal().unwrap();
        let all: BTreeMap<Vec<u8>, Vec<u8>> = sealed
            .nodes
            .iter()
            .map(|(h, b)| (h.to_bytes(), b.clone()))
            .collect();
        let at = sealed.ids.iter().position(|i| *i == (ground, 0)).unwrap();
        let Value::Map(mut m) = decode(&sealed.nodes[at].1).unwrap().value else {
            panic!("a record is a map")
        };
        let tiles = |m: &BTreeMap<u64, Value>| replica::sync::big_field(m, 25).map(<[u8]>::to_vec);
        let was = tiles(&m).expect("a record of its own");
        assert!(encode(&names(4_000)).unwrap().len() >= BIG_FIELD);
        let mut out = Redaction::default();
        let left_out = unnamed(
            &mut m,
            &[thing].into(),
            &mut |h| all.get(h).cloned(),
            &mut out,
        );
        assert_eq!(left_out, Vec::<Vec<u8>>::new());
        assert_eq!(tiles(&m), Some(was));
        let small = |m: &BTreeMap<u64, Value>| match m.get(&6) {
            Some(Value::Map(f)) => f.get(&26).cloned(),
            _ => None,
        };
        assert!(small(&m).is_none_or(|v| !replica::unnamed::names(&v, &|i| i == thing)));
    }

    #[test]
    /// A kind a creator defines in the world: a field that is everyone's is told to everyone; once a revision of the
    /// kind keeps it, the field is kept, for a thing made before that revision too.
    fn a_creators_kind_keeps_what_a_written_rule_says_for_things_made_before_it_too() {
        use replica::kinds::defined;
        let h = header();
        let zone = h.zone;
        let id = |n: u64| Id::new(zone.scope(), 9_600_000 + n).unwrap();
        let (first, second, thing) = (id(1), id(2), id(3));
        let record = |audience: &str| {
            let coins = format!(
                r#""coins":{{"n":28,"type":"int","unit":"count","default":0,"min":0,"max":99{audience}}}"#
            );
            let head =
                r#"{"format":"souls-entry/1","kind":"garden:purse","owner":"thing","state":{"#;
            let tail = r#"},"geometry":{"bounds_mm":[200,200,200]},"text":{"name":"purse"}}"#;
            format!("{head}{coins}{tail}")
        };
        let unwritten = record(r#","audience":{"rule":"everyone"}"#);
        let owners = record(r#","audience":{"rule":"owner"}"#);
        let define = |node, record: &str| Change::Create {
            node,
            kind: Name::new(&defined::kind().0).unwrap(),
            pose: pose(zone, None),
            audience: Audience::Everyone,
            fields: [(defined::ENTRY, Value::Bytes(record.as_bytes().to_vec()))].into(),
        };
        let full = defined::read(unwritten.as_bytes(), &|_| false)
            .unwrap()
            .full;
        let make = Change::Create {
            node: thing,
            kind: Name::new(&full).unwrap(),
            pose: pose(zone, None),
            audience: Audience::Everyone,
            fields: [(28, Value::Uint(1))].into(),
        };
        let set = changes(
            thing,
            vec![Change::Set {
                node: thing,
                field: 28,
                to: Value::Uint(2),
                by: None,
            }],
        );
        let (defined_first, made) = (
            changes(zone, vec![define(first, &unwritten)]),
            changes(zone, vec![make]),
        );
        let revised = changes(zone, vec![define(second, &owners)]);
        // The entries sent, and the public's.
        let mut inside = Inside::new(&Closed::default());
        inside.apply_about(&defined_first);
        inside.apply_about(&made);
        assert!(!inside.writes_kept(&set), "everyone's");
        assert_eq!(inside.told_kept(&made, None), Some(made.clone()));
        inside.apply_about(&revised);
        assert!(inside.writes_kept(&set), "a rule written since");
        assert_eq!(inside.told_kept(&set, None), None, "a thing made before it");
        // The sync copies' table.
        let mut closed = Closed::default();
        learn_entry(&mut closed.kept, None, &defined_first);
        assert!(closed.keeps_none(), "everyone's");
        learn_entry(&mut closed.kept, None, &revised);
        assert!(
            closed
                .kept_of("garden:purse")
                .is_some_and(|f| f.contains_key(&28))
        );
    }
}
