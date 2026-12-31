//! A world's own movements (#10933): the `moves` section of a record a creator defines, `{<name>: <movement>}`. A
//! movement is a `souls-move/1` record without its `format` and `move`, and beside it `draw`, its drawing: made of keys,
//! or one of the character's clips. It moves one body, where it stands.
//!
//! - **Checked where it is defined** ([`check`], asked by [`super::defined::read_new`]), whatever sent the record. The
//!   author's tool (`tools/entry/own-moves.mjs`) makes the same check in the same words: both are tested against
//!   `packages/form-rules/cases/words/own-moves.json`, and both read their limits from `content/own-moves.json`.
//! - **Named by its kind.** A step or a role of the record names it plainly (`salute`); the world reads that as
//!   `<the kind's full name>/salute` ([`resolve`]), which another record may write. The full name holds the hash of the
//!   whole record, so a changed movement is another one, and the past keeps its own.
//! - **Found by that name** ([`find`]) in the definition the world's tree holds, so a definition undone, made again or
//!   read at a new start takes its movements with it, and nothing keeps a list of them.
//! - **An old record that does not pass** is still read: a movement in it that is not one ([`movements`]) is left out, and
//!   the step that names it stays a name no move has, so its act is refused.

use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

use crate::bodies::{Class, Want};
use crate::encode::Name;
use crate::moves::Move;
use crate::rules::json::{Value as Json, parse};
use crate::tree::Tree;
use crate::world_model::plain;

use super::defined::{Defined, defined_named};

const RULES: &str = include_str!("../../../../../content/own-moves.json");
const CLASSES: [&str; 4] = ["locomotion", "manipulator", "gaze", "voice"];
/// In a key, in place of a hand's numbers: it is at the point of the thing that the step names (#11060).
const POINT: &str = "point";
/// The section's name.
pub const SECTION: &str = "moves";

/// `content/own-moves.json` as this module reads it.
struct Rules {
    moves: usize,
    world_moves: usize,
    name: usize,
    /// The most letters of the name of a kind that brings movements: each record of one made holds it in full.
    kind: usize,
    keys: usize,
    key_gap_us: i128,
    us: (i128, i128),
    /// How many movements a role makes one after the other.
    in_order: (usize, usize),
    hand_mm: i128,
    /// The longest reach by effector.
    reach_mm: BTreeMap<String, i128>,
    /// The numbers of a key: its range and the class that moves it, by name.
    values: BTreeMap<String, (i128, i128, String)>,
    engine: Vec<String>,
    common: Vec<String>,
    /// The common ones that last until somebody leaves.
    holds: Vec<String>,
    /// How long each common one lasts, µs.
    common_us: BTreeMap<String, i128>,
    /// The common ones a role makes at another member.
    touches: Vec<String>,
    round: RoundRules,
    /// Where on its own body a hand may be told to go by a word.
    places: Vec<String>,
    clips: Vec<String>,
}

/// What a role's round may be (#11547).
struct RoundRules {
    beats: (i128, i128),
    /// How many beats there may be from one start to the next.
    apart: (i128, i128),
    /// The world's beat, µs.
    beat_us: i128,
}

fn rules() -> &'static Rules {
    static R: OnceLock<Rules> = OnceLock::new();
    R.get_or_init(|| read_rules().expect("content/own-moves.json reads"))
}

fn read_rules() -> Option<Rules> {
    let doc = parse(RULES).ok()?;
    let limits = doc.get("limits")?;
    let int = |v: &Json| match v {
        Json::Int(n) => Some(*n),
        _ => None,
    };
    let count = |k: &str| usize::try_from(int(limits.get(k)?)?).ok();
    let range = |v: &Json| {
        let a = v.arr()?;
        Some((int(a.first()?)?, int(a.get(1)?)?))
    };
    let words = |k: &str| -> Option<Vec<String>> {
        doc.get(k)?
            .arr()?
            .iter()
            .map(|v| v.str().map(str::to_owned))
            .collect()
    };
    Some(Rules {
        moves: count("moves")?,
        world_moves: count("world_moves")?,
        name: count("name")?,
        kind: count("kind")?,
        keys: count("keys")?,
        key_gap_us: int(limits.get("key_gap_us")?)?,
        us: range(limits.get("us")?)?,
        in_order: match limits.get("in_order")?.arr()? {
            [a, b] => (int(a)?.try_into().ok()?, int(b)?.try_into().ok()?),
            _ => return None,
        },
        hand_mm: int(limits.get("hand_mm")?)?,
        reach_mm: (limits.get("reach_mm")?.obj()?.iter())
            .map(|(k, v)| Some((k.clone(), int(v)?)))
            .collect::<Option<_>>()?,
        values: (doc.get("values")?.obj()?.iter())
            .map(|(k, v)| {
                let (least, most) = range(v.get("range")?)?;
                Some((k.clone(), (least, most, v.get("claims")?.str()?.to_owned())))
            })
            .collect::<Option<_>>()?,
        engine: words("engine")?,
        common: words("common")?,
        holds: words("holds")?,
        common_us: (doc.get("common_us")?.obj()?.iter())
            .map(|(k, v)| Some((k.clone(), int(v)?)))
            .collect::<Option<_>>()?,
        touches: words("touches")?,
        round: {
            let r = doc.get("round")?;
            RoundRules {
                beats: range(r.get("beats")?)?,
                apart: range(r.get("apart")?)?,
                beat_us: int(r.get("beat_us")?)?,
            }
        },
        places: words("places")?,
        clips: words("clips")?,
    })
}

/// The common movements, by name: `content/moves`, which the world's crate holds this list to.
pub fn common() -> &'static [String] {
    &rules().common
}

fn spelled(n: &str) -> bool {
    n.len() <= rules().name
        && n.starts_with(|c: char| c.is_ascii_lowercase())
        && n.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// A name as a refusal shows it: its start, in quotes, with nothing in it but what may stand in a name.
fn shown(n: &str) -> String {
    let may = |c: char| c.is_ascii_alphanumeric() || "_:@/.-".contains(c);
    let cut = n.chars().take(rules().name);
    let clean: String = cut.map(|c| if may(c) { c } else { '?' }).collect();
    format!("\"{clean}\"")
}

/// Whether every world has a movement of this plain name: a common one, or one of the engine's own.
fn known(n: &str) -> bool {
    let r = rules();
    r.common.iter().chain(&r.engine).any(|x| x == n)
}

/// `<a kind's full name>/<movement>` in its two parts, when `n` is written so.
pub fn parts(n: &str) -> Option<(&str, &str)> {
    let (full, name) = n.rsplit_once('/')?;
    let (kind, hash) = full.split_once('@')?;
    let (ns, plain) = kind.split_once(':')?;
    let may = |s: &str, more: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || more.contains(c))
    };
    let hex = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
    (may(ns, "_./-")
        && may(plain, "_.:/-")
        && !hash.is_empty()
        && hash.chars().all(hex)
        && spelled(name))
    .then_some((full, name))
}

/// An object's keys and values in the order of the keys.
fn sorted(v: Option<&Json>) -> Vec<(&str, &Json)> {
    let all = v.and_then(Json::obj).unwrap_or(&[]).iter();
    let mut out: Vec<(&str, &Json)> = all.map(|(k, v)| (k.as_str(), v)).collect();
    out.sort_by_key(|(k, _)| *k);
    out
}

fn odd<'a>(v: &'a Json, keys: &[&str]) -> Option<&'a str> {
    let mut all = sorted(Some(v)).into_iter().map(|(k, _)| k);
    all.find(|k| !keys.contains(k))
}

/// The whole number `v` is, when it is one from `least` to `most`.
fn whole(v: Option<&Json>, least: i128, most: i128) -> Option<i128> {
    match v {
        Some(Json::Int(n)) if (least..=most).contains(n) => Some(*n),
        _ => None,
    }
}

fn is_flag(v: Option<&Json>) -> bool {
    matches!(v, None | Some(Json::Bool(_)))
}

fn claims(m: &Json, class: &str) -> bool {
    let all = m.get("claims").and_then(Json::arr).unwrap_or(&[]);
    all.iter().any(|c| c.str() == Some(class))
}

/// What is wrong with movement `name`, the first thing, as `path: why`.
fn movement(name: &str, m: &Json) -> Result<(), String> {
    let r = rules();
    if !spelled(name) {
        return Err(format!(
            "moves.{}: a name is a small letter, then small letters, digits and _, at most {}",
            shown(name),
            r.name
        ));
    }
    let p = format!("moves.{name}");
    if m.obj().is_none() {
        return Err(format!(
            "{p}: a table: how it goes and, in \"draw\", how it looks"
        ));
    }
    if let Some(k) = (["contact", "ground", "round"].iter()).find(|k| m.get(k).is_some()) {
        return Err(format!(
            "{p}.{k}: a movement of a world's own moves one body, where it stands: no contact, no round, and none on the ground"
        ));
    }
    const KEYS: [&str; 9] = [
        "blocks",
        "cancels_on",
        "claims",
        "draw",
        "effector",
        "phases",
        "reach_mm",
        "seated",
        "uses_held",
    ];
    if let Some(k) = odd(m, &KEYS) {
        return Err(format!("{p}: {} is not a key it holds", shown(k)));
    }
    for k in ["claims", "blocks"] {
        let l = m.get(k).and_then(Json::arr).unwrap_or(&[]);
        let class = |(i, c): (usize, &Json)| {
            c.str().is_some_and(|c| CLASSES.contains(&c))
                && l.iter().position(|x| x == c) == Some(i)
        };
        if l.is_empty() || !l.iter().enumerate().all(class) {
            return Err(format!(
                "{p}.{k}: a list of {}, each at most once",
                CLASSES.join(", ")
            ));
        }
    }
    let c = m.get("cancels_on").and_then(Json::arr).unwrap_or(&[]);
    if !c.iter().any(|x| x.str() == Some("claim_taken"))
        || !(c.iter()).all(|x| matches!(x.str(), Some("claim_taken" | "out_of_reach")))
    {
        return Err(format!(
            "{p}.cancels_on: a list with claim_taken in it: the Soul can always do something else"
        ));
    }
    let effector = m.get("effector").and_then(Json::str);
    let Some(reach) = effector.and_then(|e| r.reach_mm.get(e)) else {
        return Err(format!("{p}.effector: hand or aim"));
    };
    if whole(m.get("reach_mm"), 1, *reach).is_none() {
        return Err(format!("{p}.reach_mm: whole millimetres from 1 to {reach}"));
    }
    let us = phases(&p, m.get("phases"))?;
    if let Some(k) = ["seated", "uses_held"].iter().find(|k| !is_flag(m.get(k))) {
        return Err(format!("{p}.{k}: true or false"));
    }
    drawing(&format!("{p}.draw"), m, us)
}

/// The phases checked, and how long they are in all, µs.
fn phases(p: &str, v: Option<&Json>) -> Result<i128, String> {
    let r = rules();
    const WHICH: &str = "start_up_us, slide_us if it has a middle, and recovery_us";
    let Some(v) = v.filter(|v| v.obj().is_some()) else {
        return Err(format!("{p}.phases: {WHICH}"));
    };
    if odd(v, &["recovery_us", "slide_us", "start_up_us"]).is_some() {
        return Err(format!(
            "{p}.phases: {WHICH}; it ends by itself, so nothing holds"
        ));
    }
    if let Some(k) = ["start_up_us", "recovery_us"]
        .iter()
        .find(|k| v.get(k).is_none())
    {
        return Err(format!("{p}.phases.{k}: required"));
    }
    let (least, most) = r.us;
    let mut us = 0;
    for (k, x) in sorted(Some(v)) {
        us += whole(Some(x), 1, most)
            .ok_or_else(|| format!("{p}.phases.{k}: whole microseconds from 1 to {most}"))?;
    }
    if !(least..=most).contains(&us) {
        return Err(format!(
            "{p}.phases: from {least} to {most} microseconds in all"
        ));
    }
    Ok(us)
}

fn drawing(p: &str, m: &Json, us: i128) -> Result<(), String> {
    let r = rules();
    let Some(d) = m.get("draw") else {
        return Err(format!("{p}: required: what nobody can see is no movement"));
    };
    if d.obj().is_none() {
        return Err(format!("{p}: a table: keys, or a clip"));
    }
    if let Some(k) = ["hold", "pair", "pose", "toss"]
        .iter()
        .find(|k| d.get(k).is_some())
    {
        return Err(format!(
            "{p}.{k}: it is drawn by keys or by a clip, on one body: no pose, hold, toss or pair"
        ));
    }
    if d.get("keys").is_some() == d.get("clip").is_some() {
        return Err(format!("{p}: keys or a clip, one of the two"));
    }
    let may: &[&str] = match d.get("clip") {
        Some(_) => &["body", "clip", "fit_us", "mode"],
        None => &["keys", "loop"],
    };
    if let Some(k) = odd(d, may) {
        return Err(format!("{p}: {} is not a key it holds", shown(k)));
    }
    if let Some(clip) = d.get("clip") {
        if !clip.str().is_some_and(|c| r.clips.iter().any(|x| x == c)) {
            return Err(format!("{p}.clip: one of {}", r.clips.join(", ")));
        }
        let mode = d.get("mode").and_then(Json::str);
        if !matches!(mode, Some("loop" | "once")) {
            return Err(format!("{p}.mode: loop or once"));
        }
        if d.get("body").and_then(Json::str) != Some("stand") {
            return Err(format!("{p}.body: stand"));
        }
        let fit = d.get("fit_us");
        if fit.is_some() && (mode != Some("once") || whole(fit, 1, us).is_none()) {
            return Err(format!(
                "{p}.fit_us: for a clip played once: whole microseconds from 1 to the movement's {us}"
            ));
        }
        if !["locomotion", "manipulator", "gaze"]
            .iter()
            .all(|c| claims(m, c))
        {
            return Err(format!(
                "{p}.clip: a clip moves the whole body, so the movement claims locomotion, manipulator and gaze"
            ));
        }
        return Ok(());
    }
    if !is_flag(d.get("loop")) {
        return Err(format!("{p}.loop: true or false"));
    }
    let keys = d.get("keys").and_then(Json::arr).unwrap_or(&[]);
    if keys.is_empty() || keys.len() > r.keys {
        return Err(format!("{p}.keys: a list of 1 to {} keys", r.keys));
    }
    let gap = |a: i128, b: i128| (b - a) * us >= r.key_gap_us * 1000;
    let (mut first, mut before, mut shape) = (0, None, None);
    // The hand at the point, and its first and last key there.
    let mut touch: Option<(usize, usize, usize)> = None;
    for (i, key) in keys.iter().enumerate() {
        let at = format!("{p}.keys.{i}");
        let (permille, has) = key_of(&at, key, m)?;
        match before {
            None => first = permille,
            Some(b) if !gap(b, permille) => {
                return Err(format!(
                    "{at}.at_permille: keys stand in order, at least {} microseconds apart",
                    r.key_gap_us
                ));
            }
            Some(_) => {}
        }
        before = Some(permille);
        if shape.is_some_and(|s| s != has) {
            return Err(format!(
                "{at}.hands: a hand has a place in every key or in none"
            ));
        }
        shape = Some(has);
        for hand in at_point(key) {
            touch = match touch {
                None => Some((hand, i, i)),
                Some((h, from, to)) if h == hand && to + 1 == i => Some((h, from, i)),
                Some(_) => {
                    return Err(format!(
                        "{at}.hands: one hand goes to the point, once: the keys that say \"{POINT}\" are next to each other, for the same hand"
                    ));
                }
            };
        }
    }
    if d.get("loop") == Some(&Json::Bool(true))
        && keys.len() > 1
        && !before.is_some_and(|b| gap(b, first + 1000))
    {
        return Err(format!(
            "{p}.keys: in a loop the last key is at least {} microseconds before the first comes round again",
            r.key_gap_us
        ));
    }
    match touch {
        Some((_, from, to)) => touching(p, m, us, keys, (from, to)),
        None => Ok(()),
    }
}

/// The hands of a key that are at the point of the thing: their places in `[left, right]`.
fn at_point(key: &Json) -> impl Iterator<Item = usize> + '_ {
    let hands = key.get("hands").and_then(Json::arr).unwrap_or(&[]);
    (hands.iter().enumerate()).filter_map(|(i, h)| (h.str() == Some(POINT)).then_some(i))
}

/// A movement whose hand is at the point of the thing from key `from` to key `to` (#11060): it comes from a key and goes
/// on to one, once, and is there at the very moment the world has its contact, the end of `start_up_us`.
fn touching(
    p: &str,
    m: &Json,
    us: i128,
    keys: &[Json],
    (from, to): (usize, usize),
) -> Result<(), String> {
    if m.get("effector").and_then(Json::str) != Some("hand") {
        return Err(format!(
            "{p}.keys.{from}.hands: a movement to a point reaches with the hand: \"effector\": \"hand\""
        ));
    }
    if m.get("draw").and_then(|d| d.get("loop")) == Some(&Json::Bool(true)) {
        return Err(format!(
            "{p}.loop: a movement to a point goes there once; write the step again for each time"
        ));
    }
    if from == 0 || to + 1 == keys.len() {
        return Err(format!(
            "{p}.keys: the hand comes to the point from a key before it and goes on to one after it"
        ));
    }
    let start = m.get("phases").and_then(|v| v.get("start_up_us"));
    let start = whole(start, 1, us).unwrap_or(0);
    let said = whole(keys[from].get("at_permille"), 0, 1000).unwrap_or(0);
    if (said * us - start * 1000).abs() * 2 > us {
        return Err(format!(
            "{p}.keys.{from}.at_permille: the hand is at the point when start_up_us ends, at {}, not at {said}",
            (start * 2000 + us) / (us * 2)
        ));
    }
    Ok(())
}

/// Whether movement `m` goes to a point of the thing.
fn to_point(m: &Json) -> bool {
    let keys = m
        .get("draw")
        .and_then(|d| d.get("keys"))
        .and_then(Json::arr);
    keys.is_some_and(|k| k.iter().any(|k| at_point(k).next().is_some()))
}

/// One key checked by itself: when it is, and which hands have a place in it.
fn key_of(at: &str, key: &Json, m: &Json) -> Result<(i128, [bool; 2]), String> {
    let r = rules();
    if key.obj().is_none() {
        return Err(format!("{at}: a table"));
    }
    let mut may = vec!["at_permille", "curl_permille", "hands"];
    may.extend(r.values.keys().map(String::as_str));
    if let Some(k) = odd(key, &may) {
        return Err(format!("{at}: {} is not a key it holds", shown(k)));
    }
    let Some(permille) = whole(key.get("at_permille"), 0, 1000) else {
        return Err(format!(
            "{at}.at_permille: a whole thousandth of the movement, from 0 to 1000"
        ));
    };
    // Far past any arm, so that the squares below stay small.
    let mm = |v: &Json| whole(Some(v), -1_000_000, 1_000_000);
    // A place on its own body (#11059) or the thing's point is no way from the shoulder: 0 here.
    let place = |v: &Json| -> Option<Option<[i128; 3]>> {
        match v {
            Json::Null => Some(None),
            Json::Str(s) if s == POINT || r.places.contains(s) => Some(Some([0; 3])),
            Json::Arr(a) => match a.as_slice() {
                [x, y, z] => Some(Some([mm(x)?, mm(y)?, mm(z)?])),
                _ => None,
            },
            _ => None,
        }
    };
    let hands = match key.get("hands") {
        Some(Json::Null) => Some([None, None]),
        Some(Json::Arr(a)) => match a.as_slice() {
            [l, r] => place(l).zip(place(r)).map(|(l, r)| [l, r]),
            _ => None,
        },
        _ => None,
    };
    let Some(hands) = hands else {
        return Err(format!(
            "{at}.hands: null, or [left, right], each null, or [forward, outward, up] in whole millimetres from its shoulder, or a place on its own body: {}, or \"{POINT}\" of the thing",
            r.places.join(", ")
        ));
    };
    for (j, h) in hands.iter().enumerate() {
        if h.is_some_and(|h| h.iter().map(|n| n * n).sum::<i128>() > r.hand_mm * r.hand_mm) {
            return Err(format!(
                "{at}.hands.{j}: a hand goes at most {} mm from its shoulder",
                r.hand_mm
            ));
        }
    }
    let has = hands.map(|h| h.is_some());
    if has != [false, false] && !claims(m, "manipulator") {
        return Err(format!(
            "{at}.hands: it moves a hand, so the movement claims manipulator"
        ));
    }
    if let Some(q) = key.get("curl_permille") {
        let two = match q.arr() {
            Some([l, r]) => whole(Some(l), 0, 1000).zip(whole(Some(r), 0, 1000)),
            _ => None,
        };
        let Some((l, r)) = two else {
            return Err(format!(
                "{at}.curl_permille: [left, right], how far each hand is closed, from 0 to 1000"
            ));
        };
        if (l > 0 && !has[0]) || (r > 0 && !has[1]) {
            return Err(format!(
                "{at}.curl_permille: only a hand that has a place in this key is closed"
            ));
        }
    }
    for (k, (least, most, class)) in &r.values {
        let Some(v) = key.get(k) else { continue };
        if whole(Some(v), *least, *most).is_none() {
            return Err(format!("{at}.{k}: a whole number from {least} to {most}"));
        }
        if !claims(m, class) {
            let part = if class == "gaze" { "head" } else { "body" };
            return Err(format!(
                "{at}.{k}: it moves the {part}, so the movement claims {class}"
            ));
        }
    }
    Ok((permille, has))
}

/// How far apart two names are: letters to put in, take out or change.
fn apart(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut next = vec![i + 1];
        for (j, y) in b.iter().enumerate() {
            let changed = row[j] + usize::from(x != *y);
            next.push(changed.min(next[j] + 1).min(row[j + 1] + 1));
        }
        row = next;
    }
    row[b.len()]
}

/// The three known names nearest to `n`: the record's `own` and the common ones.
fn nearest(n: &str, own: &[&str]) -> String {
    let cut: String = n.chars().take(rules().name).collect();
    let common = rules().common.iter().map(String::as_str);
    let mut all: Vec<(usize, &str)> = (own.iter().copied().chain(common))
        .map(|x| (apart(&cut, x), x))
        .collect();
    all.sort_unstable();
    all.dedup();
    let near: Vec<&str> = all.iter().take(3).map(|(_, x)| *x).collect();
    near.join(", ")
}

/// A place of a record that names a movement: where the name is, what stands there, its place among the movements of its
/// role (from 1; 0 for a step's), and the step or the role that has it and where that is.
struct Naming<'a> {
    named: String,
    name: &'a Json,
    nth: usize,
    at: String,
    of: &'a Json,
    /// What the act takes, for the step of a form.
    takes: Option<&'a Json>,
}

impl Naming<'_> {
    /// Whether its `at` is a place of the kind's own thing (#11060): a name, or an argument that chooses among them.
    fn own_place(&self) -> bool {
        let Some(arg) = self.of.get("at").and_then(|a| a.get("arg")) else {
            return true;
        };
        let taken = arg.str().and_then(|a| self.takes?.get(a));
        let of = taken.and_then(|t| t.get("type")).and_then(Json::str);
        matches!(of, Some("part" | "field"))
    }
}

/// Every place of `entry` that names a movement: its forms' steps, its stages' steps, its roles.
fn namings(entry: &Json) -> Vec<Naming<'_>> {
    let mut out = Vec::new();
    for (form, f) in sorted(entry.get("forms")) {
        let mut parts = vec![(format!("forms.{form}"), f)];
        let stages = f.get("stages").and_then(Json::arr).unwrap_or(&[]);
        for (i, s) in stages.iter().enumerate() {
            parts.push((format!("forms.{form}.stages.{i}"), s));
        }
        for (p, part) in parts {
            let steps = part.get("steps").and_then(Json::arr).unwrap_or(&[]);
            for (i, of) in steps.iter().enumerate() {
                if let Some(name) = of.get("move") {
                    let at = format!("{p}.steps.{i}");
                    out.push(Naming {
                        named: format!("{at}.move"),
                        name,
                        nth: 0,
                        at,
                        of,
                        takes: f.get("takes"),
                    });
                }
            }
        }
    }
    for (role, of) in sorted(entry.get("roles")) {
        let at = format!("roles.{role}");
        let mut push = |named, name, nth| {
            out.push(Naming {
                named,
                name,
                nth,
                at: at.clone(),
                of,
                takes: None,
            })
        };
        if let Some(name) = of.get("move") {
            push(format!("{at}.move"), name, 1);
        }
        for (i, name) in listed(of).iter().enumerate() {
            push(format!("{at}.moves.{i}"), name, i + 1);
        }
    }
    out
}

/// The movements a role makes one after the other (`moves`, #10932); none for a role with one or none.
fn listed(role: &Json) -> &[Json] {
    role.get("moves").and_then(Json::arr).unwrap_or(&[])
}

/// What is wrong with the lists of movements of the roles (#10932), the names in them apart: how long each is, and that it
/// stands alone and off the beat. How long the longest is, when nothing is.
fn in_order(entry: &Json) -> Result<Option<usize>, String> {
    let roles = sorted(entry.get("roles"));
    let (least, most) = rules().in_order;
    let beat = (roles.iter()).any(|(_, of)| of.get("on_beat") == Some(&Json::Bool(true)));
    for (role, of) in &roles {
        let Some(list) = of.get("moves") else {
            continue;
        };
        let p = format!("roles.{role}.moves");
        if !(list.arr()).is_some_and(|l| (least..=most).contains(&l.len())) {
            return Err(format!(
                "{p}: a list of {least} to {most} movements, made in that order; for one alone say \"move\""
            ));
        }
        if of.get("move").is_some() {
            return Err(format!("{p}: \"move\" or \"moves\", not both"));
        }
        if beat {
            return Err(format!(
                "{p}: movements in order are made off the beat; leave \"on_beat\" out of every role"
            ));
        }
    }
    Ok(roles.iter().map(|(_, of)| listed(of).len()).max())
}

/// On which beats of its round a role starts its movements, each with how many beats there are to its next start, over the
/// end of the round too (#11547).
fn starts(round: &Json) -> Vec<(i128, i128)> {
    let int = |v: &Json| whole(Some(v), i128::MIN, i128::MAX);
    let beats = round.get("beats").and_then(int).unwrap_or(0);
    let at = round.get("at").and_then(Json::arr).unwrap_or(&[]);
    let at: Vec<i128> = at.iter().filter_map(int).collect();
    let next = |i: usize| at.get(i + 1).copied().unwrap_or(at[0] + beats);
    (at.iter().enumerate())
        .map(|(i, b)| (*b, next(i) - b))
        .collect()
}

/// What is wrong with the rounds of the roles (#11547), the movements in them apart: `"round": {"beats": 8, "at": [0, 4]}`
/// has the first movement start on beat 0 of eight and the second on beat 4, by the world's own beat.
fn rounds(entry: &Json) -> Result<(), String> {
    let RoundRules { beats, apart, .. } = rules().round;
    let roles = sorted(entry.get("roles"));
    let some = roles.iter().any(|(_, of)| of.get("round").is_some());
    for (role, of) in roles {
        if of.obj().is_none() {
            continue;
        }
        let p = format!("roles.{role}.round");
        let moves = of.get("move").is_some() || of.get("moves").is_some();
        let Some(q) = of.get("round") else {
            if some && moves {
                return Err(format!(
                    "roles.{role}: another role moves in a round, so this one says its round too"
                ));
            }
            continue;
        };
        if !moves {
            return Err(format!("{p}: name what is made, \"move\" or \"moves\""));
        }
        if of.get("on_beat").is_some() {
            return Err(format!(
                "roles.{role}.on_beat: a round is on the beat already; leave it out"
            ));
        }
        let known = q.get("beats").is_some() && q.get("at").is_some();
        if !known || q.obj().is_none_or(|o| o.len() != 2) {
            return Err(format!(
                "{p}: {{\"beats\": how many beats, \"at\": on which of them each movement starts}}"
            ));
        }
        let (least, most) = beats;
        let Some(n) = whole(q.get("beats"), least, most) else {
            return Err(format!(
                "{p}.beats: a whole number, {least} to {most}; the world has two beats a second"
            ));
        };
        let at = q.get("at").and_then(Json::arr).unwrap_or(&[]);
        let mut from = 0;
        let rising = at.iter().all(|b| {
            let b = whole(Some(b), from, n - 1);
            from = b.map_or(from, |b| b + 1);
            b.is_some()
        });
        if at.is_empty() || !rising {
            return Err(format!(
                "{p}.at: beats of the round, counted from 0, each later than the one before, below {n}"
            ));
        }
        let makes = of.get("moves").map_or(1, |_| listed(of).len());
        if at.len() != makes {
            return Err(format!(
                "{p}.at: a beat for each movement: {makes}, not {}",
                at.len()
            ));
        }
        for (b, gap) in starts(q) {
            if gap < apart.0 {
                return Err(format!(
                    "{p}.at: from beat {b} to the next start is less than a second; at least {} beats",
                    apart.0
                ));
            }
            if gap > apart.1 {
                return Err(format!(
                    "{p}.at: from beat {b} to the next start are {gap} beats; at most {}",
                    apart.1
                ));
            }
        }
    }
    Ok(())
}

/// What is wrong with movement `nth` (from 1) of a role as part of its round, `us` how long it lasts: none for one this
/// record alone does not know, a movement of another kind.
fn in_round(
    named: &str,
    of: &Json,
    nth: usize,
    bare: &str,
    us: Option<i128>,
) -> Result<(), String> {
    let Some(round) = of.get("round") else {
        return Ok(());
    };
    let r = rules();
    let is = |l: &[String]| l.iter().any(|x| x == bare);
    if is(&r.holds) {
        return Err(format!(
            "{named}: {bare} lasts until somebody leaves, so it stands in no round"
        ));
    }
    if is(&r.engine) {
        return Err(format!(
            "{named}: {bare} is how a body stays, so it stands in no round"
        ));
    }
    if is(&r.touches) {
        return Err(format!(
            "{named}: {bare} touches another Soul; a round is made by each at their own place"
        ));
    }
    let gap = starts(round).get(nth - 1).map(|(_, gap)| *gap);
    let beat = r.round.beat_us;
    match (gap, us) {
        (Some(gap), Some(us)) if us > gap * beat => Err(format!(
            "{named}: this movement takes {} beats and the next one starts after {gap}; give it more, or a shorter one",
            (us + beat - 1) / beat
        )),
        _ => Ok(()),
    }
}

/// How long a checked movement of a record lasts, µs.
fn lasts(m: &Json) -> i128 {
    let phases = sorted(m.get("phases")).into_iter();
    phases
        .filter_map(|(_, v)| whole(Some(v), 0, i128::MAX))
        .sum()
}

/// What is wrong with a new record's own movements and with every movement it names, the first thing as `path: why`.
/// That a movement of another kind is there is asked of the world ([`fits`]): a record alone does not know.
pub fn check(entry: &Json) -> Result<(), String> {
    let table = entry.get(SECTION);
    let own = sorted(table);
    if let Some(t) = table
        && (t.obj().is_none() || !(1..=rules().moves).contains(&own.len()))
    {
        return Err(format!(
            "moves: a table of 1 to {} movements",
            rules().moves
        ));
    }
    let kind = entry.get("kind").and_then(Json::str).unwrap_or("");
    if table.is_some() && kind.chars().count() > rules().kind {
        return Err(format!(
            "kind: a kind with movements of its own has a name of at most {} letters",
            rules().kind
        ));
    }
    for (name, m) in &own {
        // Asked of a new record alone: a common movement added later under its word changes nothing for an old one.
        if known(name) {
            return Err(format!(
                "moves.{name}: there is a common movement of that name; give this one another"
            ));
        }
        movement(name, m)?;
    }
    let longest = in_order(entry)?.unwrap_or(0);
    rounds(entry)?;
    let names: Vec<&str> = own.iter().map(|(n, _)| *n).collect();
    for naming in namings(entry) {
        let own_place = naming.own_place();
        let Naming {
            named,
            name,
            nth,
            at,
            of,
            ..
        } = naming;
        let role = nth > 0;
        let Some(n) = name.str() else {
            return Err(format!("{named}: names a movement"));
        };
        let bare = n.strip_prefix("souls:").unwrap_or(n);
        if role {
            let mine = own.iter().find(|(o, _)| *o == n).map(|(_, m)| lasts(m));
            let us = mine.or_else(|| rules().common_us.get(bare).copied());
            in_round(&named, of, nth, bare, us)?;
        }
        if role && nth < longest && rules().holds.iter().any(|h| h == bare) {
            return Err(format!(
                "{named}: {bare} lasts until somebody leaves, so no role has a movement after it"
            ));
        }
        if n.contains(':') {
            if parts(n).is_none() {
                if n.strip_prefix("souls:").is_some_and(known) {
                    continue;
                }
                return Err(format!(
                    "{named}: {} names no movement; one of another kind is written with that kind's full name, <namespace>:<kind>@<hash>/<movement>",
                    shown(n)
                ));
            }
        } else if !names.contains(&n) {
            if known(n) {
                continue;
            }
            return Err(format!(
                "{named}: there is no movement {}; nearest: {}",
                shown(n),
                nearest(n, &names)
            ));
        }
        let goes = own.iter().any(|(o, m)| *o == n && to_point(m));
        if role && goes {
            return Err(format!(
                "{named}: this movement goes to a point, and only a step names one, with \"at\""
            ));
        }
        if role {
            continue;
        }
        if of.get("step").and_then(Json::str) != Some("move") {
            return Err(format!(
                "{named}: only a move step is made with a movement of a world's own"
            ));
        }
        if goes && of.get("at").is_none() {
            return Err(format!(
                "{at}.at: this movement goes to a point of the thing: name it"
            ));
        }
        // A repeated step is one long record, over which the page lays the keys once: the hand would miss the contact.
        if goes && of.get("for_s").is_some() {
            return Err(format!(
                "{at}.for_s: a movement to a point goes there once; write the step again for each time"
            ));
        }
        if goes && !own_place {
            return Err(format!(
                "{at}.at: this movement goes to a point of the kind's own thing: name one, or take an argument of type part or field"
            ));
        }
        if of.get("at").is_some() && !goes {
            return Err(format!(
                "{at}.at: a movement of a world's own is made where the body stands; leave \"at\" out, say \"point\" in its keys, or make a common one there (touch, press, stroke)"
            ));
        }
    }
    Ok(())
}

/// The movements of other kinds a record names: where it names each, that kind's full name, and the movement.
pub fn references(entry: &Json) -> Vec<(String, String, String)> {
    let all = namings(entry).into_iter();
    all.filter_map(|n| {
        let (full, name) = parts(n.name.str()?)?;
        Some((n.named, full.to_owned(), name.to_owned()))
    })
    .collect()
}

/// What a new record asks of the world it is defined in, `all` being that world's definitions, oldest first, the new
/// ones among them: each movement of another kind it names is one of a definition there (`kind.invalid`), and the
/// movements of all kinds, the newest revision of each counted, are at most `world_moves` (`kind.too-many`).
pub fn fits(entry: &Json, all: &[Arc<Defined>]) -> Result<(), (&'static str, String)> {
    for (at, full, name) in references(entry) {
        let there = all.iter().find(|d| d.full == full);
        let whole = format!("{full}/{name}");
        if there.is_some_and(|d| d.moves.iter().any(|m| m.name.as_str() == whole)) {
            // (its own are written with its full name by now, so it is another kind's when it is another record's)
            let others = there.filter(|d| d.entry != *entry);
            let moves = others.and_then(|d| d.entry.get(SECTION));
            if moves.and_then(|t| t.get(&name)).is_some_and(to_point) {
                return Err((
                    "kind.invalid",
                    format!(
                        "{at}: \"{name}\" of {full} goes to a point of that kind's own thing; write one of this kind's own"
                    ),
                ));
            }
            continue;
        }
        let own: Vec<&str> = there
            .map(|d| movements(&d.entry).into_iter().map(|(n, _)| n).collect())
            .unwrap_or_default();
        let why = match (there.is_some(), own.is_empty()) {
            (false, _) => "no kind of that full name is defined in this world".to_owned(),
            (true, true) => "that kind has no movements of its own".to_owned(),
            (true, false) => format!("that kind has {}", own.join(", ")),
        };
        return Err((
            "kind.invalid",
            format!("{at}: there is no movement \"{name}\" of {full}; {why}"),
        ));
    }
    if entry.get(SECTION).is_none() {
        return Ok(());
    }
    let newest: BTreeMap<&str, usize> = (all.iter())
        .map(|d| (plain(&d.full), d.moves.len()))
        .collect();
    let (n, most) = (newest.values().sum::<usize>(), rules().world_moves);
    if n > most {
        return Err((
            "kind.too-many",
            format!(
                "moves: the kinds of this world would have {n} movements of their own; at most {most}; next: remove a kind nobody uses, which frees its movements"
            ),
        ));
    }
    Ok(())
}

/// The movements of `entry` that are ones, by name: every one of a record defined since the check, and of an older one
/// those that pass it.
pub fn movements(entry: &Json) -> Vec<(&str, &Json)> {
    let mut all = sorted(entry.get(SECTION));
    all.truncate(rules().moves);
    all.retain(|(name, m)| movement(name, m).is_ok());
    all
}

/// The hands a drawing moves: `[left, right]`. A clip moves both.
fn hands_drawn(m: &Json) -> [bool; 2] {
    let draw = m.get("draw");
    let Some(keys) = draw.and_then(|d| d.get("keys")).and_then(Json::arr) else {
        return [draw.is_some_and(|d| d.get("clip").is_some()); 2];
    };
    let hands = keys.first().and_then(|k| k.get("hands"));
    let hands = hands.and_then(Json::arr).unwrap_or(&[]);
    [0, 1].map(|i| hands.get(i).is_some_and(|h| *h != Json::Null))
}

/// The movements of `entry`, whose full name is `full`, as the engine's moves. Each is read as one of content is
/// ([`Move::from_entry`]), its phases in the order they go whatever the record's; it claims every leg and is measured to
/// the nearest surface, as content's are in a served world, and claims both hands when its drawing moves both.
pub fn moves(entry: &Json, full: &str) -> Vec<Move> {
    let of = |(bare, m): (&str, &Json)| {
        let mut e = vec![
            ("format".to_owned(), Json::s("souls-move/1")),
            ("move".to_owned(), Json::s(bare)),
        ];
        for (k, v) in m.obj()? {
            if k == "phases" {
                let of = |k: &str| Some((k.to_owned(), v.get(k)?.clone()));
                let order = ["start_up_us", "slide_us", "recovery_us"];
                e.push((
                    k.clone(),
                    Json::Obj(order.into_iter().filter_map(of).collect()),
                ));
            } else if k != "draw" {
                e.push((k.clone(), v.clone()));
            }
        }
        let mut mv = Move::from_entry(&Json::Obj(e)).ok()?;
        mv.name = Name::new(&format!("{full}/{bare}"))?;
        mv.contact = Name::new("souls:surface")?;
        let both = hands_drawn(m) == [true, true];
        for c in &mut mv.claims {
            *c = match &*c {
                Want::One(Class::Locomotion) => Want::All(Class::Locomotion),
                Want::One(Class::Manipulator) if both => Want::All(Class::Manipulator),
                c => c.clone(),
            };
        }
        Some(mv)
    };
    movements(entry).into_iter().filter_map(of).collect()
}

/// The movement `name`, a kind's full name and its own (`mine:board@12ab/salute`), of a definition `tree` holds; none
/// for any other name.
pub fn find(tree: &Tree, name: &Name) -> Option<Move> {
    let (full, _) = parts(name.as_str())?;
    let d = defined_named(tree, full)?;
    d.moves.iter().find(|m| m.name == *name).cloned()
}

/// The hand that the movement `name` of a definition `tree` holds is written for, when its drawing moves one alone: its
/// place in `[left, right]`.
pub fn hand(tree: &Tree, name: &Name) -> Option<usize> {
    let (full, own) = parts(name.as_str())?;
    let d = defined_named(tree, full)?;
    let [left, right] = hands_drawn(d.entry.get(SECTION)?.get(own)?);
    (left != right).then_some(usize::from(right))
}

/// Each movement of its own that `entry` names plainly, named in full instead: `<full>/<movement>`.
pub fn resolve(entry: &mut Json, full: &str) {
    let own: Vec<String> = (movements(entry).into_iter())
        .map(|(n, _)| n.to_owned())
        .collect();
    if own.is_empty() {
        return;
    }
    fn at<'a>(v: &'a mut Json, key: &str) -> Option<&'a mut Json> {
        match v {
            Json::Obj(o) => o.iter_mut().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    let whole = |n: &mut Json| {
        if let Json::Str(n) = n
            && own.contains(n)
        {
            *n = format!("{full}/{n}");
        }
    };
    let name = |v: &mut Json| at(v, "move").into_iter().for_each(whole);
    let steps = |v: &mut Json| {
        if let Some(Json::Arr(steps)) = at(v, "steps") {
            steps.iter_mut().for_each(name);
        }
    };
    if let Some(Json::Obj(forms)) = at(entry, "forms") {
        for (_, f) in forms {
            steps(f);
            if let Some(Json::Arr(stages)) = at(f, "stages") {
                stages.iter_mut().for_each(steps);
            }
        }
    }
    if let Some(Json::Obj(roles)) = at(entry, "roles") {
        for (_, r) in roles {
            name(r);
            if let Some(Json::Arr(list)) = at(r, "moves") {
                list.iter_mut().for_each(whole);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cases() -> Json {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let at = root.join("packages/form-rules/cases/words/own-moves.json");
        parse(&std::fs::read_to_string(at).unwrap()).unwrap()
    }

    /// Every case is answered here as the author's tool answers it (`tools/entry/own-moves.test.mjs` runs the same file).
    #[test]
    fn each_case_is_answered_in_the_words_the_authors_tool_gives() {
        let doc = cases();
        let all = doc.get("cases").and_then(Json::arr).expect("cases");
        assert!(all.len() > 50, "{}", all.len());
        for c in all {
            let what = c.get("case").and_then(Json::str).expect("a name");
            let said = check(c.get("entry").expect("an entry")).err();
            assert_eq!(
                said.as_deref(),
                c.get("refused").and_then(Json::str),
                "{what}"
            );
        }
    }

    fn salute() -> Json {
        let doc = cases();
        let all = doc.get("cases").and_then(Json::arr).unwrap();
        all[0].get("entry").unwrap().clone()
    }

    #[test]
    fn a_plain_name_of_its_own_becomes_the_full_one_and_a_common_one_stays() {
        let mut e = salute();
        resolve(&mut e, "mine:board@12ab");
        let named: Vec<String> = (namings(&e).iter())
            .map(|n| n.name.str().unwrap().to_owned())
            .collect();
        assert_eq!(named, ["mine:board@12ab/salute", "wave"]);
        assert_eq!(parts(&named[0]), Some(("mine:board@12ab", "salute")));
        assert_eq!(
            references(&e),
            [(
                "forms.greet.steps.0.move".to_owned(),
                "mine:board@12ab".to_owned(),
                "salute".to_owned()
            )]
        );
    }

    #[test]
    fn a_movement_is_the_engines_with_the_hands_its_drawing_moves() {
        let e = salute();
        let all = moves(&e, "mine:board@12ab");
        let [m] = all.as_slice() else {
            panic!("{all:?}")
        };
        assert_eq!(m.name.as_str(), "mine:board@12ab/salute");
        assert_eq!(m.claims, [Want::One(Class::Manipulator)]);
        let phases: Vec<_> = m
            .phases
            .iter()
            .map(|p| (p.name.as_str(), p.length))
            .collect();
        assert_eq!(
            phases,
            [("souls:start-up", 500_000), ("souls:recovery", 900_000)],
            "in the order they go, though a canonical record has them by letter"
        );
        let both = e.to_json().replace("[null,[", "[[60,20,-600],[");
        let all = moves(&parse(&both).unwrap(), "mine:board@12ab");
        assert_eq!(all[0].claims, [Want::All(Class::Manipulator)]);
    }

    /// A record of a thing with a point, whose act is the step `mv`.
    fn pointed(kind: &str, moves: &str, mv: &str) -> Vec<u8> {
        format!(
            r#"{{"format":"souls-entry/1","kind":"{kind}","owner":"thing",
            "points":{{"rim":{{"role":"contact","at_mm":[0,900,0]}}}},
            "geometry":{{"bounds_mm":[300,900,300]}},{moves}
            "forms":{{"greet":{{"who":"anyone","starts":"act","steps":[{{"step":"move",{mv}}}]}}}},
            "motion":{{"how":"fixed"}},"loose":{{"ever":true}}}}"#
        )
        .into_bytes()
    }

    #[test]
    fn a_movement_to_a_point_is_for_the_things_of_its_own_kind() {
        let ring = r#""moves":{"ring":{"claims":["manipulator"],"blocks":["manipulator"],"cancels_on":["claim_taken"],
            "effector":"hand","reach_mm":700,"phases":{"start_up_us":800000,"slide_us":500000,"recovery_us":700000},
            "draw":{"keys":[{"at_permille":0,"hands":[null,[60,20,-600]]},{"at_permille":400,"hands":[null,"point"]},
            {"at_permille":650,"hands":[null,"point"]},{"at_permille":1000,"hands":[null,[60,20,-600]]}]}}},"#;
        let new = |sent: Vec<u8>| {
            let read = super::super::defined::read_new(&sent, &|_| false);
            Arc::new(read.unwrap())
        };
        let bell = new(pointed("mine:bell", ring, r#""move":"ring","at":"rim""#));
        let named = format!(r#""move":"{}/ring""#, bell.full);
        assert_eq!(references(&bell.entry)[0].2, "ring", "in full by now");
        assert_eq!(fits(&bell.entry, std::slice::from_ref(&bell)), Ok(()));
        let gong = new(pointed("mine:gong", "", &named));
        let (name, why) = fits(&gong.entry, &[bell, gong.clone()]).unwrap_err();
        assert_eq!(name, "kind.invalid");
        assert!(why.contains("a point of that kind's own thing"), "{why}");
    }

    #[test]
    fn a_movement_of_an_old_record_that_does_not_pass_is_left_out_and_its_name_stays_unknown() {
        let mut e = salute();
        let text = e.to_json().replace("\"reach_mm\":600", "\"reach_mm\":9000");
        let mut far = parse(&text).unwrap();
        assert!(movements(&far).is_empty());
        resolve(&mut far, "mine:board@12ab");
        assert!(far.to_json().contains("\"move\":\"salute\""));
        assert_eq!(movements(&e).len(), 1);
        resolve(&mut e, "mine:board@12ab");
        assert!(!e.to_json().contains("\"move\":\"salute\""));
    }
}
