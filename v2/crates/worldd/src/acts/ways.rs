//! #9990. The way on of a refusal that names none: whom a form is for and how one becomes that (`not-permitted`), and what
//! an argument left out takes (`arg-missing`). Read from the thing's own forms; no kind is named here. A way is stated only
//! when the rules and the places find nothing against it for the asker now, and never tells of a thing kept from them.
use super::{Acts, Here, Json, Vec3, refusal};
use crate::bodies::Bodies;
use crate::closed::{Entries, InView};
use replica::effects::{Actor, Effect, Told};
use replica::ids::Id;
use replica::intents::NextStep;
use replica::kinds::place::Word;
use replica::time::Micros;
use replica::tree::Tree;
use replica::who_may::Who;
use replica::world_model::show;
use skills::form_runner::{Arg, Args, bind_effects_args, bind_with};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::sync::OnceLock;

const NEXT: &str = "; next: ";
/// No act of the asker's leads there.
const ANOTHER: &str = "; next: choose another act";
/// The act of the asker's own body that takes a thing up, as the rules' own words name it.
const PICK_UP: &str = "pick_up";
/// What to do first when nothing near fits an argument.
const LOOK: &str = "look for one";
/// The most acts looked through, each for what the one after it needs: play a card, deal, sit in.
const DEEP: usize = 3;
/// The most acts one refusal asks about, whatever its entry holds (a creator's kind may have hundreds that lead to one
/// another): past them the words say to choose another act. No kind content ships comes near it.
pub(super) const ASKS: usize = 16;
/// The most values tried as an argument's example, and the most a list of choices names.
const TRIED: usize = 9;

/// The refused act: form `form` of `node`, whose entry is `entry`, asked by `body` with `args`.
#[derive(Clone, Copy)]
pub(super) struct Act<'a> {
    pub(super) body: Id,
    pub(super) node: Id,
    pub(super) entry: &'a Json,
    pub(super) form: &'a str,
    pub(super) args: &'a Args,
}

/// Where the acts are asked: the tree, the bodies, what is near, and the time.
#[derive(Clone, Copy)]
pub(super) struct On<'a> {
    pub(super) tree: &'a Tree,
    pub(super) bodies: Option<&'a Bodies>,
    /// What a `here` selector reads, built at its first use.
    pub(super) near: &'a OnceLock<Here>,
    pub(super) now: Micros,
    /// This tick's entries, copied at the first act whose effects are asked about, for all the acts one refusal asks of.
    pub(super) out: &'a RefCell<Option<Vec<Effect>>>,
    /// How many acts this refusal has asked about so far, at every depth ([`ASKS`] at most).
    pub(super) asked: &'a Cell<usize>,
    /// How many acts that lead to one another are behind this one ([`DEEP`] at most).
    pub(super) deep: usize,
}

impl On<'_> {
    /// Whether this refusal may ask about one more act.
    fn may_ask(&self) -> bool {
        self.asked.get() < ASKS
    }
}

/// Why an act cannot be done now, in words, and the step those words end with.
type Why = (String, Option<Box<NextStep>>);

fn form_of<'a>(entry: &'a Json, form: &str) -> Option<&'a Json> {
    entry.get("forms")?.get(form)
}

fn list<'a>(v: &'a Json, key: &str) -> &'a [Json] {
    v.get(key).and_then(Json::arr).unwrap_or(&[])
}

fn str_of<'a>(v: &'a Json, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Json::str)
}

/// Whether `v` reads argument `key` and cannot do without it: it has no value of its own for it, nor is it how long a
/// move goes on or what a put is made by, which may be left out.
fn reads(v: &Json, key: &str) -> bool {
    match v {
        Json::Obj(o) => {
            (str_of(v, "arg") == Some(key) && v.get("default").is_none())
                || o.iter()
                    .any(|(k, v)| !matches!(k.as_str(), "for_s" | "anchor") && reads(v, key))
        }
        Json::Arr(l) => l.iter().any(|v| reads(v, key)),
        _ => false,
    }
}

/// The acts of `entry` that give the actor its part `link`, in the entry's order.
fn makes_one<'a>(entry: &'a Json, link: &str) -> Vec<&'a str> {
    let forms = entry.get("forms").and_then(Json::obj).unwrap_or(&[]);
    let gives = |f: &Json| {
        str_of(f, "starts") == Some("act")
            && list(f, "effects").iter().any(|e| {
                str_of(e, "change") == Some("link")
                    && str_of(e, "link") == Some(link)
                    && e.get("from").is_none_or(|v| v.str() == Some("actor"))
            })
    };
    forms
        .iter()
        .filter(|(_, f)| gives(f))
        .map(|(name, _)| name.as_str())
        .collect()
}

/// What argument `key` takes, in words, and the values to try as its example: each as it is sent, and as it is read.
struct Takes {
    sort: String,
    /// What to do first when there is none to give.
    first: &'static str,
    examples: Vec<(String, Arg)>,
}

impl Takes {
    fn names<'a>(sort: &str, names: impl Iterator<Item = &'a str>) -> Takes {
        let names: Vec<&str> = names.collect();
        let sort = match names.len() {
            0 => sort.to_owned(),
            1..=TRIED => format!("one of {}", names.join(", ")),
            n => format!("one of {n}: {}, ...", names[..TRIED].join(", ")),
        };
        let as_name = |n: &&str| ((*n).to_owned(), Arg::Name((*n).to_owned()));
        Takes {
            sort,
            first: LOOK,
            examples: names.iter().map(as_name).collect(),
        }
    }

    /// A whole number: within the bounds of the field the form sets to it or compares with it, when it has them.
    fn number(entry: &Json, f: &Json, key: &str) -> Takes {
        let is = |v: Option<&Json>| v.and_then(|v| str_of(v, "arg")) == Some(key);
        let of = |v: &Json| v.get("field").and_then(Json::str).map(str::to_owned);
        let set = list(f, "effects").iter().find(|e| is(e.get("to")));
        let asked = list(f, "needs")
            .iter()
            .find(|n| is(n.get("is")) || is(n.get("not")));
        let field = set
            .or(asked)
            .and_then(of)
            .and_then(|n| entry.get("state")?.get(&n));
        let bound = |k: &str| match field.and_then(|f| f.get(k)) {
            Some(Json::Int(n)) => i64::try_from(*n).ok(),
            _ => None,
        };
        let (min, max) = (bound("min"), bound("max"));
        let within = |n: &i64| min.is_none_or(|m| *n >= m) && max.is_none_or(|m| *n <= m);
        let mut some: Vec<i64> = [Some(1), min, min.map(|m| m + 1), max]
            .into_iter()
            .flatten()
            .filter(within)
            .collect();
        some.dedup();
        Takes {
            sort: match (min, max) {
                (Some(a), Some(b)) => format!("a whole number from {a} to {b}"),
                _ => "a whole number".to_owned(),
            },
            first: LOOK,
            examples: some
                .into_iter()
                .map(|n| (n.to_string(), Arg::Int(n)))
                .collect(),
        }
    }
}

impl Acts {
    /// The refusal of `act` for an amount that is short, with the nearest thing whose act raises it (#11935): decided
    /// once more, by the same rules, with the world's things to look among. None when the rules do not refuse it for that.
    fn with_a_source(&self, on: On<'_>, act: Act<'_>, name: &str) -> Option<Told> {
        // #11558: the acts it names are not asked of a rule of the world's own, so where there is one it names none.
        if self.rule.is_some() {
            return None;
        }
        let (body, tree) = (act.body, on.tree);
        let at = super::body_measured(tree, body, self.stand(on, act).0)?;
        let who = (super::soul_of(tree, body), body);
        let near = |kinds: &[&str], of: Id| {
            let may = |id: Id| {
                id != of
                    && id != act.node
                    && !super::in_anothers_hand(tree, on.bodies, id, body)
                    && replica::who_may::kept_from(tree, id, who).is_none()
                    && self.closed.tells_of(tree, id, Some(body))
            };
            let here = (on.near).get_or_init(|| Here::of(tree, &self.kinds, on.now));
            let (thing, metres) = here.nearest(tree, kinds, at, &may)?;
            let held = super::carried_by(tree, thing, body);
            Some((thing, if held { 0 } else { metres.max(1) }))
        };
        let told = crate::needs::check_near(
            tree,
            on.bodies,
            Entries::of(&self.kinds, &self.closed),
            &self.forms.out,
            body,
            act.node,
            (act.entry, act.form, act.args),
            &near,
            on.now,
        );
        told.err().filter(|t| t.refusal.name == name)
    }

    /// `told` with its way on, when it is one of these refusals and names none.
    pub(super) fn with_a_way(&self, on: On<'_>, act: Act<'_>, told: Told) -> Told {
        if told.next.is_none()
            && let name @ ("field_differs" | "not_enough") = told.refusal.name
        {
            return self.with_a_source(on, act, name).unwrap_or(told);
        }
        if told.next.is_some() || told.refusal.detail.contains(NEXT) {
            return told;
        }
        let (detail, next) = match told.refusal.name {
            "not-permitted" => {
                let (way, next) = self.becomes(on, act);
                (format!("{}{way}", told.refusal.detail), next)
            }
            "arg-missing" => self.left_out(on, act, &told.refusal.detail),
            _ => return told,
        };
        Told {
            refusal: refusal(told.refusal.name, detail),
            next,
            ..told
        }
    }

    /// How the asker becomes the one `act` is for, or whom to ask or wait for when it cannot now.
    fn becomes(&self, on: On<'_>, act: Act<'_>) -> Why {
        let another = || (ANOTHER.to_owned(), None);
        let Some(f) = form_of(act.entry, act.form) else {
            return another();
        };
        match Who::read(f) {
            // Another's part is not the asker's to give up.
            Some(Who::Link(link)) if !sim::forms::gives_up(f, &link) => {
                self.takes_part(on, act, &link)
            }
            Some(Who::Holder) => self.takes_hold(on, act),
            _ => another(),
        }
    }

    /// The act of the thing that gives the asker part `link`.
    fn takes_part(&self, on: On<'_>, act: Act<'_>, link: &str) -> Why {
        let asker = super::soul_of(on.tree, act.body);
        let (ends, seen) =
            sim::forms::part_of(on.tree, &BTreeMap::new(), act.node, act.entry, link, asker);
        let them = match seen && !ends.is_empty() {
            true => "ask them, or wait until they give it up",
            false => "wait until it is free",
        };
        let mut first = None;
        for form in makes_one(act.entry, link) {
            if !on.may_ask() {
                break;
            }
            let none = Args::new();
            let part = Act {
                form,
                args: &none,
                ..act
            };
            match self.can(on, part) {
                Ok((_, Some((needs, sent)))) => {
                    let words = format!(
                        "; {form} makes you that; {needs}{NEXT}{form} with, for example, {sent}"
                    );
                    return (words, None);
                }
                Ok((all, None)) => {
                    let step = self.step(on, part, &all, &[]);
                    return match step {
                        Some(step) => (format!("{NEXT}{form}"), Some(step)),
                        None => (
                            format!("; {form} may make you that{NEXT}look at what it offers now"),
                            None,
                        ),
                    };
                }
                Err(why) => {
                    first.get_or_insert((form, why));
                }
            }
        }
        let most = act
            .entry
            .get("links")
            .and_then(|l| l.get(link)?.get("most"))
            .and_then(|m| match m {
                Json::Int(n) => usize::try_from(*n).ok(),
                _ => None,
            });
        match first {
            Some((_, _)) if seen && most.is_some_and(|m| ends.len() >= m) => {
                (format!("{NEXT}{them}"), None)
            }
            Some((form, why)) => {
                let (why, step) = onward(why, act);
                (format!("; {form} makes you that, but not now: {why}"), step)
            }
            None if seen && !ends.is_empty() => {
                (format!("{NEXT}ask them, or choose another act"), None)
            }
            None => (ANOTHER.to_owned(), None),
        }
    }

    /// The hold of a thing that is for whoever has it in hand, or sits where it is driven from.
    fn takes_hold(&self, on: On<'_>, act: Act<'_>) -> Why {
        let held = super::in_anothers_hand(on.tree, on.bodies, act.node, act.body);
        if held {
            let words = "ask whoever has it in hand to put it down, or wait until they do";
            return (format!("{NEXT}{words}"), None);
        }
        let names = act.entry.get("slots").and_then(Json::obj).unwrap_or(&[]);
        let drive = act.entry.get("vehicle").and_then(|v| str_of(v, "drive"));
        let spot = drive
            .and_then(|d| names.iter().position(|(n, _)| n == d))
            .map(|i| i as u64 + 1);
        if let (Some(drive), Some(spot), Some(b)) = (drive, spot, on.bodies) {
            return if self.forms.seat_taken(&b.slots, act.node, spot, act.body) {
                let words = format!("ask whoever sits in its {drive}, or wait until it is free");
                (format!("{NEXT}{words}"), None)
            } else if let Err(e) = b.slots.boardable(act.node, on.now) {
                (format!("; {}", e.refusal.detail), e.next)
            } else if let Some(e) = b.slots.ground_refused(act.body, act.node, Some(spot)) {
                let (why, step) = onward((e.detail, None), act);
                (format!("; {why}"), step)
            } else {
                (format!("{NEXT}sit in its {drive}"), None)
            };
        }
        let none = Args::new();
        let own = (on.tree.handle(act.body))
            .and_then(|h| on.tree.node(h))
            .and_then(|n| super::entry_in(&self.kinds, on.tree, &n));
        let thing = Args::from([("thing".to_owned(), Arg::Node(act.node))]);
        // The thing's own act that puts it in the hand, else the asker's body's.
        let (take, said) = match (taken_up(act.entry), &own) {
            (Some(form), _) => {
                let args = &none;
                (Act { form, args, ..act }, form.to_owned())
            }
            (None, Some(own)) if form_of(own, PICK_UP).is_some() => {
                let take = Act {
                    node: act.body,
                    entry: own,
                    form: PICK_UP,
                    args: &thing,
                    ..act
                };
                let said = format!("{PICK_UP} {}", show(act.node));
                (take, said)
            }
            _ => return (ANOTHER.to_owned(), None),
        };
        if !on.may_ask() {
            return (ANOTHER.to_owned(), None);
        }
        match self.can(on, take) {
            Ok((_, Some((needs, sent)))) => {
                let words = format!("; {needs}{NEXT}{said} with, for example, {sent}");
                (words, None)
            }
            Ok((all, None)) => {
                let step = self.step(on, take, &all, &["thing"]);
                (format!("{NEXT}{said}"), step)
            }
            Err(why) => {
                let (why, step) = onward(why, act);
                (format!("; {why}"), step)
            }
        }
    }

    /// The step that starts `act`, giving `said` of its arguments `all`, when the rules allow it by what everyone may see.
    fn step(&self, on: On<'_>, act: Act<'_>, all: &Args, said: &[&str]) -> Option<Box<NextStep>> {
        crate::needs::may_start(
            on.tree,
            on.bodies,
            &self.kinds,
            &self.forms.out,
            act.body,
            act.node,
            (act.entry, act.form),
            (all, said),
            on.now,
        )
        .map(Box::new)
    }

    /// [`Self::against`] for an act named as a way on: one that cannot do without an argument it is not given is asked with an
    /// example, and is told with what it takes and the example that was taken, as they are sent.
    fn can(&self, on: On<'_>, act: Act<'_>) -> Result<(Args, Option<(String, String)>), Why> {
        let why = match self.against(on, act) {
            Ok(all) => return Ok((all, None)),
            Err(why) => why,
        };
        if !why.0.starts_with("arg-missing: ") || !on.may_ask() {
            return Err(why);
        }
        let missing = self.missing(on, act, None);
        if missing.is_empty() {
            return Err(why);
        }
        let needs = needs_words(&missing);
        // One behind another act is tried with one example, so what a refusal asks stays bounded.
        let most = if on.deep == 0 { TRIED } else { 1 };
        match self.with_examples(on, act, &missing, most) {
            Ok((all, sent)) => Ok((all, Some((needs, sent)))),
            Err(Some(why)) => Err(why),
            Err(None) => Err((format!("{needs}{NEXT}{}", first_of(&missing)), None)),
        }
    }

    /// `act`'s arguments, those left out as the world would choose them, when it finds nothing against it now: who may,
    /// its places, its needs and its reach, as a start asks them. Else what it would be refused for.
    fn against(&self, on: On<'_>, act: Act<'_>) -> Result<Args, Why> {
        on.asked.set(on.asked.get() + 1);
        let tree = on.tree;
        let said = |t: Told| (t.refusal.detail, t.next);
        let words = |w: &str| Err((w.to_owned(), None));
        let (body_at, node_at) = self.stand(on, act);
        let mut all = act.args.clone();
        skills::form_runner::fill_stated(act.entry, act.form, act.body, &mut all);
        let f = form_of(act.entry, act.form).unwrap_or(&Json::Null);
        let slots = act.entry.get("slots").and_then(Json::obj).unwrap_or(&[]);
        for (key, take) in f.get("takes").and_then(Json::obj).unwrap_or(&[]) {
            if all.contains_key(key) || !reads(f, key) {
                continue;
            }
            let Some(select) = take.get("select") else {
                continue;
            };
            if super::selects_body_slot(f, key) {
                let Some(b) = on.bodies else {
                    return words("no place for it is known");
                };
                let taken = |t: Id, s: u64| self.seat_reserved(b, t, s, act.body, on.now);
                let there = super::other_seat(
                    tree,
                    &self.kinds,
                    on.near,
                    b,
                    (act.entry, f, select),
                    act.node,
                    act.body,
                    key,
                    &taken,
                    on.now,
                );
                let spot = match there {
                    Some(Ok((t, s, _))) => Some(Arg::Slot(t, s)),
                    Some(Err(e)) => return Err(said(e.into())),
                    None => b
                        .slots
                        .free_unless(&b.runner.controller, act.body, act.node, &|s| {
                            taken(act.node, s) || !super::a_choice(take, slots, s)
                        })
                        .and_then(|s| slots.get(usize::try_from(s).ok()?.checked_sub(1)?))
                        .map(|(n, _)| Arg::Name(n.clone())),
                };
                let Some(spot) = spot else {
                    return words("no place for it is free; next: wait until one is");
                };
                all.insert(key.clone(), spot);
            } else if str_of(take, "type") == Some("thing") {
                let at = (body_at, node_at);
                let entries = super::Entries::of(&self.kinds, &self.closed);
                let world = (tree, entries, &self.forms.out[..]);
                let who = (act.node, act.body);
                let arg = (f, key.as_str(), select);
                let found = super::thing_to_use(world, on.near, arg, who, at, on.now, false);
                let Ok(Some(t)) = found else {
                    return words(&format!("it finds no {key} to use"));
                };
                all.insert(key.clone(), Arg::Node(t));
            }
        }
        let form = act.form;
        let nobody = BTreeMap::new();
        let may = self.forms.may_or_linking(
            tree,
            &nobody,
            &|_| None,
            act.body,
            act.node,
            act.entry,
            form,
        );
        if let Err(e) = may {
            // An act for another part in turn: what gives the asker that one.
            let further = e.name == "not-permitted" && !e.detail.contains(NEXT);
            let (way, step) = match further && on.deep < DEEP {
                true => {
                    let on = On {
                        deep: on.deep + 1,
                        ..on
                    };
                    self.becomes(on, Act { args: &all, ..act })
                }
                false => (String::new(), None),
            };
            return Err((format!("{}{way}", e.detail), step));
        }
        // A put that names a place is a set-down, which the form runner binds none of.
        let set_down = crate::setdown::of_form(f, &BTreeMap::new(), &all).is_some();
        let bound = bind_with(act.entry, form, &all)
            .and_then(|_| bind_effects_args(act.entry, form, &all).map(|_| ()));
        if let Err(e) = bound
            && !set_down
        {
            return Err((format!("{}: {}", e.name, e.detail), None));
        }
        let more = on
            .bodies
            .and_then(|b| b.runner.controller.build(act.body))
            .map_or(0, |b| b.size.reach_more_mm() * 1000);
        let back = super::away_back(tree, on.bodies, act.node, on.now);
        crate::needs::check(
            tree,
            on.bodies,
            Entries::of(&self.kinds, &self.closed),
            &self.forms.out,
            act.body,
            act.node,
            act.entry,
            form,
            &all,
            on.now,
        )
        .and_then(|()| {
            crate::needs::hand_reach(
                tree,
                act.entry,
                form,
                &all,
                act.body,
                (body_at, node_at),
                act.node,
                (more, back),
            )
        })
        .map_err(said)?;
        // What its effects would be refused for as they land (#9940).
        if let Some(b) = on.bodies
            && let Ok(steps) = bind_with(act.entry, form, &all)
            && let Ok(effects) = bind_effects_args(act.entry, form, &all)
        {
            let asking = sim::forms::ahead::Asking {
                body: act.body,
                node: act.node,
                actor: Actor::Soul(super::soul_of(tree, act.body)),
                form: (act.entry, form),
                steps: &steps,
                effects: &effects,
            };
            let controller = &b.runner.controller;
            let forms = &self.forms;
            let mut out = on.out.borrow_mut();
            let out = out.get_or_insert_with(|| forms.out.clone());
            if let Some((_, e)) =
                forms.refused_if_asked(out, tree, controller, &self.mint, &asking, on.now)
            {
                return Err((format!("{}: {}", e.name, e.detail), None));
            }
        }
        if let Some(e) = self.no_reach.refusal(tree, act.node, form) {
            return Err((e.detail, None));
        }
        // Last, as at a start, whether a rule of the world's own is against it (#11558).
        let (who, what) = ((act.body, act.node), (act.entry, form, &all));
        match (
            self.ruled_out(tree, on.bodies, who, what, on.now),
            &self.rule,
        ) {
            (Some(_), Some(rule)) => Err((rule.in_the_way(), None)),
            _ => Ok(all),
        }
    }

    /// Where the asker and the thing are now.
    fn stand(&self, on: On<'_>, act: Act<'_>) -> (Option<Vec3>, Option<Vec3>) {
        let pose = on
            .bodies
            .and_then(|b| b.runner.controller.body(act.body))
            .map(|b| b.pose);
        (
            super::body_where(on.tree, &self.kinds, act.body, pose.as_ref(), on.now),
            super::node_where(on.tree, &self.kinds, act.node, on.now),
        )
    }

    /// Every argument `act` left out that it cannot do without, `named` by its refusal first: what each takes.
    fn missing(&self, on: On<'_>, act: Act<'_>, named: Option<&str>) -> Vec<(String, Takes)> {
        let f = form_of(act.entry, act.form);
        let takes = f.and_then(|f| f.get("takes")).and_then(Json::obj);
        let of = |(k, t): &(String, Json)| {
            let out = !act.args.contains_key(k);
            // One the world chooses itself, or that states its value, is asked for only when the refusal names it.
            let asked = named == Some(k.as_str())
                || (replica::rules::must_be_given(Some(t)) && f.is_some_and(|f| reads(f, k)));
            (out && asked).then(|| (k.clone(), self.takes(on, act, k, t)))
        };
        let mut missing: Vec<_> = takes.unwrap_or(&[]).iter().filter_map(of).collect();
        missing.sort_by_key(|(k, _)| named != Some(k.as_str()));
        missing
    }

    /// `act`'s arguments with an example for each of `missing` that the world would take now, and those examples as they
    /// are sent: the first of each of the others, and each of the first one, `most` at most, until one is taken. Else what
    /// stands in the way of the first tried; none when one of them has no example.
    fn with_examples(
        &self,
        on: On<'_>,
        act: Act<'_>,
        missing: &[(String, Takes)],
        most: usize,
    ) -> Result<(Args, String), Option<Why>> {
        let (named, rest) = missing.split_first().ok_or(None)?;
        let rest: Option<Vec<_>> = rest
            .iter()
            .map(|(k, t)| Some((k, t.examples.first()?)))
            .collect();
        let rest = rest.ok_or(None)?;
        let mut first = None;
        for (shown, arg) in named.1.examples.iter().take(most) {
            if !on.may_ask() {
                break;
            }
            let mut all = act.args.clone();
            all.insert(named.0.clone(), arg.clone());
            for (k, (_, a)) in &rest {
                all.insert((*k).clone(), a.clone());
            }
            match self.against(on, Act { args: &all, ..act }) {
                Ok(all) => {
                    let mut sent = format!("{}={shown}", named.0);
                    for (k, (s, _)) in &rest {
                        sent.push_str(&format!(" {k}={s}"));
                    }
                    return Ok((all, sent));
                }
                Err(why) => {
                    first.get_or_insert(why);
                }
            }
        }
        Err(first)
    }

    /// Every argument `act` left out, `named` first: what each takes, and an example the world would take now. When it
    /// would take none, what stands in the way.
    pub(super) fn left_out(&self, on: On<'_>, act: Act<'_>, named: &str) -> Why {
        let missing = self.missing(on, act, Some(named));
        // The refusal may name an argument in its own words already.
        if missing.is_empty() {
            return (named.to_owned(), None);
        }
        let needs = needs_words(&missing);
        let first = match self.with_examples(on, act, &missing, TRIED) {
            Ok((_, sent)) => {
                let words = format!("{needs}{NEXT}ask again with, for example, {sent}");
                return (words, None);
            }
            Err(None) => {
                let look = first_of(&missing);
                return (format!("{needs}{NEXT}{look}, then ask again with it"), None);
            }
            Err(Some(why)) => why,
        };
        let (why, step) = onward(first, act);
        // A refusal that says something is missing names no thing its asker did not give (#9226): asked again with the
        // argument, the act's own refusal says what stands in the way.
        match crate::closed::says_only(&why, std::iter::once(act.body)) {
            true => (format!("{needs}; but now {why}"), step),
            false => (
                format!("{needs}{NEXT}ask again with it to hear what stands in the way now"),
                None,
            ),
        }
    }

    /// What argument `key` of `act` takes, by its entry `take`.
    fn takes(&self, on: On<'_>, act: Act<'_>, key: &str, take: &Json) -> Takes {
        let f = form_of(act.entry, act.form).unwrap_or(&Json::Null);
        // #12050: a place of the thing's own is named only where the thing has it.
        let there = |n: &&str| {
            !super::selects_body_slot(f, key)
                || !super::takes_its_own(take)
                || on.bodies.is_none_or(|b| {
                    super::has_place(on.tree, &self.kinds, &b.slots, (act.node, act.entry), n)
                })
        };
        let of = list(take, "of");
        if !of.is_empty() {
            return Takes::names("", of.iter().filter_map(Json::str).filter(there));
        }
        let one = |sort: &str, shown: String, arg: Arg| Takes {
            sort: sort.to_owned(),
            first: LOOK,
            examples: vec![(shown, arg)],
        };
        match str_of(take, "type") {
            Some("text") => one("words of your own", "hello".into(), Arg::Text(act.node)),
            Some("duration") => {
                let now = on.now;
                one("a time in whole µs", now.to_string(), Arg::Int(now))
            }
            // Of the words, those that name no other thing are the examples.
            Some("placement") => Takes {
                examples: [Word::Here, Word::Middle]
                    .map(|w| (w.name().to_owned(), Arg::Name(w.name().to_owned())))
                    .into(),
                ..Takes::names("", Word::ALL.iter().map(|w| w.name()))
            },
            // The places the kind declares that the form's steps can go by.
            Some(ty @ ("part" | "slot")) => {
                let named = |s| act.entry.get(s).and_then(Json::obj).unwrap_or(&[]);
                let (among, sort): (&[&str], _) = match ty {
                    "part" => (&["areas", "points", "slots"], "a part of it by name"),
                    _ => (
                        &["slots"],
                        "a place, as a thing's id, / and the place's name",
                    ),
                };
                let all = among.iter().copied().flat_map(named);
                let binds = |n: &&str| {
                    let mut args = act.args.clone();
                    args.insert(key.to_owned(), Arg::Name((*n).to_owned()));
                    bind_with(act.entry, act.form, &args)
                        .is_ok_and(|_| bind_effects_args(act.entry, act.form, &args).is_ok())
                };
                Takes::names(
                    sort,
                    all.map(|(n, _)| n.as_str()).filter(binds).filter(there),
                )
            }
            Some("thing") => self.things(on, act, f, key),
            _ => Takes::number(act.entry, f, key),
        }
    }

    /// The things to try as argument `key`: those in the asker's hand when the form needs it there, else the nearest here
    /// that a `here` selector may pick, but one that is another's alone. Each is said by its kind: a refusal that says
    /// something is missing names no thing its asker did not give (#9226).
    fn things(&self, on: On<'_>, act: Act<'_>, f: &Json, key: &str) -> Takes {
        let in_hand = list(f, "needs").iter().any(|n| {
            str_of(n, "need") == Some("held_by_actor")
                && n.get("thing").and_then(|t| str_of(t, "arg")) == Some(key)
        });
        let (sort, within, first, there) = match in_hand {
            true => (
                "the id of a thing in your hand",
                "held",
                "take one in hand",
                "in your hand",
            ),
            false => ("the id of a thing", "here", LOOK, "near you"),
        };
        let select = Json::object([
            ("of", Json::s("things")),
            ("in", Json::s(within)),
            ("anchor", Json::s("me")),
            ("order", Json::s("nearest")),
            ("rank", Json::Int(1)),
        ]);
        let at = self.stand(on, act);
        let (tree, kinds, now) = (on.tree, &*self.kinds, on.now);
        let ranked =
            super::ranked_things_at(tree, kinds, on.near, &select, act.node, act.body, at, now);
        let soul = super::soul_of(tree, act.body);
        let world = (tree, &self.forms.out[..]);
        let shown = |id: Id| {
            let kind = (tree.handle(id))
                .and_then(|h| tree.node(h))
                .map_or("thing".to_owned(), |n| super::entry_of(&n).to_owned());
            format!("<id of the {kind} {there}>")
        };
        let examples = ranked
            .map(|(all, _)| all)
            .unwrap_or_default()
            .into_iter()
            .map(|(_, id)| id)
            .filter(|id| {
                self.closed.sight(world, *id, soul) == InView::Shown
                    && replica::who_may::private_to(tree, *id, soul).is_none()
            })
            .take(TRIED)
            .map(|id| (shown(id), Arg::Node(id)))
            .collect();
        Takes {
            sort: sort.to_owned(),
            first,
            examples,
        }
    }
}

/// What an act needs that it was not given: each of `missing` with what it takes.
fn needs_words(missing: &[(String, Takes)]) -> String {
    let sorts: Vec<String> = missing
        .iter()
        .map(|(k, t)| format!("{k} ({})", t.sort))
        .collect();
    format!("it needs {}", sorts.join(" and "))
}

/// What to do first for the one of `missing` there is nothing to give for.
fn first_of(missing: &[(String, Takes)]) -> &'static str {
    let none = missing.iter().find(|(_, t)| t.examples.is_empty());
    none.map_or(LOOK, |(_, t)| t.first)
}

/// The act of `entry` that puts the thing itself in the actor's hand.
fn taken_up(entry: &Json) -> Option<&str> {
    let forms = entry.get("forms").and_then(Json::obj)?;
    let takes = |f: &Json| {
        str_of(f, "starts") == Some("act")
            && list(f, "effects").iter().any(|e| {
                str_of(e, "change") == Some("reparent")
                    && e.get("what").is_none_or(|w| w.str() == Some("this"))
                    && str_of(e, "into").is_some_and(|i| i.starts_with("actor_hand"))
            })
    };
    forms
        .iter()
        .find(|(_, f)| takes(f))
        .map(|(name, _)| name.as_str())
}

/// What stands in the way of an act that would help the asker of `act`, with its next step. One that is an act of the
/// thing is said only when it comes as a step, which the rules allow the asker now, and is not the refused act itself.
fn onward((why, step): Why, act: Act<'_>) -> Why {
    let Some((said, next)) = why.rsplit_once(NEXT) else {
        return (format!("{why}{ANOTHER}"), None);
    };
    let first = next.split([' ', ',']).next().unwrap_or(next);
    let back = first == act.form || (step.is_none() && form_of(act.entry, first).is_some());
    match back {
        true => (format!("{said}{ANOTHER}"), None),
        false => (why, step),
    }
}
