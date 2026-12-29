//! #11112: a new definition's acts are made of words this world reads, and each does something. The world passes over a
//! word it does not know, so an act with `stepps` for `steps` was taken, did nothing and was answered `done`.
//!
//! Only a new definition is asked ([`super::defined::read_new`]): a record a world holds from before is read as it was,
//! so that world still starts. The words inside an effect are `effect_words_checked`'s.

use crate::rules::json::Value as Json;

/// Every word of an act (`forms.<name>`): who may do it and how it begins, what it takes and needs, what it does.
pub const ACT_WORDS: [&str; 11] = [
    "who",
    "starts",
    "takes",
    "needs",
    "steps",
    "effects",
    "stage",
    "stages",
    "hatch",
    "ends",
    "either_way",
];
/// Every word of one of an act's `stages`.
pub const STAGE_WORDS: [&str; 2] = ["steps", "effects"];

/// Refused `kind.invalid`, by where it stands: a word of an act or of a stage that is none of [`ACT_WORDS`] or
/// [`STAGE_WORDS`], with the nearest one; an act with no step, effect, stage, hatch or `ends`; and what an act with stages can't
/// carry, for which it would be refused each time it is done.
pub fn acts_worded(entry: &Json) -> Result<(), (&'static str, String)> {
    let no = |at: &str, why: &str| Err(("kind.invalid", format!("{at}: {why}")));
    let some = |f: &Json, k: &str| f.get(k).and_then(Json::arr).is_some_and(|a| !a.is_empty());
    for (form, f) in entry.get("forms").and_then(Json::obj).unwrap_or(&[]) {
        let at = format!("forms.{form}");
        words_of(f, &ACT_WORDS, &at, "an act")?;
        if f.get("either_way").is_some() && !two_ends(f) {
            return no(
                &format!("{at}.either_way"),
                "true, for an act of two walks: to one end of the thing (\"walk_to\" a point) and to the other",
            );
        }
        let Some(stages) = f.get("stages") else {
            let does = some(f, "steps") || some(f, "effects");
            if !does && f.get("hatch").is_none() && f.get("ends").is_none() {
                return no(
                    &at,
                    "this act would do nothing: give it steps, effects or both, or leave it out",
                );
            }
            if f.get("stage").is_some() {
                return no(
                    &format!("{at}.stage"),
                    "names the field that counts an act's stages, and this act has no \"stages\"",
                );
            }
            continue;
        };
        for (i, stage) in stages.arr().unwrap_or(&[]).iter().enumerate() {
            words_of(stage, &STAGE_WORDS, &format!("{at}.stages.{i}"), "a stage")?;
        }
        let does = |s: &Json| some(s, "steps") || some(s, "effects");
        let Some(stages) = stages.arr().filter(|s| s.iter().any(does)) else {
            return no(
                &format!("{at}.stages"),
                "is a list of one stage or more, each with its own steps and effects",
            );
        };
        for k in ["steps", "effects", "hatch", "ends"] {
            if some(f, k) || (matches!(k, "hatch" | "ends") && f.get(k).is_some()) {
                return no(
                    &format!("{at}.{k}"),
                    "an act with \"stages\" does only what its stages say: their steps and effects",
                );
            }
        }
        if on_a_timer(entry, form, f) {
            return no(
                &format!("{at}.stages"),
                "an act a timer starts has steps and effects, no stages",
            );
        }
        let field = f.get("stage").and_then(Json::str).unwrap_or_default();
        let kind = entry.get("state").and_then(|s| s.get(field)?.get("type"));
        if kind.and_then(Json::str) != Some("int") {
            return no(
                &format!("{at}.stage"),
                "names the \"int\" field of this kind that counts the stages done",
            );
        }
        for (i, stage) in stages.iter().enumerate() {
            let at = format!("{at}.stages.{i}");
            let effects = stage.get("effects").and_then(Json::arr).unwrap_or(&[]);
            for (j, e) in effects.iter().enumerate() {
                let set = e.get("change").and_then(Json::str) == Some("set");
                if !set || e.get("to").is_none() || e.get("rate").is_some() {
                    return no(
                        &format!("{at}.effects.{j}"),
                        "a stage's effect sets a field to a value (\"change\": \"set\", \"to\"), nothing else",
                    );
                }
            }
        }
    }
    Ok(())
}

/// Whether act `f` says it is walked either way and is two walks, to two named points (#11808).
fn two_ends(f: &Json) -> bool {
    let to = |s: &Json| match s.get("step").and_then(Json::str) {
        Some("walk_to") => s.get("point").and_then(Json::str).map(str::to_owned),
        _ => None,
    };
    let ends: Vec<_> = (f.get("steps").and_then(Json::arr).unwrap_or(&[]).iter())
        .map(to)
        .collect();
    f.get("either_way") == Some(&Json::Bool(true))
        && matches!(&ends[..], [Some(a), Some(b)] if a != b)
}

/// Whether a timer starts act `f`, named `form`: it says so, or an act of the entry sets a timer for it.
fn on_a_timer(entry: &Json, form: &str, f: &Json) -> bool {
    let is = |v: &Json, k: &str, to: &str| v.get(k).and_then(Json::str) == Some(to);
    let forms = entry.get("forms").and_then(Json::obj).unwrap_or(&[]);
    let mut effects = (forms.iter())
        .filter_map(|(_, f)| f.get("effects").and_then(Json::arr))
        .flatten();
    is(f, "starts", "timer") || effects.any(|e| is(e, "change", "timer") && is(e, "form", form))
}

/// Each word of `v`, `what` at `at`, is one of `words`.
fn words_of(v: &Json, words: &[&str], at: &str, what: &str) -> Result<(), (&'static str, String)> {
    let mut own = v.obj().unwrap_or(&[]).iter().map(|(k, _)| k.as_str());
    let Some(word) = own.find(|k| !words.contains(k)) else {
        return Ok(());
    };
    // A long one is shown by its start, so the rest is still in the words however they are cut.
    let shown: String = word.chars().take(40).collect();
    let near = match nearest(word, words) {
        Some(w) => format!("; did you mean \"{w}\"?"),
        None => ".".to_owned(),
    };
    let known = words.join(", ");
    Err((
        "kind.invalid",
        format!(
            "{at}.{shown}: this world does not know the word \"{shown}\"{near} The words of {what}: {known}"
        ),
    ))
}

/// The one of `words` that `word` is a slip of: two letters off at most, and fewer than half of its own.
fn nearest<'w>(word: &str, words: &[&'w str]) -> Option<&'w str> {
    // no word here is so long that a longer one could be a slip of it
    let sent: Vec<char> = (word.chars().take(24))
        .flat_map(char::to_lowercase)
        .collect();
    let (off, w) = (words.iter())
        .map(|w| (letters_off(&sent, &w.chars().collect::<Vec<_>>()), *w))
        .min_by_key(|(off, _)| *off)?;
    (off <= 2 && off * 2 < w.len()).then_some(w)
}

/// How many letters are to be added, left out, changed or swapped with the next to make `b` of `a`.
fn letters_off(a: &[char], b: &[char]) -> usize {
    let mut rows = vec![(0..=b.len()).collect::<Vec<usize>>()];
    for i in 1..=a.len() {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let changed = usize::from(a[i - 1] != b[j - 1]);
            let mut off = (rows[i - 1][j] + 1)
                .min(row[j - 1] + 1)
                .min(rows[i - 1][j - 1] + changed);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                off = off.min(rows[i - 2][j - 2] + 1);
            }
            row.push(off);
        }
        rows.push(row);
    }
    rows[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinds::defined::{read, read_new, stored};
    use crate::rules::json::parse;

    const SET: &str = r#"[{"change": "set", "field": "full", "to": true}]"#;
    const WAIT: &str = r#"[{"step": "wait", "us": 1000000}]"#;

    /// A press of a creator's own whose one act is `act`; `WAIT` and `SET` in it stand for the two above.
    fn press(act: &str) -> String {
        let act = act.replace("WAIT", WAIT).replace("SET", SET);
        format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:press", "owner": "thing",
              "state": {{"done": {{"n": 28, "type": "int", "unit": "count", "default": 0, "audience": {{"rule": "everyone"}}}},
                "full": {{"n": 29, "type": "bool", "default": false, "audience": {{"rule": "everyone"}}}}}},
              "forms": {{"work": {act}}}}}"#
        )
    }

    #[test]
    fn i11112_a_slip_or_an_act_that_does_nothing_is_refused_with_what_to_write() {
        for (act, at, says) in [
            (r#"{"stepps": WAIT}"#, "stepps:", "did you mean \"steps\"?"),
            (
                r#"{"steps": WAIT, "efects": SET}"#,
                "efects:",
                "did you mean \"effects\"?",
            ),
            (
                r#"{"steps": WAIT, "neesd": []}"#,
                "neesd:",
                "did you mean \"needs\"?",
            ),
            (
                r#"{"steps": WAIT, "colour": 1}"#,
                "colour:",
                "\"colour\". The words of an act: who, starts",
            ),
            (r#"{"who": "anyone"}"#, "", "would do nothing"),
            (r#"{"steps": [], "effects": []}"#, "", "would do nothing"),
            (
                r#"{"stage": "done", "stages": []}"#,
                "stages:",
                "one stage or more",
            ),
            (
                r#"{"stage": "done", "stages": [{"steps": []}]}"#,
                "stages:",
                "one stage or more",
            ),
            (
                r#"{"stage": "done", "ends": "over", "stages": [{"steps": WAIT}]}"#,
                "ends:",
                "what its stages say",
            ),
            (
                r#"{"stage": "done", "stages": [{"steps": []}, {"efects": SET}]}"#,
                "stages.1.efects:",
                "did you mean \"effects\"?",
            ),
            (r#"{"stages": [{"steps": WAIT}]}"#, "stage:", "names the"),
            (
                r#"{"stage": "full", "stages": [{"steps": WAIT}]}"#,
                "stage:",
                "names the \"int\" field",
            ),
            (
                r#"{"stage": "done", "steps": WAIT, "stages": [{"effects": SET}]}"#,
                "steps:",
                "what its stages say",
            ),
            (
                r#"{"stage": "done", "stages": [{"effects": [{"change": "remove", "what": "this"}]}]}"#,
                "stages.0.effects.0:",
                "sets a field",
            ),
            (r#"{"stage": "done", "effects": SET}"#, "stage:", "has no"),
            (
                r#"{"either_way": true, "steps": WAIT}"#,
                "either_way:",
                "an act of two walks",
            ),
            (
                r#"{"who": "world", "starts": "timer", "stage": "done", "stages": [{"effects": SET}]}"#,
                "stages:",
                "an act a timer starts has steps and effects, no stages",
            ),
            (
                r#"{"stage": "done", "stages": [{"effects": SET}]}, "wind": {"effects": [{"change": "timer", "form": "work", "after_us": 5000000}]}"#,
                "stages:",
                "an act a timer starts",
            ),
        ] {
            let (name, why) = read_new(press(act).as_bytes(), &|_| false).expect_err(act);
            assert_eq!(name, "kind.invalid", "{act}: {why}");
            let at = if at.is_empty() {
                "forms.work:".to_owned()
            } else {
                format!("forms.work.{at}")
            };
            assert!(why.starts_with(&at) && why.contains(says), "{act}: {why}");
        }
    }

    #[test]
    fn i11112_an_act_that_does_something_is_taken() {
        for act in [
            r#"{"steps": WAIT}"#,
            r#"{"steps": [], "ends": "over"}"#,
            r#"{"who": "anyone", "starts": "act", "needs": [], "steps": [], "effects": SET}"#,
            r#"{"takes": {"whom": {"type": "thing"}}, "stage": "done", "stages": [
              {"steps": [{"step": "walk_to", "point": {"arg": "whom"}}]}, {"steps": [], "effects": SET}]}"#,
        ] {
            let taken = read_new(press(act).as_bytes(), &|_| false);
            assert!(taken.is_ok(), "{act}: {:?}", taken.err());
        }
    }

    /// Only a new definition is asked: a world that holds one from before finds it as it was, and starts.
    #[test]
    fn i11112_a_stored_kind_with_an_unknown_word_is_still_read() {
        let old = press(r#"{"stepps": WAIT}"#);
        let d = read(old.as_bytes(), &|_| false).expect("a stored record is read");
        assert!(acts_worded(&d.entry).is_err(), "refused when new");
        let kept = stored(&d.full, &d.bytes).expect("found by its full name");
        assert_eq!((&kept.bytes, &kept.entry), (&d.bytes, &d.entry));
    }

    /// Every act of the library is made of these words and does something.
    #[test]
    fn i11112_the_librarys_acts_are_all_taken() {
        let mut dirs =
            vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content")];
        let (mut acts, mut bad) = (0, Vec::new());
        while let Some(dir) = dirs.pop() {
            for at in std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()) {
                if at.is_dir() {
                    dirs.push(at);
                    continue;
                }
                if at.extension().is_none_or(|x| x != "json") {
                    continue;
                }
                let Ok(entry) = parse(&std::fs::read_to_string(&at).unwrap()) else {
                    continue;
                };
                if entry.get("format").and_then(Json::str) != Some("souls-entry/1") {
                    continue;
                }
                acts += entry.get("forms").and_then(Json::obj).map_or(0, <[_]>::len);
                if let Err((_, why)) = acts_worded(&entry) {
                    bad.push(format!("{}: {why}", at.display()));
                }
            }
        }
        assert!(acts > 1_000, "{acts} acts read");
        assert!(bad.is_empty(), "{bad:#?}");
    }
}
