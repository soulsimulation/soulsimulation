//! What an undo or a redo left as it is, as its receipt says it (`replica::intents::Answer::ReceiptLeft`): which thing,
//! which fact of it, and who or what changed that since, in words for a person and beside them as facts for an agent. A
//! client that knows neither still reads that the rest is taken back. What is in a closed container, or is not for
//! everyone, is counted and not named, nor is who was at it: a creator hears of it no more than anybody else.

use super::aside::metres;
use replica::edit::claims::{F_CLAIMS, F_DISTRICTS};
use replica::effects::Actor;
use replica::encode::{Name, Value};
use replica::ids::Id;
use replica::intents::{NextStep, STAYED_MOST, Stayed, WentWith, answer_detail};
use replica::kinds::defined;
use replica::rules::json::Value as Json;
use replica::sky;
use replica::tree::{F_BORROWS, Tree};
use replica::who_may::{F_ACCESS, F_OWNER};
use replica::world_model::{Audience, named, plain, show};
use sim::edit::undo::{Aside, Fact, Made, Reversed, Stays, Why};
use sim::ground::scene::F_TILES;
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
/// What went behind another on its line, and does no more: that has gone on.
pub const GONE_ON: &str = "souls:gone-on";

/// And what the world has no way back from.
pub const NO_UNDO: &str = "souls:no-undo";
/// And what was in motion when it was taken away, and is back at rest.
pub const AT_REST: &str = "souls:at-rest";

/// And that the edit was an operator's of the site, or for an operator the creator's ([`whose`]).
pub const OPERATORS_EDIT: &str = "souls:operators-edit";
pub const CREATORS_EDIT: &str = "souls:creators-edit";

/// How to go on where the next one was not turned, for a newer edit of another side holds it ([`Reversed::stands`]).
const STILL_STANDS: &str =
    "; next: that edit still stands and is the newest of your own: name an older one to go past it";
const STILL_UNDONE: &str =
    "; next: that edit is still undone and is the next of your own: name another to go past it";

/// How many of the facts left the words name; the rest are counted.
const NAMED_MOST: usize = 3;

/// What a receipt says of what was left, of what went with the things an edit took away ([`crate::went_with`]), and what
/// can be sent next.
pub struct Said {
    pub left: Vec<Name>,
    pub words: String,
    pub stays: Vec<Stayed>,
    pub went: Option<WentWith>,
    pub next: Option<NextStep>,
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

/// Whose edit `asker` turned, and how long before `now` it was made, when it was not one of the asker's own side: an
/// operator of the site edits beside the world's creator, and neither is left to take the other's for its own.
pub fn whose(
    made: &Made,
    asker: Actor,
    now: replica::time::Micros,
) -> Option<(&'static str, String)> {
    let by = made.by?;
    let (n, who) = match (replica::operator::is(by), replica::operator::acts(asker)) {
        (true, _) if asker != Actor::Creator(by) => (OPERATORS_EDIT, "an operator of this site"),
        (false, true) => (CREATORS_EDIT, "this world's creator"),
        _ => return None,
    };
    let minutes = now.saturating_sub(made.at).max(0) / 60_000_000;
    let ago = match (minutes, minutes / 60, minutes / 1_440) {
        (0, ..) => "less than a minute".to_owned(),
        (1, ..) => "1 minute".to_owned(),
        (n, 0, _) => format!("{n} minutes"),
        (_, 1, _) => "1 hour".to_owned(),
        (_, n, 0) => format!("{n} hours"),
        (_, _, 1) => "1 day".to_owned(),
        (_, _, n) => format!("{n} days"),
    };
    Some((n, format!("{who} made that edit, {ago} before")))
}

/// What is `said` already, and beside it `more`, a name and its words.
pub fn and(said: Option<Said>, more: Option<(&'static str, String)>) -> Option<Said> {
    let Some((n, words)) = more else { return said };
    let Some(mut all) = said else {
        return Some(Said {
            left: vec![name(n)],
            words,
            stays: Vec::new(),
            went: None,
            next: None,
        });
    };
    all.left.push(name(n));
    all.words = format!("{}. {words}", all.words);
    Some(all)
}

/// Whether a node is one that what goes to everyone does not name.
pub type Hidden<'a> = &'a dyn Fn(&Tree, Id) -> bool;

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
        went: None,
        next: None,
    };
    if r.weather_stays {
        out.left.push(name(WEATHER));
        out.words.push_str(WEATHER_WORDS);
    }
    // One that is gone is told of as it was when the edit was made.
    let hidden: Hidden<'_> = &|tree, id| r.unshown.contains(&id) || hidden(tree, id);
    if !r.beside.is_empty() {
        out.left.push(name(BESIDE));
        let shown = r.beside.iter().filter(|(thing, _)| !hidden(tree, **thing));
        let shown: Vec<(&Id, &Aside)> = shown.collect();
        let more = r.beside.len() - shown.len().min(1);
        out.adds(&beside(tree, hidden, shown.first().copied(), more));
        let facts = shown.into_iter().take(STAYED_MOST);
        let facts = facts.map(|(thing, a)| Stayed {
            thing: *thing,
            fact: name("place"),
            field: None,
            why: name("beside"),
            other: Some(a.by).filter(|by| !hidden(tree, *by)),
        });
        out.stays = facts.collect();
    }
    if !r.stopped.is_empty() {
        out.left.push(name(AT_REST));
        let shown = r.stopped.iter().filter(|thing| !hidden(tree, **thing));
        let shown: Vec<&Id> = shown.collect();
        let first = shown.first().map(|thing| the(tree, **thing, None));
        let first = first.unwrap_or_else(|| "one that is not for everyone".to_owned());
        let more = match r.stopped.len() - 1 {
            0 => String::new(),
            n => format!(" (and {n} more)"),
        };
        out.adds(&format!(
            "{first} was in motion and is back at rest, where it was{more}"
        ));
        let facts = shown.into_iter().take(STAYED_MOST - out.stays.len());
        let facts = facts.map(|thing| Stayed {
            thing: *thing,
            fact: name("place"),
            field: None,
            why: name("stopped"),
            other: None,
        });
        out.stays.extend(facts);
    }
    if r.stays.is_empty() {
        return (!out.left.is_empty()).then_some(out);
    }
    let (kept, shown): (Vec<&Stays>, Vec<&Stays>) =
        r.stays.iter().partition(|s| hidden(tree, s.thing));
    let of = |which: &dyn Fn(Why) -> bool| -> Vec<_> {
        shown.iter().copied().filter(|s| which(s.why)).collect()
    };
    let went = of(&|why| matches!(why, Why::GoneOn(_)));
    let never = of(&|why| why == Why::Never);
    let changed = of(&|why| !matches!(why, Why::GoneOn(_) | Why::Never));
    let rest = match (r.part.effects.is_empty(), redo) {
        (true, false) => "nothing is taken back",
        (false, false) => "the rest is taken back",
        (true, true) => "nothing is done again",
        (false, true) => "the rest is done again",
    };
    // What is only back by itself is taken back like the rest.
    let mut says: Vec<String> = Vec::new();
    if r.stays.iter().any(|s| !back_alone(s)) {
        says.push(rest.to_owned());
    }
    // What to do comes before the names, which are cut first where they are long.
    if !went.is_empty() {
        out.left.push(name(GONE_ON));
        let first = went.iter().take(NAMED_MOST);
        says.extend(first.map(|s| gone_on(tree, hidden, s)));
        says.extend((went.len() > NAMED_MOST).then(|| format!("{} so in all", went.len())));
    }
    let kept_never = kept.iter().filter(|s| s.why == Why::Never).count();
    for (what, named, all, kept) in [
        (
            CHANGED,
            "what was changed since stays",
            &changed,
            kept.len() - kept_never,
        ),
        (NO_UNDO, "what has no undo stays", &never, kept_never),
    ] {
        if all.is_empty() && kept == 0 {
            continue;
        }
        out.left.push(name(what));
        let first = all.iter().take(NAMED_MOST);
        let mut first: Vec<String> = first.map(|s| words(tree, entries, hidden, s)).collect();
        first.extend(match kept {
            0 => None,
            1 => Some("one that is not for everyone".to_owned()),
            n => Some(format!("{n} that are not for everyone")),
        });
        // The count comes before the names.
        let many = match all.len() + kept {
            n if n > NAMED_MOST => format!(" ({n})"),
            _ => String::new(),
        };
        says.push(format!("{named}{many}: {}", first.join("; ")));
    }
    let by_hand = |s: &&Stays| !matches!(s.why, Why::Gone | Why::Nowhere);
    let first_is_gone =
        |s: &&Stays| matches!(s.why, Why::GoneOn(first) if tree.handle(first).is_none());
    let next = match (went.is_empty(), changed.iter().chain(&never).any(by_hand)) {
        _ if r.stands && redo => STILL_UNDONE,
        _ if r.stands => STILL_STANDS,
        (false, _) if went.iter().all(first_is_gone) => "; next: put it behind another at a stop",
        (false, _) => "; next: put it behind the other at a stop",
        (true, true) => "; next: change by hand what should be otherwise",
        (true, false) => "",
    };
    out.adds(&format!("{}{next}", says.join("; ")));
    let facts = shown.iter().take(STAYED_MOST - out.stays.len());
    out.stays.extend(facts.map(|s| fact(tree, hidden, s)));
    Some(out)
}

/// Which `thing` stands beside its place, how far, where in what it is in and for what, and how many `more` do; none that
/// may be named: how many.
fn beside(tree: &Tree, hidden: Hidden<'_>, thing: Option<(&Id, &Aside)>, more: usize) -> String {
    let Some((thing, a)) = thing else {
        return match more {
            1 => "one that is not for everyone stands beside its place".to_owned(),
            n => format!("{n} that are not for everyone stand beside their places"),
        };
    };
    let by = match hidden(tree, a.by) {
        true => "something".to_owned(),
        false => the(tree, a.by, None),
    };
    let more = match more {
        0 => String::new(),
        n => format!(" (and {n} more beside theirs)"),
    };
    let [x, up, z] = [a.at.x, a.at.y - a.from.y, a.at.z].map(|v| v as f64 / 1e6);
    let height = match up {
        up if up.abs() < 0.01 => String::new(),
        up if up < 0.0 => format!(" and {:.2} m lower", -up),
        up => format!(" and {up:.2} m higher"),
    };
    // What its place is counted from, as an edit that puts it somewhere names it.
    let on = tree.handle(*thing).and_then(|h| tree.node(h)?.parent());
    let on = match on {
        Some(on) if !hidden(tree, on) => the(tree, on, None),
        _ => "what it is in".to_owned(),
    };
    format!(
        "{} is {:.1} m beside its place{height}, at ({x:.2}, {z:.2}) in the frame of {on}: {by} stands there by \
         now{more}",
        the(tree, *thing, None),
        metres(a.from, a.at)
    )
}

/// Whether `s` is a thing that is back, but by itself.
fn back_alone(s: &Stays) -> bool {
    s.fact == Fact::There && matches!(s.why, Why::GoneOn(_))
}

/// What is said of a thing that went behind another on its line, which has gone on.
fn gone_on(tree: &Tree, hidden: Hidden<'_>, s: &Stays) -> String {
    let thing = the(tree, s.thing, Some(&s.kind));
    let there = |id: &Id| tree.handle(*id).is_some();
    let first = match s.why {
        Why::GoneOn(first) => Some(first).filter(there),
        _ => None,
    };
    let gone_on = first.map(|first| match hidden(tree, first) {
        true => "what it went behind has gone on".to_owned(),
        false => format!("{} it went behind has gone on", the(tree, first, None)),
    });
    match (back_alone(s), gone_on) {
        (true, Some(on)) => {
            format!("{thing} is back by itself: {on}, and stops before it when it comes round")
        }
        (false, Some(on)) => format!("{thing} stays where it is: {on}"),
        (true, None) => format!("{thing} is back by itself: what it went behind is gone"),
        (false, None) => format!("{thing} stays where it is: what it went behind is gone"),
    }
}

/// The body everyone may see of the Soul that is `actor`.
fn seen(tree: &Tree, actor: Actor) -> Option<Id> {
    let Actor::Soul(soul) = actor else {
        return None;
    };
    let mut links = tree.links_at(soul).iter();
    let body = links.find(|e| plain(tree.ty(e).as_str()) == "souls:body-of");
    let body = body.map_or(soul, |e| e.other);
    let node = tree.handle(body).and_then(|h| tree.node(h));
    node.filter(|n| n.audience() == Audience::Everyone)
        .map(|_| body)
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
            let by = by.and_then(|a| seen(tree, a));
            ("changed", by.filter(|body| !hidden(tree, *body)))
        }
        Why::Edited => ("changed", None),
        Why::Holds(what) => ("holds", Some(what).filter(|what| !hidden(tree, *what))),
        Why::InUse => ("in-use", None),
        Why::Gone => ("gone", None),
        Why::Nowhere => ("nowhere", None),
        Why::With(what) => ("with", Some(what).filter(|what| !hidden(tree, *what))),
        Why::GoneOn(first) => ("gone-on", Some(first).filter(|id| !hidden(tree, *id))),
        Why::Behind(first) => ("behind", Some(first).filter(|id| !hidden(tree, *id))),
        Why::Taken(by) => ("taken", by.filter(|by| !hidden(tree, *by))),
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
pub(super) fn the(tree: &Tree, thing: Id, kind: Option<&Name>) -> String {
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

/// Whether `thing` is ground: it has tiles.
fn is_ground(tree: &Tree, thing: Id) -> bool {
    let node = tree.handle(thing).and_then(|h| tree.node(h));
    node.is_some_and(|n| n.fields().contains_key(&F_TILES))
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
        Why::Changed(Some(by @ Actor::Soul(_))) => match seen(tree, by) {
            Some(body) if !hidden(tree, body) => {
                format!("by {}", named(tree, &BTreeSet::from([body])))
            }
            _ => "by someone".to_owned(),
        },
        Why::Changed(Some(_)) => "by the world".to_owned(),
        Why::Changed(None) | Why::Edited | Why::Never => return what,
        Why::Holds(other) if hidden(tree, other) => {
            "somebody put something in it or on it".to_owned()
        }
        Why::Holds(other) => format!("it holds {}", the(tree, other, None)),
        Why::InUse => "things are still of it".to_owned(),
        Why::Gone => "it is gone".to_owned(),
        Why::Nowhere if s.fact == Fact::Join => "its other end is gone".to_owned(),
        Why::Nowhere if s.fact == Fact::Field(defined::F_SHOWN_AS) => {
            "the kind it was shown as is gone".to_owned()
        }
        Why::Nowhere => "what it was in is gone".to_owned(),
        Why::With(other) if other == s.thing => "it goes with what stays of it".to_owned(),
        Why::With(other) if hidden(tree, other) => "it goes with something that stays".to_owned(),
        // The spot it would go back to is in ground that is another by now, or in the air over it.
        Why::With(other) if is_ground(tree, other) && tree.handle(s.thing).is_none() => {
            "not back: the ground there was shaped since".to_owned()
        }
        Why::With(other) if is_ground(tree, other) => {
            "the ground there stays as it is by now".to_owned()
        }
        Why::With(other) => format!("it goes with {}", the(tree, other, None)),
        Why::Behind(other) if hidden(tree, other) => "it goes behind another again".to_owned(),
        Why::Behind(other) => format!("it goes behind {} again", the(tree, other, None)),
        Why::Taken(by) => {
            let by = match by {
                Some(by) if !hidden(tree, by) => {
                    format!("{} stands there by now", the(tree, by, None))
                }
                Some(_) => "something stands there by now".to_owned(),
                None => "too much stands there by now".to_owned(),
            };
            match s.fact {
                Fact::There => format!("not back: {by}"),
                _ => by,
            }
        }
        Why::GoneOn(_) => return gone_on(tree, hidden, s),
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
        replica::weathered::F_WORN => "how worn and overgrown it is".to_owned(),
        defined::F_SHOWN_AS => "look".to_owned(),
        replica::mood::F_MOOD => "sky, light and haze".to_owned(),
        replica::mood::F_GROUND_COLOURS => "ground's colours".to_owned(),
        replica::road::F_ROAD => "how it is driven".to_owned(),
        F_OWNER | F_ACCESS => "owner and who may use it".to_owned(),
        F_CLAIMS | F_DISTRICTS => "claims".to_owned(),
        f if sim::ground::shapes(f) => "shape".to_owned(),
        sky::F_WEATHER_UNTIL | replica::mood::F_FOG => "weather".to_owned(),
        f if (sky::F_WEATHER..=sky::F_WEATHER_NEXT).contains(&f) => "weather".to_owned(),
        f => format!("field {f}"),
    }
}
