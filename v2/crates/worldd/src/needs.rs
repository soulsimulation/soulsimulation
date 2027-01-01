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

/// Takes need `i` of form `form` out of the first of `kinds`, the entry an act is decided on; false when it has none such.
fn leave_need_out(kinds: &mut Value, form: &str, i: usize) -> bool {
    if let Value::Obj(kinds) = kinds
        && let Some((_, Value::Obj(e))) = kinds.first_mut()
        && let Some((_, Value::Obj(fs))) = e.iter_mut().find(|(k, _)| k == "forms")
        && let Some((_, Value::Obj(f))) = fs.iter_mut().find(|(k, _)| k == form)
        && let Some((_, Value::Arr(needs))) = f.iter_mut().find(|(k, _)| k == "needs")
        && i < needs.len()
    {
        needs.remove(i);
        return true;
    }
    false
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
    let (form_entry, mut index): (&Value, Vec<usize>) = match &narrowed {
        Some((e, kept)) => (e, kept.clone()),
        None => (entry, (0..needs.len()).collect()),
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
    let mut verdict = decide_parts(Some(&by_kind), Some(&act), Some(&state), Some(&asker));
    // #11753: what somebody asks for that is so already (a can to be filled that is full) is not refused for the amounts it
    // would have moved. What the world does by itself is: its acts use such a need to know when to stop.
    while !by_world
        && body != node
        && verdict.get("verdict").and_then(Value::str) == Some("no")
        && let Some(Value::Int(i)) = verdict.get("need")
        && let Ok(i) = usize::try_from(*i)
        && let Some(n) = index.get(i).and_then(|k| needs.get(*k))
        && replica::rules::needless(&by_kind, &act, &state, n)
        && leave_need_out(&mut by_kind, form, i)
    {
        index.remove(i);
        verdict = decide_parts(Some(&by_kind), Some(&act), Some(&state), Some(&asker));
    }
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
        .map(|i| index.get(i).copied().unwrap_or(i));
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
mod tests;
