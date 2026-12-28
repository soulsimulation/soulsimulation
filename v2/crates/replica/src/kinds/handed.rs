//! A step of an activity that hands a thing on (#10932): the effect `offer`, and what a role says it is handed.
//! `tools/entry/format.mjs` checks the same.
//!
//! - The effect: `{"change": "offer", "what": {"held": <kind>}, "to": {"link": <role>}}`, in an act of a member
//!   (`who: {"link": <its role>}`) that needs a hand holding that kind. The world makes the actor's own give of it to
//!   whoever holds the role. It moves nothing: each of them takes it by a yes of its own.
//! - The role: `"handed": {"kinds": [<kind>], "by": <role>}`. **A role that does not say so is never asked**, so whoever
//!   joins can read what it will be offered there, and by whom.

use crate::rules::json::Value as Json;
use crate::world_model::plain;

/// The words of a role's `handed`.
pub const WORDS: [&str; 2] = ["kinds", "by"];

/// Where it is wrong, from the object asked about, and why.
pub type Wrong = (String, String);

fn wrong<T>(at: &str, why: impl Into<String>) -> Result<T, Wrong> {
    Err((at.to_owned(), why.into()))
}

/// Whether `link` is a link type of `entry` from a body.
fn from_body(entry: &Json, link: &str) -> bool {
    let def = entry.get("links").and_then(|l| l.get(link));
    def.and_then(|l| l.get("from")).and_then(Json::str) == Some("body")
}

/// The one word `key` of `v`, an object of that word alone, when it is text.
fn only<'a>(v: Option<&'a Json>, key: &str) -> Option<&'a str> {
    v.filter(|v| v.obj().is_some_and(|o| o.len() == 1))?
        .get(key)?
        .str()
}

/// A role's `handed` is `{"kinds": [<kind>, ...], "by": <a link of this kind from a body>}`.
pub fn role_checked(entry: &Json, handed: &Json) -> Result<(), Wrong> {
    let words = handed.obj().unwrap_or(&[]);
    if words.len() != 2 || !words.iter().all(|(k, _)| WORDS.contains(&k.as_str())) {
        return wrong("", "an object: {\"kinds\", \"by\"}");
    }
    let kinds = handed.get("kinds").and_then(Json::arr).unwrap_or(&[]);
    if kinds.is_empty() {
        return wrong(".kinds", "a list of kinds, never empty");
    }
    let named = |k: &Json| k.str().is_some_and(|k| k.contains(':'));
    if let Some(i) = kinds.iter().position(|k| !named(k)) {
        return wrong(&format!(".kinds.{i}"), "a kind, \"namespace:name\"");
    }
    let by = handed.get("by").and_then(Json::str);
    if !by.is_some_and(|by| from_body(entry, by)) {
        return wrong(".by", "names a role or a link of this kind, from a body");
    }
    Ok(())
}

/// What effect `e` of `form` offers: the kind held, to which role, and its actor's role. Refused where the effect is
/// not whole, the form is no member's act, takes its actor out of a role, or does not need the kind in a hand, or the
/// role does not say that it is handed that kind by the actor's role.
pub fn offered<'a>(entry: &Json, form: &'a Json, e: &'a Json) -> Result<[&'a str; 3], Wrong> {
    let Some(held) = only(e.get("what"), "held").filter(|k| k.contains(':')) else {
        return wrong("what", "{\"held\": <kind>}: what the actor holds of a kind");
    };
    let role = |r: &str| entry.get("roles").and_then(|t| t.get(r));
    let Some(to) = only(e.get("to"), "link").filter(|r| role(r).is_some() && from_body(entry, r))
    else {
        return wrong("to", "{\"link\": <a role of this kind, from a body>}");
    };
    let Some(by) = only(form.get("who"), "link") else {
        return wrong(
            "to",
            "only a member hands on: the form's who is {\"link\": <its role>}",
        );
    };
    let told = role(to).and_then(|r| r.get("handed"));
    let kinds = told.and_then(|h| h.get("kinds")).and_then(Json::arr);
    let same = |k: &Json| k.str().is_some_and(|k| plain(k) == plain(held));
    let said = kinds.is_some_and(|ks| ks.iter().any(same))
        && told.and_then(|h| h.get("by")).and_then(Json::str) == Some(by);
    if !said {
        let kind = plain(held);
        return wrong(
            "to",
            format!(
                "role \"{to}\" does not say it is handed {kind} by \"{by}\": \
                 \"handed\": {{\"kinds\": [\"{kind}\"], \"by\": \"{by}\"}}"
            ),
        );
    }
    let list = |k: &str| form.get(k).and_then(Json::arr).unwrap_or(&[]);
    let holds = |n: &Json| {
        n.get("need").and_then(Json::str) == Some("hand") && n.get("holds").is_some_and(same)
    };
    if !list("needs").iter().any(holds) {
        return wrong(
            "what",
            format!(
                "the form needs {{\"need\": \"hand\", \"holds\": \"{}\"}}",
                plain(held)
            ),
        );
    }
    let leaves = |x: &Json| {
        x.get("change").and_then(Json::str) == Some("unlink")
            && x.get("from").is_none_or(|f| f.str() == Some("actor"))
            && x.get("link").and_then(Json::str).and_then(role).is_some()
    };
    if list("effects").iter().any(leaves) {
        return wrong(
            "to",
            "a leave is always taken and hands nothing on: offer in an act before it",
        );
    }
    Ok([held, to, by])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::json;

    /// Every case is answered here as the author's tool answers it (`tools/entry/handed.test.mjs` runs the same file).
    #[test]
    fn i10932_each_case_is_answered_in_the_words_the_authors_tool_gives() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let path = root.join("packages/form-rules/cases/words/handed.json");
        let doc = json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
        let text = |c: &Json, k: &str| c.get(k).and_then(Json::str).unwrap().to_owned();
        let whole = text(&doc, "whole");
        let cases = doc.get("cases").and_then(Json::arr).unwrap();
        assert!(cases.len() > 20, "{}", cases.len());
        for c in cases {
            let (what, from, to) = (text(c, "case"), text(c, "from"), text(c, "to"));
            assert!(whole.contains(&from), "{what}");
            let entry = json::parse(&whole.replacen(&from, &to, 1)).unwrap();
            let taker = entry.get("roles").unwrap().get("boiler").unwrap();
            let handed = taker
                .get("handed")
                .map_or(Ok(()), |h| role_checked(&entry, h));
            let form = entry.get("forms").unwrap().get("hand_on").unwrap();
            let effect = &form.get("effects").unwrap().arr().unwrap()[0];
            let said = handed
                .map_err(|(at, why)| (format!("roles.boiler.handed{at}"), why))
                .and_then(|()| {
                    offered(&entry, form, effect)
                        .map(|[kind, to, by]| {
                            assert_eq!([plain(kind), to, by], ["mine:dumpling", "boiler", "filler"])
                        })
                        .map_err(|(at, why)| (format!("forms.hand_on.effects.0.{at}"), why))
                });
            let refused = c.get("refused").and_then(Json::arr).map(|r| {
                let word = |i: usize| r[i].str().unwrap().to_owned();
                (word(0), word(1))
            });
            assert_eq!(said.err(), refused, "{what}");
        }
    }
}
