//! What an act needs of the thing it is done at, and what it changes there (#9214): whether it may go ahead while
//! another body is still on its way to a place of that thing.
//!
//! A body on its way holds only its place, and has done nothing at the thing yet. An act by another is refused for it
//! only when it could make the walk end wrong: it moves, takes or removes the thing, it takes or fills that place or one
//! the walker's act needs empty, or it writes a field or a link that act needs or writes. Two acts that both only add
//! their actor to one link spoil each other only when the link has no room for both: its entry says how many it takes
//! (`most`), and who is there and who is let in and still on the way count ([`super::Forms::full`]). Two that both only
//! move one count by a number do not, where the walker's own need keeps the count within its bounds (#10388): it is asked
//! again on the count as it is when its own lands. Any other goes
//! ahead (a tune called while listeners walk to their seats, a card played while a guest walks up). It is read from the acts' own
//! entries, so it is one rule for every kind. An act the forms know only by its steps (no entry was given, or a long
//! form's stages) counts as changing everything.
//!
//! What an act let in so, or one begun before, needs of the thing may still change before its effects land: a walker sits
//! and writes its own, a member leaves (a leave waits on nobody), a timer fires. So what the act's needs read is kept as
//! it was when they were decided ([`Seen`]), and when it differs as the effects land, the needs are decided again
//! ([`super::Forms::still_needed`]). So they are when somebody is by then in a place the act needs empty and does not
//! take itself ([`Touch::empty`]: a chair pushed in, a duet's part beside the soloist's place). A thing the act takes
//! from somewhere ([`chosen`]: a thing in this one, in the hand, near) may be moved meanwhile too: when it is, it is
//! asked again whether it is still one the form may take.

use std::collections::{BTreeMap, BTreeSet};

use replica::encode::Name;
use replica::encode::Value;
use replica::ids::Id;
use replica::pose::{Frame, Vec3};
use replica::rules::json::Value as Json;
use skills::form_runner::{Arg, Args, Effect, Of, Place, Step};

use super::amounts::View;
use crate::controller::Controller;

/// A part of a thing's state: a field by its name in the kind's entry, or a link by its type on the tree.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Field(String),
    Link(Name),
}

/// What one act needs and changes.
#[derive(Clone, Debug, Default)]
pub(super) struct Touch {
    /// The thing it is done at is moved, taken into a hand or removed.
    moves: bool,
    /// Its fields and links the act's needs read.
    needs: BTreeSet<Part>,
    /// Its fields and links the act writes.
    writes: BTreeSet<Part>,
    /// The links it only adds its actor to, each with whether by its Soul and how many the entry lets there be: none it
    /// also takes down or passes on.
    adds: BTreeMap<Name, (bool, Option<u64>)>,
    /// The links its needs read of anybody, not of its actor alone (`"end": "actor"`).
    anybodys: BTreeSet<Name>,
    /// The fields it only moves by a number (`set ... by`), and writes in no other way.
    counts: BTreeSet<Part>,
    /// Those of them that a need of its own keeps within their bounds as it moves them, and that is asked again then.
    kept: BTreeSet<Part>,
    /// The places it takes or fills, by thing and slot.
    places: BTreeSet<(Id, u64)>,
    /// The places of its thing, by slot, that its needs read as free and that it does not take itself: one it takes is
    /// asked as it takes it.
    empty: BTreeSet<u64>,
    /// The other things it moves, takes or removes.
    things: BTreeSet<Id>,
    /// The things it takes from where its form says ([`chosen`]).
    chosen: BTreeSet<Id>,
    /// The number of each of its thing's fields its needs read, by name.
    numbers: BTreeMap<String, u64>,
    /// It only gives up what the actor has there: its form begins with a rise, or does nothing but take down the
    /// actor's own links and leave it where it stands. A leave is never refused, so its needs are not decided again.
    gives_up: bool,
}

/// What an act's needs read of its thing, as stored: each field's value and each link's far ends. A timed field is its
/// stored numbers, so the passing of time alone is no change.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Seen {
    fields: BTreeMap<String, Option<Value>>,
    links: BTreeMap<Name, BTreeSet<Id>>,
    /// Where each thing it takes from somewhere is ([`Touch::chosen`]).
    things: BTreeMap<Id, Option<(Frame, Vec3)>>,
}

/// Whether `v` holds argument `key`, at any depth.
fn reads(v: &Json, key: &str) -> bool {
    match v {
        Json::Obj(o) => o
            .iter()
            .any(|(k, v)| (k == "arg" && v.str() == Some(key)) || reads(v, key)),
        Json::Arr(l) => l.iter().any(|v| reads(v, key)),
        _ => false,
    }
}

/// The thing arguments of form `form` (its record in the entry) that `args` binds and whose `select` says where they are
/// taken from, each with its name and that `select`, in the entry's order: the asker's own choice and the world's alike.
/// One the form only goes to or turns to (its steps name it, no need and no effect does: `steer toward`) is not taken
/// from anywhere, and is left out.
pub fn chosen<'a>(form: &'a Json, args: &Args) -> Vec<(&'a str, Id, &'a Json)> {
    let has = |part: &str, key: &str| form.get(part).is_some_and(|p| reads(p, key));
    let takes = form.get("takes").and_then(Json::obj).unwrap_or(&[]);
    takes
        .iter()
        .filter_map(|(key, take)| {
            let select = take.get("select")?;
            let things = take.get("type").and_then(Json::str) == Some("thing")
                && select.get("of").and_then(Json::str) == Some("things");
            let aim = has("steps", key) && !has("needs", key) && !has("effects", key);
            match args.get(key) {
                Some(Arg::Node(id)) if things && !aim => Some((key.as_str(), *id, select)),
                _ => None,
            }
        })
        .collect()
}

/// Whether form `form` moves the thing named for argument `key`, takes it away, or moves an amount out of it or into it.
pub fn moves(form: &Json, key: &str) -> bool {
    let is = |v: Option<&Json>| v.and_then(|v| v.get("arg")).and_then(Json::str) == Some(key);
    let effects = form.get("effects").and_then(Json::arr).unwrap_or(&[]);
    (effects.iter()).any(|e| ["what", "from", "into"].iter().any(|k| is(e.get(k))))
}

/// Whether form `form` can tell by itself what a thing named for argument `key` has to be, when its selector's `kind`
/// does not list it: the list is what the world picks among, and it cannot name a creator's kind. It can when all it
/// does with the thing is:
///
/// - move an amount into it: the thing's own entry has to declare that field, and those are returned;
/// - put it into a place, or take it out of the act's own thing into the hand: the place's own list says what goes there.
///
/// `None` when it does anything else with it (draws an amount out of it, burns a log, posts a letter) or nothing (a
/// rubbing is taken of it): then only the list says what the thing has to be.
pub fn told_by_use<'a>(form: &'a Json, key: &str) -> Option<Vec<&'a str>> {
    let is = |v: Option<&Json>| v.and_then(|v| v.get("arg")).and_then(Json::str) == Some(key);
    let select = (form.get("takes")).and_then(|t| t.get(key)?.get("select"));
    let from_this = select.and_then(|s| s.get("in")).and_then(Json::str) == Some("this");
    let mut fields = Vec::new();
    let mut used = false;
    for e in form.get("effects").and_then(Json::arr).unwrap_or(&[]) {
        if !reads(e, key) {
            continue;
        }
        used = true;
        let field = |k: &str| e.get(k).and_then(Json::str);
        match e.get("change").and_then(Json::str) {
            Some("transfer") => {
                if is(e.get("from")) || !is(e.get("into")) {
                    return None;
                }
                fields.push(field("into_field").or(field("field"))?);
            }
            Some("reparent") if is(e.get("what")) => {
                if field("into") == Some("actor_hand") && !from_this {
                    return None;
                }
            }
            _ => return None,
        }
    }
    used.then_some(fields)
}

/// The act's form in its kind's entry, bound: what [`Touch::of`] reads.
pub struct Act<'a> {
    pub node: Id,
    pub entry: &'a Json,
    pub form: &'a str,
    pub args: &'a Args,
}

/// The names a need gives at `keys`: each a name, a list of names, or an argument that names it. `None` when one cannot
/// be told.
fn named(need: &Json, keys: &[&str], args: &Args) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for v in keys.iter().filter_map(|k| need.get(k)) {
        let one = |v: &Json| match v.get("arg").and_then(Json::str) {
            None => v.str().map(str::to_owned),
            Some(a) => match args.get(a) {
                Some(Arg::Name(n)) => Some(n.clone()),
                _ => None,
            },
        };
        match v.arr() {
            Some(list) => {
                for v in list {
                    out.push(one(v)?);
                }
            }
            None => out.push(one(v)?),
        }
    }
    Some(out)
}

/// The place of `node`, by its slot, that a `slot_free` need of its form `need` reads: named in the need or by an
/// argument. `None` for any other need and for a place of another thing.
pub fn place_needed(need: &Json, entry: &Json, node: Id, args: &Args) -> Option<u64> {
    if need.get("need").and_then(Json::str) != Some("slot_free") {
        return None;
    }
    let slot = need.get("slot")?;
    let name = match slot.get("arg").and_then(Json::str) {
        None => slot.str()?,
        Some(a) => match args.get(a)? {
            Arg::Name(n) => n,
            Arg::Slot(on, n) => return (*on == node).then_some(*n),
            _ => return None,
        },
    };
    let slots = entry.get("slots").and_then(Json::obj)?;
    let at = slots.iter().position(|(n, _)| n == name)?;
    u64::try_from(at).ok()?.checked_add(1)
}

/// Where `thing` is as `view` leaves it: what holds it, and its place there as the tree has it.
fn spot(view: &View<'_>, thing: Id) -> Option<(Frame, Vec3)> {
    let at = view.at(thing)?;
    let node = view.tree.handle(thing).and_then(|h| view.tree.node(h));
    let place = node.and_then(|n| n.place().map(|p| p.position));
    Some((at, place.unwrap_or(Vec3::ZERO)))
}

/// Whether `needs` keep field `name` of the thing (declared in `state`) within its bounds as `effects` move it by their
/// numbers: a need of the thing's own field, of a whole number, at least what is taken above its least, or at most what is
/// added below its most.
fn fits(name: &str, needs: &[Json], state: &[(String, Json)], effects: &[Effect]) -> bool {
    let Some((_, def)) = state.iter().find(|(n, _)| n == name) else {
        return false;
    };
    let whole = |v: Option<&Json>| match v {
        Some(Json::Int(n)) => Some(*n),
        _ => None,
    };
    let number = whole(def.get("n"));
    let least = whole(def.get("min")).unwrap_or(0);
    let most = whole(def.get("max"));
    let by = |e: &Effect| match e {
        Effect::Add { field, by } if number == Some(i128::from(*field)) => i128::from(*by),
        _ => 0,
    };
    let by: i128 = effects.iter().map(by).sum();
    needs.iter().any(|n| {
        let says = |k: &str, v: &str| n.get(k).and_then(Json::str) == Some(v);
        let own = says("need", "state")
            && says("field", name)
            && n.get("of").is_none()
            && n.get("link").is_none();
        let after = |k: &str| whole(n.get(k)).and_then(|a| a.checked_add(by));
        let low = after("at_least").is_some_and(|a| a >= least);
        let high = after("at_most").zip(most).is_some_and(|(a, m)| a <= m);
        own && if by < 0 { low } else { high }
    })
}

impl Touch {
    /// What `act` with these bound `steps` and `effects` needs and changes. `None` when it cannot be told from the
    /// entry: the act then counts as changing everything.
    pub fn of(act: &Act<'_>, steps: &[Step], effects: &[Effect]) -> Option<Touch> {
        let mut t = Touch::default();
        let kind = act.entry.get("kind").and_then(Json::str)?;
        let link = |l: &str| Name::new(&replica::audience::link_type(kind, l)).map(Part::Link);
        let state = act.entry.get("state").and_then(Json::obj).unwrap_or(&[]);
        let field = |n: u64| {
            state
                .iter()
                .find(|(_, d)| d.get("n") == Some(&Json::Int(i128::from(n))))
                .map(|(name, _)| Part::Field(name.clone()))
        };
        let form = act.entry.get("forms").and_then(|f| f.get(act.form))?;
        for need in form.get("needs").and_then(Json::arr).unwrap_or(&[]) {
            // A need of a thing the act names (`of`) is not one of this thing.
            if need.get("of").is_none() {
                let fields = named(need, &["field", "fields"], act.args)?;
                t.needs.extend(fields.into_iter().map(Part::Field));
            }
            let own = need.get("end").and_then(Json::str) == Some("actor");
            for l in named(need, &["link"], act.args)? {
                let part = link(&l)?;
                if let Part::Link(ty) = &part
                    && !own
                {
                    t.anybodys.insert(ty.clone());
                }
                t.needs.insert(part);
            }
        }
        for need in &t.needs {
            if let Part::Field(name) = need
                && let Some((_, def)) = state.iter().find(|(n, _)| n == name)
                && let Some(Json::Int(n)) = def.get("n")
                && let Ok(n) = u64::try_from(*n)
            {
                t.numbers.insert(name.clone(), n);
            }
        }
        // (as the entry writes it: the binding gives a seated body's walk a rise of its own)
        let rises = form
            .get("steps")
            .and_then(Json::arr)
            .and_then(<[Json]>::first)
            .and_then(|s| s.get("step"))
            .and_then(Json::str)
            == Some("rise");
        t.gives_up = rises
            || (!effects.is_empty()
                && effects.iter().all(|e| {
                    matches!(
                        e,
                        Effect::Unlink {
                            all: false,
                            to: None,
                            ..
                        } | Effect::Here
                    )
                }));
        for s in steps {
            if let Step::Sit { slot, on, .. } = s {
                t.places.insert((on.unwrap_or(act.node), *slot));
            }
        }
        for e in effects {
            t.effect(act.node, e, &field)?;
        }
        for e in effects {
            if let Effect::Link {
                ty,
                soul,
                most,
                next: None,
            } = e
            {
                t.adds.insert(ty.clone(), (*soul, *most));
            }
        }
        let mut told = BTreeSet::new();
        for e in effects {
            let mut one = Touch::default();
            one.effect(act.node, e, &field)?;
            match e {
                Effect::Add { .. } => t.counts.extend(one.writes),
                _ => told.extend(one.writes),
            }
        }
        t.counts.retain(|part| !told.contains(part));
        // A form that begins with a rise is not asked again ([`Touch::gives_up`]).
        if !t.gives_up {
            let needs = form.get("needs").and_then(Json::arr).unwrap_or(&[]);
            let within = |part: &&Part| match part {
                Part::Field(name) => fits(name, needs, state, effects),
                Part::Link(_) => false,
            };
            t.kept = t.counts.iter().filter(within).cloned().collect();
        }
        for e in effects {
            if let Effect::Unlink { ty, .. }
            | Effect::Link {
                ty, next: Some(_), ..
            } = e
            {
                t.adds.remove(ty);
            }
        }
        let needs = form.get("needs").and_then(Json::arr).unwrap_or(&[]);
        t.empty = needs
            .iter()
            .filter_map(|n| place_needed(n, act.entry, act.node, act.args))
            .filter(|slot| !t.places.contains(&(act.node, *slot)))
            .collect();
        t.chosen = chosen(form, act.args).iter().map(|c| c.1).collect();
        Some(t)
    }

    fn thing(&mut self, node: Id, what: &Of) {
        match what {
            Of::This => self.moves = true,
            Of::Node(id) if *id == node => self.moves = true,
            Of::Node(id) => {
                self.things.insert(*id);
            }
        }
    }

    fn effect(&mut self, node: Id, e: &Effect, field: &dyn Fn(u64) -> Option<Part>) -> Option<()> {
        let own = |o: &Of| matches!(o, Of::This) || *o == Of::Node(node);
        match e {
            Effect::Set { field: n, .. }
            | Effect::Add { field: n, .. }
            | Effect::AddWithin { field: n, .. }
            | Effect::Timed { field: n, .. } => {
                self.writes.insert(field(*n)?);
            }
            // Any of its outcomes may be the one.
            Effect::Draw { outcomes } => {
                for (n, _) in outcomes.iter().flat_map(|o| &o.sets) {
                    self.writes.insert(field(*n)?);
                }
            }
            Effect::Transfer {
                field,
                from,
                into,
                into_field,
                ..
            } => {
                if own(from) || own(into) {
                    let names = [Some(field), into_field.as_ref()];
                    let names = names.into_iter().flatten();
                    self.writes
                        .extend(names.map(|f| Part::Field(f.as_str().to_owned())));
                }
            }
            Effect::TransferHeld { field, .. } => {
                self.writes.insert(Part::Field(field.as_str().to_owned()));
            }
            Effect::Make {
                into: Place::Slot(slot),
                ..
            } => {
                self.places.insert((node, *slot));
            }
            Effect::Remove { what } | Effect::Take { what } => self.thing(node, what),
            Effect::Put { what, slot, on } => {
                self.thing(node, what);
                self.places.insert((on.unwrap_or(node), *slot));
            }
            Effect::Link { ty, .. } | Effect::Unlink { ty, .. } => {
                self.writes.insert(Part::Link(ty.clone()));
            }
            // #9211: the tie, and the fields of its own the thing clears with it.
            Effect::Tie { ty, clears, .. } => {
                self.writes.insert(Part::Link(ty.clone()));
                for (n, _) in clears {
                    self.writes.insert(field(*n)?);
                }
            }
            // In the actor's hands, where it stands, or later: nothing of the thing now.
            Effect::Make { .. }
            | Effect::RemoveHeld { .. }
            | Effect::Timer { .. }
            | Effect::Here
            | Effect::Offer { .. }
            | Effect::End { .. } => {}
        }
        Some(())
    }

    /// Whether the act moves, takes or removes any thing at all.
    pub fn moves_things(&self) -> bool {
        self.moves || !self.things.is_empty()
    }

    /// Whether the act needs anything of its thing that others may change: its fields, its links, or a place of it empty
    /// that the act does not take; or a thing it takes from somewhere.
    pub fn needs_state(&self) -> bool {
        !self.needs.is_empty() || !self.empty.is_empty() || !self.chosen.is_empty()
    }

    /// The things it takes from somewhere that are no longer where they were when `was` was seen, or that a body other
    /// than `body` holds and may be walking off with.
    pub fn moved(
        &self,
        view: &View<'_>,
        was: &Seen,
        body: Id,
        bodies: &Controller,
    ) -> BTreeSet<Id> {
        let carried = |f: Frame| f.node != body && bodies.body(f.node).is_some();
        self.chosen
            .iter()
            .filter(|t| {
                let now = spot(view, **t);
                was.things.get(t) != Some(&now) || now.is_some_and(|(f, _)| carried(f))
            })
            .copied()
            .collect()
    }

    /// The places of its thing the act needs empty and does not take itself, by slot.
    pub fn empty(&self) -> &BTreeSet<u64> {
        &self.empty
    }

    /// What of its thing an act that only moves there needs to stay as it is until it ends (#11315): the fields its needs
    /// read and the places they need empty, and the thing itself where it is. Not its links: who else is there comes and
    /// goes.
    pub fn rests_on(&self) -> Touch {
        let field = |p: &&Part| matches!(p, Part::Field(_));
        Touch {
            needs: self.needs.iter().filter(field).cloned().collect(),
            empty: self.empty.clone(),
            ..Touch::default()
        }
    }

    /// The links the act only adds its actor to: whether by its Soul, and how many its entry lets there be.
    pub fn adds(&self) -> &BTreeMap<Name, (bool, Option<u64>)> {
        &self.adds
    }

    /// Whether the act only gives up what the actor has there: a leave.
    pub fn gives_up(&self) -> bool {
        self.gives_up
    }

    /// Whether a need of the act keeps its thing's field `n` within its bounds as the act moves it by a number, and is
    /// asked again as it does (#10388).
    pub fn keeps(&self, n: u64) -> bool {
        self.kept
            .iter()
            .any(|p| matches!(p, Part::Field(name) if self.numbers.get(name) == Some(&n)))
    }

    /// What the act's needs read of `node`, as `view` leaves it.
    pub fn seen(&self, view: &View<'_>, node: Id) -> Seen {
        let mut seen = Seen::default();
        for need in &self.needs {
            match need {
                Part::Field(name) => {
                    let value = self.numbers.get(name).and_then(|n| view.field(node, *n));
                    seen.fields.insert(name.clone(), value);
                }
                Part::Link(ty) => {
                    let ends = view.ends(node, ty.as_str()).into_iter().collect();
                    seen.links.insert(ty.clone(), ends);
                }
            }
        }
        seen.things = self.chosen.iter().map(|t| (*t, spot(view, *t))).collect();
        seen
    }

    /// Whether this act, done at `node`, takes one of `places`, which a body whose act is `walker`, done at `at`, holds:
    /// it fills it, or carries off or removes what it is a place of; or takes the last of a link (`full`,
    /// [`super::Forms::full`]) that both add their actor to (#10315).
    pub fn takes_from(
        &self,
        node: Id,
        walker: &Touch,
        at: Id,
        places: &[(Id, u64)],
        full: &BTreeSet<Name>,
    ) -> bool {
        let used = |t: Id| t == at || places.iter().any(|(p, _)| *p == t);
        (self.moves && used(node))
            || self.things.iter().any(|t| used(*t))
            || places.iter().any(|p| self.places.contains(p))
            || (full.iter()).any(|ty| self.adds.contains_key(ty) && walker.adds.contains_key(ty))
    }

    /// Whether this act, done at `node`, could make the end of a walk wrong: that of a body whose act is `walker`, done
    /// at `at`, on its way to `places`. `full`: the links this act adds its actor to that have no room for it beside
    /// those there and those coming ([`super::Forms::full`]).
    pub fn spoils(
        &self,
        node: Id,
        walker: &Touch,
        at: Id,
        places: &[(Id, u64)],
        full: &BTreeSet<Name>,
    ) -> bool {
        let used = |t: Id| t == at || places.iter().any(|(p, _)| *p == t);
        let both_fit = |part: &Part| match part {
            Part::Link(ty) => {
                self.adds.contains_key(ty)
                    && walker.adds.contains_key(ty)
                    && !walker.anybodys.contains(ty)
                    && !full.contains(ty)
            }
            Part::Field(_) => self.counts.contains(part) && walker.kept.contains(part),
        };
        (self.moves && used(node))
            || self.things.iter().any(|t| used(*t))
            || places.iter().any(|p| self.places.contains(p))
            || walker.empty.iter().any(|s| self.places.contains(&(at, *s)))
            || (at == node
                && self.writes.iter().any(|w| {
                    (walker.needs.contains(w) || walker.writes.contains(w)) && !both_fit(w)
                }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::ids::Scope;
    use replica::rules::json::parse;

    /// #9214: a body walks to one place of a thing for an act that needs another of its places empty. An act that takes
    /// either would make the walk end wrong, from wherever it is done; one that takes a third, or the same place of
    /// another thing, would not, nor would it for a walker whose act needs no other place.
    #[test]
    fn an_act_that_takes_a_place_the_walker_needs_empty_spoils_its_walk() {
        let id = |n| Id::new(Scope([0x92; 16]), n).expect("an id");
        let (here, there) = (id(1), id(2));
        let entry = parse(
            r#"{"kind": "test:bench", "slots": {"left": {"most": 1}, "right": {"most": 1}, "end": {"most": 1}},
                "forms": {
                  "alone": {"needs": [{"need": "slot_free", "slot": "left"}, {"need": "slot_free", "slot": "right"}]},
                  "join": {"needs": [{"need": "slot_free", "slot": "left"}]}}}"#,
        )
        .expect("the entry");
        let args = Args::new();
        let sits = |form: &str, node: Id, slot: u64, on: Option<Id>| {
            let act = Act {
                node,
                entry: &entry,
                form,
                args: &args,
            };
            let sit = Step::Sit {
                slot,
                lie: false,
                stand: false,
                on,
            };
            Touch::of(&act, &[sit], &[]).expect("told from the entry")
        };
        let (alone, join) = (sits("alone", here, 1, None), sits("join", here, 1, None));
        let (walk, full) = ([(here, 1)], BTreeSet::new());
        for (slot, wrong) in [(1, true), (2, true), (3, false)] {
            let by_it = sits("join", here, slot, None);
            assert_eq!(
                by_it.spoils(here, &alone, here, &walk, &full),
                wrong,
                "{slot}"
            );
            let from_afar = sits("join", there, slot, Some(here));
            assert_eq!(
                from_afar.spoils(there, &alone, here, &walk, &full),
                wrong,
                "{slot}"
            );
            let elsewhere = sits("join", there, slot, None);
            assert!(
                !elsewhere.spoils(there, &alone, here, &walk, &full),
                "{slot}"
            );
        }
        assert!(!sits("join", here, 2, None).spoils(here, &join, here, &walk, &full));
    }

    /// #10388: a count an act moves by a number is kept by a need of its own that leaves it within its bounds, and that is
    /// asked again as it lands: not without that need, nor by one that asks for too little or of another thing, nor where
    /// the form begins with a rise. Only a walker whose need keeps it is not spoilt by another who moves the count.
    #[test]
    fn a_count_is_kept_by_a_need_that_leaves_it_within_its_bounds() {
        let node = Id::new(Scope([0x92; 16]), 1).expect("an id");
        let args = Args::new();
        let act = |needs: &str, steps: &str, by: i64| {
            let entry = parse(&format!(
                r#"{{"kind": "test:counter", "state": {{"left": {{"n": 28, "type": "int", "min": 0, "max": 6}}}},
                    "forms": {{"sit": {{"needs": [{needs}], "steps": [{steps}]}}}}}}"#
            ))
            .expect("the entry");
            let act = Act {
                node,
                entry: &entry,
                form: "sit",
                args: &args,
            };
            Touch::of(&act, &[], &[Effect::Add { field: 28, by }]).expect("told from the entry")
        };
        let one = r#"{"need": "state", "field": "left", "at_least": 1}"#;
        let walk = r#"{"step": "walk_to", "point": "by"}"#;
        for (needs, steps, by, kept) in [
            (one, walk, -1, true),
            (one, walk, -2, false),
            ("", walk, -1, false),
            (one, r#"{"step": "rise"}"#, -1, false),
            (
                r#"{"need": "state", "of": {"arg": "it"}, "field": "left", "at_least": 1}"#,
                walk,
                -1,
                false,
            ),
            (
                r#"{"need": "state", "field": "left", "at_most": 3}"#,
                walk,
                3,
                true,
            ),
            (
                r#"{"need": "state", "field": "left", "at_most": 170141183460469231731687303715884105727}"#,
                walk,
                1,
                false,
            ),
            (
                r#"{"need": "state", "field": "left", "at_least": -170141183460469231731687303715884105728}"#,
                walk,
                -1,
                false,
            ),
            (one, walk, 3, false),
        ] {
            let walker = act(needs, steps, by);
            assert_eq!(walker.keeps(28), kept, "{needs} {steps} by {by}");
            let full = BTreeSet::new();
            assert_eq!(
                act("", walk, 3).spoils(node, &walker, node, &[], &full),
                !kept,
                "{needs} {steps} by {by}"
            );
        }
    }
}
