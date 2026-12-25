//! What a kind keeps from view, kept with the world: `entries.shown` in its folder has the rule of every kind the world
//! has had, as its entry writes it (its `closed` section, and its state fields that are not everyone's; nothing for a
//! kind that keeps nothing). So what was hidden stays hidden.
//!
//! - Each start writes the rules of the entries it reads over those that are there, and leaves the others. A kind that
//!   has no entry in a set read whole keeps nothing, and is written so.
//! - A kind with no entry goes by the rule kept for it. With none kept, in a start whose set is not whole ([`Lost`]),
//!   the careful rule stands: what is in a thing of the kind, and the thing's state ([`ENTRY_FIELDS`]), are its creator's
//!   to see. What is in a place, or in a thing with a floor or a room, stays in view.
//! - [`super::Closed::of`] adds these to the entries it is given, so whoever asks it is told by them.
//! - A kind whose entry file was put back goes by its entry and by the rule that stood for it ([`under`], #10234).

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::path::Path;
use std::sync::OnceLock;

use directoryd::backup::ENTRIES_SHOWN;
use replica::fields::ENTRY_FIELDS;
use replica::rules::json::{self, Value as Json};
use replica::world_model::plain;
use supervisor::deploy::write_whole;

const FORMAT: &str = "souls/entries-shown/1";

/// The rules by plain kind, each written as an entry is.
type Rules = BTreeMap<String, Json>;

/// The rules of the kinds this process's world has no entry of, and of those whose entry was put back; none until a world
/// is started ([`start`]).
static STANDING: OnceLock<Vec<(String, Json)>> = OnceLock::new();

pub(super) fn standing() -> &'static [(String, Json)] {
    STANDING.get().map_or(&[], Vec::as_slice)
}

/// Whether `kind`, one with no entry, is a closed container by the rule that stands for it.
pub(crate) fn closes(kind: &str) -> bool {
    let of = |(k, rule): &(String, Json)| k == plain(kind) && super::Closed::closes(rule);
    standing().iter().any(of)
}

/// The kinds that are closed containers by the rules that stand, but those `has` says there is an entry of.
pub(crate) fn closed(has: impl Fn(&str) -> bool) -> impl Iterator<Item = String> {
    let shut = standing()
        .iter()
        .filter(move |(k, rule)| !has(k) && super::Closed::closes(rule));
    shut.map(|(k, _)| k.clone())
}

/// What a start read of its world's kinds.
pub struct Read<'a> {
    /// The entries, by kind.
    pub entries: &'a [(String, Json)],
    /// The world's kinds by full name, a creator's own aside, each with its owner where that is known.
    pub kinds: &'a [(String, Option<String>)],
    pub lost: &'a Lost,
    /// The kinds whose entry file was put back with an earlier text, each with the rule that stands for it: their
    /// entries go by it already ([`under`]).
    pub stood: &'a [(String, Json)],
    /// The plain kinds of floors and rooms, and of the things that have one.
    pub places: &'a BTreeSet<String>,
}

/// What the start found of the world's set of entries.
#[derive(Clone, Debug, PartialEq)]
pub enum Lost {
    /// Every file read.
    Nothing,
    /// These files did not read, by name.
    Files(Vec<String>),
    /// The set the world had is not there.
    Set,
}

/// At the start of the world of `dir`: which rules stand for the kinds it has no entry of, and the rules kept for the
/// next.
pub fn start(dir: &Path, read: &Read) {
    let _ = STANDING.set(take(dir, read));
}

fn take(dir: &Path, read: &Read) -> Vec<(String, Json)> {
    let text = std::fs::read_to_string(dir.join(ENTRIES_SHOWN)).ok();
    let mut kept = text.as_deref().and_then(parse).unwrap_or_default();
    let (mut stand, careful) = stands(read, &kept);
    if !stand.is_empty() {
        let list: Vec<&str> = stand.iter().map(|(k, _)| k.as_str()).collect();
        say(&format!(
            "{} kinds [{}] keep from view what they kept, {careful} of them by the careful rule",
            list.len(),
            list.join(", ")
        ));
    }
    keep(read, &mut kept);
    stand.extend(stood(read, &mut kept));
    let now = written(&kept);
    if text.as_ref() != Some(&now)
        && let Err(e) = write_whole(dir, ENTRIES_SHOWN, &now)
    {
        say(&format!("not written: {e}"));
    }
    stand
}

fn say(what: &str) {
    let _ = writeln!(std::io::stderr(), "worldd: {ENTRIES_SHOWN}: {what}");
}

impl Read<'_> {
    /// The kinds with no entry, by plain name, with their owners. An activity's own kind is the engine's, made of the
    /// entry its things go by, and none of these.
    fn without(&self) -> impl Iterator<Item = (&str, Option<&str>)> {
        let has = |k: &str| self.entries.iter().any(|(e, _)| plain(e) == k);
        let all = self.kinds.iter().map(|(k, o)| (plain(k), o.as_deref()));
        all.filter(move |(k, _)| !k.ends_with("_activity") && !has(k))
    }

    /// The kinds the files that did not read are named after (`<namespace>.<name>.json`), and whether each is.
    fn named(&self) -> (Vec<String>, bool) {
        let kind = |file: &String| {
            let name = file.strip_suffix(".json").and_then(|f| f.split_once('.'));
            let kind = name.map(|(space, name)| format!("{space}:{name}"))?;
            self.kinds
                .iter()
                .any(|(k, _)| plain(k) == kind)
                .then_some(kind)
        };
        match self.lost {
            Lost::Nothing => (Vec::new(), true),
            Lost::Files(files) => {
                let named: Vec<String> = files.iter().filter_map(kind).collect();
                let all = named.len() == files.len();
                (named, all)
            }
            Lost::Set => (Vec::new(), false),
        }
    }

    /// The careful rule for each kind with no entry that a file that did not read is named after, or, with `every`, for
    /// every kind of things too.
    fn careful(&self, every: bool) -> impl Iterator<Item = (&str, Json)> {
        let (named, _) = self.named();
        let lost = move |k: &str, owner: Option<&str>| {
            named.iter().any(|n| n == k) || every && owner.is_none_or(|o| o == "thing")
        };
        self.without()
            .filter(move |(k, o)| lost(k, *o))
            .map(move |(k, o)| {
                let holds = o.is_some_and(|o| o != "thing") || self.places.contains(k);
                (k, careful_rule(holds))
            })
    }
}

/// The rules that stand for the kinds with no entry: each kept one that keeps something, and the careful rule for each
/// other kind something was lost of: those the files are named after, or every kind of things when one is named after
/// none, or the set is not there. How many are careful.
fn stands(read: &Read, kept: &Rules) -> (Vec<(String, Json)>, usize) {
    let has = |k: &str| read.entries.iter().any(|(e, _)| plain(e) == k);
    let mut out: Rules = kept
        .iter()
        .filter(|(k, rule)| **rule != nothing() && !has(k))
        .map(|(k, rule)| (k.clone(), rule.clone()))
        .collect();
    let mut careful = 0;
    let (_, all) = read.named();
    for (k, rule) in read.careful(!all) {
        if !kept.contains_key(k) {
            careful += usize::from(out.insert(k.to_owned(), rule).is_none());
        }
    }
    (out.into_iter().collect(), careful)
}

/// Adds to `kept` the rule of each entry read, and of a kind with none that is new to it: the careful one where a file is
/// named after it, until its entry reads; in a whole set, that it keeps nothing.
fn keep(read: &Read, kept: &mut Rules) {
    for (kind, entry) in read.entries {
        kept.insert(plain(kind).to_owned(), rule(entry));
    }
    for (k, rule) in read.careful(false) {
        kept.entry(k.to_owned()).or_insert(rule);
    }
    if *read.lost == Lost::Nothing {
        for (k, _) in read.without() {
            kept.entry(k.to_owned()).or_insert_with(nothing);
        }
    }
}

/// Of the kinds whose entry files were put back, what is kept from view: what their entries keep, going by the rules that
/// stand for them, and each field those rules keep that the entries do not have. It is kept so for the next start too.
fn stood(read: &Read, kept: &mut Rules) -> Vec<(String, Json)> {
    let mut out = Vec::new();
    for (kind, stands) in read.stood {
        let Some(Json::Obj(whole)) = kept.get_mut(plain(kind)) else {
            continue;
        };
        let has = |state: &[(String, Json)], part: &Json| {
            state.iter().any(|(_, def)| def.get("n") == part.get("n"))
        };
        for (name, part) in stands.get("state").and_then(Json::obj).unwrap_or(&[]) {
            if whole.iter().all(|(k, _)| k != "state") {
                whole.push(("state".to_owned(), nothing()));
            }
            let state = whole.iter_mut().find(|(k, _)| k == "state");
            if let Some((_, Json::Obj(state))) = state
                && !has(state, part)
            {
                state.push((name.clone(), part.clone()));
            }
        }
        out.push((plain(kind).to_owned(), Json::Obj(whole.clone())));
    }
    if !out.is_empty() {
        let list: Vec<&str> = out.iter().map(|(k, _)| k.as_str()).collect();
        say(&format!(
            "{} kinds [{}], their entries put back, go by the rule that stood",
            list.len(),
            list.join(", ")
        ));
    }
    out
}

/// The rules kept with the world at `dir`, by plain kind; none where they do not read.
pub fn rules(dir: &Path) -> BTreeMap<String, Json> {
    let text = std::fs::read_to_string(dir.join(ENTRIES_SHOWN)).ok();
    text.as_deref().and_then(parse).unwrap_or_default()
}

/// `entry` goes by `rule` too, one kept of its kind: what the rule keeps from view is kept as the rule says, and what only
/// the entry keeps, as it says. A field the entry does not have is [`start`]'s to keep ([`Read::stood`]).
pub fn under(entry: &mut Json, rule: &Json) {
    fn set(of: &mut Vec<(String, Json)>, key: &str, value: &Json) {
        match of.iter_mut().find(|(k, _)| k == key) {
            Some((_, is)) => *is = value.clone(),
            None => of.push((key.to_owned(), value.clone())),
        }
    }
    let Json::Obj(sections) = entry else { return };
    if let Some(closed) = rule.get("closed") {
        set(sections, "closed", closed);
    }
    let state = sections.iter_mut().find(|(k, _)| k == "state");
    let Some((_, Json::Obj(state))) = state else {
        return;
    };
    for (_, part) in rule.get("state").and_then(Json::obj).unwrap_or(&[]) {
        let def = state.iter_mut().find(|(_, d)| d.get("n") == part.get("n"));
        if let (Some((_, Json::Obj(def))), Some(audience)) = (def, part.get("audience")) {
            set(def, "audience", audience);
        }
    }
}

fn nothing() -> Json {
    Json::Obj(Vec::new())
}

/// The part of `entry` that says what it keeps from view.
fn rule(entry: &Json) -> Json {
    let mut out = Vec::new();
    if let Some(closed) = entry.get("closed") {
        out.push(("closed".to_owned(), closed.clone()));
    }
    let numbers = replica::unnamed::kept_fields(entry);
    let is_kept = |def: &Json| match def.get("n") {
        Some(Json::Int(n)) => u64::try_from(*n).is_ok_and(|n| numbers.contains(&n)),
        _ => false,
    };
    let part = |def: &Json| {
        let of = |key: &str| Some((key.to_owned(), def.get(key)?.clone()));
        Json::Obj(["n", "audience"].into_iter().filter_map(of).collect())
    };
    let state = entry.get("state").and_then(Json::obj).unwrap_or(&[]);
    let state: Vec<_> = state
        .iter()
        .filter(|(_, def)| is_kept(def))
        .map(|(name, def)| (name.clone(), part(def)))
        .collect();
    if !state.is_empty() {
        out.push(("state".to_owned(), Json::Obj(state)));
    }
    Json::Obj(out)
}

/// The rule of a kind of which nothing is known: with `holds`, what is in a thing of it stays in view.
fn careful_rule(holds: bool) -> Json {
    let creators = || Json::object([("rule", Json::s("creator"))]);
    let field = |n: u64| {
        let def = Json::object([("n", Json::Int(n.into())), ("audience", creators())]);
        (n.to_string(), def)
    };
    let state = ENTRY_FIELDS.map(field).collect();
    let mut out = vec![("state".to_owned(), Json::Obj(state))];
    if !holds {
        let fields = Json::Arr(Vec::new());
        let closed = Json::object([("audience", creators()), ("fields", fields)]);
        out.push(("closed".to_owned(), closed));
    }
    Json::Obj(out)
}

fn parse(text: &str) -> Option<Rules> {
    let v = json::parse(text).ok()?;
    if v.get("format").and_then(Json::str) != Some(FORMAT) {
        return None;
    }
    Some(v.get("kinds")?.obj()?.iter().cloned().collect())
}

fn written(rules: &Rules) -> String {
    let kinds = rules.iter().map(|(k, r)| (k.clone(), r.clone())).collect();
    let v = Json::object([("format", Json::s(FORMAT)), ("kinds", Json::Obj(kinds))]);
    v.to_json() + "\n"
}

#[cfg(test)]
mod tests;
