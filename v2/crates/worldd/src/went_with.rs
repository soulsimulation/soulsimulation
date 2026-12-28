//! What goes with the things that an edit takes away (#11587): all that is in them and on them, at any depth, though the
//! edit names none of it. Its answer says how many and whose, and so does a check's; an undo brings them back.
//!
//! - **Things.** What the world's kinds say is one: a floor, a room, a place or a game in it is none. What the edit takes
//!   away by name itself went by itself.
//! - **Somebody's own** come first, by name with whose each is ([`replica::who_may::ownership`]: marked itself, or in
//!   something that is); the others by kind and number.
//! - What is in a closed container or not for everyone is counted, and neither named nor said to be anybody's.
//! - **As the world is when the edit is made.** It is read on the tree just before that. What was put on or in a thing in
//!   there since the edit was planned goes too, and is said; put into what the edit names itself, it makes the edit stale.

use crate::undo::said::{self, Said};
use replica::edit::{Op, Ref};
use replica::ids::Id;
use replica::intents::{STAYED_MOST, WentWith, answer_detail};
use replica::tree::{Rules, Tree};
use replica::who_may::{Owner, ownership};
use replica::world_model::{plain, show};
use sim::slots::hands::kind_words;
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
mod tests;

/// What a receipt or a check names beside its words when things go with those that the edit takes away.
pub const WENT_WITH: &str = "souls:went-with";
/// The most of somebody's own, and the most kinds of the others, that the words name; the rest is counted.
const NAMED: usize = 3;

/// What goes with the things an edit takes away.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Went {
    /// How many it takes away by name.
    with: usize,
    /// How many go with those.
    things: usize,
    /// Those that are somebody's, the ones marked themselves before those in one: each with its kind and whose it is.
    own: Vec<(Id, String, Owner)>,
    /// How many there are of each kind of the others.
    others: BTreeMap<String, usize>,
    /// How many not everyone may see.
    unseen: usize,
}

/// What goes with the things that `ops` takes away from the world `tree`, whose kinds `rules` holds; `hidden` ones are
/// not for everyone. None where nothing does.
pub fn of(tree: &Tree, rules: &Rules, ops: &[Op], hidden: &dyn Fn(Id) -> bool) -> Option<Went> {
    let named = |op: &Op| match op {
        Op::Remove {
            node: Ref::Node(id),
        } => Some(*id),
        _ => None,
    };
    let named: BTreeSet<Id> = ops.iter().filter_map(named).collect();
    let mut out = Went {
        with: named.len(),
        ..Went::default()
    };
    // A running world's kinds may stand under other hashes than its rules' ([`Rules::plain`]).
    let of_kind = |kind: &str| {
        let by_name = || rules.kinds.get(rules.plain.get(plain(kind))?);
        rules.kinds.get(kind).or_else(by_name)
    };
    let kids = |id: Id| tree.handle(id).and_then(|h| tree.children(h));
    let mut stack: Vec<_> = named.iter().filter_map(|id| kids(*id)).flatten().collect();
    let mut in_own = Vec::new();
    while let Some(h) = stack.pop() {
        let Some(n) = tree.node(*h).filter(|n| !named.contains(&n.id())) else {
            continue;
        };
        stack.extend(tree.children(*h).unwrap_or(&[]));
        let kind = n.kind().as_str();
        if of_kind(kind).is_some_and(|k| k.owner != "thing") {
            continue;
        }
        out.things += 1;
        if hidden(n.id()) {
            out.unseen += 1;
            continue;
        }
        match ownership(tree, n.id()) {
            Some((Some(who), _, marked)) if who != Owner::God => {
                let row = (n.id(), kind_words(kind), who);
                match marked == n.id() {
                    true => out.own.push(row),
                    false => in_own.push(row),
                }
            }
            _ => *out.others.entry(kind_words(kind)).or_default() += 1,
        }
    }
    out.own.sort_by_key(|(id, ..)| *id);
    in_own.sort_by_key(|(id, ..)| *id);
    out.own.extend(in_own);
    (out.things > 0).then_some(out)
}

impl Went {
    /// As an answer carries it.
    fn fact(&self) -> WentWith {
        let souls = self.own.iter().filter_map(|(id, _, who)| match who {
            Owner::Soul(soul) => Some((*id, *soul)),
            _ => None,
        });
        let mut souls: Vec<(Id, Id)> = souls.collect();
        let in_all = souls.len() as u64;
        souls.truncate(STAYED_MOST);
        WentWith {
            things: self.things as u64,
            souls,
            souls_in_all: in_all,
        }
    }

    /// In words, for an edit that is made or, with `check`, would be.
    fn words(&self, check: bool) -> String {
        let it = if self.with == 1 { "it" } else { "them" };
        let went = if check { "would go" } else { "went" };
        let were = match self.things {
            1 => "1 thing that was".to_owned(),
            n => format!("{n} things that were"),
        };
        let mut out = format!("with {it} {went} {were} in or on {it}");
        let whose = |(id, kind, who): &(Id, String, Owner)| {
            let (id, whose) = (show(*id), who.words());
            format!("the {kind} {id} ({whose})")
        };
        if !self.own.is_empty() {
            let own = listed(self.own.iter().map(|o| (1, whose(o))));
            out += &format!(", {} of them somebody's own: {own}", self.own.len());
        }
        let mut others: Vec<(usize, &String)> = self.others.iter().map(|(k, n)| (*n, k)).collect();
        others.sort_by_key(|(n, kind)| (std::cmp::Reverse(*n), *kind));
        let others = others.into_iter().map(|(n, k)| (n, format!("{k} ({n})")));
        let others = listed(others);
        if !others.is_empty() {
            let rest = if self.own.is_empty() { ": " } else { "; and " };
            out += &format!("{rest}{others}");
        }
        if self.unseen > 0 {
            out += &format!("; {} of them not everyone may see", self.unseen);
        }
        out + "; next: an undo brings all of it back"
    }
}

/// The first [`NAMED`] of `all`, each so many things in words, and how many more there are.
fn listed(all: impl Iterator<Item = (usize, String)>) -> String {
    let (mut words, mut more) = (Vec::new(), 0);
    for (n, what) in all {
        match words.len() < NAMED {
            true => words.push(what),
            false => more += n,
        }
    }
    if more > 0 {
        words.push(format!("{more} more"));
    }
    match (words.pop(), words.is_empty()) {
        (None, _) => String::new(),
        (Some(last), true) => last,
        (Some(last), false) => format!("{} and {last}", words.join(", ")),
    }
}

/// What is `said` already of an edit that is made (or, with `check`, would be), and beside it what went with the things
/// it takes away.
pub fn and(said: Option<Said>, went: Option<Went>, check: bool) -> Option<Said> {
    let Some(went) = went else { return said };
    let mut all = said::and(said, Some((WENT_WITH, went.words(check))))?;
    all.words = answer_detail(&all.words).unwrap_or(all.words);
    all.went = Some(went.fact());
    Some(all)
}
