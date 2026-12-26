//! #11180: a record a world holds stays usable when it has words this version doesn't know, as after an owner goes back
//! to the version before the one the kind was made in. What needs no unknown word goes on as it was: things of the kind
//! stand, are sat in, carried, moved, placed and removed, and undo brings them back. An act or a role that has such a
//! word is refused by name and never runs with the word passed over: the word may be a limit.
//!
//! The record's bytes and its full name are never changed. Only the entry in memory is: an unknown section is left out
//! of it (nobody is to use half of one), as are `crew` and `roams` with a key they don't have; and [`KEY`] says which of
//! its acts and roles are refused, and for which word. An activity is named by the hash of its kind's roles, so the
//! words of a role stay in it.
//!
//! A new definition is never read this way: it is refused for the same word ([`super::defined::read_new`]).

use super::defined::{EFFECT_WORDS, words_known};
use crate::rules::json::Value as Json;

/// Where an entry in memory says what of it is refused: `{"forms": {<act>: <word>}, "roles": {<role>: <word>}, "words":
/// [...]}`, each word by where it stands. No section of a record: a new one that has it is refused, and one a record
/// has is left out as any unknown section is.
pub const KEY: &str = "newer";

/// The refusal of an act or a role that has a word this version doesn't know.
pub const REFUSED: &str = "newer-version";

/// The words of an act, of a stage of one, of an argument it takes, of a need and of a step. The entry check
/// (`tools/entry/format.mjs`) takes the same: each side is tested against `packages/form-rules/cases/words/acts.json`.
const ACT: [&str; 10] = [
    "who", "starts", "takes", "needs", "steps", "effects", "stage", "stages", "hatch", "ends",
];
const STAGE: [&str; 2] = ["steps", "effects"];
const TAKE: [&str; 4] = ["type", "of", "default", "select"];
const NEED: [&str; 21] = [
    "need",
    "says",
    "link",
    "of",
    "field",
    "is",
    "not",
    "at_least",
    "at_most",
    "slot",
    "point",
    "thing",
    "end",
    "side",
    "by",
    "free",
    "empty",
    "holds",
    "holds_none",
    "fields",
    "after_moves",
];
const STEP: [&str; 11] = [
    "step", "point", "slot", "move", "at", "toward", "for_s", "from", "place", "posture", "us",
];
/// A word of an effect that this version runs and still refuses in a new definition (#9211): no unknown one.
const RUN_ALL_THE_SAME: (&str, &str) = ("link", "from.arg");

/// The first word of object `v`, standing at `at`, that is none of `words`, by where it stands.
fn odd(v: &Json, words: &[&str], at: &str) -> Option<String> {
    let mut own = v.obj()?.iter().map(|(k, _)| k.as_str());
    let word = own.find(|k| !words.contains(k))?;
    Some(format!("{at}.{word}"))
}

/// Takes out of `entry` each section that is none of `sections`, and `crew` and `roams` when they have a key they don't
/// have here, and gives the words by where they stand.
pub(super) fn sections_out(entry: &mut Json, sections: &[&str]) -> Vec<String> {
    let Json::Obj(all) = entry else {
        return Vec::new();
    };
    let mut words = Vec::new();
    all.retain(|(k, v)| {
        let word = match k.as_str() {
            k if !sections.contains(&k) => Some(k.to_owned()),
            "crew" => odd(v, &super::crew::KEYS, "crew"),
            "roams" => odd(v, &super::roams::KEYS, "roams"),
            _ => None,
        };
        let keep = word.is_none();
        words.extend(word);
        keep
    });
    words
}

/// Says in `entry` ([`KEY`]) which of its acts and roles are refused. `words`: the unknown words found so far, those of
/// its roles among them (`roles.<role>.<word>`, or `roles.<word>` for one that is no role: every role is refused for it,
/// and it is left out, so that nobody takes it for a role).
pub(super) fn mark(entry: &mut Json, mut words: Vec<String>) {
    let own = |e: &Json, role: &str| e.get("links").and_then(|l| l.get(role)).is_some();
    let table: Vec<String> = (entry.get("roles").and_then(Json::obj).unwrap_or(&[]).iter())
        .map(|(r, _)| r.clone())
        .collect();
    let mut roles: Vec<(String, Json)> = Vec::new();
    let mut say = |role: &str, word: &str| {
        if !roles.iter().any(|(r, _)| r == role) {
            roles.push((role.to_owned(), Json::s(word)));
        }
    };
    let mut none_of_its = Vec::new();
    for word in &words {
        let Some(rest) = word.strip_prefix("roles.") else {
            continue;
        };
        let role = rest.split('.').next().unwrap_or(rest);
        match role {
            // the line that says what is on now: nobody takes it, and nothing is done by it
            "now" => {}
            r if own(entry, r) => say(r, word),
            _ => {
                for r in table.iter().filter(|r| own(entry, r)) {
                    say(r, word);
                }
                none_of_its.push(rest.to_owned());
            }
        }
    }
    if let Json::Obj(all) = entry
        && let Some((_, Json::Obj(table))) = all.iter_mut().find(|(k, _)| k == "roles")
    {
        table.retain(|(r, _)| !none_of_its.contains(r));
    }
    let mut forms = Vec::new();
    for (form, f) in entry.get("forms").and_then(Json::obj).unwrap_or(&[]) {
        if let Some(word) = in_act(f, &format!("forms.{form}")) {
            forms.push((form.clone(), Json::s(&word)));
            words.push(word);
        } else if let Some(word) = takes_a_role(f, &roles) {
            forms.push((form.clone(), word));
        }
    }
    if words.is_empty() {
        return;
    }
    if let Json::Obj(all) = entry {
        let words = words.iter().map(|w| Json::s(w)).collect();
        let says = Json::object([
            ("forms", Json::Obj(forms)),
            ("roles", Json::Obj(roles)),
            ("words", Json::Arr(words)),
        ]);
        all.push((KEY.to_owned(), says));
    }
}

/// The first unknown word of act `f`, which stands at `at`.
fn in_act(f: &Json, at: &str) -> Option<String> {
    let each = |v: &Json, key: &str, words: &[&str], at: &str| {
        let list = v.get(key).and_then(Json::arr).unwrap_or(&[]);
        let mut all = list.iter().enumerate();
        all.find_map(|(i, x)| odd(x, words, &format!("{at}.{key}.{i}")))
    };
    let does = |v: &Json, at: &str| each(v, "steps", &STEP, at).or_else(|| in_effects(v, at));
    let takes = |f: &Json| {
        let mut all = f.get("takes").and_then(Json::obj).unwrap_or(&[]).iter();
        all.find_map(|(name, a)| odd(a, &TAKE, &format!("{at}.takes.{name}")))
    };
    let stages = |f: &Json| {
        let list = f.get("stages").and_then(Json::arr).unwrap_or(&[]);
        list.iter().enumerate().find_map(|(i, stage)| {
            let at = format!("{at}.stages.{i}");
            odd(stage, &STAGE, &at).or_else(|| does(stage, &at))
        })
    };
    odd(f, &ACT, at)
        .or_else(|| takes(f))
        .or_else(|| each(f, "needs", &NEED, at))
        .or_else(|| does(f, at))
        .or_else(|| stages(f))
}

/// The first unknown word of the effects of `v`, an act or a stage of one: a change this version doesn't make, or a word
/// of one it does.
fn in_effects(v: &Json, at: &str) -> Option<String> {
    let list = v.get("effects").and_then(Json::arr).unwrap_or(&[]);
    list.iter().enumerate().find_map(|(i, e)| {
        let at = format!("{at}.effects.{i}");
        let change = e.get("change").and_then(Json::str).unwrap_or("");
        let Some((_, words)) = EFFECT_WORDS.iter().find(|(c, _)| *c == change) else {
            return Some(format!("{at}.change.{change}"));
        };
        let beside = Some(RUN_ALL_THE_SAME.1).filter(|_| RUN_ALL_THE_SAME.0 == change);
        let words: Vec<&str> = words.iter().copied().chain(beside).collect();
        let (_, why) = words_known(e, &words, "", &at).err()?;
        Some(why.split(": ").next().unwrap_or(&at).to_owned())
    })
}

/// The word for which a role is refused that act `f` takes: one of its effects ties somebody to the thing by that role's
/// link. An act that only leaves a role takes none.
fn takes_a_role(f: &Json, roles: &[(String, Json)]) -> Option<Json> {
    let stages = f.get("stages").and_then(Json::arr).unwrap_or(&[]);
    std::iter::once(f)
        .chain(stages)
        .flat_map(|v| v.get("effects").and_then(Json::arr).unwrap_or(&[]))
        .filter(|e| e.get("change").and_then(Json::str) == Some("link"))
        .filter_map(|e| e.get("link").and_then(Json::str))
        .find_map(|l| roles.iter().find(|(r, _)| r == l))
        .map(|(_, word)| word.clone())
}

/// The unknown word for which act `form` of `entry` is refused, by where it stands; none for an act that runs.
pub fn of_act<'a>(entry: &'a Json, form: &str) -> Option<&'a str> {
    entry.get(KEY)?.get("forms")?.get(form)?.str()
}

/// The roles of `entry` nobody can take here, each with the unknown word it is refused for.
pub fn of_roles(entry: &Json) -> impl Iterator<Item = (&str, &str)> {
    let roles = entry.get(KEY).and_then(|n| n.get("roles")?.obj());
    let all = roles.unwrap_or(&[]).iter();
    all.filter_map(|(r, w)| Some((r.as_str(), w.str()?)))
}

/// Every unknown word of `entry`, by where it stands.
pub fn words(entry: &Json) -> impl Iterator<Item = &str> {
    let words = entry.get(KEY).and_then(|n| n.get("words")?.arr());
    words.unwrap_or(&[]).iter().filter_map(Json::str)
}

/// A word of somebody's record as it is said to others: its start, and nothing in it but what a name has.
pub fn shown(word: &str) -> String {
    let may = |c: char| c.is_ascii_alphanumeric() || "_:@/.-".contains(c);
    let clean = word.chars().take(80);
    clean.map(|c| if may(c) { c } else { '?' }).collect()
}

/// What is said to whoever asks for `what` (an act or a role, by its name) that has the unknown `word`.
pub fn says(what: &str, word: &str) -> String {
    format!(
        "{} has a word this version of the world doesn't know, {}: it was made for a newer version, or the word is a \
         slip; next: do something else with it, its other acts work as before",
        shown(what),
        shown(word)
    )
}
