//! A thing that begins something by itself: an entry's `reactions` section (Soul Actions SA-F15, #2853), each
//! `{"when", "needs", "do"}`: what begins it, what must be so of the thing then, and the changes it makes.
//!
//! - **One list.** What may begin one and what one may do is `content/reactions.json`, the same file the entry
//!   check reads. Its `world_runs` are the triggers a world runs.
//! - **One way to act.** The world does a reaction as an act of its own: [`read_in`] gives the entry an act of the
//!   reaction's name, `who: "world"`, `starts: "timer"`, with its needs and its changes. So needs, refusals and the log
//!   are an act's, and one begun is still to come after a restart (`worldd::reacts` watches, and sets that timer). The
//!   record keeps its bytes.
//! - **About things.** One changes the thing it is written on, nothing else: no body is moved, spoken for or chosen
//!   for. What another thing does about it, that thing's own reaction says (`linked_changed`, `near_changed`).
//! - **No ring.** Reactions that would set each other off without end are refused as the kind is defined, naming the ring
//!   ([`ring`]).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::OnceLock;

use crate::encode::Value;
use crate::rules::json::{Value as Json, parse};
use crate::sky::as_int;
use crate::world_model::plain;

use super::defined::TIMER_LEAST_US;

const LISTS: &str = include_str!("../../../../../content/reactions.json");
/// The section's name.
pub const SECTION: &str = "reactions";

fn lists() -> &'static Json {
    static L: OnceLock<Json> = OnceLock::new();
    L.get_or_init(|| parse(LISTS).expect("the lists of reactions are read"))
}

fn text<'a>(v: &'a Json, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Json::str)
}

fn list<'a>(v: &'a Json, key: &str) -> &'a [Json] {
    v.get(key).and_then(Json::arr).unwrap_or(&[])
}

fn fields<'a>(v: &'a Json, key: &str) -> &'a [(String, Json)] {
    v.get(key).and_then(Json::obj).unwrap_or(&[])
}

fn whole(v: Option<&Json>) -> Option<i64> {
    match v {
        Some(Json::Int(n)) => i64::try_from(*n).ok(),
        _ => None,
    }
}

fn words(v: &[Json]) -> Vec<&str> {
    v.iter().filter_map(Json::str).collect()
}

fn ident(s: &str) -> bool {
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    s.starts_with(|c: char| c.is_ascii_lowercase()) && s.chars().all(plain)
}

/// What begins a reaction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum On {
    /// Its own field is another than it was.
    Changed,
    /// That of a thing tied to it by this link is.
    Linked(String),
    /// That of a thing of this kind (`namespace:name`) that stands this near is, mm.
    Near(String, i64),
    /// Somebody comes this near, mm: once for each; or, with a number, as soon as so many are there.
    Comes(i64, Option<usize>),
    /// The last of those this near has gone, mm.
    Leaves(i64),
    /// The last tie to it by any of these links has gone, however it went (#12211).
    Unlinked(Vec<String>),
    /// Somebody this near, mm, begins this gesture ([`gesture`]), at the thing or at nothing.
    Gesture(String, i64),
    /// The world's light, its weather or its hour is.
    World,
}

impl On {
    /// How far round the thing it looks, mm.
    pub fn near_mm(&self) -> Option<i64> {
        match self {
            On::Near(_, mm) | On::Comes(mm, _) | On::Leaves(mm) | On::Gesture(_, mm) => Some(*mm),
            On::Changed | On::Linked(_) | On::Unlinked(_) | On::World => None,
        }
    }
}

/// How a gesture is compared: the library's by its own word (`wave`), a kind's own by the kind's plain name and its
/// (`mine:band/bow`).
pub fn gesture(name: &str) -> String {
    let bare = name.strip_prefix("souls:").unwrap_or(name);
    match bare.split_once('/') {
        Some((kind, own)) => format!("{}/{own}", plain(kind)),
        None => plain(bare).to_owned(),
    }
}

/// How many things of a world may look at what is near them.
pub const NEAR_MOST: usize = 1_000;

/// Whether a thing of this kind looks at what is near it.
pub fn looks_near(entry: &Json) -> bool {
    of(entry).iter().any(|r| r.on.near_mm().is_some())
}

/// One reaction of a kind's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reaction {
    /// Its name, and that of its act.
    pub name: String,
    pub on: On,
    /// The field it looks at; none for who comes and goes.
    pub field: Option<String>,
    is: Option<Json>,
    not: Option<Json>,
}

/// A value as it is compared: a flag is 0 or 1, a name goes without its namespace.
fn compared(v: &Json) -> Json {
    match v {
        Json::Bool(b) => Json::Int(i128::from(*b)),
        Json::Str(s) => Json::s(s.split_once(':').map_or(s, |(_, bare)| bare)),
        other => other.clone(),
    }
}

/// What a thing's field holds, or its `default` when nothing was written, as it is compared.
pub fn held(v: Option<&Value>, default: Option<&Json>) -> Json {
    match v {
        None => default.map_or(Json::Null, compared),
        Some(Value::Text(name)) => compared(&Json::s(name.as_str())),
        Some(v) => match as_int(v) {
            Some(n) => Json::Int(i128::from(n)),
            // (told apart, never compared with a constant)
            None => Json::Str(format!("{v:?}")),
        },
    }
}

impl Reaction {
    /// Whether it begins when what it looks at has come to be `v` ([`held`]).
    pub fn takes(&self, v: &Json) -> bool {
        self.is.as_ref().is_none_or(|is| compared(is) == *v)
            && self.not.as_ref().is_none_or(|not| compared(not) != *v)
    }
}

/// The reactions of `entry`, as [`read_in`] left it.
pub fn of(entry: &Json) -> Vec<Reaction> {
    let all = fields(entry, SECTION).iter();
    all.filter_map(|(name, r)| when(name, r.get("when")?, entry).ok())
        .collect()
}

/// Gives `entry`, a library kind's, the acts of its reactions, as a creator's kind has them; each this version can't read
/// is left out, and where it stands is given. Once more changes nothing.
pub fn take_in(entry: &mut Json) -> Vec<String> {
    let out = RefCell::new(Vec::new());
    if read_in(entry, Some(&out)).is_err() {
        out.borrow_mut().push(SECTION.to_owned());
    }
    out.into_inner()
}

/// Checks the `reactions` section of `entry` and gives the entry each one's act. Refused by where the word stands; in a
/// record a world holds (`held`) one it can't read is left out instead, and said there.
pub(super) fn read_in(entry: &mut Json, held: Option<&RefCell<Vec<String>>>) -> Result<(), String> {
    let Some(all) = entry.get(SECTION) else {
        return Ok(());
    };
    let Some(rows) = all.obj() else {
        return Err("reactions: an object, each {\"when\", \"needs\", \"do\"} by its name".into());
    };
    let most = whole(lists().get("most")).unwrap_or(0);
    let (mut acts, mut out) = (Vec::new(), BTreeSet::new());
    for (n, (name, r)) in (0i64..).zip(rows) {
        let has = entry.get("forms").and_then(|f| f.get(name));
        let named = || {
            format!("reactions.{name}: one of its acts has this name; give the reaction another")
        };
        let read = match n < most {
            true if has.is_some() && held.is_none() => Err(named()),
            true => act_of(name, r, entry),
            false => Err(format!("reactions: {most} at most")),
        };
        let read = match (read, has) {
            // (an entry that was taken in before has it)
            (Ok(act), Some(has)) if *has == act => continue,
            (Ok(_), Some(_)) => Err(named()),
            (read, _) => read,
        };
        match (read, held) {
            (Ok(act), _) => acts.push((name.clone(), act)),
            (Err(why), None) => return Err(why),
            (Err(_), Some(newer)) => {
                newer.borrow_mut().push(format!("reactions.{name}"));
                out.insert(name.clone());
            }
        }
    }
    let Json::Obj(sections) = entry else {
        return Ok(());
    };
    if let Some((_, Json::Obj(rows))) = sections.iter_mut().find(|(k, _)| k == SECTION) {
        rows.retain(|(name, _)| !out.contains(name));
    }
    match sections.iter_mut().find(|(k, _)| k == "forms") {
        Some((_, Json::Obj(forms))) => forms.extend(acts),
        _ => sections.push(("forms".to_owned(), Json::Obj(acts))),
    }
    Ok(())
}

/// A whole number of `w` under `key`, within the range the lists give it; `at`: where `w` stands.
fn ranged(w: &Json, key: &str, at: &str) -> Result<i64, String> {
    let range = list(lists(), key);
    let least = whole(range.first()).unwrap_or(0);
    let most = whole(range.last()).unwrap_or(0);
    let n = whole(w.get(key)).filter(|n| (least..=most).contains(n));
    n.ok_or_else(|| format!("{at}.{key}: a whole number from {least} to {most}"))
}

/// What begins reaction `name`, from its `when`, `w`.
fn when(name: &str, w: &Json, entry: &Json) -> Result<Reaction, String> {
    let at = format!("reactions.{name}.when");
    let runs = words(list(lists(), "world_runs"));
    let filters = words(list(lists(), "filters"));
    let on = text(w, "on").unwrap_or("");
    let Some(def) = lists().get("triggers").and_then(|t| t.get(on)) else {
        return Err(format!(
            "{at}.on: \"{on}\" begins nothing; one of {}. Somebody near is {{\"on\": \"body_entered\", \"within_mm\": \
             5000}}, nobody near any more \"body_left\"",
            runs.join(", ")
        ));
    };
    if !runs.contains(&on) {
        let next = match on {
            "due" => {
                "; next: write an act of the timer's name, \"who\": \"world\", \"starts\": \"timer\""
            }
            _ => "",
        };
        return Err(format!(
            "{at}.on: this world does not run \"{on}\"; it runs {}{next}",
            runs.join(", ")
        ));
    }
    let carries = def.get("carries_value") == Some(&Json::Bool(true));
    let mut known = vec!["on"];
    known.extend(words(list(def, "takes")));
    known.extend(words(list(def, "may")));
    known.extend(filters.iter().filter(|_| carries));
    let odd = |(k, _): &&(String, Json)| !known.contains(&k.as_str());
    if let Some((k, _)) = w.obj().unwrap_or(&[]).iter().find(odd) {
        return Err(format!(
            "{at}.{k}: not a word of \"{on}\", which takes {}",
            known.join(", ")
        ));
    }
    let field = text(w, "field").filter(|_| carries);
    if carries && field.is_none() {
        return Err(format!("{at}.field: the field it looks at"));
    }
    let constant = |v: &Json| matches!(v, Json::Bool(_) | Json::Int(_) | Json::Str(_));
    if let Some(k) = (filters.iter()).find(|k| w.get(k).is_some_and(|v| !constant(v))) {
        return Err(format!("{at}.{k}: a flag, a whole number or a name"));
    }
    let on = match on {
        "body_entered" => {
            let least = match w.get("at_least") {
                None => None,
                Some(_) => usize::try_from(ranged(w, "at_least", &at)?).ok(),
            };
            On::Comes(ranged(w, "within_mm", &at)?, least)
        }
        "body_left" => On::Leaves(ranged(w, "within_mm", &at)?),
        "unlinked" => {
            let known: Vec<&str> = (fields(entry, "links").iter())
                .map(|(k, _)| k.as_str())
                .collect();
            let links = list(w, "links");
            if links.is_empty() || words(links).iter().filter(|l| known.contains(l)).count() != links.len() {
                return Err(format!(
                    "{at}.links: a list of links of this kind: {}",
                    known.join(", ")
                ));
            }
            On::Unlinked(words(links).into_iter().map(str::to_owned).collect())
        }
        "gestured" => {
            let made = text(w, "gesture").filter(|g| !g.is_empty()).map(gesture);
            let made =
                made.ok_or_else(|| format!("{at}.gesture: the move somebody makes, as \"wave\""))?;
            On::Gesture(made, ranged(w, "within_mm", &at)?)
        }
        "near_changed" => {
            let kind = text(w, "kind").filter(|k| k.contains(':')).map(plain);
            let kind = kind.ok_or_else(|| format!("{at}.kind: a kind, \"namespace:name\""))?;
            On::Near(kind.to_owned(), ranged(w, "within_mm", &at)?)
        }
        "linked_changed" => {
            let link = text(w, "link").unwrap_or("");
            let from = entry.get("links").and_then(|l| text(l.get(link)?, "from"));
            if from != Some("thing") {
                return Err(format!(
                    "{at}.link: names a link of this kind declared \"from\": \"thing\""
                ));
            }
            On::Linked(link.to_owned())
        }
        "world" => On::World,
        _ => On::Changed,
    };
    // The fields it may look at, and the names the one it does may hold (none: any).
    let state = entry.get("state");
    let looks = match (&on, field) {
        (On::World, Some(f)) => {
            let values = def.get("values").map_or(&[][..], |v| list(v, f));
            Some((f, words(list(def, "fields")), values))
        }
        (On::Changed, Some(f)) => {
            let plain = |t: &str| ["bool", "enum", "int", "duration"].contains(&t);
            let own = fields(entry, "state").iter();
            let own = own.filter(|(_, d)| text(d, "type").is_some_and(plain));
            let values = state
                .and_then(|s| s.get(f))
                .map_or(&[][..], |d| list(d, "values"));
            Some((f, own.map(|(k, _)| k.as_str()).collect(), values))
        }
        _ => None,
    };
    if let Some((f, takes, values)) = looks {
        if !takes.contains(&f) {
            return Err(format!("{at}.field: one of {}", takes.join(", ")));
        }
        let held: Vec<Json> = values.iter().map(compared).collect();
        for k in filters {
            if let Some(v) = w.get(k).filter(|v| v.str().is_some())
                && !held.contains(&compared(v))
            {
                return Err(format!(
                    "{at}.{k}: {f} is never {}; it is one of {}",
                    v.to_json(),
                    words(values).join(", ")
                ));
            }
        }
    }
    Ok(Reaction {
        name: name.to_owned(),
        on,
        field: field.map(str::to_owned),
        is: w.get("is").cloned(),
        not: w.get("not").cloned(),
    })
}

/// The act the world does for reaction `name`, `r`.
fn act_of(name: &str, r: &Json, entry: &Json) -> Result<Json, String> {
    let at = format!("reactions.{name}");
    if !ident(name) {
        return Err(format!("{at}: a name is lower_snake_case"));
    }
    if let Some(says) = lists().get("names_taken").and_then(|n| text(n, name)) {
        return Err(format!(
            "{at}: the name \"{name}\" is taken: {says}; next: give the reaction another"
        ));
    }
    let Some(all) = r.obj() else {
        return Err(format!("{at}: an object: {{\"when\", \"needs\", \"do\"}}"));
    };
    let odd = |(k, _): &&(String, Json)| !["when", "needs", "do"].contains(&k.as_str());
    if let Some((k, _)) = all.iter().find(odd) {
        return Err(format!(
            "{at}.{k}: the words of a reaction are when, needs, do"
        ));
    }
    let Some(begins) = r.get("when") else {
        return Err(format!("{at}.when: what begins it"));
    };
    when(name, begins, entry)?;
    let known = words(list(lists(), "needs"));
    for (i, need) in list(r, "needs").iter().enumerate() {
        let what = text(need, "need").unwrap_or("");
        if !known.contains(&what) || need.get("end").is_some() {
            return Err(format!(
                "{at}.needs.{i}: nobody does a reaction, so it needs only what is so of the thing: {}",
                known.join(", ")
            ));
        }
    }
    let does = list(r, "do");
    if does.is_empty() {
        return Err(format!("{at}.do: a list of one change or more"));
    }
    let effects = (does.iter().enumerate())
        .map(|(i, e)| effect_of(e, &format!("{at}.do.{i}"), name, entry))
        .collect::<Result<_, _>>()?;
    Ok(Json::object([
        ("who", Json::s("world")),
        ("starts", Json::s("timer")),
        ("needs", Json::Arr(list(r, "needs").to_vec())),
        ("steps", Json::Arr(Vec::new())),
        ("effects", Json::Arr(effects)),
    ]))
}

/// One change of reaction `name`, `e` at `at`, as an act's effect.
fn effect_of(e: &Json, at: &str, name: &str, entry: &Json) -> Result<Json, String> {
    let all = fields(lists(), "effects");
    let change = text(e, "change").unwrap_or("");
    let Some((_, def)) = all.iter().find(|(k, _)| k == change) else {
        let names: Vec<&str> = all.iter().map(|(k, _)| k.as_str()).collect();
        return Err(format!(
            "{at}.change: a reaction changes the thing it is written on and nothing else: {}",
            names.join(", ")
        ));
    };
    if e.get("target").is_some_and(|t| t.str() != Some("this")) {
        return Err(format!(
            "{at}.target: a reaction changes its own thing; next: write one on the other thing that begins on \
             \"near_changed\" or \"linked_changed\""
        ));
    }
    let must = words(list(def, "takes"));
    let mut takes = must.clone();
    takes.extend(words(list(def, "may")));
    let odd = |(k, _): &&(String, Json)| {
        !takes.contains(&k.as_str()) && !["change", "event", "target"].contains(&k.as_str())
    };
    if let Some((k, _)) = e.obj().unwrap_or(&[]).iter().find(odd) {
        return Err(format!(
            "{at}.{k}: not a word of \"{change}\", which takes {}",
            takes.join(", ")
        ));
    }
    if let Some(k) = must.iter().find(|k| e.get(k).is_none()) {
        return Err(format!("{at}.{k}: \"{change}\" needs it"));
    }
    let event = text(e, "event").unwrap_or(name);
    if !ident(event) {
        return Err(format!("{at}.event: a name is lower_snake_case"));
    }
    let made = |change: &str, keep: &[&str], more: Option<(String, Json)>| {
        let mut out = vec![("change".to_owned(), Json::s(change))];
        let kept = keep
            .iter()
            .filter_map(|k| Some(((*k).to_owned(), e.get(k)?.clone())));
        out.extend(kept.chain(more));
        out.push(("event".to_owned(), Json::s(event)));
        Ok(Json::Obj(out))
    };
    if change == "timer" {
        let form = text(e, "form").unwrap_or("");
        let act = entry.get("forms").and_then(|f| f.get(form));
        if act.and_then(|f| text(f, "starts")) != Some("timer") {
            return Err(format!(
                "{at}.form: names an act of this kind with \"who\": \"world\", \"starts\": \"timer\""
            ));
        }
        return made("timer", &["form", "after_us", "keep_pending"], None);
    }
    let field = text(e, "field").unwrap_or("");
    let def_of = entry.get("state").and_then(|s| s.get(field));
    let ty = def_of.and_then(|d| text(d, "type")).unwrap_or("");
    let types = words(list(def, "types"));
    if !types.contains(&ty) {
        return Err(format!(
            "{at}.field: \"{change}\" is of a field of this kind of the type {}",
            types.join(", ")
        ));
    }
    match change {
        "add" => match whole(e.get("by")) {
            Some(by) if by != 0 => made("add", &["field", "by"], None),
            _ => Err(format!("{at}.by: a whole number, not 0")),
        },
        "rate" => match whole(e.get("per_s")) {
            Some(rate) => {
                let rate = ("rate".to_owned(), Json::Int(i128::from(rate)));
                made("set", &["field"], Some(rate))
            }
            None => Err(format!("{at}.per_s: a whole number")),
        },
        _ => {
            let bound = |k: &str| whole(def_of.and_then(|d| d.get(k))).map(i128::from);
            let fits = match (ty, e.get("to")) {
                ("bool", Some(Json::Bool(_))) => true,
                ("enum", Some(to)) => def_of.is_some_and(|d| list(d, "values").contains(to)),
                ("int" | "duration", Some(Json::Int(n))) => {
                    bound("min").is_none_or(|m| *n >= m) && bound("max").is_none_or(|m| *n <= m)
                }
                _ => false,
            };
            match fits {
                true => made("set", &["field", "to"], None),
                false => Err(format!(
                    "{at}.to: a value written out that \"{field}\" ({ty}) may hold"
                )),
            }
        }
    }
}

/// What a reaction writes: the field; the value, when it is always the same one; and whether on what is tied to its
/// thing (which the entry check knows alone, #2853).
type Write = (String, Option<Json>, bool);

/// One reaction of one kind as [`ring`] reads it.
struct Rule<'a> {
    kind: &'a str,
    name: &'a str,
    on: Option<Reaction>,
    writes: Vec<Write>,
}

/// What the changes `does` of `entry` write at once, with those of the acts they start sooner than [`TIMER_LEAST_US`]:
/// what comes later is a clock and no ring, as an act's timers may be.
fn writes(entry: &Json, does: &[Json], seen: &mut BTreeSet<String>, out: &mut Vec<Write>) {
    for e in does {
        let field = || text(e, "field").unwrap_or("").to_owned();
        let across = e.get("target").is_some_and(|t| t.str() != Some("this"));
        match text(e, "change") {
            Some("set") if e.get("rate").is_none() && e.get("by").is_none() => {
                let to = e.get("to").filter(|v| v.obj().is_none());
                out.push((field(), to.map(compared), across));
            }
            Some("set" | "add" | "rate") => out.push((field(), None, across)),
            // Any of its outcomes may be the one, so what it sets may change each time.
            Some("draw") => {
                let sets = list(e, "outcomes").iter().flat_map(|o| list(o, "set"));
                out.extend(sets.map(|s| (text(s, "field").unwrap_or("").to_owned(), None, false)));
            }
            Some("timer") if whole(e.get("after_us")).is_none_or(|us| us < TIMER_LEAST_US) => {
                let form = text(e, "form").unwrap_or("");
                let act = entry.get("forms").and_then(|f| f.get(form));
                if let Some(act) = act.filter(|_| seen.insert(form.to_owned())) {
                    writes(entry, list(act, "effects"), seen, out);
                }
            }
            _ => {}
        }
    }
}

impl Rule<'_> {
    /// Whether write `(field, to, across)` of this one begins `other`.
    fn begins(&self, (field, to, across): &Write, other: &Rule<'_>) -> bool {
        let Some(on) = other
            .on
            .as_ref()
            .filter(|on| on.field.as_ref() == Some(field))
        else {
            return false;
        };
        let sees = match &on.on {
            On::Changed => *across || self.kind == other.kind,
            On::Linked(_) => true,
            On::Near(kind, _) => *across || plain(self.kind) == kind,
            On::Comes(..)
            | On::Leaves(_)
            | On::Unlinked(_)
            | On::Gesture(..)
            | On::World => false,
        };
        sees && to.as_ref().is_none_or(|v| on.takes(v))
    }
}

/// The way from `from` to `to` by `by` (each with the one it comes of), `to` last.
fn way(by: &BTreeMap<usize, usize>, from: usize, to: usize) -> Vec<usize> {
    let mut path = vec![to];
    let mut at = by[&to];
    while at != from {
        path.push(at);
        at = by[&at];
    }
    path.reverse();
    path
}

/// A ring of reactions through one of kind `new`'s, among the kinds `all` (each its name and its entry), that would set
/// each other off without end: each as `kind/reaction`, from one round to itself. Those that only ever set each field to
/// one and the same value are no ring: they stop once it is set.
pub fn ring(all: &[(&str, &Json)], new: &str) -> Option<Vec<String>> {
    let mut rules: Vec<Rule> = Vec::new();
    for (kind, entry) in all {
        for (name, r) in fields(entry, SECTION) {
            let mut out = Vec::new();
            writes(entry, list(r, "do"), &mut BTreeSet::new(), &mut out);
            rules.push(Rule {
                kind,
                name,
                on: r.get("when").and_then(|w| when(name, w, entry).ok()),
                writes: out,
            });
        }
    }
    // Each write of each, `(rule, write)`, and the writes of those it begins.
    let every: Vec<(usize, usize)> = (rules.iter().enumerate())
        .flat_map(|(r, rule)| (0..rule.writes.len()).map(move |w| (r, w)))
        .collect();
    let to = |i: usize| &rules[every[i].0].writes[every[i].1];
    let begun = |i: usize| {
        let leads = |b: &usize| rules[every[i].0].begins(to(i), &rules[every[*b].0]);
        (0..every.len()).filter(leads).collect()
    };
    let next: Vec<Vec<usize>> = (0..every.len()).map(begun).collect();
    // Each one that comes of `from`, with the one it comes of.
    let after = |from: usize| {
        let (mut by, mut open) = (BTreeMap::new(), VecDeque::from([from]));
        while let Some(at) = open.pop_front() {
            for to in &next[at] {
                by.entry(*to).or_insert_with(|| {
                    open.push_back(*to);
                    at
                });
            }
        }
        by
    };
    let mut seen = BTreeSet::<usize>::new();
    for start in (0..every.len()).filter(|i| rules[every[*i].0].kind == new) {
        let comes = after(start);
        if seen.contains(&start) || !comes.contains_key(&start) {
            continue;
        }
        // Every write that `start` leads to and that leads back to it.
        let round: BTreeMap<usize, BTreeMap<usize, usize>> = (comes.keys())
            .map(|i| (*i, after(*i)))
            .filter(|(_, by)| by.contains_key(&start))
            .collect();
        seen.extend(round.keys());
        // They go round for ever if one of them writes now this, now that, or two of them different values of one field.
        let mut found: Option<Vec<usize>> = None;
        for (a, from_a) in &round {
            for (b, from_b) in round.range(*a..) {
                let ((x, is_x, far_x), (y, is_y, far_y)) = (to(*a), to(*b));
                let one_kind = rules[every[*a].0].kind == rules[every[*b].0].kind;
                let one_field = x == y && (one_kind || *far_x || *far_y);
                let varies = match a == b {
                    true => is_x.is_none(),
                    false => one_field && is_x.is_some() && is_y.is_some() && is_x != is_y,
                };
                if !varies {
                    continue;
                }
                let mut path = way(from_a, *a, *b);
                if a != b {
                    path.extend(way(from_b, *b, *a));
                }
                if found.as_ref().is_none_or(|f| path.len() < f.len()) {
                    found = Some(path);
                }
            }
        }
        if let Some(path) = found {
            let said =
                |i: &usize| format!("{}/{}", rules[every[*i].0].kind, rules[every[*i].0].name);
            let last = path.last().map(said);
            return Some(last.into_iter().chain(path.iter().map(said)).collect());
        }
    }
    None
}

/// Refused `kind.effects`: a [`ring`] through the reactions of kind `new`.
pub fn no_ring(all: &[(&str, &Json)], new: &str) -> Result<(), (&'static str, String)> {
    let Some(ring) = ring(all, new) else {
        return Ok(());
    };
    let shown = ring.iter().map(|r| match r.rsplit_once('/') {
        Some((kind, name)) => format!("{}'s {name}", plain(kind)),
        None => r.clone(),
    });
    let shown: Vec<String> = shown.collect();
    Err((
        "kind.effects",
        format!(
            "reactions: these would set each other off without end: {}; next: let one of them begin only at a value the \
             others don't set (\"is\"), or put a timer of 50 ms or more between them",
            shown.join(", then ")
        ),
    ))
}

#[cfg(test)]
#[path = "reactions_tests.rs"]
mod tests;
