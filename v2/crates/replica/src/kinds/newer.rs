//! #11180: a record a world holds stays usable when it has words this version doesn't know, as after an owner goes back
//! to the version before the one the kind was made in. What needs no unknown word goes on as it was: things of the kind
//! stand, are sat in, carried, moved, placed and removed, and undo brings them back. An act or a role that has such a
//! word is refused by name and never runs with the word passed over: the word may be a limit.
//!
//! The record's bytes and its full name are never changed. Only the entry in memory is: an unknown section is left out
//! of it (nobody is to use half of one), as are `crew`, `roams` and `vehicle` with a key they don't have; and [`KEY`] says which of
//! its acts and roles are refused, and for which word. An activity is named by the hash of its kind's roles, so the
//! words of a role stay in it.
//!
//! A new definition is never read this way: it is refused for the same word ([`super::defined::read_new`]).

use super::act_words::{ACT_WORDS, STAGE_WORDS};
use super::defined::{ANY_EFFECT_WORDS, EFFECT_WORDS, driven, words_known};
use crate::rules::json::Value as Json;

/// Where an entry in memory says what of it is refused: `{"forms": {<act>: <word>}, "roles": {<role>: <word>}, "words":
/// [...]}`, each word by where it stands. No section of a record: a new one that has it is refused, and one a record
/// has is left out as any unknown section is.
pub const KEY: &str = "newer";

/// The refusal of an act or a role that has a word this version doesn't know.
pub const REFUSED: &str = "newer-version";

/// The words this version reads in each need, by its name, in the shape of [`EFFECT_WORDS`]: `x.y` is the word `y` of an
/// object `x` holds. A word of one need is unknown in another: this version would pass over it there. The entry check
/// (`tools/entry/format.mjs`) takes the same, but for what only the engine reads: both sides are tested against
/// `packages/form-rules/cases/words/acts.json`, for every table here.
const NEED: [(&str, &[&str]); 14] = [
    (
        "state",
        &[
            "field",
            "field.arg",
            "is",
            "is.arg",
            "not",
            "not.arg",
            "at_least",
            "at_most",
            "link",
            "of",
            "of.arg",
        ],
    ),
    ("slot_free", &["slot", "slot.arg", "slot.node", "slot.slot"]),
    ("within_reach", &["point", "point.arg", "of", "of.arg"]),
    ("hand", &["free", "empty", "holds", "holds_none"]),
    ("held_by_actor", &["thing", "thing.arg"]),
    ("not_in_hand", &[]),
    ("linked", &["link", "end", "side"]),
    ("unlinked", &["link", "end", "side"]),
    ("most_per", &["link"]),
    ("room", &[]),
    ("enough", &[]),
    ("sum", &["fields", "at_least", "at_most", "after_moves"]),
    ("any", &["fields", "not"]),
    ("moves", &["thing", "thing.arg", "by"]),
];
/// As [`NEED`], of each step. A `take` or a `put` that names its move is made as that move is.
const STEP: [(&str, &[&str]); 10] = [
    ("walk_to", &["point", "point.arg"]),
    ("sit", &["slot", "slot.arg"]),
    ("lie", &["slot", "slot.arg"]),
    ("rise", &[]),
    (
        "move",
        &[
            "move",
            "toward",
            "toward.arg",
            "at",
            "at.arg",
            "for_s",
            "for_s.arg",
            "for_s.default",
            "from",
        ],
    ),
    (
        "take",
        &[
            "slot",
            "slot.arg",
            "what",
            "what.arg",
            "move",
            "at",
            "at.arg",
            "for_s",
            "for_s.arg",
            "for_s.default",
            "from",
        ],
    ),
    (
        "put",
        &[
            "slot",
            "slot.arg",
            "place",
            "place.at",
            "place.at.arg",
            "place.anchor",
            "place.anchor.arg",
            "place.facing",
            "place.facing.toward",
            "place.facing.toward.arg",
            "what",
            "what.arg",
            "move",
            "at",
            "at.arg",
            "for_s",
            "for_s.arg",
            "for_s.default",
            "from",
        ],
    ),
    ("use_held", &[]),
    ("wait", &["us"]),
    ("settle", &["posture"]),
];
/// As [`NEED`], of an argument an act takes, by its type.
const TAKE: [(&str, &[&str]); 9] = [
    ("slot", &["of", "select"]),
    ("part", &["of", "select"]),
    ("thing", &["default", "select"]),
    ("text", &["select"]),
    ("duration", &["default", "select"]),
    ("count", &["default", "select"]),
    ("field", &["of", "default"]),
    ("value", &["of", "default"]),
    ("placement", &["select"]),
];
/// The words of a `select`, whichever argument it chooses.
const SELECT: [&str; 7] = [
    "select.of",
    "select.kind",
    "select.has",
    "select.in",
    "select.anchor",
    "select.order",
    "select.rank",
];
/// The words of an act's function.
const HATCH: [&str; 9] = [
    "module",
    "reads",
    "reads[].field",
    "reads[].arg",
    "steps_most",
    "answers",
    "answers.field",
    "answers.fields",
    "why",
];
/// The words that take one of a few values, in an act, an argument, a need and a step, whichever it is: with another,
/// this version could do as if the word weren't there.
const VALUES: [(&str, &str, &[&str]); 13] = [
    ("act", "starts", &["act", "timer"]),
    ("act", "who", &["anyone", "holder", "world"]),
    ("take", "select.of", &["things", "free_slots"]),
    ("take", "select.in", &["this", "here", "parent", "held"]),
    ("take", "select.anchor", &["me", "this"]),
    ("take", "select.order", &["nearest", "furthest"]),
    ("take", "select.rank", &["last"]),
    ("need", "end", &["actor"]),
    ("need", "side", &["own", "other"]),
    ("need", "by", &["carry", "push"]),
    ("step", "from", &["here"]),
    ("step", "posture", &["sit", "lie"]),
    ("hatch", "answers", &["verdict"]),
];
/// The words of a slot, a link, a state field and an audience. One that isn't here refuses nothing (a slot's does in a
/// new definition: [`places_known`]), as this version goes on without it, but it is written down ([`words`]), so that
/// the world names the kind at its start.
const SLOT: [&str; 26] = [
    "admits",
    "posture",
    "most",
    "at_mm",
    "yaw_mdeg",
    "turn_mdeg",
    "approach_mdeg",
    "stand",
    "board_mm",
    "fits_mm",
    "apart_mm",
    "arrange",
    "kinds",
    "row",
    "place",
    "end",
    "joins",
    "holds_mm",
    "grips_mm",
    "places_mm",
    "hang",
    "hands_at",
    "by_name",
    "edge_mm",
    "length_mm",
    "slope_mdeg",
];
const LINK: [&str; 9] = [
    "n",
    "from",
    "most",
    "most_per",
    "per",
    "within_mm",
    "while_member",
    "clears",
    "audience",
];
const FIELD: [&str; 12] = [
    "n", "type", "default", "audience", "values", "unit", "min", "max", "ends", "of", "most", "key",
];
const AUDIENCE: [&str; 2] = ["rule", "link"];
/// A word of an effect that this version runs and still refuses in a new definition (#9211): no unknown one.
const RUN_ALL_THE_SAME: (&str, &str) = ("link", "from.arg");

/// A word this version doesn't know: where it stands, and what is known there.
type Odd = (String, String);

/// The first word of object `v`, standing at `at`, that is none of `words`, by where it stands.
fn odd(v: &Json, words: &[&str], at: &str) -> Option<String> {
    let mut own = v.obj()?.iter().map(|(k, _)| k.as_str());
    let word = own.find(|k| !words.contains(k))?;
    Some(format!("{at}.{word}"))
}

/// Takes out of `entry` each section that is none of `sections`, and `crew`, `in_water`, `roams` and `vehicle` when they have a key they
/// don't have here, and gives the words by where they stand.
pub(super) fn sections_out(entry: &mut Json, sections: &[&str]) -> Vec<String> {
    let Json::Obj(all) = entry else {
        return Vec::new();
    };
    let mut words = Vec::new();
    all.retain(|(k, v)| {
        let word = match k.as_str() {
            k if !sections.contains(&k) => Some(k.to_owned()),
            "crew" => odd(v, &super::crew::KEYS, "crew"),
            "in_water" => odd(v, &super::in_water::KEYS, "in_water"),
            "roams" => odd(v, &super::roams::KEYS, "roams"),
            "vehicle" => odd(v, &driven::KEYS, "vehicle").or_else(|| driven::other_ground(v)),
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
    words.extend(beside_acts(entry));
    let mut forms = Vec::new();
    for (form, f) in entry.get("forms").and_then(Json::obj).unwrap_or(&[]) {
        if let Some((word, _)) = in_act(f, &format!("forms.{form}")) {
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

/// Refused `kind.invalid`, by where it stands: a word of an act this version doesn't know, in a new definition, at any
/// depth ([`super::act_words::acts_worded`] has said it already for one of the act itself, with the nearest one).
pub(super) fn acts_known(entry: &Json) -> Result<(), (&'static str, String)> {
    for (form, f) in entry.get("forms").and_then(Json::obj).unwrap_or(&[]) {
        if let Some((at, why)) = in_act(f, &format!("forms.{form}")) {
            return Err(("kind.invalid", format!("{at}: {why}")));
        }
    }
    Ok(())
}

/// Refused `kind.invalid`, by the place's name: a word a place doesn't know, in a new definition (#12143). `part` was
/// taken without a word, and whoever sat there stayed behind when the part went round.
pub(super) fn places_known(entry: &Json) -> Result<(), (&'static str, String)> {
    for (name, v) in entry.get("slots").and_then(Json::obj).unwrap_or(&[]) {
        let Some(at) = odd(v, &SLOT, &format!("slots.{name}")) else {
            continue;
        };
        let known = SLOT.join(", ");
        let part = match at.ends_with(".part") {
            true => {
                "a place stays where it is when a part of its thing moves; a point can go along with one. "
            }
            false => "",
        };
        let why = format!("{at}: {part}this world does not know this word; here it knows {known}");
        return Err(("kind.invalid", why));
    }
    Ok(())
}

/// The first unknown word of each slot, link and state field of `entry`, and of the audience of each (#11265).
fn beside_acts(entry: &Json) -> Vec<String> {
    let mut words = Vec::new();
    for (section, own) in [("slots", &SLOT[..]), ("links", &LINK), ("state", &FIELD)] {
        for (name, v) in entry.get(section).and_then(Json::obj).unwrap_or(&[]) {
            let at = format!("{section}.{name}");
            words.extend(odd(v, own, &at));
            let audience = v.get("audience");
            words.extend(audience.and_then(|a| odd(a, &AUDIENCE, &format!("{at}.audience"))));
        }
    }
    words
}

/// The first unknown word of act `f`, which stands at `at`.
fn in_act(f: &Json, at: &str) -> Option<Odd> {
    // Each of `list`, needs or steps, by its name under `key`.
    let each = |v: &Json, list: &str, key: &str, known: &[(&str, &[&str])], at: &str| {
        let all = v.get(list).and_then(Json::arr).unwrap_or(&[]);
        all.iter().enumerate().find_map(|(i, x)| {
            // `says`: the words of a need's refusal
            let any = &[key, "says"][..if key == "need" { 2 } else { 1 }];
            named(x, key, any, known, &[], &format!("{at}.{list}.{i}"))
        })
    };
    let does =
        |v: &Json, at: &str| each(v, "steps", "step", &STEP, at).or_else(|| in_effects(v, at));
    let takes = |f: &Json| {
        let all = f.get("takes").and_then(Json::obj).unwrap_or(&[]).iter();
        // One without a type is taken as before: it says nothing new.
        all.filter(|(_, a)| a.get("type").is_some())
            .find_map(|(name, a)| {
                let at = format!("{at}.takes.{name}");
                named(a, "type", &["type"], &TAKE, &SELECT, &at)
            })
    };
    let whole = |key: &str, words: &[&str]| {
        let v = f.get(key).filter(|v| v.obj().is_some())?;
        let at = format!("{at}.{key}");
        all_known(v, &[], words, &at).or_else(|| new_value(v, key, &at))
    };
    let stages = |f: &Json| {
        let list = f.get("stages").and_then(Json::arr).unwrap_or(&[]);
        list.iter().enumerate().find_map(|(i, stage)| {
            let at = format!("{at}.stages.{i}");
            own_words(stage, &STAGE_WORDS, &at).or_else(|| does(stage, &at))
        })
    };
    own_words(f, &ACT_WORDS, at)
        .or_else(|| new_value(f, "act", at))
        .or_else(|| whole("who", &["link"]))
        .or_else(|| whole("hatch", &HATCH))
        .or_else(|| takes(f))
        .or_else(|| each(f, "needs", "need", &NEED, at))
        .or_else(|| does(f, at))
        .or_else(|| stages(f))
}

/// The first word of `v` itself, an act or a stage at `at`, that is none of `words`.
fn own_words(v: &Json, words: &[&str], at: &str) -> Option<Odd> {
    let here = odd(v, words, at)?;
    let known = words.join(", ");
    Some((
        here,
        format!("this world does not know this word; here it knows {known}"),
    ))
}

/// The first unknown word of `v`, a need, a step, an argument or an effect at `at`: its name under `key` when `known`
/// doesn't have it, else a word that is none of `any`, of `beside` nor of those `known` has for that name, else a new
/// value of one that takes only a few.
fn named(
    v: &Json,
    key: &str,
    any: &[&str],
    known: &[(&str, &[&str])],
    beside: &[&str],
    at: &str,
) -> Option<Odd> {
    let name = v.get(key).and_then(Json::str).unwrap_or("");
    let Some((_, words)) = known.iter().find(|(n, _)| *n == name) else {
        let names: Vec<&str> = known.iter().map(|(n, _)| *n).collect();
        let names = names.join(", ");
        return Some((
            format!("{at}.{key}.{name}"),
            format!("this world does not know this {key}; it knows {names}"),
        ));
    };
    let words: Vec<&str> = words.iter().chain(beside).copied().collect();
    let group = if key == "type" { "take" } else { key };
    all_known(v, any, &words, at).or_else(|| new_value(v, group, at))
}

/// The first word of `v`, at any depth, that is none of `any` nor, by its path, of `words`.
fn all_known(v: &Json, any: &[&str], words: &[&str], at: &str) -> Option<Odd> {
    let (_, why) = words_known(v, any, words, "", at).err()?;
    let (at, why) = why.split_once(": ").unwrap_or((at, &why));
    Some((at.to_owned(), why.to_owned()))
}

/// The first word of `v`, one of `group`, whose value is none of those it takes ([`VALUES`]).
fn new_value(v: &Json, group: &str, at: &str) -> Option<Odd> {
    let own = VALUES.iter().filter(|(g, _, _)| *g == group);
    own.filter_map(|(_, word, takes)| {
        let value = word.split('.').try_fold(v, |v, k| v.get(k))?.str()?;
        let known = takes.join(", ");
        let why = format!("this world does not know this value; it knows {known}");
        (!takes.contains(&value)).then(|| (format!("{at}.{word}.{value}"), why))
    })
    .next()
}

/// The first unknown word of the effects of `v`, an act or a stage of one: a change this version doesn't make, or a word
/// of one it does.
fn in_effects(v: &Json, at: &str) -> Option<Odd> {
    let list = v.get("effects").and_then(Json::arr).unwrap_or(&[]);
    list.iter().enumerate().find_map(|(i, e)| {
        let (change, word) = RUN_ALL_THE_SAME;
        let links = e.get("change").and_then(Json::str) == Some(change);
        let beside = &[word][..usize::from(links)];
        let at = format!("{at}.effects.{i}");
        named(e, "change", &ANY_EFFECT_WORDS, &EFFECT_WORDS, beside, &at)
    })
}

/// The word for which a role is refused that act `f` takes, or offers a thing to (#10932): one of its effects ties
/// somebody to the thing by that role's link, or is an `offer` to whoever holds it. An act that only leaves a role does
/// neither.
fn takes_a_role(f: &Json, roles: &[(String, Json)]) -> Option<Json> {
    let stages = f.get("stages").and_then(Json::arr).unwrap_or(&[]);
    std::iter::once(f)
        .chain(stages)
        .flat_map(|v| v.get("effects").and_then(Json::arr).unwrap_or(&[]))
        .filter_map(|e| match e.get("change")?.str()? {
            "link" => e.get("link")?.str(),
            "offer" => e.get("to")?.get("link")?.str(),
            _ => None,
        })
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinds::defined::{canonical, full_name, read, read_given, read_new, stored};
    use crate::rules::json;
    use std::collections::{BTreeMap, BTreeSet};

    /// A game table: two seats, a host and guests, an act for each and one that takes the guest's place.
    fn table(section: &str, host: &str, forms: &str) -> String {
        format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:table", "owner": "thing",{section}
                "state": {{"lit": {{"n": 28, "type": "bool", "default": false, "audience": {{"rule": "everyone"}}}}}},
                "links": {{"host": {{"n": 1, "from": "body", "most": 1}}, "guest": {{"n": 2, "from": "body", "most": 2}}}},
                "slots": {{"top": {{"admits": "body", "most": 1, "at_mm": [0, 450, 0]}}}},
                "geometry": {{"bounds_mm": [900, 900, 900]}},
                "roles": {{"host": {{"need": "required", "places": {{"in": "here", "within_mm": 3000}}{host}}},
                          "guest": {{"need": "optional", "places": {{"in": "here", "within_mm": 3000}}}}, "lasts_s": 90}},
                "forms": {{"light": {{"who": "anyone", "starts": "act", "needs": [], "steps": [],
                                    "effects": [{{"change": "set", "field": "lit", "to": true}}]}},
                          "play": {{"who": "anyone", "starts": "act", "needs": [], "steps": [],
                                   "effects": [{{"change": "link", "link": "guest", "from": "actor"}}]}}{forms}}}}}"#
        )
    }

    fn held(text: &str) -> crate::kinds::defined::Defined {
        let d = read(text.as_bytes(), &|_| false).unwrap_or_else(|e| panic!("{e:?}: {text}"));
        // What names it is all it says: the bytes a newer version wrote, and their hash.
        let sent = canonical(&json::parse(text).unwrap()).unwrap();
        assert_eq!(d.bytes, sent.to_json().into_bytes());
        assert_eq!(d.full, full_name("yard:table", &d.bytes));
        assert!(stored(&d.full, &d.bytes).is_some_and(|s| s.full == d.full));
        d
    }

    fn all(e: &Json) -> Vec<&str> {
        words(e).collect()
    }

    /// #11180: a record a world holds keeps its bytes, its name and what it knows; a new one, or one a file brings, is
    /// refused for the same word as ever.
    #[test]
    fn a_word_nobody_knows_is_kept_where_a_world_holds_it_and_refused_where_somebody_defines_it() {
        let plain = held(&table("", "", ""));
        assert_eq!(all(&plain.entry), [""; 0]);
        assert_eq!(plain.entry.get(KEY), None);
        for (text, word) in [
            (table(r#" "sparks": {"every_us": 5},"#, "", ""), "sparks"),
            (table(r#" "newer": {"words": []},"#, "", ""), "newer"),
            (
                table(
                    r#" "crew": {"carry_mm": [[0, 0, 0], [0, 0, 1]], "lift_mm": 3},"#,
                    "",
                    "",
                ),
                "crew.lift_mm",
            ),
            (
                table(r#" "vehicle": {"ground": "level", "tows": 1},"#, "", ""),
                "vehicle.tows",
            ),
            (
                table(
                    r#" "vehicle": {"speed_mm_s": 1000, "ground": "ice"},"#,
                    "",
                    "",
                ),
                "vehicle.ground",
            ),
            (
                table("", r#", "lent": {"slot": "top"}"#, ""),
                "roles.host.lent",
            ),
        ] {
            let d = held(&text);
            assert_eq!(all(&d.entry), [word]);
            assert_ne!(d.full, plain.full, "{word}");
            assert_eq!(d.kind, plain.kind, "{word}: the same rules");
            for refuses in [read_given, read_new] {
                let (name, why) = refuses(text.as_bytes(), &|_| false).unwrap_err();
                assert_eq!(name, "kind.invalid", "{word}: {why}");
                assert!(
                    why.contains(word.rsplit('.').next().unwrap()),
                    "{word}: {why}"
                );
            }
        }
    }

    /// Only what has the word is refused: a section refuses nothing, a role itself and each act that takes it, an act
    /// itself alone.
    #[test]
    fn an_act_or_a_role_is_refused_for_its_own_word_and_no_other() {
        let roles = |e: &Json| {
            of_roles(e)
                .map(|(r, w)| (r.to_owned(), w.to_owned()))
                .collect::<Vec<_>>()
        };
        let e = held(&table(r#" "sparks": {},"#, "", "")).entry;
        assert_eq!(
            (of_act(&e, "light"), of_act(&e, "play"), roles(&e)),
            (None, None, vec![])
        );
        assert_eq!(e.get("sparks"), None, "nobody reads half of it");

        let e = held(&table("", r#", "lent": 1"#, "")).entry;
        assert_eq!(
            roles(&e),
            [("host".to_owned(), "roles.host.lent".to_owned())]
        );
        assert_eq!((of_act(&e, "light"), of_act(&e, "play")), (None, None));

        // What a role is handed (#10932) is known; a word of it that isn't is the role's, and the act's that hands it.
        let handed = |more: &str| {
            let handed = format!(r#", "handed": {{"kinds": ["yard:jug"], "by": "guest"{more}}}"#);
            let hands_on = r#", "new": {"who": {"link": "guest"}, "starts": "act",
                "needs": [{"need": "hand", "holds": "yard:jug"}],
                "effects": [{"change": "offer", "what": {"held": "yard:jug"}, "to": {"link": "host"}}]}"#;
            held(&table("", &handed, hands_on)).entry
        };
        assert_eq!(handed("").get(KEY), None);
        let e = handed(r#", "most": 2"#);
        assert_eq!(
            roles(&e),
            [("host".to_owned(), "roles.host.handed.most".to_owned())]
        );
        assert_eq!(of_act(&e, "new"), Some("roles.host.handed.most"));
        assert_eq!((of_act(&e, "light"), of_act(&e, "play")), (None, None));

        // A line that is no role may be a limit of every role.
        let line =
            table("", "", "").replace(r#""lasts_s": 90"#, r#""lasts_s": 90, "least_age": 3"#);
        let e = held(&line).entry;
        assert_eq!(
            roles(&e)
                .iter()
                .map(|(r, _)| r.as_str())
                .collect::<BTreeSet<_>>(),
            ["guest", "host"].into()
        );
        assert_eq!(of_act(&e, "play"), Some("roles.least_age"));
        assert_eq!(e.get("roles").and_then(|r| r.get("least_age")), None);
        assert_eq!(of_act(&e, "light"), None);

        let act = |f: &str| format!(r#", "new": {f}"#);
        for (form, word) in [
            (
                r#"{"who": "anyone", "starts": "act", "effects": [], "once_a": "day"}"#,
                "once_a",
            ),
            (
                r#"{"who": "anyone", "starts": "act", "takes": {"n": {"type": "count", "least": 2}}}"#,
                "takes.n.least",
            ),
            (
                r#"{"who": "anyone", "starts": "act", "needs": [{"need": "hand", "free": true, "gloved": true}]}"#,
                "needs.0.gloved",
            ),
            (
                r#"{"who": "anyone", "starts": "act", "needs": [{"need": "daylight"}]}"#,
                "needs.0.need.daylight",
            ),
            (
                r#"{"who": "anyone", "starts": "act", "steps": [{"step": "move", "move": "wave", "softly": true}]}"#,
                "steps.0.softly",
            ),
            (
                r#"{"who": "anyone", "starts": "act", "steps": [{"step": "wait", "us": 5}, {"step": "swim_to"}]}"#,
                "steps.1.step.swim_to",
            ),
            (
                r#"{"who": "anyone", "starts": "act", "effects": [{"change": "lend", "what": "this"}]}"#,
                "effects.0.change.lend",
            ),
            (
                r#"{"who": "anyone", "starts": "act", "effects": [{"change": "set", "field": "lit", "to": true, "until": 5}]}"#,
                "effects.0.until",
            ),
            (
                r#"{"who": "anyone", "starts": "act", "stage": "lit", "stages": [{"effects": [], "pause": 1}]}"#,
                "stages.0.pause",
            ),
        ] {
            let e = held(&table("", "", &act(form))).entry;
            let at = format!("forms.new.{word}");
            assert_eq!(of_act(&e, "new"), Some(at.as_str()));
            assert_eq!(
                (of_act(&e, "light"), of_act(&e, "play"), roles(&e)),
                (None, None, vec![])
            );
            assert_eq!(all(&e), [at.as_str()]);
        }
        // Both at once.
        let both = held(&table(
            "",
            r#", "lent": 1"#,
            &act(r#"{"who": "anyone", "starts": "act", "effects": [{"change": "lend"}]}"#),
        ));
        assert_eq!(
            all(&both.entry),
            ["roles.host.lent", "forms.new.effects.0.change.lend"]
        );
    }

    /// #11180: a word is known where this version reads it, not everywhere: one another need, step, argument or function has
    /// is as unknown there as any, and so is a new value of a word that takes only some.
    #[test]
    fn a_word_of_one_need_or_step_is_unknown_at_another() {
        let act = |f: &str| format!(r#", "new": {{"who": "anyone", "starts": "act", {f}}}"#);
        for (form, word) in [
            (
                r#""needs": [{"need": "linked", "link": "guest", "at_least": 2}]"#,
                "needs.0.at_least",
            ),
            (
                r#""needs": [{"need": "within_reach", "point": "top", "is": 3}]"#,
                "needs.0.is",
            ),
            (
                r#""needs": [{"need": "state", "field": "lit", "not": {"field": "old"}}]"#,
                "needs.0.not.field",
            ),
            (
                r#""needs": [{"need": "linked", "link": "guest", "end": "neighbour"}]"#,
                "needs.0.end.neighbour",
            ),
            (
                r#""steps": [{"step": "wait", "us": 5, "toward": {"arg": "a"}}]"#,
                "steps.0.toward",
            ),
            (
                r#""steps": [{"step": "sit", "slot": {"arg": "a", "nearest": true}}]"#,
                "steps.0.slot.nearest",
            ),
            (
                r#""steps": [{"step": "put", "place": {"at": "on", "tilt": 5}}]"#,
                "steps.0.place.tilt",
            ),
            (
                r#""takes": {"a": {"type": "count", "of": [1, 2]}}"#,
                "takes.a.of",
            ),
            (
                r#""takes": {"a": {"type": "colour"}}"#,
                "takes.a.type.colour",
            ),
            (
                r#""takes": {"a": {"type": "slot", "select": {"of": "free_slots", "order": "quietest"}}}"#,
                "takes.a.select.order.quietest",
            ),
            (
                r#""takes": {"a": {"type": "thing", "select": {"of": "things", "tinted": "red"}}}"#,
                "takes.a.select.tinted",
            ),
            (
                r#""hatch": {"module": "prov-1220", "reads": [{"field": "lit", "at": 1}]}"#,
                "hatch.reads.0.at",
            ),
        ] {
            let e = held(&table("", "", &act(form))).entry;
            let at = format!("forms.new.{word}");
            assert_eq!(of_act(&e, "new"), Some(at.as_str()));
            assert_eq!(of_act(&e, "light"), None);
        }
        for (form, word) in [
            (
                r#"{"who": {"link": "guest", "or": "host"}, "starts": "act"}"#,
                "who.or",
            ),
            (r#"{"who": "neighbour", "starts": "act"}"#, "who.neighbour"),
            (r#"{"who": "anyone", "starts": "rain"}"#, "starts.rain"),
        ] {
            let e = held(&table("", "", &format!(r#", "new": {form}"#))).entry;
            assert_eq!(
                of_act(&e, "new"),
                Some(format!("forms.new.{word}").as_str())
            );
        }
    }

    /// The words are the entry check's (`tools/entry/act-words.test.mjs` holds that side to the same file), and those
    /// only the engine reads stand there as such.
    #[test]
    fn i11180_the_words_are_the_entry_checks() {
        type Words = BTreeMap<String, BTreeSet<String>>;
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let at = root.join("packages/form-rules/cases/words/acts.json");
        let doc = json::parse(&std::fs::read_to_string(at).unwrap()).unwrap();
        let set = |v: &Json| -> BTreeSet<String> {
            let all = v.arr().unwrap().iter();
            all.map(|w| w.str().unwrap().to_owned()).collect()
        };
        let each = |v: Option<&Json>| -> Words {
            let all = v.and_then(Json::obj).unwrap_or(&[]).iter();
            all.map(|(k, v)| (k.clone(), set(v))).collect()
        };
        let own = |words: &[&str]| -> BTreeSet<String> {
            words.iter().map(|w| (*w).to_owned()).collect()
        };
        for (of, ours) in [
            ("act", &ACT_WORDS[..]),
            ("stage", &STAGE_WORDS),
            ("hatch", &HATCH),
            ("select", &SELECT),
            ("slot", &SLOT),
            ("link", &LINK),
            ("field", &FIELD),
            ("audience", &AUDIENCE),
        ] {
            assert_eq!(own(ours), set(doc.get(of).expect(of)), "{of}");
        }
        for (of, ours) in [("take", &TAKE[..]), ("need", &NEED), ("step", &STEP)] {
            let mut listed = each(doc.get(of));
            for (name, words) in each(doc.get("engine").and_then(|e| e.get(of))) {
                listed.entry(name).or_default().extend(words);
            }
            let ours: Words = (ours.iter())
                .map(|(name, words)| ((*name).to_owned(), own(words)))
                .collect();
            assert_eq!(ours, listed, "{of}");
        }
        let mut listed = 0;
        for (group, words) in doc.get("values").and_then(Json::obj).unwrap() {
            for (word, takes) in each(Some(words)) {
                let ours = VALUES.iter().find(|(g, w, _)| g == group && *w == word);
                assert_eq!(ours.map(|o| own(o.2)), Some(takes), "{group}.{word}");
                listed += 1;
            }
        }
        assert_eq!(listed, VALUES.len());
        // The needs the rules know.
        let needs = NEED.map(|(name, _)| name);
        assert_eq!(own(&needs), own(&crate::rules::NEEDS));
    }

    /// #11180: a word of a slot, a link, a field or an audience is written down and refuses nothing.
    #[test]
    fn a_new_word_beside_the_acts_is_said_and_refuses_nothing() {
        let text = table("", "", "")
            .replace(
                r#""most": 1, "at_mm""#,
                r#""most": 1, "tallest_mm": 9, "at_mm""#,
            )
            .replace(
                r#"{"rule": "everyone"}"#,
                r#"{"rule": "everyone", "but": "guest"}"#,
            );
        let e = held(&text).entry;
        let said = ["slots.top.tallest_mm", "state.lit.audience.but"];
        assert_eq!(all(&e), said);
        assert_eq!((of_act(&e, "light"), of_act(&e, "play")), (None, None));
        assert_eq!(of_roles(&e).count(), 0);
    }

    /// A new definition is refused for such a word of an act at any depth, and told what is known there.
    #[test]
    fn a_new_definition_is_told_what_is_known_where_the_word_stands() {
        let act = r#", "new": {"who": "anyone", "starts": "act", "steps": [{"step": "wait", "us": 5, "at": "top"}]}"#;
        let (name, why) = read_new(table("", "", act).as_bytes(), &|_| false).unwrap_err();
        assert_eq!(name, "kind.invalid");
        assert!(why.contains("forms.new.steps.0.at: "), "{why}");
        assert!(why.ends_with("here it knows step, us"), "{why}");
    }

    /// #12143: a word a place doesn't know is refused in a new definition, by the place's name; a stored one is read
    /// past it, as ever.
    #[test]
    fn a_new_place_with_a_word_it_does_not_know_is_refused_by_its_name() {
        let with = |more: &str| {
            table("", "", "").replace(
                r#""most": 1, "at_mm""#,
                &format!(r#""most": 1, {more}"at_mm""#),
            )
        };
        let new = |text: &str| read_new(text.as_bytes(), &|_| false).map(|_| ());
        assert_eq!(new(&with("")), Ok(()));
        let (name, why) = new(&with(r#""part": "wheel", "#)).unwrap_err();
        assert_eq!(name, "kind.invalid");
        assert!(
            why.starts_with("slots.top.part: a place stays where it is"),
            "{why}"
        );
        let (_, why) = new(&with(r#""tallest_mm": 9, "#)).unwrap_err();
        assert!(
            why.starts_with("slots.top.tallest_mm: this world does not know"),
            "{why}"
        );
        let stored = held(&with(r#""part": "wheel", "#)).entry;
        assert_eq!(all(&stored), ["slots.top.part"]);
    }

    /// No kind of the library has a word that isn't on the lists.
    #[test]
    fn every_act_of_the_library_is_known() {
        let mut dirs =
            vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds")];
        let mut asked = 0;
        while let Some(dir) = dirs.pop() {
            for f in std::fs::read_dir(dir).unwrap() {
                let at = f.unwrap().path();
                if at.is_dir() {
                    dirs.push(at);
                } else if at.extension().is_some_and(|x| x == "json") {
                    let e = json::parse(&std::fs::read_to_string(&at).unwrap()).unwrap();
                    assert_eq!(beside_acts(&e), [""; 0], "{}", at.display());
                    for (form, f) in e.get("forms").and_then(Json::obj).unwrap_or(&[]) {
                        assert_eq!(in_act(f, form), None, "{}", at.display());
                        asked += 1;
                    }
                }
            }
        }
        assert!(asked > 300, "{asked}");
    }

    #[test]
    fn a_word_is_shown_by_its_start_and_as_a_name() {
        assert_eq!(shown("roles.host.handed"), "roles.host.handed");
        assert_eq!(shown("a\nb \"c\""), "a?b??c?");
        assert_eq!(shown(&"x".repeat(5_000)).len(), 80);
        assert!(says("play", "forms.play.once_a").contains("newer version"));
    }
}
