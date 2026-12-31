//! A form's needs checked by the world at commit (#3888): the world is the authority, never the client's check. At
//! an act's commit ([`crate::acts::Acts::start`]), after who may, every need of the form is decided by R2's one
//! evaluator ([`replica::rules::decide_parts`], the function the client's check and a page run in WASM) over the
//! world's own live state: the tree's fields, links and slots, the bodies' seats and hands. An unmet need is refused
//! by its reason's name (`not_linked`, `slot_taken`, ...), with words from the need in the detail ([`words`], #8188),
//! before any effect, walk or reservation. What the form needs of the thing's own fields and links is decided once more
//! as the body's walk to its place ends ([`still`], #9214), and once more as its effects land, when another has changed it
//! since ([`landing`]). A resend of an intent already accepted is not checked again: its run, or its receipt, stands.
//!
//! This module only states the world as R2's input (`{kinds, act, state, asker}`, the asker the world, who sees
//! everything); it decides nothing itself. What it states:
//!
//! - **Nodes**: the thing, every thing argument, the place a `state` need reads through a link, the things in the
//!   actor's hands, and for a `most_per` need the thing's parent and its children of the same kind. Each as `{kind,
//!   fields, links, slots}`: fields by the entry's names (an `enum` by its bare value, a `bool` as true or false, a
//!   `timed` as its three numbers), links by the entry's link names with their far ends (the actor's own Soul stated
//!   as the actor's body, so `end: actor` reads the actor), slots by name with their occupants: a body a seat holds
//!   (B3's table) and the tree's children in that slot.
//! - **The actor**: its body, with its family's hands, each its occupant or null; a two-handed thing fills a second;
//!   and, held in a seat, the posture it holds it in (`fields.posture`: `sit`, `lie` or `stand`, its stance, #7274).
//!
//! `within_reach` is not decided here: commit comes before the form's own walk, and reach is measured by the world's
//! move at its start, from the body's edge (C22, `out-of-reach` by name). The other needs are decided as the form
//! states them, by their own index.
//!
//! **A hand step with no way there** ([`hand_reach`], #4086): a form whose hand step (a `take` or a `put` that names
//! no move, [`Step::Hand`]) has no walk and no move before it is done where the body stands, and nothing after commit
//! measures a reach. So the world measures it at commit, for every such form: a thing beyond the body's reach (a
//! form's reach, `crate::acts::within_reach`) is refused `out_of_reach`, the walk to it named as what would work.
//! A bare `take` of a thing not in the hand is never one now (#4118): its binding walks to the thing first, and the
//! runner measures the reach again at the hand step's contact (`out-of-reach`), so what is left here is a bare `put`
//! and a form done on a thing already held.
//!
//! **The next step as a fact** (#9480). The words' `; next:` and the step a refusal carries beside them
//! ([`Told::next`]) are made of one value, the fix R2 names or the act found here ([`Way`]). The step is stated only
//! when it is one act the asker sends as it is, on the thing asked of, a thing the act was decided with or its own body,
//! and these same rules, asked of that act on the same input, find nothing against it by what everyone may see
//! ([`Asked::act_now`]); or the seconds after which the world itself meets the need. Anything else (a thing to find, a
//! hand to empty, an argument to choose, another Soul's act) stays in the words alone.
//!
//! Deterministic: ordered maps only, no clock but the world's `now`, no float.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use replica::effects::{Effect, Refusal, Told};
use replica::encode::{Name, Value as Cbor};
use replica::ids::Id;
use replica::intents::{FindIn, NEXT_STEP, NextStep, Said, StepArg};
use replica::pose::Vec3;
use replica::rules::json::Value;
use replica::rules::{REASONS, decide_parts, ties_to};
use replica::time::Micros;
use replica::tree::Tree;
use replica::who_may::who_may_parts;
use replica::world_model::Audience;
use sim::forms::amounts::{ends_now, field_now, in_slot_now, kind_now, made_now};
use skills::form_runner::{Arg, Args, Step};

use crate::bodies::Bodies;
use crate::closed::{Entries, InView};

/// The type of a body's link to its Soul (contract T2).
const BODY_OF: &str = "souls:body-of";

/// The need the world leaves to the move (see the module doc).
const AT_THE_MOVE: &str = "within_reach";

/// A node's key in R2's input: its whole id, so two nodes never share one.
fn key(id: Id) -> String {
    let s = id.scope().0;
    let mut out = String::with_capacity(48);
    for b in s {
        out.push_str(&format!("{b:02x}"));
    }
    out.push(':');
    out.push_str(&id.counter().to_string());
    out
}

fn plain(kind: &str) -> &str {
    kind.split_once('@').map_or(kind, |(p, _)| p)
}

/// The kind a form's link is named by: its entry's (#7616), as its link effect names it and who-may reads it
/// (`sim::forms::may`), so a thing that borrows an entry holds the links that entry's forms made; the node's own kind
/// only for an entry that names none.
fn link_kind<'a>(entry: &'a Value, node_kind: &'a str) -> &'a str {
    entry
        .get("kind")
        .and_then(Value::str)
        .unwrap_or_else(|| plain(node_kind))
}

fn int(v: &Cbor) -> Option<i128> {
    match v {
        Cbor::Uint(n) => Some(i128::from(*n)),
        Cbor::Nint(n) => Some(-1 - i128::from(*n)),
        _ => None,
    }
}

/// A stored field as R2 reads it, by the entry's type for it. Words are never read: a text field reads as its words'
/// reference once written (`{21: id}`, K16) and null once cleared (`{}`), as the candidate checker reads it (#3911), so
/// a need on `not: null` tells set from empty on the world as on the client (#5964).
fn field(def: &Value, v: &Cbor, now: Micros) -> Option<Value> {
    match (def.get("type").and_then(Value::str), v) {
        (Some("text"), Cbor::Map(m)) => Some(
            m.get(&replica::audience::REFERENCE)
                .and_then(|r| replica::effects::read_id(r).ok())
                .map_or(Value::Null, |id| Value::s(&replica::world_model::show(id))),
        ),
        (Some("bool"), v) => int(v).map(|n| Value::Bool(n != 0)),
        (Some("enum"), Cbor::Text(n)) => {
            let s = n.as_str();
            Some(Value::s(s.split_once(':').map_or(s, |(_, b)| b)))
        }
        (Some("timed"), Cbor::Array(a)) => match a.as_slice() {
            [value, per_s, set_us] => Some(Value::object([
                ("value", Value::Int(int(value)?)),
                ("per_s", Value::Int(int(per_s)?)),
                ("set_us", Value::Int(int(set_us)?)),
            ])),
            _ => None,
        },
        (Some("timed"), v) => Some(Value::object([
            ("value", Value::Int(int(v)?)),
            ("per_s", Value::Int(0)),
            ("set_us", Value::Int(i128::from(now))),
        ])),
        (_, v) => int(v).map(Value::Int),
    }
}

/// The world's input to R2, built for one act.
struct State<'a> {
    tree: &'a Tree,
    bodies: Option<&'a Bodies>,
    kinds: &'a Value,
    /// The actor's body and its Soul.
    body: Id,
    soul: Option<Id>,
    /// What this tick's acts already wrote, not in the tree yet (#9210): what the actor's hands hold is read after it, so
    /// a Soul that asks twice in one tick is answered the second time by what the first gave it, or took from it.
    out: &'a [Effect],
    /// The things' own fields and links are read after `out` too: asked as an act's effects land ([`landing`]). Then who is
    /// in each place of this thing, by slot, is as given, where it is.
    others: Option<(Id, &'a BTreeMap<u64, Vec<Id>>)>,
    now: Micros,
    nodes: BTreeMap<String, Value>,
    /// The records of the kinds the world defines that the act reads (a creator's, #7636), by plain name: R2 reads
    /// them as it reads the world's entries.
    defined: BTreeMap<String, Value>,
    /// #8761: the links, as `(node, link name)`, with an end the asker could not read by looking: a link of another
    /// audience than everyone's or the asker's own, as who may reads it (`sim::forms::may`). R2 judges by every end,
    /// whatever its audience; a refusal's words name the ends of none of these.
    hidden: RefCell<Hidden>,
}

/// How many of the things in a taken place are looked at for one the asker can take out.
const FILLING_MOST: usize = 12;

/// The links whose ends a refusal does not name, as `(node, link name)`.
type Hidden = BTreeSet<(String, String)>;

/// What is in a taken place: the things the reader may be told of, and those of them the asker may take out.
type Filling<'a> = (&'a [Value], &'a [Value]);

impl State<'_> {
    /// #8761: whether the links of type `ty` at `id` that this tick's entries `out` write are all ones the asker could
    /// read by looking, and there is one: false when none is found, so a link read from nowhere is never public.
    fn written_seen(&self, out: &[Effect], id: Id, ty: &str) -> bool {
        use replica::effects::{Body, Change};
        let mut links = out
            .iter()
            .filter_map(|e| match &e.body {
                Body::Changes(cs) => Some(cs.iter().map(|c| &c.change)),
                _ => None,
            })
            .flatten()
            .filter_map(|c| match c {
                Change::Link {
                    ty: t,
                    ends,
                    audience,
                    ..
                } if t.as_str() == ty && ends.contains(&id) => Some(*audience),
                _ => None,
            })
            .peekable();
        links.peek().is_some() && links.all(|a| self.sees(a))
    }

    /// Whether the asker (the actor's Soul, or its body with none) reads a record of audience `a` by looking.
    fn sees(&self, a: Audience) -> bool {
        match a {
            Audience::Everyone => true,
            Audience::Of(of) => Some(of) == self.soul || of == self.body,
        }
    }

    fn entry(&self, kind: &str) -> Option<&Value> {
        self.kinds.get(plain(kind))
    }

    /// Argument `a` as R2 reads it, the thing it names added.
    fn given(&mut self, a: &Arg) -> Value {
        match a {
            Arg::Name(n) => Value::s(n),
            Arg::Node(id) => {
                self.add(*id);
                Value::Str(key(*id))
            }
            // A slot of another thing is R2's `{node, slot}`, the slot by its name in that thing's entry (E14b).
            Arg::Slot(id, n) => {
                self.add(*id);
                let name = self
                    .tree
                    .handle(*id)
                    .and_then(|h| self.tree.node(h))
                    .and_then(|t| {
                        // A kind the world defines is read from its record, as [`Self::record`] does (#11233).
                        let entry = self
                            .entry(import_eden::entry_name(t.kind().as_str(), t.fields()))
                            .map(std::borrow::Cow::Borrowed)
                            .or_else(|| {
                                replica::kinds::defined::entry_named(self.tree, t.kind().as_str())
                                    .map(std::borrow::Cow::Owned)
                            })?;
                        let at = usize::try_from(*n).ok()?.checked_sub(1)?;
                        let (name, _) = entry.get("slots")?.obj()?.get(at)?;
                        Some(name.clone())
                    })
                    .unwrap_or_else(|| n.to_string());
                Value::Obj(vec![
                    ("node".into(), Value::Str(key(*id))),
                    ("slot".into(), Value::Str(name)),
                ])
            }
            Arg::Text(id) => Value::Str(key(*id)),
            Arg::Int(n) => Value::Int(i128::from(*n)),
        }
    }

    /// The far end of a link as R2 reads it: the actor's own Soul is the actor (its body).
    fn end(&self, other: Id) -> Value {
        if Some(other) == self.soul {
            Value::Str(key(self.body))
        } else {
            Value::Str(key(other))
        }
    }

    /// Node `id` as `{kind, fields, links, slots}`, added once; a node not in the tree is left out.
    fn add(&mut self, id: Id) {
        let k = key(id);
        if self.nodes.contains_key(&k) || id == self.body {
            return;
        }
        if let Some(out) = self.record(id) {
            self.nodes.insert(k, Value::Obj(out));
        } else if let Some(kind) = kind_now(self.tree, self.out, id) {
            let kind = plain(kind.as_str()).to_owned();
            self.nodes
                .insert(k, Value::object([("kind", Value::s(&kind))]));
        }
        if let Some(n) = self.tree.handle(id).and_then(|h| self.tree.node(h)) {
            let kind = plain(import_eden::entry_name(n.kind().as_str(), n.fields())).to_owned();
            if self.entry(&kind).is_none()
                && !self.defined.contains_key(&kind)
                && let Some(e) = replica::kinds::defined::entry_named(self.tree, n.kind().as_str())
            {
                self.defined.insert(kind, e);
            }
        }
    }

    /// Whole-number field `name` of thing `id` of entry `entry` as it stands, its first value when none is stated.
    fn count_of(&self, id: Id, entry: &Value, name: &str) -> Option<i128> {
        let record = Value::Obj(self.record(id)?);
        let int = |v: Option<&Value>| match v {
            Some(Value::Int(n)) => Some(*n),
            _ => None,
        };
        int(record.get("fields").and_then(|f| f.get(name)))
            .or_else(|| int(entry.get("state")?.get(name)?.get("default")))
    }

    /// Field `name` of node `id` reads as `v`.
    fn set_field(&mut self, id: Id, (name, v): (String, Value)) {
        if let Some(Value::Obj(n)) = self.nodes.get_mut(&key(id))
            && let Some((_, Value::Obj(fields))) = n.iter_mut().find(|(k, _)| k == "fields")
        {
            fields.retain(|(k, _)| *k != name);
            fields.push((name, v));
        }
    }

    /// Puts the entries of the kinds of the nodes read so far into `by_kind`, those it lacks: the world's, or one the
    /// world itself defines.
    fn kinds_into(&self, by_kind: &mut Vec<(String, Value)>) {
        for n in self.nodes.values() {
            if let Some(k) = n.get("kind").and_then(Value::str)
                && !by_kind.iter().any(|(x, _)| x == k)
                && let Some(e) = self.kinds.get(k).or_else(|| self.defined.get(k))
            {
                by_kind.push((k.to_owned(), e.clone()));
            }
        }
    }

    /// The things in the place `verdict` finds taken (#9480), at most [`FILLING_MOST`]: those the asker may be told of
    /// ([`crate::closed::Closed::tells_of`]). None when a body it may be told of is there and no such thing: a body
    /// leaves by itself. Empty when it may be told of nothing there, be it a body or a thing: the words are then the
    /// same for both. With them, those the asker may take out: none that is another Soul's alone, whose take is refused
    /// `object.private`. The refusal of an act the world starts (`by_world`) is everyone's to read, so only what
    /// everyone may be told of is in it.
    fn filling(
        &self,
        state: &Value,
        verdict: &Value,
        closed: &crate::closed::Closed,
        by_world: bool,
    ) -> Option<(Vec<Id>, Vec<Id>)> {
        let d = verdict.get("detail")?;
        let slots = (state.get("nodes")?.get(d.get("node")?.str()?)?).get("slots")?;
        let within = slots.get(d.get("slot")?.str()?)?.arr()?;
        let to = (!by_world).then_some(self.body);
        let told = |id: &Id| self.tree.handle(*id).is_some() && closed.tells_of(self.tree, *id, to);
        let soul = self.soul.unwrap_or(self.body);
        let usable = |id: &Id| replica::who_may::private_to(self.tree, *id, soul).is_none();
        let is_body = |id: &Id| {
            let links = self.tree.links_at(*id);
            links.iter().any(|e| self.tree.ty(e).as_str() == BODY_OF)
                || (self.bodies).is_some_and(|b| b.runner.controller.claims(*id).is_some())
        };
        let seen = within.iter().filter_map(Value::str).filter_map(unkey);
        let (bodies, things): (Vec<Id>, Vec<Id>) = seen.filter(told).partition(is_body);
        let take: Vec<Id> = (things.iter().copied().filter(usable))
            .take(FILLING_MOST)
            .collect();
        let there: Vec<Id> = things.into_iter().take(FILLING_MOST).collect();
        (bodies.is_empty() || !there.is_empty()).then_some((there, take))
    }

    /// Takes `ends` out of link `name` in the record of node `id`: for this act they are not at it.
    fn leave_out(&mut self, id: Id, name: &str, ends: &[Id]) {
        let gone: Vec<Value> = ends.iter().map(|e| self.end(*e)).collect();
        let Some(Value::Obj(record)) = self.nodes.get_mut(&key(id)) else {
            return;
        };
        for (_, of) in record
            .iter_mut()
            .filter(|(k, _)| k == "links" || k == "owned")
        {
            if let Value::Obj(links) = of
                && let Some((_, Value::Arr(at))) = links.iter_mut().find(|(k, _)| k == name)
            {
                at.retain(|e| !gone.contains(e));
            }
        }
    }

    /// Node `id` as `{kind, fields, links, owned, slots}` (`owned`: of `links`, the ends of those it made itself, #9211);
    /// `None` for a node not in the tree.
    fn record(&self, id: Id) -> Option<Vec<(String, Value)>> {
        let n = self.tree.handle(id).and_then(|h| self.tree.node(h))?;
        // The entry the node goes by (#3980): one it borrows (field 27) names its fields, else its kind's.
        let kind = plain(import_eden::entry_name(n.kind().as_str(), n.fields())).to_owned();
        let mut out = vec![("kind".to_owned(), Value::s(&kind))];
        // #9211: a body has hands, by which the rules know it for no thing. What another's hold is not said here.
        if id != self.body && soul_of(self.tree, id).is_some() {
            out.push(("hands".to_owned(), Value::Obj(Vec::new())));
        }
        // A kind the world defines is read from its record as the world holds it (#7636), as `acts::entry_in` does.
        let entry = self
            .entry(&kind)
            .map(std::borrow::Cow::Borrowed)
            .or_else(|| {
                replica::kinds::defined::entry_named(self.tree, n.kind().as_str())
                    .map(std::borrow::Cow::Owned)
            });
        if let Some(entry) = entry {
            let stored = n.fields();
            let mut fields = Vec::new();
            for (name, def) in entry.get("state").and_then(Value::obj).unwrap_or(&[]) {
                let num = match def.get("n") {
                    Some(Value::Int(n)) => u64::try_from(*n).ok(),
                    _ => None,
                };
                let v = num.and_then(|n| match self.others.is_some() {
                    true => field_now(self.tree, self.out, id, n).map(std::borrow::Cow::Owned),
                    false => stored.get(&n).map(std::borrow::Cow::Borrowed),
                });
                if let Some(v) = v.and_then(|v| field(def, &v, self.now)) {
                    fields.push((name.clone(), v));
                }
            }
            let (mut links, mut owned) = (Vec::new(), Vec::new());
            for (name, _) in entry.get("links").and_then(Value::obj).unwrap_or(&[]) {
                let ty = replica::audience::link_type(&kind, name);
                let out = if self.others.is_some() { self.out } else { &[] };
                let all = ends_now(self.tree, out, id, &ty);
                // #8761: a holder the asker could not read by looking is never named. A link the tree does not hold
                // yet (written this tick) keeps the audience its entry in `out` gives it; one whose entry is not
                // found there is kept as private, never as public.
                let at: Vec<_> = self
                    .tree
                    .links_at(id)
                    .iter()
                    .filter(|e| self.tree.ty(e).as_str() == ty)
                    .collect();
                let unread = all.iter().any(|o| !at.iter().any(|e| e.other == *o));
                if (unread && !self.written_seen(out, id, &ty))
                    || at.iter().any(|e| !self.sees(e.audience))
                {
                    self.hidden.borrow_mut().insert((key(id), name.clone()));
                }
                let all =
                    replica::who_may::owner_by_mark(self.tree, id, &entry, &ty).unwrap_or(all);
                let ends =
                    |ends: Vec<Id>| Value::Arr(ends.into_iter().map(|e| self.end(e)).collect());
                let made = Name::new(&ty)
                    .map(|ty| made_now(self.tree, out, id, &ty))
                    .unwrap_or_default();
                links.push((name.clone(), ends(all)));
                owned.push((name.clone(), ends(made)));
            }
            let children: Vec<(Option<u64>, Id)> = self
                .tree
                .handle(id)
                .and_then(|h| self.tree.children(h))
                .unwrap_or(&[])
                .iter()
                .filter_map(|c| self.tree.node(*c))
                .map(|c| (c.slot(), c.id()))
                .collect();
            let mut slots = Vec::new();
            for (i, (name, _)) in entry
                .get("slots")
                .and_then(Value::obj)
                .unwrap_or(&[])
                .iter()
                .enumerate()
            {
                let slot = i as u64 + 1;
                if let Some((at, others)) = self.others
                    && at == id
                    && let Some(others) = others.get(&slot)
                {
                    let others = others.iter().map(|o| Value::Str(key(*o))).collect();
                    slots.push((name.clone(), Value::Arr(others)));
                    continue;
                }
                let mut in_it: Vec<Value> = Vec::new();
                // Every body in it: a slot of several places holds several (E16).
                for b in self
                    .bodies
                    .map(|b| b.slots.holders_in(id, slot))
                    .unwrap_or_default()
                {
                    in_it.push(Value::Str(key(b)));
                }
                for (s, c) in &children {
                    let c = Value::Str(key(*c));
                    if *s == Some(slot) && !in_it.contains(&c) {
                        in_it.push(c);
                    }
                }
                slots.push((name.clone(), Value::Arr(in_it)));
            }
            out.push(("fields".into(), Value::Obj(fields)));
            out.push(("links".into(), Value::Obj(links)));
            out.push(("owned".into(), Value::Obj(owned)));
            out.push(("slots".into(), Value::Obj(slots)));
            // Its pending timers and, for a ride under way, when its trip ends (#8184): the world's own next changes of
            // its fields, so a refusal says when waiting is the way out. A timer is named by its form as the world pins
            // it (`ns:form`); R2 reads the entry's own name.
            let timers: Vec<Value> = self
                .tree
                .timers_on(id)
                .map(|(t, s)| {
                    Value::object([
                        ("id", Value::Str(key(t))),
                        (
                            "form",
                            Value::s(
                                s.name
                                    .as_str()
                                    .rsplit_once(':')
                                    .map_or(s.name.as_str(), |(_, f)| f),
                            ),
                        ),
                        ("due_us", Value::Int(i128::from(s.due))),
                    ])
                })
                .collect();
            if !timers.is_empty() {
                out.push(("timers".into(), Value::Arr(timers)));
            }
            if let Some(at) = self.bodies.and_then(|b| b.slots.trip_ends_at(id, self.now)) {
                out.push(("trip_ends_us".into(), Value::Int(i128::from(at))));
            }
        }
        Some(out)
    }

    /// The actor's body: its family's hands, each its occupant (a child of the hand's slot) or null. A hand that is not
    /// free by [`sim::slots::hands::free_of`] holds what takes it: a two-handed thing held fills a second hand, and a
    /// crew's load or a part held up the hands its grip takes (#8867), so a need of a free hand is decided as a take
    /// is. Returns what the hands hold, a load not among them: it is the crew's, never the actor's to put or use.
    fn actor(&mut self) -> Vec<Id> {
        let all: Vec<sim::slots::hands::Hand> = self
            .bodies
            .and_then(|b| b.runner.controller.claims(self.body))
            .map(|c| sim::slots::hands::hands(c.family()))
            .unwrap_or_default();
        let in_slot = |slot: u64| in_slot_now(self.tree, self.out, self.body, slot);
        let held: Vec<Option<Id>> = all.iter().map(|h| in_slot(h.slot)).collect();
        let things: Vec<Id> = held.iter().flatten().copied().collect();
        let two = |s: &Self, t: Id| two_handed(s.tree, s.out, s.kinds, t);
        let on = sim::slots::hands::on_load(self.tree, self.body);
        let free = sim::slots::hands::free_of(
            &all,
            in_slot,
            |t| if two(self, t) { 2 } else { 1 },
            on.map_or(0, |on| on.hands),
        );
        let two_handed: Vec<Id> = things.iter().filter(|t| two(self, **t)).copied().collect();
        let hands = hands_read(&all, &held, &free, &two_handed);
        // A body that is a node of the tree is read as one (a form done on the body itself reads its kind).
        let mut out = self
            .record(self.body)
            .unwrap_or_else(|| vec![("kind".into(), Value::s("souls:body"))]);
        out.push(("hands".into(), Value::Obj(hands)));
        // A body a seat holds: the posture it holds it in, its `posture` field, so the rules give it its own seat only
        // for the posture a form asks (#7274, `sim::forms`).
        if let Some(stance) = self.bodies.and_then(|b| b.slots.stance(self.body)) {
            let word = match stance {
                sim::controller::Stance::Stand => "stand",
                sim::controller::Stance::Sit => "sit",
                sim::controller::Stance::Lie => "lie",
            };
            match out.iter_mut().find(|(k, _)| k == "fields") {
                Some((_, Value::Obj(fields))) => {
                    fields.retain(|(k, _)| k != "posture");
                    fields.push(("posture".into(), Value::s(word)));
                }
                _ => out.push((
                    "fields".into(),
                    Value::Obj(vec![("posture".into(), Value::s(word))]),
                )),
            }
        }
        self.nodes.insert(key(self.body), Value::Obj(out));
        things
    }
}

/// What a hand that is on a crew's load, or on a part held up, reads as to R2 (#8867): full, holding nothing of its own.
/// Not the load's id: the load is its crew's, so `who: holder` and a choice among things in hand never take it for the
/// actor's.
fn load_in_hand() -> Value {
    Value::Bool(true)
}

/// Whether thing `t` of `tree` is held in two hands, by the `motion` of the entry (of `kinds`, by plain name) it goes by,
/// as its record is read (#8935): the one it borrows (field 27), else its own kind's. One `out` made is asked by its kind.
fn two_handed(tree: &Tree, out: &[Effect], kinds: &Value, t: Id) -> bool {
    let Some(own) = kind_now(tree, out, t) else {
        return false;
    };
    let entry = |kind: &str| kinds.get(plain(kind));
    let borrowed = tree.handle(t).and_then(|h| tree.node(h));
    borrowed
        .and_then(|n| entry(import_eden::entry_name(own.as_str(), n.fields())))
        .or_else(|| entry(own.as_str()))
        .and_then(|e| e.get("motion"))
        .and_then(|m| m.get("how"))
        .and_then(Value::str)
        == Some("two_hands")
}

/// The actor's hands as R2 reads them (#8867), each by its slot: what the hand's slot holds (`held`), else, for a hand
/// that is not `free`, the two-handed thing held in another hand that takes it too (of `two_handed`, in order), else
/// [`load_in_hand`]; a free hand null.
fn hands_read(
    all: &[sim::slots::hands::Hand],
    held: &[Option<Id>],
    free: &[sim::slots::hands::Hand],
    two_handed: &[Id],
) -> Vec<(String, Value)> {
    let mut second = two_handed.iter();
    all.iter()
        .zip(held)
        .map(|(h, t)| {
            let v = match t {
                Some(t) => Value::Str(key(*t)),
                None if free.iter().any(|f| f.slot == h.slot) => Value::Null,
                None => second
                    .next()
                    .map_or_else(load_in_hand, |t| Value::Str(key(*t))),
            };
            (h.slot.to_string(), v)
        })
        .collect()
}

/// The form with the needs the world leaves to the move taken out, and the index each kept need had.
fn decided_needs(entry: &Value, form: &str) -> Option<(Value, Vec<usize>)> {
    let f = entry.get("forms")?.get(form)?;
    let needs = f.get("needs").and_then(Value::arr)?;
    if !needs
        .iter()
        .any(|n| n.get("need").and_then(Value::str) == Some(AT_THE_MOVE))
    {
        return None;
    }
    let kept: Vec<usize> = (0..needs.len())
        .filter(|i| needs[*i].get("need").and_then(Value::str) != Some(AT_THE_MOVE))
        .collect();
    let mut e = entry.clone();
    if let Value::Obj(o) = &mut e
        && let Some((_, Value::Obj(fs))) = o.iter_mut().find(|(k, _)| k == "forms")
        && let Some((_, Value::Obj(fo))) = fs.iter_mut().find(|(k, _)| k == form)
        && let Some((_, Value::Arr(ns))) = fo.iter_mut().find(|(k, _)| k == "needs")
    {
        *ns = kept.iter().map(|i| needs[*i].clone()).collect();
    }
    Some((e, kept))
}

/// The needs that read the thing's own fields and links, asked again as a walk to it ends ([`still`], #9214), as is a
/// need that a place the act does not take itself is free. The rest are the body's own (its hands), which a walk does not
/// change, or of the place the act takes, which the sit itself asks.
const OF_THE_THING: [&str; 8] = [
    "state", "linked", "unlinked", "enough", "room", "sum", "any", "most_per",
];

/// Whether what form `form` needs of the thing's own fields and links, and that its places `empty` (by slot) are free,
/// still holds as `body` gets there (#9214): as [`check`], on the thing as it is now, the refusal's words saying it
/// changed during the walk.
#[allow(clippy::too_many_arguments)]
pub fn still(
    tree: &Tree,
    bodies: Option<&Bodies>,
    entries: Entries<'_>,
    out: &[Effect],
    body: Id,
    node: Id,
    entry: &Value,
    form: &str,
    args: &Args,
    empty: &BTreeSet<u64>,
    now: Micros,
) -> Result<(), Told> {
    let e = of_the_thing(entry, form, node, args, |slot| empty.contains(&slot));
    check(tree, bodies, entries, out, body, node, &e, form, args, now)
        .map_err(|r| changed(r, "while you were on your way"))
}

/// Whether what form `form` needs of the thing's own fields and links still holds as its effects land (#9214): as
/// [`still`], on the thing as this tick's entries leave it, those of an act that landed just before counted, and on who
/// `world` says is in each place the act needs free and does not take itself. No body's hands are read: none of these
/// needs asks for them.
pub fn landing(
    world: On<'_>,
    body: Id,
    node: Id,
    (entry, form, args): (&Value, &str, &Args),
    now: Micros,
) -> Result<(), Told> {
    source_shown(world, body, (entry, form, args))?;
    let asked = |slot| world.4.is_some_and(|others| others.contains_key(&slot));
    let e = of_the_thing(entry, form, node, args, asked);
    decide(world, body, node, &e, form, args, now).map_err(|r| changed(r, "before you were done"))
}

/// Whether `body` would meet what form `form` of `entry` needs once `out` is written (#11564), as [`check`], on the fields
/// and links that `out` leaves. What a body comes to by itself is not asked: to walk there, and to put down what it holds.
pub fn once_written(
    (tree, bodies, entries, out): (&Tree, Option<&Bodies>, Entries<'_>, &[Effect]),
    body: Id,
    node: Id,
    (entry, form): (&Value, &str),
    now: Micros,
) -> Result<(), Told> {
    let mut e = entry.clone();
    if let Value::Obj(o) = &mut e
        && let Some((_, Value::Obj(fs))) = o.iter_mut().find(|(k, _)| k == "forms")
        && let Some((_, Value::Obj(f))) = fs.iter_mut().find(|(k, _)| k == form)
        && let Some((_, Value::Arr(needs))) = f.iter_mut().find(|(k, _)| k == "needs")
    {
        needs.retain(|n| match n.get("need").and_then(Value::str) {
            Some("within_reach") => false,
            Some("hand") => n.get("holds").is_some(),
            _ => true,
        });
    }
    let (args, others) = (Args::new(), BTreeMap::new());
    let world = (tree, bodies, entries, out, Some(&others));
    source_shown(world, body, (&e, form, &args))?;
    decide(world, body, node, &e, form, &args, now)
}

/// Why form `form` may not move the thing's count `field` by `by` now (#9940), as an unmet need of it: the room for the
/// move, in the words of any other need and with the act that makes it. `None` when there is room, or no such limit.
#[allow(clippy::too_many_arguments)]
pub fn past_limit(
    tree: &Tree,
    bodies: Option<&Bodies>,
    entries: Entries<'_>,
    out: &[Effect],
    body: Id,
    node: Id,
    (entry, form, args): (&Value, &str, &Args),
    (field, by): (u64, i64),
    now: Micros,
) -> Option<Told> {
    let numbered = |d: &Value| d.get("n") == Some(&Value::Int(i128::from(field)));
    let state = entry.get("state")?.obj()?;
    let (name, def) = state.iter().find(|(_, d)| numbered(d))?;
    let limit = |k: &str| match def.get(k) {
        Some(Value::Int(v)) => Some(*v),
        _ => None,
    };
    let (word, bound) = match by > 0 {
        true => ("at_most", limit("max")?),
        false => ("at_least", limit("min").unwrap_or(0)),
    };
    let need = Value::object([
        ("need", Value::s("state")),
        ("field", Value::s(name)),
        (word, Value::Int(bound - i128::from(by))),
    ]);
    let mut e = entry.clone();
    if let Value::Obj(o) = &mut e
        && let Some((_, Value::Obj(fs))) = o.iter_mut().find(|(k, _)| k == "forms")
        && let Some((_, Value::Obj(f))) = fs.iter_mut().find(|(k, _)| k == form)
    {
        f.retain(|(k, _)| k != "needs");
        f.push(("needs".to_owned(), Value::Arr(vec![need])));
    }
    check(tree, bodies, entries, out, body, node, &e, form, args, now).err()
}

/// Whether the thing form `form` ties its own to (#9211) is one everyone may be told of: the tie is everyone's. Asked as
/// the act is, and again as it lands.
///
/// - One that is gone, or that the Soul of `body` is not shown (it is kept from it by a closed container, or shown to
///   others alone), is answered in one way, so that the answer never tells which.
/// - One shown to that Soul and not to everyone is refused as no thing to tie to. One in a closed container the Soul sees
///   into is: who does not see into it is not told of the link either ([`crate::closed`]).
fn source_shown(
    (tree, _, Entries { closed, .. }, out, _): On<'_>,
    body: Id,
    (entry, form, args): (&Value, &str, &Args),
) -> Result<(), Told> {
    // A body with no Soul is asked as itself, as everywhere ([`crate::closed::Closed::sight`]).
    let soul = soul_of(tree, body).unwrap_or(body);
    // Whether it, or something it is in, is shown to some alone.
    let private = |id: Id| {
        let node = |id: Id| tree.node(tree.handle(id)?);
        std::iter::successors(node(id), |n| node(n.parent()?))
            .any(|n| n.audience() != Audience::Everyone)
    };
    let refuse = |name, detail| Err(Told::from(Refusal { name, detail }));
    for tie in effects(entry, form) {
        let Some(Arg::Node(id)) = ties_to(tie).and_then(|arg| args.get(arg)) else {
            continue;
        };
        let id = *id;
        if closed.sight((tree, out), id, soul) != InView::Shown {
            return refuse("thing-missing", crate::acts::gone_words(id));
        }
        if private(id) {
            let detail = format!(
                "{} is not shown to everyone, and everyone sees what a thing is tied to; next: ask again with a thing \
                 everyone sees",
                replica::world_model::show(id)
            );
            return refuse("bad_input", detail);
        }
    }
    Ok(())
}

/// The effects of form `form` of `entry`.
fn effects<'a>(entry: &'a Value, form: &str) -> &'a [Value] {
    let of = || entry.get("forms")?.get(form)?.get("effects")?.arr();
    of().unwrap_or(&[])
}

/// The Soul of `body`, if it has one.
fn soul_of(tree: &Tree, body: Id) -> Option<Id> {
    let mut links = tree.links_at(body).iter();
    links
        .find(|e| tree.ty(e).as_str() == BODY_OF)
        .map(|e| e.other)
}

/// `entry` with only the needs of `form` that read `node`'s own fields and links ([`OF_THE_THING`]), or that a place of
/// it is free which `asked` holds, by its slot.
fn of_the_thing(
    entry: &Value,
    form: &str,
    node: Id,
    args: &Args,
    asked: impl Fn(u64) -> bool,
) -> Value {
    let mut e = entry.clone();
    if let Value::Obj(o) = &mut e
        && let Some((_, Value::Obj(fs))) = o.iter_mut().find(|(k, _)| k == "forms")
        && let Some((_, Value::Obj(f))) = fs.iter_mut().find(|(k, _)| k == form)
        && let Some((_, Value::Arr(needs))) = f.iter_mut().find(|(k, _)| k == "needs")
    {
        needs.retain(|n| {
            let need = n.get("need").and_then(Value::str);
            need.is_some_and(|n| OF_THE_THING.contains(&n))
                || sim::forms::touch::place_needed(n, entry, node, args).is_some_and(&asked)
        });
    }
    e
}

/// What to do next about a thing that changed under an act, when its refusal names no step.
const LOOK_AGAIN: &str = "look at it again and ask for what it offers now";

/// The refusal `name` whose words are `said`, whole and in their parts, with its step as a fact (`next`).
fn told_in(name: &'static str, said: Said, next: Option<Box<NextStep>>) -> Told {
    Told {
        refusal: Refusal {
            name,
            detail: said.words(),
        },
        place: None,
        next,
        said: Some(Box::new(said)),
    }
}

/// Refusal `t` of a need that held when the act was asked: it says so, and what to do next (its own step, if it has
/// one).
fn changed(t: Told, when: &str) -> Told {
    let r = &t.refusal;
    // The words' own step, by the parts they were made of.
    if let Some(p) = t.parts() {
        let mut said = p.clone();
        said.what = format!("it changed {when}: {}", said.what);
        said.step.get_or_insert_with(|| LOOK_AGAIN.to_owned());
        return told_in(r.name, said, t.next);
    }
    let next = match r.detail.contains(NEXT_STEP) {
        true => String::new(),
        false => format!("{NEXT_STEP}{LOOK_AGAIN}"),
    };
    let refusal = Refusal {
        name: r.name,
        detail: format!("it changed {when}: {}{next}", r.detail),
    };
    Told { refusal, ..t }
}

/// Whether `body` meets every need of form `form` of `entry` (the thing `node`'s kind, with the act's complete
/// arguments `args`) as the world stands: `Ok`, or the first unmet need refused by its reason's name, with words from
/// the need in the detail ([`words`]). A need R2 cannot decide on the world's input is not
/// refused here (`unknown`). `out` is what this tick's acts wrote so far, not in the tree yet: what it puts in the
/// actor's hands counts as held. See the module doc.
#[allow(clippy::too_many_arguments)]
pub fn check(
    tree: &Tree,
    bodies: Option<&Bodies>,
    entries: Entries<'_>,
    out: &[Effect],
    body: Id,
    node: Id,
    entry: &Value,
    form: &str,
    args: &Args,
    now: Micros,
) -> Result<(), Told> {
    let world = (tree, bodies, entries, out, None);
    source_shown(world, body, (entry, form, args))?;
    decide(world, body, node, entry, form, args, now)
}

/// Whether a `part` or a `slot` argument form `f` takes lists its choices (`of`), so R2 is asked though the form needs
/// nothing.
fn lists_places(f: &Value) -> bool {
    f.get("takes")
        .and_then(Value::obj)
        .unwrap_or(&[])
        .iter()
        .any(|(_, t)| {
            matches!(t.get("type").and_then(Value::str), Some("part" | "slot"))
                && t.get("of").is_some()
        })
}

/// Whether `args` gives a `part` argument of form `form` a name its own list (`of`) does not have: refused by R2 with
/// what the list has ([`check`]), before the name is looked for among the thing's places.
pub(crate) fn place_not_listed(entry: &Value, form: &str, args: &Args) -> bool {
    args.iter().any(|(key, a)| {
        let take = entry
            .get("forms")
            .and_then(|f| f.get(form))
            .and_then(|f| f.get("takes"))
            .and_then(|t| t.get(key))
            .filter(|t| t.get("type").and_then(Value::str) == Some("part"));
        let of = take.and_then(|t| t.get("of")).and_then(Value::arr);
        match (of, a) {
            (Some(of), Arg::Name(n)) => !of.iter().any(|x| x.str() == Some(n.as_str())),
            _ => false,
        }
    })
}

/// The world an act's needs are decided on: its tree, its bodies, the kinds' entries and what this tick wrote. As an act
/// lands ([`landing`]) the things' fields and links are read after that too, and who is in each place of the thing it is
/// asked of, by slot, is given.
pub type On<'a> = (
    &'a Tree,
    Option<&'a Bodies>,
    Entries<'a>,
    &'a [Effect],
    Option<&'a BTreeMap<u64, Vec<Id>>>,
);

/// The nearest thing of one of these kinds that is out in the world and that the asker may use, and how far it is, whole
/// metres: 0 for one in its hand. Never the thing given, whose amount is lacking.
pub type Nearest<'a> = &'a dyn Fn(&[&str], Id) -> Option<(Id, i64)>;

/// [`check`] once more for an act it refused, with `near` to look for the thing that an act could raise a lacking
/// amount from (#11935).
#[allow(clippy::too_many_arguments)]
pub fn check_near(
    tree: &Tree,
    bodies: Option<&Bodies>,
    entries: Entries<'_>,
    out: &[Effect],
    body: Id,
    node: Id,
    (entry, form, args): (&Value, &str, &Args),
    near: Nearest<'_>,
    now: Micros,
) -> Result<(), Told> {
    let world = (tree, bodies, entries, out, None);
    source_shown(world, body, (entry, form, args))?;
    decide_near(world, body, node, (entry, form, args), Some(near), now)
}

/// [`check`], on `world`.
fn decide(
    world: On<'_>,
    body: Id,
    node: Id,
    entry: &Value,
    form: &str,
    args: &Args,
    now: Micros,
) -> Result<(), Told> {
    decide_near(world, body, node, (entry, form, args), None, now)
}

/// [`decide`], looking about for what raises a lacking amount when `near` is given.
fn decide_near(
    (tree, bodies, Entries { kinds, closed }, out, others): On<'_>,
    body: Id,
    node: Id,
    (entry, form, args): (&Value, &str, &Args),
    near: Option<Nearest<'_>>,
    now: Micros,
) -> Result<(), Told> {
    let Some(f) = entry.get("forms").and_then(|fs| fs.get(form)) else {
        return Ok(());
    };
    if f.get("needs")
        .and_then(Value::arr)
        .is_none_or(<[Value]>::is_empty)
        && !lists_places(f)
        && !effects(entry, form).iter().any(|e| ties_to(e).is_some())
    {
        return Ok(());
    }
    let soul = soul_of(tree, body);
    let mut s = State {
        tree,
        bodies,
        kinds,
        body,
        soul,
        out,
        others: others.map(|o| (node, o)),
        now,
        nodes: BTreeMap::new(),
        defined: BTreeMap::new(),
        hidden: RefCell::new(Hidden::new()),
    };
    let held = s.actor();
    s.add(node);
    for t in held {
        s.add(t);
    }
    let mut act_args = Vec::new();
    // This thing and every thing argument: what a `take` fix may name.
    let mut things = vec![node];
    for (name, a) in args {
        if let Arg::Node(id) = a {
            things.push(*id);
        }
        let v = s.given(a);
        act_args.push((name.clone(), v));
    }
    let needs = f.get("needs").and_then(Value::arr).unwrap_or(&[]);
    let by_world = f.get("who").and_then(Value::str) == Some("world");
    // #11383: a door the world opened for whoever walks through is, to an act on it, as the act asks for it.
    if let Some(read) = crate::passing::as_asked(tree, entry, needs, node) {
        s.set_field(node, read);
    }
    // The far end of each link a `state` need reads through, by the link's name.
    let mut far_ends: BTreeMap<&str, Id> = BTreeMap::new();
    // A `state` need read through a link reads the place at the link's far end; `most_per` reads the siblings.
    for n in needs {
        let what = n.get("need").and_then(Value::str);
        if what == Some("state")
            && let Some(link) = n.get("link").and_then(Value::str)
            && let Some(k) = tree.handle(node).and_then(|h| tree.node(h))
        {
            let ty = replica::audience::link_type(link_kind(entry, k.kind().as_str()), link);
            // As the record above reads it: with what this tick wrote, where the act is asked as it lands. Of a link from
            // a thing only the tie this thing made itself is read, as the rules read it (#9211).
            let since = if others.is_some() { out } else { &[] };
            let from = |l: &Value| l.get("from").and_then(Value::str) == Some("thing");
            let tie = entry
                .get("links")
                .and_then(|l| l.get(link))
                .is_some_and(from);
            let ends = match Name::new(&ty) {
                Some(ty) if tie => made_now(tree, since, node, &ty),
                _ => ends_now(tree, since, node, &ty),
            };
            // A thing the asker may not see is at no tie of the thing they see: the need is answered as on a thing with
            // no such tie, before any field of it is read, as their own copy has it (#9213).
            // A form the world starts is asked by nobody.
            let kept = |end: &Id| {
                !by_world && closed.sight((tree, since), *end, soul.unwrap_or(body)) == InView::Kept
            };
            let (out_of_sight, seen): (Vec<Id>, Vec<Id>) = ends.into_iter().partition(kept);
            s.leave_out(node, link, &out_of_sight);
            if let Some(far) = seen.first() {
                s.add(*far);
                far_ends.insert(link, *far);
            }
        }
        if what == Some("most_per")
            && let Some(parent) = tree
                .handle(node)
                .and_then(|h| tree.node(h))
                .and_then(|n| n.parent())
        {
            let kind = tree
                .handle(node)
                .and_then(|h| tree.node(h))
                .map(|n| n.kind().clone());
            let children: Vec<Id> = tree
                .handle(parent)
                .and_then(|h| tree.children(h))
                .unwrap_or(&[])
                .iter()
                .filter_map(|c| tree.node(*c))
                .filter(|c| Some(c.kind()) == kind.as_ref())
                .map(|c| c.id())
                .take(replica::rules::MAX_SIBLINGS + 1)
                .collect();
            for c in &children {
                s.add(*c);
            }
            s.nodes.insert(
                format!("parent of {}", key(node)),
                Value::object([(
                    "children",
                    Value::Arr(children.iter().map(|c| Value::Str(key(*c))).collect()),
                )]),
            );
        }
    }
    let this_kind = tree
        .handle(node)
        .and_then(|h| tree.node(h))
        .map(|n| plain(import_eden::entry_name(n.kind().as_str(), n.fields())).to_owned())
        .unwrap_or_default();
    let narrowed = decided_needs(entry, form);
    let (form_entry, index): (&Value, Option<&[usize]>) = match &narrowed {
        Some((e, kept)) => (e, Some(kept)),
        None => (entry, None),
    };
    // The kinds R2 reads: the world's, with this kind's entry as this act binds it.
    let mut by_kind: Vec<(String, Value)> = Vec::new();
    by_kind.push((this_kind.clone(), form_entry.clone()));
    s.kinds_into(&mut by_kind);
    let act = Value::Obj(vec![
        ("this".into(), Value::Str(key(node))),
        ("form".into(), Value::s(form)),
        ("args".into(), Value::Obj(act_args)),
    ]);
    let mut hidden = s.hidden.take();
    let nodes = std::mem::take(&mut s.nodes);
    let mut state = Value::Obj(vec![
        ("actor".into(), Value::Str(key(body))),
        ("nodes".into(), Value::Obj(nodes.into_iter().collect())),
        ("now_us".into(), Value::Int(i128::from(now))),
        ("moves".into(), Value::Obj(Vec::new())),
    ]);
    let asker = Value::object([("sees", Value::s("all"))]);
    let mut by_kind = Value::Obj(by_kind);
    let verdict = decide_parts(Some(&by_kind), Some(&act), Some(&state), Some(&asker));
    if verdict.get("verdict").and_then(Value::str) != Some("no") {
        return Ok(());
    }
    let reason = verdict.get("reason").and_then(Value::str).unwrap_or("");
    let what = verdict
        .get("detail")
        .and_then(|d| d.get("what"))
        .and_then(Value::str);
    // An argument the act does not give is the runner's own `arg-missing`, whichever need reads it.
    let name = if reason == "bad_input" && what == Some("argument_missing") {
        "arg-missing"
    } else {
        REASONS
            .iter()
            .find(|r| **r == reason)
            .copied()
            .unwrap_or("bad_input")
    };
    let i = match verdict.get("need") {
        Some(Value::Int(i)) => *i,
        _ => -1,
    };
    let i = usize::try_from(i)
        .ok()
        .map(|i| index.and_then(|k| k.get(i).copied()).unwrap_or(i));
    // What is in a place found taken, read only now: the things the asker may be told of, for the words and their step.
    let filling = match reason {
        "slot_taken" => s.filling(&state, &verdict, closed, by_world),
        _ => None,
    };
    for id in filling
        .iter()
        .flat_map(|(there, take)| there.iter().chain(take))
    {
        s.add(*id);
        things.push(*id);
    }
    // The kinds the world itself defines (#7636), read only for a refused amount, whose way out may be their act, and a
    // count this entry's acts for one link move, which their act may move too (#8721).
    let need = i.and_then(|i| needs.get(i));
    let lacks = near.and_then(|near| Some((near, lacking(reason, &verdict)?)));
    let own = if matches!(reason, "not_enough" | "no_room")
        || lacks.is_some()
        || sole_movers(entry, need, reason, &verdict).is_some()
    {
        Value::Obj(
            replica::kinds::defined::nodes(tree)
                .into_iter()
                .filter_map(|(_, full, bytes)| {
                    let d = replica::kinds::defined::stored(&full, &bytes)?;
                    Some((plain(&full).to_owned(), d.entry.clone()))
                })
                .collect(),
        )
    } else {
        Value::Null
    };
    // #11935: what could raise the lacking amount, looked for among the things that are out in the world.
    let of = need.and_then(|n| n.get("link")).and_then(Value::str);
    let short = match of {
        Some(l) => far_ends.get(l).copied(),
        None => match verdict.get("detail").and_then(|d| d.get("node")) {
            Some(n) => n.str().and_then(unkey),
            None => Some(node),
        },
    };
    let raised = lacks.zip(short).and_then(|((near, field), of)| {
        let kind = |id: Id| {
            let n = tree.node(tree.handle(id)?)?;
            Some(plain(import_eden::entry_name(n.kind().as_str(), n.fields())).to_owned())
        };
        let all = [&by_kind, kinds, &own];
        // The nearest thing whose act raises `field` of `of` for sure, and that act.
        let nearest = |of: Id, field: &str| -> Option<Raises> {
            let (acts, open) = movers(all, Some(&this_kind), (&kind(of)?, field, true));
            let acts: Vec<Elsewhere> = acts.into_iter().filter(|a| a.steps).collect();
            let kinds: Vec<&str> = acts.iter().map(|a| a.of.as_str()).collect();
            if kinds.is_empty() {
                return Some(if open { Raises::Unsaid } else { Raises::Never });
            }
            let Some((thing, metres)) = near(&kinds, of) else {
                return Some(Raises::Nowhere);
            };
            let of = kind(thing)?;
            let act = acts.into_iter().find(|a| a.of == of)?;
            Some(Raises::By(Source { act, thing, metres }))
        };
        let first = nearest(of, field)?;
        // What it comes out of has none left either: then what fills that, and no further. A count that is not the
        // asker's to read is not told, so neither is that it is out.
        let next = match &first {
            Raises::By(Source { act, thing, .. }) => act.from.as_deref().and_then(|from| {
                let of = kind(*thing)?;
                let entry = all.iter().find_map(|k| k.get(&of))?;
                if crate::closed::field_kept(tree, (&of, entry), from, *thing, soul) {
                    return None;
                }
                let has = s.count_of(*thing, entry, from)?;
                (has <= 0).then(|| nearest(*thing, from)).flatten()
            }),
            _ => None,
        };
        Some(Raised {
            of: Value::Str(key(of)),
            by: first,
            then: next,
        })
    });
    for r in (raised.iter()).flat_map(|r| [Some(&r.by), r.then.as_ref()]) {
        if let Some(Raises::By(Source { thing, .. })) = r {
            s.add(*thing);
            things.push(*thing);
        }
    }
    if let (Value::Obj(o), Value::Obj(by_kind)) = (&mut state, &mut by_kind)
        && let Some((_, Value::Obj(nodes))) = o.iter_mut().find(|(k, _)| k == "nodes")
    {
        s.kinds_into(by_kind);
        for (k, n) in std::mem::take(&mut s.nodes) {
            if !nodes.iter().any(|(at, _)| *at == k) {
                nodes.push((k, n));
            }
        }
        hidden.extend(s.hidden.take());
    }
    let keys = |of: Vec<Id>| -> Vec<Value> { of.iter().map(|t| Value::Str(key(*t))).collect() };
    let filling = filling.map(|(there, take)| (keys(there), keys(take)));
    // The other body whose hand holds the thing a `take` fix names: its own to give, so no pick up is named.
    let holder = verdict
        .get("fix")
        .and_then(|f| f.get("thing"))
        .and_then(Value::str)
        .and_then(|t| things.iter().find(|id| key(**id) == t))
        .and_then(|id| {
            let n = tree.node(tree.handle(*id)?)?;
            let at = replica::pose::Frame {
                node: n.parent()?,
                slot: n.slot(),
            };
            sim::slots::hands::holder_other_than(&bodies?.runner.controller, at, body)
        })
        .map(replica::world_model::show);
    // What the asker is told of the refusal: without a value of a field that is not theirs to read ([`kept_out`]).
    // Decided here, once, for every word said below.
    let kept = |at: Option<Id>, field: &str| {
        let id = at.unwrap_or(node);
        // What the refusal of a form the world starts tells is told to everyone: only of what everyone may see.
        if by_world && id != node && closed.hidden_from_all(tree, id) {
            return true;
        }
        let kind = match tree.handle(id).and_then(|h| tree.node(h)) {
            Some(n) => plain(import_eden::entry_name(n.kind().as_str(), n.fields())).to_owned(),
            None => match kind_now(tree, out, id) {
                Some(k) => plain(k.as_str()).to_owned(),
                None => return true,
            },
        };
        match by_kind.get(&kind).or_else(|| kinds.get(&kind)) {
            Some(e) => crate::closed::field_kept(tree, (&kind, e), field, id, soul),
            // The body's own fields are the engine's, with no entry of a kind.
            None => id != body,
        }
    };
    let far = need
        .and_then(|n| n.get("link"))
        .and_then(Value::str)
        .map(|l| far_ends.get(l).copied());
    let verdict = kept_out(&verdict, far, &kept);
    let asked = Asked {
        entry,
        act: &act,
        state: &state,
        kinds: [&by_kind, kinds, &own],
        holder,
        hidden: &hidden,
        filling: filling
            .as_ref()
            .map(|(there, take)| (&there[..], &take[..])),
        raised: raised.as_ref(),
    };
    let (mut parts, step) = words(need, reason, &verdict, &asked);
    // #10067: a kind to hold is looked for: which thing of it is the asker's to choose.
    let find = asked
        .to_find(reason, &verdict)
        .and_then(|k| NextStep::find([k], FindIn::Held));
    things.push(body);
    let next = step.and_then(|s| s.sent(&things)).filter(|(this, step)| {
        // One done where the body stands (`hand_reach`), out of its reach, is not taken now either.
        let (NextStep::Act { act, .. }, Some(e)) = (step, state_entry(&state, &by_kind, *this))
        else {
            return false;
        };
        let args = step_args(step);
        hand_reach(
            tree,
            e,
            act.as_str(),
            &args,
            body,
            (None, None),
            *this,
            (0, None),
        )
        .is_ok()
    });
    let mut next = next.map(|(_, step)| step).or(find);
    // When the world itself changes the need's field (R2's `changes`, #8184): said after the words, its wait one more
    // way out beside the fix's step. A form the world starts is asked by nobody, so its refusal
    // (`souls:timer-refused`) names no step, and keeps the change as data.
    let changes = verdict.get("detail").and_then(|d| d.get("changes"));
    if by_world {
        (next, parts.step) = (None, None);
        if let Some(c) = changes {
            let c = Value::object([("changes", c.clone())]).to_json();
            parts.then.push_str(&format!(" {c}"));
        }
    } else if let Some((then, wait)) = changes.and_then(|c| {
        let field = verdict.get("detail")?.get("field")?.str()?;
        changes_said(field, c)
    }) {
        next = next.or(wait.map(|s| NextStep::Wait { s }));
        parts = with_wait(parts, &then, wait);
    }
    // A body a seat holds is in the posture the hold keeps it in (its `posture`, stated above, #7274). A need of the
    // body's own posture that this one does not meet is the hold's to answer, as the hold refuses the legs of a move
    // not made from a seat (#4143): `resource-held`, naming what holds it and what frees it (#7192), not the posture.
    let own_posture = |n: &Value| {
        n.get("need").and_then(Value::str) == Some("state")
            && n.get("field").and_then(Value::str) == Some("posture")
            && n.get("of").is_none()
            && n.get("link").is_none()
    };
    if name == "field_differs"
        && node == body
        && i.and_then(|i| needs.get(i)).is_some_and(own_posture)
        && let Some(detail) = bodies.and_then(|b| legs_held(&b.slots, body, now))
    {
        return Err(Told::from(Refusal {
            name: "resource-held",
            detail,
        }));
    }
    if let Some(r) = left_by_the_crew(name, body, sim::slots::hands::on_load(tree, body)) {
        return Err(r.into());
    }
    Err(told_in(name, parts, next.map(Box::new)))
}

/// What a Soul is told whose own place holds the legs its act needs (`resource-held`, #8122): the thing it sits, lies or
/// stands in, and the rise that frees them, said the same whichever act asked (#10315); where a rise does not free them
/// now, what does ([`sim::slots::Slots::rise_waits`]). None for a body in no place.
pub(crate) fn legs_held(slots: &sim::slots::Slots, body: Id, now: Micros) -> Option<String> {
    let thing = slots.held_by(body)?;
    let how = match slots.stance(body) {
        Some(sim::controller::Stance::Lie) => "lying",
        Some(sim::controller::Stance::Stand) => "standing",
        _ => "sitting",
    };
    let held = format!(
        "you are {how} in {}, which holds your legs",
        replica::world_model::show(thing)
    );
    Some(match slots.rise_waits(body, now) {
        Some(why) => format!("{held}; {why}"),
        None => format!("{held}; next: rise, then ask again"),
    })
}

/// What a Soul is told who asks to sit or lie while a place holds it already (`place-already-held`, #12048): where it
/// is, and, unless that is the very thing and posture it asked for, the rise that lets it ask again. None for a body in
/// no place.
pub(crate) fn place_held(
    slots: &sim::slots::Slots,
    body: Id,
    (asked, lies): (Id, bool),
    now: Micros,
) -> Option<String> {
    use sim::controller::Stance;
    let thing = slots.held_by(body)?;
    let (how, same) = match slots.stance(body) {
        Some(Stance::Lie) => ("lie", lies),
        Some(Stance::Stand) => ("stand", false),
        _ => ("sit", !lies),
    };
    let held = format!("you already {how} in {}", replica::world_model::show(thing));
    if thing == asked && same {
        return Some(held);
    }
    Some(match slots.rise_waits(body, now) {
        Some(why) => format!("{held}; {why}"),
        None => format!("{held}; next: rise, then ask again"),
    })
}

/// #8867: a hand on a crew's load, or on a part held up (`on`), is freed by leaving the crew, never by a put: a need of
/// a free hand, or of every hand empty (#8935), refused while it is so is said with the crew's way out
/// ([`sim::slots::hands::hands_on_load`]) in place of R2's `put`. Any other refusal, or a body on no load: `None`.
fn left_by_the_crew(
    name: &'static str,
    body: Id,
    on: Option<sim::slots::hands::OnLoad>,
) -> Option<Refusal> {
    if !matches!(name, "no_free_hand" | "hand_not_empty") {
        return None;
    }
    let detail = sim::slots::hands::hands_on_load(body, on?).detail;
    Some(Refusal { name, detail })
}

/// An id as R2's input keys it (`key`: its whole scope, then its counter) in its short form, `aa:3`, as every other
/// refusal shows one and the client names it; any other text as it is.
fn short(s: &str) -> String {
    match s.split_once(':') {
        Some((scope, n))
            if scope.len() == 32
                && scope.bytes().all(|b| b.is_ascii_hexdigit())
                && !n.is_empty()
                && n.bytes().all(|b| b.is_ascii_digit()) =>
        {
            format!("{}:{n}", &scope[..2])
        }
        _ => s.to_owned(),
    }
}

/// A value of a refusal's detail as words: text bare, ids short, a list by commas, a timed field by its value.
fn said(v: &Value) -> String {
    match v {
        Value::Null => "nothing".to_owned(),
        Value::Bool(b) => if *b { "yes" } else { "no" }.to_owned(),
        Value::Int(n) => n.to_string(),
        Value::Num(n) => n.clone(),
        Value::Str(s) => short(s),
        Value::Arr(a) if a.is_empty() => "none".to_owned(),
        Value::Arr(a) => a.iter().map(said).collect::<Vec<_>>().join(", "),
        Value::Obj(_) if v.get("value").is_some() && v.get("per_s").is_some() => {
            v.get("value").map(said).unwrap_or_default()
        }
        Value::Obj(o) => o
            .iter()
            .map(|(k, v)| format!("{} {}", k.replace('_', " "), said(v)))
            .collect::<Vec<_>>()
            .join(", "),
    }
}

/// What a field of the thing is wanted to be, from a `field_differs` detail's `wanted` (`is`, `not`, `at_least`,
/// `at_most`), as words: "be silent", "not be covered", "be at least 101".
fn wanted(w: Option<&Value>) -> String {
    let parts: Vec<String> = w
        .and_then(Value::obj)
        .unwrap_or(&[])
        .iter()
        .map(|(k, v)| match k.as_str() {
            "is" => format!("be {}", said(v)),
            "not" => format!("not be {}", said(v)),
            "at_least" => format!("be at least {}", said(v)),
            "at_most" => format!("be at most {}", said(v)),
            other => format!("{} {}", other.replace('_', " "), said(v)),
        })
        .collect();
    if parts.is_empty() {
        "be otherwise".to_owned()
    } else {
        parts.join(" and ")
    }
}

/// Several names as words: "back left, back right and front left".
fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

/// The act a refusal answers, and the world it was decided on, as [`words`] reads them: R2's own input.
struct Asked<'a> {
    entry: &'a Value,
    act: &'a Value,
    state: &'a Value,
    /// The kinds by name: those R2 was given, every one the world is built with, and those the world itself defines
    /// (#7636; read only for a refused amount or a count one act moves, which look for an act among them all).
    kinds: [&'a Value; 3],
    /// The other body holding the thing R2's `take` fix names, by its short id.
    holder: Option<String>,
    /// The links whose ends the words never name ([`State::hidden`], #8761).
    hidden: &'a Hidden,
    /// The things in the taken place, each a node of `state` ([`State::filling`]).
    filling: Option<Filling<'a>>,
    /// #11935: what raises the lacking amount, and what fills that when it has none itself; none where nobody looked.
    raised: Option<&'a Raised>,
}

/// What was found that raises a lacking amount (#11935).
struct Raised {
    /// The thing whose amount is lacking, as R2's input keys it.
    of: Value,
    by: Raises,
    /// What fills the thing found, when that has none itself.
    then: Option<Raises>,
}

/// What the kinds and the world have to raise an amount that an act lacks (#11935).
enum Raises {
    /// The act of the nearest thing that does.
    By(Source),
    /// Acts of some kinds do, and no thing of these is out in the world for the asker.
    Nowhere,
    /// No act that the kinds offer does.
    Never,
    /// It is not said whether one does.
    Unsaid,
}

/// The nearest thing whose act `act` raises the amount, and how far it is, whole metres: 0 for one in the asker's hand.
struct Source {
    act: Elsewhere,
    thing: Id,
    metres: i64,
}

/// The act of a kind that moves an amount of a thing of another kind ([`movers`]).
struct Elsewhere {
    form: String,
    /// The kind whose act it is, by its plain name.
    of: String,
    /// The argument that names the thing whose amount it moves.
    arg: String,
    /// The field of its own that the amount comes out of, when it does.
    from: Option<String>,
    /// Whether it moves the amount by a step or by what there is, not to a value that may be too low.
    steps: bool,
}

/// The field that is short of what a need asks for at least, when R2 names no act that mends it: a whole number of a thing
/// whose value the asker may read.
fn lacking<'v>(reason: &str, verdict: &'v Value) -> Option<&'v str> {
    let d = verdict.get("detail")?;
    let short = match reason {
        "not_enough" => true,
        "field_differs" => {
            let int = |v: Option<&Value>| match v {
                Some(Value::Int(n)) => Some(*n),
                _ => None,
            };
            let least = int(d.get("wanted").and_then(|w| w.get("at_least")));
            matches!(verdict.get("fix"), None | Some(Value::Null))
                && d.get("changes").is_none()
                && int(d.get("found")).zip(least).is_some_and(|(f, l)| f < l)
        }
        _ => false,
    };
    d.get("field").filter(|_| short)?.str()
}

/// A refusal's way on, one value for its words' `; next:` and, where it is one act the asker sends and the rules take
/// it now, its step as a fact (#9480).
struct Way {
    words: String,
    step: Option<ActNow>,
}

impl From<String> for Way {
    /// A way that is words alone.
    fn from(words: String) -> Way {
        Way { words, step: None }
    }
}

/// An act the rules find nothing against now ([`Asked::act_now`]), its ids as R2's input keys them.
#[derive(Debug, PartialEq)]
struct ActNow {
    form: String,
    this: Value,
    /// Each argument, and whether it is a thing.
    args: Vec<(String, Value, bool)>,
}

impl ActNow {
    /// The step as it is told, and the thing it is done on: none when it names anything but `named` (the things the act
    /// was decided with, which the words may name too, and the asker's body), or gives an argument no step carries.
    fn sent(self, named: &[Id]) -> Option<(Id, NextStep)> {
        let id = |v: &Value| named.iter().find(|id| v.str() == Some(&key(**id))).copied();
        let this = id(&self.this)?;
        let mut args = BTreeMap::new();
        for (k, v, thing) in &self.args {
            let arg = match v {
                v if *thing => StepArg::Thing(id(v)?),
                Value::Str(s) => StepArg::Name(Name::new(s)?),
                Value::Int(n) => StepArg::Int(i64::try_from(*n).ok()?),
                _ => return None,
            };
            args.insert(Name::new(k)?, arg);
        }
        let act = Name::new(&self.form)?;
        Some((this, NextStep::Act { act, this, args }))
    }
}

/// Whether an act of `entry` makes its link `link`.
fn makes_link(entry: &Value, link: &str) -> bool {
    let forms = entry.get("forms").and_then(Value::obj).unwrap_or(&[]);
    forms.iter().any(|(_, f)| {
        let effects = f.get("effects").and_then(Value::arr).unwrap_or(&[]);
        f.get("starts").and_then(Value::str) == Some("act")
            && effects.iter().any(|e| {
                e.get("change").and_then(Value::str) == Some("link")
                    && e.get("link").and_then(Value::str) == Some(link)
            })
    })
}

/// #9990: form `form` of `on` as a step a refusal may state, when the rules find nothing against it for `body` now
/// ([`Asked::act_now`]: by what everyone may see). Asked with all its arguments, `args`; the step gives those in `said`
/// and leaves the others, which the world chose, to be chosen again.
#[allow(clippy::too_many_arguments)]
pub(crate) fn may_start(
    tree: &Tree,
    bodies: Option<&Bodies>,
    kinds: &Value,
    out: &[Effect],
    body: Id,
    on: Id,
    (entry, form): (&Value, &str),
    (args, said): (&Args, &[&str]),
    now: Micros,
) -> Option<NextStep> {
    let mut s = State {
        tree,
        bodies,
        kinds,
        body,
        soul: tree
            .links_at(body)
            .iter()
            .find(|e| tree.ty(e).as_str() == BODY_OF)
            .map(|e| e.other),
        out,
        others: None,
        now,
        nodes: BTreeMap::new(),
        defined: BTreeMap::new(),
        hidden: RefCell::new(Hidden::new()),
    };
    let mut things = s.actor();
    things.push(on);
    for id in &things {
        s.add(*id);
    }
    things.extend(args.values().filter_map(|a| match a {
        Arg::Node(id) => Some(*id),
        _ => None,
    }));
    let args = args
        .iter()
        .map(|(k, a)| (k.clone(), s.given(a)))
        .collect::<Vec<_>>();
    let mut by_kind: Vec<(String, Value)> = Vec::new();
    s.kinds_into(&mut by_kind);
    let by_kind = Value::Obj(by_kind);
    let hidden = s.hidden.take();
    let state = Value::Obj(vec![
        ("actor".into(), Value::Str(key(body))),
        ("nodes".into(), Value::Obj(s.nodes.into_iter().collect())),
        ("now_us".into(), Value::Int(i128::from(now))),
        ("moves".into(), Value::Obj(Vec::new())),
    ]);
    let act = Value::object([("this", Value::Str(key(on)))]);
    let asked = Asked {
        entry,
        act: &act,
        state: &state,
        kinds: [&by_kind, kinds, &Value::Null],
        holder: None,
        hidden: &hidden,
        filling: None,
        raised: None,
    };
    things.push(body);
    let mut step = asked.act_now(form, &Value::Str(key(on)), args)?;
    step.args.retain(|(k, ..)| said.contains(&k.as_str()));
    step.sent(&things).map(|(_, step)| step)
}

/// The arguments of `step` as the form's binder reads them.
fn step_args(step: &NextStep) -> Args {
    let NextStep::Act { args, .. } = step else {
        return Args::new();
    };
    let arg = |a: &StepArg| match a {
        StepArg::Name(n) => Arg::Name(n.as_str().to_owned()),
        StepArg::Int(n) => Arg::Int(*n),
        StepArg::Thing(id) => Arg::Node(*id),
    };
    args.iter()
        .map(|(k, a)| (k.as_str().to_owned(), arg(a)))
        .collect()
}

/// The entry of node `id` of R2's `state`, among `kinds`.
fn state_entry<'a>(state: &Value, kinds: &'a Value, id: Id) -> Option<&'a Value> {
    kinds.get(state.get("nodes")?.get(&key(id))?.get("kind")?.str()?)
}

impl Asked<'_> {
    /// #8761: whether the words may name who is at link `name` of `id`: the asker could read that link by looking.
    fn names(&self, id: Option<&Value>, name: &str) -> bool {
        let id = id.and_then(Value::str).unwrap_or_default();
        !self.hidden.contains(&(id.to_owned(), name.to_owned()))
    }

    /// #9480: form `form` of `this` with `args`, when the rules the refused act was decided by find nothing against it on
    /// the same input: who may start it, each of its needs but its reach (the world walks the body there), and every
    /// argument it takes given or chosen by a `select`. Asked as one who sees only what is everyone's, so a step told or
    /// left out says nothing of a field or a link the kind keeps from others. `None` for anything less than a yes: what
    /// the input cannot say is not a step.
    fn act_now(&self, form: &str, this: &Value, args: Vec<(String, Value)>) -> Option<ActNow> {
        let kind = self.node(Some(this))?.get("kind")?.str()?;
        let entry = match self.is_this(this) {
            true => self.entry,
            false => self.kinds.iter().find_map(|k| k.get(kind))?,
        };
        let f = entry.get("forms")?.get(form)?;
        let takes = f.get("takes").and_then(Value::obj).unwrap_or(&[]);
        let given = |k: &str| args.iter().any(|(a, _)| a == k);
        let ready = f.get("starts").and_then(Value::str) == Some("act")
            && takes
                .iter()
                .all(|(k, t)| given(k) || !replica::rules::must_be_given(Some(t)));
        // A count over this thing's siblings (`most_per`) is a yes when the input states none, which only a refused act
        // with such a need has it state.
        let counts = f.get("needs").and_then(Value::arr).is_some_and(|ns| {
            ns.iter()
                .any(|n| n.get("need").and_then(Value::str) == Some("most_per"))
        });
        let stated = || {
            let nodes = self.state.get("nodes").and_then(Value::obj);
            nodes.unwrap_or(&[]).iter().any(|(_, n)| {
                let children = n.get("children").and_then(Value::arr);
                children.unwrap_or(&[]).contains(this)
            })
        };
        if !ready || (counts && !stated()) {
            return None;
        }
        let entry = decided_needs(entry, form).map_or_else(|| entry.clone(), |(e, _)| e);
        let mut kinds: Vec<(String, Value)> = self.kinds[0]
            .obj()?
            .iter()
            .filter(|(k, _)| k != kind)
            .cloned()
            .collect();
        kinds.push((kind.to_owned(), entry));
        let kinds = Value::Obj(kinds);
        let act = Value::object([
            ("this", this.clone()),
            ("form", Value::s(form)),
            ("args", Value::Obj(args.clone())),
        ]);
        let asker = Value::object([("sees", Value::Arr(vec![Value::s("everyone")]))]);
        let yes = |v: Value| v.get("verdict").and_then(Value::str) == Some("yes");
        let input = (Some(&kinds), Some(&act), Some(self.state), Some(&asker));
        if !yes(who_may_parts(input.0, input.1, input.2, input.3))
            || !yes(decide_parts(input.0, input.1, input.2, input.3))
        {
            return None;
        }
        let args = args.into_iter().map(|(k, v)| {
            let ty = takes.iter().find(|(t, _)| *t == k).map(|(_, t)| t);
            let ty = ty.and_then(|t| t.get("type")).and_then(Value::str);
            // A place of this thing's own goes by its name alone.
            let v = match (v.get("node"), v.get("slot")) {
                (Some(n), Some(slot)) if n == this => slot.clone(),
                _ => v,
            };
            (k, v, matches!(ty, Some("thing" | "text")))
        });
        Some(ActNow {
            form: form.to_owned(),
            this: this.clone(),
            args: args.collect(),
        })
    }

    /// The things the asked act gave that form `form` of `this` takes too, by the same argument: another act on what the
    /// asker is already about.
    fn carried(&self, form: &str, this: &Value) -> Vec<(String, Value)> {
        let kind = self.node(Some(this)).and_then(|n| n.get("kind"));
        let entry = match self.is_this(this) {
            true => Some(self.entry),
            false => kind
                .and_then(Value::str)
                .and_then(|kind| self.kinds.iter().find_map(|k| k.get(kind))),
        };
        let takes = entry
            .and_then(|e| e.get("forms")?.get(form)?.get("takes"))
            .and_then(Value::obj)
            .unwrap_or(&[]);
        let given = self.act.get("args");
        takes
            .iter()
            .filter(|(_, t)| t.get("type").and_then(Value::str) == Some("thing"))
            .filter_map(|(k, _)| Some((k.clone(), given?.get(k)?.clone())))
            .collect()
    }

    fn node(&self, id: Option<&Value>) -> Option<&Value> {
        self.state.get("nodes")?.get(id?.str()?)
    }

    fn is_this(&self, id: &Value) -> bool {
        self.act.get("this") == Some(id)
    }

    /// Whether the actor is one of `ends`: R2's input states its own Soul as its body.
    fn is_among(&self, ends: &[Value]) -> bool {
        self.state
            .get("actor")
            .is_some_and(|me| ends.iter().any(|e| e == me))
    }

    /// The ends of a link of this thing, or what is in a slot of a thing.
    fn ends(&self, id: Option<&Value>, map: &str, name: &str) -> &[Value] {
        self.node(id)
            .and_then(|n| n.get(map))
            .and_then(|m| m.get(name))
            .and_then(Value::arr)
            .unwrap_or(&[])
    }

    /// The actor's free hands and all its hands; `None` where they are not stated.
    fn hands(&self) -> Option<(usize, usize)> {
        let hands = self.node(self.state.get("actor"))?.get("hands")?.obj()?;
        let free = hands.iter().filter(|(_, v)| matches!(v, Value::Null));
        Some((free.count(), hands.len()))
    }

    /// The hands a thing of kind `kind` fills when held (its entry's `motion`; one where that is not said); `None` for
    /// one no hand carries.
    fn fills(&self, kind: &str) -> Option<usize> {
        let how = self
            .kinds
            .iter()
            .find_map(|k| k.get(kind))
            .and_then(|e| e.get("motion"))
            .and_then(|m| m.get("how"))
            .and_then(Value::str);
        match how {
            None | Some("one_hand") => Some(1),
            Some("two_hands") => Some(2),
            Some(_) => None,
        }
    }

    /// An argument's value as words: a slot by its name, and whose it is when not this thing's.
    fn arg(&self, v: &Value) -> String {
        match (v.get("node"), v.get("slot")) {
            (Some(n), Some(slot)) if self.is_this(n) => said(slot),
            (Some(n), Some(slot)) => format!("{} of {}", said(slot), said(n)),
            _ => said(v),
        }
    }

    /// Whether form `form` of this thing, asked now with the same arguments, is refused on what R2 was given for the act
    /// asked (#8531): a step refused at once is no way out. Not refused where R2 cannot say (no kinds, an argument or
    /// a thing the other form reads that this input lacks).
    fn refused_now(&self, form: &str) -> bool {
        let (Some(_), Some(act)) = (self.kinds[0].obj(), self.act.obj()) else {
            return false;
        };
        let act = Value::Obj(
            act.iter()
                .map(|(k, v)| {
                    let v = if k == "form" {
                        Value::s(form)
                    } else {
                        v.clone()
                    };
                    (k.clone(), v)
                })
                .collect(),
        );
        let asker = Value::object([("sees", Value::s("all"))]);
        let v = decide_parts(
            Some(self.kinds[0]),
            Some(&act),
            Some(self.state),
            Some(&asker),
        );
        v.get("verdict").and_then(Value::str) == Some("no")
            && v.get("reason").and_then(Value::str) != Some("bad_input")
    }

    /// #8531: the act offered here that moves field `field` of thing `node` up (`up`: refills it) or down (empties
    /// it), as the step to take next. A form of this thing first: one that moves an amount into or out of `node`
    /// (itself, or the thing an argument names, as this act gives that argument or the form selects one of its kind),
    /// or sets its own field by a step that way. Else a form of `node` itself, said with the thing it is done on. Never
    /// the form asked, and only forms an actor starts. `None`: none of these does (another kind's act, a fire's or a
    /// tap's, is [`Self::moved_elsewhere`]'s to find). With `steps`, never one that sets a value: it may be too low.
    fn moves_field(&self, node: &Value, field: &str, up: bool, steps: bool) -> Option<Way> {
        let this = self.act.get("this")?;
        let asked = self.act.get("form").and_then(Value::str);
        let given = self.act.get("args");
        let kind = self
            .node(Some(node))
            .and_then(|n| n.get("kind"))
            .and_then(Value::str);
        // The thing an effect's end names: this thing, or an argument's.
        let end = |e: Option<&Value>, me: &Value, f: &Value| -> Option<Value> {
            match e? {
                Value::Str(s) if s == "this" => Some(me.clone()),
                v => {
                    let arg = v.get("arg").and_then(Value::str)?;
                    if let Some(g) = given.and_then(|g| g.get(arg)) {
                        return Some(g.clone());
                    }
                    let of = f.get("takes")?.get(arg)?.get("select")?.get("kind")?;
                    let is = match of {
                        Value::Arr(a) => a.iter().any(|k| k.str() == kind),
                        one => one.str() == kind,
                    };
                    (kind.is_some() && is).then(|| node.clone())
                }
            }
        };
        let moves = |f: &Value, me: &Value| {
            f.get("effects")
                .and_then(Value::arr)
                .unwrap_or(&[])
                .iter()
                .any(|e| match e.get("change").and_then(Value::str) {
                    Some("transfer") => {
                        let from = e.get("field").and_then(Value::str);
                        let into = e.get("into_field").and_then(Value::str).or(from);
                        let (at, f_at) = if up {
                            (e.get("into"), into)
                        } else {
                            (e.get("from"), from)
                        };
                        f_at == Some(field) && end(at, me, f).as_ref() == Some(node)
                    }
                    // A set of the field (by name, or by an argument naming one), on this thing or the thing an
                    // argument names: a step that way (`by`), or a value (`to`): a whole number above 0 refills, 0
                    // empties, and one an argument gives may do either.
                    Some("set") if e.get("rate").is_none() => {
                        let on = ["of", "node", "on"].iter().find_map(|k| e.get(k));
                        let target = match on {
                            Some(at) => end(Some(at), me, f),
                            None => Some(me.clone()),
                        };
                        let named = match e.get("field") {
                            Some(Value::Str(s)) => s == field,
                            Some(v) => v.get("arg").is_some(),
                            None => false,
                        };
                        let way = match (e.get("by"), e.get("to")) {
                            (Some(Value::Int(b)), _) => *b != 0 && (*b > 0) == up,
                            _ if steps => false,
                            (_, Some(Value::Int(t))) => {
                                if up {
                                    *t > 0
                                } else {
                                    *t == 0
                                }
                            }
                            (_, Some(to)) => to.get("arg").is_some(),
                            _ => false,
                        };
                        named && way && target.as_ref() == Some(node)
                    }
                    _ => false,
                })
        };
        let offered = |entry: &Value, me: &Value, own: bool| -> Option<String> {
            let forms = entry.get("forms").and_then(Value::obj)?;
            let mut names: Vec<&(String, Value)> = forms.iter().collect();
            names.sort_by(|a, b| a.0.cmp(&b.0));
            names.into_iter().find_map(|(name, f)| {
                (!(own && Some(name.as_str()) == asked)
                    && f.get("starts").and_then(Value::str) == Some("act")
                    && moves(f, me)
                    && !(own && self.refused_now(name)))
                .then(|| name.clone())
            })
        };
        if let Some(name) = offered(self.entry, this, true) {
            let step = self.act_now(&name, this, self.carried(&name, this));
            return Some(Way { words: name, step });
        }
        if node == this {
            return None;
        }
        let entry = self.kinds.iter().find_map(|k| k.get(kind?))?;
        offered(entry, node, false).map(|name| Way {
            words: format!("{name} on {}", said(node)),
            step: self.act_now(&name, node, self.carried(&name, node)),
        })
    }

    /// #11935: what raises field `field` of `node`, as it was found among the things that are out in the world: what is to
    /// be told of it, after the refusal's own words, and the step. An act of another thing's that is done with `node`; of a
    /// thing that has none itself, first the act that fills it. None where nobody looked, or it is not said.
    fn raised(&self, node: &Value, field: &str) -> Option<(String, Option<Way>)> {
        let Raised { by, then, .. } = self.raised?;
        let shown = |f: &str| f.replace('_', " ");
        let away = |s: &Source| match s.metres {
            0 => "in your hand".to_owned(),
            m => format!("{m} m away"),
        };
        let none = |r: &Raises, field: &str| match r {
            Raises::Nowhere => Some(format!(
                "nothing that raises its {} is out in this world for you now",
                shown(field)
            )),
            Raises::Never => Some(format!(
                "no act the world's kinds offer raises its {}",
                shown(field)
            )),
            Raises::By(_) | Raises::Unsaid => None,
        };
        let step = |s: &Source, of: &Value| {
            let on = Value::Str(key(s.thing));
            let words = format!(
                "{} on {} with {} {}",
                s.act.form,
                said(&on),
                s.act.arg,
                said(of)
            );
            let step = self.act_now(&s.act.form, &on, vec![(s.act.arg.clone(), of.clone())]);
            Way { words, step }
        };
        let Raises::By(source) = by else {
            return Some((format!("; {}", none(by, field)?), None));
        };
        let on = Value::Str(key(source.thing));
        let way = step(source, node);
        let mut told = format!(
            "; the nearest that raises it is {}, {}",
            said(&on),
            away(source)
        );
        let Some((then, from)) = then.as_ref().zip(source.act.from.as_deref()) else {
            return Some((told, Some(way)));
        };
        told.push_str(&format!(", and its {} is out", shown(from)));
        let fill = match (self.moves_field(&on, from, true, true), then) {
            (Some(own), _) => own,
            (None, Raises::By(s)) => {
                let by = said(&Value::Str(key(s.thing)));
                told.push_str(&format!(
                    "; the nearest that fills that is {by}, {}",
                    away(s)
                ));
                step(s, &on)
            }
            (None, other) => {
                let why = none(other, from).unwrap_or_else(|| "no way to fill it is known".into());
                return Some((format!("{told}: {why}"), None));
            }
        };
        let words = format!("{}, then {}", fill.words, way.words);
        Some((told, Some(Way { words, ..fill })))
    }

    /// #8721: the acts that move this thing's own count the way the refused need asks ([`sole_movers`]), and whose they
    /// are, as a fact: "rises only by <form>, which is for its <link> (<ends>)". R2 names no fix there. Never that one of
    /// them may start it now, which this input cannot say (it holds no node for a link's other end), nor that asking
    /// again works. None where nobody holds the link, the actor does, or another kind's act moves it too.
    fn others_move(&self, movers: &Movers<'_>) -> Option<String> {
        let Movers {
            link, field, up, ..
        } = *movers;
        let this = self.act.get("this")?;
        let ends = self.ends(Some(this), "links", link);
        if ends.is_empty() || self.is_among(ends) || self.moved_elsewhere(this, field, up).is_ok() {
            return None;
        }
        let who: Vec<String> = ends.iter().map(said).collect();
        // #8761: who that is, only where the asker could read the link by looking; else the role alone.
        let who = if self.names(Some(this), link) {
            format!(" ({})", listed(&who))
        } else {
            String::new()
        };
        Some(format!(
            "{} only by {}, which {} for its {}{who}",
            if up { "rises" } else { "falls" },
            listed(&movers.forms),
            if movers.forms.len() == 1 { "is" } else { "are" },
            link.replace('_', " "),
        ))
    }

    /// #8531: where neither this thing nor `node` offers the act that moves `node`'s field `field` up or down
    /// ([`Self::moves_field`]), the act of another kind that does: one that takes a thing of `node`'s kind by an
    /// argument it selects by kind, and moves the amount into or out of it (a fire's toast of a skewer), said with the
    /// kind that offers it. `Err(open)` when none is found: `open` is whether some form of the kinds may still change
    /// that field of such a thing in a way not judged here (an end no kind is selected for, a rate, a field or value an
    /// argument gives, a form no actor starts), or the kinds are not known; only `false` lets the words say that no
    /// act does.
    fn moved_elsewhere(&self, node: &Value, field: &str, up: bool) -> Result<String, bool> {
        let kind = |id: Option<&Value>| self.node(id)?.get("kind")?.str();
        let Some(of) = kind(Some(node)) else {
            return Err(true);
        };
        let (acts, open) = movers(self.kinds, kind(self.act.get("this")), (of, field, up));
        // Whether the world holds a thing of that kind is not read here: said as it is.
        let words = |a: &Elsewhere| format!("{}, an act of {} (find one)", a.form, a.of);
        acts.first().map(words).ok_or(open)
    }

    /// #9480: the act that takes one of `things` out of the taken place of `node` into the asker's hand, the first the rules
    /// take now: a form of `node` that hands out what is in it, then the thing's own, then the body's `pick_up`. With
    /// hands too full for any, they are emptied first. Where no act of this Soul's does, another thing like `node`.
    fn takes_out(&self, node: Option<&Value>, things: &[Value]) -> Way {
        let this = node.unwrap_or(&Value::Null);
        // (with every hand full nothing is taken: the acts are tried once, as with nothing held)
        let now = match self.hands() {
            Some((0, 1..)) => None,
            _ => things.iter().find_map(|t| self.taken_out(this, t)),
        };
        if let Some((words, step)) = now {
            return Way {
                words: format!("{words}, then ask again"),
                step: Some(step),
            };
        }
        // The same with nothing in the hands: the act is no step to send before they are empty.
        let mut state = self.state.clone();
        let me = self.state.get("actor").and_then(Value::str);
        if let Value::Obj(s) = &mut state
            && let Some((_, Value::Obj(nodes))) = s.iter_mut().find(|(k, _)| k == "nodes")
            && let Some((_, Value::Obj(me))) =
                nodes.iter_mut().find(|(k, _)| Some(k.as_str()) == me)
            && let Some((_, Value::Obj(hands))) = me.iter_mut().find(|(k, _)| k == "hands")
        {
            for (_, held) in hands {
                *held = Value::Null;
            }
        }
        let free = Asked {
            entry: self.entry,
            act: self.act,
            state: &state,
            kinds: self.kinds,
            holder: None,
            hidden: self.hidden,
            filling: None,
            raised: None,
        };
        match things.iter().find_map(|t| free.taken_out(this, t)) {
            Some((words, _)) => {
                format!("put down what you hold, then {words}, then ask again").into()
            }
            None if self.is_this(this) => "find another like it".to_owned().into(),
            None => format!("find another like {}", said(this)).into(),
        }
    }

    /// The act that takes `thing` out of `this` ([`Self::takes_out`]) as the input stands, and its words.
    fn taken_out(&self, this: &Value, thing: &Value) -> Option<(String, ActNow)> {
        // Of each form that puts something in the actor's hand: what it is to be given for that to be `thing`.
        type Gives<'a> = &'a dyn Fn(&Value, &Value) -> Option<Vec<(String, Value)>>;
        let by = |of: &Value, gives: Gives| {
            let forms = self.entry_of(of)?.get("forms")?.obj()?;
            let mut forms: Vec<&(String, Value)> = forms.iter().collect();
            forms.sort_by(|a, b| a.0.cmp(&b.0));
            forms.into_iter().find_map(|(name, f)| {
                let is = |e: &&Value, k: &str, v: &str| e.get(k).and_then(Value::str) == Some(v);
                let effects = f.get("effects")?.arr()?.iter();
                let what = (effects
                    .filter(|e| is(e, "change", "reparent") && is(e, "into", "actor_hand")))
                .find_map(|e| e.get("what"))?;
                self.act_now(name, of, gives(f, what)?)
            })
        };
        let handed_out = by(this, &|f, what| {
            let arg = what.get("arg")?.str()?;
            let select = f.get("takes")?.get(arg)?.get("select")?;
            let from = select.get("in").and_then(Value::str) == Some("this");
            from.then(|| vec![(arg.to_owned(), thing.clone())])
        });
        if let Some(step) = handed_out {
            let on = if self.is_this(this) {
                String::new()
            } else {
                format!(" on {}", said(this))
            };
            let arg = step.args.first().map_or("thing", |a| a.0.as_str());
            return Some((
                format!("{}{on} with {arg} {}", step.form, said(thing)),
                step,
            ));
        }
        if let Some(step) = by(thing, &|_, what| {
            (what.str() == Some("this")).then(Vec::new)
        }) {
            return Some((format!("{} on {}", step.form, said(thing)), step));
        }
        let me = self.state.get("actor")?;
        let step = self.act_now("pick_up", me, vec![("thing".to_owned(), thing.clone())])?;
        Some((format!("pick_up {}", said(thing)), step))
    }

    /// The entry of thing `id` of the input: this act's own as it is bound, any other by its kind.
    fn entry_of(&self, id: &Value) -> Option<&Value> {
        if self.is_this(id) {
            return Some(self.entry);
        }
        let kind = self.node(Some(id))?.get("kind")?.str()?;
        self.kinds.iter().find_map(|k| k.get(kind))
    }

    /// #9480: the next step of an act that would leave its asker as it is: all it does is give a link (and a place) and
    /// the asker has that link already. The act R2 names there ends the link, so following it and asking again comes
    /// back to the start (`close` for one who sees into an open chest). None, so R2's step is said, where the act does
    /// anything more, where the entry's own words name that step (a table's "to start afresh, leave, then sit in"), and
    /// where this input does not say.
    fn stays_as_it_is(&self, verdict: &Value) -> Option<Way> {
        let form = self.act.get("form")?.str()?;
        let effects = self.entry.get("forms")?.get(form)?.get("effects")?.arr()?;
        let of = |e: &Value, k: &str| e.get(k).and_then(Value::str).map(str::to_owned);
        let has = |link: &str| self.is_among(self.ends(self.act.get("this"), "links", link));
        let mut given = effects
            .iter()
            .filter(|e| of(e, "change").as_deref() == Some("link"));
        let had = |e: &Value| {
            of(e, "from").as_deref() == Some("actor") && of(e, "link").is_some_and(|l| has(&l))
        };
        let no_more = |e: &Value| match of(e, "change").as_deref() {
            Some("link") => had(e),
            Some("unlink") => true,
            Some("reparent") => of(e, "what").as_deref() == Some("actor"),
            _ => false,
        };
        let step = verdict.get("fix")?.get("form")?.str()?;
        let words = (verdict.get("says").and_then(Value::str))
            .and_then(|key| self.entry.get("text")?.get(key)?.str())
            .unwrap_or_default();
        let named = words
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .any(|w| w == step);
        (given.next().is_some() && effects.iter().all(no_more) && !named)
            .then(|| "choose another act".to_owned().into())
    }

    /// #10067: the act of this thing that puts a new thing of the kind to be held in its asker's hand, where the entry's
    /// own words for the refusal name it (a card table's "you hold no cards: draw_a_hand takes five from the pack"):
    /// no other place is searched for one.
    fn gives(&self, reason: &str, verdict: &Value) -> Option<&str> {
        let fix = verdict
            .get("fix")
            .filter(|_| reason == "not_holding_kind")?;
        let (kind, says) = (fix.get("kind")?.str()?, verdict.get("says")?.str()?);
        let words = self.entry.get("text")?.get(says)?.str()?;
        let mut named = words.split(|c: char| !c.is_alphanumeric() && c != '_');
        let forms = self.entry.get("forms")?;
        let made = |e: &Value| {
            let of = |k: &str| e.get(k).and_then(Value::str);
            of("change") == Some("create")
                && of("kind") == Some(kind)
                && of("into") == Some("actor_hand")
        };
        named.find(|w| {
            let effects = forms.get(w).and_then(|f| f.get("effects")?.arr());
            effects.unwrap_or(&[]).iter().any(made)
        })
    }

    /// #10067: the kind the asker must hold a thing of, for [`NextStep::Find`]: where [`Self::next`] says to pick one up,
    /// which is where a hand is free for it and this thing gives none itself. Read from the need and the asker's own
    /// hands alone.
    fn to_find<'v>(&self, reason: &str, verdict: &'v Value) -> Option<&'v str> {
        let fix = verdict
            .get("fix")
            .filter(|_| reason == "not_holding_kind")?;
        let kind = fix.get("kind")?.str()?;
        let takes = fix.get("step")?.str()? == "take" && fix.get("thing").is_none();
        let fills = self.fills(kind)?;
        let free = self.hands().is_none_or(|(free, _)| free >= fills);
        (takes && free && self.gives(reason, verdict).is_none()).then_some(kind)
    }

    /// What R2's fix for a refusal says to do next, as words: the same form with the arguments that differ, another
    /// form with the arguments it needs given (R2's `takes`, their names), or a hand or walk step by the client's own
    /// command for it (`pick_up`, as the client's `take` step is asked). A thing in another's hand names its holder's
    /// give, or the wait, instead (#8721). None where the step would be refused in turn: more hands than the body has.
    fn next(&self, fix: Option<&Value>) -> Option<Way> {
        let fix = fix?;
        if let Some(form) = fix.get("form").and_then(Value::str) {
            let given = self.act.get("args");
            let this = self.act.get("this").unwrap_or(&Value::Null);
            let other: Vec<String> = fix
                .get("args")
                .and_then(Value::obj)
                .unwrap_or(&[])
                .iter()
                .filter(|(k, v)| given.and_then(|g| g.get(k)) != Some(v))
                .map(|(k, v)| format!("{k} {}", self.arg(v)))
                .collect();
            if !other.is_empty() {
                // R2 gives the asked act's arguments whole, the one that differs in place.
                let args = fix.get("args").and_then(Value::obj).unwrap_or(&[]).to_vec();
                return Some(Way {
                    words: format!("{form} with {}", listed(&other)),
                    step: self.act_now(form, this, args),
                });
            }
            let takes: Vec<String> = fix
                .get("takes")
                .and_then(Value::arr)
                .unwrap_or(&[])
                .iter()
                .filter_map(Value::str)
                .map(|t| t.replace('_', " "))
                .collect();
            return Some(match takes.as_slice() {
                [] => Way {
                    words: form.to_owned(),
                    step: self.act_now(form, this, self.carried(form, this)),
                },
                many => format!("{form} (give its {})", many.join(" and ")).into(),
            });
        }
        let step = fix.get("step").and_then(Value::str)?;
        let of = |k: &str| fix.get(k).map(said);
        Some(match step {
            "put" => "put down what you hold".to_owned().into(),
            "take" => {
                let thing = fix.get("thing");
                let kind = fix
                    .get("kind")
                    .or_else(|| self.node(thing)?.get("kind"))
                    .and_then(Value::str);
                let fills = kind.map_or(Some(1), |k| self.fills(k))?;
                // In another body's hand: a pick up would be refused in turn, so the way out is the holder's give,
                // in the words a take of the same thing is refused with (`held-by-another`, #8721); a give into
                // hands too full is refused too, so they are emptied first.
                let take = match &self.holder {
                    Some(h) => format!("ask {h} to give it, or wait until it is free"),
                    // A kind by its exact id, with no article, as every refusal names one.
                    None => format!(
                        "pick_up {}",
                        of("thing")
                            .or_else(|| of("kind"))
                            .unwrap_or_else(|| "it".to_owned())
                    ),
                };
                match self.hands() {
                    Some((_, all)) if all < fills => return None,
                    Some((free, _)) if free < fills => {
                        format!("put down what you hold, then {take}").into()
                    }
                    _ => {
                        // The act of the body's own the words name, on a thing the fix names.
                        let step = thing
                            .filter(|_| self.holder.is_none())
                            .zip(self.state.get("actor"))
                            .and_then(|(t, me)| {
                                self.act_now("pick_up", me, vec![("thing".to_owned(), t.clone())])
                            });
                        Way { words: take, step }
                    }
                }
            }
            "walk_to" => format!(
                "walk to {}",
                of("point")
                    .or_else(|| of("thing"))
                    .unwrap_or_else(|| "it".to_owned())
            )
            .into(),
            other => other.replace('_', " ").into(),
        })
    }
}

/// #8531: the acts of the kinds that move field `field` of a thing of kind `kind` up (`up`) or down: of each kind but `this`,
/// the kind the refused act is of, each act that takes such a thing by an argument it selects by kind and surely moves
/// the amount into or out of it; by kind, then by act. With them, whether some form may still change that field of such a
/// thing in a way not judged here ([`Asked::moved_elsewhere`]).
fn movers(
    kinds: [&Value; 3],
    this: Option<&str>,
    (kind, field, up): (&str, &str, bool),
) -> (Vec<Elsewhere>, bool) {
    // The world's own kinds are read when given (an object, empty for a world that defines none).
    let (Some(_), Some(_)) = (kinds[1].obj(), kinds[2].obj()) else {
        return (Vec::new(), true);
    };
    let mut all: Vec<&(String, Value)> =
        kinds.iter().flat_map(|k| k.obj().unwrap_or(&[])).collect();
    // Every entry is judged, never one per name: the revisions of a kind the world defines share a plain name, and
    // an act only the newer has is an act the world offers.
    all.sort_by(|a, b| a.0.cmp(&b.0));
    // Whether the end `e` of an effect of form `f` of kind `of` is a thing of `kind`, and is an argument's:
    // `None` where the entry does not say which kinds the end may be.
    let at = |e: Option<&Value>, of: &str, f: &Value| -> Option<(bool, Option<String>)> {
        match e {
            None => Some((of == kind, None)),
            Some(Value::Str(s)) if s == "this" => Some((of == kind, None)),
            Some(v) => {
                let arg = v.get("arg").and_then(Value::str)?;
                let kinds = f.get("takes")?.get(arg)?.get("select")?.get("kind")?;
                let is = match kinds {
                    Value::Str(s) => s == kind,
                    Value::Arr(a) => a.iter().any(|k| k.str() == Some(kind)),
                    _ => return None,
                };
                Some((is, Some(arg.to_owned())))
            }
        }
    };
    // This thing's own forms were [`Asked::moves_field`]'s to name: one found here was passed over there (the form
    // asked, or one refused now), so it is no step, and no ground to say that no act does.
    let (mut found, mut open) = (Vec::new(), false);
    for (of, entry) in all {
        let forms = entry.get("forms").and_then(Value::obj).unwrap_or(&[]);
        let mut forms: Vec<&(String, Value)> = forms.iter().collect();
        forms.sort_by(|a, b| a.0.cmp(&b.0));
        for (name, f) in forms {
            let by_actor = f.get("starts").and_then(Value::str) == Some("act");
            for e in f.get("effects").and_then(Value::arr).unwrap_or(&[]) {
                // (the end the amount arrives at or leaves, whether the effect surely moves it that way)
                let (end, sure) = match e.get("change").and_then(Value::str) {
                    Some("transfer") => {
                        let from = e.get("field").and_then(Value::str);
                        let into = e.get("into_field").and_then(Value::str).or(from);
                        let (end, moved) = if up {
                            (e.get("into"), into)
                        } else {
                            (e.get("from"), from)
                        };
                        if moved != Some(field) {
                            continue;
                        }
                        (end, true)
                    }
                    Some("set") => {
                        let named = match e.get("field") {
                            Some(Value::Str(s)) if s == field => true,
                            Some(Value::Str(_)) | None => continue,
                            Some(_) => false,
                        };
                        let way = match (e.get("by"), e.get("to")) {
                            (Some(Value::Int(b)), _) => (*b != 0 && (*b > 0) == up).then_some(true),
                            (_, Some(Value::Int(t))) => {
                                (if up { *t > 0 } else { *t == 0 }).then_some(true)
                            }
                            (_, Some(Value::Bool(_) | Value::Str(_))) => None,
                            _ => Some(false),
                        };
                        let Some(way) = way else { continue };
                        let end = ["of", "node", "on"].iter().find_map(|k| e.get(k));
                        (end, named && way && e.get("rate").is_none())
                    }
                    _ => continue,
                };
                match at(end, of, f) {
                    Some((false, _)) => {}
                    Some((true, Some(arg))) if sure && by_actor && Some(of.as_str()) != this => {
                        let from = e.get("from").and_then(Value::str) == Some("this");
                        let from = e.get("field").filter(|_| from).and_then(Value::str);
                        found.push(Elsewhere {
                            form: name.clone(),
                            of: plain(of).to_owned(),
                            arg,
                            from: from.map(str::to_owned),
                            steps: !matches!(e.get("to"), Some(Value::Int(_))),
                        });
                    }
                    _ => open = true,
                }
            }
        }
    }
    (found, open)
}

/// The forms that alone move a count of a thing's own one way ([`sole_movers`]).
struct Movers<'a> {
    forms: Vec<String>,
    /// The link whose holders alone may start them.
    link: &'a str,
    field: &'a str,
    /// Whether the count must rise.
    up: bool,
}

/// #8721: where a need on this thing's own whole-number field is short of its `at_least` or over its `at_most` and R2
/// names no fix: the forms of `entry` that move the field that way, all for the one link their `who` names (#9298: the
/// card table's pile rises by two acts of the turn's holder). None where a form for anyone else may move it too (a field
/// an argument names counts), where one of them does not surely move this thing's own (another thing's, a rate), or where
/// the field changes by itself. A transfer raises the field it lands in and lowers the one it comes out of (#8854).
fn sole_movers<'a>(
    entry: &'a Value,
    need: Option<&Value>,
    reason: &str,
    verdict: &'a Value,
) -> Option<Movers<'a>> {
    let d = verdict.get("detail")?;
    if reason != "field_differs"
        || !matches!(verdict.get("fix"), None | Some(Value::Null))
        || need.is_some_and(|n| n.get("link").is_some())
        || d.get("node").is_some()
    {
        return None;
    }
    let field = d.get("field")?.str()?;
    let (Value::Int(found), wanted) = (d.get("found")?, d.get("wanted")?) else {
        return None;
    };
    let up = match (wanted.get("at_least"), wanted.get("at_most")) {
        (Some(Value::Int(n)), _) if found < n => true,
        (_, Some(Value::Int(n))) if found > n => false,
        _ => return None,
    };
    if entry.get("state")?.get(field)?.get("type")?.str()? != "int" {
        return None;
    }
    // Whether an effect moves the field that way: by the sign of a step or the size of a value.
    let way = |e: &Value| match (e.get("by"), e.get("to")) {
        (Some(Value::Int(b)), _) => Some(*b != 0 && (*b > 0) == up),
        (_, Some(Value::Int(t))) => Some(t != found && (t > found) == up),
        _ => None,
    };
    let effects = |f: &'a Value| f.get("effects").and_then(Value::arr).unwrap_or(&[]);
    // Whether an effect moves this thing's own field that way: surely, surely not, or not said (none).
    let moves = |e: &Value| -> Option<bool> {
        let change = e.get("change").and_then(Value::str);
        let mut named = e.get("field");
        let mut own = change == Some("set")
            && ["of", "node", "on", "rate"]
                .iter()
                .all(|k| e.get(k).is_none());
        let mut that_way = way(e);
        if change == Some("transfer") {
            let end = if up { "into" } else { "from" };
            if up {
                named = e.get("into_field").or(named);
            }
            own = e.get(end).and_then(Value::str) == Some("this");
            that_way = Some(true);
        }
        let named = named?;
        if named.str().is_some_and(|n| n != field) || that_way == Some(false) {
            return Some(false);
        }
        (own && named.str().is_some() && that_way == Some(true)).then_some(true)
    };
    let may = |e: &Value| e.get("field").is_some() && moves(e) != Some(false);
    let mut movers = Movers {
        forms: Vec::new(),
        link: "",
        field,
        up,
    };
    let forms = entry.get("forms")?.obj()?.iter();
    for (name, f) in forms.filter(|(_, f)| effects(f).iter().any(may)) {
        let link = f.get("who")?.get("link")?.str()?;
        let surely = effects(f).iter().any(|e| moves(e) == Some(true));
        let same = movers.forms.is_empty() || movers.link == link;
        if !surely || !same || f.get("starts")?.str()? != "act" {
            return None;
        }
        movers.link = link;
        movers.forms.push(name.clone());
    }
    (!movers.forms.is_empty()).then_some(movers)
}

/// The id a node's [`key`] names.
fn unkey(k: &str) -> Option<Id> {
    let (scope, counter) = k.split_once(':')?;
    let mut s = [0u8; 16];
    if scope.len() != 32 || !scope.is_ascii() {
        return None;
    }
    for (i, b) in s.iter_mut().enumerate() {
        *b = u8::from_str_radix(&scope[2 * i..2 * i + 2], 16).ok()?;
    }
    Id::new(replica::ids::Scope(s), counter.parse().ok()?)
}

/// What a refusal's detail keeps of a field kept from its asker: which field or fields, of which node, what is wanted
/// of them, and what was wrong with an argument. Nothing else of the detail is told: every other key may hold a value.
const TOLD: [&str; 6] = ["field", "fields", "node", "wanted", "what", "arg"];

/// Verdict `verdict` as its asker is told it: when a field its detail names is kept from the asker (`kept`, of the
/// node the detail names, of the far end `far` of the link the need reads through, else of the thing itself; a node
/// that cannot be read is kept), the detail holds only its [`TOLD`] keys and says `kept`; so the words say what is wanted
/// and by which act, never the value. A form of the world that will be refused on the way (`stops`) is of the node
/// the need reads, and is told without the value of its own field in the same way. Any other verdict is as it was.
fn kept_out(
    verdict: &Value,
    far: Option<Option<Id>>,
    kept: &dyn Fn(Option<Id>, &str) -> bool,
) -> Value {
    let mut out = verdict.clone();
    let Some(d) = verdict.get("detail") else {
        return out;
    };
    let at = match (far, d.get("node")) {
        (Some(far), _) => far.map(Some),
        (None, Some(n)) => n.str().and_then(unkey).map(Some),
        (None, None) => Some(None),
    };
    let fields: Vec<&str> = (d.get("field").into_iter())
        .chain(d.get("fields").and_then(Value::arr).unwrap_or(&[]))
        .filter_map(Value::str)
        .collect();
    let hold = !fields.is_empty() && fields.iter().any(|f| at.is_none_or(|at| kept(at, f)));
    let stops = d.get("changes").and_then(|c| c.get("stops"));
    let stops_kept = stops
        .and_then(|s| s.get("field"))
        .and_then(Value::str)
        .is_some_and(|f| at.is_none_or(|at| kept(at, f)));
    let Value::Obj(o) = &mut out else { return out };
    let Some((_, Value::Obj(d))) = o.iter_mut().find(|(k, _)| k == "detail") else {
        return out;
    };
    if hold {
        d.retain(|(k, _)| TOLD.contains(&k.as_str()));
        d.push(("kept".into(), Value::Bool(true)));
    } else if stops_kept
        && let Some((_, Value::Obj(c))) = d.iter_mut().find(|(k, _)| k == "changes")
        && let Some((_, Value::Obj(s))) = c.iter_mut().find(|(k, _)| k == "stops")
    {
        s.retain(|(k, _)| k != "found");
    }
    out
}

/// An unmet need's refusal in words from the need (#8188): what is wrong, the kind's own words for it (its `says`, read
/// from the entry's `text`), and the next step R2's fix names. Never the need's index or R2's JSON: an agent reads
/// these words and acts on them. `need` is the form's need R2 refused (none: the form as a whole), `verdict` R2's,
/// `asked` the act and the world R2 decided it on. With them, the step they name last as a fact, when it is one act the
/// rules take now ([`Asked::act_now`], #9480). In their parts: the kind's own words apart from the world's.
fn words(
    need: Option<&Value>,
    reason: &str,
    verdict: &Value,
    asked: &Asked,
) -> (Said, Option<ActNow>) {
    let d = verdict.get("detail");
    let get = |k: &str| d.and_then(|d| d.get(k));
    let text = |k: &str| get(k).map(said).unwrap_or_default();
    let of_need = |k: &str| need.and_then(|n| n.get(k)).and_then(Value::str);
    let by_actor = of_need("end") == Some("actor");
    let link = text("link");
    let this = asked.act.get("this");
    // The place a slot need wants is the actor's own already: no other place is its next step.
    let own_slot =
        reason == "slot_taken" && asked.is_among(asked.ends(get("node"), "slots", &text("slot")));
    // The act that refills or empties an amount (#8531), when the reason is one.
    let mut way: Option<Way> = None;
    // What raises an amount, among the things of the world (#11935), told after the kind's own words.
    let mut source = String::new();
    // A field kept from the asker ([`kept_out`]): what is wanted of it, never what it is.
    let is_kept = matches!(get("kept"), Some(Value::Bool(true)));
    let whose_field = || {
        let field = text("field").replace('_', " ");
        match (of_need("link"), get("node")) {
            (Some(l), _) => format!("its {}'s {field}", l.replace('_', " ")),
            (None, Some(n)) if !asked.is_this(n) => format!("{}'s {field}", said(n)),
            _ => format!("its {field}"),
        }
    };
    let what = match reason {
        "field_differs" if is_kept && get("fields").is_some() => {
            let names: Vec<String> = (get("fields").and_then(Value::arr).unwrap_or(&[]).iter())
                .map(|f| said(f).replace('_', " "))
                .collect();
            let (names, want) = (listed(&names), wanted(get("wanted")));
            match need.and_then(|n| n.get("need")).and_then(Value::str) {
                Some("any") => format!("at least one of its {names} must {want}"),
                _ => format!("its {names} together must {want}"),
            }
        }
        "field_differs" if is_kept => {
            format!("{} must {}", whose_field(), wanted(get("wanted")))
        }
        // Several fields of the thing read together (a `sum`, whose `found` is the total, or an `any`).
        "field_differs" if get("fields").is_some() => {
            let names: Vec<String> = get("fields")
                .and_then(Value::arr)
                .unwrap_or(&[])
                .iter()
                .map(|f| said(f).replace('_', " "))
                .collect();
            let (names, want) = (listed(&names), wanted(get("wanted")));
            match get("found").and_then(Value::arr) {
                Some(each) => format!(
                    "its {names} are each {}; at least one must {want}",
                    each.first().map(said).unwrap_or_default()
                ),
                None => format!(
                    "its {names} together {} {}; they must {want}",
                    if get("after_moves").is_some() {
                        "would be"
                    } else {
                        "are"
                    },
                    text("found")
                ),
            }
        }
        "field_differs" => {
            // Whose field: the place a need reads through a link, another thing by its id, else the thing's own.
            let (whose, it) = match (of_need("link"), get("node")) {
                (Some(l), _) => {
                    let l = l.replace('_', " ");
                    (format!("its {l}'s"), format!("its {l}"))
                }
                (None, Some(n)) => (format!("{}'s", said(n)), said(n)),
                _ => ("its".to_owned(), "it".to_owned()),
            };
            let field = text("field").replace('_', " ");
            let w = get("wanted");
            // What the act would make so already holds (R2's `already`, #8183): no act is needed.
            let already = matches!(get("already"), Some(Value::Bool(true)));
            match get("found") {
                Some(Value::Bool(found)) if already => format!(
                    "{it} is already {}{field}; nothing needs doing",
                    if *found { "" } else { "not " }
                ),
                Some(Value::Null) | None if already => {
                    format!("{whose} {field} is already empty; nothing needs doing")
                }
                Some(found) if already => {
                    format!(
                        "{whose} {field} is already {}; nothing needs doing",
                        said(found)
                    )
                }
                // A yes-or-no field reads as what the thing is: "it is covered; it must not be".
                Some(Value::Bool(found)) => {
                    let is = |b: bool| if b { "" } else { "not " };
                    let want = w
                        .and_then(|w| w.get("is"))
                        .map(|v| matches!(v, Value::Bool(true)))
                        .or_else(|| {
                            w.and_then(|w| w.get("not"))
                                .map(|v| !matches!(v, Value::Bool(true)))
                        })
                        .unwrap_or(!found);
                    format!("{it} is {}{field}; it must {}be", is(*found), is(want))
                }
                found => format!(
                    "{whose} {field} is {}; it must {}",
                    found.map_or_else(|| "unset".to_owned(), said),
                    wanted(w)
                ),
            }
        }
        "bad_input" if text("what") == "argument_missing" => {
            format!("it needs its {} argument", text("arg"))
        }
        // #9211: a body or a place, where the act ties this thing to another thing.
        "bad_input" if text("what") == "not_a_thing" => {
            way = Some("ask again with a thing".to_owned().into());
            format!("its {} is a thing, never a body or a place", text("arg"))
        }
        // An argument's own list names what fits (a `field`, a `value`, a listed slot or part).
        "bad_input" => {
            let what = text("what");
            let of: Vec<&str> = asked
                .act
                .get("form")
                .and_then(Value::str)
                .filter(|_| what == "not_a_choice")
                .and_then(|f| asked.entry.get("forms")?.get(f))
                .and_then(|f| f.get("takes")?.get(&text("arg"))?.get("of")?.arr())
                .unwrap_or(&[])
                .iter()
                .filter_map(Value::str)
                .collect();
            if of.is_empty() {
                format!(
                    "the form's need cannot be decided here: {}",
                    what.replace('_', " ")
                )
            } else {
                way = Some("ask again with one of these".to_owned().into());
                format!("its {} is one of {}", text("arg"), of.join(", "))
            }
        }
        // A state need read through a link with nothing at its far end that the asker may see: in no such place, tied to
        // nothing, or to a thing kept from them. The words are the same, so they tell nothing of a thing out of sight.
        // #9990: where no act of the thing makes that link, nothing its asker does changes the answer.
        "not_linked" if of_need("need") == Some("state") => {
            if !makes_link(asked.entry, &link) {
                way = Some("choose another act".to_owned().into());
            }
            format!(
                "it has no {link} in sight to read its {} from",
                of_need("field").unwrap_or("state").replace('_', " ")
            )
        }
        "not_linked" if by_actor => format!("you are not its {link}"),
        // #9211: a need of the ties this thing made itself, or of those other things made to it.
        "not_linked" if text("side") == "other" => {
            format!("no other thing is tied to it by its {link}")
        }
        "not_linked" => format!("it has no {link} yet"),
        "already_linked" if get("most_per").is_some() => format!(
            "you are already its {link} on {} of these here: {}",
            text("most_per"),
            text("on")
        ),
        "already_linked" if by_actor => {
            way = asked.stays_as_it_is(verdict);
            format!("you are already its {link}")
        }
        "already_linked" if text("side") == "other" => {
            format!("another thing is tied to it by its {link}")
        }
        "already_linked" if text("side") == "own" => match asked.ends(this, "owned", &link) {
            ends if !ends.is_empty() && asked.names(this, &link) => format!(
                "it is already tied to {} by its {link}",
                ends.iter().map(said).collect::<Vec<_>>().join(", ")
            ),
            _ => format!("it is already tied to a thing by its {link}"),
        },
        "tied_to_itself" => {
            way = Some("ask again with another thing".to_owned().into());
            format!("a thing is never its own {link}")
        }
        "already_linked" => match asked.ends(this, "links", &link) {
            [] => format!("its {link} place is taken"),
            ends if asked.is_among(ends) => {
                way = asked.stays_as_it_is(verdict);
                format!("you are already its {link}")
            }
            // #8761: a link the asker could not read by looking is said by its role alone.
            _ if !asked.names(this, &link) => format!("its {link} place is taken"),
            ends => format!(
                "its {link} place is taken by {}",
                ends.iter().map(said).collect::<Vec<_>>().join(", ")
            ),
        },
        "slot_taken" => {
            let whose = match get("node") {
                Some(n) if !asked.is_this(n) => format!("{}'s", said(n)),
                _ => "its".to_owned(),
            };
            if own_slot {
                format!("you are already in {whose} {}", text("slot"))
            } else {
                // A place the act may take instead is R2's fix, said as the next step. With none, a body in the place is
                // waited for (who it is is not said: a look shows it to whoever may see); a thing in it stays until
                // somebody takes it out.
                let another = !matches!(verdict.get("fix"), None | Some(Value::Null));
                let filling = asked.filling.filter(|_| !another);
                if !another {
                    way = Some(match filling {
                        None => {
                            "wait until it is free (look at it to see who is in it), then ask again"
                                .to_owned()
                                .into()
                        }
                        Some(([], _)) => "choose another act".to_owned().into(),
                        Some((_, take)) => asked.takes_out(get("node"), take),
                    });
                }
                let by = match filling {
                    Some(([one], _)) => format!(" by {}", said(one)),
                    Some(([one, ..], _)) => format!(" by {} and more", said(one)),
                    _ => String::new(),
                };
                match text("slot") {
                    slot if !by.is_empty() => format!("{whose} {slot} is taken{by}"),
                    slot if slot.is_empty() => {
                        format!("none of {whose} places this act could take is free")
                    }
                    slot if another => format!("{whose} {slot} is taken"),
                    slot => {
                        format!("{whose} {slot} is taken, and this act can take no other place now")
                    }
                }
            }
        }
        "not_held" => {
            let what = get("thing").map_or_else(|| "it".to_owned(), said);
            match &asked.holder {
                Some(h) => format!("{what} is not in your hand: {h} holds it"),
                None => format!("{what} is not in your hand"),
            }
        }
        "not_holding_kind" => format!("you hold no {}", text("kind")),
        // #8880: the actor's own hands, read by kind; never which thing, nor whose table it came from.
        "holding_kind" => format!("you hold a {} already", text("kind")),
        "in_hand" => format!("it is in the hand of {}", text("node")),
        // How many it takes and how many the body has free: one hand may be free where two are needed.
        "no_free_hand" => {
            let what = get("thing").map_or_else(|| "it".to_owned(), said);
            let takes = match get("hands") {
                Some(Value::Int(n)) if *n != 1 => format!("{n} free hands"),
                _ => "a free hand".to_owned(),
            };
            let free = match asked.hands() {
                Some((n, _)) if n > 0 => n.to_string(),
                _ => "none".to_owned(),
            };
            format!("{what} takes {takes}; you have {free}")
        }
        "hand_not_empty" => "your hands must be empty".to_owned(),
        // An amount the act moves (#8531): what the thing has, or has room for, what the act asks, and the act that
        // refills or empties it when one here does (said as the next step, below).
        "not_enough" | "no_room" if get("node").is_some() => {
            let node = get("node").unwrap_or(&Value::Null);
            let whose = if asked.is_this(node) {
                "its".to_owned()
            } else {
                format!("{}'s", said(node))
            };
            let field = text("field");
            let up = reason == "not_enough";
            // The act that moves it: of this thing or of that one, else of another kind that takes such a thing. With
            // none, the way on is another thing like it, by its own published field; and that no act does is said
            // only when every form of the kinds was judged and none may (`moved_elsewhere`).
            // Where the world was looked through (#11935), the nearest thing that does is named.
            let placed =
                (asked.raised).is_some_and(|r| matches!(r.by, Raises::By(_) | Raises::Nowhere));
            let found = match asked.moves_field(node, &field, up, false) {
                Some(way) => Ok(way),
                None => match asked.raised(node, &field).filter(|_| up && placed) {
                    Some((told, Some(way))) => {
                        source = told;
                        Ok(way)
                    }
                    Some((told, None)) => {
                        source = told;
                        Err(true)
                    }
                    None => asked.moved_elsewhere(node, &field, up).map(Way::from),
                },
            };
            let field = field.replace('_', " ");
            let like = if asked.is_this(node) {
                "it".to_owned()
            } else {
                said(node)
            };
            let none = match found {
                Ok(step) => {
                    way = Some(step);
                    ""
                }
                Err(open) => {
                    way = Some(if up {
                        format!("find another like {like} that has {field} left").into()
                    } else {
                        format!("find another like {like} with room for {field}").into()
                    });
                    match (open, up) {
                        (true, _) => "",
                        (false, true) => ", and no act the world's kinds offer refills it",
                        (false, false) => ", and no act the world's kinds offer empties it",
                    }
                }
            };
            if is_kept && up {
                format!("{whose} {field} is not enough for this act{none}")
            } else if is_kept {
                format!("{whose} {field} has no room for what this act puts in{none}")
            } else if up {
                format!(
                    "{whose} {field} is {}; the act takes {}{none}",
                    text("has"),
                    text("amount")
                )
            } else {
                format!(
                    "{whose} {field} has room for {}; the act puts in {}{none}",
                    text("room"),
                    text("amount")
                )
            }
        }
        _ => {
            let what = reason.replace('_', " ");
            match d.map(said).filter(|s| !s.is_empty()) {
                Some(s) => format!("{what}: {s}"),
                None if need.is_none() => format!("the form: {what}"),
                None => what,
            }
        }
    };
    let mut out = Said {
        what,
        ..Said::default()
    };
    // A state need's words are about its field's value; read through a link that ends nowhere, there is no value to
    // speak of (a barrel in no place is not waiting for rain), so they are not said.
    let says = verdict
        .get("says")
        .and_then(Value::str)
        .filter(|_| !(reason == "not_linked" && of_need("need") == Some("state")));
    if let Some(key) = says {
        let says = asked
            .entry
            .get("text")
            .and_then(|t| t.get(key))
            .and_then(Value::str)
            .unwrap_or(key);
        out.own = Some(says.to_owned());
    }
    // A count of this thing's own that only acts for others move, and R2 names no fix (#8721): said as a fact.
    if let Some(movers) = sole_movers(asked.entry, need, reason, verdict)
        && let Some(fact) = asked.others_move(&movers)
    {
        out.then = format!("; its {} {fact}", movers.field.replace('_', " "));
    } else if reason == "field_differs"
        && way.is_none()
        && let Some(found) = asked.raised
    {
        // #11935: an amount short of what the act needs, which no fix of R2's mends: an act of this thing's own that the
        // asker may do now, else what was found in the world.
        let field = text("field");
        way = (asked.moves_field(&found.of, &field, true, true)).filter(|w| w.step.is_some());
        if way.is_none()
            && let Some((told, step)) = asked.raised(&found.of, &field)
        {
            (source, way) = (told, step);
        }
    }
    out.then.push_str(&source);
    // #8122: a count the fix's act moves one fixed step at a time: how many times it takes from where the count stands.
    let often = way
        .is_none()
        .then(|| times(asked.entry, need, reason, verdict))
        .flatten();
    let mut step = None;
    // #10067: one this thing gives itself is asked of it, when it gives it now.
    let given = || {
        let step = asked.act_now(asked.gives(reason, verdict)?, this?, Vec::new())?;
        Some(Way {
            words: step.form.clone(),
            step: Some(step),
        })
    };
    if let Some(way) = way
        .or_else(given)
        .or_else(|| asked.next(verdict.get("fix")))
        && !own_slot
    {
        let often = often.map_or_else(String::new, |n| format!(", {n} times"));
        out.step = Some(format!("{}{often}", way.words));
        // The act once: asked again after it, the refusal states what is then left.
        step = way.step;
    }
    (out, step)
}

/// #8122: how many times the act R2's fix names must be done before the refused need holds, where that is a fact of
/// the entry and of the count as it stands: the need is on a whole-number field of the thing's own, short of its
/// `at_least` or over its `at_most`; the fix is a form of this thing with nothing more to give (no argument, no other
/// thing, nobody else's); and of that form's effects exactly one touches the field, a `set` of its own by a fixed whole
/// step that way. The times are the distance over the step, rounded up. None for one time, and wherever any of this
/// is not said (a value set outright, a rate, an amount moved between things, a field an argument names), and where the
/// act by its own effect ends what it needs, so it can't be done again at once (a score that passes the turn, #9480):
/// then the words name the act alone, as before. The words before it already say what the count must reach, so one who finds
/// it changed by another knows what is left.
fn times(entry: &Value, need: Option<&Value>, reason: &str, verdict: &Value) -> Option<i128> {
    let (d, fix) = (verdict.get("detail")?, verdict.get("fix")?);
    if reason != "field_differs"
        || need.is_some_and(|n| n.get("link").is_some())
        || ["node", "fields"].iter().any(|k| d.get(k).is_some())
        || fix.obj()?.iter().any(|(k, _)| k != "form")
    {
        return None;
    }
    let (form, field) = (fix.get("form")?.str()?, d.get("field")?.str()?);
    let (Value::Int(found), wanted) = (d.get("found")?, d.get("wanted")?) else {
        return None;
    };
    let gap = match (wanted.get("at_least"), wanted.get("at_most")) {
        (Some(Value::Int(n)), _) if found < n => n - found,
        (_, Some(Value::Int(n))) if found > n => n - found,
        _ => return None,
    };
    if entry.get("state")?.get(field)?.get("type")?.str()? != "int" {
        return None;
    }
    let f = entry.get("forms")?.get(form)?;
    // A form answered by code (its `hatch`) writes what its effects do not show: the entry vouches for no number.
    if f.get("hatch").is_some() {
        return None;
    }
    // Whether one of its own sets leaves a field of this thing as a need of its own says it must not be.
    let list = |k: &str| f.get(k).and_then(Value::arr).unwrap_or(&[]);
    let own = |x: &Value| ["of", "link"].iter().all(|k| x.get(k).is_none());
    let ends_itself = list("effects").iter().any(|e| {
        let (Some("set"), Some(to), Some(at)) = (
            e.get("change").and_then(Value::str),
            e.get("to"),
            e.get("field").and_then(Value::str),
        ) else {
            return false;
        };
        let bars = |n: &Value| {
            n.get("need").and_then(Value::str) == Some("state")
                && n.get("field").and_then(Value::str) == Some(at)
                && own(n)
                && (n.get("is").is_some_and(|is| is != to) || n.get("not") == Some(to))
        };
        own(e) && list("needs").iter().any(bars)
    });
    if ends_itself {
        return None;
    }
    // Every effect that may touch the field: one whose field is this one or is not a plain name, and any transfer.
    let mut touch = f.get("effects")?.arr()?.iter().filter(|e| {
        let named = e.get("field").or_else(|| e.get("into_field"));
        named.is_some_and(|n| n.str().is_none_or(|n| n == field))
            || e.get("change").and_then(Value::str) == Some("transfer")
    });
    let (Some(e), None) = (touch.next(), touch.next()) else {
        return None;
    };
    let own = e.get("change")?.str()? == "set"
        && e.get("field")?.str()? == field
        && ["of", "node", "on", "rate", "to"]
            .iter()
            .all(|k| e.get(k).is_none());
    let Value::Int(by) = e.get("by")? else {
        return None;
    };
    if !own || *by == 0 || (*by > 0) != (gap > 0) {
        return None;
    }
    let n = (gap.abs() + by.abs() - 1) / by.abs();
    (n > 1).then_some(n)
}

/// The words of a refusal with the world's own change `then` after them ([`changes_said`]): one step, the fix's and then
/// the wait, "next: hush, or wait 2 s, then ask again".
fn with_wait(mut said: Said, then: &str, wait: Option<u64>) -> Said {
    said.then.push_str(then);
    if let Some(s) = wait {
        let wait = format!("wait {s} s, then ask again");
        said.step = Some(match said.step {
            Some(step) => format!("{step}, or {wait}"),
            None => wait,
        });
    }
    said
}

/// When the world itself next changes a refused need's field (R2's `changes`, #8184), as words: what it becomes, in
/// how many seconds and by what (the trip under way ending, or a form the world starts); or, when a form the world starts
/// will be refused on the way (`stops`), what that form lacks. None when `changes` says neither. With them, the seconds
/// to wait (#9480), when that change, or a later one on the way, meets the need.
fn changes_said(field: &str, changes: &Value) -> Option<(String, Option<u64>)> {
    let whole = |v: &Value, k: &str| match v.get(k) {
        Some(Value::Int(n)) => Some(*n),
        _ => None,
    };
    let plain = |v: &Value| v.str().map_or_else(|| v.to_json(), str::to_owned);
    let spaced = |f: &str| f.replace('_', " ");
    let mut out = String::new();
    let mut wait = None;
    if let (Some(in_s), Some(to)) = (whole(changes, "in_s"), changes.get("to")) {
        let by = match changes.get("form").and_then(Value::str) {
            Some(form) => format!("by the world's {form}"),
            None => "when its trip ends".to_owned(),
        };
        out = format!(
            "; its {} becomes {} in {in_s} s, {by}",
            spaced(field),
            plain(to)
        );
        match whole(changes, "met_in_s") {
            Some(met) if met > in_s => {
                wait = Some(met);
                out.push_str(&format!(", and as needed in {met} s"));
            }
            Some(_) => wait = Some(in_s),
            None => out.push_str(", which is not as needed"),
        }
    }
    if let Some(stops) = changes.get("stops") {
        let wanted: Vec<String> = stops
            .get("wanted")
            .and_then(Value::obj)
            .unwrap_or(&[])
            .iter()
            .map(|(k, v)| match k.as_str() {
                "is" => plain(v),
                k => format!("{} {}", spaced(k), plain(v)),
            })
            .collect();
        let form = stops.get("form").and_then(Value::str)?;
        let (in_s, field) = (
            whole(stops, "in_s")?,
            spaced(stops.get("field").and_then(Value::str)?),
        );
        let wanted = wanted.join(" and ");
        out.push_str(&match stops.get("found") {
            Some(found) => format!(
                "; the world's {form} in {in_s} s will be refused: its {field} will be {} then, and must be {wanted}",
                plain(found)
            ),
            // A field kept from the asker ([`kept_out`]): what it must be, never what it will be.
            None => format!(
                "; the world's {form} in {in_s} s will be refused: its {field} must be {wanted} then"
            ),
        });
    }
    let wait = wait.and_then(|s| u64::try_from(s).ok());
    (!out.is_empty()).then_some((out, wait))
}

/// Whether bound steps do their hand step where the body stands: a [`Step::Hand`] with no walk, move or seat before
/// it, which would bring the body to the thing or measure its reach.
fn by_hand_here(steps: &[Step]) -> bool {
    for s in steps {
        match s {
            Step::Hand => return true,
            Step::WalkTo { .. } | Step::Move { .. } | Step::Sit { .. } => return false,
            Step::Wait(_) | Step::Rise | Step::Settle { .. } | Step::UseHeld => {}
        }
    }
    false
}

/// Whether `body` may do form `form` of `entry` on `node` (with the act's complete arguments `args`) from where it
/// stands (see the module doc, #4086): `Ok` for a form that walks or moves before its hand step, or has none, and for
/// a thing within the body's reach (`more`, µm, how much further than a standard body it reaches, #6521); else `out_of_reach`, with the walk to the thing that would work. A body or a thing
/// whose place the world cannot read is not refused here (unknown is not no). The body is measured at `body_at` and
/// the thing at `node_at` when given (a rider and a target in a seat that runs, where their seats are now, #8971,
/// #8990), else where the tree has them. `back`: when the thing is on a thing under way on its own course, when that
/// next rests at a stop (none: never long enough to board), world µs and the whole seconds until then (#9075), the wait
/// that is then its next step (#9480).
#[allow(clippy::too_many_arguments)]
pub fn hand_reach(
    tree: &Tree,
    entry: &Value,
    form: &str,
    args: &Args,
    body: Id,
    (body_at, node_at): (Option<Vec3>, Option<Vec3>),
    node: Id,
    (more, back): (i64, Option<Option<(i64, i64)>>),
) -> Result<(), Told> {
    let Ok(steps) = skills::form_runner::bind_with(entry, form, args) else {
        return Ok(());
    };
    let at = (body_at, node_at);
    if !by_hand_here(&steps)
        || crate::acts::body_measured(tree, body, body_at).is_none()
        || node_at
            .or_else(|| crate::acts::world_at(tree, node))
            .is_none()
        || crate::acts::within_reach(tree, entry, body, at, node, more)
    {
        return Ok(());
    }
    // #8971: a body a moving thing carries walks nowhere: it is told how far, and a rider's next step.
    let frame = tree.handle(body).and_then(|h| tree.node(h)).and_then(|n| {
        Some(replica::pose::Frame {
            node: n.parent()?,
            slot: Some(n.slot()?),
        })
    });
    if frame.is_some_and(|f| sim::reach::rides(tree, f)) {
        let gap = crate::acts::reach_gap_of(tree, entry, body, at, node, more);
        return Err(Refusal {
            name: "out_of_reach",
            detail: skills::form_runner::out_of_ride(node, gap),
        }
        .into());
    }
    // #9075: a thing on a thing under way on its own course (a punt out on its loop) is waited for until that thing
    // rests at a stop; one that never rests that long is said so; one at rest anywhere is walked to.
    if let Some(rest) = back {
        let show = replica::world_model::show(node);
        let words = match rest {
            Some((_, s)) => format!(
                "the form's hand step is done where the body stands, and {show} is beyond its reach, on a thing under \
                 way: at rest at a stop in {s} s"
            ),
            None => format!(
                "the form's hand step is done where the body stands, and {show} is beyond its reach, on a thing under \
                 way that never rests at a stop long enough to board; next: choose a thing not on it"
            ),
        };
        let wait = rest.map(|(_, s)| s);
        return Err(sim::slots::wait_told("out_of_reach", words, wait));
    }
    Err(Refusal {
        name: "out_of_reach",
        detail: format!(
            "the form's hand step is done where the body stands, and {} is beyond its reach: walk to it first {}",
            replica::world_model::show(node),
            Value::object([
                ("step", Value::s("walk_to")),
                ("thing", Value::Str(key(node)))
            ])
            .to_json()
        ),
    }
    .into())
}

#[cfg(test)]
#[path = "../tests/source_text/mod.rs"]
mod source_text;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::closed::Closed;

    /// A refusal's words alone ([`super::words`]).
    fn words(need: Option<&Value>, reason: &str, verdict: &Value, asked: &Asked) -> String {
        super::words(need, reason, verdict, asked).0.words()
    }

    /// #8867: a hand on a crew's load reads as full but holds nothing of the actor's own. A form of the load that only
    /// its holder may start (`who: holder`) is not the actor's, and a need of a free hand is not met; a thing the actor
    /// does hold, in hand or as a two-handed thing's second hand, is still read as its own.
    #[test]
    fn i8867_a_hand_on_a_load_holds_nothing_of_the_actors() {
        let scope = replica::ids::Scope([0x86; 16]);
        let id = |n| Id::new(scope, n).unwrap();
        let (actor, load, crate_) = (id(1), id(2), id(3));
        use sim::slots::hands::Hand;
        let hand = |slot| Hand {
            resource: replica::encode::Name::new(&format!("test:hand-{slot}")).unwrap(),
            slot,
        };
        let all = [hand(1), hand(2)];
        let p = |s: &str| replica::rules::json::parse(s).unwrap();
        let kinds = p(r#"{"test:plank": {"kind": "test:plank", "forms": {
            "spin": {"who": "holder", "starts": "act", "needs": [{"need": "hand", "free": true}], "steps": []}}}}"#);
        // Both hands on the load; one on the load and one free; a two-handed thing held, no load.
        // What the hands' slots hold, the hands free, the two-handed things held, and how the hands read.
        type Row<'a> = (&'a [Option<Id>], &'a [Hand], &'a [Id], [Value; 2]);
        let rows: [Row; 3] = [
            (&[None, None], &[], &[], [load_in_hand(), load_in_hand()]),
            (
                &[None, None],
                &[hand(1)],
                &[],
                [Value::Null, load_in_hand()],
            ),
            (
                &[Some(crate_), None],
                &[],
                &[crate_],
                [Value::Str(key(crate_)), Value::Str(key(crate_))],
            ),
        ];
        for (held, free, two, want) in rows {
            let hands = hands_read(&all, held, free, two);
            let read: Vec<Value> = hands.iter().map(|(_, v)| v.clone()).collect();
            assert_eq!(read, want, "{held:?} {free:?}");
            assert!(
                !read.contains(&Value::Str(key(load))),
                "the load is never the actor's: {read:?}"
            );
            let state = Value::object([
                ("actor", Value::Str(key(actor))),
                (
                    "nodes",
                    Value::Obj(vec![
                        (
                            key(actor),
                            Value::object([
                                ("kind", Value::s("souls:body")),
                                ("hands", Value::Obj(hands)),
                            ]),
                        ),
                        (key(load), Value::object([("kind", Value::s("test:plank"))])),
                    ]),
                ),
            ]);
            let act = Value::object([("this", Value::Str(key(load))), ("form", Value::s("spin"))]);
            let may = replica::who_may::who_may_parts(
                Some(&kinds),
                Some(&act),
                Some(&state),
                Some(&Value::s("world")),
            );
            println!(
                "#8867 {read:?}: who may spin the load: {:?}",
                may.get("verdict")
            );
            assert_eq!(
                may.get("verdict").and_then(Value::str),
                Some("no"),
                "a hand on the load is not its holder's: {read:?}"
            );
        }
    }

    /// #8935: a thing that borrows a two-handed entry (field 27) is two-handed in the actor's hands, as its record
    /// reads it, though its own kind's entry says nothing; one of its own two-handed kind is too, and one that borrows
    /// a one-handed entry is not, whatever its own kind's entry says.
    #[test]
    fn i8935_a_borrowed_entry_says_the_hands() {
        let kinds = replica::world_model::parse_kinds(
            r#"
{1: "test:ground", 2: "place", 11: ["thing"]}
{1: "test:crate", 2: "thing"}
{1: "test:box", 2: "thing"}
{1: "test:mug", 2: "thing"}
"#,
        )
        .expect("the kinds");
        let world = r#"{1: [], 2: {}, 3: [
            {1: 1, 2: "test:ground"},
            {1: 2, 2: "test:box", 3: 1, 6: {27: "test:crate"}},
            {1: 3, 2: "test:crate", 3: 1},
            {1: 4, 2: "test:crate", 3: 1, 6: {27: "test:mug"}},
            {1: 5, 2: "test:box", 3: 1}
        ], 4: []}"#;
        let draft = replica::world_model::parse_world(&kinds, world).expect("the world");
        let (tree, _) = Tree::load(&draft).expect("loads");
        let entries = replica::rules::json::parse(
            r#"{"test:crate": {"kind": "test:crate", "motion": {"how": "two_hands"}},
                "test:box": {"kind": "test:box"},
                "test:mug": {"kind": "test:mug", "motion": {"how": "one_hand"}}}"#,
        )
        .expect("the entries");
        let id = |n| Id::new(replica::ids::FIXTURE_SCOPE_A, n).unwrap();
        for (n, what, want) in [
            (2, "a box borrowing the crate's entry", true),
            (3, "a crate", true),
            (4, "a crate borrowing the mug's entry", false),
            (5, "a box", false),
        ] {
            assert_eq!(two_handed(&tree, &[], &entries, id(n)), want, "{what}");
        }
    }

    /// #9480: ids, names and numbers are told; anything else leaves no step.
    #[test]
    fn i9480_a_step_names_only_what_the_act_was_decided_with() {
        let id = |n| Id::new(replica::ids::Scope([0x94; 16]), n).unwrap();
        let of = |args: Vec<(&str, Value, bool)>| ActNow {
            form: "brush".into(),
            this: Value::Str(key(id(1))),
            args: args
                .into_iter()
                .map(|(k, v, thing)| (k.to_owned(), v, thing))
                .collect(),
        };
        let thing = |n| Value::Str(key(id(n)));
        let step = of(vec![
            ("with", thing(2), true),
            ("way", Value::s("along"), false),
        ]);
        let (this, step) = step.sent(&[id(1), id(2)]).expect("both are named");
        assert_eq!(this, id(1));
        assert_eq!(step.ids().collect::<Vec<_>>(), [id(1), id(2)]);
        // A thing, or the thing it is done on, the act was not decided with; a choice that is no name; a yes or no.
        for (args, named) in [
            (vec![("with", thing(3), true)], vec![id(1), id(2)]),
            (vec![], vec![id(2)]),
            (vec![("way", Value::s("two words"), false)], vec![id(1)]),
            (vec![("way", Value::Bool(true), false)], vec![id(1)]),
        ] {
            assert!(of(args).sent(&named).is_none());
        }
    }

    /// #9480: a need of a field kept from others, met or not, leaves the same answer: no step, so its absence says
    /// nothing of the field. The same need of a field that is everyone's gives the step when it is met.
    #[test]
    fn i9480_a_step_says_nothing_of_a_field_kept_from_the_asker() {
        let p = |t: &str| replica::rules::json::parse(t).unwrap();
        let steps = |audience: &str, secret: bool| {
            let entry = p(&format!(
                r#"{{ "format": "souls-entry/1", "kind": "test:chest", "owner": "thing",
                "state": {{ "shut": {{ "n": 28, "type": "bool", "default": true, "audience": {{ "rule": "everyone" }} }},
                  "secret": {{ "n": 29, "type": "bool", "default": false, "audience": {{ "rule": "{audience}" }} }} }},
                "forms": {{ "open": {{ "who": "anyone", "starts": "act",
                  "needs": [{{ "need": "state", "field": "secret", "is": true }}], "steps": [], "effects": [] }} }} }}"#
            ));
            let kinds = Value::object([("test:chest", entry.clone())]);
            let act = p(r#"{"this": "c1", "form": "look", "args": {}}"#);
            let state = p(&format!(
                r#"{{"actor": "b1", "now_us": 0, "moves": {{}}, "nodes": {{ "b1": {{"hands": {{"left": null, "right": null}}}},
                  "c1": {{"kind": "test:chest", "fields": {{"secret": {secret}}}}} }} }}"#
            ));
            let asked = Asked {
                entry: &entry,
                act: &act,
                state: &state,
                kinds: [&kinds, &kinds, &Value::Null],
                holder: None,
                hidden: &Hidden::new(),
                filling: None,
                raised: None,
            };
            asked.act_now("open", &Value::s("c1"), Vec::new()).is_some()
        };
        assert_eq!([true, false].map(|s| steps("everyone", s)), [true, false]);
        assert_eq!([true, false].map(|s| steps("owner", s)), [false, false]);
    }

    /// #9480: a step whose own need counts over the thing's siblings (`most_per`) is told only where the input states
    /// them: unstated, the rules count this thing alone and find room the world does not.
    #[test]
    fn i9480_a_step_that_counts_siblings_is_told_only_where_they_are_stated() {
        let p = |t: &str| replica::rules::json::parse(t).unwrap();
        let entry = p(
            r#"{ "format": "souls-entry/1", "kind": "test:note", "owner": "thing",
            "links": { "author": { "n": 1, "from": "soul", "most": 1, "most_per": 1, "per": "parent",
              "audience": { "rule": "everyone" } } },
            "forms": { "pin": { "who": "anyone", "starts": "act",
              "needs": [{ "need": "most_per", "link": "author" }], "steps": [], "effects": [] } } }"#,
        );
        let kinds = Value::object([("test:note", entry.clone())]);
        let act = p(r#"{"this": "n1", "form": "look", "args": {}}"#);
        let step = |board: &str, other: &str| {
            let state = p(&format!(
                r#"{{"actor": "b1", "now_us": 0, "moves": {{}}, "nodes": {{ "b1": {{"hands": {{"left": null}}}}{board},
                  "n1": {{"kind": "test:note", "links": {{"author": []}}}},
                  "n2": {{"kind": "test:note", "links": {{"author": [{other}]}}}} }} }}"#
            ));
            let asked = Asked {
                entry: &entry,
                act: &act,
                state: &state,
                kinds: [&kinds, &kinds, &Value::Null],
                holder: None,
                hidden: &Hidden::new(),
                filling: None,
                raised: None,
            };
            asked.act_now("pin", &Value::s("n1"), Vec::new()).is_some()
        };
        let board = r#", "parent of n1": {"children": ["n1", "n2"]}"#;
        assert!(step(board, ""), "none has one yet");
        assert!(!step(board, r#""b1""#), "the actor has its one");
        assert!(!step("", r#""b1""#), "the siblings are not stated");
        assert!(!step("", ""), "nor is it guessed when there is room");
    }

    /// #8935: a need of every hand empty refused while a hand is on a crew's load names the way out, leaving the
    /// crew, as a need of a free hand does (#8867), never a put; a body on no load, or another refusal, keeps R2's.
    #[test]
    fn i8935_hands_on_a_load_are_freed_by_leaving_the_crew() {
        let id = |n| Id::new(replica::ids::Scope([0x89; 16]), n).unwrap();
        let on = sim::slots::hands::OnLoad {
            activity: id(1),
            load: id(2),
            hands: 1,
        };
        for name in ["no_free_hand", "hand_not_empty"] {
            let said = left_by_the_crew(name, id(3), Some(on)).map(|r| r.detail);
            println!("#8935 {name}: {said:?}");
            let said = said.unwrap_or_else(|| panic!("{name}: the crew's way out"));
            assert!(
                said.contains("activity:leave") && !said.contains("put"),
                "{name}: {said}"
            );
            assert!(
                left_by_the_crew(name, id(3), None).is_none(),
                "{name}, no load"
            );
        }
        assert!(left_by_the_crew("not_held", id(3), Some(on)).is_none());
    }

    /// #7616: a state need read through a link names the link by the entry's kind, so a thing of another namespace
    /// that borrows the entry finds the links the entry's forms made.
    #[test]
    fn a_link_is_named_by_the_entrys_kind() {
        let entry = replica::rules::json::parse(r#"{"kind": "lib:board"}"#).unwrap();
        assert_eq!(link_kind(&entry, "own:stand@2"), "lib:board");
        assert_eq!(
            replica::audience::link_type(link_kind(&entry, "own:stand@2"), "white"),
            replica::audience::link_type("lib:board", "white")
        );
        let none = replica::rules::json::parse("{}").unwrap();
        assert_eq!(link_kind(&none, "own:stand@2"), "own:stand");
    }

    /// [`words`] for a verdict as it was recorded; `input` its `{act, state}`, where the words read them.
    fn say(
        need: Option<&Value>,
        reason: &str,
        verdict: &Value,
        entry: &Value,
        input: &Value,
    ) -> String {
        let none = Value::Null;
        let asked = Asked {
            entry,
            act: input.get("act").unwrap_or(&none),
            state: input.get("state").unwrap_or(&none),
            kinds: [&none, &none, &none],
            holder: None,
            hidden: &Hidden::new(),
            filling: None,
            raised: None,
        };
        words(need, reason, verdict, &asked)
    }

    /// A refusal's words about a field kept from the asker say what is wanted of it and never a value: what it is, what
    /// several come to, what it has or has room for, the amount as cut down to it, what the world will make of it,
    /// and what it will be when a form of the world is refused. For an asker the field is told to, the verdict is the
    /// one it was, so its words are the same bytes.
    #[test]
    fn a_refusal_says_no_value_of_a_field_kept_from_the_asker() {
        let p = |s: &str| replica::rules::json::parse(s).unwrap();
        let other = "0123456789abcdef0123456789abcdef:7";
        let cases = [
            (
                r#"{"need": "state", "field": "count", "at_least": 3}"#,
                r#"{"reason": "field_differs", "detail": {"field": "count", "found": 41, "wanted": {"at_least": 3}}}"#.to_owned(),
                "its count must be at least 3",
            ),
            (
                r#"{"need": "state", "field": "count", "is": 41}"#,
                r#"{"reason": "field_differs", "detail": {"field": "count", "found": 41, "wanted": {"is": 41}, "already": true}}"#.to_owned(),
                "its count must be 41",
            ),
            (
                r#"{"need": "state", "field": "count", "at_most": 3, "link": "home"}"#,
                r#"{"reason": "field_differs", "detail": {"field": "count", "found": 41, "wanted": {"at_most": 3}}}"#.to_owned(),
                "its home's count must be at most 3",
            ),
            (
                r#"{"need": "state", "field": "count", "at_most": 3}"#,
                format!(r#"{{"reason": "field_differs", "detail": {{"node": "{other}", "field": "count", "found": 41, "wanted": {{"at_most": 3}}}}}}"#),
                "01:7's count must be at most 3",
            ),
            (
                r#"{"need": "sum", "fields": ["count", "spare"], "at_least": 50}"#,
                r#"{"reason": "field_differs", "detail": {"fields": ["count", "spare"], "found": 41, "wanted": {"at_least": 50}, "after_moves": true}}"#.to_owned(),
                "its count and spare together must be at least 50",
            ),
            (
                r#"{"need": "any", "fields": ["count", "spare"], "not": 41}"#,
                r#"{"reason": "field_differs", "detail": {"fields": ["count", "spare"], "found": [41, 41], "wanted": {"not": 41}}}"#.to_owned(),
                "at least one of its count and spare must not be 41",
            ),
            (
                r#"{"need": "enough", "field": "count"}"#,
                format!(r#"{{"reason": "not_enough", "detail": {{"node": "{other}", "field": "count", "has": 41, "amount": 99}}}}"#),
                "01:7's count is not enough for this act",
            ),
            (
                r#"{"need": "room", "field": "count"}"#,
                format!(r#"{{"reason": "no_room", "detail": {{"node": "{other}", "field": "count", "room": 41, "amount": 41}}}}"#),
                "01:7's count has no room for what this act puts in",
            ),
        ];
        let input = p(r#"{"act": {"this": "0123456789abcdef0123456789abcdef:1"}}"#);
        for (need, verdict, kept_words) in &cases {
            let (need, verdict) = (p(need), p(verdict));
            let reason = verdict.get("reason").and_then(Value::str).unwrap();
            let far = need.get("link").map(|_| Some(unkey(other).unwrap()));
            // Told the field: the verdict it was.
            let told = kept_out(&verdict, far, &|_, _| false);
            assert_eq!(told.to_json(), verdict.to_json());
            // Not told it: no value, in the detail or in the words.
            let cut = kept_out(&verdict, far, &|_, field| field == "count");
            assert!(
                !cut.to_json().contains("41")
                    || need.get("is").is_some()
                    || need.get("not").is_some(),
                "{}",
                cut.to_json()
            );
            let left = cut.get("detail").and_then(Value::obj).unwrap();
            for (k, _) in left {
                assert!(k == "kept" || TOLD.contains(&k.as_str()), "{k}");
            }
            let w = say(Some(&need), reason, &cut, &p("{}"), &input);
            assert!(w.starts_with(kept_words), "{w}");
        }
        // The node the detail names is asked, the far end of the need's link, else the thing itself; one that cannot
        // be read is kept.
        let at = std::cell::RefCell::new(Vec::new());
        let note = |id: Option<Id>, _: &str| {
            at.borrow_mut().push(id);
            false
        };
        let far = unkey("fedcba9876543210fedcba9876543210:9").unwrap();
        kept_out(&p(&cases[0].1), None, &note);
        kept_out(&p(&cases[3].1), None, &note);
        kept_out(&p(&cases[0].1), Some(Some(far)), &note);
        assert_eq!(*at.borrow(), vec![None, unkey(other), Some(far)]);
        let unread = p(
            r#"{"reason": "field_differs", "detail": {"node": "nowhere", "field": "count", "found": 41, "wanted": {"is": 1}}}"#,
        );
        for cut in [
            kept_out(&unread, None, &|_, _| false),
            kept_out(&p(&cases[0].1), Some(None), &|_, _| false),
        ] {
            assert!(cut.get("detail").unwrap().get("found").is_none());
        }
        // Only what is listed is told: a key not known here is not.
        let later = p(
            r#"{"reason": "field_differs", "detail": {"field": "count", "wanted": {"at_least": 3}, "later": 41}}"#,
        );
        let cut = kept_out(&later, None, &|_, _| true);
        assert!(!cut.to_json().contains("41"), "{}", cut.to_json());
        // What the world will make of the field, and a form of the world that will be refused on the way.
        let changes = r#""changes": {"in_s": 2, "to": 41, "form": "fill", "stops": {"form": "sprout", "in_s": 60, "field": "water", "found": 41, "wanted": {"at_least": 50}}}"#;
        let verdict = p(&format!(
            r#"{{"reason": "field_differs", "detail": {{"field": "count", "found": 41, "wanted": {{"at_least": 50}}, {changes}}}}}"#
        ));
        let cut = kept_out(&verdict, None, &|_, field| field == "count");
        assert!(!cut.to_json().contains("41"), "{}", cut.to_json());
        let cut = kept_out(&verdict, None, &|_, field| field == "water");
        let c = cut.get("detail").unwrap().get("changes").unwrap();
        assert!(c.get("stops").unwrap().get("found").is_none());
        assert_eq!(
            c.get("to"),
            Some(&Value::Int(41)),
            "the field told is as it was"
        );
        // The form's field is asked of the node the need reads: the far end of its link.
        at.borrow_mut().clear();
        kept_out(&verdict, Some(Some(far)), &note);
        assert_eq!(*at.borrow(), vec![Some(far), Some(far)]);
        let cut = kept_out(&verdict, Some(None), &|_, _| false);
        assert!(!cut.to_json().contains("41"), "no far end: kept");
        assert_eq!(
            changes_said("count", c).unwrap().0,
            "; its count becomes 41 in 2 s, by the world's fill, which is not as needed; the world's sprout in 60 s \
             will be refused: its water must be at least 50 then"
        );
    }

    /// #8188: the refusals of the every-act sweep (#8123) that reached the agent as `need n (what) {json}`, each read
    /// again from R2's verdict as it was recorded: words from the need, the kind's own words for it, and the next
    /// step, never the index or the JSON.
    #[test]
    fn i8188_a_needs_refusal_is_in_say() {
        let p = |s: &str| replica::rules::json::parse(s).unwrap();
        let raw = |w: &str| w.contains("need ") || w.contains('{');
        // The piano's play_secondo by a Soul already its player: need 1, `unlinked` `player`, `end: actor`.
        let piano = p(r#"{"text": {"not_playing": "You are not playing it."}}"#);
        let need = p(r#"{"need": "unlinked", "link": "player", "end": "actor"}"#);
        let verdict = p(
            r#"{"verdict": "no", "reason": "already_linked", "need": 1, "detail": {"link": "player", "count": 1},
              "fix": {"form": "leave_secondo"}}"#,
        );
        let w = say(Some(&need), "already_linked", &verdict, &piano, &p("{}"));
        assert_eq!(w, "you are already its player; next: leave_secondo");
        // Its `secondo` taken by another: named by the short id the client resolves.
        let need = p(r#"{"need": "unlinked", "link": "secondo"}"#);
        let verdict = p(
            r#"{"verdict": "no", "reason": "already_linked", "need": 0, "detail": {"link": "secondo", "count": 1}}"#,
        );
        let ada = p(
            r#"{"act": {"this": "t1"}, "state": {"actor": "b1", "nodes": {"t1": {"links": {
              "secondo": ["a20123456789abcdef0123456789abcd:0"]}}}}}"#,
        );
        let w = say(Some(&need), "already_linked", &verdict, &piano, &ada);
        assert_eq!(w, "its secondo place is taken by a2:0");
        // The rain barrel's collect in no place: need 3, `state` `rain` through its `place` link, which ends nowhere.
        // Its `says` is about the rain's amount, so it is not said: the barrel is not waiting for rain.
        let barrel = p(
            r#"{"text": {"no_rain": "There is no collectable rain now; wait for authoritative rainy weather."}}"#,
        );
        let need = p(
            r#"{"need": "state", "link": "place", "field": "rain", "at_least": 101, "says": "no_rain"}"#,
        );
        let verdict = p(
            r#"{"verdict": "no", "reason": "not_linked", "need": 3, "detail": {"link": "place", "count": 0},
              "fix": null, "says": "no_rain"}"#,
        );
        let w = say(Some(&need), "not_linked", &verdict, &barrel, &p("{}"));
        assert_eq!(
            w,
            "it has no place in sight to read its rain from; next: choose another act"
        );
        assert!(!raw(&w));
        // The guitar's play_sad while it plays happy: need 2, `state` `music`.
        let need = p(r#"{"need": "state", "field": "music", "is": "silent"}"#);
        let verdict = p(r#"{"verdict": "no", "reason": "field_differs", "need": 2,
              "detail": {"field": "music", "found": "happy", "wanted": {"is": "silent"}},
              "fix": {"form": "stop"}}"#);
        let w = say(Some(&need), "field_differs", &verdict, &p("{}"), &p("{}"));
        assert_eq!(w, "its music is happy; it must be silent; next: stop");
        // #9085: the kind author's own words come first and may be long; cut to an answer's 240 bytes, the step stays.
        let guitar = p(&format!(
            r#"{{"text": {{"loud": "{}"}}}}"#,
            "The guitar is still ringing from the last song, and a sad one cannot start over it. "
                .repeat(4)
        ));
        let verdict = p(r#"{"verdict": "no", "reason": "field_differs", "need": 2,
              "detail": {"field": "music", "found": "happy", "wanted": {"is": "silent"}},
              "fix": {"form": "stop"}, "says": "loud"}"#);
        let w = say(Some(&need), "field_differs", &verdict, &guitar, &p("{}"));
        assert!(
            w.len() > replica::intents::DETAIL_MOST && w.ends_with("; next: stop"),
            "{w}"
        );
        let said = replica::intents::answer_detail(&w).unwrap();
        assert!(said.len() <= replica::intents::DETAIL_MOST, "{said}");
        assert!(
            said.starts_with("its music is happy; it must be silent: The guitar"),
            "{said}"
        );
        assert!(said.ends_with("…; next: stop"), "{said}");
        // An author's own words are said whole, and the step is the world's.
        let own = || Said {
            what: "it is wet".into(),
            own: Some("Wait; next: dry it".into()),
            ..Said::default()
        };
        let trip = "; its rain becomes 0 in 2 s, when its trip ends";
        let stop = Said {
            step: Some("stop".into()),
            ..own()
        };
        assert_eq!(
            with_wait(stop, trip, Some(2)).words(),
            "it is wet: Wait; next: dry it; its rain becomes 0 in 2 s, when its trip ends; next: stop, or wait 2 s, \
             then ask again"
        );
        let waits = with_wait(own(), trip, Some(2));
        assert_eq!(waits.own, own().own, "not split at its own words");
        assert_eq!(waits.step.as_deref(), Some("wait 2 s, then ask again"));
        // One whose need no longer holds as it lands says what to do next.
        let now = changed(
            told_in("field_differs", own(), None),
            "before you were done",
        );
        assert_eq!(
            now.refusal.detail,
            "it changed before you were done: it is wet: Wait; next: dry it; next: look at it again and ask for what \
             it offers now"
        );
        let parts = now.parts().expect("its words are its parts'");
        assert_eq!(parts.own, own().own);
        assert_eq!(parts.step.as_deref(), Some(LOOK_AGAIN));
        // A bass guitar not in hand (`held_by_actor`, an empty detail), and a yes-or-no field.
        let verdict = p(
            r#"{"verdict": "no", "reason": "not_held", "need": 0, "detail": {},
              "fix": {"step": "take", "thing": "0123456789abcdef0123456789abcdef:7"}}"#,
        );
        let need = p(r#"{"need": "held_by_actor"}"#);
        let w = say(Some(&need), "not_held", &verdict, &p("{}"), &p("{}"));
        assert_eq!(w, "it is not in your hand; next: pick_up 01:7");
        let need = p(r#"{"need": "state", "field": "covered", "is": false}"#);
        let verdict = p(r#"{"verdict": "no", "reason": "field_differs", "need": 1,
              "detail": {"field": "covered", "found": true, "wanted": {"is": false}}}"#);
        let w = say(Some(&need), "field_differs", &verdict, &p("{}"), &p("{}"));
        assert_eq!(w, "it is covered; it must not be");
        // A reason with no words of its own keeps its detail, as words.
        let verdict = p(r#"{"verdict": "no", "reason": "no_room", "need": 0,
              "detail": {"from": "0123456789abcdef0123456789abcdef:7", "room": 3}}"#);
        let w = say(
            Some(&p(r#"{"need": "room"}"#)),
            "no_room",
            &verdict,
            &p("{}"),
            &p("{}"),
        );
        assert_eq!(w, "no room: from 01:7, room 3");
        // A kind named by its exact id: what is not held, and the take that would hold it.
        let verdict = p(
            r#"{"verdict": "no", "reason": "not_holding_kind", "need": 0, "detail": {"kind": "lib:letter"},
              "fix": {"step": "take", "kind": "lib:letter"}}"#,
        );
        let need = p(r#"{"need": "hand", "holding": "lib:letter"}"#);
        let w = say(
            Some(&need),
            "not_holding_kind",
            &verdict,
            &p("{}"),
            &p("{}"),
        );
        assert_eq!(w, "you hold no lib:letter; next: pick_up lib:letter");
        // What the act would make so already holds (R2's `already`, #8183): said so, with nothing to do.
        let need = p(r#"{"need": "state", "field": "locked", "is": true}"#);
        let verdict = p(r#"{"verdict": "no", "reason": "field_differs", "need": 0,
              "detail": {"field": "locked", "found": false, "wanted": {"is": true}, "already": true}, "fix": null}"#);
        let w = say(Some(&need), "field_differs", &verdict, &p("{}"), &p("{}"));
        assert_eq!(w, "it is already not locked; nothing needs doing");
        let verdict = p(r#"{"verdict": "no", "reason": "field_differs", "need": 0,
              "detail": {"field": "condition", "found": "whole", "wanted": {"is": "torn"}, "already": true}}"#);
        let w = say(Some(&need), "field_differs", &verdict, &p("{}"), &p("{}"));
        assert_eq!(w, "its condition is already whole; nothing needs doing");
        let verdict = p(r#"{"verdict": "no", "reason": "field_differs", "need": 0,
              "detail": {"field": "page", "found": null, "wanted": {"not": null}, "already": true}}"#);
        let w = say(Some(&need), "field_differs", &verdict, &p("{}"), &p("{}"));
        assert_eq!(w, "its page is already empty; nothing needs doing");
    }

    /// #8531: a set is a way out too: one to a value (`to`), and one on the thing an argument names. With none of
    /// these two things' acts, the act of another kind that takes such a thing; with none at all, another thing like
    /// it, and the word that no act does only when the kinds are known and none may.
    #[test]
    fn i8531_a_set_to_a_value_or_on_an_argument_is_the_way() {
        let p = |s: &str| replica::rules::json::parse(s).unwrap();
        let (none, empty) = (Value::Null, Value::Obj(Vec::new()));
        let say_with = |entry: &Value, kinds: &Value, input: &Value, verdict: &Value| {
            let asked = Asked {
                entry,
                act: input.get("act").unwrap_or(&none),
                state: input.get("state").unwrap_or(&none),
                // the world's own kinds: none defined where its kinds are known, else not known either
                kinds: [
                    kinds,
                    kinds,
                    if kinds.obj().is_some() { &empty } else { &none },
                ],
                holder: None,
                hidden: &Hidden::new(),
                filling: None,
                raised: None,
            };
            let reason = verdict
                .get("reason")
                .and_then(Value::str)
                .unwrap()
                .to_owned();
            words(None, &reason, verdict, &asked)
        };
        // A kettle whose own `fill` sets its water to 4, an absolute value: the refill; `pour_out` sets it to 0.
        let kettle = p(r#"{"forms": {
            "pour": {"starts": "act", "effects": [{"change": "transfer", "field": "water", "from": "this", "into": "this", "into_field": "spare", "amount": 1}]},
            "fill": {"starts": "act", "effects": [{"change": "set", "field": "water", "to": 4}]},
            "pour_out": {"starts": "act", "effects": [{"change": "set", "field": "water", "to": 0}]}}}"#);
        let input = p(
            r#"{"act": {"this": "k1", "form": "pour"}, "state": {"nodes": {"k1": {"kind": "t:kettle"}}}}"#,
        );
        let short = p(
            r#"{"reason": "not_enough", "detail": {"node": "k1", "field": "water", "has": 0, "amount": 1}}"#,
        );
        assert_eq!(
            say_with(&kettle, &none, &input, &short),
            "its water is 0; the act takes 1; next: fill"
        );
        let full = p(
            r#"{"reason": "no_room", "detail": {"node": "k1", "field": "water", "room": 0, "amount": 1}}"#,
        );
        assert_eq!(
            say_with(&kettle, &none, &input, &full),
            "its water has room for 0; the act puts in 1; next: pour_out"
        );
        // A tap whose `fill` sets the water of the vessel its argument names; the act given that vessel.
        let tap = p(r#"{"forms": {
            "rinse": {"starts": "act", "takes": {"vessel": {"type": "thing"}}, "effects": [{"change": "transfer", "field": "water", "from": {"arg": "vessel"}, "into": "this", "amount": 1}]},
            "fill": {"starts": "act", "takes": {"vessel": {"type": "thing"}}, "effects": [{"change": "set", "of": {"arg": "vessel"}, "field": "water", "by": 2}]}}}"#);
        let input = p(
            r#"{"act": {"this": "t1", "form": "rinse", "args": {"vessel": "v1"}},
            "state": {"nodes": {"t1": {"kind": "t:tap"}, "v1": {"kind": "t:jug"}}}}"#,
        );
        let short = p(
            r#"{"reason": "not_enough", "detail": {"node": "v1", "field": "water", "has": 0, "amount": 1}}"#,
        );
        assert_eq!(
            say_with(&tap, &none, &input, &short),
            "v1's water is 0; the act takes 1; next: fill"
        );
        // Nothing of these two things refills it, and the world's kinds are not known: another like it is the way,
        // with no claim that no act does.
        let dry = p(r#"{"forms": {"rinse": {"starts": "act", "effects": []}}}"#);
        let w = say_with(&dry, &none, &input, &short);
        assert_eq!(
            w,
            "v1's water is 0; the act takes 1; next: find another like v1 that has water left"
        );
        // Another kind's act that takes a jug by an argument refills it (a well's `draw`, the kinds it selects a list).
        let well = r#""t:well": {"forms": {"draw": {"starts": "act",
            "takes": {"into": {"type": "thing", "select": {"of": "things", "kind": ["t:jug"]}}},
            "effects": [{"change": "transfer", "field": "water", "from": "this", "into": {"arg": "into"}, "amount": 1}]}}}"#;
        let kinds = p(&format!(r#"{{"t:tap": {{"forms": {{}}}}, {well}}}"#));
        assert_eq!(
            say_with(&dry, &kinds, &input, &short),
            "v1's water is 0; the act takes 1; next: draw, an act of t:well (find one)"
        );
        // The kinds known and none of their acts refills a jug (the well's fills another kind): said, with the way on.
        let kinds = p(&format!(
            r#"{{"t:jug": {{"forms": {{}}}}, {}}}"#,
            well.replace("t:jug", "t:pail")
        ));
        assert_eq!(
            say_with(&dry, &kinds, &input, &short),
            "v1's water is 0; the act takes 1, and no act the world's kinds offer refills it; next: find another like v1 that has water left"
        );
        // A kind the world itself defines that refills a jug is searched with the rest (#7636): its act is the step.
        let own = p(&format!("{{{}}}", well.replace("t:well", "w:well")));
        let asked = Asked {
            entry: &dry,
            act: input.get("act").unwrap(),
            state: input.get("state").unwrap(),
            kinds: [&kinds, &kinds, &own],
            holder: None,
            hidden: &Hidden::new(),
            filling: None,
            raised: None,
        };
        assert_eq!(
            words(None, "not_enough", &short, &asked),
            "v1's water is 0; the act takes 1; next: draw, an act of w:well (find one)"
        );
        // Two revisions of one world kind under one plain name, only the newer with the act: it is judged too, so
        // its act is the step and nothing says that no act refills it, whichever order they are held in.
        let (old_rev, new_rev) = (p(r#"{"forms": {}}"#), own.get("w:well").unwrap().clone());
        for revs in [[&old_rev, &new_rev], [&new_rev, &old_rev]] {
            let own = Value::Obj(
                revs.iter()
                    .map(|e| ("w:well".to_owned(), (*e).clone()))
                    .collect(),
            );
            let asked = Asked {
                entry: &dry,
                act: input.get("act").unwrap(),
                state: input.get("state").unwrap(),
                kinds: [&kinds, &kinds, &own],
                holder: None,
                hidden: &Hidden::new(),
                filling: None,
                raised: None,
            };
            assert_eq!(
                words(None, "not_enough", &short, &asked),
                "v1's water is 0; the act takes 1; next: draw, an act of w:well (find one)"
            );
        }
        // The world's own kinds not read: no claim that none does.
        let asked = Asked {
            kinds: [&kinds, &kinds, &none],
            ..asked
        };
        assert_eq!(
            words(None, "not_enough", &short, &asked),
            "v1's water is 0; the act takes 1; next: find another like v1 that has water left"
        );
        let full = p(
            r#"{"reason": "no_room", "detail": {"node": "v1", "field": "water", "room": 0, "amount": 1}}"#,
        );
        assert_eq!(
            say_with(&dry, &kinds, &input, &full),
            "v1's water has room for 0; the act puts in 1, and no act the world's kinds offer empties it; next: find another like v1 with room for water"
        );
        // An act that may refill it in a way not judged (a rain barrel's rate, on a thing it takes of any kind): no
        // claim that none does.
        let kinds = p(
            r#"{"t:rain": {"forms": {"fall": {"starts": "timer", "takes": {"under": {"type": "thing"}},
            "effects": [{"change": "set", "of": {"arg": "under"}, "field": "water", "rate": 1}]}}}}"#,
        );
        assert_eq!(
            say_with(&dry, &kinds, &input, &short),
            "v1's water is 0; the act takes 1; next: find another like v1 that has water left"
        );
    }

    /// #8188: R2's own verdict on real kinds, said as the agent reads it (`says` of each case, its `about` the rule).
    /// #9480: and each case whose words name a next step has it as a fact too (`step`), the same act the words name, or
    /// says why there is none (`no_step`).
    #[test]
    fn i8188_real_verdicts_in_words() {
        let p = |s: &str| replica::rules::json::parse(s).unwrap();
        let kinds = Value::Obj(
            [
                include_str!("../../../../content/kinds/field/angling_pool.json"),
                include_str!("../../../../content/kinds/field/creel.json"),
                include_str!("../../../../content/kinds/camp/camp_pillow.json"),
                include_str!("../../../../content/kinds/camp/pillow_repair_kit.json"),
                include_str!("../../../../content/kinds/food/marshmallow_fire.json"),
                include_str!("../../../../content/kinds/food/marshmallow_skewer.json"),
                include_str!("../../../../content/kinds/panel_drilling/camp_drill_press.json"),
                include_str!("../../../../content/kinds/panel_drilling/drilling_panel.json"),
                include_str!("../../../../content/kinds/food/tea_caddy.json"),
                include_str!("../../../../content/kinds/games/chess_table.json"),
                include_str!("../../../../content/kinds/games/card_table.json"),
                include_str!("../../../../content/kinds/play/petanque_piste.json"),
                include_str!("../../../../content/kinds/gathering/lecture.json"),
                include_str!("../../../../content/kinds/kitchen/bread_loaf.json"),
                include_str!("../../../../content/kinds/kitchen/pot.json"),
                include_str!("../../../../content/kinds/land/sand_garden.json"),
                include_str!("../../../../content/kinds/music/guitar.json"),
                include_str!("../../../../content/kinds/puzzles/abacus.json"),
                include_str!("../../../../content/kinds/rest/piano.json"),
                include_str!("../../../../content/kinds/containers/field_gate.json"),
                include_str!("../../../../content/kinds/seating/bench.json"),
                include_str!("../../../../content/kinds/seating/sofa.json"),
                include_str!("../../../../content/kinds/storage/provision_rack.json"),
                include_str!("../../../../content/kinds/body/humanoid.json"),
                include_str!("../../../../content/kinds/water/pitcher.json"),
                include_str!("../../../../content/kinds/water/rain_collector.json"),
            ]
            .iter()
            .map(|e| p(e))
            .map(|e| (e.get("kind").and_then(Value::str).unwrap().to_owned(), e))
            .collect(),
        );
        let doc = p(include_str!("../tests/fixtures/needs-refusals.json"));
        let mut wrong = Vec::new();
        for case in doc.get("cases").and_then(Value::arr).unwrap() {
            let (act, state) = (case.get("act").unwrap(), case.get("state").unwrap());
            let asker = p(r#"{"sees": "all"}"#);
            let verdict = decide_parts(Some(&kinds), Some(act), Some(state), Some(&asker));
            let kind = state
                .get("nodes")
                .and_then(|n| n.get(act.get("this")?.str()?)?.get("kind")?.str());
            let entry = kinds.get(kind.unwrap()).unwrap();
            let form = act.get("form").and_then(Value::str).unwrap();
            let needs = entry.get("forms").and_then(|f| f.get(form)?.get("needs"));
            let need = match verdict.get("need") {
                Some(Value::Int(i)) => needs
                    .and_then(Value::arr)
                    .and_then(|n| n.get(usize::try_from(*i).ok()?)),
                _ => None,
            };
            // #8761: a case's `hidden` lists the links the asker could not read by looking, as `[node, link]`.
            let hidden: Hidden = case
                .get("hidden")
                .and_then(Value::arr)
                .unwrap_or(&[])
                .iter()
                .filter_map(|l| {
                    let l = l.arr()?;
                    Some((l.first()?.str()?.to_owned(), l.get(1)?.str()?.to_owned()))
                })
                .collect();
            // The world always states the kind of the actor's body.
            let mut state = state.clone();
            let actor = state.get("actor").and_then(Value::str).unwrap().to_owned();
            if let Value::Obj(s) = &mut state
                && let Some((_, Value::Obj(nodes))) = s.iter_mut().find(|(k, _)| k == "nodes")
                && let Some((_, Value::Obj(me))) = nodes.iter_mut().find(|(k, _)| *k == actor)
                && !me.iter().any(|(k, _)| k == "kind")
            {
                me.push(("kind".into(), Value::s("eden:humanoid")));
            }
            let (parts, step) = super::words(
                need,
                verdict.get("reason").and_then(Value::str).unwrap_or(""),
                &verdict,
                &Asked {
                    entry,
                    act,
                    state: &state,
                    kinds: [&kinds, &kinds, &Value::Obj(Vec::new())],
                    holder: case.get("holder").map(said),
                    hidden: &hidden,
                    filling: None,
                    raised: None,
                },
            );
            let w = parts.words();
            let says = case.get("says").and_then(Value::str).unwrap();
            if w != says {
                let about = case.get("about").and_then(Value::str).unwrap();
                wrong.push(format!(
                    "{about}\n  want {says}\n  got  {w}\n  {}",
                    verdict.to_json()
                ));
            }
            let step = step.map(|s| {
                let mut args: Vec<_> = s.args.into_iter().map(|(k, v, _)| (k, v)).collect();
                args.sort_by(|a, b| a.0.cmp(&b.0));
                // What the words name last begins with the act the fact names.
                let named = w
                    .rsplit_once("; next: ")
                    .map(|(_, n)| n)
                    .unwrap_or_default();
                assert_eq!(named.split([' ', ',']).next(), Some(s.form.as_str()), "{w}");
                let step = Value::object([
                    ("act", Value::Str(s.form)),
                    ("this", s.this),
                    ("args", Value::Obj(args)),
                ]);
                step.to_json()
            });
            let want = case.get("step").map(Value::to_json);
            let listed = want.is_some() || case.get("no_step").is_some();
            if step != want || listed != w.contains("; next: ") {
                wrong.push(format!(
                    "{w}\n  step {step:?}, want {want:?} (or a `no_step` that says why, where the words name one)"
                ));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// Every entry this checkout ships, by its kind.
    fn shipped() -> Value {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
        let (mut dirs, mut all) = (vec![root], Vec::new());
        while let Some(dir) = dirs.pop() {
            for f in std::fs::read_dir(&dir).expect("the entries") {
                let path = f.unwrap().path();
                if path.is_dir() {
                    dirs.push(path);
                } else if path.extension().is_some_and(|x| x == "json") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    let e = replica::rules::json::parse(&text).expect("an entry");
                    if let Some(kind) = e.get("kind").and_then(Value::str) {
                        all.push((kind.to_owned(), e.clone()));
                    }
                }
            }
        }
        all.sort_by(|a, b| a.0.cmp(&b.0));
        Value::Obj(all)
    }

    /// A world of the thing `t1`, the body `b1` and what the thing's places hold, in which acts of the thing are asked
    /// and the steps their refusals name are followed.
    struct Stage<'a> {
        kinds: &'a Value,
        entry: &'a Value,
        kind: &'a str,
        fields: BTreeMap<String, Value>,
        links: BTreeMap<String, bool>,
        slots: BTreeMap<String, Vec<String>>,
        hands: [Option<String>; 2],
        /// The kind of each thing in a place or a hand.
        things: BTreeMap<String, String>,
    }

    impl Stage<'_> {
        fn form(&self, form: &str) -> &Value {
            self.entry.get("forms").unwrap().get(form).unwrap()
        }

        fn list(&self, form: &str, key: &str) -> &[Value] {
            self.form(form).get(key).and_then(Value::arr).unwrap_or(&[])
        }

        /// Sets the thing as the needs of `form` ask, its places aside.
        fn ready(&mut self, form: &str) {
            for n in self.list(form, "needs").to_vec() {
                let at = |k: &str| n.get(k).and_then(Value::str).map(str::to_owned);
                match (at("need").as_deref(), at("field"), at("link")) {
                    (Some("state"), Some(field), None) => {
                        let v = ["is", "at_least", "at_most"].iter().find_map(|k| n.get(k));
                        if let Some(v) = v.filter(|v| v.get("arg").is_none()) {
                            self.fields.insert(field, v.clone());
                        }
                    }
                    (Some("linked"), _, Some(link)) => {
                        self.links.insert(link, true);
                    }
                    _ => {}
                }
            }
        }

        /// The refusal of `form` with `args` now: its reason, its words and the step they name as a fact. None when it is
        /// taken.
        fn ask(&self, form: &str, args: &Value) -> Option<(String, String, Option<ActNow>)> {
            let (reason, words, step, _) = self.ask_all(form, args)?;
            Some((reason, words, step))
        }

        /// [`Self::ask`], and the kind it says to look for (#10067).
        fn ask_all(
            &self,
            form: &str,
            args: &Value,
        ) -> Option<(String, String, Option<ActNow>, Option<String>)> {
            let id = |s: &String| Value::Str(s.clone());
            let held = |h: &Option<String>| h.as_ref().map_or(Value::Null, id);
            let obj = |o: Vec<(String, Value)>| Value::Obj(o);
            let ends = |on: &bool| Value::Arr(if *on { vec![Value::s("b1")] } else { vec![] });
            let slots = (self.slots.iter())
                .map(|(k, v)| (k.clone(), Value::Arr(v.iter().map(id).collect())))
                .collect();
            let links = self.links.iter().map(|(k, v)| (k.clone(), ends(v)));
            let fields = self.fields.iter().map(|(k, v)| (k.clone(), v.clone()));
            let me = Value::object([
                ("kind", Value::s("eden:humanoid")),
                (
                    "hands",
                    Value::object([
                        ("left", held(&self.hands[0])),
                        ("right", held(&self.hands[1])),
                    ]),
                ),
            ]);
            let this = Value::object([
                ("kind", Value::s(self.kind)),
                ("fields", obj(fields.collect())),
                ("links", obj(links.collect())),
                ("slots", obj(slots)),
            ]);
            let mut nodes = vec![("b1".to_owned(), me), ("t1".to_owned(), this)];
            for (t, kind) in &self.things {
                nodes.push((t.clone(), Value::object([("kind", Value::s(kind))])));
            }
            let state = Value::object([
                ("actor", Value::s("b1")),
                ("nodes", obj(nodes)),
                ("now_us", Value::Int(0)),
            ]);
            let act = Value::object([
                ("this", Value::s("t1")),
                ("form", Value::s(form)),
                ("args", args.clone()),
            ]);
            // (the world walks the body into reach)
            let bound = decided_needs(self.entry, form).map_or(self.entry.clone(), |(e, _)| e);
            let mut kinds = self.kinds.obj().unwrap().to_vec();
            kinds.retain(|(k, _)| k != self.kind);
            kinds.push((self.kind.to_owned(), bound));
            let kinds = Value::Obj(kinds);
            let all = Value::object([("sees", Value::s("all"))]);
            let verdict = decide_parts(Some(&kinds), Some(&act), Some(&state), Some(&all));
            if verdict.get("verdict").and_then(Value::str) != Some("no") {
                return None;
            }
            let reason = verdict.get("reason").and_then(Value::str).unwrap();
            let needs = kinds.get(self.kind).unwrap().get("forms").unwrap();
            let needs = needs.get(form).unwrap().get("needs").and_then(Value::arr);
            let need = match verdict.get("need") {
                Some(Value::Int(i)) => {
                    needs.and_then(|n| usize::try_from(*i).ok().and_then(|i| n.get(i)))
                }
                _ => None,
            };
            let slot = verdict.get("detail").and_then(|d| d.get("slot"));
            let filling: Option<Vec<Value>> = slot
                .and_then(Value::str)
                .and_then(|s| self.slots.get(s))
                .map(|v| v.iter().map(id).collect());
            let (own, hidden) = (Value::Obj(Vec::new()), Hidden::new());
            let asked = Asked {
                entry: self.entry,
                act: &act,
                state: &state,
                kinds: [&kinds, self.kinds, &own],
                holder: None,
                hidden: &hidden,
                filling: filling.as_deref().map(|f| (f, f)),
                raised: None,
            };
            let (parts, step) = super::words(need, reason, &verdict, &asked);
            let words = parts.words();
            let find = asked.to_find(reason, &verdict).map(str::to_owned);
            Some((reason.to_owned(), words, step, find))
        }

        /// Does `form` of the thing, as far as its own fields and the body's links go.
        fn does(&mut self, form: &str) {
            for e in self.list(form, "effects").to_vec() {
                let at = |k: &str| e.get(k).and_then(Value::str).map(str::to_owned);
                match (at("change").as_deref(), at("link"), at("field")) {
                    (Some("link"), Some(l), _) if at("from").as_deref() == Some("actor") => {
                        self.links.insert(l, true);
                    }
                    (Some("unlink"), Some(l), _) => {
                        self.links.insert(l, false);
                    }
                    (Some("set"), _, Some(f)) => match (e.get("to"), e.get("by")) {
                        (Some(v), _) if v.get("arg").is_none() => {
                            self.fields.insert(f, v.clone());
                        }
                        (_, Some(Value::Int(by))) => {
                            if let Some(Value::Int(n)) = self.fields.get_mut(&f) {
                                *n += by;
                            }
                        }
                        _ => {}
                    },
                    _ => {}
                }
            }
        }
    }

    /// The stage of `kind`, its fields as they are at first and nobody and nothing at it.
    fn stage<'a>(kinds: &'a Value, kind: &'a str) -> Stage<'a> {
        let entry = kinds.get(kind).unwrap();
        let of = |key: &str| entry.get(key).and_then(Value::obj).unwrap_or(&[]);
        let first = |(k, d): &(String, Value)| Some((k.clone(), d.get("default")?.clone()));
        Stage {
            kinds,
            entry,
            kind,
            fields: of("state").iter().filter_map(first).collect(),
            links: of("links")
                .iter()
                .map(|(k, _)| (k.clone(), false))
                .collect(),
            slots: BTreeMap::new(),
            hands: [None, None],
            things: BTreeMap::new(),
        }
    }

    /// #10067: over every act content ships that needs a thing of a kind in its asker's hand: with none held, the kind to
    /// look for is told as a fact exactly where the words say to pick one up, and never beside an act: with both hands
    /// full they are emptied first, and a player with no cards draws them from the pack, as the table's own words say.
    #[test]
    fn i10067_a_kind_to_hold_is_told_where_the_words_say_to_pick_one_up() {
        let kinds = shipped();
        let none = Value::Obj(Vec::new());
        let mut told = Vec::new();
        for (kind, entry) in kinds.obj().unwrap() {
            for (form, f) in entry.get("forms").and_then(Value::obj).unwrap_or(&[]) {
                let needs = f.get("needs").and_then(Value::arr).unwrap_or(&[]);
                let Some(holds) = needs
                    .iter()
                    .find_map(|n| n.get("holds").and_then(Value::str))
                else {
                    continue;
                };
                let mut w = stage(&kinds, kind);
                w.ready(form);
                // (one who plays at the table: it alone draws from the pack)
                if let Some(player) = w.links.get_mut("player") {
                    *player = true;
                }
                let Some((reason, words, step, find)) = w.ask_all(form, &none) else {
                    continue;
                };
                if reason != "not_holding_kind" {
                    continue;
                }
                let picks = words.ends_with(&format!("; next: pick_up {holds}"));
                assert_eq!(
                    find.is_some(),
                    picks && step.is_none(),
                    "{kind} {form}: {words}"
                );
                if let Some(k) = find {
                    assert_eq!(k, holds, "{kind} {form}");
                    told.push(format!("{kind} {form}: {words}"));
                }
                w.hands = [Some("x1".to_owned()), Some("x2".to_owned())];
                w.things.insert("x1".to_owned(), "eden:book".to_owned());
                w.things.insert("x2".to_owned(), "eden:book".to_owned());
                if holds != "eden:book" {
                    let (_, words, _, find) = w.ask_all(form, &none).expect("refused");
                    assert_eq!(find, None, "{kind} {form}, both hands full: {words}");
                }
            }
        }
        told.iter().for_each(|l| println!("#10067 {l}"));
        let can =
            "eden:planter water: you hold no eden:watering_can; next: pick_up eden:watering_can";
        assert!(told.iter().any(|l| l == can), "{told:#?}");
        let mut w = stage(&kinds, "eden:card_table");
        w.ready("play_card");
        w.fields.insert("cards".to_owned(), Value::Int(52));
        w.links.insert("player".to_owned(), true);
        let (reason, words, step, find) = w.ask_all("play_card", &none).expect("refused");
        println!("#10067 {words}");
        assert_eq!(reason, "not_holding_kind", "{words}");
        assert!(words.ends_with("; next: draw_a_hand"), "{words}");
        assert_eq!(step.map(|s| s.form).as_deref(), Some("draw_a_hand"));
        assert_eq!(find, None, "asked of the table, not looked for");
    }

    /// #9480: over every act content ships that needs a place for a thing free: with the place full, the words never say
    /// to wait, for what is there stays; the act they name takes it out, and the first act is then no more refused for
    /// that place.
    #[test]
    fn i9480_a_place_full_of_things_is_emptied_not_waited_for() {
        let kinds = shipped();
        let (mut out, mut hands, mut none, mut other) = (vec![], vec![], vec![], vec![]);
        let mut bad: Vec<String> = Vec::new();
        for (kind, entry) in kinds.obj().unwrap() {
            let slots = entry.get("slots").and_then(Value::obj).unwrap_or(&[]);
            for (form, f) in entry.get("forms").and_then(Value::obj).unwrap_or(&[]) {
                let needs = f.get("needs").and_then(Value::arr).unwrap_or(&[]);
                let need = |n: &&Value| n.get("need").and_then(Value::str) == Some("slot_free");
                let Some(slot) = needs.iter().find(need).and_then(|n| n.get("slot")) else {
                    continue;
                };
                let for_things =
                    |s: &&(String, Value)| s.1.get("admits").and_then(Value::str) == Some("thing");
                let named = |s: &&(String, Value)| slot.str().is_none_or(|n| n == s.0);
                let places: Vec<_> = slots.iter().filter(for_things).filter(named).collect();
                if places.is_empty() {
                    continue;
                }
                let mut w = stage(&kinds, kind);
                w.ready(form);
                // What the act makes there, else what the place says it takes, else a thing a hand takes up.
                let made = f.get("effects").and_then(Value::arr).unwrap_or(&[]).iter();
                let made = made.filter(|e| e.get("change").and_then(Value::str) == Some("create"));
                let made = made
                    .filter_map(|e| e.get("kind").and_then(Value::str))
                    .next();
                for (name, s) in &places {
                    let takes = s.get("kinds").and_then(Value::arr).unwrap_or(&[]);
                    let takes = takes.iter().filter_map(Value::str).next();
                    let is = made.or(takes).filter(|k| kinds.get(k).is_some());
                    let most = match s.get("most") {
                        Some(Value::Int(n)) => *n,
                        _ => 1,
                    };
                    for i in 0..most {
                        let thing = format!("{name}_{i}");
                        w.things
                            .insert(thing.clone(), is.unwrap_or("eden:bread_roll").to_owned());
                        w.slots.entry(name.clone()).or_default().push(thing);
                    }
                }
                // One thing in a hand for each the act is given, and the first place where it is given one.
                let mut args = Vec::new();
                for (arg, t) in f.get("takes").and_then(Value::obj).unwrap_or(&[]) {
                    match t.get("type").and_then(Value::str) {
                        Some("thing") => {
                            let first = w.things.values().next().unwrap().clone();
                            w.things.insert("held".to_owned(), first);
                            w.hands[0] = Some("held".to_owned());
                            args.push((arg.clone(), Value::s("held")));
                        }
                        Some("slot") => args.push((arg.clone(), Value::s(&places[0].0))),
                        _ => {}
                    }
                }
                let (args, act) = (Value::Obj(args), format!("{kind} {form}"));
                let Some((reason, words, step)) = w.ask(form, &args) else {
                    other.push(format!("{act}: taken"));
                    continue;
                };
                if reason != "slot_taken" {
                    other.push(format!("{act}: {words}"));
                    continue;
                }
                let Some(step) = step else {
                    let list = if words.contains("; next: put down what you hold, then ") {
                        &mut hands
                    } else if words.ends_with("; next: find another like it") {
                        &mut none
                    } else {
                        &mut bad
                    };
                    list.push(format!("{act}: {words}"));
                    continue;
                };
                let is_one = |t: &String| w.things.contains_key(t);
                let named = |v: &Value| v.str().map(str::to_owned).filter(is_one);
                let thing =
                    named(&step.this).or_else(|| step.args.iter().find_map(|a| named(&a.1)));
                let Some(thing) = thing.filter(|t| words.contains(t)) else {
                    bad.push(format!("{act}: {words}: {step:?}"));
                    continue;
                };
                for held in w.slots.values_mut() {
                    held.retain(|t| *t != thing);
                }
                *w.hands.iter_mut().find(|h| h.is_none()).expect("a hand") = Some(thing);
                match w.ask(form, &args) {
                    Some((again, then, _)) if again == "slot_taken" => {
                        bad.push(format!("{act}: {words}, then {then}"));
                    }
                    _ => out.push(format!("{act}: {words}")),
                }
            }
        }
        for (what, list) in [
            ("taken out", &out),
            ("hands first", &hands),
            ("no act takes it out", &none),
            ("not refused for the place", &other),
            ("wrong", &bad),
        ] {
            println!("#9480 {what}, {}:", list.len());
            list.iter().for_each(|l| println!("#9480   {l}"));
        }
        assert!(bad.is_empty(), "{bad:#?}");
        let has = |list: &[String], act: &str| list.iter().any(|l| l.starts_with(act));
        assert!(has(
            &out,
            "eden:bread_board prepare: its out is taken by out_0; next: take on out_0"
        ));
        assert!(
            out.len() + hands.len() + none.len() >= 20,
            "most of them are asked about"
        );
        // Both hands held: they are emptied first, and nothing is a step to send before they are.
        let mut w = stage(&kinds, "eden:bread_board");
        w.ready("prepare");
        w.slots.insert("out".to_owned(), vec!["out_0".to_owned()]);
        w.things
            .insert("out_0".to_owned(), "eden:bread_roll".to_owned());
        for (hand, held) in ["held_0", "held_1"].into_iter().enumerate() {
            w.things
                .insert(held.to_owned(), "eden:bread_roll".to_owned());
            w.hands[hand] = Some(held.to_owned());
        }
        let full = w.ask("prepare", &Value::Obj(Vec::new())).expect("refused");
        println!("#9480 both hands full: {}", full.1);
        let words = "its out is taken by out_0; next: put down what you hold, then take on out_0, then ask again";
        assert_eq!((full.0.as_str(), full.1.as_str()), ("slot_taken", words));
        assert_eq!(full.2, None);
    }

    /// #9480: over every act content ships that one who has a link already is refused: the step the words name, followed
    /// as often as each answer says, never comes back to the same refusal, nor to the thing just as it was. A kind that
    /// says that step in its own words means it (a table's "to start afresh, leave, then sit in").
    #[test]
    fn i9480_no_step_undoes_what_the_asker_has_and_leads_back() {
        let kinds = shipped();
        let (mut asked, mut steps, mut bad) = (0, Vec::new(), Vec::new());
        for (kind, entry) in kinds.obj().unwrap() {
            for (form, f) in entry.get("forms").and_then(Value::obj).unwrap_or(&[]) {
                let needs = f.get("needs").and_then(Value::arr).unwrap_or(&[]);
                // An act that writes what the asker brings leaves the thing with new words.
                let effects = f.get("effects").and_then(Value::arr).unwrap_or(&[]);
                let brings = |e: &Value| e.get("to").and_then(|t| t.get("arg")).is_some();
                let writes = effects.iter().any(brings);
                for n in needs {
                    let at = |k: &str| n.get(k).and_then(Value::str);
                    let (Some("unlinked"), Some(link)) = (at("need"), at("link")) else {
                        continue;
                    };
                    let mut w = stage(&kinds, kind);
                    w.ready(form);
                    w.links.insert(link.to_owned(), true);
                    let start = (w.fields.clone(), w.links.clone());
                    let none = Value::Obj(Vec::new());
                    let Some((reason, first, _)) = w.ask(form, &none) else {
                        continue;
                    };
                    if reason != "already_linked" {
                        continue;
                    }
                    asked += 1;
                    let mut words = first.clone();
                    for _ in 0..6 {
                        let next = words.rsplit_once("; next: ").map(|(_, n)| n.to_owned());
                        let next = next.unwrap_or_default();
                        let name = next.split([' ', ',']).next().unwrap_or_default();
                        if entry.get("forms").and_then(|f| f.get(name)).is_none() {
                            break;
                        }
                        let says = at("says").and_then(|k| entry.get("text")?.get(k)?.str());
                        if says.is_some_and(|s| s.contains(name)) {
                            steps.push(format!("{kind} {form}: {first} (its own words)"));
                            break;
                        }
                        w.does(name);
                        match w.ask(form, &none) {
                            Some((_, again, _)) if again == first => {
                                bad.push(format!("{kind} {form}: {first}: again after {name}"));
                                break;
                            }
                            Some((_, again, _)) => words = again,
                            None => {
                                w.does(form);
                                let same = (w.fields.clone(), w.links.clone()) == start && !writes;
                                let list = if same { &mut bad } else { &mut steps };
                                list.push(format!("{kind} {form}: {first}"));
                                break;
                            }
                        }
                    }
                }
            }
        }
        println!("#9480 {asked} acts refused to one who has the link; those with a step:");
        steps.iter().for_each(|l| println!("#9480   {l}"));
        assert!(bad.is_empty(), "{bad:#?}");
        assert!(asked >= 10, "{asked}");
        let mut w = stage(&kinds, "eden:chest");
        w.ready("look_in");
        w.links.insert("looker".to_owned(), true);
        let (_, words, step) = w.ask("look_in", &Value::Obj(Vec::new())).expect("refused");
        assert!(words.ends_with("; next: choose another act"), "{words}");
        assert_eq!(step, None);
    }

    /// #9454: a listed place, of a `part` or a `slot`, is asked about in a form that needs nothing; and where the entry
    /// has no list to say, none is said.
    #[test]
    fn i9454_a_listed_place_is_asked_about_without_needs_and_an_empty_list_is_not_said() {
        let p = |s: &str| replica::rules::json::parse(s).unwrap();
        for (take, asks) in [
            (r#"{"type": "part", "of": ["latch"]}"#, true),
            (r#"{"type": "slot", "of": ["left"]}"#, true),
            (r#"{"type": "part"}"#, false),
            (r#"{"type": "slot"}"#, false),
            (r#"{"type": "value", "of": ["a"]}"#, false),
        ] {
            let form = p(&format!(r#"{{"takes": {{"side": {take}}}}}"#));
            assert_eq!(lists_places(&form), asks, "{take}");
        }
        let verdict = p(
            r#"{"reason": "bad_input", "detail": {"what": "not_a_choice", "arg": "side"}, "fix": null}"#,
        );
        let none = p("{}");
        let (act, state) = (p(r#"{"this": "g1", "form": "open"}"#), p("{}"));
        let said = |of: &str| {
            let entry = p(&format!(
                r#"{{"forms": {{"open": {{"takes": {{"side": {{"type": "part"{of}}}}}}}}}}}"#
            ));
            let asked = Asked {
                entry: &entry,
                act: &act,
                state: &state,
                kinds: [&none, &none, &none],
                holder: None,
                hidden: &Hidden::new(),
                filling: None,
                raised: None,
            };
            words(None, "bad_input", &verdict, &asked)
        };
        assert_eq!(
            said(r#", "of": ["latch", "hinge"]"#),
            "its side is one of latch, hinge; next: ask again with one of these"
        );
        for of in ["", r#", "of": []"#] {
            assert_eq!(
                said(of),
                "the form's need cannot be decided here: not a choice"
            );
        }
    }

    /// #8122: the times a fix's act takes are said where the entry's step and the count as it stands give them, and
    /// nowhere else. A made-up thing that is no pack of food: a wall of 6 courses, laid one at a time.
    #[test]
    fn i8122_the_times_a_step_takes_are_read_from_the_entry() {
        let p = |s: &str| replica::rules::json::parse(s).unwrap();
        let entry = |effect: &str, ty: &str| {
            p(&format!(
                r#"{{"state": {{"courses": {{"type": "{ty}"}}}}, "forms": {{"lay": {{"who": "anyone",
                "starts": "act", "effects": [{effect}]}}}}}}"#
            ))
        };
        let verdict = |found: i32, wanted: &str, fix: &str| {
            p(&format!(
                r#"{{"reason": "field_differs", "detail": {{"field": "courses", "found": {found}, "wanted": {wanted}}}, "fix": {fix}}}"#
            ))
        };
        let step = |by: i32| format!(r#"{{"change": "set", "field": "courses", "by": {by}}}"#);
        let lay = r#"{"form": "lay"}"#;
        let of = |e: &Value, v: &Value| times(e, None, "field_differs", v);
        let up = verdict(2, r#"{"at_least": 6}"#, lay);
        assert_eq!(of(&entry(&step(1), "int"), &up), Some(4));
        assert_eq!(of(&entry(&step(3), "int"), &up), Some(2), "rounded up");
        assert_eq!(of(&entry(&step(4), "int"), &up), None, "once is not said");
        assert_eq!(of(&entry(&step(-1), "int"), &up), None, "the other way");
        let down = verdict(5, r#"{"at_most": 1}"#, lay);
        assert_eq!(of(&entry(&step(-1), "int"), &down), Some(4));
        // Not a fact of the entry: a value set outright, a field an argument names, a second effect on it, a rate, a
        // fix that needs more than the act (an argument, another thing, another's act), a field that is no count.
        let outright = r#"{"change": "set", "field": "courses", "to": 6}"#;
        assert_eq!(of(&entry(outright, "int"), &up), None);
        let named = r#"{"change": "set", "field": {"arg": "which"}, "by": 1}"#;
        assert_eq!(of(&entry(named, "int"), &up), None);
        let twice = format!("{}, {}", step(1), step(1));
        assert_eq!(of(&entry(&twice, "int"), &up), None);
        let rate = r#"{"change": "set", "field": "courses", "by": 1, "rate": 2}"#;
        assert_eq!(of(&entry(rate, "int"), &up), None);
        for fix in [
            r#"{"form": "lay", "args": {"n": 1}}"#,
            r#"{"form": "lay", "this": "v2"}"#,
            r#"{"form": "lay", "by": "mason"}"#,
            r#"{"step": "put"}"#,
            "null",
        ] {
            let v = verdict(2, r#"{"at_least": 6}"#, fix);
            assert_eq!(of(&entry(&step(1), "int"), &v), None, "{fix}");
        }
        assert_eq!(of(&entry(&step(1), "timed"), &up), None);
        let hatched = p(
            r#"{"state": {"courses": {"type": "int"}}, "forms": {"lay": {"who": "anyone", "starts": "act",
            "hatch": "mason", "effects": [{"change": "set", "field": "courses", "by": 1}]}}}"#,
        );
        assert_eq!(of(&hatched, &up), None, "code answers it");
        // #9480: an act that by its own effect ends what it needs is not done twice in a row (each laid course hands
        // the trowel on); one that sets another field, or this one as it needs it, still is.
        let passes = |need: &str, to: &str| {
            p(&format!(
                r#"{{"state": {{"courses": {{"type": "int"}}, "trowel": {{"type": "enum"}}}}, "forms": {{"lay": {{
                "who": "anyone", "starts": "act", "needs": [{{"need": "state", "field": "trowel", {need}}}],
                "effects": [{}, {{"change": "set", "field": "trowel", "to": "{to}"}}]}}}}}}"#,
                step(1)
            ))
        };
        assert_eq!(of(&passes(r#""is": "mine""#, "theirs"), &up), None);
        assert_eq!(of(&passes(r#""not": "theirs""#, "theirs"), &up), None);
        assert_eq!(of(&passes(r#""is": "mine""#, "mine"), &up), Some(4));
        assert_eq!(of(&passes(r#""not": "theirs""#, "mine"), &up), Some(4));
        // On a need read through a link the count is another thing's: not said.
        let through = p(r#"{"need": "state", "link": "site", "field": "courses"}"#);
        let e = entry(&step(1), "int");
        assert_eq!(times(&e, Some(&through), "field_differs", &up), None);
    }

    /// #8721: the acts that alone move a count are named when the entry says so and all are for one link, never on less.
    #[test]
    fn i8721_the_sole_mover_is_read_from_the_entry() {
        let p = |s: &str| replica::rules::json::parse(s).unwrap();
        let verdict = p(
            r#"{"reason": "field_differs", "detail": {"field": "n", "found": 1, "wanted": {"at_least": 3}}, "fix": null}"#,
        );
        let of = |ty: &str, effect: &str, more: &str| {
            let entry = p(&format!(
                r#"{{"state": {{"n": {{"type": "{ty}"}}}}, "forms": {{"add": {{"who": {{"link": "turn"}},
                "starts": "act", "effects": [{effect}]}}{more}}}}}"#
            ));
            sole_movers(&entry, None, "field_differs", &verdict)
                .map(|m| format!("{} {} {} {}", m.forms.join("+"), m.link, m.field, m.up))
        };
        let step = r#"{"change": "set", "field": "n", "by": 1}"#;
        let one = Some("add turn n true".to_owned());
        assert_eq!(of("int", step, ""), one);
        let other = |e: &str| format!(r#", "other": {{"starts": "act", "effects": [{e}]}}"#);
        let falls = other(r#"{"change": "set", "field": "n", "to": 0}"#);
        assert_eq!(of("int", step, &falls), one, "a reset to 0 raises nothing");
        let named = other(r#"{"change": "set", "field": {"arg": "cell"}, "to": {"arg": "v"}}"#);
        assert_eq!(of("int", step, &named), None, "a field an argument names");
        assert_eq!(of("int", step, &other(step)), None, "a second mover");
        // #9298: a second for the same link's holders is named beside the first; for another link's it is not the only one.
        let of_link = |link: &str| {
            format!(
                r#", "other": {{"who": {{"link": "{link}"}}, "starts": "act", "effects": [{step}]}}"#
            )
        };
        let two = Some("add+other turn n true".to_owned());
        assert_eq!(of("int", step, &of_link("turn")), two);
        assert_eq!(of("int", step, &of_link("top")), None, "another's act");
        assert_eq!(
            of("timed", step, ""),
            None,
            "a field that changes by itself"
        );
        let out = r#"{"change": "transfer", "field": "n", "from": "this", "into": {"arg": "to"}}"#;
        assert_eq!(of("int", out, ""), None, "an amount that leaves it");
        // #8854: between two fields of this thing, the one it lands in rises and the one it comes out of does not.
        let lands = r#"{"change": "transfer", "field": "m", "from": "this", "into": "this", "into_field": "n"}"#;
        assert_eq!(of("int", lands, ""), one, "an amount that lands in it");
        let leaves = r#"{"change": "transfer", "field": "n", "from": "this", "into": "this", "into_field": "m"}"#;
        assert_eq!(
            of("int", lands, &other(leaves)),
            one,
            "one that comes out of it raises nothing"
        );
        assert_eq!(of("int", step, &other(lands)), None, "a second mover");
        let theirs = r#"{"change": "set", "of": {"arg": "to"}, "field": "n", "by": 1}"#;
        assert_eq!(of("int", theirs, ""), None, "another thing's");
    }

    /// #8184: a change the world makes in time reads as what the field becomes, when and by what, and the wait as the
    /// next step only when waiting brings what the need asks.
    #[test]
    fn a_change_in_time_is_said_with_the_wait_when_it_meets_the_need() {
        let both = |c: &str| changes_said("under_way", &replica::rules::json::parse(c).unwrap());
        // #9480: the wait is the step's, never among the words before it.
        let said = |c: &str| {
            let (then, wait) = both(c)?;
            assert!(!then.contains("next:"), "{then}");
            Some(with_wait(Said::default(), &then, wait).words())
        };
        assert_eq!(
            said(r#"{"trip_end":true,"to":false,"in_s":5,"met_in_s":5}"#).unwrap(),
            "; its under way becomes false in 5 s, when its trip ends; next: wait 5 s, then ask again"
        );
        assert_eq!(
            said(r#"{"form":"leaf","to":"leafy","in_s":3600,"met_in_s":176400}"#).unwrap(),
            "; its under way becomes leafy in 3600 s, by the world's leaf, and as needed in 176400 s; next: wait 176400 s, then ask again"
        );
        assert_eq!(
            said(r#"{"form":"sprout","to":"sprout","in_s":60}"#).unwrap(),
            "; its under way becomes sprout in 60 s, by the world's sprout, which is not as needed"
        );
        assert_eq!(
            said(r#"{"stops":{"form":"sprout","in_s":86400,"field":"water","found":0,"wanted":{"at_least":1360000}}}"#).unwrap(),
            "; the world's sprout in 86400 s will be refused: its water will be 0 then, and must be at least 1360000"
        );
        let both = said(
            r#"{"form":"sprout","to":"sprout","in_s":60,"stops":{"form":"leaf","in_s":90,"field":"lid_up","found":false,"wanted":{"is":true}}}"#,
        )
        .unwrap();
        assert!(!both.contains("next:"), "no wait that never helps: {both}");
        assert!(
            both.ends_with("its lid up will be false then, and must be true"),
            "{both}"
        );
        assert_eq!(said(r#"{"form":"sprout","to":"sprout"}"#), None);
    }

    /// #8188 with #8184: the fix's step and the world's wait are one `next:`.
    #[test]
    fn i8188_the_fix_and_the_wait_are_one_next_step() {
        let when = "; its ringing becomes false in 2 s, by the world's fade";
        let hush = |step: Option<&str>| Said {
            what: "it is ringing; it must not be".into(),
            step: step.map(str::to_owned),
            ..Said::default()
        };
        assert_eq!(
            with_wait(hush(Some("hush")), when, Some(2)).words(),
            "it is ringing; it must not be; its ringing becomes false in 2 s, by the world's fade; next: hush, or wait 2 s, then ask again"
        );
        assert_eq!(
            with_wait(hush(None), when, Some(2)).words(),
            format!("it is ringing; it must not be{when}; next: wait 2 s, then ask again")
        );
        let stops = "; the world's echo in 3 s will be refused: its ringing will be false then, and must be true";
        assert_eq!(
            with_wait(hush(Some("hush")), stops, None).words(),
            format!("it is ringing; it must not be{stops}; next: hush")
        );
    }

    /// #8761: a refusal names who is at a link only where the asker could read that link by looking. A made-up kind
    /// whose `player` is held by another Soul: through a link everyone sees, the outsider is told who holds it;
    /// through one shown to an audience the outsider is not in, only that the place is taken. The verdict is the same.
    #[test]
    fn i8761_a_private_links_holder_is_not_named() {
        let kinds = replica::world_model::parse_kinds(&format!(
            "{}\n{{1: \"test:stand\", 2: \"thing\"}}",
            replica::world_model::FIXTURE_KINDS
        ))
        .expect("the kinds");
        let entry = replica::rules::json::parse(
            r#"{"kind": "test:stand",
                "links": {"player": {"n": 1, "from": "soul", "most": 1, "audience": {"rule": "everyone"}}},
                "forms": {"join": {"who": "anyone", "starts": "act",
                    "needs": [{"need": "unlinked", "link": "player"}], "steps": []}}}"#,
        )
        .expect("the entry");
        let entries = Value::object([("test:stand", entry.clone())]);
        let closed = Closed::of(entries.obj().unwrap_or(&[]));
        let read = Entries::of(&entries, &closed);
        let said = |audience: &str| {
            let world = format!(
                r#"{{1: [100, 101], 2: {{9: [100]}}, 3: [
                    {{1: 1, 2: "souls:place"}},
                    {{1: 2, 2: "test:stand", 3: 1}},
                    {{1: 3, 2: "souls:body", 3: 1}},
                    {{1: 4, 2: "souls:body", 3: 1}}
                ], 4: [
                    {{1: 5, 2: "souls:body-of", 3: [3, 100], 4: 0, 5: "everyone"}},
                    {{1: 6, 2: "souls:body-of", 3: [4, 101], 4: 0, 5: "everyone"}},
                    {{1: 7, 2: "test:player", 3: [100, 2], 4: 1, 5: {audience}}}
                ]}}"#
            );
            let draft = replica::world_model::parse_world(&kinds, &world).expect("the world");
            let (tree, _) = Tree::load(&draft).expect("loads");
            let id = |n| Id::new(replica::ids::FIXTURE_SCOPE_A, n).unwrap();
            let r = check(
                &tree,
                None,
                read,
                &[],
                id(4),
                id(2),
                &entry,
                "join",
                &Args::new(),
                0,
            )
            .expect_err("the place is taken");
            let r = r.refusal;
            println!("#8761 link shown to {audience}: {}: {}", r.name, r.detail);
            assert_eq!(r.name, "already_linked");
            r.detail
        };
        let holder = replica::world_model::show(
            Id::new(replica::world_model::FIXTURE_SCOPE_SOULS, 100).unwrap(),
        );
        let open = said("\"everyone\"");
        assert!(
            open.contains("its player place is taken by") && open.contains(&holder),
            "a link everyone sees names its holder: {open}"
        );
        let private = said("9");
        assert!(
            private.contains("its player place is taken") && !private.contains(&holder),
            "a link the asker cannot read names the role alone: {private}"
        );
    }

    /// #8761, the same tick: one act's entry links a Soul as `player` and is not in the tree yet; another act, landing
    /// in that tick, is refused by it. The link keeps the audience its entry gives it: one the asker is not in names
    /// the role alone, one everyone sees names the holder.
    #[test]
    fn i8761_a_private_link_written_this_tick_is_not_named() {
        use replica::effects::{Actor, Body, Cause, Change, ChangeRec, Envelope, Rest};
        let kinds = replica::world_model::parse_kinds(&format!(
            "{}\n{{1: \"test:stand\", 2: \"thing\"}}",
            replica::world_model::FIXTURE_KINDS
        ))
        .expect("the kinds");
        let entry = replica::rules::json::parse(
            r#"{"kind": "test:stand",
                "links": {"player": {"n": 1, "from": "soul", "most": 1, "audience": {"rule": "everyone"}}},
                "forms": {"join": {"who": "anyone", "starts": "act",
                    "needs": [{"need": "unlinked", "link": "player"}], "steps": []}}}"#,
        )
        .expect("the entry");
        let entries = Value::object([("test:stand", entry.clone())]);
        let closed = Closed::of(entries.obj().unwrap_or(&[]));
        let read = Entries::of(&entries, &closed);
        let world = r#"{1: [100, 101], 2: {9: [100]}, 3: [
                {1: 1, 2: "souls:place"},
                {1: 2, 2: "test:stand", 3: 1},
                {1: 3, 2: "souls:body", 3: 1},
                {1: 4, 2: "souls:body", 3: 1}
            ], 4: [
                {1: 5, 2: "souls:body-of", 3: [3, 100], 4: 0, 5: "everyone"},
                {1: 6, 2: "souls:body-of", 3: [4, 101], 4: 0, 5: "everyone"}
            ]}"#;
        let draft = replica::world_model::parse_world(&kinds, world).expect("the world");
        let (tree, _) = Tree::load(&draft).expect("loads");
        let id = |n| Id::new(replica::ids::FIXTURE_SCOPE_A, n).unwrap();
        let soul = Id::new(replica::world_model::FIXTURE_SCOPE_SOULS, 100).unwrap();
        let ty = replica::audience::link_type("test:stand", "player");
        let said = |audience: Audience| {
            let written = Effect {
                envelope: Envelope {
                    sequence: tree.next(),
                    at: 0,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience,
                    node: id(2),
                },
                body: Body::Changes(vec![ChangeRec {
                    change: Change::Link {
                        link: id(7),
                        ty: replica::encode::Name::new(&ty).expect("a name"),
                        ends: [soul, id(2)],
                        owner: replica::world_model::End::Second,
                        audience,
                    },
                    rest: Rest::new(),
                }]),
                events: None,
                rest: Rest::new(),
            };
            let args = Args::new();
            let r = landing(
                (&tree, None, read, &[written], Some(&BTreeMap::new())),
                id(4),
                id(2),
                (&entry, "join", &args),
                0,
            )
            .expect_err("the place was taken in this tick")
            .refusal;
            println!(
                "#8761 link written this tick for {audience:?}: {}: {}",
                r.name, r.detail
            );
            assert_eq!(r.name, "already_linked");
            r.detail
        };
        let holder = replica::world_model::show(soul);
        let open = said(Audience::Everyone);
        assert!(
            open.contains("its player place is taken by") && open.contains(&holder),
            "a link everyone sees, written this tick, names its holder: {open}"
        );
        let private = said(Audience::Of(id(9)));
        assert!(
            private.contains("its player place is taken") && !private.contains(&holder),
            "a link the asker cannot read, written this tick, names the role alone: {private}"
        );
    }

    /// Where a thing of [`gate_and_bell`]'s world is: on the floor, in the box, or in the box's one place.
    const FLOOR: &str = "3: 1";
    const IN_THE_BOX: &str = "3: 5";
    const IN_ITS_PLACE: &str = "3: 5, 4: 1";

    /// Node `n` of that world: 2 the gate, 3 the body of the Soul that owns the box, 4 another's, 5 the box, 6 the bell.
    fn of_the_gate(n: u64) -> Id {
        Id::new(replica::ids::FIXTURE_SCOPE_A, n).unwrap()
    }

    /// #9211: a world of made-up kinds, as a creator's own are, with its entries: a gate that may follow one bell and asks
    /// for the bell's level, the bell at `level`, and a box whose inside only its owner sees, with one place. The bell and
    /// the owner's body are where `bell` and `body` say; the gate follows the bell when `tied`.
    fn gate_and_bell(level: u32, bell: &str, body: &str, tied: bool) -> (Tree, Value) {
        let kinds = replica::world_model::parse_kinds(&format!(
            "{}\n{{1: \"test:gate\", 2: \"thing\"}}\n{{1: \"test:bell\", 2: \"thing\"}}\n\
             {{1: \"test:box\", 2: \"thing\", 6: {{1: [\"thing\", \"souls:body\"]}}, 11: [\"thing\"]}}",
            replica::world_model::FIXTURE_KINDS
        ))
        .expect("the kinds");
        let entries = replica::rules::json::parse(
            r#"{
              "test:gate": {"kind": "test:gate",
                "links": {"follows": {"n": 1, "from": "thing", "most": 1, "audience": {"rule": "everyone"}}},
                "forms": {
                  "pass": {"who": "anyone", "starts": "act", "steps": [],
                    "needs": [{"need": "state", "link": "follows", "field": "level", "at_least": 101}]},
                  "tick": {"who": "world", "starts": "timer", "steps": [],
                    "needs": [{"need": "state", "link": "follows", "field": "level", "at_least": 101}]}}},
              "test:bell": {"kind": "test:bell",
                "state": {"level": {"n": 28, "type": "int", "default": 0, "audience": {"rule": "everyone"}}}},
              "test:box": {"kind": "test:box",
                "closed": {"audience": {"rule": "owner"}, "fields": []},
                "slots": {"shelf": {"admits": ["thing", "souls:body"], "most": 1}},
                "forms": {"fill": {"who": "anyone", "starts": "act", "steps": [],
                    "needs": [{"need": "slot_free", "slot": "shelf"}]}}}}"#,
        )
        .expect("the entries");
        let tie = match tied {
            true => r#", {1: 13, 2: "test:follows", 3: [6, 2], 4: 1, 5: "everyone"}"#,
            false => "",
        };
        let world = format!(
            r#"{{1: [100, 101], 2: {{}}, 3: [
                {{1: 1, 2: "souls:place"}},
                {{1: 2, 2: "test:gate", 3: 1}},
                {{1: 3, 2: "souls:body", {body}}},
                {{1: 4, 2: "souls:body", 3: 1}},
                {{1: 5, 2: "test:box", 3: 1}},
                {{1: 6, 2: "test:bell", {bell}, 6: {{28: {level}}}}}
            ], 4: [
                {{1: 10, 2: "souls:body-of", 3: [3, 100], 4: 0, 5: "everyone"}},
                {{1: 11, 2: "souls:body-of", 3: [4, 101], 4: 0, 5: "everyone"}},
                {{1: 12, 2: "souls:owns", 3: [100, 5], 4: 1, 5: "everyone"}}{tie}
            ]}}"#
        );
        let draft = replica::world_model::parse_world(&kinds, &world).expect("the world");
        (Tree::load(&draft).expect("loads").0, entries)
    }

    /// How an act is asked: as it is taken, as the walk to its thing ends, and as its effects land.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Asking {
        Taken,
        Arrived,
        Lands,
    }

    /// The answer to `by`, who asks form `form` of node `on` of [`gate_and_bell`]'s world at `asking`, by its name and its
    /// words. As it lands, `out` is what this tick wrote.
    fn answer(
        (tree, entries): &(Tree, Value),
        asking: Asking,
        by: Id,
        (on, form): (Id, &str),
        out: &[Effect],
    ) -> Result<(), (&'static str, String)> {
        let kind = tree
            .handle(on)
            .and_then(|h| tree.node(h))
            .expect("it is there");
        let entry = entries.get(plain(kind.kind().as_str())).expect("its entry");
        let args = Args::new();
        // Who is in the box's one place: asked again only where the act needs it free.
        let inside = tree
            .handle(on)
            .and_then(|h| tree.children(h))
            .unwrap_or(&[])
            .iter();
        let inside = inside
            .filter_map(|c| tree.node(*c))
            .filter(|n| n.slot() == Some(1));
        let others = BTreeMap::from([(1, inside.map(|n| n.id()).collect())]);
        let empty = BTreeSet::from([1]);
        let closed = Closed::of(entries.obj().unwrap_or(&[]));
        let read = Entries::of(entries, &closed);
        let r = match asking {
            Asking::Taken => check(tree, None, read, out, by, on, entry, form, &args, 0),
            Asking::Arrived => still(tree, None, read, out, by, on, entry, form, &args, &empty, 0),
            Asking::Lands => {
                let world = (tree, None, read, out, Some(&others));
                landing(world, by, on, (entry, form, &args), 0)
            }
        };
        let r = r.map_err(|t| {
            assert_eq!(t.place, None, "no place to stand is told");
            (t.refusal.name, t.refusal.detail)
        });
        println!("#9211 {by:?} asks {form} of {on:?}, {asking:?}: {r:?}");
        r
    }

    /// #9211: a `state` need read through a tie to a thing in a closed container is answered as if there were no tie, for
    /// whoever the container keeps it from: the same reason and the same words whatever the thing's field is, before it
    /// is read. Whoever sees in, and anyone once the thing is in the open, is answered by the field as ever. The kinds are
    /// made up, as a creator's own are. A form the world starts is asked by nobody and reads its tie as ever; its refusal,
    /// told to everyone, does not say the field.
    #[test]
    fn i9211_a_need_through_a_tie_to_a_thing_out_of_sight_finds_no_tie() {
        let (owner, other) = (of_the_gate(3), of_the_gate(4));
        // The answer to `by` at the gate: the bell it is tied to (or no bell) at `level`, in the box or on the floor.
        let asked = |by: Id, form: &str, level: u32, in_the_box: bool, tied: bool| {
            let bell = if in_the_box { IN_THE_BOX } else { FLOOR };
            let world = gate_and_bell(level, bell, FLOOR, tied);
            answer(&world, Asking::Taken, by, (of_the_gate(2), form), &[])
        };
        let no_tie = asked(other, "pass", 140, false, false).expect_err("nothing to read");
        assert_eq!(no_tie.0, "not_linked");
        for level in [40, 140] {
            assert_eq!(
                asked(other, "pass", level, true, true).expect_err("out of sight"),
                no_tie,
                "a bell out of sight at {level} is no tie"
            );
        }
        for (by, in_the_box) in [(owner, true), (other, false)] {
            assert_eq!(asked(by, "pass", 140, in_the_box, true), Ok(()));
            let low = asked(by, "pass", 40, in_the_box, true).expect_err("too low");
            assert!(low.1.contains("40"), "in sight, by its field: {low:?}");
        }
        assert_eq!(asked(of_the_gate(2), "tick", 140, true, true), Ok(()));
        let low = asked(of_the_gate(2), "tick", 40, true, true).expect_err("too low");
        assert!(
            low.0 != "not_linked" && !low.1.contains("40"),
            "the world reads its tie, and tells nobody the field: {low:?}"
        );
        let low = asked(of_the_gate(2), "tick", 40, false, true).expect_err("too low");
        assert!(low.1.contains("40"), "in the open it is told: {low:?}");
    }

    /// #9211: an act is asked again as its effects land on what this tick wrote, so a tie written in the same tick, not in
    /// the tree yet, is read with the field at its far end; it is no tie to one the far end is kept from, and one cut in
    /// the same tick is none either.
    #[test]
    fn a_tie_written_this_tick_is_read_as_an_act_lands() {
        use replica::effects::{Actor, Body, Cause, Change, ChangeRec, Envelope, Rest};
        let gate = of_the_gate(2);
        let lands = |by: Id, (level, bell, tied): (u32, &str, bool), written: Option<Change>| {
            let world = gate_and_bell(level, bell, FLOOR, tied);
            let out = written.map(|change| Effect {
                envelope: Envelope {
                    sequence: world.0.next(),
                    at: 0,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience: Audience::Everyone,
                    node: gate,
                },
                body: Body::Changes(vec![ChangeRec {
                    change,
                    rest: Rest::new(),
                }]),
                events: None,
                rest: Rest::new(),
            });
            answer(&world, Asking::Lands, by, (gate, "pass"), out.as_slice())
        };
        let tie = || {
            let ty = replica::audience::link_type("test:gate", "follows");
            Some(Change::Link {
                link: of_the_gate(13),
                ty: replica::encode::Name::new(&ty).expect("a name"),
                ends: [of_the_gate(6), gate],
                owner: replica::world_model::End::Second,
                audience: Audience::Everyone,
            })
        };
        let (owner, other) = (of_the_gate(3), of_the_gate(4));
        assert_eq!(lands(other, (140, FLOOR, false), tie()), Ok(()));
        let low = lands(other, (40, FLOOR, false), tie()).expect_err("too low");
        assert!(low.0 == "field_differs" && low.1.contains("40"), "{low:?}");
        let no_tie = lands(other, (140, FLOOR, false), None).expect_err("nothing to read");
        assert_eq!(no_tie.0, "not_linked");
        for level in [40, 140] {
            let hidden = lands(other, (level, IN_THE_BOX, false), tie());
            assert_eq!(hidden.expect_err("out of sight"), no_tie);
        }
        assert_eq!(lands(owner, (140, IN_THE_BOX, false), tie()), Ok(()));
        let cut = Change::Unlink {
            link: of_the_gate(13),
        };
        let cut = lands(other, (140, FLOOR, true), Some(cut));
        assert_eq!(cut.expect_err("the tie was cut"), no_tie);
    }

    /// #9211 with #9214: an act asked again, as the walk to its thing ends and as its effects land, finds no tie to a thing
    /// kept from the one who does it, as when it was asked: the same words whatever the thing's field is. Whoever sees it is
    /// answered by the field.
    #[test]
    fn a_tie_out_of_sight_is_no_tie_as_a_walk_ends_and_as_an_act_lands() {
        let (owner, other) = (of_the_gate(3), of_the_gate(4));
        for asking in [Asking::Arrived, Asking::Lands] {
            let asked = |by: Id, level: u32, bell: &str, tied: bool| {
                let world = gate_and_bell(level, bell, FLOOR, tied);
                answer(&world, asking, by, (of_the_gate(2), "pass"), &[])
            };
            let no_tie = asked(other, 140, FLOOR, false).expect_err("nothing to read");
            assert_eq!(no_tie.0, "not_linked");
            for level in [40, 140] {
                let hidden = asked(other, level, IN_THE_BOX, true);
                assert_eq!(hidden.expect_err("out of sight"), no_tie, "{asking:?}");
            }
            for (by, bell) in [(owner, IN_THE_BOX), (other, FLOOR)] {
                assert_eq!(asked(by, 140, bell, true), Ok(()));
                let low = asked(by, 40, bell, true).expect_err("too low");
                assert!(low.1.contains("40"), "in sight, by its field: {low:?}");
            }
        }
    }

    /// #9214 with #9211: an act that needs a place of a closed thing free is told that it is taken, and never by whom or by
    /// what, each time it is asked: the words are the same for a thing in it and for a body.
    #[test]
    fn a_taken_place_of_a_closed_thing_names_nobody_in_all_three_askings() {
        let (shut, other) = (of_the_gate(5), of_the_gate(4));
        for asking in [Asking::Taken, Asking::Arrived, Asking::Lands] {
            let asked = |bell: &str, body: &str| {
                let world = gate_and_bell(40, bell, body, false);
                answer(&world, asking, other, (shut, "fill"), &[])
            };
            assert_eq!(asked(FLOOR, FLOOR), Ok(()), "{asking:?}: it is free");
            let thing = asked(IN_ITS_PLACE, FLOOR).expect_err("the bell is in it");
            let body = asked(FLOOR, IN_ITS_PLACE).expect_err("a body is in it");
            assert_eq!(thing, body, "{asking:?}: the same whoever is in it");
            assert!(
                thing.0 == "slot_taken" && thing.1.contains("its shelf is taken"),
                "{thing:?}"
            );
            // #9480: nor is one told to wait for what may be a thing, which stays there.
            assert!(thing.1.ends_with("; next: choose another act"), "{thing:?}");
            let soul = Id::new(replica::world_model::FIXTURE_SCOPE_SOULS, 100).unwrap();
            for kept in [of_the_gate(3), of_the_gate(6), soul] {
                let kept = replica::world_model::show(kept);
                assert!(
                    !thing.1.contains(&kept),
                    "{asking:?} names {kept}: {thing:?}"
                );
            }
        }
    }

    /// #9480: a taken place with a thing in it that is another's alone (6) and one anybody may take (7): the words tell of
    /// both, for both are seen, and the way on is to take 7; with the first alone there, another thing like this one. The
    /// same place found taken by an act the world starts is told to everyone, so of 7 alone, and says no next step.
    #[test]
    fn i9480_a_thing_that_is_anothers_alone_is_not_the_one_to_take_out() {
        let kinds = replica::world_model::parse_kinds(&format!(
            "{}\n{{1: \"test:bell\", 2: \"thing\"}}\n\
             {{1: \"test:ledge\", 2: \"thing\", 6: {{1: [\"thing\"]}}, 11: [\"thing\"]}}",
            replica::world_model::FIXTURE_KINDS
        ))
        .expect("the kinds");
        let entries = replica::rules::json::parse(
            r#"{
              "test:bell": {"kind": "test:bell",
                "forms": {"lift": {"who": "anyone", "starts": "act", "needs": [], "steps": [],
                    "effects": [{"change": "reparent", "what": "this", "into": "actor_hand"}]}}},
              "test:ledge": {"kind": "test:ledge",
                "slots": {"top": {"admits": "thing", "most": 2}},
                "forms": {
                  "fill": {"who": "anyone", "starts": "act", "steps": [],
                    "needs": [{"need": "slot_free", "slot": "top"}]},
                  "drop": {"who": "world", "starts": "timer", "steps": [],
                    "needs": [{"need": "slot_free", "slot": "top"}]}}}}"#,
        )
        .expect("the entries");
        let theirs = r#", 6: {143: "group:them", 144: 2}"#;
        let world = |seven: &str| {
            let world = format!(
                r#"{{1: [100], 2: {{}}, 3: [
                    {{1: 1, 2: "souls:place"}},
                    {{1: 3, 2: "souls:body", 3: 1}},
                    {{1: 5, 2: "test:ledge", 3: 1}},
                    {{1: 6, 2: "test:bell", 3: 5, 4: 1{theirs}}},
                    {{1: 7, 2: "test:bell", 3: 5, 4: 1{seven}}}
                ], 4: [{{1: 10, 2: "souls:body-of", 3: [3, 100], 4: 0, 5: "everyone"}}]}}"#
            );
            let draft = replica::world_model::parse_world(&kinds, &world).expect("the world");
            (Tree::load(&draft).expect("loads").0, entries.clone())
        };
        let (me, ledge) = (of_the_gate(3), of_the_gate(5));
        let [six, seven] = [6, 7].map(|n| replica::world_model::show(of_the_gate(n)));
        let ask = |w: &(Tree, Value), form: &str| {
            let (name, words) =
                answer(w, Asking::Taken, me, (ledge, form), &[]).expect_err("it is full");
            assert_eq!(name, "slot_taken", "{words}");
            words
        };
        let open = world("");
        assert_eq!(
            ask(&open, "fill"),
            format!("its top is taken by {six} and more; next: lift on {seven}, then ask again")
        );
        assert_eq!(ask(&open, "drop"), format!("its top is taken by {seven}"));
        let shut = world(theirs);
        assert_eq!(
            ask(&shut, "fill"),
            format!("its top is taken by {six} and more; next: find another like it")
        );
        let all = ask(&shut, "drop");
        assert!(!all.contains(&six) && !all.contains(&seven), "{all}");
    }

    /// #9211: a need with a `side` counts the ties this thing made, or those made to it, and says which; and a thing the
    /// act ties this one to is asked about again as the act lands, so one put out of the Soul's sight meanwhile is
    /// answered as one that is gone, in words that tell nothing of it, while one who sees into the box is not refused.
    #[test]
    fn i9211_a_need_counts_the_ties_of_the_side_it_names_and_a_hidden_source_is_gone() {
        let kinds = replica::world_model::parse_kinds(&format!(
            "{}\n{{1: \"test:sign\", 2: \"thing\"}}\n{{1: \"test:box\", 2: \"thing\", 11: [\"thing\"]}}",
            replica::world_model::FIXTURE_KINDS
        ))
        .expect("the kinds");
        let form = |side: &str| {
            format!(
                r#"{{"who": "anyone", "starts": "act", "steps": [],
                    "needs": [{{"need": "unlinked", "link": "follows"{side}}}]}}"#
            )
        };
        let sign = replica::rules::json::parse(&format!(
            r#"{{"kind": "test:sign", "owner": "thing",
                "links": {{"follows": {{"n": 1, "from": "thing", "most": 1, "audience": {{"rule": "everyone"}}}}}},
                "forms": {{"either": {}, "own": {}, "other": {},
                  "follow": {{"who": "anyone", "starts": "act", "steps": [], "takes": {{"source": {{"type": "thing"}}}}, "needs": [],
                    "effects": [{{"change": "link", "link": "follows", "from": {{"arg": "source"}}}}]}}}}}}"#,
            form(""),
            form(r#", "side": "own""#),
            form(r#", "side": "other""#),
        ))
        .expect("the sign's entry");
        let shut = replica::rules::json::parse(
            r#"{"kind": "test:box", "closed": {"audience": {"rule": "owner"}, "fields": []}}"#,
        )
        .expect("the box's entry");
        let entries = Value::object([("test:sign", sign.clone()), ("test:box", shut)]);
        let closed = Closed::of(entries.obj().unwrap_or(&[]));
        let read = Entries::of(&entries, &closed);
        let id = |n| Id::new(replica::ids::FIXTURE_SCOPE_A, n).unwrap();
        let (owner, other) = (id(3), id(4));
        // The sign 2 follows the sign 6, which is in the box or on the floor.
        // The sign 7 is shown to the first Soul alone.
        let its = Id::new(replica::world_model::FIXTURE_SCOPE_SOULS, 100).unwrap();
        let world = |in_the_box: bool| {
            let up = if in_the_box { 5 } else { 1 };
            let mut draft = replica::world_model::parse_world(
                &kinds,
                &format!(
                    r#"{{1: [100, 101], 2: {{}}, 3: [
                    {{1: 1, 2: "souls:place"}},
                    {{1: 2, 2: "test:sign", 3: 1}},
                    {{1: 3, 2: "souls:body", 3: 1}},
                    {{1: 4, 2: "souls:body", 3: 1}},
                    {{1: 5, 2: "test:box", 3: 1}},
                    {{1: 6, 2: "test:sign", 3: {up}}},
                    {{1: 7, 2: "test:sign", 3: 1}}
                ], 4: [
                    {{1: 10, 2: "souls:body-of", 3: [3, 100], 4: 0, 5: "everyone"}},
                    {{1: 11, 2: "souls:body-of", 3: [4, 101], 4: 0, 5: "everyone"}},
                    {{1: 12, 2: "souls:owns", 3: [100, 5], 4: 1, 5: "everyone"}},
                    {{1: 13, 2: "test:follows", 3: [6, 2], 4: 1, 5: "everyone"}}
                ]}}"#
                ),
            )
            .expect("the world");
            draft.audiences.insert(its, BTreeSet::from([its]));
            draft
                .nodes
                .iter_mut()
                .find(|n| n.id == id(7))
                .unwrap()
                .audience = Audience::Of(its);
            Tree::load(&draft).expect("loads").0
        };
        let tree = world(false);
        let asked = |node: Id, form: &str| {
            let none = Args::new();
            let r = check(&tree, None, read, &[], other, node, &sign, form, &none, 0)
                .map_err(|t| (t.refusal.name, t.refusal.detail));
            println!("#9211 {node:?} {form}: {r:?}");
            r
        };
        for node in [2, 6] {
            let either = asked(id(node), "either").expect_err("an end of a tie");
            assert_eq!(either.0, "already_linked");
        }
        let own = asked(id(2), "own").expect_err("it made the tie");
        assert!(
            own.0 == "already_linked" && own.1.contains("already tied to"),
            "{own:?}"
        );
        assert_eq!(asked(id(2), "other"), Ok(()), "nothing is tied to it");
        assert_eq!(asked(id(6), "own"), Ok(()), "it made no tie");
        let made = asked(id(6), "other").expect_err("another is tied to it");
        assert!(
            made.0 == "already_linked" && made.1.contains("another thing is tied to it"),
            "{made:?}"
        );

        let lands = |in_the_box: bool, by: Id| {
            let tree = world(in_the_box);
            let args = Args::from([("source".to_owned(), Arg::Node(id(6)))]);
            landing(
                (&tree, None, read, &[], None),
                by,
                id(2),
                (&sign, "follow", &args),
                0,
            )
            .map_err(|t| (t.refusal.name, t.refusal.detail))
        };
        assert_eq!(lands(false, other), Ok(()));
        assert_eq!(lands(true, owner), Ok(()), "the box's owner sees into it");
        let gone = lands(true, other).expect_err("out of sight");
        assert_eq!(gone, ("thing-missing", crate::acts::gone_words(id(6))));
        // One shown to one Soul alone: as it asks and as it lands, to another it is not there, as one that never was, and
        // that Soul is told why a tie everyone sees does not lead to it.
        for (of, by, name, words) in [
            (
                id(7),
                other,
                "thing-missing",
                crate::acts::gone_words(id(7)),
            ),
            (
                id(99),
                other,
                "thing-missing",
                crate::acts::gone_words(id(99)),
            ),
            (
                id(7),
                owner,
                "bad_input",
                "ask again with a thing everyone sees".to_owned(),
            ),
        ] {
            let args = Args::from([("source".to_owned(), Arg::Node(of))]);
            let on = id(2);
            let asked = check(&tree, None, read, &[], by, on, &sign, "follow", &args, 0);
            let world = (&tree, None, read, &[][..], None);
            let landed = landing(world, by, on, (&sign, "follow", &args), 0);
            for r in [asked, landed] {
                let r = r.expect_err("no thing to follow").refusal;
                println!("#9211 {of:?} by {by:?}: {r:?}");
                assert_eq!(r.name, name);
                assert!(r.detail.ends_with(&words), "{}", r.detail);
            }
        }
        // Another's body is no thing to follow, nor is the sign itself.
        for (of, name, words) in [
            (owner, "bad_input", "never a body or a place"),
            (id(2), "tied_to_itself", "ask again with another thing"),
        ] {
            let args = Args::from([("source".to_owned(), Arg::Node(of))]);
            let why = check(
                &tree,
                None,
                read,
                &[],
                other,
                id(2),
                &sign,
                "follow",
                &args,
                0,
            )
            .expect_err("no thing to follow");
            assert_eq!(why.refusal.name, name);
            assert!(why.refusal.detail.contains(words), "{}", why.refusal.detail);
        }
    }

    /// #11937: no refusal of these modules tells the world's clock, a long number nobody can read the time by; they say in
    /// how many seconds. A text with a time in it ends that time in its unit, so the unit of the clock is what is sought.
    #[test]
    fn i11937_no_refusal_tells_the_worlds_clock() {
        let files: Vec<(String, String)> = [
            "worldd/src/needs",
            "worldd/src/acts",
            "worldd/src/carrier",
            "sim/src/slots",
        ]
        .iter()
        .flat_map(|at| source_text::module(at))
        .collect();
        let clock = ["}", " us"].concat();
        let told: Vec<String> = files
            .iter()
            .flat_map(|(file, text)| text.lines().map(move |l| (file, l.trim())))
            .filter(|(_, l)| {
                let mut after = l.split(&clock).skip(1);
                after.any(|rest| !rest.starts_with(char::is_alphanumeric))
            })
            .map(|(file, l)| format!("{file}: {l}"))
            .collect();
        assert!(told.is_empty(), "{told:#?}");
    }
}
