//! What an undo or a redo left as it is, as its receipt says it (`replica::intents::Answer::ReceiptLeft`): which thing,
//! which fact of it, and who or what changed that since, in words for a person and beside them as facts for an agent. A
//! client that knows neither still reads that the rest is taken back. What is in a closed container, or is not for
//! everyone, is not named, nor is who was at it: a creator hears of it no more than anybody else.

use super::aside::metres;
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

#[cfg(test)]
mod tests;

/// What a receipt names beside its words: a creator's weather that has ended by itself (#9771), and what somebody has
/// changed since.
pub const WEATHER: &str = "souls:weather";
pub const WEATHER_WORDS: &str =
    "the weather this edit set has ended since, so the weather of now stays";
pub const CHANGED: &str = "souls:changed-since";
/// And what stands beside its place, for something else stands there by now.
pub const BESIDE: &str = "souls:put-beside";

/// And what the world has no way back from.
pub const NO_UNDO: &str = "souls:no-undo";
/// And what was in motion when it was taken away, and is back at rest.
pub const AT_REST: &str = "souls:at-rest";

/// How many of the facts left the words name; the rest are counted.
const NAMED_MOST: usize = 3;

/// What a receipt says of what was left.
pub struct Said {
    pub left: Vec<Name>,
    pub words: String,
    pub stays: Vec<Stayed>,
}

impl Said {
    /// `more` after the words so far, as much of it as an answer holds.
    fn adds(&mut self, more: &str) {
        let sep = if self.words.is_empty() { "" } else { "; " };
        let all = format!("{}{sep}{more}", self.words);
        self.words = answer_detail(&all).unwrap_or(all);
    }
}

fn name(n: &str) -> Name {
    Name::new(n).expect("a constant name")
}

/// Whether a node is one that what goes to everyone does not name.
type Hidden<'a> = &'a dyn Fn(&Tree, Id) -> bool;

/// What `r` left as it is, on the `tree` after it, whose kinds' entries are `entries`; none when it left nothing.
/// `redo` when it did again what an undo took back.
pub fn said(
    tree: &Tree,
    entries: &Json,
    hidden: Hidden<'_>,
    r: &Reversed,
    redo: bool,
) -> Option<Said> {
    let mut out = Said {
        left: Vec::new(),
        words: String::new(),
        stays: Vec::new(),
    };
    if r.weather_stays {
        out.left.push(name(WEATHER));
        out.words.push_str(WEATHER_WORDS);
    }
    if !r.beside.is_empty() {
        out.left.push(name(BESIDE));
        out.adds(&beside(tree, hidden, r));
        let facts = r.beside.iter().take(STAYED_MOST);
        let facts = facts.map(|(thing, a)| Stayed {
            thing: *thing,
            fact: name("place"),
            field: None,
            why: name("taken"),
            other: Some(a.by).filter(|by| !hidden(tree, *by)),
        });
        out.stays = facts.collect();
    }
    if let Some(thing) = r.stopped.first() {
        out.left.push(name(AT_REST));
        let more = match r.stopped.len() - 1 {
            0 => String::new(),
            n => format!(" (and {n} more)"),
        };
        let says = format!(
            "{} was in motion and is back at rest, where it was{more}",
            the(tree, *thing, None)
        );
        out.adds(&says);
        let room = STAYED_MOST - out.stays.len();
        out.stays
            .extend(r.stopped.iter().take(room).map(|thing| Stayed {
                thing: *thing,
                fact: name("place"),
                field: None,
                why: name("stopped"),
                other: None,
            }));
    }
    if r.stays.is_empty() {
        return (!out.left.is_empty()).then_some(out);
    }
    let (never, changed): (Vec<&Stays>, Vec<&Stays>) =
        r.stays.iter().partition(|s| s.why == Why::Never);
    let mut says = match (r.part.effects.is_empty(), redo) {
        (true, false) => "nothing is taken back",
        (false, false) => "the rest is taken back",
        (true, true) => "nothing is done again",
        (false, true) => "the rest is done again",
    }
    .to_owned();
    for (what, named, all) in [
        (CHANGED, "what was changed since stays", &changed),
        (NO_UNDO, "what has no undo stays", &never),
    ] {
        if all.is_empty() {
            continue;
        }
        out.left.push(name(what));
        let first = all.iter().take(NAMED_MOST);
        let first: Vec<String> = first.map(|s| words(tree, entries, hidden, s)).collect();
        // The count comes before the names, which are cut first where they are long.
        let many = match all.len() {
            n if n > NAMED_MOST => format!(" ({n})"),
            _ => String::new(),
        };
        says = format!("{says}; {named}{many}: {}", first.join("; "));
    }
    let by_hand = |s: &Stays| !matches!(s.why, Why::Gone | Why::Nowhere);
    if r.stays.iter().any(by_hand) {
        says.push_str("; next: change by hand what should be otherwise");
    }
    out.adds(&says);
    let room = STAYED_MOST - out.stays.len();
    out.stays
        .extend(r.stays.iter().take(room).map(|s| fact(tree, hidden, s)));
    Some(out)
}

/// Which things stand beside their place, how far and for what: the first named, the rest counted.
fn beside(tree: &Tree, hidden: Hidden<'_>, r: &Reversed) -> String {
    let Some((thing, a)) = r.beside.first_key_value() else {
        return String::new();
    };
    let by = match hidden(tree, a.by) {
        true => "something".to_owned(),
        false => the(tree, a.by, None),
    };
    let more = match r.beside.len() - 1 {
        0 => String::new(),
        n => format!(" (and {n} more beside theirs)"),
    };
    let [x, z] = [a.at.x, a.at.z].map(|v| v as f64 / 1e6);
    format!(
        "{} is {:.1} m beside its place, at ({x:.2}, {z:.2}), where nothing is in its way: {by} stands there by now{more}",
        the(tree, *thing, None),
        metres(a.from, a.at)
    )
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

fn fact(tree: &Tree, hidden: Hidden<'_>, s: &Stays) -> Stayed {
    let (fact, field) = match s.fact {
        Fact::Place => ("place", None),
        Fact::Field(n) => ("field", Some(n)),
        Fact::There => ("there", None),
        Fact::Join => ("join", None),
    };
    let (why, other) = match s.why {
        Why::Changed(by) => {
            let by = by.filter(|_| !hidden(tree, s.thing));
            ("changed", by.and_then(|a| seen(tree, a).ok()))
        }
        Why::Holds(what) => ("holds", Some(what).filter(|what| !hidden(tree, *what))),
        Why::InUse => ("in-use", None),
        Why::Gone => ("gone", None),
        Why::Nowhere => ("nowhere", None),
        Why::With(what) => ("with", Some(what)),
        Why::Never => ("no-undo", None),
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

fn words(tree: &Tree, entries: &Json, hidden: Hidden<'_>, s: &Stays) -> String {
    let thing = the(tree, s.thing, Some(&s.kind));
    let what = match s.fact {
        Fact::Place => format!("{thing}'s place"),
        Fact::Field(n) => format!("{thing}'s {}", field_words(tree, entries, s, n)),
        Fact::There => thing,
        Fact::Join => format!("{thing}'s join"),
    };
    let why = match s.why {
        Why::Changed(Some(by)) if !hidden(tree, s.thing) => match by {
            Actor::Soul(soul) => {
                let body = seen(tree, by).unwrap_or_else(|id| id.unwrap_or(soul));
                format!("by {}", named(tree, &BTreeSet::from([body])))
            }
            _ => "by the world".to_owned(),
        },
        Why::Changed(_) | Why::Never => return what,
        Why::Holds(other) if hidden(tree, other) => "somebody put something in it".to_owned(),
        Why::Holds(other) => format!("it holds {}", the(tree, other, None)),
        Why::InUse => "things are still of it".to_owned(),
        Why::Gone => "it is gone".to_owned(),
        Why::Nowhere if s.fact == Fact::Join => "its other end is gone".to_owned(),
        Why::Nowhere => "what it was in is gone".to_owned(),
        Why::With(other) => format!("it goes with {}", the(tree, other, None)),
    };
    format!("{what} ({why})")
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
