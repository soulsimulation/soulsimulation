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
use crate::rules::NEEDS;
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
/// The steps there are. The entry check takes no `lie`, which the engine makes.
const STEPS: [&str; 10] = [
    "walk_to", "sit", "lie", "rise", "move", "take", "put", "use_held", "wait", "settle",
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
    // Each of `list`, needs or steps: its name under `key`, then its other words.
    let each = |v: &Json, list: &str, key: &str, names: &[&str], words: &[&str], at: &str| {
        let all = v.get(list).and_then(Json::arr).unwrap_or(&[]);
        all.iter().enumerate().find_map(|(i, x)| {
            let at = format!("{at}.{list}.{i}");
            let name = x.get(key).and_then(Json::str);
            let new = name.filter(|n| !names.contains(n));
            new.map(|n| format!("{at}.{key}.{n}"))
                .or_else(|| odd(x, words, &at))
        })
    };
    let does = |v: &Json, at: &str| {
        each(v, "steps", "step", &STEPS, &STEP, at).or_else(|| in_effects(v, at))
    };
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
        .or_else(|| each(f, "needs", "need", &NEEDS, &NEED, at))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinds::defined::{canonical, full_name, read, read_given, read_new, stored};
    use crate::rules::json;
    use std::collections::BTreeSet;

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
                table("", r#", "handed": {"slot": "top"}"#, ""),
                "roles.host.handed",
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

        let e = held(&table("", r#", "handed": 1"#, "")).entry;
        assert_eq!(
            roles(&e),
            [("host".to_owned(), "roles.host.handed".to_owned())]
        );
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
                r#"{"who": "anyone", "starts": "act", "effects": [{"change": "offer", "what": "this"}]}"#,
                "effects.0.change.offer",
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
        // Both at once, as #11170 will write them.
        let both = held(&table(
            "",
            r#", "handed": 1"#,
            &act(r#"{"who": "anyone", "starts": "act", "effects": [{"change": "offer"}]}"#),
        ));
        assert_eq!(
            all(&both.entry),
            ["roles.host.handed", "forms.new.effects.0.change.offer"]
        );
    }

    /// #11180: a word is known where this version reads it, not everywhere: one another need, step, argument or function has
    /// is as unknown there as any, and so is a new value of a word that takes only some.
    #[test]
    fn a_word_of_one_need_or_step_is_unknown_at_another() {
        let act = |f: &str| format!(r#", "new": {{"who": "anyone", "starts": "act", {f}}}"#);
        for (form, word) in [
            (r#""needs": [{"need": "linked", "link": "guest", "at_least": 2}]"#, "needs.0.at_least"),
            (r#""needs": [{"need": "within_reach", "point": "top", "is": 3}]"#, "needs.0.is"),
            (r#""needs": [{"need": "state", "field": "lit", "not": {"field": "old"}}]"#, "needs.0.not.field"),
            (r#""needs": [{"need": "linked", "link": "guest", "end": "neighbour"}]"#, "needs.0.end.neighbour"),
            (r#""steps": [{"step": "wait", "us": 5, "toward": {"arg": "a"}}]"#, "steps.0.toward"),
            (r#""steps": [{"step": "sit", "slot": {"arg": "a", "nearest": true}}]"#, "steps.0.slot.nearest"),
            (r#""steps": [{"step": "put", "place": {"at": "on", "tilt": 5}}]"#, "steps.0.place.tilt"),
            (r#""takes": {"a": {"type": "count", "of": [1, 2]}}"#, "takes.a.of"),
            (r#""takes": {"a": {"type": "colour"}}"#, "takes.a.type.colour"),
            (r#""takes": {"a": {"type": "slot", "select": {"of": "free_slots", "order": "quietest"}}}"#, "takes.a.select.order.quietest"),
            (r#""takes": {"a": {"type": "thing", "select": {"of": "things", "tinted": "red"}}}"#, "takes.a.select.tinted"),
            (r#""hatch": {"module": "prov-1220", "reads": [{"field": "lit", "at": 1}]}"#, "hatch.reads.0.at"),
        ] {
            let e = held(&table("", "", &act(form))).entry;
            let at = format!("forms.new.{word}");
            assert_eq!(of_act(&e, "new"), Some(at.as_str()));
            assert_eq!(of_act(&e, "light"), None);
        }
        for (form, word) in [
            (r#"{"who": {"link": "guest", "or": "host"}, "starts": "act"}"#, "who.or"),
            (r#"{"who": "neighbour", "starts": "act"}"#, "who.neighbour"),
            (r#"{"who": "anyone", "starts": "rain"}"#, "starts.rain"),
        ] {
            let e = held(&table("", "", &format!(r#", "new": {form}"#))).entry;
            assert_eq!(of_act(&e, "new"), Some(format!("forms.new.{word}").as_str()));
        }
    }

    /// The words are the entry check's (`tools/entry/act-words.test.mjs` holds that side to the same file).
    #[test]
    fn i11180_the_words_are_the_entry_checks() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let at = root.join("packages/form-rules/cases/words/acts.json");
        let doc = json::parse(&std::fs::read_to_string(at).unwrap()).unwrap();
        let listed = |of: &str| -> BTreeSet<String> {
            let list = doc.get("words").and_then(|w| w.get(of)?.arr()).expect(of);
            list.iter()
                .filter_map(Json::str)
                .map(str::to_owned)
                .collect()
        };
        for (of, ours) in [
            ("act", &ACT[..]),
            ("stage", &STAGE),
            ("take", &TAKE),
            ("need", &NEED),
            ("step", &STEP),
            ("needs", &NEEDS),
            ("steps", &STEPS),
        ] {
            let ours = ours.iter().filter(|w| (of, **w) != ("steps", "lie"));
            let ours: BTreeSet<_> = ours.map(|w| (*w).to_owned()).collect();
            assert_eq!(ours, listed(of), "{of}");
        }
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
