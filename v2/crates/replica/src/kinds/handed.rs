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
    if words.len() != 2 || !words.iter().all(|(k, _)| k == "kinds" || k == "by") {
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

/// What effect `e` of `form` offers and to which role: the kind held and the link's name. Refused where the effect is
/// not whole, the form is no member's act, takes its actor out of a role, or does not need the kind in a hand, or the
/// role does not say that it is handed that kind by the actor's role.
pub fn offered<'a>(entry: &Json, form: &Json, e: &'a Json) -> Result<(&'a str, &'a str), Wrong> {
    let Some(held) = only(e.get("what"), "held").filter(|k| k.contains(':')) else {
        return wrong(
            "what",
            "{\"held\": <kind>}: what the actor holds of a kind",
        );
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
            format!("the form needs {{\"need\": \"hand\", \"holds\": \"{}\"}}", plain(held)),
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
    Ok((held, to))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::json;

    /// A kitchen: a filler hands dumplings to the boiler, with one spot replaced.
    fn kitchen(from: &str, to: &str) -> Json {
        let whole = r#"{"kind":"mine:kitchen",
            "links":{"filler":{"n":1,"from":"body","most":2},"boiler":{"n":2,"from":"body","most":1},
                     "guest":{"n":3,"from":"body","most":2},"soup":{"n":4,"from":"thing","most":1}},
            "roles":{"filler":{"need":"optional"},"guest":{"need":"optional"},
                     "boiler":{"need":"optional","handed":{"kinds":["mine:dumpling"],"by":"filler"}}},
            "forms":{"hand_on":{"who":{"link":"filler"},"starts":"act",
                "needs":[{"need":"hand","holds":"mine:dumpling"}],"steps":[],
                "effects":[{"change":"offer","what":{"held":"mine:dumpling"},"to":{"link":"boiler"},"event":"offered"}]}}}"#;
        assert!(from.is_empty() || whole.contains(from), "{from}");
        json::parse(&whole.replacen(from, to, 1)).unwrap()
    }

    fn asked(k: &Json) -> Result<(String, String), Wrong> {
        let form = k.get("forms").unwrap().get("hand_on").unwrap();
        let e = &form.get("effects").unwrap().arr().unwrap()[0];
        offered(k, form, e).map(|(a, b)| (a.to_owned(), b.to_owned()))
    }

    #[test]
    fn i10932_a_step_offers_only_to_a_role_that_says_it_is_handed_that_kind_by_the_givers_role() {
        let whole = kitchen("", "");
        assert_eq!(
            asked(&whole),
            Ok(("mine:dumpling".to_owned(), "boiler".to_owned()))
        );
        for (from, to, at) in [
            // the role says nothing, another kind, or another giver
            (r#","handed":{"kinds":["mine:dumpling"],"by":"filler"}"#, "", "to"),
            (r#""kinds":["mine:dumpling"]"#, r#""kinds":["mine:knife"]"#, "to"),
            (r#""by":"filler""#, r#""by":"guest""#, "to"),
            // a role that does not take it, one there is not, and no role at all
            (r#""to":{"link":"boiler"}"#, r#""to":{"link":"guest"}"#, "to"),
            (r#""to":{"link":"boiler"}"#, r#""to":{"link":"soup"}"#, "to"),
            (r#""to":{"link":"boiler"}"#, r#""to":"everyone""#, "to"),
            // anyone's act
            (r#""who":{"link":"filler"}"#, r#""who":"anyone""#, "to"),
            // nothing in the hand
            (r#""needs":[{"need":"hand","holds":"mine:dumpling"}]"#, r#""needs":[]"#, "what"),
            (r#""what":{"held":"mine:dumpling"}"#, r#""what":"this""#, "what"),
            // a leave
            (
                r#""event":"offered"}"#,
                r#""event":"offered"},{"change":"unlink","link":"filler","from":"actor","event":"left"}"#,
                "to",
            ),
        ] {
            let got = asked(&kitchen(from, to));
            assert_eq!(got.as_ref().map_err(|(p, _)| p.as_str()), Err(at), "{to}: {got:?}");
        }
    }

    #[test]
    fn i10932_what_a_role_is_handed_names_kinds_and_a_link_from_a_body() {
        let at = |handed: &str| {
            let k = kitchen("", "");
            role_checked(&k, &json::parse(handed).unwrap()).map_err(|(p, _)| p)
        };
        assert_eq!(at(r#"{"kinds":["mine:dumpling"],"by":"filler"}"#), Ok(()));
        for (handed, p) in [
            (r#""mine:dumpling""#, ""),
            (r#"{"kinds":["mine:dumpling"]}"#, ""),
            (r#"{"kinds":["mine:dumpling"],"by":"filler","always":true}"#, ""),
            (r#"{"kinds":[],"by":"filler"}"#, ".kinds"),
            (r#"{"kinds":["mine:dumpling","knife"],"by":"filler"}"#, ".kinds.1"),
            (r#"{"kinds":["mine:dumpling"],"by":"soup"}"#, ".by"),
            (r#"{"kinds":["mine:dumpling"],"by":"nobody"}"#, ".by"),
        ] {
            assert_eq!(at(handed), Err(p.to_owned()), "{handed}");
        }
    }
}
