//! What an undo or a redo left as it is, as its receipt says it (`replica::intents::Answer::ReceiptLeft`): which thing,
//! which fact of it, and who or what changed that since, in words for a person and beside them as facts for an agent. A
//! client that knows neither still reads that the rest is taken back.

use replica::edit::claims::{F_CLAIMS, F_DISTRICTS};
use replica::effects::Actor;
use replica::encode::{Name, Value};
use replica::ids::Id;
use replica::intents::{STAYED_MOST, Stayed, answer_detail};
use replica::kinds::defined;
use replica::rules::json::Value as Json;
use replica::sky;
use replica::tree::{F_BORROWS, Tree};
use replica::who_may::{F_ACCESS, F_OWNER};
use replica::world_model::{Audience, named, plain, show};
use sim::edit::undo::{Fact, Reversed, Stays, Why};
use sim::slots::hands::kind_words;
use std::collections::BTreeSet;

/// What a receipt names beside its words: a creator's weather that has ended by itself (#9771), and what somebody has
/// changed since.
pub const WEATHER: &str = "souls:weather";
pub const WEATHER_WORDS: &str =
    "the weather this edit set has ended since, so the weather of now stays";
pub const CHANGED: &str = "souls:changed-since";

/// How many of the facts left the words name; the rest are counted.
const NAMED_MOST: usize = 3;

/// What a receipt says of what was left.
pub struct Said {
    pub left: Vec<Name>,
    pub words: String,
    pub stays: Vec<Stayed>,
}

fn name(n: &str) -> Name {
    Name::new(n).expect("a constant name")
}

/// What `r` left as it is, on the `tree` after it, whose kinds' entries are `entries`; none when it left nothing.
pub fn said(tree: &Tree, entries: &Json, r: &Reversed) -> Option<Said> {
    let mut out = Said {
        left: Vec::new(),
        words: String::new(),
        stays: Vec::new(),
    };
    if r.weather_stays {
        out.left.push(name(WEATHER));
        out.words.push_str(WEATHER_WORDS);
    }
    if r.stays.is_empty() {
        return r.weather_stays.then_some(out);
    }
    out.left.push(name(CHANGED));
    let first = r.stays.iter().take(NAMED_MOST);
    let first: Vec<String> = first.map(|s| words(tree, entries, s)).collect();
    let more = match r.stays.len() - first.len() {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    let rest = match r.part.effects.is_empty() {
        true => "nothing else was to be taken back",
        false => "the rest is taken back",
    };
    let by_hand = |s: &Stays| !matches!(s.why, Why::Gone | Why::Nowhere);
    let next = match r.stays.iter().any(by_hand) {
        true => "; next: change by hand what should be otherwise",
        false => "",
    };
    let sep = if out.words.is_empty() { "" } else { "; " };
    let all = format!(
        "{}{sep}left as it is now: {}{more}; {rest}{next}",
        out.words,
        first.join("; ")
    );
    out.words = answer_detail(&all).unwrap_or(all);
    let facts = r.stays.iter().take(STAYED_MOST);
    out.stays = facts.map(|s| fact(tree, s)).collect();
    Some(out)
}

/// The body everyone may see of the Soul that is `actor`.
fn seen(tree: &Tree, actor: Actor) -> Result<Id, Option<Id>> {
    let Actor::Soul(soul) = actor else {
        return Err(None);
    };
    let mut links = tree.links_at(soul).iter();
    let body = links.find(|e| plain(tree.ty(e).as_str()) == "souls:body-of");
    let body = body.map_or(soul, |e| e.other);
    let node = tree.handle(body).and_then(|h| tree.node(h));
    match node.is_some_and(|n| n.audience() == Audience::Everyone) {
        true => Ok(body),
        false => Err(Some(body)),
    }
}

fn fact(tree: &Tree, s: &Stays) -> Stayed {
    let (fact, field) = match s.fact {
        Fact::Place => ("place", None),
        Fact::Field(n) => ("field", Some(n)),
        Fact::There => ("there", None),
        Fact::Join => ("join", None),
    };
    let (why, other) = match s.why {
        Why::Changed(by) => ("changed", by.and_then(|a| seen(tree, a).ok())),
        Why::Holds(what) => ("holds", Some(what)),
        Why::InUse => ("in-use", None),
        Why::Gone => ("gone", None),
        Why::Nowhere => ("nowhere", None),
        Why::With(what) => ("with", Some(what)),
    };
    Stayed {
        thing: s.thing,
        fact: name(fact),
        field,
        why: name(why),
        other,
    }
}

/// `thing` as a person reads it: its kind and its short id.
fn the(tree: &Tree, thing: Id, kind: Option<&Name>) -> String {
    let node = tree.handle(thing).and_then(|h| tree.node(h));
    if node.as_ref().is_some_and(|n| n.parent().is_none()) {
        return "the world".to_owned();
    }
    let kind = kind.cloned().or_else(|| node.map(|n| n.kind().clone()));
    let kind = kind.map(|k| kind_words(k.as_str())).unwrap_or_default();
    match kind.is_empty() {
        true => show(thing),
        false => format!("the {kind} {}", show(thing)),
    }
}

fn words(tree: &Tree, entries: &Json, s: &Stays) -> String {
    let thing = the(tree, s.thing, Some(&s.kind));
    let what = match s.fact {
        Fact::Place => format!("{thing}'s place"),
        Fact::Field(n) => format!("{thing}'s {}", field_words(tree, entries, s, n)),
        Fact::There => thing,
        Fact::Join => format!("{thing}'s join"),
    };
    match s.why {
        Why::Changed(None) => format!("{what}, changed since"),
        Why::Changed(Some(Actor::Soul(soul))) => {
            let body = seen(tree, Actor::Soul(soul)).unwrap_or_else(|id| id.unwrap_or(soul));
            let who = named(tree, &BTreeSet::from([body]));
            format!("{what}, changed since by {who}")
        }
        Why::Changed(Some(_)) => format!("{what}, changed since by the world"),
        Why::Holds(other) => format!("{what}, which holds {} since", the(tree, other, None)),
        Why::InUse => format!("{what}, which things are still of"),
        Why::Gone => format!("{what}, which is gone"),
        Why::Nowhere if s.fact == Fact::Join => format!("{what}, whose other end is gone"),
        Why::Nowhere => format!("{what}, whose place is gone"),
        Why::With(other) => format!("{what}, which goes with {}", the(tree, other, None)),
    }
}

/// A field as a person reads it: a state by the name the thing's entry gives it, else what the engine keeps there.
fn field_words(tree: &Tree, entries: &Json, s: &Stays, field: u64) -> String {
    let node = tree.handle(s.thing).and_then(|h| tree.node(h));
    let borrowed = node.and_then(|n| match n.fields().get(&F_BORROWS) {
        Some(Value::Text(t)) => entries.get(plain(t.as_str())).cloned(),
        _ => None,
    });
    let entry = borrowed
        .or_else(|| entries.get(plain(s.kind.as_str())).cloned())
        .or_else(|| defined::entry_named(tree, s.kind.as_str()));
    let state = entry.as_ref().and_then(|e| e.get("state")?.obj());
    let state = state.unwrap_or(&[]).iter();
    let numbered =
        |f: &Json| matches!(f.get("n"), Some(Json::Int(n)) if u64::try_from(*n) == Ok(field));
    if let Some((named, _)) = state.into_iter().find(|(_, f)| numbered(f)) {
        return named.replace('_', " ");
    }
    match field {
        4 => "name".to_owned(),
        101 => "other names".to_owned(),
        106 => "description".to_owned(),
        109 => "uses".to_owned(),
        F_BORROWS => "use".to_owned(),
        replica::tint::F_TINT => "colour".to_owned(),
        F_OWNER | F_ACCESS => "owner and who may use it".to_owned(),
        F_CLAIMS | F_DISTRICTS => "claims".to_owned(),
        sky::F_WEATHER_UNTIL => "weather".to_owned(),
        f if (sky::F_WEATHER..=sky::F_WEATHER_NEXT).contains(&f) => "weather".to_owned(),
        f => format!("field {f}"),
    }
}
