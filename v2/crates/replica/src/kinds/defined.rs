//! A creator's own kinds (Engine v2 parity L12, #3697): a kind defined in the world, as data, after it started. Each is
//! a node of the engine's one generic kind `souls:kind` under the zone's root, holding its definition: the canonical
//! `souls-entry/1` record (the format of `content/kinds/*.json`) in field [`ENTRY`] as bytes, and its full name in
//! field [`NAME`]. The full name is `namespace:name@<hash>`, the hash `souls/kind/1` over the record's bytes, so a
//! changed definition is a new revision and the things placed from the old one keep their bytes.
//!
//! **One loader** ([`kinds_in`]) reads every kind a world has: its boot kinds (the header's) and every `souls:kind`
//! node. The world's edit check, the form runner and the client's checker read kinds through it, and a replica, a
//! replay or a fork learns them from the log, as any node: applying a create of a kind the header does not pin asks
//! [`defines`] whether a `souls:kind` node at the root names it.
//!
//! A definition is checked when it is committed ([`read`]), each failure refused by name:
//!
//! - `kind.invalid`: not a `souls-entry/1` record the kind loader reads (its numbered kind must load), a section it
//!   cannot hold, a number that is not whole, or a word in a form's effect that the world does not know
//!   ([`EFFECT_WORDS`], #9535), which it would pass over;
//! - `kind.too-large`: over [`ENTRY_MOST`] bytes as stored, or `geometry.bounds_mm` or a `geometry.solids_mm` value over
//!   [`BOUNDS_MOST_MM`];
//! - `kind.floor-outside`: a record that declares floors, stairs or ladders with no `geometry.bounds_mm`, or a floor
//!   that reaches outside them (#6859);
//! - `kind.building`: a `building` section that can't be built as it stands ([`super::building`], #11540), named by the
//!   row; one with too many rows is `kind.too-many`, and one whose floors span too much `kind.too-large`;
//! - `kind.place-outside`: a record with a slot that admits a body and no `geometry.bounds_mm`, or such a slot whose
//!   point, or the space its other bodies take (`fits_mm`), reaches outside them (#6877); a length of such a place
//!   past [`BOUNDS_MOST_MM`] is `kind.too-large`;
//! - `kind.board-too-far`: such a place boarded from farther than [`BOARD_MOST_MM`] (`board_mm`);
//! - `kind.holds-not-a-line`: such a place's line of holds (`holds_mm`, #7373) empty, reaching outside the bounds, not
//!   rising hold by hold from the floor to the place, or rising more than [`HOLD_STEP_MOST_MM`] in one step; or grips
//!   (`grips_mm`, #7525) on a place with no holds;
//! - `kind.grip-in-path`: a grip of such a line (a point only the hands hold) outside the bounds, or within
//!   [`GRIP_CLEAR_MM`] of the line the feet take (the stand point, each hold, the place): the body passes through it;
//! - `kind.grip-out-of-reach`: such a grip farther across than [`GRIP_REACH_MM`] from every point the feet take that
//!   it is in a standard body's hand band above ([`GRIP_BAND_MM`]), or above none: no hand on the line reaches it;
//! - `kind.slot-one-point`, `kind.slot-places`, `kind.slot-hang` (#7748): a thing slot of several at one point with no
//!   `places_mm`; `places_mm` not one distinct place for each thing a thing slot of several admits; `hang` on a slot
//!   that does not admit things, or without `fits_mm` ([`slot_places_within`], a new definition only: [`read_new`]);
//! - `kind.too-many`: over [`SLOT_PLACES_MOST`] places in one slot for things, over [`PLACES_MOST`] in all such slots, or
//!   over [`SOLIDS_MOST`] rows in `geometry.solids_mm` (a new definition only: [`read_new`]); a building has at most
//!   [`super::building::SOLIDS_MOST`];
//! - `kind.invalid`, a new definition only ([`read_new`]): a number anywhere in it past [`NUMBER_MOST`], or a length,
//!   a speed or a time past what a world can hold ([`most_of`]);
//! - `kind.namespace`: `souls:` and `eden:`, and every namespace a boot kind uses, are not the creator's;
//! - `kind.field-reserved`: a state field numbered like a field the engine keeps on things ([`crate::fields`]: the
//!   owner and access marks, a tint, a schedule), which a form could then write past the engine's own checks, or like
//!   one of the import's 1 to 27 (27 names the entry a thing borrows);
//! - `kind.collision`: the same full name is already defined (by a node with other bytes, or already the same);
//! - `kind.in-use`: removing a kind that placed things still use, or that another definition's form creates, or one of
//!   whose own movements another definition names (#10933) (in
//!   `edit::check`, and again on the live copy in `edit::confirm`);
//! - `kind.effects`: a form's effect the world would refuse every time it ran ([`effects_checked`]): a `create` of a
//!   kind the world neither pins nor defines, or into a slot that does not admit it, or of a kind with solids into a
//!   slot (a made thing is not judged for what it would bury, so only one made into a hand has solids), or forms that
//!   start each other by timer sooner than [`TIMER_LEAST_US`] in a ring; or, by the world's edit checker, that sets a
//!   made thing a field its kind has not or a value the field does not take ([`super::state::made`], #11041).
//!
//! The record's `forms` are checked by the same entry checker content entries pass (the form runner's, which runs in
//! the world's edit checker); the client's checker checks the rest.

use super::Kinds;
use super::entry::entry_to_kind;
use crate::encode::{Name, Value};
use crate::ids::{Hash, Purpose};
use crate::rules::json::{self, Value as Json};
use crate::tree::Tree;
use crate::world_model::{Kind, parse_kinds, plain};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};

/// The engine's generic kind a definition is a node of: owned by nothing a slot admits, admitting nothing.
pub const SOURCE: &str = "{1: \"souls:kind\", 2: \"kind\"}";
/// The field holding the definition's full name, as text.
pub const NAME: u64 = 1;
/// The field holding the canonical record, as bytes.
pub const ENTRY: u64 = 2;
/// The most bytes a stored record may have.
pub const ENTRY_MOST: usize = 64 << 10;
/// The most any of `geometry.bounds_mm` may be: 1 km. Content's largest kind is about 120 m; anything far past that
/// is a mistake, and its µm arithmetic would leave `i64`.
pub const BOUNDS_MOST_MM: i64 = 1_000_000;
/// A ring of forms that start each other by timer must take at least this long to go round, µs (one tick, 50 ms), so
/// one record never fires every tick for ever.
pub const TIMER_LEAST_US: i64 = 50_000;
/// The farthest a creator's place for a body is boarded from (`board_mm`, #6877): content's farthest, a boat moored off
/// a bank. The world's search for clear ground to board from grows with it (`worldd::places::board_from`).
pub const BOARD_MOST_MM: i64 = 4_000;
/// The sections of a record: those the kind loader numbers, those the form runner reads (`forms`,
/// `roles`), those beside its meaning, and `from`, the short file a record is written from (#6478): the same
/// sections as a written entry's, so an activity from a short file is defined as it is written (#7307).
const SECTIONS: [&str; 24] = [
    "from",
    "format",
    "kind",
    "owner",
    "state",
    "links",
    "points",
    "slots",
    "children",
    "geometry",
    "motion",
    "loose",
    "forms",
    "roles",
    "looks",
    "text",
    "card",
    "howtos",
    "ground",
    "crew",
    "roams",
    "moves",
    "reactions",
    "building",
];
/// What is said of a `vehicle` section, also where a file brings the record along.
const OWN_VEHICLE: &str = "nothing a creator makes can be driven or steered yet: leave the vehicle section out and it \
     stands where it is put; to drive, place a vehicle of the world's library";
/// Namespaces never a creator's.
const RESERVED: [&str; 2] = ["souls", "eden"];

/// `souls:kind`'s full name and its rules.
pub fn kind() -> &'static (String, Kind) {
    static K: OnceLock<(String, Kind)> = OnceLock::new();
    K.get_or_init(|| {
        parse_kinds(SOURCE)
            .expect("souls:kind loads")
            .into_iter()
            .next()
            .expect("one kind")
    })
}

/// Whether `full` is the generic kind a definition is a node of.
pub fn is_definition(full: &str) -> bool {
    full == kind().0
}

/// A checked definition: the full name, the canonical bytes, the rules the edit check reads, and the record.
#[derive(Clone, Debug)]
pub struct Defined {
    pub full: String,
    pub bytes: Vec<u8>,
    pub kind: Kind,
    pub entry: Json,
    /// Its state fields by number, as a boot kind's definition holds them (`KindDef::state`); a timed field or a
    /// schedule is none of them, there as here.
    pub state: BTreeMap<u64, super::Field>,
    /// What the kind is as ground cover, when its record says (`ground`, section 25, #8371), checked as a boot kind's
    /// is ([`crate::world_model::cover_of`]).
    pub cover: Option<crate::world_model::Cover>,
    /// Its own movements (#10933, `moves`), each named `<full>/<movement>`, as `entry` names them in its steps and roles.
    pub moves: Vec<crate::moves::Move>,
}

pub(super) type Why = (&'static str, String);

fn invalid<T>(why: impl Into<String>) -> Result<T, Why> {
    Err(("kind.invalid", why.into()))
}

/// The refusal of a timed field the world cannot read ([`timed_checked`]).
pub const TIMED_MALFORMED: &str = "kind.timed-malformed";

/// Each `"type": "timed"` field of a record's `state` is one the world reads (#7636): a whole `n`, a `default` of three
/// whole numbers (`value`, `per_s`, `set_us`), and a whole `min` and `max` when given. Any other is refused
/// [`TIMED_MALFORMED`] naming the field, never left out when a thing of the kind is made.
fn timed_checked(entry: &Json) -> Result<(), Why> {
    let whole = |v: Option<&Json>| matches!(v, Some(Json::Int(n)) if i64::try_from(*n).is_ok());
    for (name, f) in entry.get("state").and_then(Json::obj).unwrap_or(&[]) {
        if f.get("type").and_then(Json::str) != Some("timed") {
            continue;
        }
        let bad = |why: &str| Err((TIMED_MALFORMED, format!("state.{name}: {why}")));
        if !matches!(f.get("n"), Some(Json::Int(n)) if u64::try_from(*n).is_ok()) {
            return bad("n is not a whole number");
        }
        let Some(d) = f.get("default") else {
            return bad("no default");
        };
        for part in ["value", "per_s", "set_us"] {
            if !whole(d.get(part)) {
                return bad(&format!("default.{part} is not a whole number"));
            }
        }
        for bound in ["min", "max"] {
            if f.get(bound).is_some() && !whole(f.get(bound)) {
                return bad(&format!("{bound} is not a whole number"));
            }
        }
    }
    Ok(())
}

/// A state field of the record and one of its values, `{"field", "is"}`: a role part's `while` and a role's `turn`
/// (souls#7921). `is` names a value of a bool, enum or int field; left out only where `own` is given (a role's name)
/// and the field is an enum one of whose values is that name.
/// A key it doesn't hold is told to `odd`.
fn field_is(
    w: &Json,
    state: Option<&Json>,
    own: Option<&str>,
    p: &str,
    odd: &dyn Fn(String) -> Result<(), Why>,
) -> Result<(), Why> {
    let at = |path: String, why: &str| invalid(format!("{path}: {why}"));
    let Some(o) = w.obj() else {
        return at(p.to_owned(), "an object: {\"field\", \"is\"}");
    };
    if let Some((k, _)) = o.iter().find(|(k, _)| k != "field" && k != "is") {
        odd(format!("{p}.{k}"))?;
    }
    let Some(fd) = w
        .get("field")
        .and_then(Json::str)
        .and_then(|f| state?.get(f))
    else {
        return at(format!("{p}.field"), "names a state field of this kind");
    };
    let values = fd.get("values").and_then(Json::arr);
    let ok = match (fd.get("type").and_then(Json::str), w.get("is")) {
        (Some("enum"), None) => {
            own.is_some_and(|r| values.is_some_and(|vs| vs.iter().any(|x| x.str() == Some(r))))
        }
        (_, None) => false,
        (Some("bool"), Some(is)) => matches!(is, Json::Bool(_)),
        (Some("enum"), Some(is)) => values.is_some_and(|vs| vs.contains(is)),
        (Some("int"), Some(is)) => matches!(is, Json::Int(_)),
        _ => false,
    };
    if !ok {
        let why = if own.is_some() {
            "a value of its field (a bool, enum or int field), or left out for an enum field one of whose values is the role's name"
        } else {
            "a value of its field (a bool, enum or int field)"
        };
        return at(format!("{p}.is"), why);
    }
    Ok(())
}

/// The sections an activity is written with, checked by the format's rules (`tools/entry/format.mjs`: `from`, `roles`
/// with its `now` line and `lasts_s`, `howtos`), each failure refused `kind.invalid` naming its path (#7307). A role is
/// a link of the kind to a body or a Soul, needed `required`, `replaceable` or `optional`, its members at the kind's
/// own body slots (`this`) or near it (`here`, `within_mm`, with slots of its own or a shape).
///
/// A key none of them holds is refused in a new record (`newer` none); one a world holds may be of a newer version
/// (#11180), so there it is written down in `newer`, by where it stands, and the rest is checked as ever.
fn activity_checked(entry: &Json, newer: Option<&RefCell<Vec<String>>>) -> Result<(), Why> {
    let at = |path: String, why: &str| invalid(format!("{path}: {why}"));
    let odd = |path: String| match newer {
        Some(words) => {
            words.borrow_mut().push(path);
            Ok(())
        }
        None => at(path, "not a key it holds"),
    };
    let name = |v: Option<&Json>| {
        v.and_then(Json::str).is_some_and(|n| {
            let mut c = n.chars();
            c.next().is_some_and(|f| f.is_ascii_lowercase())
                && c.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        })
    };
    let whole = |v: Option<&Json>, least: i128| matches!(v, Some(Json::Int(n)) if *n >= least);
    let only = |o: &[(String, Json)], keys: &[&str], p: &str| {
        (o.iter().filter(|(k, _)| !keys.contains(&k.as_str())))
            .try_for_each(|(k, _)| odd(format!("{p}.{k}")))
    };
    if let Some(f) = entry.get("from") {
        let ok = f
            .str()
            .and_then(|t| t.strip_prefix("content/activities/")?.strip_suffix(".json"))
            .is_some_and(|n| {
                !n.is_empty()
                    && n.chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_/-".contains(c))
            });
        if !ok {
            return at(
                "from".into(),
                "the short file it is written from, \"content/activities/<name>.json\"",
            );
        }
    }
    let links = entry.get("links");
    let slots = entry.get("slots");
    let state = entry.get("state");
    let body_slot = |n: &Json| {
        slots
            .and_then(|s| s.get(n.str()?))
            .and_then(|s| s.get("admits"))
            .and_then(Json::str)
            == Some("body")
    };
    if let Some(r) = entry.get("roles") {
        let Some(table) = r.obj() else {
            return at("roles".into(), "an object of roles");
        };
        for (role, v) in table {
            let p = format!("roles.{role}");
            if !name(Some(&Json::s(role))) {
                return at(p, "a name in lower_snake_case");
            }
            match role.as_str() {
                // #11932: two of its members need the ground between them free. A role may have the name.
                "across" if v.obj().is_none() => {
                    if *v != Json::Bool(true) {
                        return at(p, "true, or left out");
                    }
                    continue;
                }
                "lasts_s" => {
                    if !whole(Some(v), 1) {
                        return at(
                            p,
                            "how long a proposal lasts: a whole number of seconds above zero",
                        );
                    }
                    continue;
                }
                "now" => {
                    let Some(o) = v.obj() else {
                        return at(p, "an object: {\"floor\", \"stage\", \"ends\"}");
                    };
                    only(o, &["floor", "stage", "ends"], &p)?;
                    if let Some(f) = v.get("floor") {
                        let link =
                            |n: &str| links.and_then(|l| l.get(n)).filter(|l| l.obj().is_some());
                        let named = f.str().is_some_and(|n| {
                            n != "now" && (r.get(n).is_some() || link(n).is_some())
                        });
                        // #8648: `{"held": "<link>"}`, whoever holds the one thing at that link's end.
                        let held = f.obj().filter(|o| o.len() == 1).is_some()
                            && f.get("held")
                                .and_then(Json::str)
                                .and_then(link)
                                .is_some_and(|l| {
                                    l.get("from").and_then(Json::str) == Some("thing")
                                        && l.get("most") == Some(&Json::Int(1))
                                });
                        if !named && !held {
                            return at(
                                format!("{p}.floor"),
                                "names a role or a link of this kind, or is {\"held\": \"<link>\"}, a link \
                                 of most 1 from a thing: whoever holds that thing has the floor",
                            );
                        }
                    }
                    for (k, ty, why) in [
                        ("stage", "enum", "names an enum field of this kind"),
                        (
                            "ends",
                            "timed",
                            "names a timed field of this kind, counting down",
                        ),
                    ] {
                        if let Some(f) = v.get(k)
                            && f.str().and_then(|n| state?.get(n)?.get("type")?.str()) != Some(ty)
                        {
                            return at(format!("{p}.{k}"), why);
                        }
                    }
                    continue;
                }
                _ => {}
            }
            let link = links.and_then(|l| l.get(role));
            // No link of that name: no role, but a line of a newer version, as `now` and `lasts_s` once were.
            if link.is_none() && newer.is_some() {
                odd(p)?;
                continue;
            }
            if !matches!(
                link.and_then(|l| l.get("from")).and_then(Json::str),
                Some("body" | "soul")
            ) {
                return at(
                    p,
                    "a role is a link type of this kind whose from end is a body or a Soul",
                );
            }
            let Some(o) = v.obj() else {
                return at(p, "a role is an object: {\"need\", \"places\"}");
            };
            only(
                o,
                &[
                    "need", "least", "turns", "crew", "places", "move", "moves", "on_beat",
                    "follows", "open", "part", "turn", "leads", "handed", "with",
                ],
                &p,
            )?;
            // #10932: what an act's step may offer whoever holds it, and whose. A word of it this version doesn't know
            // is one of the role's (#11180).
            if let Some(h) = v.get("handed") {
                let mut h = h.clone();
                if newer.is_some()
                    && let Json::Obj(words) = &mut h
                {
                    only(words, &super::handed::WORDS, &format!("{p}.handed"))?;
                    words.retain(|(k, _)| super::handed::WORDS.contains(&k.as_str()));
                }
                if let Err((under, why)) = super::handed::role_checked(entry, &h) {
                    return at(format!("{p}.handed{under}"), &why);
                }
            }
            // #12224: what a member of it does it with: kinds, one of which it should have in hand or be at. Only the list
            // is checked: nobody is turned away without one, and a member's client names the nearest free one.
            if let Some(l) = v.get("with") {
                let lp = format!("{p}.with");
                let Some(list) = l.arr().filter(|l| !l.is_empty()) else {
                    return at(lp, "a list of kinds, never empty");
                };
                for (i, k) in list.iter().enumerate() {
                    let ok = k.str().is_some_and(|k| k.contains(':'));
                    if !ok || list[..i].contains(k) {
                        return at(format!("{lp}.{i}"), "a kind, \"namespace:name\", once");
                    }
                }
            }
            // #5434: a role whose members are apart from the activity's crew says `crew: false`.
            if v.get("crew").is_some_and(|c| *c != Json::Bool(false)) {
                return at(format!("{p}.crew"), "false, or left out");
            }
            if let Some(l) = v.get("least") {
                let most = match link.and_then(|l| l.get("most")) {
                    Some(Json::Int(n)) => *n,
                    _ => 1,
                };
                if !whole(Some(l), 0) {
                    return at(
                        format!("{p}.least"),
                        "a whole number, zero or more, or left out",
                    );
                }
                if matches!(l, Json::Int(n) if *n > most) {
                    return at(
                        format!("{p}.least"),
                        "at most the role's places (its link's most)",
                    );
                }
            }
            for (k, why) in [
                ("turns", "false, or left out"),
                ("follows", "true, or left out"),
                ("on_beat", "true, or left out"),
            ] {
                let want = k != "turns";
                if v.get(k).is_some_and(|b| *b != Json::Bool(want)) {
                    return at(format!("{p}.{k}"), why);
                }
            }
            if v.get("open").is_some_and(|b| !matches!(b, Json::Bool(_))) {
                return at(format!("{p}.open"), "true or false, or left out");
            }
            if !matches!(
                v.get("need").and_then(Json::str),
                Some("required" | "replaceable" | "optional")
            ) {
                return at(
                    format!("{p}.need"),
                    "one of required, replaceable, optional",
                );
            }
            let of_a_kind = |m: &Json| {
                m.str()
                    .is_some_and(|m| super::own_moves::parts(m).is_some())
            };
            if v.get("move")
                .is_some_and(|m| !name(Some(m)) && !of_a_kind(m))
            {
                return at(
                    format!("{p}.move"),
                    "a movement by its name, or one of another kind by its full name",
                );
            }
            if let Some(part) = v.get("part") {
                let pp = format!("{p}.part");
                let Some(o) = part.obj() else {
                    return at(
                        pp,
                        "an object: {\"act\", \"while\", \"on_beat\", \"on\", \"hands_at\"}",
                    );
                };
                only(o, &["act", "while", "on_beat", "on", "hands_at"], &pp)?;
                if !name(part.get("act")) {
                    return at(
                        format!("{pp}.act"),
                        "a form of the body's own kind, or with `on: this` of this kind, by name",
                    );
                }
                // #8301: a part may be a form of this thing (`on: this`), whose argument `hands_at` names is the contact
                // each of the role's places names (the format's check holds the two to one another).
                if part.get("on").is_some_and(|o| o.str() != Some("this")) {
                    return at(format!("{pp}.on"), "\"this\", or left out");
                }
                if part.get("hands_at").is_some()
                    && (part.get("on").is_none() || !name(part.get("hands_at")))
                {
                    return at(
                        format!("{pp}.hands_at"),
                        "an argument of the form, by name, on a part with `on: this`",
                    );
                }
                if part.get("on_beat").is_some_and(|b| *b != Json::Bool(true)) {
                    return at(format!("{pp}.on_beat"), "true, or left out");
                }
                if let Some(w) = part.get("while") {
                    field_is(w, state, None, &format!("{pp}.while"), &odd)?;
                }
            }
            // souls#7921: when it is this role's turn: a state field and its value, the shape a part's `while` has;
            // `is` left out, an enum field one of whose values is the role's own name. Only its shape is checked here:
            // the world publishes the field, and a member's client reads the turn from it.
            if let Some(t) = v.get("turn") {
                field_is(t, state, Some(role), &format!("{p}.turn"), &odd)?;
            }
            // souls#7922: the other roles this one leads (a deck's player leads the dancers): the roles whose part or play
            // waits on its holder. Only the names are checked: a member's client names the lead when nobody holds it.
            if let Some(l) = v.get("leads") {
                let lp = format!("{p}.leads");
                let Some(list) = l.arr().filter(|l| !l.is_empty()) else {
                    return at(lp, "a list of this kind's other roles, never empty");
                };
                for (i, n) in list.iter().enumerate() {
                    let ok = n.str().is_some_and(|n| {
                        n != role.as_str()
                            && !matches!(n, "now" | "lasts_s")
                            && table.iter().any(|(k, v)| k == n && v.obj().is_some())
                    });
                    if !ok || list[..i].contains(n) {
                        return at(format!("{lp}.{i}"), "names another role of this kind, once");
                    }
                }
            }
            let pp = format!("{p}.places");
            let Some(pl) = v.get("places").filter(|p| p.obj().is_some()) else {
                return at(pp, "an object: {\"in\", ...}");
            };
            let pobj = pl.obj().unwrap_or(&[]);
            let listed = pl.get("slots").and_then(Json::arr);
            match pl.get("in").and_then(Json::str) {
                Some("this") => {
                    only(pobj, &["in", "slots", "posture"], &pp)?;
                    let Some(list) = listed.filter(|l| !l.is_empty()) else {
                        return at(
                            format!("{pp}.slots"),
                            "a list of this kind's own slots, never empty",
                        );
                    };
                    if let Some(i) = list.iter().position(|n| !body_slot(n)) {
                        return at(
                            format!("{pp}.slots.{i}"),
                            "names a slot of this kind that admits a body",
                        );
                    }
                }
                Some("here") => {
                    only(
                        pobj,
                        &[
                            "in",
                            "within_mm",
                            "posture",
                            "slots",
                            "shape",
                            "apart_mm",
                            "row_mm",
                            "facing",
                        ],
                        &pp,
                    )?;
                    if !whole(pl.get("within_mm"), 1) {
                        return at(
                            format!("{pp}.within_mm"),
                            "how near the activity, whole millimetres above zero",
                        );
                    }
                    if pl.get("slots").is_some()
                        && !listed.is_some_and(|l| !l.is_empty() && l.iter().all(body_slot))
                    {
                        return at(
                            format!("{pp}.slots"),
                            "a list of this kind's own slots that admit a body, or left out",
                        );
                    }
                    match pl.get("shape").and_then(|s| s.str().or(Some(""))) {
                        None => {
                            if let Some(k) = ["apart_mm", "row_mm", "facing"]
                                .into_iter()
                                .find(|k| pl.get(k).is_some())
                            {
                                return at(format!("{pp}.{k}"), "a shape's, with \"shape\"");
                            }
                        }
                        Some(shape) => {
                            if !["ring", "rows", "line", "pairs"].contains(&shape) {
                                return at(format!("{pp}.shape"), "one of ring, rows, line, pairs");
                            }
                            if pl.get("slots").is_some() {
                                return at(
                                    format!("{pp}.slots"),
                                    "a shape or a list of slots, not both",
                                );
                            }
                            if pl.get("posture").is_some() {
                                return at(
                                    format!("{pp}.posture"),
                                    "a shape stands its members: no posture",
                                );
                            }
                            for k in ["apart_mm", "row_mm"] {
                                if pl.get(k).is_some() && !whole(pl.get(k), 1) {
                                    return at(format!("{pp}.{k}"), "whole millimetres above zero");
                                }
                            }
                            if let Some(f) = pl.get("facing")
                                && !matches!(f.str(), Some("front" | "centre"))
                                && !(f.str() == Some("partner") && shape == "pairs")
                            {
                                return at(
                                    format!("{pp}.facing"),
                                    "front, centre, or partner for pairs",
                                );
                            }
                        }
                    }
                }
                _ => return at(format!("{pp}.in"), "one of this, here"),
            }
            if pl
                .get("posture")
                .is_some_and(|x| !matches!(x.str(), Some("sit" | "lie")))
            {
                return at(format!("{pp}.posture"), "one of sit, lie");
            }
        }
    }
    if let Some(h) = entry.get("howtos") {
        let Some(table) = h.obj() else {
            return at("howtos".into(), "an object of how-tos");
        };
        let forms = entry.get("forms");
        for (n, h) in table {
            let p = format!("howtos.{n}");
            if !name(Some(&Json::s(n))) {
                return at(p, "a name in lower_snake_case");
            }
            let Some(o) = h.obj() else {
                return at(p, "a how-to is an object");
            };
            only(o, &["text", "steps"], &p)?;
            if h.get("text")
                .and_then(Json::str)
                .and_then(|t| entry.get("text")?.get(t))
                .is_none()
            {
                return at(format!("{p}.text"), "names an entry of the text table");
            }
            let Some(steps) = h.get("steps").and_then(Json::arr).filter(|s| !s.is_empty()) else {
                return at(format!("{p}.steps"), "a list of forms");
            };
            if let Some(i) = steps.iter().position(|s| {
                s.get("form")
                    .and_then(Json::str)
                    .and_then(|f| forms?.get(f))
                    .is_none()
            }) {
                return at(format!("{p}.steps.{i}.form"), "names a form of this kind");
            }
        }
    }
    Ok(())
}

/// The record with its objects' keys in order, recursively; a number that is not whole is refused.
pub(super) fn canonical(v: &Json) -> Result<Json, Why> {
    Ok(match v {
        Json::Num(t) => return invalid(format!("{t}: numbers are whole (mm, mdeg, permille)")),
        Json::Arr(a) => Json::Arr(a.iter().map(canonical).collect::<Result<_, _>>()?),
        Json::Obj(o) => {
            let mut o = o
                .iter()
                .map(|(k, v)| Ok((k.clone(), canonical(v)?)))
                .collect::<Result<Vec<_>, Why>>()?;
            o.sort_by(|a, b| a.0.cmp(&b.0));
            Json::Obj(o)
        }
        other => other.clone(),
    })
}

/// The full name a record's canonical bytes define: its `kind` and the hash of the bytes.
pub fn full_name(kind: &str, bytes: &[u8]) -> String {
    format!("{kind}@{}", Hash::of(Purpose::Kind, bytes))
}

/// Reads a record as sent (JSON text, any key order), checks it and gives its canonical form (see the module's notes).
/// `boot` holds the namespaces the world's boot kinds use. Its entry's amounts are each within the most of its
/// kind ([`most_of`]): one past it, in a record a world holds from before, is read as that; its bytes, its full name
/// and the numbers its fields and links go by stay as they are. A word this version doesn't know is no reason to drop
/// it either (#11180, [`super::newer`]): its entry says which acts and roles are refused for one.
pub fn read(sent: &[u8], boot: &dyn Fn(&str) -> bool) -> Result<Defined, Why> {
    read_as(sent, boot, Whose::Held)
}

/// [`read`] of a record somebody brings in a file: a word this version doesn't know is refused, as in a new one.
pub fn read_given(sent: &[u8], boot: &dyn Fn(&str) -> bool) -> Result<Defined, Why> {
    read_as(sent, boot, Whose::Given)
}

/// Where a record comes from: a world holds it, a file brings it, or somebody defines it now.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Whose {
    Held,
    Given,
    New,
}

/// [`read`]; a `new` record's numbers are asked for too ([`numbers_within`]), after the numbers with a rule of
/// their own (a state field's `n`, the bounds, a body's place), which are refused by that rule's name, and its movements
/// ([`super::own_moves::check`]), while it still names its own as it was sent.
fn read_as(sent: &[u8], boot: &dyn Fn(&str) -> bool, whose: Whose) -> Result<Defined, Why> {
    let (new, held) = (whose == Whose::New, whose == Whose::Held);
    if sent.len() > ENTRY_MOST {
        return Err((
            "kind.too-large",
            format!("{} bytes, over {ENTRY_MOST}", sent.len()),
        ));
    }
    let text = std::str::from_utf8(sent).or_else(|_| invalid("a record is UTF-8 JSON"))?;
    let mut entry = canonical(&json::parse(text).or_else(|e| invalid(format!("not JSON: {e}")))?)?;
    if entry.get("format").and_then(Json::str) != Some("souls-entry/1") {
        return invalid("format is souls-entry/1");
    }
    // What a record is known by is all of it, the words nobody knows here too.
    let bytes = entry.to_json().into_bytes();
    let newer = RefCell::new(match held {
        true => super::newer::sections_out(&mut entry, &SECTIONS),
        false => Vec::new(),
    });
    if let Some((key, _)) = entry
        .obj()
        .unwrap_or(&[])
        .iter()
        .find(|(k, _)| !SECTIONS.contains(&k.as_str()))
    {
        // #11169: whoever makes a cart or a boat to drive it is told what is so, and what to do.
        if key == "vehicle" {
            return invalid(OWN_VEHICLE);
        }
        return invalid(format!("a creator's kind has no {key} section"));
    }
    // #9006: where its crew stands, as a boot kind's entry says it.
    super::crew::Crew::read(&entry).or_else(invalid)?;
    super::roams::Roams::read(&entry).or_else(invalid)?;
    // What it begins by itself, each as an act of the world's (#2853).
    super::reactions::read_in(&mut entry, held.then_some(&newer)).or_else(invalid)?;
    let name = entry.get("kind").and_then(Json::str).unwrap_or("");
    let Some((ns, _)) = name.split_once(':') else {
        return invalid("kind is namespace:name");
    };
    if RESERVED.contains(&ns) || boot(ns) {
        return Err((
            "kind.namespace",
            format!("{ns}: is not the creator's; use your own namespace"),
        ));
    }
    // The import's numbers, 1 to 27, are a thing's own facts: 27 names the entry a thing borrows, and every reader of a
    // thing's amounts or kind takes it for that (`sim::forms::amounts`, `worldd::needs`). A number past a u64 is refused
    // too: the kind's loader would wrap it onto one of them.
    if let Some((field, n)) = entry
        .get("state")
        .and_then(Json::obj)
        .unwrap_or(&[])
        .iter()
        .find_map(|(k, v)| match v.get("n") {
            Some(Json::Int(n)) => match u64::try_from(*n) {
                Ok(m) if m >= crate::fields::ENTRY_FIELDS.start => None,
                _ => Some((k, *n)),
            },
            _ => None,
        })
    {
        return Err((
            "kind.field-reserved",
            format!(
                "state field {field} takes n {n}, not a number a kind may take: number it from {} to {}",
                crate::fields::ENTRY_FIELDS.start,
                crate::fields::ENTRY_FIELDS.end - 1
            ),
        ));
    }
    if let Some((field, f)) = entry
        .get("state")
        .and_then(Json::obj)
        .unwrap_or(&[])
        .iter()
        .find_map(|(k, v)| match v.get("n") {
            Some(Json::Int(n)) => u64::try_from(*n)
                .ok()
                .and_then(crate::fields::on_things)
                .map(|f| (k, f)),
            _ => None,
        })
    {
        return Err((
            "kind.field-reserved",
            format!(
                "state field {field} takes n {}, the engine's {}: number it from {} to {}",
                f.n,
                f.name,
                crate::fields::ENTRY_FIELDS.start,
                crate::fields::ENTRY_FIELDS.end - 1
            ),
        ));
    }
    if let Some(b) = entry
        .get("geometry")
        .and_then(|g| g.get("bounds_mm"))
        .and_then(Json::arr)
        && let Some(big) = b.iter().find(|v| match v {
            Json::Int(n) => *n > i128::from(BOUNDS_MOST_MM),
            _ => false,
        })
    {
        return Err((
            "kind.too-large",
            format!("geometry.bounds_mm {big:?} is over {BOUNDS_MOST_MM} mm"),
        ));
    }
    // What follows a state of the thing (#11564): with it, no box at all may be what always stands.
    super::follows::fits(&entry).or_else(invalid)?;
    let none = |v: &Json| super::follows::any(&entry) && v.arr().is_some_and(<[Json]>::is_empty);
    if let Some(v) = entry
        .get("geometry")
        .and_then(|g| g.get("solids_mm"))
        .filter(|v| !none(v))
    {
        own_solids(v)?;
    }
    activity_checked(&entry, held.then_some(&newer))?;
    timed_checked(&entry)?;
    if bytes.len() > ENTRY_MOST {
        return Err((
            "kind.too-large",
            format!("{} bytes, over {ENTRY_MOST}", bytes.len()),
        ));
    }
    // Each place a body takes (a slot that admits a body: a seat, a bed's side) lies within its bounds, and every
    // length the world reads for it is bounded ([`places_within`]), so a god's chair gets its seat as a boot chair does.
    places_within(&entry)?;
    let full = full_name(name, &bytes);
    let name = name.to_owned();
    let name = name.as_str();
    // #11540: what a building of it holds. A record the world has from before that this version would refuse keeps its
    // place, without its storeys, as one with a section nobody knows.
    if let Err(why) = super::building::check(&entry, bounds_of(&entry)) {
        if !held {
            return Err(why);
        }
        if let Json::Obj(all) = &mut entry {
            all.retain(|(k, _)| k != super::building::KEY);
        }
        newer.borrow_mut().push(super::building::KEY.to_owned());
    }
    // From here on every amount is within its most, so the kind and the entry say the same.
    if new {
        numbers_within(&entry, "", TOP)?;
        super::own_moves::check(&entry).or_else(invalid)?;
    }
    within_most(&mut entry);
    // The meaning the kind loader reads: the record less its forms, its roles and what sits beside it.
    let meaning = Json::Obj(
        entry
            .obj()
            .unwrap_or(&[])
            .iter()
            .filter(|(k, _)| {
                ![
                    "forms",
                    "roles",
                    "looks",
                    "text",
                    "card",
                    "ground",
                    "moves",
                    "reactions",
                ]
                .contains(&k.as_str())
            })
            .map(|(k, v)| {
                // The parts a page draws sit beside the bounds the loader reads.
                let v = match (k.as_str(), v) {
                    ("geometry", Json::Obj(g)) => {
                        Json::Obj(g.iter().filter(|(k, _)| k != "parts").cloned().collect())
                    }
                    // A timed field or a schedule is not an amount the loader holds: left out, as a boot entry's are
                    // (`worldd::acts::loaded`), so a creator's kind may have one (#6780). The record keeps it.
                    ("state", Json::Obj(st)) => Json::Obj(
                        st.iter()
                            .filter(|(_, f)| {
                                !matches!(
                                    f.get("type").and_then(Json::str),
                                    Some("timed" | "schedule")
                                )
                            })
                            .cloned()
                            .collect(),
                    ),
                    _ => v.clone(),
                };
                (k.clone(), v)
            })
            .collect(),
    );
    let source = entry_to_kind(&meaning.to_json()).or_else(invalid)?;
    let mut loaded = Kinds::default();
    let names = loaded.load(&[(name, &source)]);
    if let Some(e) = loaded.refused().first() {
        return invalid(format!("{e:?}"));
    }
    let state = (names.first())
        .and_then(|n| loaded.get(n.as_str()))
        .map(|def| def.state.clone())
        .unwrap_or_default();
    // Its rules as the loader gives a boot kind's (`Kinds::admits`): T3's kinds-file reader does not read the loader's
    // slot rows, so a record with slots read through it was refused.
    let mut kind = loaded
        .admits()
        .into_values()
        .next()
        .ok_or(("kind.invalid", "no kind".to_owned()))?;
    // A record that declares ways (`geometry.floors`, `stairs`, `ladders`: a god's model's measured tops) admits the
    // floors a thing of it is given for them (`worldd::buildsafe::with_buildings`), as the import lets a boot kind
    // with ways hold them: by what its record says, never by its name.
    // Ways it cannot read are refused, never dropped; each floor lies within its bounds ([`floors_within`]).
    let ways = super::ways::Ways::read(&entry).or_else(invalid)?;
    if !ways.is_empty() {
        floors_within(&entry, &ways)?;
        kind.children.insert(super::ways::FLOOR.to_owned());
    }
    // One that says what a building of it holds (#11540) admits its floors and its doors, as a house of the library.
    if super::building::has(&entry) {
        let holds = [super::ways::FLOOR, "thing"].map(str::to_owned);
        kind.children.extend(holds);
    }
    // One walked along its line gets its floor from the world (#11070).
    if super::ways::Deck::read(&entry).or_else(invalid)?.is_some() {
        kind.children.insert(super::ways::FLOOR.to_owned());
    }
    // One that stands up along its line has its boxes from the world (#11141): a word that can't be read is refused.
    super::ways::Border::read(&entry).or_else(invalid)?;
    // And one that is a doorway by itself, a gate.
    super::ways::Gateway::read(&entry).or_else(invalid)?;
    let cover = cover_in(&entry, name)?;
    // #10933: from here on a movement of its own is known by its full name, wherever the record names it.
    let moves = super::own_moves::moves(&entry, &full);
    super::own_moves::resolve(&mut entry, &full);
    if held {
        super::newer::mark(&mut entry, newer.into_inner());
    }
    Ok(Defined {
        full,
        bytes,
        kind,
        entry,
        state,
        cover,
        moves,
    })
}

/// A record's `ground` (#8371), read as the world reads a boot kind's section 25: none, or what the kind is as ground
/// cover; one the world would refuse is `kind.invalid`.
fn cover_in(entry: &Json, name: &str) -> Result<Option<crate::world_model::Cover>, Why> {
    let Some(ground) = entry.get("ground") else {
        return Ok(None);
    };
    let only = Json::Obj(vec![
        ("format".into(), Json::Str("souls-entry/1".into())),
        ("kind".into(), Json::Str(name.into())),
        (
            "owner".into(),
            entry
                .get("owner")
                .cloned()
                .unwrap_or(Json::Str("thing".into())),
        ),
        ("ground".into(), ground.clone()),
    ]);
    let line = entry_to_kind(&only.to_json()).or_else(invalid)?;
    crate::world_model::check_cover(&line).or_else(|e| invalid(format!("ground: {e:?}")))
}

/// A new definition as a creator sends it (an edit's define, a form's make of one): [`read`], then the rules that came
/// after records were first stored, which only a new definition meets (#7748, [`slot_places_within`]: a thing slot of
/// several names a place for each; #10175, [`tops_within`]: its tops read, and lie within it; #10391,
/// [`not_too_many`]: no more places and boxes than a kind may have; #10434, #10440,
/// [`numbers_within`]: no number past the most of its kind; [`acts_spelled`]: its acts and their arguments by names an
/// act is sent with; [`texts_plain`]: every other text of it is a plain word;
/// [`super::act_words`]: each made of words the world reads, and doing something; #10933,
/// [`super::own_moves::check`]: its own movements within their limits, and every movement it names one there is). A
/// stored record is read by [`read`] alone, so a revision kept before keeps its bytes and is still found (`stored`,
/// [`kinds_in`], [`entry_named`]).
pub fn read_new(sent: &[u8], boot: &dyn Fn(&str) -> bool) -> Result<Defined, Why> {
    let d = read_as(sent, boot, Whose::New)?;
    acts_spelled(&d.entry)?;
    texts_plain(&d.entry)?;
    super::act_words::acts_worded(&d.entry)?;
    effect_words_checked(&d.entry)?;
    super::newer::acts_known(&d.entry)?;
    super::reactions::no_ring(&[(&d.full, &d.entry)], &d.full)?;
    not_too_many(&d.entry)?;
    slot_places_within(&d.entry)?;
    tops_within(&d.entry)?;
    Ok(d)
}

/// The most a number of a kind's record is, either way from 0 (#10434): the whole numbers every reader of a record,
/// a page's as well as the world's, holds exactly.
pub const NUMBER_MOST: i128 = 9_007_199_254_740_991;

/// The most a length of a record is (#10440), mm, a number named `..._mm`: 100 km, farther than a world reaches across.
pub const LENGTH_MOST_MM: i128 = 100_000_000;
/// The most a length of the thing itself is, mm: 1 km, as its bounds ([`BOUNDS_MOST_MM`]).
pub const OWN_LENGTH_MOST_MM: i128 = BOUNDS_MOST_MM as i128;
/// The sections that say how a thing itself is laid out, whose lengths are its own: its body, and where on it its points,
/// slots, areas and crew are. A length anywhere else is how far off somebody or something may be.
pub const OWN_SECTIONS: [&str; 5] = ["geometry", "points", "slots", "areas", "crew"];
/// The most a speed is, mm a second (`..._mm_s`): 100 m/s.
pub const SPEED_MOST_MM_S: i128 = 100_000;
/// The most a time is, µs (`us`, `..._us`): a year. A point in time (`set_us`, `from_us`, `to_us`) isn't one.
pub const TIME_MOST_US: i128 = 365 * DAY_S * 1_000_000;
/// The most a step of an act waits (`us` in a step), and what a record says in ms or s (`..._ms`, `lasts_s`, `for_s`): a
/// day.
const DAY_S: i128 = 24 * 60 * 60;

/// The names of the lengths of a drawn shape (`looks.shape`, #10471), whole mm that don't say so: the page's own list
/// (`creator-kinds.ts`, `SHAPE_LENGTH`: also an outline's openings and top, and the width `w` of a face), and the cells
/// of what is laid out.
pub const DRAWN_LENGTHS: [&str; 20] = [
    "at", "size", "r", "r2", "h", "round", "profile", "path", "polygon", "holes", "top", "p",
    "pivot", "width", "height", "depth", "first", "column", "row", "w",
];
/// The most a drawn shape's stretch (`scale`) is, permille: ten times.
pub const DRAWN_SCALE_MOST: i128 = 10_000;

/// The part of a record a number is in, as far as its most goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The record itself, outside every section.
    Whole,
    /// One of [`OWN_SECTIONS`].
    Own,
    /// `looks`, outside its shape.
    Looks,
    /// `looks.shape`.
    Drawn,
    Other,
}

/// Where a number of a record stands: the name it, or the list it is in, is under; whether that is in a step of an act;
/// and the part of the record.
#[derive(Clone, Copy, Debug)]
pub struct Under<'a> {
    pub key: &'a str,
    pub step: bool,
    pub part: Part,
}

/// A whole record, under no name.
pub const TOP: Under<'static> = Under {
    key: "",
    step: false,
    part: Part::Whole,
};

impl Under<'_> {
    /// Where what is named `key` in the object here stands; `step`: the object is a step of an act.
    pub fn named<'a>(&self, key: &'a str, step: bool) -> Under<'a> {
        let part = match (self.part, key) {
            (Part::Whole, k) if OWN_SECTIONS.contains(&k) => Part::Own,
            (Part::Whole, "looks") => Part::Looks,
            (Part::Whole, _) => Part::Other,
            (Part::Looks, "shape") => Part::Drawn,
            (Part::Looks, _) => Part::Other,
            (part, _) => part,
        };
        Under { key, step, part }
    }
}

/// The most a number of a record is, either way from 0, and what it is, by where it stands: its unit is in its name
/// (#10440).
pub fn most_of(at: Under) -> (i128, &'static str) {
    let Under { key, step, part } = at;
    match key {
        "set_us" | "from_us" | "to_us" => (NUMBER_MOST, "a whole number"),
        "us" if step => (DAY_S * 1_000_000, "a wait of a day at most"),
        "lasts_s" | "for_s" => (DAY_S, "a time of a day at most"),
        k if k.ends_with("_mm_s") => (SPEED_MOST_MM_S, "a speed of 100 m/s at most"),
        "scale" if part == Part::Drawn => (DRAWN_SCALE_MOST, "a stretch of ten times at most"),
        k if part == Part::Own && k.ends_with("_mm")
            || part == Part::Drawn && DRAWN_LENGTHS.contains(&k) =>
        {
            (OWN_LENGTH_MOST_MM, "a length of 1 km at most")
        }
        k if k.ends_with("_mm") => (LENGTH_MOST_MM, "a length of 100 km at most"),
        k if k == "us" || k.ends_with("_us") => (TIME_MOST_US, "a time of a year at most"),
        k if k.ends_with("_ms") => (DAY_S * 1_000, "a time of a day at most"),
        _ => (NUMBER_MOST, "a whole number"),
    }
}

/// The least such a number of a new record is: as far below 0 as its most is above, but for how far off somebody or
/// something may be (`within_mm`), which is 1 mm or more.
pub fn least_of(at: Under) -> i128 {
    match at.key {
        "within_mm" => 1,
        _ => -most_of(at).0,
    }
}

/// `kind.invalid` (#10434, #10440): every number of a record is within the range of its kind ([`least_of`],
/// [`most_of`]); one that is not is named by where it stands (`forms.pour.needs.0.at_least`). `on` is [`Under`].
fn numbers_within(v: &Json, at: &str, on: Under) -> Result<(), Why> {
    let under = |k: &str| match at {
        "" => k.to_owned(),
        _ => format!("{at}.{k}"),
    };
    match v {
        Json::Int(n) => {
            let ((most, what), least) = (most_of(on), least_of(on));
            if (least..=most).contains(n) {
                return Ok(());
            }
            invalid(format!(
                "{at}: {n} is not {what}, from {least} to {most}; next: write a number in that \
                 range"
            ))
        }
        Json::Arr(a) => {
            for (i, v) in a.iter().enumerate() {
                numbers_within(v, &under(&i.to_string()), on)?;
            }
            Ok(())
        }
        Json::Obj(o) => {
            let step = v.get("step").is_some();
            o.iter()
                .try_for_each(|(k, v)| numbers_within(v, &under(k), on.named(k, step)))
        }
        _ => Ok(()),
    }
}

/// The sections that number what is in them: the `n` of a state field and of a link type is what the world knows it by,
/// no amount, so a stored record's stays as it is.
const NUMBERED: [&str; 2] = ["state", "links"];

/// Each number of a record past the most of its kind ([`most_of`]) as that ([`read`]), but for the numbers its fields
/// and links go by ([`NUMBERED`]).
fn within_most(entry: &mut Json) {
    let Json::Obj(sections) = entry else { return };
    for (section, v) in sections {
        let on = TOP.named(section, false);
        match v {
            Json::Obj(all) if NUMBERED.contains(&section.as_str()) => {
                for (name, v) in all {
                    at_most(v, on.named(name, false), Some("n"));
                }
            }
            _ => at_most(v, on, None),
        }
    }
}

/// [`within_most`] of `v`, which stands at `on`, but for the number `but` of it.
fn at_most(v: &mut Json, on: Under, but: Option<&str>) {
    let step = v.get("step").is_some();
    match v {
        Json::Int(n) => {
            let (most, _) = most_of(on);
            *n = (*n).clamp(-most, most);
        }
        Json::Arr(a) => a.iter_mut().for_each(|v| at_most(v, on, None)),
        Json::Obj(o) => {
            for (k, v) in o.iter_mut().filter(|(k, _)| Some(k.as_str()) != but) {
                at_most(v, on.named(k, step), None);
            }
        }
        _ => {}
    }
}

/// The most places one slot for things has (#10391): the library's most is 20, a wardrobe's rail.
pub const SLOT_PLACES_MOST: usize = 64;
/// The most places all the slots for things of a kind have together (#10391), one with no `places_mm` counted as one:
/// the library's most is 43, a deck's.
pub const PLACES_MOST: usize = 256;
/// The most walk boxes a kind lists (#10391, `geometry.solids_mm`): the library's most is 7.
pub const SOLIDS_MOST: usize = 64;
/// The most roles an activity has (#10932): the library's most is 5, a band's.
pub const ROLES_MOST: usize = 12;
/// The most letters of a role's name (#10932): the library's longest has 13.
pub const ROLE_NAME_MOST: usize = 32;

/// A form and each argument it takes is asked for by its name, in one word (`fill:<thing> amount=2`): a small letter,
/// then small letters, digits and `_`, as every kind of the library spells them. A name spelled otherwise is one no act
/// can be sent with.
fn acts_spelled(entry: &Json) -> Result<(), Why> {
    let spelled = |name: &str| {
        name.starts_with(|c: char| c.is_ascii_lowercase())
            && (name.chars()).all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    };
    let names = |v: Option<&Json>| -> Vec<String> {
        let all = v.and_then(Json::obj).unwrap_or(&[]).iter();
        all.map(|(k, _)| k.clone()).collect()
    };
    let no = |what: &str, name: &str| {
        // A long one is shown by its start, so the rule is still in the words however they are cut.
        let mut shown: String = name.chars().take(40).collect();
        if shown.len() < name.len() {
            shown.push('…');
        }
        invalid(format!(
            "{what} {shown:?} is no name an act is sent with: a small letter first, then small letters, digits and _"
        ))
    };
    for form in names(entry.get("forms")) {
        if !spelled(&form) {
            return no("the form", &form);
        }
        let takes = entry.get("forms").and_then(|f| f.get(&form)?.get("takes"));
        if let Some(arg) = names(takes).iter().find(|a| !spelled(a)) {
            return no(&format!("{form}'s argument"), arg);
        }
    }
    Ok(())
}

/// The signs that no plain word holds, wherever they stand, the curly quotes with the
/// straight ones.
const SIGNS: &str = "!\"$&'()*;<=>?[\\]`{|}‘’‚‛“”„‟";

/// The first sign in `text` that no plain word holds: one of [`SIGNS`], a line's end or another
/// control sign, or at a word's start `#`, `~` and `-`. A number below zero is none, nor is a `-` by
/// itself.
fn sign_in(text: &str) -> Option<char> {
    let starts = |word: &str| {
        let first = word.chars().next()?;
        let rest = &word[first.len_utf8()..];
        let number = rest.bytes().all(|b| b.is_ascii_digit() || b == b'.');
        (matches!(first, '#' | '~') || matches!(first, '-' | '–' | '—' | '―') && !number)
            .then_some(first)
    };
    let sign = |c: &char| SIGNS.contains(*c) || c.is_control();
    (text.chars().find(sign)).or_else(|| text.split(char::is_whitespace).find_map(starts))
}

/// `text` as it could be written instead: `_` where such signs stand, and none before a word.
fn without_signs(text: &str) -> String {
    let odd = |c: char| SIGNS.contains(c) || c.is_control();
    let words = text.split(' ').map(|word| {
        let word = word.trim_start_matches(['#', '~', '-', '–', '—', '―']);
        let parts: Vec<&str> = word.split(odd).filter(|p| !p.is_empty()).collect();
        parts.join("_")
    });
    let words: Vec<String> = words.filter(|w| !w.is_empty()).collect();
    words.join(" ").chars().take(40).collect()
}

/// `text`, at `at` of a record, is a plain word, or several ([`sign_in`]).
fn text_plain(text: &str, at: &str) -> Result<(), Why> {
    let Some(sign) = sign_in(text) else {
        return Ok(());
    };
    // A long one is shown by its start, so the rule is still in the words however they are cut.
    let mut shown: String = text.chars().take(40).collect();
    if shown.len() < text.len() {
        shown.push('…');
    }
    let instead = match without_signs(text) {
        w if sign_in(&w).is_some() || w.is_empty() => "write a word of letters".to_owned(),
        w => format!("{w:?} would do"),
    };
    invalid(format!(
        "{at}: {shown:?} has {sign:?}, which no name or value may hold there; {instead}"
    ))
}

/// The names and values of a kind are plain words: a slot, a choice, a default, a value a need asks
/// for. So is each key of a new record and each text in it ([`text_plain`]). Free are the texts only
/// people or the page read: `text`, `looks`, a card's tags and a list of drawn parts, whose `when` is written with such
/// signs. A colour's value in `geometry` is `#` and its digits. It asks the whole record, so a section or a word that
/// comes later is under it too. The operator's own import ([`read_given`]) isn't asked.
fn texts_plain(entry: &Json) -> Result<(), Why> {
    fn walk(v: &Json, at: &str, free: bool) -> Result<(), Why> {
        let colour = |s: &str| {
            let hex = s.strip_prefix('#').filter(|_| at.starts_with("geometry."));
            hex.is_some_and(|h| h.len() <= 8 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        };
        match v {
            Json::Str(s) if !free && !colour(s) => text_plain(s, at),
            Json::Arr(a) => {
                let free = free || matches!(at, "card.tags" | "geometry.parts");
                let mut rows = a.iter().enumerate();
                rows.try_for_each(|(i, v)| walk(v, &format!("{at}.{i}"), free))
            }
            Json::Obj(o) => o.iter().try_for_each(|(k, v)| {
                text_plain(k, at)?;
                walk(v, &format!("{at}.{k}"), free)
            }),
            _ => Ok(()),
        }
    }
    let sections = entry.obj().unwrap_or(&[]);
    (sections.iter()).try_for_each(|(k, v)| walk(v, k, matches!(k.as_str(), "text" | "looks")))
}

/// `kind.too-many` (#10391): a kind has at most [`SLOT_PLACES_MOST`] places in a slot for things, [`PLACES_MOST`] in all
/// of them, [`SOLIDS_MOST`] boxes and [`ROLES_MOST`] roles (#10932), each role by a name of at most [`ROLE_NAME_MOST`]
/// letters.
fn not_too_many(entry: &Json) -> Result<(), Why> {
    let no = |why: String| Err(("kind.too-many", why));
    let slots = entry.get("slots").and_then(Json::obj).unwrap_or(&[]);
    let mut all = 0;
    for (name, d) in slots {
        if d.get("admits").and_then(Json::str) != Some("thing") {
            continue;
        }
        let places = d.get("places_mm").and_then(Json::arr);
        let n = places.map_or(1, <[Json]>::len);
        if n > SLOT_PLACES_MOST {
            return no(format!(
                "slots.{name}.places_mm has {n} places; a slot has at most {SLOT_PLACES_MOST}"
            ));
        }
        all += n;
    }
    if all > PLACES_MOST {
        return no(format!(
            "its slots for things have {all} places in all; a kind has at most {PLACES_MOST}"
        ));
    }
    let boxes = entry.get("geometry").and_then(|g| g.get("solids_mm"));
    let boxes = boxes.and_then(Json::arr).map_or(0, <[Json]>::len);
    let of_states = super::follows::read(entry).unwrap_or_default();
    let boxes = boxes + of_states.iter().map(|w| w.solids.len()).sum::<usize>();
    // A building's walls have a limit of their own (#11540).
    if boxes > SOLIDS_MOST && !super::building::has(entry) {
        return no(format!(
            "geometry.solids_mm has {boxes} boxes; a kind has at most {SOLIDS_MOST}"
        ));
    }
    let roles = entry.get("roles").and_then(Json::obj).unwrap_or(&[]).iter();
    let line = |n: &str, v: &Json| match n {
        "now" | "lasts_s" => true,
        "across" => v.obj().is_none(),
        _ => false,
    };
    let named = roles.filter(|(n, v)| !line(n, v));
    let roles: Vec<&str> = named.map(|(n, _)| n.as_str()).collect();
    if roles.len() > ROLES_MOST {
        return no(format!(
            "roles has {} roles; an activity has at most {ROLES_MOST}",
            roles.len()
        ));
    }
    if let Some(long) = roles.iter().find(|n| n.len() > ROLE_NAME_MOST) {
        let start: String = long.chars().take(ROLE_NAME_MOST).collect();
        return invalid(format!(
            "roles.{start}…: a role's name is a short plain word, {ROLE_NAME_MOST} letters at most"
        ));
    }
    Ok(())
}

/// The most tops an entry states (#10175).
const TOPS_MOST: usize = 16;
/// How far a stated top may reach past `geometry.bounds_mm`, mm: a drawn edge a little past a rounded size.
const TOP_PAST_MM: i64 = 50;

/// #10175: `geometry.tops`, where a record states it, is a list of 1 to [`TOPS_MOST`] tops that read
/// ([`super::ways::Top::all`]), each within the record's `geometry.bounds_mm` but for [`TOP_PAST_MM`]: tops lie within
/// their thing. Every length here is within [`BOUNDS_MOST_MM`], so no sum overflows.
fn tops_within(entry: &Json) -> Result<(), Why> {
    let Some(stated) = entry.get("geometry").and_then(|g| g.get("tops")) else {
        return Ok(());
    };
    if !stated
        .arr()
        .is_some_and(|rows| (1..=TOPS_MOST).contains(&rows.len()))
    {
        return invalid(format!(
            "geometry.tops is a list of 1 to {TOPS_MOST} tops, each of top_mm, size_mm and at_mm, or left out"
        ));
    }
    let tops = super::ways::Top::all(entry).or_else(invalid)?;
    let Some([w, h, d]) = bounds_of(entry) else {
        return invalid(
            "a record that states geometry.tops states geometry.bounds_mm [x, y, z] in whole mm"
                .to_owned(),
        );
    };
    for (k, t) in tops.iter().enumerate() {
        let within = |at: i64, size: i64, span: i64| 2 * at.abs() + size <= span + 2 * TOP_PAST_MM;
        if !within(t.at[0], t.size[0], w)
            || !within(t.at[1], t.size[1], d)
            || t.top > h + TOP_PAST_MM
        {
            return invalid(format!(
                "geometry.tops row {k}: top {} mm, size {:?} mm at {:?} mm reaches outside geometry.bounds_mm \
                 [{w}, {h}, {d}]; a top lies within the thing's bounds",
                t.top, t.size, t.at
            ));
        }
    }
    Ok(())
}

/// `kind.floor-outside` (#6859): a record that declares ways states its `geometry.bounds_mm` `[x, y, z]`, and each of
/// its floors lies within them (x and z about the thing's origin, its top from 0 to y), so a floor is never where the
/// thing draws nothing. Every length here is within [`BOUNDS_MOST_MM`] (`Ways::read`, and the bounds' own check), so
/// no sum overflows.
fn floors_within(entry: &Json, ways: &super::ways::Ways) -> Result<(), Why> {
    let outside = |why: String| Err(("kind.floor-outside", why));
    let Some([w, h, d]) = bounds_of(entry) else {
        return outside(
            "a record that declares floors, stairs or ladders states geometry.bounds_mm [x, y, z] in whole mm"
                .to_owned(),
        );
    };
    for (k, f) in ways.floors.iter().enumerate() {
        let within = |at: i64, size: i64, span: i64| 2 * at.abs() + size <= span;
        if !within(f.at[0], f.size[0], w)
            || !within(f.at[1], f.size[1], d)
            || !(0..=h).contains(&f.top)
        {
            return outside(format!(
                "geometry.floors row {k}: top {} mm, size {:?} mm at {:?} mm reaches outside geometry.bounds_mm \
                 [{w}, {h}, {d}]; a floor lies within the thing's bounds",
                f.top, f.size, f.at
            ));
        }
    }
    Ok(())
}

/// A record's `geometry.bounds_mm` `[x, y, z]`, whole mm and none below 0 (each at most [`BOUNDS_MOST_MM`], checked
/// with the record's other bounds).
fn bounds_of(entry: &Json) -> Option<[i64; 3]> {
    let b: Vec<i64> = entry
        .get("geometry")?
        .get("bounds_mm")?
        .arr()?
        .iter()
        .map(|v| match v {
            Json::Int(n) => i64::try_from(*n).ok().filter(|n| *n >= 0),
            _ => None,
        })
        .collect::<Option<_>>()?;
    <[i64; 3]>::try_from(b).ok()
}

/// `kind.place-outside` (#6877): a record with a slot that admits a body states its `geometry.bounds_mm`, and each such
/// slot's point (`at_mm`, x and z about the thing's origin, its height from 0 to the top) lies within them, as a boot
/// kind's seat is on its model. Its height is the seat's height (SEATDEF); one above a body's standing reach is
/// refused when a body asks for it (`place-out-of-reach`), never here. Every length the world reads for the place
/// (`at_mm`, `fits_mm`, `apart_mm`, `board_mm` and its stand point's `at_mm`) is a whole number within
/// [`BOUNDS_MOST_MM`] either way (`kind.too-large` past it, `kind.invalid` when not whole), so the world's µm
/// arithmetic on it stays in `i64`.
fn places_within(entry: &Json) -> Result<(), Why> {
    let most = BOUNDS_MOST_MM.unsigned_abs();
    let mm = |v: &Json, what: &str| -> Result<i64, Why> {
        match v {
            Json::Int(n) if n.unsigned_abs() <= u128::from(most) => Ok(*n as i64),
            Json::Int(_) => Err((
                "kind.too-large",
                format!("{what} is over {BOUNDS_MOST_MM} mm either way"),
            )),
            _ => invalid(format!("{what} is a whole number of mm")),
        }
    };
    let row = |v: Option<&Json>, n: usize, what: &str| -> Result<Option<Vec<i64>>, Why> {
        let Some(v) = v else { return Ok(None) };
        match v.arr() {
            Some(a) if a.len() == n => a
                .iter()
                .map(|x| mm(x, what))
                .collect::<Result<_, _>>()
                .map(Some),
            _ => invalid(format!("{what} is {n} whole numbers of mm")),
        }
    };
    let slots = entry.get("slots").and_then(Json::obj).unwrap_or(&[]);
    for (name, d) in slots {
        if d.get("admits").and_then(Json::str) != Some("body") {
            continue;
        }
        let what = |k: &str| format!("slots.{name}.{k}");
        let fits = row(d.get("fits_mm"), 3, &what("fits_mm"))?;
        if let Some(v) = d.get("apart_mm") {
            mm(v, &what("apart_mm"))?;
        }
        // Boarded from clear ground at most [`BOARD_MOST_MM`] off (a boat moored off a bank): the world searches rings
        // out to it for each such place it registers, so a farther one is refused, never searched.
        if let Some(v) = d.get("board_mm") {
            let board = mm(v, &what("board_mm"))?;
            if !(0..=BOARD_MOST_MM).contains(&board) {
                return Err((
                    "kind.board-too-far",
                    format!(
                        "{} is {board} mm; a place is boarded from 0 to {BOARD_MOST_MM} mm off",
                        what("board_mm")
                    ),
                ));
            }
        }
        if let Some(p) = d.get("stand").and_then(Json::str)
            && let Some(at) = entry
                .get("points")
                .and_then(|ps| ps.get(p))
                .and_then(|p| p.get("at_mm"))
        {
            row(Some(at), 3, &format!("points.{p}.at_mm"))?;
        }
        let Some(at) = row(d.get("at_mm"), 3, &what("at_mm"))? else {
            continue;
        };
        let Some([w, h, dd]) = bounds_of(entry) else {
            return Err((
                "kind.place-outside",
                "a record with a slot that admits a body states geometry.bounds_mm [x, y, z] in whole mm".to_owned(),
            ));
        };
        // Each value is within a kilometre, so twice one is within `i64`. The space a place's other bodies take
        // (`fits_mm`, centred on its point, where a slot holds more than one) lies within the bounds too.
        let (fx, fz) = fits.as_ref().map_or((0, 0), |f| (f[0].abs(), f[2].abs()));
        let within = |at: i64, size: i64, span: i64| 2 * at.abs() + size <= span;
        if !within(at[0], fx, w) || !within(at[2], fz, dd) || !(0..=h).contains(&at[1]) {
            return Err((
                "kind.place-outside",
                format!(
                    "slots.{name}.at_mm {at:?} mm (fits_mm across x and z {fx}, {fz}) reaches outside \
                     geometry.bounds_mm [{w}, {h}, {dd}]; a body's place is on the thing"
                ),
            ));
        }
        // A line of holds (#7373): each hold on the thing, rising from the floor to the place, no step more than
        // [`HOLD_STEP_MOST_MM`] up, so a body climbs it hold by hold.
        let mut feet: Vec<[i64; 3]> = Vec::new();
        if let Some(p) = d.get("stand").and_then(Json::str)
            && let Some(s) = row(
                entry
                    .get("points")
                    .and_then(|ps| ps.get(p))
                    .and_then(|p| p.get("at_mm")),
                3,
                &format!("points.{p}.at_mm"),
            )?
        {
            feet.push([s[0], s[1], s[2]]);
        }
        if d.get("grips_mm").is_some() && d.get("holds_mm").is_none() {
            return Err((
                "kind.holds-not-a-line",
                format!(
                    "{}: grips belong to a line of holds (holds_mm)",
                    what("grips_mm")
                ),
            ));
        }
        if let Some(rows) = d.get("holds_mm") {
            let bad = |why: String| -> Result<(), Why> {
                Err((
                    "kind.holds-not-a-line",
                    format!("{}: {why}", what("holds_mm")),
                ))
            };
            let Some(rows) = rows.arr().filter(|r| !r.is_empty()) else {
                return bad("a list of holds, each [x, y, z] in whole mm".to_owned());
            };
            let mut below = 0;
            for (k, r) in rows.iter().enumerate() {
                let Some(p) = row(Some(r), 3, &format!("{} row {k}", what("holds_mm")))? else {
                    continue;
                };
                if !within(p[0], 0, w) || !within(p[2], 0, dd) || !(0..=h).contains(&p[1]) {
                    return bad(format!(
                        "row {k} {p:?} mm reaches outside geometry.bounds_mm [{w}, {h}, {dd}]"
                    ));
                }
                if p[1] <= below || p[1] - below > HOLD_STEP_MOST_MM {
                    return bad(format!(
                        "row {k} is {} mm above what is below it; each hold rises, at most {HOLD_STEP_MOST_MM} mm",
                        p[1] - below
                    ));
                }
                below = p[1];
                feet.push([p[0], p[1], p[2]]);
            }
            if at[1] < below || at[1] - below > HOLD_STEP_MOST_MM {
                return bad(format!(
                    "the place is {} mm above the top hold; it is at most {HOLD_STEP_MOST_MM} mm above it",
                    at[1] - below
                ));
            }
            feet.push([at[0], at[1], at[2]]);
        }
        // A line's grips (#7525): points of the thing only the hands hold, clear of the line its feet take.
        if let Some(rows) = d.get("grips_mm") {
            let bad = |why: String| -> Result<(), Why> {
                Err(("kind.grip-in-path", format!("{}: {why}", what("grips_mm"))))
            };
            let Some(rows) = rows.arr() else {
                return bad("a list of grips, each [x, y, z] in whole mm".to_owned());
            };
            for (k, r) in rows.iter().enumerate() {
                let Some(p) = row(Some(r), 3, &format!("{} row {k}", what("grips_mm")))? else {
                    continue;
                };
                if !within(p[0], 0, w) || !within(p[2], 0, dd) || !(0..=h).contains(&p[1]) {
                    return bad(format!(
                        "row {k} {p:?} mm reaches outside geometry.bounds_mm [{w}, {h}, {dd}]"
                    ));
                }
                let q = [p[0], p[1], p[2]];
                if feet
                    .windows(2)
                    .any(|s| near_segment(q, s[0], s[1], GRIP_CLEAR_MM))
                {
                    return bad(format!(
                        "row {k} {p:?} mm is within {GRIP_CLEAR_MM} mm of the line the feet take (the stand point, \
                         each hold, the place); a grip is held, never stood on or passed through"
                    ));
                }
                // Reached from a point the feet take that it is in the hand band above, across no farther than an arm.
                let (low, high) = GRIP_BAND_MM;
                let across = |f: &[i64; 3]| {
                    let d = |a: i64, b: i64| i128::from(a - b) * i128::from(a - b);
                    d(q[0], f[0]) + d(q[2], f[2])
                };
                let reach = i128::from(GRIP_REACH_MM) * i128::from(GRIP_REACH_MM);
                if !feet
                    .iter()
                    .any(|f| (low..=high).contains(&(q[1] - f[1])) && across(f) <= reach)
                {
                    return Err((
                        "kind.grip-out-of-reach",
                        format!(
                            "{} row {k} {p:?} mm: no point the feet take (the stand point, each hold, the place) is \
                             {low} to {high} mm below it and within {GRIP_REACH_MM} mm across; a hand on the line \
                             never reaches it",
                            what("grips_mm")
                        ),
                    ));
                }
            }
        }
    }
    Ok(())
}

/// #7748: what a slot says of the places of the things it holds, as `tools/entry/format.mjs` checks it: `places_mm` and
/// `hang` only on a slot that admits things (`kind.slot-places`, `kind.slot-hang`); a thing slot of several with a point
/// names a place for each (`kind.slot-one-point`), `most` of them, each `[x, y, z]` whole mm, no two the same
/// (`kind.slot-places`); `hang` is `true` with `fits_mm` (`kind.slot-hang`). So no row the world writes for a body's
/// place carries places or a hang (`slots_of`), and none for a thing slot of several stands its things at one point.
fn slot_places_within(entry: &Json) -> Result<(), Why> {
    let slots = entry.get("slots").and_then(Json::obj).unwrap_or(&[]);
    for (name, d) in slots {
        let things = d.get("admits").and_then(Json::str) == Some("thing");
        let most = match d.get("most") {
            Some(Json::Int(n)) => *n,
            _ => 1,
        };
        let places = d.get("places_mm");
        if let Some(h) = d.get("hang")
            && !(things && matches!(h, Json::Bool(true)) && d.get("fits_mm").is_some())
        {
            return Err((
                "kind.slot-hang",
                format!(
                    "slots.{name}.hang: a slot that admits things and states fits_mm only, true when what it holds hangs \
                     from its place"
                ),
            ));
        }
        if things && most > 1 && d.get("at_mm").is_some() && places.is_none() {
            return Err((
                "kind.slot-one-point",
                format!(
                    "slots.{name} admits {most} things at one point; name a place for each in places_mm, [x, y, z] \
                     in whole mm"
                ),
            ));
        }
        let Some(places) = places else { continue };
        let point = |v: &Json| match v.arr() {
            Some(a) if a.len() == 3 => a
                .iter()
                .map(|x| match x {
                    Json::Int(n) => i64::try_from(*n).ok(),
                    _ => None,
                })
                .collect::<Option<Vec<i64>>>(),
            _ => None,
        };
        let rows: Option<Vec<Vec<i64>>> = places.arr().and_then(|a| a.iter().map(point).collect());
        let apart = rows.as_ref().is_some_and(|r| {
            let mut seen = r.clone();
            seen.sort();
            seen.dedup();
            seen.len() == r.len()
        });
        let count = rows.as_ref().map_or(0, |r| r.len() as i128);
        if !(things && most > 1 && count == most && apart) {
            return Err((
                "kind.slot-places",
                format!(
                    "slots.{name}.places_mm: a slot that admits several things only, one place for each ({most}), \
                     each [x, y, z] in whole mm, no two the same"
                ),
            ));
        }
    }
    Ok(())
}

/// How near the line a body's feet take (its stand point, each hold, its place) a grip may not be, mm (#7525): a foot
/// beside the line's point and its width. Nearer, the body steps on it or passes through it.
pub const GRIP_CLEAR_MM: i64 = 150;

/// How far across (in plan, from the point its feet are on) a standard body's hand reaches a grip, mm (#7525): an arm
/// held out ahead, from a ladder's rung to its rails or a bunk's guard rail.
pub const GRIP_REACH_MM: i64 = 500;

/// How far above its feet a standard body's hand holds, mm: `sim::slots::holds::HAND_OVER_FEET` to `ARM_OVER_FEET`
/// (#7502), which a grip is reached within.
pub const GRIP_BAND_MM: (i64, i64) = (600, 1400);

/// Whether `q` is less than `most` from the segment `a` to `b`, all mm: exactly, in whole numbers.
fn near_segment(q: [i64; 3], a: [i64; 3], b: [i64; 3], most: i64) -> bool {
    let u: Vec<i128> = (0..3).map(|i| i128::from(b[i] - a[i])).collect();
    let v: Vec<i128> = (0..3).map(|i| i128::from(q[i] - a[i])).collect();
    let dot = |x: &[i128], y: &[i128]| x.iter().zip(y).map(|(p, q)| p * q).sum::<i128>();
    let (uv, uu, vv) = (dot(&u, &v), dot(&u, &u), dot(&v, &v));
    let m = i128::from(most) * i128::from(most);
    if uv <= 0 || uu == 0 {
        vv < m
    } else if uv >= uu {
        let e: Vec<i128> = (0..3).map(|i| v[i] - u[i]).collect();
        dot(&e, &e) < m
    } else {
        vv * uu - uv * uv < m * uu
    }
}

/// The most a line of holds rises from the floor to its first hold, between two holds, or from its top hold to its
/// place, mm (#7373): a body's step up.
pub const HOLD_STEP_MOST_MM: i64 = 600;

/// The most records [`stored`] keeps read.
const STORED_MOST: usize = 4096;

/// A stored record (a `souls:kind` node's bytes) read, when it defines `full`: from the cache by full name, which a
/// name can key because it is the hash of the bytes (the bytes are compared too), else read and kept. Every lookup of
/// a creator's kind (the loader, the commit's `Rules::kind`, the form runner) reads through it, so a record is parsed
/// once per process, not on every act or create. The cache holds what [`read`] gives, so it changes no answer.
pub fn stored(full: &str, bytes: &[u8]) -> Option<Arc<Defined>> {
    static CACHE: OnceLock<Mutex<BTreeMap<String, Arc<Defined>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(BTreeMap::new()));
    if let Ok(c) = cache.lock()
        && let Some(d) = c.get(full)
        && d.bytes == bytes
    {
        return Some(d.clone());
    }
    let d = Arc::new(read(bytes, &|_| false).ok().filter(|d| d.full == full)?);
    if let Ok(mut c) = cache.lock() {
        if c.len() >= STORED_MOST {
            c.clear();
        }
        c.insert(full.to_owned(), d.clone());
    }
    Some(d)
}

/// The kinds a record's forms create (each `create` effect's `kind`), as written.
pub fn creates(entry: &Json) -> Vec<&str> {
    let mut out = Vec::new();
    for (_, f) in entry.get("forms").and_then(Json::obj).unwrap_or(&[]) {
        for e in f.get("effects").and_then(Json::arr).unwrap_or(&[]) {
            if e.get("change").and_then(Json::str) == Some("create")
                && let Some(k) = e.get("kind").and_then(Json::str)
            {
                out.push(k);
            }
        }
    }
    out
}

/// The words the world reads in a form's effect, by its `change` (#9535): **one line for each change, and the one place
/// a new word is added**, in the pull request that teaches the world to read it. `x.y` is the word `y` of an object `x`
/// holds, `x[].y` of each object in the list `x`. `change` and `event` belong to every effect ([`ANY_EFFECT_WORDS`]).
/// The entry check (`tools/entry/format.mjs`) takes the same words and says which of them go together: both are tested
/// against `packages/form-rules/cases/words/effects.json`, so a word added on one side alone fails.
pub const EFFECT_WORDS: [(&str, &[&str]); 11] = [
    ("set", &["field", "field.arg", "to", "to.arg", "by", "rate"]),
    ("add", &["field", "by"]),
    (
        "draw",
        &[
            "outcomes",
            "outcomes[].name",
            "outcomes[].weight",
            "outcomes[].weight.field",
            "outcomes[].event",
            "outcomes[].set",
            "outcomes[].set[].field",
            "outcomes[].set[].to",
            "outcomes[].set[].to.arg",
        ],
    ),
    ("reparent", &["what", "what.arg", "into", "into.arg"]),
    ("link", &["link", "from", "from.next"]),
    ("unlink", &["link", "from", "to", "to.next"]),
    (
        "create",
        &[
            "kind",
            "into",
            "set",
            "set[].field",
            "set[].to",
            "set[].to.arg",
        ],
    ),
    ("remove", &["what", "what.arg", "what.held"]),
    (
        "timer",
        &["form", "after_us", "after_us.arg", "keep_pending"],
    ),
    ("offer", &["what", "what.held", "to", "to.link"]),
    (
        "transfer",
        &[
            "field",
            "from",
            "from.arg",
            "from.held",
            "into",
            "into.arg",
            "into_field",
            "amount",
            "amount.arg",
        ],
    ),
];

/// The words of every effect, whatever it changes.
pub const ANY_EFFECT_WORDS: [&str; 2] = ["change", "event"];

/// Every word in the effects of a record's forms (a long form's stages' too) is one the world reads
/// ([`EFFECT_WORDS`]); any other is `kind.invalid`, naming it, where it stands and the words the world knows there
/// (#9535). The world passes over a word it does not know and runs the effect without it, so a new definition that has
/// one is refused: it may be a slip, or a word of a newer release than this world's. Only a new definition is asked
/// ([`effects_checked`]); a record a world already holds is read without this ([`read`]), so that world still starts.
pub fn effect_words_checked(entry: &Json) -> Result<(), Why> {
    let effects = |f: &Json, at: &str| -> Result<(), Why> {
        for (i, e) in f
            .get("effects")
            .and_then(Json::arr)
            .unwrap_or(&[])
            .iter()
            .enumerate()
        {
            let at = format!("{at}.effects.{i}");
            let change = e.get("change").and_then(Json::str);
            let Some(words) = change
                .and_then(|c| EFFECT_WORDS.iter().find(|(k, _)| *k == c))
                .map(|(_, w)| *w)
            else {
                let changes: Vec<&str> = EFFECT_WORDS.iter().map(|(k, _)| *k).collect();
                let what = match change {
                    Some(c) => format!("this world does not know the change \"{c}\""),
                    None => "an effect names its change".to_owned(),
                };
                return Err((
                    "kind.invalid",
                    format!("{at}.change: {what}; it knows {}", changes.join(", ")),
                ));
            };
            words_known(e, &ANY_EFFECT_WORDS, words, "", &at)?;
        }
        Ok(())
    };
    for (form, f) in entry.get("forms").and_then(Json::obj).unwrap_or(&[]) {
        let at = format!("forms.{form}");
        effects(f, &at)?;
        for (i, stage) in f
            .get("stages")
            .and_then(Json::arr)
            .unwrap_or(&[])
            .iter()
            .enumerate()
        {
            effects(stage, &format!("{at}.stages.{i}"))?;
        }
    }
    Ok(())
}

/// Each word of `v`, an object at `under` (`""`, `"from."`, `"set[]."`) of an effect, a need, a step or the like whose
/// words are `any` and, by their path, `words`, is one of them, and so in each object it holds; `at` is where `v` stands in
/// the record. A list with no words of its own in `words` (a list field's whole value) holds the author's own names and is
/// not asked.
pub(super) fn words_known(
    v: &Json,
    any: &[&str],
    words: &[&str],
    under: &str,
    at: &str,
) -> Result<(), Why> {
    let known = || {
        let own = words
            .iter()
            .filter_map(|w| w.strip_prefix(under))
            .filter(|w| !w.contains(['.', '[']));
        any.iter().copied().chain(own)
    };
    for (word, held) in v.obj().unwrap_or(&[]) {
        let here = format!("{at}.{word}");
        if !known().any(|w| w == word) {
            let knows: Vec<&str> = known().collect();
            let knows = if knows.is_empty() {
                "a plain value stands here, not an object".to_owned()
            } else {
                format!("here it knows {}", knows.join(", "))
            };
            return Err((
                "kind.invalid",
                format!("{here}: this world does not know the word \"{word}\"; {knows}"),
            ));
        }
        match held {
            Json::Obj(_) => words_known(held, &[], words, &format!("{under}{word}."), &here)?,
            Json::Arr(items) => {
                let under = format!("{under}{word}[].");
                if words.iter().any(|w| w.starts_with(&under)) {
                    for (i, item) in items.iter().enumerate() {
                        words_known(item, &[], words, &under, &format!("{here}.{i}"))?;
                    }
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// The most full names said for a kind that a `create` names without its hash, or with another's.
const FITS_SAID: usize = 3;

/// Which forms start which sooner than the least, and how soon, µs.
type Quick<'a> = BTreeMap<&'a str, BTreeMap<&'a str, i128>>;

/// What form `f` writes on its thing: each field, and the value where it is always the same one.
fn written(f: &Json) -> Vec<(&str, Option<Json>)> {
    fn list<'a>(v: &'a Json, key: &str) -> &'a [Json] {
        v.get(key).and_then(Json::arr).unwrap_or(&[])
    }
    fn field(v: &Json) -> Option<&str> {
        v.get("field").and_then(Json::str)
    }
    let mut out = Vec::new();
    for e in list(f, "effects") {
        match e.get("change").and_then(Json::str) {
            Some("set" | "add") => {
                let to = e.get("to").filter(|v| v.obj().is_none());
                let to = to.map(|v| super::reactions::held(None, Some(v)));
                out.extend(field(e).map(|n| (n, to)));
            }
            // Any of its outcomes may be the one.
            Some("draw") => {
                let sets = list(e, "outcomes").iter().flat_map(|o| list(o, "set"));
                out.extend(sets.filter_map(|s| Some((field(s)?, None))));
            }
            _ => {}
        }
    }
    out
}

/// The reactions of `entry` to a change of its own that its forms begin, each at once: `(form, reaction)`. A form that
/// writes one same value begins one only where the world by itself (a reaction, a timer of `quick`) writes another too:
/// a gate that only shuts itself again comes to rest.
fn begun<'a>(entry: &'a Json, quick: &Quick<'a>) -> Vec<(&'a str, &'a str)> {
    let forms = entry.get("forms").and_then(Json::obj).unwrap_or(&[]);
    let mut reacts = super::reactions::of(entry);
    reacts.retain(|r| r.on == super::reactions::On::Changed);
    let forms: Vec<_> = (forms.iter())
        .map(|(name, f)| (name.as_str(), written(f)))
        .collect();
    let by_itself = |name: &str| {
        reacts.iter().any(|r| r.name == name) || quick.values().any(|to| to.contains_key(name))
    };
    let own: Vec<_> = (forms.iter())
        .filter(|(name, _)| by_itself(name))
        .flat_map(|(_, writes)| writes)
        .collect();
    let mut out = Vec::new();
    for (form, writes) in &forms {
        for r in &reacts {
            let begins = writes.iter().any(|(field, to)| {
                let other = || own.iter().any(|(f, v)| f == field && v != to);
                let taken = to.as_ref().is_none_or(|v| r.takes(v) && other());
                r.field.as_deref() == Some(*field) && taken
            });
            if begins {
                let act = forms.iter().find(|(name, _)| *name == r.name);
                out.extend(act.map(|(name, _)| (*form, *name)));
            }
        }
    }
    out
}

/// The forms of `entry` that change what stands of it, by a state `followed` names, or start one that does by `quick`.
fn lays<'a>(
    entry: &'a Json,
    followed: &[super::follows::While],
    quick: &Quick<'a>,
) -> Vec<&'a str> {
    let forms = entry.get("forms").and_then(Json::obj).unwrap_or(&[]);
    let stands = |field: &str| followed.iter().any(|w| w.field == field);
    let mut lays: Vec<&str> = (forms.iter())
        .filter(|(_, f)| written(f).iter().any(|(field, _)| stands(field)))
        .map(|(name, _)| name.as_str())
        .collect();
    loop {
        let more: Vec<&str> = (quick.iter())
            .filter(|(form, to)| !lays.contains(form) && to.keys().any(|t| lays.contains(t)))
            .map(|(form, _)| *form)
            .collect();
        if more.is_empty() {
            return lays;
        }
        lays.extend(more);
    }
}

/// A new record's forms' effects: one with a word the world does not know is refused `kind.invalid`
/// ([`effect_words_checked`]), one that the world would refuse each time it ran `kind.effects` (#3697 review): a
/// `create` of a kind `kinds` (the world's, by full name) does not hold, or into a slot of this kind that
/// does not admit it, or of a kind with solids (`solid`, the creator kinds that have them, by full name) into any slot;
/// and forms that start each other by `timer` in a ring that goes round sooner than
/// [`TIMER_LEAST_US`]. `kind` is this record's own rules. What depends on a form's arguments is left to the run, which
/// refuses that act alone.
pub fn effects_checked(
    entry: &Json,
    kind: &Kind,
    kinds: &BTreeMap<String, Kind>,
    solid: &BTreeMap<String, Value>,
) -> Result<(), Why> {
    effect_words_checked(entry)?;
    let no = |why: String| Err(("kind.effects", why));
    let forms = entry.get("forms").and_then(Json::obj).unwrap_or(&[]);
    let slots = entry.get("slots").and_then(Json::obj).unwrap_or(&[]);
    // The quick timers: form to the forms it starts sooner than the least, and how soon.
    // Parallel timers between two forms count once, at the soonest (a negative one, refused when it runs, as 0).
    let mut quick = Quick::new();
    let offers = |e: &Json| e.get("change").and_then(Json::str) == Some("offer");
    // A state that boxes follow (#11564) makes the walkers a new map each time: what changes one comes round again no
    // sooner than [`super::follows::LEAST_US`].
    let followed = super::follows::read(entry).unwrap_or_default();
    let most = match followed.is_empty() {
        true => TIMER_LEAST_US,
        false => super::follows::LEAST_US,
    };
    for (form, f) in forms {
        // #10932: a stage is a form without its kind's roles, so there is nobody it could offer to.
        for stage in f.get("stages").and_then(Json::arr).unwrap_or(&[]) {
            let effects = stage.get("effects").and_then(Json::arr).unwrap_or(&[]);
            if effects.iter().any(offers) {
                return no(format!(
                    "{form}: offers in a stage; next: offer in a form of its own"
                ));
            }
        }
        for e in f.get("effects").and_then(Json::arr).unwrap_or(&[]) {
            match e.get("change").and_then(Json::str) {
                Some("offer") => {
                    if let Err((under, why)) = super::handed::offered(entry, f, e) {
                        return no(format!("{form}: offer.{under}: {why}"));
                    }
                }
                Some("create") => {
                    let made = e.get("kind").and_then(Json::str).unwrap_or("");
                    let Some(k) = kinds.get(made) else {
                        // The kinds of that name here, each by the full name to write (#11041).
                        let fits: Vec<&str> = (kinds.keys().map(String::as_str))
                            .filter(|k| plain(k) == plain(made))
                            .take(FITS_SAID)
                            .collect();
                        return no(if fits.is_empty() {
                            format!(
                                "{form}: creates {made}, a kind this world neither pins nor defines (its full name)"
                            )
                        } else {
                            format!(
                                "{form}: creates {made}: write the full name, {}",
                                fits.join(" or ")
                            )
                        });
                    };
                    let into = e.get("into").and_then(Json::str).unwrap_or("");
                    if matches!(into, "actor_hand" | "here") {
                        continue;
                    }
                    let admits = (1u64..)
                        .zip(slots)
                        .find(|(_, (s, _))| s == into)
                        .and_then(|(n, _)| kind.slots.get(&n))
                        .is_some_and(|l| crate::world_model::takes(l, plain(made), &k.owner));
                    if !admits {
                        return no(format!(
                            "{form}: creates {} into {into}, a slot that does not admit it",
                            plain(made)
                        ));
                    }
                    // A made thing is not judged for what it would bury or cut off (BUILDSAFE judges edits and
                    // set-downs), so one with solids is made only into a hand, and judged when it is set down.
                    if solid.contains_key(made) {
                        return no(format!(
                            "{form}: creates {} into {into}, but a thing with solids is made only into a hand",
                            plain(made)
                        ));
                    }
                }
                Some("timer") => {
                    // One given with the act may be the shortest there is.
                    let us = match e.get("after_us") {
                        Some(Json::Int(us)) => Some(us),
                        Some(Json::Obj(_)) => Some(&1),
                        _ => None,
                    };
                    if let (Some(to), Some(us)) = (e.get("form").and_then(Json::str), us)
                        && *us < i128::from(most)
                    {
                        let soonest = quick
                            .entry(form.as_str())
                            .or_default()
                            .entry(to)
                            .or_insert(*us);
                        *soonest = (*soonest).min(*us);
                    }
                }
                _ => {}
            }
        }
    }
    let mut laying = Vec::new();
    if !followed.is_empty() {
        for (form, reaction) in begun(entry, &quick) {
            quick.entry(form).or_default().insert(reaction, 0);
        }
        laying = lays(entry, &followed, &quick);
    }
    // A ring of quick timers: the shortest way back to each form (Dijkstra over the forms), so the search is
    // polynomial in the record however many timers it has.
    for start in quick.keys() {
        let least = match laying.contains(start) {
            true => super::follows::LEAST_US,
            false => TIMER_LEAST_US,
        };
        let mut best: BTreeMap<&str, i128> = BTreeMap::from([(*start, 0)]);
        let mut due = std::collections::BinaryHeap::from([std::cmp::Reverse((0i128, *start))]);
        while let Some(std::cmp::Reverse((spent, at))) = due.pop() {
            if best.get(at).is_some_and(|b| *b < spent) {
                continue;
            }
            for (to, us) in quick.get(at).into_iter().flatten() {
                let spent = spent + (*us).max(0);
                if spent >= i128::from(least) {
                    continue;
                }
                if to == start {
                    return no(format!(
                        "{start}: starts itself again by timer within {spent} µs, under {least}{}",
                        match least == TIMER_LEAST_US {
                            true => "",
                            false => ", the least for one that sets a state geometry.while names",
                        }
                    ));
                }
                if best.get(to).is_none_or(|b| spent < *b) {
                    best.insert(to, spent);
                    due.push(std::cmp::Reverse((spent, to)));
                }
            }
        }
    }
    Ok(())
}

/// The field a thing carries when its kind's entry says `geometry.under: "open"` (`Uint(1)`): the ground gives it no box
/// under its slots (`sim::ground::scene`'s `under_slots`), as a rack's parts get none, since Souls build and take them
/// down from inside. Written where the thing's solids and slots are: the import for a seeded thing, the place for one
/// placed live.
pub const F_UNDER_OPEN: u64 = 105;

/// The field that names the kind a thing is shown as, by its plain name: one a creator defined in the same world (#11801).
/// A house whose wall was opened stays the thing it is, with all that is in it, and shows the walls it has now. It is
/// only a picture: what the thing is, does and stands on comes from its own kind and its own fields. Unset it is
/// `Uint(0)`: the thing's own kind. An edit that names a kind this world does not define is refused `edit.shown-as`, and
/// a definition that a thing is shown as is in use as one that a thing is of (`kind.in-use`), while no other revision of
/// its name stays.
pub const F_SHOWN_AS: u64 = 179;

/// What a value of [`F_SHOWN_AS`] that is none is answered.
pub const SHOWN_AS_MEANT: &str = "a thing is shown as a kind defined in this world, by its plain name with no @revision; 0 is its own kind";

/// The kind that `fields` say a thing is shown as, by its plain name.
pub fn shown_as(v: Option<&Value>) -> Option<&str> {
    match v {
        Some(Value::Text(n)) => Some(n.as_str()),
        _ => None,
    }
}

/// Whether `entry` says the ground under its slots stays open (`geometry.under: "open"`); `"boxed"`, the default, is
/// what an entry that says nothing gets.
pub fn under_open(entry: &Json) -> bool {
    entry
        .get("geometry")
        .and_then(|g| g.get("under"))
        .and_then(Json::str)
        == Some("open")
}

/// A placed thing's solids field (N1's field 12) for a kind of this record: its walk outline, from `geometry.bounds_mm`
/// as a boot kind's section 7 gives one ([`super::place::Geometry`]), so walkers go round it and the safety rule
/// judges it. `None` for a record with no bounds.
///
/// A thing lower than [`super::place::FLAT`] (#5916) gets boxes as high as what it draws ([`low_boxes`]) when it
/// can't be carried ([`carried_kind`]): the ground stands a body on its top when it is wide enough, and walks it round
/// when it is not (`sim::ground::scene::box_tops`), so a low platform from the kit is stood on and a body is never
/// inside it. One that can be carried (a plate, a sheet of paper), or that draws nothing measured (a place an activity
/// marks out), gets none and is walked over, as before: setting one down rebuilds no ground.
///
/// A record whose `geometry.solids_mm` lists its own boxes (`[[cx, cz, hx, hz, yaw mdeg, y0, y1]]`, mm, the thing's
/// frame: field 12's rows, as the import writes a seeded thing's from its model) gives those instead, so a thing with
/// gaps (a rack frame's two posts) is walked through where a seeded one is. A list [`read`] would refuse gives none:
/// a creator's record with one is never committed, and a content entry's are checked by its tests.
///
/// Boxes that stand only while a state of the thing says so (#11564, [`super::follows`]) are given as at its defaults.
///
/// A thing the world itself moves (`roams`, #10179) has none: it goes out of everybody's way and is in nobody's.
pub fn solids_of(entry: &Json) -> Option<Value> {
    if entry.get("roams").is_some() {
        return None;
    }
    let g = entry.get("geometry")?;
    if super::follows::any(entry) {
        return Some(super::follows::Now::of(entry, &|_| None, 1_000_000)?.solids);
    }
    if let Some(v) = g.get("solids_mm") {
        return own_solids(v).ok();
    }
    let b: Vec<i64> = g
        .get("bounds_mm")?
        .arr()?
        .iter()
        .map(|v| match v {
            Json::Int(n) => i64::try_from(*n).ok().filter(|n| *n >= 0),
            _ => None,
        })
        .collect::<Option<_>>()?;
    let [w, h, d] = <[i64; 3]>::try_from(b).ok()?;
    let mut o = super::place::Geometry {
        bounds_mm: [w, h, d],
        front: g.get("front").and_then(Json::str) != Some("none"),
    }
    .outlines();
    if carried_kind(entry) {
        // Never a low box (a top is stood on): one a step high blocks as one a millimetre higher.
        if let Some(b) = &mut o.walk {
            b[1] = b[1].max(super::place::FLAT + 1);
        }
    } else if o.walk.is_none() {
        return low_boxes(entry, [w, h, d]);
    }
    o.solids()
}

/// The least width of a part that a body stands on, mm: a body's footprint, as the ground has it
/// (`sim::ground::scene::FOOTPRINT`).
pub const FOOTPRINT_MM: i64 = 360;
/// The most boxes a low thing gets for its higher parts; one with more keeps the one box, at its highest.
const LOW_PARTS: usize = 16;
/// How far a part must rise over the rest to be a step of its own, mm: less is walked as the rest
/// (`sim::ground::scene::SUNK`).
const LOW_RISE: i64 = 10;

/// The boxes of a thing of `bounds` mm lower than [`super::place::FLAT`] that can't be carried, as field 12's rows
/// (#5916, #11395): one over all of it, as high as most of its outline is drawn ([`drawn_parts`], from the highest
/// down until they cover half of the bounds), and one of its own for each higher part wide enough to be stood on. So
/// a small part that stands up (a pillow on a mat, a kerb along a street) lifts nobody off the rest, and nobody's
/// foot is in a part it could stand on. Where the shapes never cover half, or nothing rises more than [`LOW_RISE`] over
/// the rest, the one box is as high as the highest. A thing with floors of its own (`geometry.floors`) gets the first box
/// alone: the import cuts one box, and no more, away where they are.
fn low_boxes(entry: &Json, [w, h, d]: [i64; 3]) -> Option<Value> {
    let parts = drawn_parts(entry)?;
    let highest = parts.first()?.top.min(h);
    let half = w.saturating_mul(d) / 2;
    let mut covered = 0i64;
    let most = parts
        .iter()
        .find(|p| {
            covered = covered.saturating_add(p.area);
            covered >= half
        })
        .map_or(highest, |p| p.top.min(h));
    let most = if highest <= most + LOW_RISE {
        highest
    } else {
        most
    };
    let mut rows = vec![[0, 0, w / 2, d / 2, 0, 0, most]];
    let foot = FOOTPRINT_MM / 2;
    rows.extend(
        parts
            .iter()
            .filter(|p| p.top.min(h) > most + LOW_RISE && p.half.iter().all(|x| *x >= foot))
            .map(|p| {
                [
                    p.at[0],
                    p.at[1],
                    p.half[0],
                    p.half[1],
                    p.yaw,
                    0,
                    p.top.min(h),
                ]
            }),
    );
    if rows.len() > 1 + LOW_PARTS {
        rows = vec![[0, 0, w / 2, d / 2, 0, 0, highest]];
    }
    if entry
        .get("geometry")
        .and_then(|g| g.get("floors"))
        .is_some()
    {
        rows.truncate(1);
    }
    rows.retain(|r| r[6] > 0);
    let int = |n: &i64| match u64::try_from(*n) {
        Ok(u) => Value::Uint(u),
        Err(_) => Value::Nint(n.unsigned_abs() - 1),
    };
    (!rows.is_empty()).then(|| {
        let row = |r: &[i64; 7]| Value::Array(r.iter().map(int).collect());
        Value::Array(rows.iter().map(row).collect())
    })
}

/// The one box that a low thing of this record was given before a small high part stopped lifting all of it (#11397):
/// over all of it, as high as the highest it draws. `None` for a thing that is not low, or gets no box as one
/// ([`solids_of`]).
pub fn low_box_at_its_highest(entry: &Json) -> Option<Value> {
    let g = entry.get("geometry")?;
    if g.get("solids_mm").is_some() || carried_kind(entry) {
        return None;
    }
    let mut mm = g.get("bounds_mm")?.arr()?.iter().map(|v| match v {
        Json::Int(n) => i64::try_from(*n).ok(),
        _ => None,
    });
    let [w, h, d] = [mm.next()??, mm.next()??, mm.next()??];
    if h >= super::place::FLAT {
        return None;
    }
    let top = drawn_parts(entry)?.first()?.top.min(h);
    let row = [0, 0, w / 2, d / 2, 0, 0, top].map(|n| u64::try_from(n).ok().map(Value::Uint));
    let row: Option<Vec<Value>> = row.into_iter().collect();
    (top > 0).then_some(Value::Array(vec![Value::Array(row?)]))
}

/// Whether a thing of this record can be carried (#5916): it has a `grip` point, a `take` form, or a crew to carry or
/// hold it (`state.carry_crew`, `state.hold_crew`). Such a thing is walked round or over, never stood on. A `loose`
/// section is not read so: it says how long a thing lies about, and rugs and stage floors have one.
pub fn carried_kind(entry: &Json) -> bool {
    let grip = entry
        .get("points")
        .and_then(Json::obj)
        .unwrap_or(&[])
        .iter()
        .any(|(_, p)| p.get("role").and_then(Json::str) == Some("grip"));
    let take = entry.get("forms").and_then(|f| f.get("take")).is_some();
    let crew = entry
        .get("state")
        .is_some_and(|s| s.get("carry_crew").is_some() || s.get("hold_crew").is_some());
    grip || take || crew
}

/// Whether a thing of `kind` (its full name) with `fields` can be carried (#5983), decided from its kind's record at
/// each read, never from a field stored on the thing: its boxes are never a top a body stands on
/// (`sim::ground::scene::box_tops`), since a crew may lift it from under one. A boot kind is decided by the world's
/// entries ([`Tree::carried_kinds`], by its entry name: field 27, else the kind's plain name), a creator's kind by its
/// own record in `tree` at the revision the thing names ([`defined_named`], by its full name). A boot kind has one
/// entry in a world (its folder's, which `worldd entries` replaces whole), so its current entry is the only one there
/// is. So a stored world, a creator's kind, a placed thing and a form's made thing are all read alike.
pub fn carried_of(tree: &Tree, kind: &str, fields: &BTreeMap<u64, Value>) -> bool {
    let name = match fields.get(&F_ENTRY_NAME) {
        Some(Value::Text(e)) => plain(e.as_str()),
        _ => plain(kind),
    };
    match tree.carried_kinds().get(name) {
        Some(c) => *c,
        None => defined_named(tree, kind).is_some_and(|d| carried_kind(&d.entry)),
    }
}

/// The field naming the Soul Actions entry a thing borrows (27, the import's `F_ENTRY`): a Mars chair's `eden:chair`.
const F_ENTRY_NAME: u64 = 27;

/// Whether each of `entries` (`souls-entry/1` records) can be carried, by its kind's plain name: what
/// [`Tree::set_carried_kinds`] is given where a world's entries are read (#5983).
pub fn carried_kinds<'a>(entries: impl IntoIterator<Item = &'a Json>) -> BTreeMap<String, bool> {
    entries
        .into_iter()
        .filter_map(|e| Some((plain(e.get("kind")?.str()?).to_owned(), carried_kind(e))))
        .collect()
}

/// One level shape a thing draws: its top over the thing's origin, the ground it covers (mm²), its middle, its half
/// sizes and its turn about the upright, mm and mdeg.
struct LevelShape {
    top: i64,
    area: i64,
    at: [i64; 2],
    half: [i64; 2],
    yaw: i64,
}

/// The shapes a thing of this record draws, the highest first (#5916): a kit's `geometry.parts` or a drawn look's
/// `looks.shape.shapes`. A box or a rounded box is centred on its `at` (its top half its `size` above it), a cylinder
/// or a cone stands on it (its top its `h` above it), as the kit measures its bounds. `None` when it draws no shapes,
/// or any shape is of another kind, turned off the level (`pitch`, `roll`) or scaled: a top not measured is never
/// guessed.
fn drawn_parts(entry: &Json) -> Option<Vec<LevelShape>> {
    let shapes = entry
        .get("geometry")
        .and_then(|g| g.get("parts"))
        .or_else(|| {
            entry
                .get("looks")
                .and_then(|l| l.get("shape"))
                .and_then(|s| s.get("shapes"))
        })?
        .arr()?;
    let int = |v: &Json| match v {
        Json::Int(n) => i64::try_from(*n).ok(),
        _ => None,
    };
    let mut parts = Vec::with_capacity(shapes.len());
    for sh in shapes {
        let level = ["pitch", "roll"]
            .iter()
            .all(|k| sh.get(k).is_none_or(|v| int(v) == Some(0)));
        if !level || sh.get("scale").is_some() {
            return None;
        }
        let three = |k: &str| {
            let v = sh.get(k)?.arr()?;
            Some([int(v.first()?)?, int(v.get(1)?)?, int(v.get(2)?)?])
        };
        let [x, y, z] = three("at")?;
        let (top, area, half) = match sh.get("kind")?.str()? {
            "box" | "rbox" => {
                let [w, h, d] = three("size")?;
                (y + h / 2, w.saturating_mul(d), [w / 2, d / 2])
            }
            "cyl" | "cone" => {
                // (by its wider end; a disc covers 3.14 of the square on its radius)
                let r = ["r", "r2"]
                    .iter()
                    .filter_map(|k| sh.get(k).and_then(int))
                    .max()?;
                let area = r.saturating_mul(r).saturating_mul(314) / 100;
                (y + int(sh.get("h")?)?, area, [r, r])
            }
            _ => return None,
        };
        let yaw = sh.get("yaw").and_then(int).unwrap_or(0).rem_euclid(360_000);
        parts.push(LevelShape {
            top,
            area,
            at: [x, z],
            half,
            yaw,
        });
    }
    parts.sort_by_key(|p| std::cmp::Reverse(p.top));
    Some(parts)
}

/// `geometry.solids_mm` as field 12's rows. Each row is seven whole mm, `[cx, cz, hx, hz, yaw mdeg, y0, y1]`, its half
/// sizes and heights none below 0 and its top above its bottom, else `kind.invalid`. That is the seven a kind gives:
/// a seeded thing's nine (the import's tag and `abs` after them) are refused by name, not read as seven. A value
/// past [`BOUNDS_MOST_MM`] either way is `kind.too-large`, as a bound past it is, so the µm arithmetic stays in `i64`.
fn own_solids(v: &Json) -> Result<Value, Why> {
    solid_rows(v, "geometry.solids_mm")
}

/// [`own_solids`] of rows that stand elsewhere in the record, at `named`.
pub(super) fn solid_rows(v: &Json, named: &str) -> Result<Value, Why> {
    let int = |n: i64| match u64::try_from(n) {
        Ok(u) => Value::Uint(u),
        Err(_) => Value::Nint(n.unsigned_abs() - 1),
    };
    const ROW: &str = "[cx, cz, hx, hz, yaw_mdeg, y0, y1]";
    let rows = v
        .arr()
        .filter(|a| !a.is_empty())
        .ok_or(("kind.invalid", format!("{named} is a list of rows {ROW}")))?;
    let mut out = Vec::with_capacity(rows.len());
    for (k, r) in rows.iter().enumerate() {
        let n: Vec<i128> = r
            .arr()
            .and_then(|a| {
                a.iter()
                    .map(|x| match x {
                        Json::Int(i) => Some(*i),
                        _ => None,
                    })
                    .collect()
            })
            .ok_or(("kind.invalid", format!("{named} row {k} is whole mm {ROW}")))?;
        if n.len() == 9 {
            return invalid(format!(
                "{named} row {k} has nine values, a seeded thing's (its tag and abs): a kind's row is {ROW}"
            ));
        }
        let Ok([cx, cz, hx, hz, yaw, y0, y1]) = <[i128; 7]>::try_from(n) else {
            return invalid(format!("{named} row {k} is seven values {ROW}"));
        };
        let row = [cx, cz, hx, hz, yaw, y0, y1];
        let most = i128::from(BOUNDS_MOST_MM);
        if let Some(big) = row.iter().find(|v| !(-most..=most).contains(*v)) {
            return Err((
                "kind.too-large",
                format!("{named} row {k}: {big} is over {BOUNDS_MOST_MM} mm"),
            ));
        }
        if hx < 0 || hz < 0 || y0 < 0 || y1 <= y0 {
            return invalid(format!(
                "{named} row {k}: half sizes and heights none below 0, the top above the bottom"
            ));
        }
        // Each is within ±BOUNDS_MOST_MM, so an i64.
        out.push(Value::Array(
            row.iter()
                .map(|v| int(i64::try_from(*v).unwrap_or(0)))
                .collect(),
        ));
    }
    Ok(Value::Array(out))
}

/// A placed thing's slots field (field 13, `[[n, x, y, z, yaw mdeg, capacity, hang drop, width hangs, places...]]` mm, the thing's frame) for a kind of
/// this record, as the import writes a seeded thing's: each slot numbered 1, 2, ... in the record's order (as the kind
/// numbers them), at its `at_mm`, turned `yaw_mdeg` (else 0), holding `most` (else 1). A slot with no `at_mm` gives no
/// point (a hand, a carry). `None` for a record whose slots give no point, so a stand or a bay placed live seats parts
/// at the points one seeded from a world's facts does.
pub fn slots_of(entry: &Json) -> Option<Value> {
    let whole = |v: Option<&Json>| match v {
        Some(Json::Int(n)) => i64::try_from(*n).ok(),
        _ => None,
    };
    let int = |n: i64| match u64::try_from(n) {
        Ok(u) => Value::Uint(u),
        Err(_) => Value::Nint(n.unsigned_abs() - 1),
    };
    let rows: Vec<Value> = (1i64..)
        .zip(entry.get("slots")?.obj()?)
        .filter_map(|(n, (_, s))| {
            let at = s.get("at_mm")?.arr()?;
            let [x, y, z] = [0, 1, 2].map(|k| whole(at.get(k)));
            let mut r = vec![
                int(n),
                int(x?),
                int(y?),
                int(z?),
                int(whole(s.get("yaw_mdeg")).unwrap_or(0)),
                int(whole(s.get("most")).unwrap_or(1)),
            ];
            // #7748: what hangs in it hangs by its shorter side, the longer of the width and depth it fits hanging down:
            // how far below its place its middle is (half that side, 0 when nothing hangs), and 1 when that side is the
            // width (else 0); then its places, three by three, when it names them (`sim::ground::scene::slot_spot`).
            // Only a slot that admits things: a body's place never carries places or a hang.
            let things = s.get("admits").and_then(Json::str) == Some("thing");
            let hangs = things && matches!(s.get("hang"), Some(Json::Bool(true)));
            let fits = s.get("fits_mm").and_then(Json::arr);
            let side = |k: usize| fits.and_then(|f| whole(f.get(k))).unwrap_or(0);
            let (width, depth) = (side(0), side(2));
            let places = s.get("places_mm").and_then(Json::arr).filter(|_| things);
            if hangs || places.is_some() {
                let down = if hangs { width.max(depth) } else { 0 };
                r.push(int(down / 2));
                r.push(int(i64::from(hangs && width > depth)));
                for p in places.unwrap_or(&[]) {
                    for k in 0..3 {
                        r.push(int(whole(p.arr().and_then(|a| a.get(k)))?));
                    }
                }
            }
            Some(Value::Array(r))
        })
        .collect();
    (!rows.is_empty()).then_some(Value::Array(rows))
}

/// How slot `n` of a thing with `fields` is turned in the thing's axes, millidegrees about +y: as the thing's own slots
/// field ([`slots_of`]) has it, else its `yaw_mdeg` in the `entry` it reads its slots from, else 0. The page faces a body
/// in a slot by the same row, so a thing keeps the turn it was placed with when its entry changes.
///
/// A place to lie on whose row says 0 is one from before its kind said which way one lies there (#11741): the entry says
/// it, as it says where the place is. A row laid on an outline, or borrowed with a definition, is that thing's own.
pub fn slot_yaw(fields: &BTreeMap<u64, Value>, entry: &Json, n: u64) -> i64 {
    let int = |v: &Value| match v {
        Value::Uint(u) => i64::try_from(*u).ok(),
        Value::Nint(u) => i64::try_from(*u).ok().map(|u| -u - 1),
        _ => None,
    };
    let own = match fields.get(&crate::select::F_SLOTS) {
        Some(Value::Array(rows)) => rows.iter().find_map(|r| match r {
            Value::Array(r) if r.first() == Some(&Value::Uint(n)) => {
                Some(r.get(4).and_then(int).unwrap_or(0))
            }
            _ => None,
        }),
        _ => None,
    };
    let slot = || {
        let k = usize::try_from(n).ok()?.checked_sub(1)?;
        Some(&entry.get("slots")?.obj()?.get(k)?.1)
    };
    let written = || match slot()?.get("yaw_mdeg")? {
        Json::Int(m) => i64::try_from(*m).ok(),
        _ => None,
    };
    let laid = [crate::select::F_OUTLINE, crate::tree::F_BORROWS];
    let unsaid = |yaw: &i64| {
        *yaw == 0
            && !laid.iter().any(|f| fields.contains_key(f))
            && slot().and_then(|s| s.get("posture")).and_then(Json::str) == Some("lie")
    };
    own.filter(|yaw| !unsaid(yaw)).or_else(written).unwrap_or(0)
}

/// The places of slot `n` (numbered 1, 2, ... in the entry's order, as [`slots_of`] numbers them) of an entry, `[x, y, z]`
/// mm in the thing's frame (#7748): its `places_mm`, one for each thing it admits, else its `at_mm` alone. `None` when
/// the slot names no point. What a slot of several holds stands at these, each at its own, never all at one.
pub fn slot_places(entry: &Json, n: u64) -> Option<Vec<[i64; 3]>> {
    let whole = |v: Option<&Json>| match v {
        Some(Json::Int(k)) => i64::try_from(*k).ok(),
        _ => None,
    };
    let point = |v: &Json| {
        let a = v.arr()?;
        (a.len() == 3).then_some(())?;
        Some([whole(a.first())?, whole(a.get(1))?, whole(a.get(2))?])
    };
    let (_, s) = entry
        .get("slots")?
        .obj()?
        .get(usize::try_from(n.checked_sub(1)?).ok()?)?;
    match s.get("places_mm").and_then(Json::arr) {
        Some(rows) => rows.iter().map(point).collect(),
        None => Some(vec![point(s.get("at_mm")?)?]),
    }
}

/// Whether what slot `n` of an entry holds hangs from its place (#7748, `hang`): a cloth on a line, its top edge there.
pub fn slot_hangs(entry: &Json, n: u64) -> bool {
    entry
        .get("slots")
        .and_then(Json::obj)
        .and_then(|o| o.get(usize::try_from(n.checked_sub(1)?).ok()?))
        .is_some_and(|(_, s)| matches!(s.get("hang"), Some(Json::Bool(true))))
}

/// The solids each creator kind gives what is placed of it ([`solids_of`]), by full name: kinds with none left out.
pub fn solids_in(tree: &Tree) -> BTreeMap<String, Value> {
    nodes(tree)
        .into_iter()
        .filter_map(|(_, full, bytes)| {
            let d = stored(&full, &bytes)?;
            Some((full, solids_of(&d.entry)?))
        })
        .collect()
}

/// The full name a `souls:kind` node's fields name, if they name one.
pub fn named(fields: &BTreeMap<u64, Value>) -> Option<&str> {
    match fields.get(&NAME) {
        Some(Value::Text(n)) => Some(n.as_str()),
        _ => None,
    }
}

/// Every `souls:kind` node at the root: its id, the full name and the bytes it holds.
pub fn nodes(tree: &Tree) -> Vec<(crate::ids::Id, String, Vec<u8>)> {
    let root = tree.root();
    let Some(cs) = tree.children(root) else {
        return Vec::new();
    };
    cs.iter()
        .filter_map(|h| tree.node(*h))
        .filter(|n| is_definition(n.kind().as_str()))
        .filter_map(|n| {
            let full = named(n.fields())?.to_owned();
            let bytes = match n.fields().get(&ENTRY) {
                Some(Value::Bytes(b)) => b.clone(),
                _ => return None,
            };
            Some((n.id(), full, bytes))
        })
        .collect()
}

/// Whether a `souls:kind` node at the root defines `full` (or it is `souls:kind` itself): what a replica asks when a
/// create names a kind its header does not pin. Reads the root's children only.
pub fn defines(tree: &Tree, full: &Name) -> bool {
    if is_definition(full.as_str()) {
        return true;
    }
    let root = tree.root();
    tree.children(root).is_some_and(|cs| {
        cs.iter()
            .filter_map(|h| tree.node(*h))
            .any(|n| is_definition(n.kind().as_str()) && named(n.fields()) == Some(full.as_str()))
    })
}

/// The definition a `souls:kind` node at the root of `tree` holds for `full`, by the loader; `None` for any other.
/// Reads the root's children and the one record that names it.
pub fn defined_named(tree: &Tree, full: &str) -> Option<Arc<Defined>> {
    let root = tree.root();
    let n = tree
        .children(root)?
        .iter()
        .filter_map(|h| tree.node(*h))
        .find(|n| is_definition(n.kind().as_str()) && named(n.fields()) == Some(full))?;
    let Some(Value::Bytes(b)) = n.fields().get(&ENTRY) else {
        return None;
    };
    stored(full, b)
}

/// The rules of `full`, a kind defined in `tree` (or `souls:kind` itself), by the loader; `None` for any other.
pub fn kind_named(tree: &Tree, full: &str) -> Option<Kind> {
    if is_definition(full) {
        return Some(kind().1.clone());
    }
    defined_named(tree, full).map(|d| d.kind.clone())
}

/// The record (`souls-entry/1`, forms included) of `full`, a kind defined in `tree`: what the form runner reads for a
/// thing of a creator's kind, as it reads a content entry for a boot kind (#3697 gap 2).
pub fn entry_named(tree: &Tree, full: &str) -> Option<Json> {
    defined_named(tree, full).map(|d| d.entry.clone())
}

/// The loader: the kinds a world's `souls:kind` nodes define, with `souls:kind` itself, by full name. A node whose
/// record no longer reads (it never should: each was checked when committed) is left out.
pub fn kinds_in(tree: &Tree) -> BTreeMap<String, Kind> {
    let mut out = BTreeMap::from([kind().clone()]);
    for (_, full, bytes) in nodes(tree) {
        if let Some(d) = stored(&full, &bytes) {
            out.insert(full, d.kind.clone());
        }
    }
    out
}

/// The namespaces of a set of full kind names.
pub fn namespaces<'a>(names: impl Iterator<Item = &'a str>) -> std::collections::BTreeSet<String> {
    names
        .filter_map(|n| plain(n).split_once(':').map(|(ns, _)| ns.to_owned()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solids(text: &str) -> Result<Value, Why> {
        own_solids(&json::parse(text).unwrap())
    }

    /// A creator's record with `solids_mm` as given, through [`read`].
    fn record(solids_mm: &str) -> Result<Defined, Why> {
        let text = format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:frame", "owner": "thing",
                "geometry": {{"bounds_mm": [1219, 2438, 76], "solids_mm": {solids_mm}}}}}"#
        );
        read(text.as_bytes(), &|_| false)
    }

    /// A creator's kind whose one form has `effects`, as sent.
    fn sent_with(effects: &str) -> String {
        format!(
            r#"{{"format": "souls-entry/1", "kind": "yard:glow", "owner": "thing",
                "state": {{"lit": {{"n": 28, "type": "bool", "default": false, "audience": {{"rule": "everyone"}}}}}},
                "links": {{"holder": {{"n": 1, "from": "body", "most": 1, "audience": {{"rule": "everyone"}}}}}},
                "forms": {{"light": {{"who": "anyone", "starts": "act", "effects": [{effects}]}}}}}}"#
        )
    }

    /// A kind with a word in each place that holds a name or a value.
    const BENCH: &str = r##"{"format": "souls-entry/1", "kind": "yard:bench", "owner": "thing",
      "state": {"on": {"n": 28, "type": "bool", "default": false, "audience": {"rule": "everyone"}},
        "way": {"n": 29, "type": "enum", "values": ["up", "low"], "default": "low", "audience": {"rule": "everyone"}},
        "over": {"n": 30, "type": "timed", "default": {"value": 0, "per_s": 0, "set_us": 0}, "audience": {"rule": "everyone"}},
        "rows": {"n": 31, "type": "list", "most": 4, "of": {"lane": {"type": "int"}}, "default": [], "audience": {"rule": "everyone"}},
        "note": {"n": 32, "type": "text", "default": "blank", "audience": {"rule": "everyone"}}},
      "links": {"holder": {"n": 1, "from": "body", "most": 1}},
      "points": {"front": {"role": "stand", "at_mm": [0, 0, 700]}},
      "slots": {"left": {"admits": "body", "posture": "sit", "at_mm": [0, 450, 0], "stand": "front"}},
      "children": {"mat": {"kind": "yard:mat", "most": 1}},
      "geometry": {"bounds_mm": [1200, 900, 1200],
        "parts": {"lid": {"field": "on", "axis": "x", "pivot_mm": [0, 0, 0], "turn_mdeg": {"true": 9000, "false": 0}}}},
      "forms": {"play": {"who": "anyone", "starts": "act", "steps": [{"step": "wait", "us": 1}],
        "needs": [{"need": "state", "field": "way", "not": "gone", "says": "busy"},
          {"need": "state", "field": "note", "is": "written"}],
        "takes": {"tune": {"type": "value", "of": ["waltz", "jig"], "default": "reel"},
          "times": {"type": "count", "default": 2}, "long": {"type": "duration", "default": 3},
          "which": {"type": "field", "of": ["on"], "default": "that"},
          "whom": {"type": "thing", "default": "me",
            "select": {"of": "things", "in": "here", "anchor": "me", "order": "nearest", "rank": 1}}}}},
      "text": {"busy": "It's busy; wait!"},
      "looks": {"shape": {"palette": {"oak": "#8c6849"}, "shapes": [{"kind": "box", "when": "@on=1&!@way"}]}}}"##;

    /// Each name and each value of a new record is a plain word, whichever it is; the
    /// refusal names the place, the sign and a word that would do. A record stored before is read as it was.
    #[test]
    fn a_name_or_value_that_is_no_plain_word_is_refused() {
        let asked = |sent: &str| read_new(sent.as_bytes(), &|_| false).map(|_| ());
        assert_eq!(asked(BENCH), Ok(()));
        // (what stands there, its place)
        for (word, at) in [
            (r#""over""#, "state"),
            (r#""lane""#, "state.rows.of"),
            (r#""blank""#, "state.note.default"),
            (r#""holder""#, "links"),
            (r#""front""#, "points"),
            (r#""left""#, "slots"),
            (r#""mat""#, "children"),
            (r#""lid""#, "geometry.parts"),
            (r#""jig""#, "forms.play.takes.tune.of.1"),
            (r#""reel""#, "forms.play.takes.tune.default"),
            (" 2}", "forms.play.takes.times.default"),
            (" 3}", "forms.play.takes.long.default"),
            (r#""that""#, "forms.play.takes.which.default"),
            (r#""default": "me""#, "forms.play.takes.whom.default"),
            (r#""gone""#, "forms.play.needs.0.not"),
            (r#""written""#, "forms.play.needs.1.is"),
            (r#""busy""#, "forms.play.needs.0.says"),
            (r#""oak""#, "looks.shape.palette"),
        ] {
            for (odd, sign, instead) in [
                ("a$b", '$', "a_b"),
                ("a`b", '`', "a_b"),
                ("a;b", ';', "a_b"),
                ("a'b", '\'', "a_b"),
                ("a’b", '’', "a_b"),
                ("a\\nb", '\n', "a_b"),
                ("-a", '-', "a"),
                ("a -b", '-', "a b"),
                ("#a", '#', "a"),
            ] {
                let there = match word {
                    " 2}" | " 3}" => format!(" \"{odd}\"}}"),
                    r#""default": "me""# => format!("\"default\": \"{odd}\""),
                    _ => format!("\"{odd}\""),
                };
                let sent = BENCH.replace(word, &there);
                assert_ne!(sent, BENCH, "{word}");
                let (code, why) = asked(&sent).expect_err(&sent);
                assert_eq!(code, "kind.invalid", "{word} as {odd}: {why}");
                // Some are refused by the kind's loader already, which knows no such character there.
                if !why.contains("is not a name") {
                    let has = format!("has {sign:?}, ");
                    let ends = format!("; {instead:?} would do");
                    assert!(
                        why.starts_with(&format!("{at}: ")),
                        "{word} as {odd}: {why}"
                    );
                    assert!(why.contains(&has) && why.ends_with(&ends), "{why}");
                }
                let kept = read(sent.as_bytes(), &|_| false);
                let old = kept.err().map(|(_, why)| why);
                let known = old.as_ref().is_none_or(|why| why.contains("is not a name"));
                assert!(known, "a stored one, {word} as {odd}: {old:?}");
            }
        }
    }

    /// What creators write today stays right: names in any spelling, a space, nothing at all,
    /// and in a kit as the client sends it its tags, its colours, its parts' names and when each is drawn.
    #[test]
    fn a_harmless_text_is_taken() {
        let asked = |sent: &str| read_new(sent.as_bytes(), &|_| false).map(|_| ());
        // By this rule: another refuses some of them, as a space in a link's name, as it did before.
        let plain = |sent: &str| texts_plain(&json::parse(sent).unwrap());
        for word in ["over", "holder", "front", "left", "mat", "lid"] {
            for other in ["top-shelf", "topShelf", "isOn", "2nd", "top shelf"] {
                let sent = BENCH.replace(&format!("\"{word}\""), &format!("\"{other}\""));
                assert_eq!(plain(&sent), Ok(()), "{word} as {other}");
            }
        }
        for word in ["reel", "that", "gone"] {
            for other in ["", "slow jig", "-5", "-0.5", "a - b"] {
                let sent = BENCH.replace(&format!("\"{word}\""), &format!("\"{other}\""));
                assert_eq!(plain(&sent), Ok(()), "{word} as {other:?}");
            }
        }
        for word in ["blank", "written"] {
            let sent = BENCH.replace(&format!("\"{word}\""), "\"\"");
            assert_eq!(plain(&sent), Ok(()), "{word} as nothing");
        }
        let kit = |colour: &str| {
            format!(
                r##"{{"format": "souls-entry/1", "kind": "kit:chair", "owner": "thing",
                  "geometry": {{"bounds_mm": [500, 900, 500], "palette": {{"{colour}": "#8c6849"}},
                    "parts": [{{"kind": "box", "at_mm": [0, 400, 0], "size_mm": [500, 80, 500], "tint": "{colour}",
                      "role": "back rest", "when": "!@lit"}},
                      {{"kind": "box", "at_mm": [0, 800, 0], "size_mm": [500, 80, 500], "when": "@n>=2&@side=front"}}]}},
                  "text": {{"name": "Chair"}}, "card": {{"tags": ["garden furniture", "children's"]}}}}"##
            )
        };
        assert_eq!(asked(&kit("dark oak")), Ok(()));
        let (_, why) = asked(&kit("oak!")).unwrap_err();
        assert_eq!(
            why,
            "geometry.palette: \"oak!\" has '!', which no name or value may hold there; \"oak\" would do"
        );
    }

    /// Every kind of the library may be defined anew as far as its texts go.
    #[test]
    fn the_librarys_texts_are_plain() {
        let content = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content");
        let (mut dirs, mut kinds) = (vec![content.join("kinds")], 0);
        while let Some(dir) = dirs.pop() {
            for at in std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()) {
                if at.is_dir() {
                    dirs.push(at);
                } else if at.extension().is_some_and(|x| x == "json") {
                    let mut entry = json::parse(&std::fs::read_to_string(&at).unwrap()).unwrap();
                    if let Json::Obj(sections) = &mut entry {
                        // What a creator's kind may have. A building's doors hold numbers for the page as one text
                        // here (`params`), which a creator's can't.
                        sections.retain(|(k, _)| {
                            SECTIONS.contains(&k.as_str()) && k.as_str() != "building"
                        });
                    }
                    texts_plain(&entry).unwrap_or_else(|e| panic!("{}: {e:?}", at.display()));
                    kinds += 1;
                }
            }
        }
        assert!(kinds > 400, "{kinds} kinds read");
    }

    /// A form or an argument no act can be sent with is refused when the kind is defined, by its name; a record stored
    /// before is read as it was.
    #[test]
    fn a_form_or_an_argument_no_act_can_name_is_refused() {
        let sent = |form: &str, arg: &str| {
            format!(
                r#"{{"format": "souls-entry/1", "kind": "yard:glow", "owner": "thing",
                    "forms": {{"{form}": {{"who": "anyone", "starts": "act", "steps": [{{"step": "wait", "us": 1}}],
                        "takes": {{"{arg}": {{"type": "value", "of": ["low", "high"]}}}}}}}}}}"#
            )
        };
        assert!(read_new(sent("light_2", "how").as_bytes(), &|_| false).is_ok());
        for (form, arg, says) in [
            ("light it", "how", "the form \"light it\" is no name"),
            ("Light", "how", "the form \"Light\" is no name"),
            ("2_light", "how", "the form \"2_light\" is no name"),
            ("", "how", "the form \"\" is no name"),
            (
                "rest by the gate and wait a while until somebody comes",
                "how",
                "the form \"rest by the gate and wait a while until …\" is no name",
            ),
            (
                "light",
                "how much",
                "light's argument \"how much\" is no name",
            ),
            ("light", "how=", "light's argument \"how=\" is no name"),
        ] {
            let (name, detail) = read_new(sent(form, arg).as_bytes(), &|_| false).unwrap_err();
            assert_eq!(name, "kind.invalid", "{form} {arg}");
            assert!(detail.starts_with(says), "{detail}");
            assert!(
                read(sent(form, arg).as_bytes(), &|_| false).is_ok(),
                "a stored one"
            );
        }
    }

    /// #9535: a word the world does not know in an effect is refused when the kind is defined, with the word, where it
    /// stands and the words that would be right there; every word it knows passes.
    #[test]
    fn i9535_a_word_the_world_does_not_know_in_an_effect_is_refused_by_name() {
        let asked = |effects: &str| {
            let d = read_new(sent_with(effects).as_bytes(), &|_| false)?;
            effects_checked(&d.entry, &d.kind, &BTreeMap::new(), &BTreeMap::new())
        };
        for good in [
            r#"{"change": "set", "field": "lit", "to": true, "event": "lit"}"#,
            r#"{"change": "set", "field": {"arg": "which"}, "to": {"arg": "how"}, "event": "lit"}"#,
            r#"{"change": "set", "field": "rows", "to": [{"any_name": 1}], "event": "laid"}"#,
            r#"{"change": "link", "link": "holder", "from": {"next": "holder"}, "event": "passed"}"#,
            r#"{"change": "remove", "what": {"held": "yard:hand"}, "event": "gone"}"#,
            r#"{"change": "transfer", "field": "oil", "from": {"arg": "can"}, "into": "this", "amount": "room", "event": "filled"}"#,
        ] {
            assert_eq!(asked(good), Ok(()), "{good}");
        }
        for (bad, says) in [
            (
                r#"{"change": "set", "field": "lit", "to": true, "evnt": "lit"}"#,
                "forms.light.effects.0.evnt: this world does not know the word \"evnt\"; \
                 here it knows change, event, field, to, by, rate",
            ),
            (
                r#"{"change": "set", "field": "lit", "to": true, "only_when": "dark", "event": "lit"}"#,
                "forms.light.effects.0.only_when: this world does not know the word \"only_when\"",
            ),
            (
                r#"{"change": "unlink", "link": "holder", "from": "actor", "to": {"nxt": "holder"}, "event": "passed"}"#,
                "forms.light.effects.0.to.nxt: this world does not know the word \"nxt\"; here it knows next",
            ),
            (
                r#"{"change": "create", "kind": "yard:wick", "into": "here", "set": [{"field": "a", "too": 1}], "event": "made"}"#,
                "forms.light.effects.0.set.0.too: this world does not know the word \"too\"; here it knows field, to",
            ),
            (
                r#"{"change": "timer", "form": {"arg": "which"}, "after_us": 5, "event": "armed"}"#,
                "forms.light.effects.0.form.arg: this world does not know the word \"arg\"; \
                 a plain value stands here, not an object",
            ),
            (
                r#"{"change": "sett", "field": "lit", "to": true, "event": "lit"}"#,
                "forms.light.effects.0.change: this world does not know the change \"sett\"; it knows set, add, draw,",
            ),
            (
                r#"{"chnage": "set", "field": "lit", "to": true, "event": "lit"}"#,
                "forms.light.effects.0.change: an effect names its change; it knows set,",
            ),
        ] {
            let Err((name, why)) = asked(bad) else {
                panic!("not refused: {bad}")
            };
            assert_eq!(name, "kind.invalid");
            assert!(why.starts_with(says), "{why}");
        }
        // A long form's stages are asked too.
        let staged = sent_with("").replace(
            r#""effects": []"#,
            r#""stages": [{"effects": []}, {"effects": [{"change": "set", "feild": "lit", "to": true}]}]"#,
        );
        let why = effect_words_checked(&json::parse(&staged).unwrap()).expect_err("refused");
        assert!(
            why.1.starts_with("forms.light.stages.1.effects.0.feild:"),
            "{}",
            why.1
        );
    }

    /// #9535: only a new definition is asked for its effects' words. A world that holds a kind with such a word from
    /// before reads it as it did, so it still starts: the loader's own readers find it, and its bytes are the same.
    #[test]
    fn i9535_a_stored_kind_with_an_unknown_word_is_still_read() {
        let old = sent_with(r#"{"change": "set", "field": "lit", "to": true, "evnt": "lit"}"#);
        let d = read(old.as_bytes(), &|_| false).expect("a stored record is read");
        assert!(effect_words_checked(&d.entry).is_err(), "refused when new");
        let kept = stored(&d.full, &d.bytes).expect("found by its full name");
        assert_eq!((&kept.bytes, &kept.entry), (&d.bytes, &d.entry));
    }

    /// #10175: a new definition whose tops do not read, are none, are too many or lie outside its thing is refused by
    /// name; one a world holds from before is read as it did, so what is placed of it keeps its kind. A top a little past
    /// a rounded size passes.
    #[test]
    fn i10175_only_a_new_definition_is_asked_for_its_tops() {
        let sent = |tops: &str| {
            format!(
                r#"{{"format": "souls-entry/1", "kind": "yard:table", "owner": "thing", "geometry": {{"bounds_mm": [1200, 735, 800], "tops": {tops}}}}}"#
            )
        };
        let row = r#"{"top_mm": 750, "size_mm": [1200, 800], "at_mm": [5, -5]}"#;
        let many = |n: usize| format!("[{}]", vec![row; n].join(", "));
        for good in [many(1), many(TOPS_MOST)] {
            assert!(read_new(sent(&good).as_bytes(), &|_| false).is_ok());
        }
        for (bad, why) in [
            (r#"{"top_mm": 750, "size_mm": [900, 600]}"#, "is a list of"),
            ("[]", "is a list of"),
            (many(TOPS_MOST + 1).as_str(), "is a list of"),
            (
                r#"[{"height": 750, "size_mm": [900, 600]}]"#,
                "row 0: top_mm",
            ),
            (r#"[{"top_mm": 0, "size_mm": [900, 600]}]"#, "row 0: top_mm"),
            (r#"[{"top_mm": 800, "size_mm": [900, 600]}]"#, "outside"),
            (r#"[{"top_mm": 700, "size_mm": [1400, 600]}]"#, "outside"),
            (
                r#"[{"top_mm": 700, "size_mm": [900, 600]}, {"top_mm": 700, "size_mm": [200, 200], "at_mm": [0, -400]}]"#,
                "row 1",
            ),
        ] {
            let (name, detail) = read_new(sent(bad).as_bytes(), &|_| false).unwrap_err();
            assert_eq!(name, "kind.invalid", "{bad}");
            assert!(detail.contains(why), "{bad}: {detail}");
            let old = read(sent(bad).as_bytes(), &|_| false).expect("a stored record is read");
            let kept = stored(&old.full, &old.bytes).expect("found by its full name");
            assert_eq!(kept.bytes, old.bytes, "{bad}");
        }
    }

    /// #10391: a new definition has at most so many places in a slot, in all its slots for things, and boxes; one more of
    /// any is refused by name. One a world holds from before is read as it did, so a world with it starts and what is
    /// placed of it keeps its kind. No kind of the library comes near.
    #[test]
    fn a_new_definition_has_a_most_of_places_and_of_boxes() {
        let slot = |name: usize, n: usize| {
            let at: Vec<String> = (0..n).map(|k| format!("[{k}, 700, 0]")).collect();
            let places = match n {
                1 => String::new(),
                _ => format!(r#", "places_mm": [{}]"#, at.join(", ")),
            };
            format!(
                r#""s{name}": {{"admits": "thing", "most": {n}, "at_mm": [0, 700, 0]{places}}}"#
            )
        };
        let sent = |slots: &[usize], boxes: usize| {
            let slots: Vec<String> = slots.iter().zip(1..).map(|(n, k)| slot(k, *n)).collect();
            let rows = vec!["[0, 0, 20, 20, 0, 0, 700]"; boxes].join(", ");
            format!(
                r#"{{"format": "souls-entry/1", "kind": "yard:rail", "owner": "thing", "geometry": {{"bounds_mm": [1200, 1000, 600], "solids_mm": [{rows}]}}, "slots": {{{}}}}}"#,
                slots.join(", ")
            )
        };
        let most = [SLOT_PLACES_MOST; PLACES_MOST / SLOT_PLACES_MOST];
        let full = sent(&most, SOLIDS_MOST);
        assert!(read_new(full.as_bytes(), &|_| false).is_ok());
        let over = [&most[..], &[1]].concat();
        for (bad, why) in [
            (
                sent(&[SLOT_PLACES_MOST + 1], 1),
                "slots.s1.places_mm has 65",
            ),
            (sent(&over, 1), "have 257 places in all"),
            (sent(&[2], SOLIDS_MOST + 1), "solids_mm has 65 boxes"),
        ] {
            let (name, detail) = read_new(bad.as_bytes(), &|_| false).unwrap_err();
            assert_eq!(name, "kind.too-many", "{detail}");
            assert!(detail.contains(why), "{detail}");
            let old = read(bad.as_bytes(), &|_| false).expect("a stored record is read");
            let kept = stored(&old.full, &old.bytes).expect("found by its full name");
            assert_eq!(kept.bytes, old.bytes, "{why}");
        }
    }

    /// #10932: a new activity has at most so many roles, each by a short name; one more, or a longer one, is refused by
    /// name. One a world holds from before is read as it did.
    #[test]
    fn a_new_activity_has_a_most_of_roles_and_short_names_for_them() {
        let sent = |names: &[String]| {
            let links: Vec<String> = (names.iter().zip(1..))
                .map(|(n, k)| format!(r#""{n}": {{"n": {k}, "from": "body", "most": 1, "audience": {{"rule": "everyone"}}}}"#))
                .collect();
            let roles: Vec<String> = (names.iter())
                .map(|n| format!(r#""{n}": {{"need": "optional", "places": {{"in": "here", "within_mm": 3000}}}}"#))
                .collect();
            format!(
                r#"{{"format": "souls-entry/1", "kind": "yard:choir", "owner": "thing", "geometry": {{"bounds_mm": [300, 300, 300]}}, "links": {{{}}}, "roles": {{{}, "lasts_s": 90}}}}"#,
                links.join(", "),
                roles.join(", ")
            )
        };
        let many = |n: usize| (0..n).map(|k| format!("singer_{k}")).collect::<Vec<_>>();
        let long = |n: usize| vec!["a".repeat(n), "other".to_owned()];
        for good in [many(ROLES_MOST), long(ROLE_NAME_MOST)] {
            let made = read_new(sent(&good).as_bytes(), &|_| false);
            assert!(made.is_ok(), "{:?}", made.err());
        }
        for (bad, name, why) in [
            (many(ROLES_MOST + 1), "kind.too-many", "roles has 13 roles"),
            (
                long(ROLE_NAME_MOST + 1),
                "kind.invalid",
                "32 letters at most",
            ),
        ] {
            let (said, detail) = read_new(sent(&bad).as_bytes(), &|_| false).unwrap_err();
            assert_eq!(said, name, "{detail}");
            assert!(detail.contains(why), "{detail}");
            let old = read(sent(&bad).as_bytes(), &|_| false).expect("a stored record is read");
            let kept = stored(&old.full, &old.bytes).expect("found by its full name");
            assert_eq!(kept.bytes, old.bytes, "{why}");
        }
    }

    /// #10434: a new definition's numbers are whole numbers within one range, wherever they stand; one past it is refused
    /// by where it stands. One a world holds from before keeps its bytes and its name, and is read with the most.
    #[test]
    fn a_new_definitions_numbers_are_within_a_range() {
        let sent = |need: &str, by: &str, to: &str| {
            format!(
                r#"{{"format": "souls-entry/1", "kind": "yard:urn", "owner": "thing", "state": {{"left": {{"n": 28, "type": "int", "min": 0, "max": 9, "default": 9, "audience": {{"rule": "everyone"}}}}}}, "forms": {{"pour": {{"who": "anyone", "starts": "act", "needs": [{{"need": "state", "field": "left", {need}}}], "effects": [{{"change": "set", "field": "left", {by}, "event": "poured"}}]}}, "fill": {{"who": "anyone", "starts": "act", "effects": [{{"change": "set", "field": "left", {to}, "event": "filled"}}]}}}}}}"#
            )
        };
        let least = |n: i128| format!(r#""at_least": {n}"#);
        let most = |n: i128| format!(r#""at_most": {n}"#);
        let by = |n: i128| format!(r#""by": {n}"#);
        let to = |n: i128| format!(r#""to": {n}"#);
        for n in [-NUMBER_MOST, -1, 0, 1, NUMBER_MOST] {
            for need in [least(n), most(n)] {
                let text = sent(&need, &by(n), &to(n));
                let d = read_new(text.as_bytes(), &|_| false).expect("within the range");
                assert_eq!(d.entry.to_json().as_bytes(), d.bytes, "read as it is");
            }
        }
        let past = [NUMBER_MOST + 1, i64::MAX.into(), i128::MAX];
        for n in past.into_iter().flat_map(|n| [n, -n]).chain([i128::MIN]) {
            for (bad, at) in [
                (
                    sent(&least(n), &by(1), &to(1)),
                    "forms.pour.needs.0.at_least",
                ),
                (sent(&most(n), &by(1), &to(1)), "forms.pour.needs.0.at_most"),
                (sent(&least(1), &by(n), &to(1)), "forms.pour.effects.0.by"),
                (sent(&least(1), &by(1), &to(n)), "forms.fill.effects.0.to"),
            ] {
                let (name, detail) = read_new(bad.as_bytes(), &|_| false).unwrap_err();
                assert_eq!(name, "kind.invalid", "{detail}");
                assert!(detail.starts_with(&format!("{at}: {n} ")), "{detail}");
                let old = read(bad.as_bytes(), &|_| false).expect("a stored record is read");
                let text = std::str::from_utf8(&old.bytes).unwrap();
                assert!(text.contains(&n.to_string()), "its bytes stay");
                let kept = stored(&old.full, &old.bytes).expect("found by its full name");
                assert_eq!((&kept.bytes, &kept.entry), (&old.bytes, &old.entry));
                let read_to = n.clamp(-NUMBER_MOST, NUMBER_MOST);
                let mut v = &old.entry;
                for k in at.split('.') {
                    v = match k.parse::<usize>() {
                        Ok(i) => &v.arr().unwrap()[i],
                        Err(_) => v.get(k).unwrap(),
                    };
                }
                assert_eq!(v, &Json::Int(read_to), "{at}");
            }
        }
    }

    /// #11548: a timer's wait may be given with the act; as it may be the shortest there is, no two acts that start each
    /// other may both wait so.
    #[test]
    fn i11548_a_wait_given_with_the_act_makes_no_quick_ring() {
        let asked = |back: &str| {
            let after = r#"{"arg": "wait"}"#;
            let act = |to: &str, after: &str| {
                format!(
                    r#"{{"who": "anyone", "starts": "act", "takes": {{"wait": {{"type": "duration"}}}}, "steps": [], "effects": [{{"change": "timer", "form": "{to}", "after_us": {after}, "event": "set"}}]}}"#
                )
            };
            let sent = format!(
                r#"{{"format": "souls-entry/1", "kind": "yard:stall", "owner": "thing", "forms": {{"open": {}, "shut": {}}}}}"#,
                act("shut", after),
                act("open", back)
            );
            let d = read_new(sent.as_bytes(), &|_| false)?;
            effects_checked(&d.entry, &d.kind, &BTreeMap::new(), &BTreeMap::new())
        };
        assert_eq!(asked("60000000"), Ok(()));
        let (name, why) = asked(r#"{"arg": "wait"}"#).unwrap_err();
        assert_eq!(name, "kind.effects");
        assert!(why.contains("starts itself again by timer"), "{why}");
    }

    /// #11564: what the world by itself changes of what stands comes round no sooner than every 2 s, whatever writes the
    /// state: a set, a draw, a reaction to what a clock counts, or two reactions that answer each other.
    #[test]
    fn i11564_what_stands_changes_by_itself_no_sooner_than_every_two_seconds() {
        let judged = |forms: &str, reactions: &str| {
            let sent = format!(
                r#"{{"format": "souls-entry/1", "kind": "yard:gate", "owner": "thing",
                "geometry": {{"bounds_mm": [3000, 3000, 3000], "solids_mm": [], "while": [
                  {{"field": "shut", "is": ["true"], "solids_mm": [[0, 0, 1000, 60, 0, 0, 3000]]}}]}},
                "state": {{"shut": {{"n": 28, "type": "bool", "default": false, "audience": {{"rule": "everyone"}}}},
                  "beats": {{"n": 29, "type": "int", "min": 0, "max": 9, "default": 0, "audience": {{"rule": "everyone"}}}}}},
                "forms": {{{forms}}}, "reactions": {{{reactions}}}}}"#
            );
            let d = read_new(sent.as_bytes(), &|_| false)?;
            effects_checked(&d.entry, &d.kind, &BTreeMap::new(), &BTreeMap::new())
        };
        let refused = |forms: &str, reactions: &str| {
            let (name, why) = judged(forms, reactions).unwrap_err();
            assert_eq!(name, "kind.effects", "{why}");
            assert!(why.contains("under 2000000, the least for one"), "{why}");
        };
        let form = |name: &str, who: &str, does: &str| {
            format!(r#""{name}": {{{who}, "steps": [], "effects": [{does}]}}"#)
        };
        let timer = |form: &str, after: i64| {
            format!(
                r#"{{"change": "timer", "form": "{form}", "after_us": {after}, "event": "due"}}"#
            )
        };
        let world = r#""who": "world", "starts": "timer""#;
        // A clock and what it does at each round.
        let clock = |does: &str, after: i64| {
            form("tick", world, &format!("{does}, {}", timer("tick", after)))
        };
        let count = r#"{"change": "add", "field": "beats", "by": 1, "event": "beat"}"#;
        let shut = r#"{"change": "set", "field": "shut", "to": true, "event": "shuts"}"#;
        let open = r#"{"change": "set", "field": "shut", "to": false, "event": "opens"}"#;
        let draw = r#"{"change": "draw", "outcomes": [{"name": "a", "weight": 1, "event": "shuts",
            "set": [{"field": "shut", "to": true}]}], "event": "drawn"}"#;
        let at_five = r#""shuts": {"when": {"on": "changed", "field": "beats", "is": 5},
            "do": [{"change": "set", "field": "shut", "to": true}]}"#;
        assert_eq!(judged(&clock(count, 100_000), ""), Ok(()), "it only counts");
        for (does, reactions) in [(shut, ""), (draw, ""), (count, at_five)] {
            assert_eq!(judged(&clock(does, 2_000_000), reactions), Ok(()), "{does}");
            refused(&clock(does, 1_999_999), reactions);
        }
        // The clock starts another that shuts it.
        let begins = format!("{count}, {}", timer("close", 60_000));
        let close = form("close", world, shut);
        refused(&format!("{}, {close}", clock(&begins, 100_000)), "");
        // Shut, it opens again; open, it shuts again.
        let both = format!("{close}, {}", form("open", world, open));
        let when = |name: &str, begins: &str, does: &str| {
            format!(
                r#""{name}": {{"when": {{"on": "changed", "field": "shut"{begins}}}, "do": [{does}]}}"#
            )
        };
        let (is, not) = (r#", "is": true"#, r#", "is": false"#);
        let pair = |after: i64| {
            let shuts = when("shuts_again", not, &timer("close", after));
            let opens = when("opens_again", is, &timer("open", after));
            format!("{shuts}, {opens}")
        };
        refused(&both, &pair(50_000));
        refused(&both, &pair(999_999));
        assert_eq!(judged(&both, &pair(1_000_000)), Ok(()), "2 s round");
        // One that somebody opens and that only shuts itself again comes to rest.
        let by_hand = form("unbolt", r#""who": "anyone", "starts": "act""#, open);
        for begins in [not, ""] {
            let shuts = when("shuts_again", begins, &timer("close", 500_000));
            let forms = format!("{close}, {by_hand}");
            assert_eq!(judged(&forms, &shuts), Ok(()), "{begins}");
        }
    }

    /// #10440: a length, a speed, a wait and a time each have a most of their own; one past it is refused by where it
    /// stands and what it is, and in a record from before read as the most. A point in time is none of them.
    #[test]
    fn a_new_definitions_lengths_speeds_and_times_have_a_most() {
        let sent = |roles: &str, us: i128, after: i128| {
            format!(
                r#"{{"format": "souls-entry/1", "kind": "yard:urn", "owner": "thing", "forms": {{"pour": {{"who": "anyone", "starts": "act", "steps": [{{"step": "wait", "us": {us}}}], "effects": [{{"change": "timer", "form": "pour", "after_us": {after}, "event": "poured"}}]}}}}, "links": {{"guest": {{"n": 1, "from": "body", "most": 4, "audience": {{"rule": "everyone"}}, "within_mm": {roles}}}}}}}"#
            )
        };
        let mm = |n: i128| n.to_string();
        let day = DAY_S * 1_000_000;
        let full = sent(&mm(LENGTH_MOST_MM), day, TIME_MOST_US);
        assert!(read_new(full.as_bytes(), &|_| false).is_ok());
        for (bad, at, what) in [
            (
                sent(&mm(LENGTH_MOST_MM + 1), 1, 1),
                "links.guest.within_mm: 100000001 ",
                "a length of 100 km",
            ),
            (
                sent("1", day + 1, 1),
                "forms.pour.steps.0.us: 86400000001 ",
                "a wait of a day",
            ),
            (
                sent("1", 1, TIME_MOST_US + 1),
                "forms.pour.effects.0.after_us: 31536000000001 ",
                "a time of a year",
            ),
        ] {
            let (name, detail) = read_new(bad.as_bytes(), &|_| false).unwrap_err();
            assert_eq!(name, "kind.invalid", "{detail}");
            assert!(detail.starts_with(at) && detail.contains(what), "{detail}");
            let old = read(bad.as_bytes(), &|_| false).expect("a stored record is read");
            assert_ne!(old.entry.to_json().into_bytes(), old.bytes, "at the most");
            assert!(numbers_within(&old.entry, "", TOP).is_ok());
        }
        let most = |key: &str| most_of(TOP.named(key, false)).0;
        assert_eq!(most("speed_mm_s"), SPEED_MOST_MM_S);
        for at in ["set_us", "from_us", "to_us"] {
            assert_eq!(most(at), NUMBER_MOST, "{at} is a point in time");
        }
    }

    /// #10440: the kind the engine loads from a record and the entry its rules read say the same number, a stored one's
    /// too; and one the kind loader can't take is refused by where it stands and what it may be, as any other.
    #[test]
    fn a_records_kind_and_its_entry_have_the_same_numbers() {
        let sent = |most: i128, at: i128| {
            format!(
                r#"{{"format": "souls-entry/1", "kind": "yard:urn", "owner": "thing", "state": {{"left": {{"n": 28, "type": "int", "min": 0, "max": {most}, "default": 9, "audience": {{"rule": "everyone"}}}}}}, "points": {{"grip": {{"role": "grip", "at_mm": [{at}, 0, 0]}}}}}}"#
            )
        };
        let old = read(sent(100_000_000_000_000_000, 0).as_bytes(), &|_| false).unwrap();
        let left = old.entry.get("state").and_then(|s| s.get("left")).unwrap();
        assert_eq!(left.get("max"), Some(&Json::Int(NUMBER_MOST)));
        assert_eq!(old.state[&28].max.map(i128::from), Some(NUMBER_MOST));
        let past = i128::from(i64::MAX) + 1;
        for (bad, at, most) in [
            (sent(past, 0), "state.left.max", NUMBER_MOST),
            (sent(9, past), "points.grip.at_mm.0", OWN_LENGTH_MOST_MM),
            (
                sent(9, i128::MAX),
                "points.grip.at_mm.0",
                OWN_LENGTH_MOST_MM,
            ),
        ] {
            let (name, detail) = read_new(bad.as_bytes(), &|_| false).unwrap_err();
            assert_eq!(name, "kind.invalid", "{detail}");
            assert!(detail.starts_with(&format!("{at}: ")), "{detail}");
            let says = format!(", from -{most} to {most}; next: ");
            assert!(detail.contains(&says), "{detail}");
        }
    }

    /// The number a field and a link go by is no amount: a stored record's is read as it is, and the amounts beside it as
    /// the most. A new record's has its range, as any number.
    #[test]
    fn a_stored_records_fields_and_links_keep_their_numbers() {
        let of = |n: i128, more: i128| {
            format!(
                r#"{{"format": "souls-entry/1", "kind": "yard:urn", "owner": "thing", "state": {{"left": {{"n": {n}, "type": "int", "min": 0, "max": {n}, "default": 9, "audience": {{"rule": "owner"}}}}, "right": {{"n": {more}, "type": "int", "min": 0, "max": 9, "default": 9, "audience": {{"rule": "everyone"}}}}}}, "links": {{"guest": {{"n": {n}, "from": "body", "most": 4, "audience": {{"rule": "everyone"}}}}, "host": {{"n": {more}, "from": "body", "most": 1, "audience": {{"rule": "everyone"}}}}}}}}"#
            )
        };
        let past = NUMBER_MOST + 1;
        for (n, more) in [(past + 1, 28), (past, past + 1), (28, past)] {
            let sent = of(n, more);
            let d = read(sent.as_bytes(), &|_| false).expect("a stored record is read");
            let numbers = [n, more].map(|n| u64::try_from(n).unwrap());
            for section in ["state", "links"] {
                let all = d.entry.get(section).and_then(Json::obj).unwrap();
                let read = all.iter().map(|(_, v)| v.get("n").cloned());
                let same = [n, more].map(|n| Some(Json::Int(n)));
                assert_eq!(read.collect::<Vec<_>>(), same);
            }
            let kept = crate::unnamed::kept_fields(&d.entry);
            assert_eq!(kept, [numbers[0]].into(), "the owner's field alone");
            let left = &d.state[&numbers[0]];
            assert_eq!(left.max.map(i128::from), Some(n.min(NUMBER_MOST)));
            assert!(d.state.contains_key(&numbers[1]));
            let (name, detail) = read_new(sent.as_bytes(), &|_| false).unwrap_err();
            assert_eq!(name, "kind.invalid", "{detail}");
            assert!(detail.contains(".n: "), "{detail}");
        }
    }

    /// #10440: which numbers have which range, by name and place, is one list, and the entry check's test reads it too
    /// (`tools/entry/format.test.mjs`).
    #[test]
    fn each_number_has_the_range_the_entry_check_gives_it() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let at = root.join("packages/form-rules/cases/words/numbers.json");
        let doc = json::parse(&std::fs::read_to_string(at).unwrap()).unwrap();
        let rows = doc.get("numbers").and_then(Json::arr).expect("numbers");
        assert!(rows.len() > 20);
        for row in rows {
            let is = |k: &str| matches!(row.get(k), Some(Json::Bool(true)));
            let at = Under {
                key: row.get("name").and_then(Json::str).expect("a name"),
                step: is("step"),
                part: match (is("own"), is("drawn")) {
                    (true, _) => Part::Own,
                    (_, true) => Part::Drawn,
                    _ => Part::Other,
                },
            };
            let (most, what) = most_of(at);
            let listed = |k: &str| row.get(k).cloned();
            assert_eq!(listed("least"), Some(Json::Int(least_of(at))), "{at:?}");
            assert_eq!(listed("most"), Some(Json::Int(most)), "{at:?}");
            assert_eq!(row.get("what").and_then(Json::str), Some(what), "{at:?}");
        }
        let own = doc.get("own").and_then(Json::arr).expect("own");
        let own: Vec<&str> = own.iter().filter_map(Json::str).collect();
        assert_eq!(own, OWN_SECTIONS);
    }

    /// #10440: a length of a thing itself is at most 1 km, wherever in its own sections it stands: more is refused by where
    /// it stands in a new definition and read as the most in a stored one, whose name and bytes stay. How far off somebody
    /// may be isn't one of them.
    #[test]
    fn a_things_own_lengths_are_a_kilometre_at_most() {
        type Own<'a> = &'a dyn Fn(i128) -> String;
        let sent = |own: &str| {
            format!(
                r#"{{"format": "souls-entry/1", "kind": "yard:urn", "owner": "thing", {own}, "links": {{"guest": {{"n": 1, "from": "body", "most": 4, "audience": {{"rule": "everyone"}}, "within_mm": {LENGTH_MOST_MM}}}}}}}"#
            )
        };
        let point =
            |n: i128| format!(r#""points": {{"grip": {{"role": "grip", "at_mm": [0, 0, {n}]}}}}"#);
        let slot = |n: i128| {
            format!(
                r#""slots": {{"on": {{"admits": "thing", "most": 2, "places_mm": [[0, 0, 0], [{n}, 0, 0]], "fits_mm": [90, 90, 90]}}}}"#
            )
        };
        let most = OWN_LENGTH_MOST_MM;
        for (own, at) in [
            (&point as Own, "points.grip.at_mm.2"),
            (&slot as Own, "slots.on.places_mm.1.0"),
        ] {
            for n in [most, -most] {
                read_new(sent(&own(n)).as_bytes(), &|_| false).unwrap();
            }
            for (n, held) in [(most + 1, most), (-LENGTH_MOST_MM, -most)] {
                let bad = sent(&own(n));
                let (name, detail) = read_new(bad.as_bytes(), &|_| false).unwrap_err();
                assert_eq!(name, "kind.invalid", "{detail}");
                let said = format!("{at}: {n} is not a length of 1 km at most, ");
                assert!(detail.starts_with(&said), "{detail}");
                let old = read(bad.as_bytes(), &|_| false).expect("a stored record is read");
                let now = read(sent(&own(held)).as_bytes(), &|_| false).unwrap();
                assert_eq!(old.entry, now.entry);
                assert_ne!(old.full, now.full);
            }
        }
        for section in OWN_SECTIONS {
            let on = TOP.named(section, false).named("deep", false);
            assert_eq!(most_of(on.named("at_mm", false)).0, most, "{section}");
        }
        for section in ["links", "roles", "looks", "ride", "forms"] {
            let on = TOP.named(section, false).named("slots", false);
            let far = most_of(on.named("within_mm", false)).0;
            assert_eq!(far, LENGTH_MOST_MM, "{section}");
        }
    }

    /// #10471: a drawn shape's lengths are at most 1 km and its stretch ten times, whichever of its parts they are in; in
    /// a stored record they are read as that. A look's other numbers are none of them.
    #[test]
    fn i10471_a_drawn_shapes_lengths_are_a_kilometre_at_most() {
        let sent = |shape: &str| {
            format!(
                r#"{{"format": "souls-entry/1", "kind": "yard:urn", "owner": "thing", "looks": {{"shape": {shape}, "table": [{{"part": "lid", "field": "open", "do": "rotate", "at": {{"true": 90000000}}}}]}}}}"#
            )
        };
        let most = OWN_LENGTH_MOST_MM;
        let size = |n: i128| {
            format!(r#"{{"shapes": [{{"kind": "box", "at": [0, 9, 0], "size": [{n}, 9, 9]}}]}}"#)
        };
        let path = |n: i128| {
            format!(
                r#"{{"shapes": [{{"kind": "sweep", "path": [[0, 9, 0], [0, 9, {n}]], "r": 9}}]}}"#
            )
        };
        let scale = |n: i128| {
            format!(r#"{{"shapes": [{{"kind": "sphere", "r": {most}, "scale": [{n}, 9, 9]}}]}}"#)
        };
        type Shape<'a> = &'a dyn Fn(i128) -> String;
        for (shape, most, at) in [
            (&size as Shape, most, "looks.shape.shapes.0.size.0"),
            (&path as Shape, most, "looks.shape.shapes.0.path.1.2"),
            (&scale as Shape, 10_000, "looks.shape.shapes.0.scale.0"),
        ] {
            read_new(sent(&shape(most)).as_bytes(), &|_| false).unwrap();
            let over = sent(&shape(most + 1));
            let (name, detail) = read_new(over.as_bytes(), &|_| false).unwrap_err();
            assert_eq!(name, "kind.invalid", "{detail}");
            assert!(detail.starts_with(&format!("{at}: ")), "{detail}");
            let old = read(over.as_bytes(), &|_| false).expect("a stored record is read");
            let now = read(sent(&shape(most)).as_bytes(), &|_| false).unwrap();
            assert_eq!(old.entry, now.entry);
            assert_ne!(old.full, now.full, "its name and its bytes stay");
        }
        let shape = TOP.named("looks", false).named("shape", false);
        for key in DRAWN_LENGTHS {
            assert_eq!(most_of(shape.named(key, false)).0, most, "{key}");
        }
        for key in ["yaw", "arc", "columns", "segments"] {
            assert_eq!(most_of(shape.named(key, false)).0, NUMBER_MOST, "{key}");
        }
    }

    /// #9535: the words are those the entry check takes: `effects.json` is the one list each side is tested against (the
    /// check's side: `tools/entry/effect-words.test.mjs`).
    #[test]
    fn i9535_the_words_are_the_entry_checks() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let at = root.join("packages/form-rules/cases/words/effects.json");
        let doc = json::parse(&std::fs::read_to_string(at).unwrap()).unwrap();
        let listed: BTreeMap<&str, std::collections::BTreeSet<&str>> = doc
            .get("words")
            .and_then(Json::obj)
            .expect("words")
            .iter()
            .map(|(change, w)| {
                let w = w.arr().expect("a list").iter();
                (change.as_str(), w.filter_map(Json::str).collect())
            })
            .collect();
        let ours: BTreeMap<&str, std::collections::BTreeSet<&str>> = EFFECT_WORDS
            .iter()
            .map(|(change, w)| (*change, w.iter().copied().collect()))
            .collect();
        assert_eq!(ours, listed);
    }

    /// #9535: every entry this repository ships uses only words the world knows in its effects.
    #[test]
    fn i9535_every_shipped_entry_uses_words_the_world_knows() {
        fn walk(dir: &std::path::Path, seen: &mut usize, bad: &mut Vec<String>) {
            for e in std::fs::read_dir(dir).unwrap() {
                let at = e.unwrap().path();
                if at.is_dir() {
                    walk(&at, seen, bad);
                } else if at.extension().is_some_and(|x| x == "json") {
                    let entry = json::parse(&std::fs::read_to_string(&at).unwrap()).unwrap();
                    *seen += 1;
                    if let Err((_, why)) = effect_words_checked(&entry) {
                        bad.push(format!("{}: {why}", at.display()));
                    }
                }
            }
        }
        let content =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/kinds");
        let (mut seen, mut bad) = (0, Vec::new());
        walk(&content, &mut seen, &mut bad);
        assert!(seen > 100, "{seen} entries read");
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    /// #9006: a creator's kind may say where its crew stands, as a boot kind's entry does; a malformed one is refused
    /// naming its path.
    #[test]
    fn i9006_a_creators_kind_says_where_its_crew_stands() {
        let beam = |crew: &str| {
            read(
                format!(
                    r#"{{"format": "souls-entry/1", "kind": "yard:beam", "owner": "thing",
                        "geometry": {{"bounds_mm": [51, 102, 2743]}}, "crew": {crew}}}"#
                )
                .as_bytes(),
                &|_| false,
            )
        };
        assert!(beam(r#"{"carry_mm": [[0, 0, -760], [0, 0, 760]], "put_off_mm": 450}"#).is_ok());
        let Err((name, why)) = beam(r#"{"put_off_mm": -1}"#) else {
            panic!("refused")
        };
        assert_eq!(name, "kind.invalid");
        assert!(why.starts_with("crew.put_off_mm:"), "{why}");
    }

    #[test]
    fn a_kinds_own_solids_are_field_12s_rows() {
        let rows = solids("[[-572, 0, 38, 38, 0, 0, 2438], [572, 0, 38, 38, 0, 0, 2438]]").unwrap();
        let u = Value::Uint;
        assert_eq!(
            rows,
            Value::Array(vec![
                Value::Array(vec![
                    Value::Nint(571),
                    u(0),
                    u(38),
                    u(38),
                    u(0),
                    u(0),
                    u(2438)
                ]),
                Value::Array(vec![u(572), u(0), u(38), u(38), u(0), u(0), u(2438)]),
            ])
        );
        // The current entry adds the full-height web to those same two posts.
        let Value::Array(mut expected) = rows else {
            panic!()
        };
        expected.push(Value::Array(vec![
            u(0),
            u(0),
            u(534),
            u(19),
            u(0),
            u(0),
            u(2438),
        ]));
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../content/kinds/construction/rack_upright.json"
        );
        let entry = json::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert_eq!(solids_of(&entry), Some(Value::Array(expected)));
        assert!(record("[[-572, 0, 38, 38, 0, 0, 2438], [572, 0, 38, 38, 0, 0, 2438]]").is_ok());
    }

    /// #11397: the box a low thing had before: as high as its highest part. One as high as a block is none, and never had it.
    #[test]
    fn the_old_box_of_a_low_thing_is_as_high_as_its_highest_part() {
        let of = |high: i64| {
            let text = format!(
                r#"{{"format": "souls-entry/1", "kind": "yard:low", "owner": "thing", "geometry": {{"bounds_mm": [1000, {high}, 2000]}}, "looks": {{"shape": {{"shapes": [{{"kind": "box", "at": [0, 20, 0], "size": [1000, 40, 2000]}}, {{"kind": "box", "at": [450, 50, 0], "size": [100, 100, 2000]}}]}}}}}}"#
            );
            low_box_at_its_highest(&json::parse(&text).unwrap())
        };
        let flat = crate::kinds::place::FLAT;
        let old = solids("[[0, 0, 500, 1000, 0, 0, 100]]").ok();
        assert!(old.is_some());
        assert_eq!(of(flat - 1), old);
        assert_eq!(of(flat), None);
    }

    /// #11395: a low thing is stood on where most of it is drawn, not at the top of a small high part: the shipped
    /// sleeping mat at its mattress, not its pillow. A higher part wide enough for a body has a box of its own; one
    /// whose shapes cover less than half of its bounds is as high as its highest.
    #[test]
    fn a_low_things_box_is_as_high_as_most_of_it_is_drawn() {
        let kinds = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds/");
        let mat = std::fs::read_to_string(format!("{kinds}rest/sleeping_mat.json")).unwrap();
        assert_eq!(
            solids_of(&json::parse(&mat).unwrap()),
            Some(solids("[[0, 0, 410, 1000, 0, 0, 70]]").unwrap())
        );
        let slab = r#"{"kind": "box", "at": [0, 20, 0], "size": [1000, 40, 2000]}"#;
        let kerb = r#"{"kind": "box", "at": [450, 50, 0], "size": [100, 100, 2000]}"#;
        let step =
            r#"{"kind": "box", "at": [-250, 50, 700], "size": [400, 100, 600], "yaw": 90000}"#;
        let lip = r#"{"kind": "box", "at": [0, 25, 0], "size": [800, 50, 800]}"#;
        let disc = r#"{"kind": "cyl", "at": [0, 0, 0], "r": 450, "h": 60}"#;
        let low = "[0, 0, 500, 1000, 0, 0, 40]";
        let boxes = |shapes: &str, more: &str| {
            let text = format!(
                r#"{{"format": "souls-entry/1", "kind": "yard:low", "owner": "thing", "geometry": {{"bounds_mm": [1000, 100, 2000]{more}}}, "looks": {{"shape": {{"shapes": [{shapes}]}}}}}}"#
            );
            solids_of(&json::parse(&text).unwrap())
        };
        for (shapes, rows) in [
            ([slab, kerb].join(","), low.to_owned()),
            ([kerb, slab].join(","), low.to_owned()),
            (
                [slab, step].join(","),
                format!("{low}, [-250, 700, 200, 300, 90000, 0, 100]"),
            ),
            (
                [slab, lip].join(","),
                "[0, 0, 500, 1000, 0, 0, 50]".to_owned(),
            ),
            (
                [slab, disc].join(","),
                format!("{low}, [0, 0, 450, 450, 0, 0, 60]"),
            ),
            (kerb.to_owned(), "[0, 0, 500, 1000, 0, 0, 100]".to_owned()),
            (
                vec![slab]
                    .into_iter()
                    .chain([step; 17])
                    .collect::<Vec<_>>()
                    .join(","),
                "[0, 0, 500, 1000, 0, 0, 100]".to_owned(),
            ),
        ] {
            assert_eq!(
                boxes(&shapes, ""),
                Some(solids(&format!("[{rows}]")).unwrap()),
                "{shapes}"
            );
        }
        // With floors of its own it keeps one box, which the import cuts away where they are.
        let floors =
            r#", "floors": [{"top_mm": 100, "size_mm": [400, 600], "at_mm": [-250, 700]}]"#;
        assert_eq!(
            boxes(&[slab, step].join(","), floors),
            Some(solids(&format!("[{low}]")).unwrap())
        );
    }

    /// #8371: a creator's kind says what it is as ground cover as a boot kind's entry does, checked the same way;
    /// saying it is part of the record, so a new revision.
    #[test]
    fn a_creators_kind_says_it_is_ground_cover() {
        let with = |ground: &str| {
            let text = format!(
                r#"{{"format": "souls-entry/1", "kind": "yard:prairie", "owner": "thing",
                    "geometry": {{"bounds_mm": [10000, 600, 10000]}}{ground}}}"#
            );
            read(text.as_bytes(), &|_| false)
        };
        let plain = with("").unwrap();
        assert_eq!(plain.cover, None);
        let cover = with(r#", "ground": {"cover": "plants", "palettes": ["meadow"]}"#).unwrap();
        assert_eq!(
            cover.cover,
            Some(crate::world_model::Cover {
                cover: "plants".into(),
                palettes: vec!["meadow".into()]
            })
        );
        assert_ne!(cover.full, plain.full, "a new revision");
        assert_eq!(cover.kind, plain.kind, "its rules are the same");
        for bad in [
            r#", "ground": {"cover": "water"}"#,
            r#", "ground": {"cover": "ground", "palettes": ["Sand"]}"#,
            r#", "ground": {"cover": "ground", "palettes": []}"#,
            r#", "ground": "plants""#,
        ] {
            assert_eq!(with(bad).unwrap_err().0, "kind.invalid", "{bad}");
        }
    }

    /// #9310: a slot is turned as the thing's own row of it says, a stored one kept when the entry has changed since; with
    /// no row, as the entry says; with neither, not at all.
    #[test]
    fn i9310_a_slot_is_turned_as_its_things_own_row_says_else_as_its_entry_does() {
        let entry = json::parse(
            r#"{"slots": {"near": {"at_mm": [0, 460, -620]}, "far": {"at_mm": [0, 460, 620], "yaw_mdeg": 180000}}}"#,
        )
        .unwrap();
        let with = |rows: Option<Value>| -> BTreeMap<u64, Value> {
            rows.into_iter()
                .map(|r| (crate::select::F_SLOTS, r))
                .collect()
        };
        let turns = |f: &BTreeMap<u64, Value>| [1, 2, 3].map(|n| slot_yaw(f, &entry, n));
        assert_eq!(turns(&with(None)), [0, 180_000, 0]);
        assert_eq!(turns(&with(slots_of(&entry))), [0, 180_000, 0]);
        let row = |n: u64, yaw: Value| {
            Value::Array(vec![
                Value::Uint(n),
                Value::Uint(0),
                Value::Uint(460),
                Value::Uint(620),
                yaw,
                Value::Uint(1),
            ])
        };
        // Placed before its entry turned the far one; and a row turned the other way round.
        let old = Value::Array(vec![row(2, Value::Uint(0)), row(1, Value::Nint(89_999))]);
        assert_eq!(turns(&with(Some(old))), [-90_000, 0, 0]);
    }

    /// #11741: a place to lie on that was put down before its kind said which way one lies there is turned as the entry
    /// says; one turned by its own row, laid on an outline or borrowed with a definition keeps its own.
    #[test]
    fn i11741_a_lying_place_from_before_its_turn_was_said_is_turned_as_the_entry_says() {
        let entry = json::parse(
            r#"{"slots": {"soak": {"at_mm": [0, 100, 230], "posture": "lie", "yaw_mdeg": 180000}, "sit": {"at_mm": [0, 460, 620], "posture": "sit", "yaw_mdeg": 180000}}}"#,
        )
        .unwrap();
        let rows = |yaw: u64| {
            let row = |n: u64| Value::Array([n, 0, 350, 0, yaw, 1].map(Value::Uint).to_vec());
            Value::Array(vec![row(1), row(2)])
        };
        let mut f = BTreeMap::from([(crate::select::F_SLOTS, rows(0))]);
        let turns = |f: &BTreeMap<u64, Value>| [1, 2].map(|n| slot_yaw(f, &entry, n));
        assert_eq!(turns(&f), [180_000, 0]);
        for own in [crate::select::F_OUTLINE, crate::tree::F_BORROWS] {
            let mut f = f.clone();
            f.insert(own, Value::Uint(1));
            assert_eq!(turns(&f), [0, 0]);
        }
        f.insert(crate::select::F_SLOTS, rows(90_000));
        assert_eq!(turns(&f), [90_000, 90_000]);
    }

    /// #7748 (review): the engine's definition check refuses what the entry check does: a thing slot of several at one
    /// point (`kind.slot-one-point`), places on a body's place or not one each (`kind.slot-places`), and a hang on a
    /// body's place or with no size (`kind.slot-hang`); a body's place never gets places or a hang in its row.
    #[test]
    fn a_creators_slot_of_several_names_its_places_and_only_a_thing_slot_hangs() {
        let kind = |slot: &str| {
            format!(
                r#"{{"format": "souls-entry/1", "kind": "yard:rail", "owner": "thing", "geometry": {{"bounds_mm": [1200, 1000, 600]}}, "slots": {{"s": {slot}}}}}"#
            )
        };
        let named = |slot: &str| {
            read_new(kind(slot).as_bytes(), &|_| false)
                .err()
                .map(|e| e.0)
        };
        let thing =
            r#"{"admits": "thing", "most": 2, "at_mm": [0, 900, 0], "fits_mm": [400, 400, 300]"#;
        assert_eq!(named(&format!(r#"{thing}}}"#)), Some("kind.slot-one-point"));
        // A stored record is read as it stands: the rules bind a new definition only.
        assert!(read(kind(&format!(r#"{thing}}}"#)).as_bytes(), &|_| false).is_ok());
        assert_eq!(
            named(&format!(
                r#"{thing}, "places_mm": [[-200, 900, 0], [-200, 900, 0]]}}"#
            )),
            Some("kind.slot-places")
        );
        assert_eq!(
            named(&format!(r#"{thing}, "places_mm": [[-200, 900, 0]]}}"#)),
            Some("kind.slot-places")
        );
        let good =
            format!(r#"{thing}, "hang": true, "places_mm": [[-200, 900, 0], [200, 900, 0]]}}"#);
        assert_eq!(named(&good), None);
        let body_place =
            r#"{"admits": "body", "most": 1, "at_mm": [0, 450, 0], "fits_mm": [500, 400, 500]"#;
        assert_eq!(
            named(&format!(r#"{body_place}, "hang": true}}"#)),
            Some("kind.slot-hang")
        );
        assert_eq!(
            named(&format!(r#"{body_place}, "places_mm": [[200, 450, 0]]}}"#)),
            Some("kind.slot-places")
        );
        assert_eq!(
            named(r#"{"admits": "thing", "most": 1, "at_mm": [0, 900, 0], "hang": true}"#),
            Some("kind.slot-hang")
        );
        // A body's place written with either still gets a six-value row (the record read as it stands, not checked).
        let raw = json::parse(&kind(&format!(
            r#"{body_place}, "hang": true, "places_mm": [[200, 450, 0]]}}"#
        )))
        .unwrap();
        let rows = slots_of(&raw).unwrap();
        let Value::Array(rows) = rows else { panic!() };
        assert!(
            matches!(&rows[0], Value::Array(r) if r.len() == 6),
            "{rows:?}"
        );
    }

    /// #7748: a slot that admits n things gives n distinct places, on a line (a laundry line, which hangs what it holds)
    /// and on a slot that is not one (a shop shelf's); a slot of one gives its point alone.
    #[test]
    fn a_slot_of_n_things_gives_n_distinct_places() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds");
        let read_ =
            |p: &str| json::parse(&std::fs::read_to_string(format!("{dir}/{p}")).unwrap()).unwrap();
        for (file, slot, n, hangs) in [
            ("fibre/laundry_line.json", 1, 3, true),
            ("storage/shop_shelving.json", 2, 8, false),
        ] {
            let entry = read_(file);
            let places = slot_places(&entry, slot).unwrap();
            let apart: std::collections::BTreeSet<_> = places.iter().collect();
            assert_eq!((places.len(), apart.len()), (n, n), "{file}");
            assert_eq!(slot_hangs(&entry, slot), hangs, "{file}");
        }
        let one = json::parse(
            r#"{"slots": {"spot": {"admits": "body", "most": 1, "at_mm": [0, 450, 0]}}}"#,
        )
        .unwrap();
        assert_eq!(slot_places(&one, 1), Some(vec![[0, 450, 0]]));
        assert_eq!(slot_places(&one, 2), None);
    }

    /// #7307: an activity written as a short file (`tools/entry/activity.mjs`, first key `from`) is defined as it is
    /// written, in the creator's own namespace: its roles and how-tos with it, and its meaning the loader's.
    #[test]
    fn an_activity_from_a_short_file_is_defined_with_its_roles() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds");
        let mut read_ = 0;
        for group in std::fs::read_dir(dir).unwrap() {
            for f in std::fs::read_dir(group.unwrap().path())
                .into_iter()
                .flatten()
            {
                let path = f.unwrap().path();
                if path.extension().is_none_or(|x| x != "json") {
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap();
                if !text.starts_with("{\n  \"from\": ") {
                    continue;
                }
                let mut entry = json::parse(&text).unwrap();
                let Json::Obj(o) = &mut entry else { panic!() };
                for (k, v) in o.iter_mut() {
                    if k == "kind" {
                        let name = v.str().unwrap().split_once(':').unwrap().1.to_owned();
                        *v = Json::s(&format!("yard:{name}"));
                    }
                }
                // A written entry may stand a body off the thing, which a creator's place may not (#6877): refused by
                // that rule alone, never for a section.
                let d = match read(entry.to_json().as_bytes(), &|_| false) {
                    Ok(d) => d,
                    Err(("kind.place-outside", _)) => continue,
                    Err(e) => panic!("{}: {e:?}", path.display()),
                };
                assert!(d.entry.get("roles").is_some() && d.entry.get("from").is_some());
                read_ += 1;
            }
        }
        assert!(read_ >= 3, "the short files' entries: {read_}");
        let unknown =
            r#"{"format": "souls-entry/1", "kind": "yard:x", "owner": "thing", "stock": {}}"#;
        assert_eq!(
            read_given(unknown.as_bytes(), &|_| false)
                .err()
                .map(|e| e.0),
            Some("kind.invalid"),
            "a section a creator's kind cannot hold is still refused"
        );
    }

    /// #11169: a thing of one's own to drive is refused in words that say what to do, defined by hand or brought by a
    /// file; without the section it is taken, and what is no such record is refused as before.
    #[test]
    fn a_creators_own_vehicle_is_told_what_to_do() {
        let cart = |vehicle: &str| {
            format!(
                r#"{{"format":"souls-entry/1","kind":"yard:cart","owner":"thing",{vehicle}"geometry":{{"bounds_mm":[900,1000,2000]}}}}"#
            )
        };
        let driven = cart(r#""vehicle":{"drive":"driver","ground":"level"},"#);
        for read in [read_given, read_new] {
            assert_eq!(
                read(driven.as_bytes(), &|_| false).err(),
                Some(("kind.invalid", OWN_VEHICLE.to_owned()))
            );
            assert!(read(cart("").as_bytes(), &|_| false).is_ok());
            let bare = read(b"eden:cart@12200000000000aa", &|_| false).unwrap_err();
            assert!(bare.1.starts_with("not JSON"), "{bare:?}");
        }
    }

    /// souls#7921: a role's `turn` is a state field and its value, as a part's `while`, or an enum field one of whose
    /// values is the role's name; anything else is refused by its path.
    #[test]
    fn a_roles_turn_is_a_field_and_a_value() {
        let board = |turn: &str| {
            format!(
                r#"{{"format": "souls-entry/1", "kind": "yard:board", "owner": "thing",
                    "state": {{"side": {{"n": 28, "type": "enum", "values": ["north", "south"], "default": "north", "audience": {{"rule": "everyone"}}}},
                               "lit": {{"n": 29, "type": "bool", "default": false, "audience": {{"rule": "everyone"}}}}}},
                    "links": {{"north": {{"n": 1, "from": "soul", "most": 1}}, "south": {{"n": 2, "from": "soul", "most": 1}}}},
                    "geometry": {{"bounds_mm": [1000, 800, 1000]}},
                    "forms": {{"wave": {{"who": "anyone", "starts": "act", "needs": [], "steps": [], "effects": []}}}},
                    "roles": {{"north": {{"need": "required", "turn": {turn}, "places": {{"in": "here", "within_mm": 1500}}}},
                              "south": {{"need": "required", "places": {{"in": "here", "within_mm": 1500}}}}}}}}"#
            )
        };
        for good in [
            r#"{"field": "side", "is": "north"}"#,
            r#"{"field": "side"}"#,
            r#"{"field": "lit", "is": true}"#,
        ] {
            let r = read(board(good).as_bytes(), &|_| false);
            assert!(r.is_ok(), "{good}: {:?}", r.err());
        }
        for (turn, path) in [
            (r#""side""#, "roles.north.turn"),
            (r#"{"field": "side", "is": "east"}"#, "roles.north.turn.is"),
            (r#"{"field": "lit"}"#, "roles.north.turn.is"),
            (
                r#"{"field": "colour", "is": "north"}"#,
                "roles.north.turn.field",
            ),
            (
                r#"{"field": "side", "is": "north", "when": 1}"#,
                "roles.north.turn.when",
            ),
        ] {
            // As somebody brings it: a world that holds one keeps a word it doesn't know (`super::newer`).
            let why = read_given(board(turn).as_bytes(), &|_| false)
                .err()
                .map(|(n, why)| (n, why.split(':').next().unwrap_or("").to_owned()));
            assert_eq!(why, Some(("kind.invalid", path.to_owned())), "{turn}");
        }
    }

    /// souls#7922: a role's `leads` names the kind's other roles it leads; anything else is refused by its path.
    #[test]
    fn a_role_leads_other_roles_by_name() {
        let floor = |leads: &str| {
            format!(
                r#"{{"format": "souls-entry/1", "kind": "yard:floor", "owner": "thing",
                    "links": {{"caller": {{"n": 1, "from": "body", "most": 1}}, "walker": {{"n": 2, "from": "body", "most": 4}}}},
                    "geometry": {{"bounds_mm": [1000, 800, 1000]}},
                    "forms": {{"wave": {{"who": "anyone", "starts": "act", "needs": [], "steps": [], "effects": []}}}},
                    "roles": {{"caller": {{"need": "required", "leads": {leads}, "places": {{"in": "here", "within_mm": 1500}}}},
                              "walker": {{"need": "optional", "places": {{"in": "here", "within_mm": 1500}}}},
                              "now": {{"floor": "caller"}}}}}}"#
            )
        };
        let r = read(floor(r#"["walker"]"#).as_bytes(), &|_| false);
        assert!(r.is_ok(), "{:?}", r.err());
        for (leads, path) in [
            (r#""walker""#, "roles.caller.leads"),
            ("[]", "roles.caller.leads"),
            (r#"["caller"]"#, "roles.caller.leads.0"),
            (r#"["now"]"#, "roles.caller.leads.0"),
            (r#"["dancer"]"#, "roles.caller.leads.0"),
            (r#"["walker", "walker"]"#, "roles.caller.leads.1"),
        ] {
            let why = read(floor(leads).as_bytes(), &|_| false)
                .err()
                .map(|(n, why)| (n, why.split(':').next().unwrap_or("").to_owned()));
            assert_eq!(why, Some(("kind.invalid", path.to_owned())), "{leads}");
        }
    }

    /// #12224: a role's `with` is a list of kinds, each once; anything else is refused by its path.
    #[test]
    fn a_role_says_what_its_members_do_it_with() {
        let kitchen = |with: &str| {
            format!(
                r#"{{"format": "souls-entry/1", "kind": "yard:kitchen", "owner": "thing",
                    "links": {{"cook": {{"n": 1, "from": "body", "most": 4}}}},
                    "geometry": {{"bounds_mm": [1000, 800, 1000]}},
                    "forms": {{"wave": {{"who": "anyone", "starts": "act", "needs": [], "steps": [], "effects": []}}}},
                    "roles": {{"cook": {{"need": "optional", "with": {with}, "places": {{"in": "here", "within_mm": 1500}}}}}}}}"#
            )
        };
        let r = read(kitchen(r#"["eden:ladle", "yard:pan"]"#).as_bytes(), &|_| {
            false
        });
        assert!(r.is_ok(), "{:?}", r.err());
        for (with, path) in [
            (r#""eden:ladle""#, "roles.cook.with"),
            ("[]", "roles.cook.with"),
            (r#"["ladle"]"#, "roles.cook.with.0"),
            ("[4]", "roles.cook.with.0"),
            (r#"["eden:ladle", "eden:ladle"]"#, "roles.cook.with.1"),
        ] {
            let why = read(kitchen(with).as_bytes(), &|_| false)
                .err()
                .map(|(n, why)| (n, why.split(':').next().unwrap_or("").to_owned()));
            assert_eq!(why, Some(("kind.invalid", path.to_owned())), "{with}");
        }
    }

    /// #7307: a record's `from`, `roles` and `howtos` are checked by the format's rules, each fault named by its path.
    #[test]
    fn an_activitys_sections_are_checked_by_path() {
        let toast = |roles: &str, more: &str| {
            format!(
                r#"{{"format": "souls-entry/1", "kind": "yard:toast", "owner": "thing",
                    "links": {{"host": {{"n": 1, "from": "body", "most": 1}}, "guest": {{"n": 2, "from": "body", "most": 2}},
                              "mic": {{"n": 3, "from": "thing", "most": 1}}, "mics": {{"n": 4, "from": "thing", "most": 2}}}},
                    "slots": {{"head": {{"admits": "body", "most": 1, "at_mm": [0, 0, -900]}}}},
                    "geometry": {{"bounds_mm": [3000, 100, 3000]}},
                    "forms": {{"wave": {{"who": "anyone", "starts": "act", "needs": [], "steps": [], "effects": []}}}},
                    "text": {{"how": "wave"}},
                    "roles": {roles}{more}}}"#
            )
        };
        let good = r#"{"host": {"need": "required", "places": {"in": "this", "slots": ["head"]}},
            "guest": {"need": "optional", "places": {"in": "here", "within_mm": 3000}}, "lasts_s": 90, "across": true}"#;
        assert!(
            read(toast(good, "").as_bytes(), &|_| false).is_ok(),
            "{:?}",
            read(toast(good, "").as_bytes(), &|_| false).err()
        );
        for floor in [r#""host""#, r#""mic""#, r#"{"held": "mic"}"#] {
            let roles = format!(r#"{{"now": {{"floor": {floor}}}}}"#);
            assert!(
                read(toast(&roles, "").as_bytes(), &|_| false).is_ok(),
                "{floor}"
            );
        }
        // As somebody brings it: a world that holds one keeps a word it doesn't know (`super::newer`).
        let refused = |text: String| {
            read_given(text.as_bytes(), &|_| false)
                .err()
                .map(|(n, why)| (n, why.split(':').next().unwrap_or("").to_owned()))
        };
        let why = |path: &str| Some(("kind.invalid", path.to_owned()));
        for (roles, path) in [
            (r#"[]"#, "roles"),
            (
                r#"{"cook": {"need": "required", "places": {"in": "here", "within_mm": 1}}}"#,
                "roles.cook",
            ),
            (
                r#"{"host": {"need": "always", "places": {"in": "this", "slots": ["head"]}}}"#,
                "roles.host.need",
            ),
            (
                r#"{"host": {"need": "required", "colour": 1, "places": {"in": "this", "slots": ["head"]}}}"#,
                "roles.host.colour",
            ),
            (
                r#"{"host": {"need": "required", "least": 2, "places": {"in": "this", "slots": ["head"]}}}"#,
                "roles.host.least",
            ),
            (
                r#"{"host": {"need": "required", "places": {"in": "this", "slots": ["tail"]}}}"#,
                "roles.host.places.slots.0",
            ),
            (
                r#"{"host": {"need": "required", "places": {"in": "there"}}}"#,
                "roles.host.places.in",
            ),
            (
                r#"{"guest": {"need": "optional", "places": {"in": "here", "within_mm": 0}}}"#,
                "roles.guest.places.within_mm",
            ),
            (
                r#"{"guest": {"need": "optional", "places": {"in": "here", "within_mm": 9, "shape": "star"}}}"#,
                "roles.guest.places.shape",
            ),
            (
                r#"{"guest": {"need": "optional", "move": "Wave!", "places": {"in": "here", "within_mm": 9}}}"#,
                "roles.guest.move",
            ),
            (
                r#"{"guest": {"need": "optional", "part": {"act": "sip", "while": {"field": "lit", "is": 1}}, "places": {"in": "here", "within_mm": 9}}}"#,
                "roles.guest.part.while.field",
            ),
            (r#"{"lasts_s": 0}"#, "roles.lasts_s"),
            (r#"{"across": false}"#, "roles.across"),
            (r#"{"across": 1}"#, "roles.across"),
            (r#"{"now": {"floor": "nobody"}}"#, "roles.now.floor"),
            // #8648: a floor that goes with a held thing names one link of most 1 from a thing, and nothing else
            (r#"{"now": {"floor": {"held": "none"}}}"#, "roles.now.floor"),
            (r#"{"now": {"floor": {"held": "host"}}}"#, "roles.now.floor"),
            (r#"{"now": {"floor": {"held": "mics"}}}"#, "roles.now.floor"),
            (r#"{"now": {"floor": {"held": 1}}}"#, "roles.now.floor"),
            (
                r#"{"now": {"floor": {"held": "mic", "or": "host"}}}"#,
                "roles.now.floor",
            ),
            (
                r#"{"Host": {"need": "required", "places": {"in": "this", "slots": ["head"]}}}"#,
                "roles.Host",
            ),
        ] {
            assert_eq!(refused(toast(roles, "")), why(path), "{roles}");
        }
        assert_eq!(
            refused(toast(good, r#", "from": "somewhere/x.json""#)),
            why("from")
        );
        assert!(
            read(
                toast(good, r#", "from": "content/activities/toast.json""#).as_bytes(),
                &|_| false
            )
            .is_ok()
        );
        for (howtos, path) in [
            (
                r#"{"Wave Now!": {"text": "how", "steps": [{"form": "wave"}]}}"#,
                "howtos.Wave Now!",
            ),
            (
                r#"{"wave": {"text": "gone", "steps": [{"form": "wave"}]}}"#,
                "howtos.wave.text",
            ),
            (
                r#"{"wave": {"text": "how", "steps": []}}"#,
                "howtos.wave.steps",
            ),
            (
                r#"{"wave": {"text": "how", "steps": [{"form": "bow"}]}}"#,
                "howtos.wave.steps.0.form",
            ),
        ] {
            assert_eq!(
                refused(toast(good, &format!(r#", "howtos": {howtos}"#))),
                why(path),
                "{howtos}"
            );
        }
        assert!(
            read(
                toast(
                    good,
                    r#", "howtos": {"wave": {"text": "how", "steps": [{"form": "wave"}]}}"#
                )
                .as_bytes(),
                &|_| false
            )
            .is_ok()
        );
        // Every written entry the format's checker passes passes these rules too.
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../content/kinds");
        let mut seen = 0;
        for group in std::fs::read_dir(dir).unwrap() {
            for f in std::fs::read_dir(group.unwrap().path())
                .into_iter()
                .flatten()
            {
                let path = f.unwrap().path();
                if path.extension().is_none_or(|x| x != "json") {
                    continue;
                }
                let entry = json::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
                if entry.get("roles").is_some() || entry.get("howtos").is_some() {
                    activity_checked(&entry, None)
                        .unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
                    seen += 1;
                }
            }
        }
        assert!(seen > 10, "{seen}");
    }

    #[test]
    fn a_state_field_numbered_like_a_catalog_field_is_reserved() {
        for n in [109, 110] {
            let text = format!(
                r#"{{"format": "souls-entry/1", "kind": "yard:tag", "owner": "thing",
                    "state": {{"hue": {{"n": {n}, "type": "int", "default": 0}}}}}}"#
            );
            assert_eq!(
                read(text.as_bytes(), &|_| false).err().map(|e| e.0),
                Some("kind.field-reserved"),
                "{n}"
            );
        }
    }

    #[test]
    fn a_value_past_a_kilometre_is_too_large() {
        for row in [
            "[[1000001, 0, 1, 1, 0, 0, 1]]",
            "[[-1000001, 0, 1, 1, 0, 0, 1]]",
            "[[0, 0, 1, 1, 0, 0, 1000001]]",
        ] {
            assert_eq!(solids(row).unwrap_err().0, "kind.too-large", "{row}");
            assert_eq!(
                record(row).err().map(|e| e.0),
                Some("kind.too-large"),
                "{row}"
            );
        }
        assert!(
            solids("[[1000000, 0, 1, 1, 0, 0, 1000000]]").is_ok(),
            "a kilometre is the most"
        );
    }

    #[test]
    fn a_list_not_of_rows_is_refused_not_the_box() {
        for bad in [
            "7",
            "[]",
            "[7]",
            "[[0, 0, 1, 1, 0, 0]]",
            "[[0, 0, 1, 1, 0, 0, \"tall\"]]",
            "[[0, 0, -1, 1, 0, 0, 10]]",
            "[[0, 0, 1, 1, 0, -1, 10]]",
            "[[0, 0, 1, 1, 0, 10, 10]]",
        ] {
            assert_eq!(solids(bad).unwrap_err().0, "kind.invalid", "{bad}");
            assert_eq!(
                record(bad).err().map(|e| e.0),
                Some("kind.invalid"),
                "{bad}"
            );
        }
        // A seeded thing's nine (the import's tag and abs) are named, not read as seven.
        let nine = solids("[[-572, 0, 38, 38, 0, 0, 2438, 0, 0]]").unwrap_err();
        assert_eq!(nine.0, "kind.invalid");
        assert!(nine.1.contains("nine values"), "{}", nine.1);
        // A content entry with such a list gives no solids, not the bounds' box.
        let entry = json::parse(
            r#"{"geometry": {"bounds_mm": [1219, 2438, 76], "solids_mm": [[0, 0, 1]]}}"#,
        )
        .unwrap();
        assert_eq!(solids_of(&entry), None);
    }

    /// #6877: a creator's place for a body lies on its thing and every length of it is bounded, or the record is refused by name.
    #[test]
    fn a_creators_body_place_lies_within_its_bounds_and_its_lengths_are_bounded() {
        let place = |bounds: &str, at: &str, front: &str, more: &str| {
            let text = format!(
                r#"{{"format": "souls-entry/1", "kind": "yard:perch", "owner": "thing", {bounds}
                    "points": {{"front": {{"role": "stand", "at_mm": {front}}}}},
                    "slots": {{"rest": {{"admits": "body", "posture": "sit", "most": 1, "at_mm": {at},
                                         "stand": "front"{more}}}}}}}"#
            );
            read(text.as_bytes(), &|_| false)
                .map(|_| ())
                .map_err(|e| e.0)
        };
        let b = r#""geometry": {"bounds_mm": [440, 900, 440]},"#;
        assert_eq!(place(b, "[0, 450, 10]", "[0, 0, 500]", ""), Ok(()));
        // At the edge of the box, and its top: taken. The stand point is off the thing, as a chair's is.
        assert_eq!(place(b, "[220, 900, -220]", "[0, 0, 500]", ""), Ok(()));
        for (at, why) in [
            ("[221, 450, 0]", "past x"),
            ("[0, 450, -221]", "past z"),
            ("[0, 901, 0]", "above the top"),
            ("[0, -1, 0]", "below the foot"),
        ] {
            assert_eq!(
                place(b, at, "[0, 0, 500]", ""),
                Err("kind.place-outside"),
                "{why}"
            );
        }
        assert_eq!(
            place("", "[0, 450, 10]", "[0, 0, 500]", ""),
            Err("kind.place-outside"),
            "no bounds"
        );
        // A length past a kilometre, anywhere the world reads one, never reaches its µm arithmetic.
        for (at, front, more) in [
            ("[9223372036854775807, 450, 0]", "[0, 0, 500]", ""),
            ("[0, 450, 0]", "[0, 0, -9223372036854775807]", ""),
            (
                "[0, 450, 0]",
                "[0, 0, 500]",
                r#", "apart_mm": 9223372036854775807"#,
            ),
            (
                "[0, 450, 0]",
                "[0, 0, 500]",
                r#", "fits_mm": [1000001, 10, 10]"#,
            ),
        ] {
            assert_eq!(
                place(b, at, front, more),
                Err("kind.too-large"),
                "{at} {front} {more}"
            );
        }
        // The space a slot's other bodies take lies on the thing too: centred on its point, within the bounds.
        assert_eq!(
            place(
                b,
                "[0, 450, 0]",
                "[0, 0, 500]",
                r#", "fits_mm": [440, 10, 440]"#
            ),
            Ok(())
        );
        for (at, fits) in [
            ("[0, 450, 0]", "[441, 10, 100]"),
            ("[0, 450, 0]", "[100, 10, 441]"),
            ("[100, 450, 0]", "[300, 10, 100]"),
            ("[0, 450, 0]", "[1000000, 10, 1000000]"),
        ] {
            assert_eq!(
                place(b, at, "[0, 0, 500]", &format!(r#", "fits_mm": {fits}"#)),
                Err("kind.place-outside"),
                "{at} {fits}"
            );
        }
        // Boarded from at most 4 m off; farther is refused by name, never searched.
        assert_eq!(
            place(b, "[0, 450, 0]", "[0, 0, 500]", r#", "board_mm": 4000"#),
            Ok(())
        );
        for board in ["4001", "1000000", "-1"] {
            assert_eq!(
                place(
                    b,
                    "[0, 450, 0]",
                    "[0, 0, 500]",
                    &format!(r#", "board_mm": {board}"#)
                ),
                Err("kind.board-too-far"),
                "{board}"
            );
        }
        assert_eq!(
            place(b, "[0, 450, 0]", "[0, 0, 500]", r#", "board_mm": 1000001"#),
            Err("kind.too-large")
        );
        assert_eq!(
            place(b, "[0, 450]", "[0, 0, 500]", ""),
            Err("kind.invalid"),
            "a point is three numbers"
        );
    }

    /// #7373: a place's line of holds lies on its thing and rises from the floor to the place hold by hold, each step
    /// at most [`HOLD_STEP_MOST_MM`]; or the record is refused by name.
    #[test]
    fn a_places_line_of_holds_rises_hold_by_hold_on_its_thing() {
        let place = |holds: &str| {
            let text = format!(
                r#"{{"format": "souls-entry/1", "kind": "yard:steps", "owner": "thing",
                    "geometry": {{"bounds_mm": [600, 2000, 900]}},
                    "points": {{"foot": {{"role": "stand", "at_mm": [0, 0, 700]}}}},
                    "slots": {{"top": {{"admits": "body", "posture": "sit", "at_mm": [0, 1550, 0],
                                        "stand": "foot", "holds_mm": {holds}}}}}}}"#
            );
            read(text.as_bytes(), &|_| false)
                .map(|_| ())
                .map_err(|e| e.0)
        };
        assert_eq!(
            place("[[0, 350, 290], [0, 750, 215], [0, 1150, 145]]"),
            Ok(())
        );
        for (holds, why) in [
            ("[]", "no holds"),
            ("[[0, 650, 290], [0, 1150, 145]]", "a first step of 650 mm"),
            (
                "[[0, 350, 290], [0, 750, 215]]",
                "800 mm from the top hold to the place",
            ),
            (
                "[[0, 350, 290], [0, 350, 215], [0, 1150, 145]]",
                "two holds level",
            ),
            (
                "[[0, 0, 290], [0, 500, 215], [0, 1000, 145]]",
                "a hold on the floor",
            ),
            (
                "[[0, 350, 290], [0, 750, 451], [0, 1150, 145]]",
                "past the bounds",
            ),
        ] {
            assert_eq!(place(holds), Err("kind.holds-not-a-line"), "{why}");
        }
        assert_eq!(
            place("[[0, 350]]"),
            Err("kind.invalid"),
            "a hold is three numbers"
        );
    }

    /// #7525: a line may name grips, points only the hands hold, on its thing and clear of the line the feet take; one
    /// in the body's path, off the thing, or on a place with no holds is refused by name. A bunk's upper berth, its
    /// ladder at the berth's foot and a guard rail along the berth's edge: no ladder's own rails.
    #[test]
    fn a_lines_grips_lie_on_its_thing_clear_of_the_feet() {
        let bunk = |holds: &str, grips: &str| {
            let text = format!(
                r#"{{"format": "souls-entry/1", "kind": "yard:bunk", "owner": "thing",
                    "geometry": {{"bounds_mm": [900, 2000, 2000]}},
                    "points": {{"foot": {{"role": "stand", "at_mm": [0, 0, 850]}}}},
                    "slots": {{"berth": {{"admits": "body", "posture": "lie", "at_mm": [0, 1430, 0],
                                          "stand": "foot"{holds}{grips}}}}}}}"#
            );
            read(text.as_bytes(), &|_| false)
                .map(|_| ())
                .map_err(|e| e.0)
        };
        let rungs = r#", "holds_mm": [[0, 300, 400], [0, 700, 400], [0, 1100, 400]]"#;
        // the guard rail at the berth's edge over the ladder, 300 mm over the mattress
        assert_eq!(bunk(rungs, r#", "grips_mm": [[0, 1730, 150]]"#), Ok(()));
        // along the edge, 800 mm across from the rungs it is held from: out of an arm's reach
        assert_eq!(
            bunk(rungs, r#", "grips_mm": [[0, 1730, -400]]"#),
            Err("kind.grip-out-of-reach")
        );
        // 500 mm across from the top rung, the most a hand reaches; 501, refused
        assert_eq!(bunk(rungs, r#", "grips_mm": [[0, 1730, 900]]"#), Ok(()));
        assert_eq!(
            bunk(rungs, r#", "grips_mm": [[0, 1730, 901]]"#),
            Err("kind.grip-out-of-reach")
        );
        // the review's loft: a back rail in reach from the place only, which the entry accepts and the engine takes
        // only from the place (sim `a_grip_far_across_from_the_feet_is_not_taken_until_it_is_in_reach`)
        let loft = r#"{"format": "souls-entry/1", "kind": "yard:loft", "owner": "thing",
            "geometry": {"bounds_mm": [1000, 2800, 2000]},
            "points": {"foot": {"role": "stand", "at_mm": [0, 0, 900]}},
            "slots": {"top": {"admits": "body", "posture": "stand", "at_mm": [0, 1500, 100], "stand": "foot",
                              "holds_mm": [[0, 400, 600], [0, 800, 600], [0, 1200, 600]],
                              "grips_mm": [[0, 2500, -400]]}}}"#;
        assert_eq!(
            read(loft.as_bytes(), &|_| false)
                .map(|_| ())
                .map_err(|e| e.0),
            Ok(())
        );
        assert_eq!(bunk(rungs, ""), Ok(()), "no grips: as before");
        for (grips, why) in [
            ("[[0, 1100, 400]]", "on a rung"),
            ("[[0, 900, 400]]", "between two rungs"),
            ("[[80, 1430, 0]]", "beside the place"),
            ("[[0, 100, 700]]", "on the way from the stand point"),
            ("[[0, 2100, 0]]", "above the bounds"),
            ("[[0, 1730, 1001]]", "past the bounds"),
        ] {
            assert_eq!(
                bunk(rungs, &format!(r#", "grips_mm": {grips}"#)),
                Err("kind.grip-in-path"),
                "{why}"
            );
        }
        assert_eq!(
            bunk("", r#", "grips_mm": [[0, 1730, 150]]"#),
            Err("kind.holds-not-a-line"),
            "grips with no holds"
        );
        assert_eq!(
            bunk(rungs, r#", "grips_mm": [[0, 1730]]"#),
            Err("kind.invalid"),
            "a grip is three numbers"
        );
    }
}
