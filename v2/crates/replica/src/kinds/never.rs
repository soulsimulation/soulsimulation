//! Acts that can never succeed (#11555): a record may say, in words the world knows, an act that it then refuses to every
//! Soul, each time. Whoever defines the kind is told so at once, with why and what to write instead. **Nothing is
//! refused here**: the kind is defined as it is written.
//!
//! - **Read from the record alone**, and only what is certain from it. What depends on where a thing stands, on who asks,
//!   on another thing's kind or on a thing the asker names itself is left to the world, which says it when it happens.
//! - **Whatever is named elsewhere in the record** (a stock's count, a role, a rule for things that begin by themselves) is
//!   taken to be changed or started there: this file does not know every section.
//! - A thing's creator can set a state or make a link by hand: an act that waits for that is named too, and
//!   says until when nobody can do it ([`Never::until`]).
//! - It decides nothing that the world decides: the rules are `sim::forms::amounts`' (what is held, what a place takes),
//!   [`crate::rules`]' (needs) and the runner's (reach), and the tests hold the classes to the shipped kinds.

use std::collections::BTreeMap;

use crate::rules::json::Value as Json;
use crate::world_model::plain;

/// One act that nobody can do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Never {
    /// The form's name.
    pub act: String,
    /// Where in the form: `needs.1`, `effects.0`, `steps.2`, `who` or `starts`.
    pub at: String,
    pub why: String,
    pub instead: String,
    /// What the thing's creator does by hand to have it done after all; none, and nobody ever can.
    pub until: Option<String>,
}

/// The moves made with a hand, which reach an arm's length. A look or a wave reaches as far as one sees, and a tool held
/// in the hand reaches further than the hand. A test holds them to `content/moves`.
const BY_HAND: [&str; 41] = [
    "cheer",
    "clap",
    "craft",
    "dance",
    "dine",
    "fist_bump",
    "handshake",
    "high_five",
    "hold_hand",
    "hug",
    "juggle",
    "jump",
    "jumping_jacks",
    "knock",
    "listen",
    "lock",
    "look_around",
    "pass",
    "play_card",
    "play_music",
    "press",
    "push_ups",
    "raise_glass",
    "serve",
    "shake_head",
    "shrug",
    "sing",
    "sit_ups",
    "slide",
    "slump",
    "stargaze",
    "steer",
    "stretch",
    "stroke",
    "swing",
    "swing_round",
    "tell_story",
    "touch",
    "tug",
    "turn",
    "yoga",
];

/// Beyond this from where the act walks to, no hand reaches: along the ground and up, mm. A walk may end an arm's length
/// and a body short of its point, and the arm reaches from there; the largest body stands well under the height.
const FAR: i128 = 2_500;
const HIGH: i128 = 3_500;

/// The sections that show or tell a thing, and the one that gives its fields: a name there changes nothing.
const SHOWN: [&str; 9] = [
    "state", "forms", "looks", "card", "text", "geometry", "points", "slots", "sounds",
];

fn word<'a>(v: &'a Json, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Json::str)
}

fn int(v: Option<&Json>) -> Option<i128> {
    match v {
        Some(Json::Int(n)) => Some(*n),
        _ => None,
    }
}

fn list<'a>(v: &'a Json, key: &str) -> &'a [Json] {
    v.get(key).and_then(Json::arr).unwrap_or(&[])
}

fn rows<'a>(v: &'a Json, key: &str) -> &'a [(String, Json)] {
    v.get(key).and_then(Json::obj).unwrap_or(&[])
}

/// The argument `v` names: `{"arg": <name>}`.
fn arg_of(v: Option<&Json>) -> Option<&str> {
    word(v?, "arg")
}

fn is(v: &Json, key: &str, to: &str) -> bool {
    word(v, key) == Some(to)
}

/// `v` as it is written.
fn shown(v: &Json) -> String {
    match v {
        Json::Str(s) => s.clone(),
        Json::Int(n) => n.to_string(),
        Json::Bool(b) => b.to_string(),
        Json::Null => "nothing".to_owned(),
        _ => "that".to_owned(),
    }
}

/// Whether `name` is written anywhere in `v`, as a value or a key.
fn names(v: &Json, name: &str) -> bool {
    match v {
        Json::Str(s) => s == name,
        Json::Arr(all) => all.iter().any(|v| names(v, name)),
        Json::Obj(all) => all.iter().any(|(k, v)| k == name || names(v, name)),
        _ => false,
    }
}

/// The record, read for these questions.
struct Record<'a> {
    entry: &'a Json,
    forms: &'a [(String, Json)],
}

impl<'a> Record<'a> {
    /// Whether a section this file does not read says `name`.
    fn elsewhere(&self, name: &str) -> bool {
        let all = self.entry.obj().unwrap_or(&[]);
        let more = all.iter().filter(|(k, _)| !SHOWN.contains(&k.as_str()));
        let inner = self.forms.iter().filter_map(|(_, f)| f.obj()).flatten();
        let odd = inner.filter(|(k, _)| {
            ![
                "who", "starts", "takes", "needs", "steps", "effects", "stages",
            ]
            .contains(&k.as_str())
        });
        more.chain(odd).any(|(_, v)| names(v, name))
    }

    /// Every effect, those of a long form's stages too, with its form.
    fn effects(&self) -> impl Iterator<Item = (&'a Json, &'a Json)> + '_ {
        self.forms.iter().flat_map(|(_, f)| {
            let stages = list(f, "stages").iter().flat_map(|s| list(s, "effects"));
            list(f, "effects").iter().chain(stages).map(move |e| (f, e))
        })
    }

    fn state(&self, field: &str) -> Option<&'a Json> {
        self.entry.get("state")?.get(field)
    }

    fn slot(&self, name: &str) -> Option<&'a Json> {
        self.entry.get("slots")?.get(name)
    }

    /// The least and the most of a whole-number field, a timed one's too.
    fn bounds(&self, field: &str) -> Option<[Option<i128>; 2]> {
        let def = self.state(field)?;
        matches!(word(def, "type"), Some("int" | "timed"))
            .then(|| ["min", "max"].map(|k| int(def.get(k))))
    }

    /// Whether effect `e` of form `f` writes `field`, by its name or through an argument that may name it.
    fn writes(&self, f: &Json, e: &Json, field: &str) -> bool {
        let through = |v: Option<&Json>| {
            let of = arg_of(v).and_then(|a| f.get("takes")?.get(a));
            of.is_some_and(|t| t.get("of").is_none_or(|of| names(of, field)))
        };
        is(e, "field", field) || is(e, "into_field", field) || through(e.get("field"))
    }

    /// The values a flag or a name may ever have by this kind's own acts; none where that is not known.
    fn values(&self, field: &str) -> Option<Vec<Json>> {
        let def = self.state(field)?;
        if !matches!(word(def, "type"), Some("bool" | "enum")) || self.elsewhere(field) {
            return None;
        }
        let mut all = vec![def.get("default")?.clone()];
        for (f, e) in self.effects().filter(|(f, e)| self.writes(f, e, field)) {
            let to = e.get("to")?;
            match arg_of(Some(to)) {
                None => all.push(to.clone()),
                Some(a) => all.extend_from_slice(f.get("takes")?.get(a)?.get("of")?.arr()?),
            }
        }
        Some(all)
    }

    /// Whether anything in the record makes a link of type `link`.
    fn makes(&self, link: &str) -> bool {
        let by_act = |e: &Json| {
            is(e, "change", "link") && is(e, "link", link)
                || e.get("to").is_some_and(|to| is(to, "next", link))
        };
        self.elsewhere_but_links(link) || self.effects().any(|(_, e)| by_act(e))
    }

    /// As [`Record::elsewhere`], but where the links themselves are declared. Taking a role makes its link.
    fn elsewhere_but_links(&self, name: &str) -> bool {
        let all = self.entry.obj().unwrap_or(&[]);
        let mut more = all
            .iter()
            .filter(|(k, _)| !SHOWN.contains(&k.as_str()) && k != "links");
        more.any(|(_, v)| names(v, name))
    }

    fn point(&self, name: &str) -> Option<[i128; 3]> {
        let at = self.entry.get("points")?.get(name)?;
        let [Json::Int(x), Json::Int(y), Json::Int(z)] = at.get("at_mm")?.arr()? else {
            return None;
        };
        Some([*x, *y, *z])
    }
}

/// What a form's needs leave a field.
#[derive(Clone)]
struct Left<'a> {
    /// The values a flag or a name may still have.
    of: Option<Vec<Json>>,
    /// The least and the most of a whole number.
    from: [Option<i128>; 2],
    /// The needs that said so.
    by: Vec<(usize, &'a Json)>,
}

/// What `n`, a need for a state, asks in words.
fn asks(n: &Json) -> String {
    let field = word(n, "field").unwrap_or("");
    if let Some(v) = n.get("is") {
        return format!("{field} is {}", shown(v));
    }
    if let Some(v) = n.get("not") {
        return format!("{field} is not {}", shown(v));
    }
    let [least, most] = ["at_least", "at_most"].map(|k| int(n.get(k)));
    match (least, most) {
        (Some(a), Some(b)) if a == b => format!("{field} is {a}"),
        (Some(a), Some(b)) => format!("{field} is {a} to {b}"),
        (Some(a), None) => format!("{field} is at least {a}"),
        (None, Some(b)) => format!("{field} is at most {b}"),
        _ => field.to_owned(),
    }
}

/// The acts of record `entry` that nobody can ever do, in the order of its forms: one row each, the first cause found.
pub fn of(entry: &Json) -> Vec<Never> {
    let forms = rows(entry, "forms");
    let r = Record { entry, forms };
    let mut out = Vec::new();
    for (name, f) in forms {
        let found = by_start(&r, name, f)
            .or_else(|| by_needs(&r, f))
            .or_else(|| by_reach(&r, f))
            .or_else(|| by_effects(&r, f))
            .map(|found| (found, None))
            .or_else(|| by_hand(&r, name, f).map(|(found, until)| (found, Some(until))));
        if let Some(((at, why, instead), until)) = found {
            out.push(Never {
                act: name.clone(),
                at,
                why,
                instead,
                until,
            });
        }
    }
    out
}

/// Where, why, and what to write instead.
type Found = (String, String, String);

/// A form a timer starts, and no timer is set for it.
fn by_start(r: &Record<'_>, act: &str, f: &Json) -> Option<Found> {
    let set = |e: &Json| is(e, "change", "timer") && is(e, "form", act);
    if !is(f, "starts", "timer") || r.elsewhere(act) || r.effects().any(|(_, e)| set(e)) {
        return None;
    }
    Some((
        "starts".to_owned(),
        "a timer starts it, and no act sets that timer".to_owned(),
        format!(
            "add {{\"change\": \"timer\", \"form\": \"{act}\", \"after_us\": 3000000}} to the act it comes after"
        ),
    ))
}

/// What the needs for the thing's own states leave of each field; the first that leaves nothing.
fn left<'a>(r: &Record<'_>, f: &'a Json) -> Result<BTreeMap<&'a str, Left<'a>>, Found> {
    let mut all: BTreeMap<&str, Left<'_>> = BTreeMap::new();
    for (i, n) in list(f, "needs").iter().enumerate() {
        let own = is(n, "need", "state") && n.get("link").is_none() && n.get("of").is_none();
        let Some(field) = word(n, "field").filter(|_| own) else {
            continue;
        };
        let Some(def) = r.state(field) else {
            continue;
        };
        let was = all.entry(field).or_insert_with(|| Left {
            of: match word(def, "type") {
                Some("bool") => Some(vec![Json::Bool(false), Json::Bool(true)]),
                Some("enum") => def.get("values").and_then(Json::arr).map(<[Json]>::to_vec),
                _ => None,
            },
            from: r.bounds(field).unwrap_or([None, None]),
            by: Vec::new(),
        });
        let before = was.clone();
        let (yes, no) = (n.get("is"), n.get("not"));
        if arg_of(yes).or(arg_of(no)).is_some() {
            continue;
        }
        if let Some(of) = &mut was.of {
            of.retain(|v| yes.is_none_or(|y| y == v) && no.is_none_or(|x| x != v));
        }
        let least = int(n.get("at_least")).or(int(yes));
        let most = int(n.get("at_most")).or(int(yes));
        was.from[0] = was.from[0].max(least);
        was.from[1] = match (was.from[1], most) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        let none = was.of.as_ref().is_some_and(Vec::is_empty)
            || matches!(was.from, [Some(a), Some(b)] if a > b);
        if none {
            let at = format!("needs.{i}");
            return Err(match before.by.last() {
                Some((_, other)) => (
                    at,
                    format!(
                        "it needs that {} and that {}: never both",
                        asks(other),
                        asks(n)
                    ),
                    "leave one of the two out, or make two acts of it".to_owned(),
                ),
                None => (
                    at,
                    format!("it needs that {}, and {field} is never that", asks(n)),
                    match r.bounds(field) {
                        Some([least, most]) => {
                            let end =
                                |v: Option<i128>| v.map_or("any".to_owned(), |v| v.to_string());
                            format!(
                                "{field} goes from {} to {}: ask for one of these, or widen its min and max",
                                end(least),
                                end(most)
                            )
                        }
                        None => format!("ask for one of the values of {field}"),
                    },
                ),
            });
        }
        was.by.push((i, n));
    }
    Ok(all)
}

fn by_needs(r: &Record<'_>, f: &Json) -> Option<Found> {
    if let Err(found) = left(r, f) {
        return Some(found);
    }
    let needs = list(f, "needs");
    let hand = |k: &str| {
        let has = |n: &Json| is(n, "need", "hand") && n.get(k).is_some();
        needs.iter().position(has)
    };
    let holds = needs
        .iter()
        .position(|n| is(n, "need", "held_by_actor"))
        .or(hand("holds"));
    let holds = holds.map(|i| format!("needs.{i}"));
    let holds = holds.or(is(f, "who", "holder").then(|| "who".to_owned()));
    if let (Some(i), Some(holds)) = (hand("empty"), holds) {
        return Some((
            format!("needs.{i}"),
            format!("it needs every hand empty, and something in a hand ({holds}): never both"),
            "ask for one free hand instead: {\"need\": \"hand\", \"free\": true}".to_owned(),
        ));
    }
    let kind = |i: Option<usize>, k: &str| word(needs.get(i?)?, k).map(plain);
    let (has, none) = (hand("holds"), hand("holds_none"));
    if let (Some(k), Some(i)) = (kind(has, "holds"), none)
        && kind(none, "holds_none") == Some(k)
    {
        return Some((
            format!("needs.{i}"),
            format!("it needs a {k} in a hand and none in any: never both"),
            "leave one of the two out".to_owned(),
        ));
    }
    let link = |need: &'static str, n: &Json| {
        let same = is(n, "need", need) && n.get("side").is_none();
        same.then(|| (word(n, "link").map(str::to_owned), n.get("end").is_some()))
    };
    for (i, n) in needs.iter().enumerate() {
        let Some((Some(l), end)) = link("linked", n) else {
            continue;
        };
        // Linked by the actor is linked; the other way round there may be more than one.
        let other = needs.iter().filter_map(|n| link("unlinked", n));
        if other
            .into_iter()
            .any(|(o, e)| o.as_ref() == Some(&l) && (!e || end))
        {
            return Some((
                format!("needs.{i}"),
                format!("it needs the link \"{l}\" and that there is none: never both"),
                "leave one of the two out".to_owned(),
            ));
        }
    }
    None
}

/// What only the thing's creator can bring about, by hand: a state nothing ever gives, a link nothing makes. The last is
/// what they do.
fn by_hand(r: &Record<'_>, act: &str, f: &Json) -> Option<(Found, String)> {
    for (field, left) in &left(r, f).ok()? {
        let (Some(may), Some(values), Some((i, n))) = (&left.of, r.values(field), left.by.last())
        else {
            continue;
        };
        if values.iter().any(|v| may.contains(v)) {
            continue;
        }
        let to = may.first().map_or("null".to_owned(), |v| match v {
            Json::Str(s) => format!("\"{s}\""),
            v => shown(v),
        });
        let found = (
            format!("needs.{i}"),
            format!(
                "it needs that {}, and no act or timer of this kind ever makes it so",
                asks(n)
            ),
            format!(
                "add {{\"change\": \"set\", \"field\": \"{field}\", \"to\": {to}}} to the act that comes before it"
            ),
        );
        return Some((
            found,
            format!("you set {field} to {to} on the thing yourself"),
        ));
    }
    let who = f.get("who").and_then(|w| word(w, "link"));
    let own = |n: &&Json| is(n, "need", "linked") && n.get("side").is_none();
    let needs = list(f, "needs").iter().enumerate();
    let needs = needs.filter(|(_, n)| own(n));
    let needs = needs.filter_map(|(i, n)| Some((format!("needs.{i}"), word(n, "link")?)));
    let asked = who.map(|l| ("who".to_owned(), l)).into_iter().chain(needs);
    for (at, l) in asked {
        let from = r.entry.get("links").and_then(|t| t.get(l));
        if from.is_none_or(|t| word(t, "from") == Some("place")) || r.makes(l) {
            continue;
        }
        let may = if at == "who" {
            format!("only one linked by \"{l}\" may")
        } else {
            format!("it needs the link \"{l}\"")
        };
        let found = (
            at,
            format!("{may}, and no act of this kind makes that link"),
            format!(
                "add {{\"change\": \"link\", \"link\": \"{l}\", \"from\": \"actor\"}} to an act that comes before {act}"
            ),
        );
        return Some((found, format!("an edit of yours makes the link \"{l}\"")));
    }
    None
}

/// A hand's move at a point no hand reaches from where the act walks to.
fn by_reach(r: &Record<'_>, f: &Json) -> Option<Found> {
    let mut from: Option<(&str, [i128; 3])> = None;
    for (i, s) in list(f, "steps").iter().enumerate() {
        match word(s, "step") {
            Some("walk_to") => {
                from = word(s, "point").and_then(|p| Some((p, r.point(p)?)));
            }
            Some("move") if word(s, "move").is_some_and(|m| BY_HAND.contains(&m)) => {
                let (Some((stand, a)), Some(at)) = (from, word(s, "at")) else {
                    continue;
                };
                let Some(b) = r.point(at) else {
                    continue;
                };
                let [x, y, z] = [0, 1, 2].map(|k| b[k] - a[k]);
                if x * x + z * z <= FAR * FAR && (-FAR..=HIGH).contains(&y) {
                    continue;
                }
                return Some((
                    format!("steps.{i}"),
                    format!(
                        "from \"{stand}\", where it walks to, \"{at}\" is ({x}, {y}, {z}) mm away: no hand reaches it"
                    ),
                    format!(
                        "put \"{at}\" within 600 mm of a body that stands at \"{stand}\", no higher than its shoulder (a \
                         rope's end, not the bell)"
                    ),
                ));
            }
            // From a place in the thing the hand reaches elsewhere.
            Some("sit" | "rise") => from = None,
            _ => {}
        }
    }
    None
}

/// Where a thing of the form's is while its effects land.
#[derive(Clone, Copy, PartialEq)]
enum Is {
    Held,
    /// In this thing, or in what holds this one.
    In,
    /// Beside it, or not known.
    Free,
}

fn by_effects(r: &Record<'_>, f: &Json) -> Option<Found> {
    // What a long form's stages do before is not followed.
    if f.get("stages").is_some() {
        return None;
    }
    let mut ints = left(r, f).ok()?;
    let steps = list(f, "steps");
    let mut held: Vec<Option<&str>> = Vec::new();
    for n in list(f, "needs")
        .iter()
        .filter(|n| is(n, "need", "held_by_actor"))
    {
        held.push(arg_of(n.get("thing")));
    }
    let takes = |a: &str| f.get("takes").and_then(|t| t.get(a));
    let select = |a: Option<&str>| takes(a?)?.get("select");
    for (i, e) in list(f, "effects").iter().enumerate() {
        let at = format!("effects.{i}");
        let arg = arg_of(e.get("what"));
        let this = is(e, "what", "this");
        // Whether it is in the hand by now: by a step, by an effect before, or by a need.
        let is_at = || {
            if held.contains(&arg) || steps.iter().any(|s| is(s, "step", "take")) {
                return Is::Held;
            }
            match select(arg).and_then(|s| word(s, "in")) {
                Some("held") => Is::Held,
                Some("this") => Is::In,
                _ => Is::Free,
            }
        };
        let thing = || {
            let kind = select(arg).and_then(|s| word(s, "kind")).map(plain);
            let name = kind.map(|k| k.split_once(':').map_or(k, |(_, n)| n));
            name.or(arg).unwrap_or("thing").replace('_', " ")
        };
        match word(e, "change") {
            Some("reparent") if is(e, "into", "actor_hand") => held.push(arg),
            Some("reparent") if is(e, "into", "here") => {}
            Some("reparent") => {
                let Some(slot) = word(e, "into") else {
                    continue;
                };
                let place = r.slot(slot);
                let admits = place.and_then(|s| word(s, "admits"));
                if is(e, "what", "actor") {
                    let sat_on = place.is_some_and(|s| s.get("posture").is_some());
                    let sits = |s: &Json| {
                        matches!(word(s, "step"), Some("sit" | "lie")) && is(s, "slot", slot)
                    };
                    if admits == Some("thing") {
                        return Some((
                            at,
                            format!("it puts who acts into \"{slot}\", a place for things"),
                            format!(
                                "name a slot that \"admits\" a \"body\", or let \"{slot}\" be one"
                            ),
                        ));
                    }
                    if sat_on && !steps.iter().any(sits) {
                        return Some((
                            at,
                            format!(
                                "it puts who acts into \"{slot}\", where one sits or lies, with no step that does so"
                            ),
                            format!("add the step {{\"step\": \"sit\", \"slot\": \"{slot}\"}}"),
                        ));
                    }
                    continue;
                }
                if admits == Some("body") {
                    return Some((
                        at,
                        format!("it puts a thing into \"{slot}\", a place for a body"),
                        format!(
                            "name a slot that \"admits\" a \"thing\", or let \"{slot}\" be one"
                        ),
                    ));
                }
                if this {
                    return Some((
                        at,
                        format!(
                            "it puts the thing into \"{slot}\", a place of its own: nothing holds itself"
                        ),
                        "to show it open, up or lit, set a state and let \"looks\" show it"
                            .to_owned(),
                    ));
                }
                let kinds = place.map_or(&[][..], |s| list(s, "kinds"));
                let kind = select(arg).and_then(|s| word(s, "kind")).map(plain);
                let same = |k: &Json| k.str().map(plain) == kind;
                if let Some(kind) = kind.filter(|_| !kinds.is_empty() && !kinds.iter().any(same)) {
                    return Some((
                        at,
                        format!("it puts a {kind} into \"{slot}\", which takes no such kind"),
                        format!("add \"{kind}\" to the \"kinds\" of \"{slot}\""),
                    ));
                }
                if is_at() == Is::In && !is(f, "who", "world") {
                    let (what, a) = (thing(), arg.unwrap_or(""));
                    return Some((
                        at,
                        format!(
                            "it takes a {what} that is in this thing and puts it into \"{slot}\"; a Soul puts only what it \
                             holds, so each one is refused (not-held)"
                        ),
                        format!(
                            "make two acts of it: one that takes it in hand ({{\"change\": \"reparent\", \"what\": \
                             {{\"arg\": \"{a}\"}}, \"into\": \"actor_hand\"}}), and one that puts it there (\"select\" with \
                             \"in\": \"held\"). For a part that only moves, set a state and let \"looks\" show it"
                        ),
                    ));
                }
            }
            Some("remove") => {
                let from = select(arg).and_then(|s| word(s, "in"));
                let near = matches!(from, Some("here" | "parent")) && is_at() == Is::Free;
                if near && !is(f, "who", "world") {
                    return Some((
                        at,
                        format!(
                            "it takes a {} that lies beside this thing out of the world; only one in a hand or in this \
                             thing can go so (not-held)",
                            thing()
                        ),
                        "let it be taken in hand first, and choose it with \"in\": \"held\""
                            .to_owned(),
                    ));
                }
                let named = e.get("what").and_then(|w| word(w, "held")).map(plain);
                let none = |n: &Json| {
                    is(n, "need", "hand")
                        && (n.get("empty").is_some()
                            || word(n, "holds_none")
                                .map(plain)
                                .is_some_and(|k| Some(k) == named))
                };
                let made = list(f, "effects")[..i]
                    .iter()
                    .any(|e| is(e, "change", "create") && is(e, "into", "actor_hand"));
                if let Some(kind) = named.filter(|_| !made)
                    && let Some(n) = list(f, "needs").iter().position(none)
                {
                    return Some((
                        at,
                        format!(
                            "it uses up a {kind} in the hand, and needs.{n} asks for none there"
                        ),
                        format!("need {{\"need\": \"hand\", \"holds\": \"{kind}\"}} instead"),
                    ));
                }
            }
            Some("set") => {
                let Some(field) = word(e, "field") else {
                    continue;
                };
                let Some([least, most]) = r.bounds(field) else {
                    continue;
                };
                let now = ints.get(field).map_or([least, most], |l| l.from);
                let (to, by) = (int(e.get("to")), int(e.get("by")));
                let next = match (to, by) {
                    (Some(v), _) => [Some(v), Some(v)],
                    (None, Some(by)) => now.map(|v| v.map(|v| v + by)),
                    _ => [least, most],
                };
                let past = matches!((next[0], most), (Some(v), Some(m)) if v > m)
                    || matches!((next[1], least), (Some(v), Some(m)) if v < m);
                if past {
                    let to = to.map(|v| format!("sets {field} to {v}"));
                    let does = to.unwrap_or_else(|| format!("adds {} to {field}", by.unwrap_or(0)));
                    let end = |v: Option<i128>| v.map_or("any".to_owned(), |v| v.to_string());
                    return Some((
                        at,
                        format!(
                            "it {does}, always past its {}",
                            if next[0] > most && most.is_some() {
                                "most"
                            } else {
                                "least"
                            }
                        ),
                        format!(
                            "{field} goes from {} to {}: widen its min and max, or need a {field} that leaves room",
                            end(least),
                            end(most)
                        ),
                    ));
                }
                let kept = [
                    next[0].max(least),
                    match (next[1], most) {
                        (Some(a), Some(b)) => Some(a.min(b)),
                        (a, b) => a.or(b),
                    },
                ];
                let by = Vec::new();
                ints.insert(
                    field,
                    Left {
                        of: None,
                        from: kept,
                        by,
                    },
                );
            }
            Some("transfer") => {
                for field in ["field", "into_field"].iter().filter_map(|k| word(e, k)) {
                    let from = r.bounds(field).unwrap_or([None, None]);
                    let by = Vec::new();
                    ints.insert(field, Left { of: None, from, by });
                }
            }
            _ => {}
        }
    }
    None
}

/// [`of`] as the client reads it: `[{"act", "at", "why", "instead", "until"?}]`.
pub fn as_json(entry: &Json) -> Json {
    let row = |n: Never| {
        let all = [
            ("act", Some(n.act)),
            ("at", Some(n.at)),
            ("why", Some(n.why)),
            ("instead", Some(n.instead)),
            ("until", n.until),
        ];
        let said = |(k, v): (&str, Option<String>)| Some((k.to_owned(), Json::Str(v?)));
        Json::Obj(all.into_iter().filter_map(said).collect())
    };
    Json::Arr(of(entry).into_iter().map(row).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::json;

    fn acts(record: &str) -> Vec<(String, String)> {
        let found = of(&json::parse(record).expect("a record"));
        for n in &found {
            assert!(!n.why.is_empty() && !n.instead.is_empty(), "{n:?}");
        }
        found.into_iter().map(|n| (n.act, n.at)).collect()
    }

    /// A record with `state`, `slots`, `links`, `points` and `forms`.
    fn record([state, slots, links, points, forms]: [&str; 5]) -> String {
        format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:thing", "owner": "thing", "state": {{{state}}}, "slots": {{{slots}}}, "links": {{{links}}}, "points": {{{points}}}, "forms": {{{forms}}}}}"#
        )
    }

    fn one(at: &str, wrong: [&str; 5], right: [&str; 5]) {
        assert_eq!(
            acts(&record(wrong)),
            [("do".to_owned(), at.to_owned())],
            "{wrong:?}"
        );
        assert_eq!(acts(&record(right)), [], "{right:?}");
    }

    const OPEN: &str = r#""open": {"n": 28, "type": "bool", "default": false}"#;
    const STEP: &str = r#""step": {"n": 29, "type": "int", "default": 0, "min": 0, "max": 3}"#;
    const UP: &str =
        r#""up": {"admits": "thing", "kinds": ["eden:railing"], "most": 1, "at_mm": [0, 2000, 0]}"#;

    /// An act of anyone's, `needs`, `steps`, `effects` and `takes`.
    fn act([needs, steps, effects, takes]: [&str; 4]) -> String {
        format!(
            r#""do": {{"who": "anyone", "starts": "act", "needs": [{needs}], "steps": [{steps}], "effects": [{effects}], "takes": {{{takes}}}}}"#
        )
    }

    fn picked(kind: &str, within: &str) -> String {
        format!(
            r#""bars": {{"type": "thing", "select": {{"of": "things", "kind": "{kind}", "in": "{within}", "anchor": "this", "order": "nearest", "rank": 1}}}}"#
        )
    }

    const PUT: &str =
        r#"{"change": "reparent", "what": {"arg": "bars"}, "into": "up", "event": "raised"}"#;
    const TAKE: &str = r#"{"change": "reparent", "what": {"arg": "bars"}, "into": "actor_hand", "event": "taken"}"#;

    #[test]
    fn a_part_is_put_only_from_a_hand() {
        let of = |takes: &str, effects: &str| act(["", "", effects, takes]);
        let (within, held) = (
            picked("eden:railing", "this"),
            picked("eden:railing", "held"),
        );
        one(
            "effects.0",
            ["", UP, "", "", &of(&within, PUT)],
            ["", UP, "", "", &of(&held, PUT)],
        );
        // One taken in hand before by the same act; and one that stands beside it is pushed in.
        let both = format!("{TAKE}, {PUT}");
        assert_eq!(acts(&record(["", UP, "", "", &of(&within, &both)])), []);
        let beside = picked("eden:railing", "here");
        assert_eq!(acts(&record(["", UP, "", "", &of(&beside, PUT)])), []);
        // A place that takes no such kind, or bodies.
        let pail = picked("eden:pail", "held");
        let rest = UP.replace("thing", "body");
        one(
            "effects.0",
            ["", UP, "", "", &of(&pail, PUT)],
            ["", &UP.replace("railing", "pail"), "", "", &of(&pail, PUT)],
        );
        assert_eq!(acts(&record(["", &rest, "", "", &of(&held, PUT)])).len(), 1);
        // The thing itself.
        let own = PUT.replace(r#"{"arg": "bars"}"#, r#""this""#);
        assert_eq!(acts(&record(["", UP, "", "", &of("", &own)])).len(), 1);
    }

    #[test]
    fn what_lies_beside_a_thing_is_not_used_up() {
        let gone = r#"{"change": "remove", "what": {"arg": "bars"}, "event": "burnt"}"#;
        let of = |within: &str| act(["", "", gone, &picked("eden:log", within)]);
        one(
            "effects.0",
            ["", "", "", "", &of("here")],
            ["", "", "", "", &of("held")],
        );
        assert_eq!(acts(&record(["", "", "", "", &of("this")])), []);
        let held = r#"{"change": "remove", "what": {"held": "eden:log"}, "event": "burnt"}"#;
        let of = |need: &str| act([need, "", held, ""]);
        one(
            "effects.0",
            ["", "", "", "", &of(r#"{"need": "hand", "empty": true}"#)],
            [
                "",
                "",
                "",
                "",
                &of(r#"{"need": "hand", "holds": "eden:log"}"#),
            ],
        );
    }

    #[test]
    fn a_state_nothing_gives_is_named() {
        let need = r#"{"need": "state", "field": "open", "is": true}"#;
        let alone = act([need, "", "", ""]);
        let opens = format!(
            r#"{alone}, "opens": {{"who": "anyone", "starts": "act", "effects": [{{"change": "set", "field": "open", "to": true, "event": "opened"}}]}}"#
        );
        one(
            "needs.0",
            [OPEN, "", "", "", &alone],
            [OPEN, "", "", "", &opens],
        );
        // Two needs that are never both, and one past the field's most.
        let both = format!(r#"{need}, {{"need": "state", "field": "open", "is": false}}"#);
        one(
            "needs.1",
            [OPEN, "", "", "", &act([&both, "", "", ""])],
            [OPEN, "", "", "", &opens],
        );
        let of = |n: i64| {
            act([
                &format!(r#"{{"need": "state", "field": "step", "at_least": {n}}}"#),
                "",
                "",
                "",
            ])
        };
        one(
            "needs.0",
            [STEP, "", "", "", &of(4)],
            [STEP, "", "", "", &of(3)],
        );
    }

    #[test]
    fn a_count_always_past_its_most_is_named() {
        let of = |most: i64| {
            let need = format!(
                r#"{{"need": "state", "field": "step", "at_least": 2, "at_most": {most}}}"#
            );
            let add = r#"{"change": "set", "field": "step", "by": 2, "event": "rang"}"#;
            act([&need, "", add, ""])
        };
        // From 1 it goes to 3; from 2 or 3 it never does.
        let one_up = of(3).replace(r#""at_least": 2"#, r#""at_least": 1"#);
        one(
            "effects.0",
            [STEP, "", "", "", &of(3)],
            [STEP, "", "", "", &one_up],
        );
        let set = |to: i64| {
            let e = format!(r#"{{"change": "set", "field": "step", "to": {to}, "event": "set"}}"#);
            act(["", "", &e, ""])
        };
        one(
            "effects.0",
            [STEP, "", "", "", &set(4)],
            [STEP, "", "", "", &set(3)],
        );
    }

    #[test]
    fn who_and_what_starts_it() {
        let link =
            r#""keeper": {"n": 1, "from": "soul", "most": 1, "audience": {"rule": "everyone"}}"#;
        let may = act(["", "", "", ""]).replace(r#""anyone""#, r#"{"link": "keeper"}"#);
        let made = format!(
            r#"{may}, "keep": {{"who": "anyone", "starts": "act", "effects": [{{"change": "link", "link": "keeper", "from": "actor", "event": "kept"}}]}}"#
        );
        one("who", ["", "", link, "", &may], ["", "", link, "", &made]);
        let timer = r#""do": {"who": "world", "starts": "timer", "effects": []}"#;
        let set = format!(
            r#"{timer}, "wind": {{"who": "anyone", "starts": "act", "effects": [{{"change": "timer", "form": "do", "after_us": 1000000, "event": "wound"}}]}}"#
        );
        one("starts", ["", "", "", "", timer], ["", "", "", "", &set]);
        // Whatever another section says starts it.
        let record = record(["", "", "", "", timer]);
        let more = record.replacen('{', r#"{"reactions": [{"when": "near", "do": "do"}], "#, 1);
        assert_eq!(acts(&more), []);
    }

    #[test]
    fn a_rope_no_hand_reaches_is_named() {
        let points = |y: i64| {
            format!(
                r#""front": {{"role": "stand", "at_mm": [0, 0, 600]}}, "rope": {{"role": "contact", "at_mm": [0, {y}, 100]}}"#
            )
        };
        let steps = r#"{"step": "walk_to", "point": "front"}, {"step": "move", "move": "tug", "at": "rope"}"#;
        let pull = act(["", steps, "", ""]);
        one(
            "steps.1",
            ["", "", "", &points(4_200), &pull],
            ["", "", "", &points(1_400), &pull],
        );
        // One looks at a bell as high as it hangs.
        let look = pull.replace("tug", "look");
        assert_eq!(acts(&record(["", "", "", &points(4_200), &look])), []);
    }

    #[test]
    fn what_a_creator_does_by_hand_is_said_as_that() {
        let until = |record: &str| {
            let found = of(&json::parse(record).expect("a record"));
            (found.into_iter().map(|n| (n.act, n.until.is_some()))).collect::<Vec<_>>()
        };
        let named = |by_hand| vec![("do".to_owned(), by_hand)];
        let owner = r#""owner": {"n": 1, "from": "soul", "most": 1}"#;
        let may = act(["", "", "", ""]).replace(r#""anyone""#, r#"{"link": "owner"}"#);
        assert_eq!(until(&record(["", "", owner, "", &may])), named(true));
        let cracked = act([
            r#"{"need": "state", "field": "open", "is": true}"#,
            "",
            "",
            "",
        ]);
        assert_eq!(until(&record([OPEN, "", "", "", &cracked])), named(true));
        // A role's link is made by taking it.
        let one = owner.replace("owner", "one");
        let picks = may.replace("owner", "one");
        let picks = record(["", "", &one, "", &picks]);
        assert_eq!(until(&picks), named(true));
        let far = act(["", "", "", ""]).replace(r#""starts": "act""#, r#""starts": "timer""#);
        assert_eq!(until(&record(["", "", "", "", &far])), named(false));
        let roles = picks.replacen('{', r#"{"roles": {"one": {"need": "required"}}, "#, 1);
        assert_eq!(until(&roles), []);
    }

    /// The shipped kinds are done every day: none of their acts is one nobody can ever do, but for those of one kit. And
    /// the moves made by hand are those.
    #[test]
    fn no_shipped_kind_has_one() {
        let content = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content");
        let mut dirs = vec![content.join("kinds")];
        let (mut read, mut named) = (0, Vec::new());
        while let Some(dir) = dirs.pop() {
            for e in std::fs::read_dir(dir).expect("content/kinds") {
                let path = e.expect("a file").path();
                if path.is_dir() {
                    dirs.push(path);
                } else if path.extension().is_some_and(|x| x == "json") {
                    let text = std::fs::read_to_string(&path).expect("read");
                    let entry = json::parse(&text).expect("a record");
                    read += 1;
                    let kind = word(&entry, "kind").unwrap_or("").to_owned();
                    for n in of(&entry) {
                        println!(
                            "#11555 {kind} {} {}: {} ({:?})",
                            n.act, n.at, n.why, n.until
                        );
                    }
                    let sure = of(&entry).into_iter().filter(|n| n.until.is_none());
                    named.extend(sure.map(|n| (kind.clone(), n)));
                }
            }
        }
        assert!(read > 400, "{read} records");
        // Found by this test: the kit's dumbbells are taken apart where they lie, and the world refuses it (`not-held`).
        named.retain(|(k, n)| k != "eden:dumbbell_kit" || !n.act.starts_with("take_apart_"));
        assert!(named.is_empty(), "{named:#?}");
        let mut by_hand: Vec<String> = Vec::new();
        for e in std::fs::read_dir(content.join("moves")).expect("content/moves") {
            let text = std::fs::read_to_string(e.expect("a file").path()).expect("read");
            let mv = json::parse(&text).expect("a move");
            if is(&mv, "effector", "hand") {
                by_hand.push(word(&mv, "move").expect("its name").to_owned());
            }
        }
        by_hand.sort();
        assert_eq!(by_hand, BY_HAND);
    }
}
