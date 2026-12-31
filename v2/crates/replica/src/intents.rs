//! Intents and the protocol (contract T10; Engine v2 T10, #2664): the intent envelope, the two ways an intent is
//! answered, the closed list of orders, the first frame each way and the checker's load by hash. The rules are
//! numbered in `v2/docs/intents.md`. Sockets and tokens (I1), checking (I2, I3), receipts and orders at runtime (I4,
//! B7) are not here.

use std::collections::BTreeMap;

#[cfg(all(target_arch = "wasm32", feature = "vectors"))]
use wasm_bindgen::prelude::wasm_bindgen;

use crate::effects::{Actor, Refusal, read_id};
use crate::encode::{Name, Value, decode, encode, to_hex};
use crate::ids::{Id, sha256};
use crate::pose::Quat;
use crate::time::Micros;

type R<T> = Result<T, Refusal>;

fn refuse<T>(name: &'static str, detail: impl Into<String>) -> R<T> {
    Err(Refusal {
        name,
        detail: detail.into(),
    })
}

fn not<T>(what: &str) -> R<T> {
    refuse("intent-not-a-record", what.to_owned())
}

/// The most bytes an intent may have. It is checked before any byte is parsed (rule 11).
/// The most bytes a first frame may have, checked the same way (rule 12).
pub const HELLO_MOST: u64 = 256;
pub const INTENT_MOST: u64 = 4096;
/// The most bytes a creator's bulk edit may have (#3695): a landform's ground tiles, an imported world's part. Only a
/// creator's edit is read over [`INTENT_MOST`]; it reaches the world by the gateway's creator route alone, as the
/// agents' socket takes no message over the frame limit.
pub const BULK_MOST: u64 = 8 << 20;
/// The most fallbacks an intent may rank (rule 6).
pub const FALLBACKS_MOST: u64 = 4;
/// This protocol's version (rule 12). A change to any frame after the first raises it: 2 added field 12, the reflex
/// marker (#3764).
pub const PROTOCOL: u64 = 2;

/// The verbs that are the engine's own (rule 4): a move inside a joint activity, a cancel, and the orders.
pub const MOVE: &str = "souls:move";
pub const CANCEL: &str = "souls:cancel";
/// The closed list of orders besides ranked fallbacks (rule 5), which any act may carry.
pub const ORDERS: [&str; 3] = ["souls:hold", "souls:follow", "souls:queue"];

/// What an intent is, by its verb (rule 4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A checked act: a form's verb, `namespace:form`. Answered by a receipt or a refusal.
    Act,
    /// A move inside a joint activity: accepted, then resolved.
    Move,
    /// An order from the closed list.
    Order,
    /// A cancel of an earlier intent of the same actor, named by `replaces`.
    Cancel,
    /// A creator's edit: a batch of place, move, set and remove operations under one cause (rule 15).
    Edit,
}

/// A target (rule 3): a node, or a selector from a closed list (E2 fills it) that the engine binds at commit and
/// records as its choice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Node(Id),
    Selector(u64, BTreeMap<u64, Value>),
}

/// A resource an intent claims (rule 3; T9): every resource of a class, one of a class, or one by name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Claim {
    All(u64),
    One(u64),
    Named(Name),
}

/// One ranked fallback (rule 6): another act's verb, target, parameters and resources, `{2, 3, 4, 8}` as in the
/// envelope, tried in order when the one before is refused at commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fallback {
    pub verb: Name,
    pub target: Option<Target>,
    pub parameters: BTreeMap<u64, Value>,
    pub resources: Vec<Claim>,
}

/// An intent's envelope (rules 2 and 3): `{1: actor, 2: verb, 3: target, 4: parameters, 5: sequence, 6: basis,
/// 7: expiry, 8: resources, 9: fallbacks, 10: replaces, 11: body, 12: reflex}`. 3, 4, 8, 9, 10, 11 and 12 are left
/// out when empty (12 is `1` when there);
/// 11, the world-owned body a creator drives, is there exactly when the actor is a creator (proposed for the owner's
/// decision at the trunk stop, rule 3). There is no field for a start time or a condition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Intent {
    pub actor: Actor,
    pub verb: Name,
    pub target: Option<Target>,
    pub parameters: BTreeMap<u64, Value>,
    pub sequence: u64,
    /// The version it was decided against: T3's `[lineage, zone, epoch, sequence]`, kept as stored.
    pub basis: Value,
    /// World time in microseconds (T5), never the client's clock.
    pub expiry: Micros,
    pub resources: Vec<Claim>,
    pub fallbacks: Vec<Fallback>,
    /// An earlier sequence of the same actor that this replaces (or, for a cancel, ends).
    pub replaces: Option<u64>,
    /// The world-owned body a creator drives; none for a Soul, whose body is its own.
    pub body: Option<Id>,
    /// Sent by the Soul's client on its own standing consent (an R9 reflex), not by its agent (#3764): it does not
    /// count as the agent acting, so it neither keeps a body from going idle nor wakes it (B16). Left out (`false`)
    /// for an agent's act and by every client older than protocol 2.
    pub reflex: bool,
}

fn map(pairs: Vec<(u64, Value)>) -> Value {
    Value::Map(pairs.into_iter().collect())
}

fn int(n: i64) -> Value {
    match u64::try_from(n) {
        Ok(u) => Value::Uint(u),
        Err(_) => Value::Nint(n.unsigned_abs() - 1),
    }
}

fn read_int(v: &Value) -> R<i64> {
    match v {
        Value::Uint(u) => i64::try_from(*u).or_else(|_| refuse("int-out-of-range", "an expiry")),
        Value::Nint(n) => i64::try_from(*n)
            .map(|n| -1 - n)
            .or_else(|_| refuse("int-out-of-range", "an expiry")),
        _ => not("an integer"),
    }
}

fn read_map(v: Option<&Value>) -> R<BTreeMap<u64, Value>> {
    match v {
        None => Ok(BTreeMap::new()),
        Some(Value::Map(m)) if !m.is_empty() => Ok(m.clone()),
        Some(Value::Map(_)) => refuse("not-canonical", "empty parameters are left out"),
        Some(_) => not("parameters"),
    }
}

fn read_actor(v: Option<&Value>) -> R<Actor> {
    let Some(Value::Map(m)) = v else {
        return not("an actor");
    };
    if m.len() != 2 {
        return not("an actor is a Soul or a creator; the world sends no intents");
    }
    let id = read_id(m.get(&2).map_or(&Value::Uint(0), |x| x))?;
    match m.get(&1) {
        Some(Value::Uint(1)) => Ok(Actor::Soul(id)),
        Some(Value::Uint(2)) => Ok(Actor::Creator(id)),
        _ => not("an actor is 1 a Soul or 2 a creator"),
    }
}

fn actor(a: Actor) -> Value {
    match a {
        Actor::Soul(id) => map(vec![(1, Value::Uint(1)), (2, id.to_value())]),
        Actor::Creator(id) => map(vec![(1, Value::Uint(2)), (2, id.to_value())]),
        Actor::World => map(vec![(1, Value::Uint(3))]),
    }
}

fn read_target(v: &Value) -> R<Target> {
    match v {
        Value::Array(_) => Ok(Target::Node(read_id(v)?)),
        Value::Map(m) => {
            let Some(Value::Uint(n)) = m.get(&1) else {
                return not("a selector");
            };
            let fields = read_map(m.get(&2))?;
            if m.keys().any(|k| *k > 2) {
                return not("a selector is {1: number, 2: fields}");
            }
            Ok(Target::Selector(*n, fields))
        }
        _ => not("a target"),
    }
}

fn target(t: &Target) -> Value {
    match t {
        Target::Node(id) => id.to_value(),
        Target::Selector(n, f) => {
            let mut m = vec![(1, Value::Uint(*n))];
            if !f.is_empty() {
                m.push((2, Value::Map(f.clone())));
            }
            map(m)
        }
    }
}

fn read_name(v: Option<&Value>, what: &str) -> R<Name> {
    match v {
        Some(Value::Text(n)) if n.as_str().contains(':') => Ok(n.clone()),
        Some(Value::Text(n)) => refuse("text-not-a-name", n.as_str().to_owned()),
        _ => not(what),
    }
}

fn read_claim(v: &Value) -> R<Claim> {
    let Value::Map(m) = v else {
        return not("a resource");
    };
    match (m.get(&1), m.get(&2)) {
        (Some(Value::Uint(1)), Some(Value::Uint(c))) => Ok(Claim::All(*c)),
        (Some(Value::Uint(2)), Some(Value::Uint(c))) => Ok(Claim::One(*c)),
        (Some(Value::Uint(3)), Some(Value::Text(n))) => Ok(Claim::Named(n.clone())),
        _ => not("a resource is {1: 1 all, 2 one or 3 named, 2: class or name}"),
    }
}

fn claim(c: &Claim) -> Value {
    match c {
        Claim::All(n) => map(vec![(1, Value::Uint(1)), (2, Value::Uint(*n))]),
        Claim::One(n) => map(vec![(1, Value::Uint(2)), (2, Value::Uint(*n))]),
        Claim::Named(n) => map(vec![(1, Value::Uint(3)), (2, Value::Text(n.clone()))]),
    }
}

fn read_fallback(v: &Value) -> R<Fallback> {
    let Value::Map(m) = v else {
        return not("a fallback");
    };
    if let Some(Value::Text(verb)) = m.get(&2)
        && verb.as_str().starts_with("souls:")
    {
        return refuse("fallback-not-an-act", verb.as_str().to_owned());
    }
    if m.keys().any(|k| ![2, 3, 4, 8].contains(k)) {
        return not("a fallback is {2: verb, 3: target, 4: parameters, 8: resources}");
    }
    Ok(Fallback {
        verb: read_name(m.get(&2), "a fallback's verb")?,
        target: m.get(&3).map(read_target).transpose()?,
        parameters: read_map(m.get(&4))?,
        resources: read_claims(m.get(&8))?,
    })
}

fn fallback(f: &Fallback) -> Value {
    let mut m = vec![(2, Value::Text(f.verb.clone()))];
    m.extend(f.target.as_ref().map(|t| (3, target(t))));
    if !f.parameters.is_empty() {
        m.push((4, Value::Map(f.parameters.clone())));
    }
    if !f.resources.is_empty() {
        m.push((8, Value::Array(f.resources.iter().map(claim).collect())));
    }
    map(m)
}

fn read_claims(v: Option<&Value>) -> R<Vec<Claim>> {
    match v {
        None => Ok(Vec::new()),
        Some(Value::Array(a)) if !a.is_empty() => a.iter().map(read_claim).collect(),
        Some(_) => refuse("not-canonical", "empty resources are left out"),
    }
}

/// Whether a basis is T3's version, `[lineage (16 bytes), zone id, epoch, sequence]`.
fn is_version(v: &Value) -> bool {
    match v {
        Value::Array(a) if a.len() == 4 => {
            matches!(&a[0], Value::Bytes(b) if b.len() == 16)
                && read_id(&a[1]).is_ok()
                && matches!(a[2], Value::Uint(_))
                && matches!(a[3], Value::Uint(_))
        }
        _ => false,
    }
}

impl Intent {
    /// Reads an intent from its bytes (rules 2 to 11). The size is checked before anything is parsed
    /// (`intent-too-large`); then the record (`intent-not-a-record`, unknown fields included, `not-canonical`), the
    /// verb (`order-unknown` for an engine verb outside the closed list), the fallbacks (`fallbacks-too-many`,
    /// `fallback-not-an-act`, `fallbacks-not-on-an-act`), each kind's shape (`order-without-target`,
    /// `cancel-without-replaces`, `cancel-not-bare`, `edit-not-bare`, `edit-not-a-batch`) and the driven body
    /// (`creator-without-body`, `body-not-a-creators`; an edit drives none).
    /// Over [`INTENT_MOST`] bytes, only a creator's edit of at most [`BULK_MOST`] is read (#3695); anything else is
    /// `intent-too-large`, whatever else is wrong with it.
    pub fn read(bytes: &[u8]) -> R<Intent> {
        let size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        if size <= INTENT_MOST {
            return Intent::parse(bytes);
        }
        let too = || {
            refuse(
                "intent-too-large",
                format!("{size} bytes; at most {INTENT_MOST}, or {BULK_MOST} for a creator's edit"),
            )
        };
        if size > BULK_MOST {
            return too();
        }
        match Intent::parse(bytes) {
            Ok(i)
                if matches!(i.actor, Actor::Creator(_))
                    && i.verb.as_str() == crate::edit::wire::VERB =>
            {
                Ok(i)
            }
            _ => too(),
        }
    }

    fn parse(bytes: &[u8]) -> R<Intent> {
        let v = decode(bytes)
            .or_else(|e| refuse("encoding", e.to_string()))?
            .value;
        let Value::Map(m) = &v else {
            return not("an intent");
        };
        if m.keys().any(|k| *k == 0 || *k > 12) {
            return not("an intent's fields are 1 to 12; none is a start time or a condition");
        }
        let fallbacks = match m.get(&9) {
            None => Vec::new(),
            Some(Value::Array(a)) if a.is_empty() => {
                return refuse("not-canonical", "empty fallbacks are left out");
            }
            Some(Value::Array(a)) => {
                if u64::try_from(a.len()).unwrap_or(u64::MAX) > FALLBACKS_MOST {
                    return refuse("fallbacks-too-many", format!("at most {FALLBACKS_MOST}"));
                }
                a.iter().map(read_fallback).collect::<R<Vec<_>>>()?
            }
            Some(_) => return not("fallbacks"),
        };
        let resources = match m.get(&8) {
            None => Vec::new(),
            Some(Value::Array(a)) if !a.is_empty() => a.iter().map(read_claim).collect::<R<_>>()?,
            Some(_) => return refuse("not-canonical", "empty resources are left out"),
        };
        let intent = Intent {
            actor: read_actor(m.get(&1))?,
            verb: read_name(m.get(&2), "a verb")?,
            target: m.get(&3).map(read_target).transpose()?,
            parameters: read_map(m.get(&4))?,
            sequence: match m.get(&5) {
                Some(Value::Uint(s)) => *s,
                _ => return not("a sequence"),
            },
            basis: match m.get(&6) {
                Some(b) if is_version(b) => b.clone(),
                _ => return not("a basis is [lineage, zone, epoch, sequence]"),
            },
            expiry: read_int(m.get(&7).map_or(&Value::Bytes(Vec::new()), |x| x))?,
            resources,
            fallbacks,
            replaces: match m.get(&10) {
                None => None,
                Some(Value::Uint(s)) => Some(*s),
                Some(_) => return not("replaces"),
            },
            body: m.get(&11).map(read_id).transpose()?,
            reflex: match m.get(&12) {
                None => false,
                Some(Value::Uint(1)) => true,
                Some(_) => return not("a reflex marker is 1, or left out"),
            },
        };
        let kind = intent.kind()?;
        if kind != Kind::Act && !intent.fallbacks.is_empty() {
            return refuse("fallbacks-not-on-an-act", intent.verb.as_str().to_owned());
        }
        if kind == Kind::Order && intent.verb.as_str() != "souls:hold" && intent.target.is_none() {
            return refuse("order-without-target", intent.verb.as_str().to_owned());
        }
        if kind == Kind::Cancel {
            if intent.replaces.is_none() {
                return refuse("cancel-without-replaces", "a cancel names what it ends");
            }
            if intent.target.is_some()
                || !intent.parameters.is_empty()
                || !intent.resources.is_empty()
            {
                return refuse("cancel-not-bare", "a cancel carries only what it ends");
            }
        }
        if kind == Kind::Edit {
            // An edit drives no body, and the world decides who may send one (`edit.not-the-creator`).
            if intent.target.is_some()
                || !intent.resources.is_empty()
                || intent.replaces.is_some()
                || intent.body.is_some()
            {
                return refuse("edit-not-bare", "an edit carries only its batch");
            }
            crate::edit::wire::asked(&intent.parameters)
                .or_else(|why| refuse("edit-not-a-batch", why))?;
        }
        match (intent.actor, intent.body) {
            (Actor::Creator(_), None) if kind != Kind::Edit => {
                return refuse(
                    "creator-without-body",
                    "a creator names the world's body it drives",
                );
            }
            (Actor::Soul(_), Some(_)) => {
                return refuse("body-not-a-creators", "a Soul acts with its own body");
            }
            _ => {}
        }
        if crate::encode::encode(&intent.to_value()).ok().as_deref() != Some(bytes) {
            return refuse("not-canonical", "an intent re-encodes to its own bytes");
        }
        Ok(intent)
    }

    /// The intent's kind, by its verb (rule 4): an engine verb (`souls:`) is a move, a cancel, an edit (rule 15) or
    /// one of the closed orders, or `order-unknown`; any other verb is an act.
    pub fn kind(&self) -> R<Kind> {
        let v = self.verb.as_str();
        if v == MOVE {
            Ok(Kind::Move)
        } else if v == CANCEL {
            Ok(Kind::Cancel)
        } else if v == crate::edit::wire::VERB {
            Ok(Kind::Edit)
        } else if ORDERS.contains(&v) {
            Ok(Kind::Order)
        } else if v.starts_with("souls:") {
            refuse("order-unknown", v.to_owned())
        } else {
            Ok(Kind::Act)
        }
    }

    /// Whether this intent is its Soul's agent acting (#3764): a Soul's intent not marked as a reflex. What the idle
    /// and wind-down rule (B16) counts; a creator's intent is not a Soul's agent.
    pub fn agent_act(&self) -> bool {
        matches!(self.actor, Actor::Soul(_)) && !self.reflex
    }

    pub fn to_value(&self) -> Value {
        let mut m = vec![
            (1, actor(self.actor)),
            (2, Value::Text(self.verb.clone())),
            (5, Value::Uint(self.sequence)),
            (6, self.basis.clone()),
            (7, int(self.expiry)),
        ];
        m.extend(self.target.as_ref().map(|t| (3, target(t))));
        if !self.parameters.is_empty() {
            m.push((4, Value::Map(self.parameters.clone())));
        }
        if !self.resources.is_empty() {
            m.push((8, Value::Array(self.resources.iter().map(claim).collect())));
        }
        if !self.fallbacks.is_empty() {
            m.push((
                9,
                Value::Array(self.fallbacks.iter().map(fallback).collect()),
            ));
        }
        m.extend(self.replaces.map(|r| (10, Value::Uint(r))));
        m.extend(self.body.map(|b| (11, b.to_value())));
        if self.reflex {
            m.push((12, Value::Uint(1)));
        }
        map(m)
    }
}

// --- Answers ------------------------------------------------------------------------------------------------------

/// The one optional field of an answer frame `{1: version, 2: answer}` (O4, #2694): where the act's time went, `[µs,
/// ...]`, each the time between two stamps of one machine's steady clock, never a time of day. As the client gets
/// it: `[gateway's receipt to send, gateway in, link in, world in, check, tick wait, commit, log sync, world out, link
/// out, gateway out]`; the rest sum to the first, and the client's wait less the first is the network. It is added as
/// the answer leaves, after its tick is on the disk, so it is in no logged or hashed record, and a frame without it is
/// the same answer. A 16-byte trace id may follow the integers when one is carried (OpenTelemetry's, later).
pub const ANSWER_TIMES: u64 = 3;

/// The most bytes of a refusal's detail an answer carries (its field 8).
pub const DETAIL_MOST: usize = 240;

/// Where an answer's words say what to do next, last (`<why>; next: <step>`).
pub const NEXT_STEP: &str = "; next: ";

/// What ends words cut to fit [`DETAIL_MOST`], so a reader can tell they were cut.
pub const CUT_MARK: &str = "…";

/// A refusal's detail as an answer carries it: printable, on one line, at most [`DETAIL_MOST`] bytes; None when
/// nothing is left. Words over it are cut at a word and end in [`CUT_MARK`], and a next step is kept whole (#9085):
/// words that hold [`NEXT_STEP`] lose the part before it, cut at a word, and keep `; next: <step>` whole. A step with no
/// room left for the mark before it is said alone, `next: <step>`, whole; only one over the cap alone is cut, at a word,
/// with the mark.
pub fn answer_detail(text: &str) -> Option<String> {
    let text = printable(text);
    let text = text.as_str();
    if text.len() <= DETAIL_MOST {
        return (!text.is_empty()).then(|| text.to_owned());
    }
    let out = match text.rfind(NEXT_STEP) {
        Some(at) if text.len() - at + CUT_MARK.len() <= DETAIL_MOST => {
            let step = &text[at..];
            format!(
                "{}{step}",
                cut_at_word(&text[..at], DETAIL_MOST - step.len())
            )
        }
        Some(at) => {
            let step = text[at..].trim_start_matches([';', ' ']);
            if step.len() <= DETAIL_MOST {
                step.to_owned()
            } else {
                cut_at_word(step, DETAIL_MOST)
            }
        }
        None => cut_at_word(text, DETAIL_MOST),
    };
    (!out.is_empty()).then_some(out)
}

/// `text` within `most` bytes with [`CUT_MARK`] at its end: cut at the last word that fits whole (at a character when
/// its first word does not), the spaces and `,;:` before the cut left out.
pub fn cut_at_word(text: &str, most: usize) -> String {
    let room = most.saturating_sub(CUT_MARK.len());
    let mut end = 0;
    for (i, c) in text.char_indices() {
        if i + c.len_utf8() > room {
            break;
        }
        end = i + c.len_utf8();
    }
    let whole = text[end..].chars().next().is_none_or(char::is_whitespace);
    let kept = match text[..end].rfind(char::is_whitespace) {
        Some(space) if !whole => &text[..space],
        _ => &text[..end],
    };
    format!(
        "{}{CUT_MARK}",
        kept.trim_end_matches(|c: char| c.is_whitespace() || ",;:".contains(c))
    )
}

/// A refusal's words in their parts, by the code that writes them (its field 13): the world's own words, the words the
/// kind's author wrote for it, what changes by itself, and what to do next, so that a reader
/// takes the step as a fact and no line apart. As `{1: what, 2: own, 3:
/// then, 4: step}`, each at most [`DETAIL_MOST`] bytes, one that is empty left out; the detail (field 8) says them in
/// one, for a reader that knows no parts.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Said {
    /// What is wrong, in the world's words.
    pub what: String,
    /// The kind's own words for it.
    pub own: Option<String>,
    /// Whether they are said in quotes in the detail, whose they are being told by `what`: a rule's of the world's own (#11558),
    /// which have none in them. Field 13 has them bare.
    pub quoted: bool,
    /// What the world adds after them, with its own `; ` before it.
    pub then: String,
    /// What to do next, in the world's words.
    pub step: Option<String>,
}

impl Said {
    /// `said`, when `words` are what it says.
    pub fn of<'a>(said: Option<&'a Said>, words: &str) -> Option<&'a Said> {
        said.filter(|s| s.words() == words)
    }

    /// The parts in one: `<what>: <own><then>; next: <step>`.
    pub fn words(&self) -> String {
        let step = self.step.as_deref();
        format!(
            "{}{}",
            self.before(),
            step.map_or_else(String::new, |s| format!("{NEXT_STEP}{s}"))
        )
    }

    fn before(&self) -> String {
        let own = self.own.as_deref();
        format!(
            "{}{}{}",
            self.what,
            own.map_or_else(String::new, |s| match self.quoted {
                true => format!(": \"{s}\""),
                false => format!(": {s}"),
            }),
            self.then
        )
    }

    /// The parts in one as an answer carries them ([`answer_detail`]): over [`DETAIL_MOST`] bytes, what is before the
    /// world's own step is cut, and that step is kept whole.
    pub fn detail(&self) -> Option<String> {
        let Some(step) = self.step.as_deref() else {
            let text = printable(&self.before());
            return (!text.is_empty()).then(|| fitted(&text));
        };
        let (before, step) = (printable(&self.before()), printable(step));
        let step = format!("{NEXT_STEP}{step}");
        if before.len() + step.len() <= DETAIL_MOST {
            return Some(format!("{before}{step}"));
        }
        if step.len() + CUT_MARK.len() <= DETAIL_MOST {
            return Some(format!(
                "{}{step}",
                cut_at_word(&before, DETAIL_MOST - step.len())
            ));
        }
        Some(fitted(step.trim_start_matches([';', ' '])))
    }

    pub fn to_value(&self) -> Value {
        let parts = [
            (1, Some(&self.what)),
            (2, self.own.as_ref()),
            (3, Some(&self.then)),
            (4, self.step.as_ref()),
        ];
        let parts = parts
            .into_iter()
            .filter_map(|(n, s)| Some((n, fitted(&printable(s?)))));
        map(parts
            .filter(|(_, s)| !s.is_empty())
            .map(|(n, s)| (n, Value::Bytes(s.into_bytes())))
            .collect())
    }
}

/// `text` on one line, nothing in it that is not printed.
fn printable(text: &str) -> String {
    let text: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    text.trim().to_owned()
}

/// `text` whole within [`DETAIL_MOST`] bytes, else cut at a word.
fn fitted(text: &str) -> String {
    match text.len() <= DETAIL_MOST {
        true => text.to_owned(),
        false => cut_at_word(text, DETAIL_MOST),
    }
}

/// A refusal's place to stand (its field 9, #8833): the node to stand on (the open ground, a floor of a building, a
/// deck, the floor of a thing that moves), the point in that node's own frame, µm, and whether the refused act is to
/// be asked again from there. As `{1: node, 2: [x, y, z], 3: 1}`, 3 left out when standing there is the whole step.
/// The node says the storey and the building by being that node, and a point in a moving frame stays true while the
/// thing moves. The height is the point's own: a node's pieces at one point on the plan are told apart by it. It is
/// followed by the walk intent that exists: a walk whose target is the node and whose point is this one, unless it is
/// `carried`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stand {
    pub on: Id,
    pub at: [i64; 3],
    pub again: bool,
    /// Not a walk target (field 4): the asker is in a seat that runs and the seat carries it there. It waits for the
    /// stop, then asks again; a walk to this node and point is not the step.
    pub carried: bool,
}

impl Stand {
    pub fn to_value(self) -> Value {
        let mut m = vec![
            (1, self.on.to_value()),
            (2, Value::Array(self.at.iter().map(|n| int(*n)).collect())),
        ];
        if self.again {
            m.push((3, Value::Uint(1)));
        }
        if self.carried {
            m.push((4, Value::Uint(1)));
        }
        map(m)
    }

    /// The value read back; `None` for anything that is not one.
    pub fn from_value(v: &Value) -> Option<Stand> {
        let Value::Map(m) = v else { return None };
        let on = read_id(m.get(&1)?).ok()?;
        let Value::Array(p) = m.get(&2)? else {
            return None;
        };
        let p: Vec<i64> = p.iter().map(|n| read_int(n).ok()).collect::<Option<_>>()?;
        Some(Stand {
            on,
            at: p.try_into().ok()?,
            again: m.get(&3) == Some(&Value::Uint(1)),
            carried: m.get(&4) == Some(&Value::Uint(1)),
        })
    }

    /// The words that say it ([`stand_words`]): the open ground's (`open`), or with its height and its node.
    pub fn clause(&self, open: bool) -> String {
        stand_words(self.at, (!open).then_some(self.on))
    }
}

/// The one place a point to stand at is put in words, in whole mm: `stand at (x, z) mm` on the open ground (`on` is
/// none), where the plan alone says where; on any other node its height and the node too, `stand at (x, y, z) mm on
/// <node>`.
pub fn stand_words(at: [i64; 3], on: Option<Id>) -> String {
    let [x, y, z] = at.map(|n| n / 1000);
    match on {
        None => format!("stand at ({x}, {z}) mm"),
        Some(node) => format!(
            "stand at ({x}, {y}, {z}) mm on {}",
            crate::world_model::show(node)
        ),
    }
}

/// A refusal's next step as a fact (its field 10, #9480), written by the code that refuses beside its words, from the
/// one value its `; next:` is made of: an act the asker sends, a wait, or a thing to look for first. As `{1: act, 2:
/// this, 3: [[argument, value], ...]}`, 3 left out when it takes none, or `{4: seconds}`, or the kinds to look for and
/// where the act takes one from, `{5: [kind, ...], 6: set}` (#10067), or the free spot for what an operation of an edit
/// puts somewhere, `{7: operation, 8: parent, 9: [x, y, z]}` (#11587), 8 left out on the open ground. It names only the thing asked of, one the act
/// was decided with (given, or chosen by the world for an argument left out), or the asker's own body, never one a
/// closed container keeps from the asker, and only an act the refusing rules found nothing against as they refused. No
/// step is no answer about steps: the words may still name one (what is not one act of the asker's, or was not
/// judged).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NextStep {
    /// Form `act`, by its plain name, of node `this`.
    Act {
        act: Name,
        this: Id,
        args: BTreeMap<Name, StepArg>,
    },
    /// Whole seconds until the world itself has made what was asked possible: then the same act again.
    Wait { s: u64 },
    /// A thing of any one of `kinds`, by their plain names in the entry's order, to look for first (#10067), and where the
    /// act then takes it from: then the same act again. Never which thing, nor whether there is one: a client names one
    /// its own copy shows. Made by [`NextStep::find`].
    Find { kinds: Vec<Name>, set: FindIn },
    /// Of an edit refused for a thing that would stand through another (`edit.overlaps-thing`, #11587): the same edit with
    /// its operation `op`, which places or moves something, putting that at `at` instead, where nothing is in its way. `at`:
    /// its origin in `parent`'s frame, µm, as the operation gives it; none where that is the open ground. `turn`: how it is
    /// turned there, given where `parent` is not what the operation puts it in (#11654); then nothing says it is free there.
    /// `meant`: as [`NextStep::Meant`], the other way to send it.
    Put {
        op: u64,
        parent: Option<Id>,
        at: [i64; 3],
        turn: Option<Quat>,
        meant: Option<u64>,
    },
    /// Of such an edit too: the same edit, saying of its operation `op` that it puts its thing through others on purpose
    /// (`crate::edit::wire::THROUGH`, #11654), for who may say so.
    Meant { op: u64 },
}

/// The most facts that a receipt says an undo or a redo left ([`Stayed`]); its words count the rest.
pub const STAYED_MOST: usize = 32;

/// A fact that an undo or a redo left as it is now, beside the words that say it: `{1: thing, 2: fact, 3: field, 4: why,
/// 5: other}`, 3 and 5 left out when there is none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stayed {
    pub thing: Id,
    /// `place`, where it is; `field`, the one numbered `field`; `there`, that it is there or is not; `join`, what joins it
    /// to another thing.
    pub fact: Name,
    pub field: Option<u64>,
    /// `changed`: somebody has changed it since, `other` when everyone may see who. `holds`: `other` was put in it since.
    /// `in-use`: things are of the kind it defines. `gone`: it is gone itself. `nowhere`: what it was in, or was joined
    /// to, is gone. `with`: it only makes sense with `other`, which stays, `thing` itself where that is another fact of
    /// it. `gone-on`: it went behind `other` on a line, which is elsewhere by now: of a `place`, it stays where it is; of
    /// `there`, it is back, by itself. `behind`, of a `place`: it goes behind `other` on a line again. `no-undo`:
    /// the world has no way back from it. `stopped`, of a `place`: it was in motion when it was taken away, and is back
    /// at rest where it was. `beside`, of a `place`: `other` stands there by now, so the thing is put beside it. `taken`:
    /// `other` stands there by now and there is no other spot for the thing, so its `place` or the `field` that gives it
    /// its shape stays, or it is not `there` again.
    pub why: Name,
    pub other: Option<Id>,
}

impl Stayed {
    fn to_value(&self) -> Value {
        let mut m = vec![
            (1, self.thing.to_value()),
            (2, Value::Text(self.fact.clone())),
            (4, Value::Text(self.why.clone())),
        ];
        m.extend(self.field.map(|n| (3, Value::Uint(n))));
        m.extend(self.other.map(|id| (5, id.to_value())));
        Value::Map(m.into_iter().collect())
    }
}

/// What went with the things that an edit took away, beside the words that say it: `{1: how many things, 2: [[thing,
/// Soul], ...], 3: how many of them are a Soul's own}`. 2 names those that are a Soul's own with whose each is, at most
/// [`STAYED_MOST`], and is left out when there are none; 3 is left out where 2 has them all. What not everyone may see is
/// in 1 alone. Of a check, what would go.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WentWith {
    pub things: u64,
    pub souls: Vec<(Id, Id)>,
    pub souls_in_all: u64,
}

impl WentWith {
    fn to_value(&self) -> Value {
        let mut m = vec![(1, Value::Uint(self.things))];
        if !self.souls.is_empty() {
            let row =
                |(thing, soul): &(Id, Id)| Value::Array(vec![thing.to_value(), soul.to_value()]);
            m.push((2, Value::Array(self.souls.iter().map(row).collect())));
        }
        if self.souls_in_all > self.souls.len() as u64 {
            m.push((3, Value::Uint(self.souls_in_all)));
        }
        map(m)
    }
}

/// Where an act takes a thing to look for ([`NextStep::Find`]) from, by the words an entry's selector has for it (`in`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindIn {
    /// `held`: the asker's own hand.
    Held,
    /// `here`: near, in its hand or within the 20 m a thing is chosen from by itself.
    Here,
    /// `this`: in the thing the act was asked of.
    This,
}

impl FindIn {
    pub fn as_str(self) -> &'static str {
        match self {
            FindIn::Held => "held",
            FindIn::Here => "here",
            FindIn::This => "this",
        }
    }
}

/// The most kinds a [`NextStep::Find`] names.
pub const FIND_MOST: usize = 16;

/// An argument of a [`NextStep::Act`]: a choice or a place of the thing's own by its name, a number, or a thing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StepArg {
    Name(Name),
    Int(i64),
    Thing(Id),
}

impl NextStep {
    /// To look for a thing of one of `kinds` first: none with no kind to name, or more than [`FIND_MOST`], so a list told
    /// is always whole.
    pub fn find<'a>(kinds: impl IntoIterator<Item = &'a str>, set: FindIn) -> Option<NextStep> {
        let kinds: Vec<Name> = kinds.into_iter().map(Name::new).collect::<Option<_>>()?;
        (1..=FIND_MOST)
            .contains(&kinds.len())
            .then_some(NextStep::Find { kinds, set })
    }

    pub fn to_value(&self) -> Value {
        let (act, this, args) = match self {
            NextStep::Wait { s } => return map(vec![(4, Value::Uint(*s))]),
            NextStep::Find { kinds, set } => {
                let kinds = kinds.iter().cloned().map(Value::Text).collect();
                let set = Name::new(set.as_str()).expect("a plain word");
                return map(vec![(5, Value::Array(kinds)), (6, Value::Text(set))]);
            }
            NextStep::Put {
                op,
                parent,
                at,
                turn,
                meant,
            } => {
                let numbers = |of: &[i64]| Value::Array(of.iter().map(|n| int(*n)).collect());
                let mut m = vec![(7, Value::Uint(*op))];
                m.extend(parent.map(|p| (8, p.to_value())));
                m.push((9, numbers(at)));
                m.extend(turn.map(|q| (10, numbers(&q.parts()))));
                m.extend(meant.map(|op| (11, Value::Uint(op))));
                return map(m);
            }
            NextStep::Meant { op } => return map(vec![(11, Value::Uint(*op))]),
            NextStep::Act { act, this, args } => (act, this, args),
        };
        let mut m = vec![(1, Value::Text(act.clone())), (2, this.to_value())];
        if !args.is_empty() {
            let args = args.iter().map(|(k, v)| {
                let v = match v {
                    StepArg::Name(n) => Value::Text(n.clone()),
                    StepArg::Int(n) => int(*n),
                    StepArg::Thing(id) => id.to_value(),
                };
                Value::Array(vec![Value::Text(k.clone()), v])
            });
            m.push((3, Value::Array(args.collect())));
        }
        map(m)
    }

    /// Every id it names.
    pub fn ids(&self) -> impl Iterator<Item = Id> + '_ {
        let (this, args) = match self {
            NextStep::Act { this, args, .. } => (Some(*this), Some(args)),
            NextStep::Put { parent, .. } => (*parent, None),
            NextStep::Wait { .. } | NextStep::Find { .. } | NextStep::Meant { .. } => (None, None),
        };
        let given = args.into_iter().flatten().filter_map(|(_, v)| match v {
            StepArg::Thing(id) => Some(*id),
            _ => None,
        });
        this.into_iter().chain(given)
    }
}

/// How an intent is answered (rules 8 and 9). The zone's writer mints an id for each intent it reads (T3, from its
/// own scope), which every effect it causes names as its cause (T6 rule 6). A checked act gets a receipt, naming that
/// id and the entries that carried it out, or a refusal naming its reason and what changed since its basis. A move
/// inside a joint activity is accepted, then resolved: a miss is an outcome, not a refusal. Bytes refused before an
/// actor and a sequence are read get the unread answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// `{1: actor, 2: sequence, 3: 1, 4: intent id, 5: [log sequence, ...], 6: {name: id}}`: 6, an edit's map from
    /// each placed node's temporary name to the id the engine minted (rule 15), left out when empty.
    Receipt {
        actor: Actor,
        sequence: u64,
        intent: Id,
        entries: Vec<u64>,
        names: BTreeMap<u64, Id>,
    },
    /// A receipt of something that went otherwise than it was asked: `{.., 8: words, 11: [name, ...]}` beside a
    /// receipt's own fields. 11 names what, 8 says it in words, UTF-8 bytes. An undo or a redo left something the edit
    /// had set as it is now, since the world has changed it by itself (`souls:weather`, #9771); an edit's state values
    /// were brought to ones that their fields take (`souls:state-value`, #9928); a timer ended with the thing that an edit
    /// put another in the place of (`souls:timer-ended`, #12143); nobody can board something an edit or an
    /// undo put down where it lies (`souls:no-ground`, #10384); an edit shut off what was open (`souls:shuts-off`,
    /// #11342); an undo or a redo left what somebody has changed since as
    /// it is now (`souls:changed-since`), or what went behind another on a line goes with it no more (`souls:gone-on`),
    /// and `12: [...]` says each as a fact ([`Stayed`]), left out when there is none; a thing set down counts as somebody
    /// else's now (`souls:counts-as`); the edit an undo or a redo turned was an operator's of the site
    /// (`souls:operators-edit`), or to an operator the creator's (`souls:creators-edit`); a Soul that joined could not
    /// have what it wears (`souls:worn-gone`, #11034); an edit took more away than it named, for that was in what it named
    /// (`souls:went-with`, #11587), and `14: {...}` says how much and whose as a fact ([`WentWith`]). `10: {...}` is what
    /// can be sent next for it, in the form a refusal has ([`NextStep`]): where what an edit put into a way would stand
    /// clear of it (#11654). A reader that knows none of these reads a receipt.
    ReceiptLeft {
        actor: Actor,
        sequence: u64,
        intent: Id,
        entries: Vec<u64>,
        names: BTreeMap<u64, Id>,
        left: Vec<Name>,
        words: String,
        stays: Vec<Stayed>,
        went: Option<WentWith>,
        next: Option<NextStep>,
    },
    /// `{1: actor, 2: sequence, 3: 2, 4: reason, 5: version now, 6: [node, ...] changed since the basis, 7: the
    /// failing operation, 8: detail}`: 6 left out when empty; 7, an edit's operation by its place in the batch (rule
    /// 15), left out when none; 8, the refusal's own words for a person or an agent (`together.too-far`'s distances),
    /// UTF-8 bytes (a text is a name), at most [`DETAIL_MOST`], left out when it has none. A client acts on the
    /// reason; the detail is for reading. `9: stand`, the place to stand that is the refusal's next step ([`Stand`],
    /// #8833), left out when it has none: a fact, so no client reads a point out of the words. `10: next`, the
    /// refusal's next step ([`NextStep`], #9480), left out when the code that refused states none. An answer goes to
    /// the asker alone. `13: said`, the same words in their parts ([`Said`]), left out when the code that refused gives
    /// none.
    Refused {
        actor: Actor,
        sequence: u64,
        reason: Name,
        now: Value,
        changed: Vec<Id>,
        op: Option<u64>,
        detail: Option<String>,
        stand: Option<Stand>,
        next: Option<Box<NextStep>>,
        said: Option<Box<Said>>,
    },
    /// `{1: actor, 2: sequence, 3: 3, 4: intent id}`: a move accepted, to be resolved.
    Accepted {
        actor: Actor,
        sequence: u64,
        intent: Id,
    },
    /// `{1: actor, 2: sequence, 3: 4, 4: outcome}`: what became of an accepted move (a name: landed, missed...).
    Resolved {
        actor: Actor,
        sequence: u64,
        outcome: Name,
    },
    /// `{3: 5, 4: reason}`: bytes refused before an actor and a sequence were read (too large, not a record).
    Unread { reason: Name },
    /// `{1: actor, 2: sequence, 3: 6, 4: [edit, ...], 5: older}`: the edits the world keeps for undo (#8862,
    /// `edit::kept`), newest first, and how many older ones it keeps. Only the world's creator is ever given one, only
    /// for asking (`edit::wire::KEPT`), and it is neither logged nor kept.
    Kept {
        actor: Actor,
        sequence: u64,
        edits: Vec<crate::edit::kept::Edit>,
        older: u64,
    },
    /// `{1: actor, 2: sequence, 3: 7, 4: what came of it}`: acts tried in a throwaway copy (#11555), as the copy's own
    /// process told it (`worldd::tryout`). To the world's creator alone, neither logged nor kept.
    Tried {
        actor: Actor,
        sequence: u64,
        told: Value,
    },
}

impl Answer {
    pub fn to_value(&self) -> Value {
        let head = |a: &Actor, s: &u64, k: u64| {
            vec![(1, actor(*a)), (2, Value::Uint(*s)), (3, Value::Uint(k))]
        };
        match self {
            Answer::Receipt {
                actor: a,
                sequence,
                intent,
                entries,
                names,
            } => {
                let mut m = head(a, sequence, 1);
                m.push((4, intent.to_value()));
                m.push((
                    5,
                    Value::Array(entries.iter().map(|e| Value::Uint(*e)).collect()),
                ));
                if !names.is_empty() {
                    m.push((
                        6,
                        Value::Map(names.iter().map(|(n, id)| (*n, id.to_value())).collect()),
                    ));
                }
                map(m)
            }
            Answer::ReceiptLeft {
                actor: a,
                sequence,
                intent,
                entries,
                names,
                left,
                words,
                stays,
                went,
                next,
            } => {
                let mut m = head(a, sequence, 1);
                let entries = entries.iter().map(|e| Value::Uint(*e));
                let left = left.iter().map(|n| Value::Text(n.clone()));
                m.push((4, intent.to_value()));
                m.push((5, Value::Array(entries.collect())));
                if !names.is_empty() {
                    let names = names.iter().map(|(n, id)| (*n, id.to_value()));
                    m.push((6, Value::Map(names.collect())));
                }
                m.push((8, Value::Bytes(words.as_bytes().to_vec())));
                m.extend(next.as_ref().map(|n| (10, n.to_value())));
                m.push((11, Value::Array(left.collect())));
                if !stays.is_empty() {
                    m.push((
                        12,
                        Value::Array(stays.iter().map(Stayed::to_value).collect()),
                    ));
                }
                m.extend(went.as_ref().map(|w| (14, w.to_value())));
                map(m)
            }
            Answer::Refused {
                actor: a,
                sequence,
                reason,
                now,
                changed,
                op,
                detail,
                stand,
                next,
                said,
            } => {
                let mut m = head(a, sequence, 2);
                m.push((4, Value::Text(reason.clone())));
                m.push((5, now.clone()));
                if !changed.is_empty() {
                    m.push((
                        6,
                        Value::Array(changed.iter().map(|i| i.to_value()).collect()),
                    ));
                }
                m.extend(op.map(|o| (7, Value::Uint(o))));
                m.extend(
                    detail
                        .as_ref()
                        .map(|d| (8, Value::Bytes(d.as_bytes().to_vec()))),
                );
                m.extend(stand.map(|s| (9, s.to_value())));
                m.extend(next.as_ref().map(|n| (10, n.to_value())));
                m.extend(said.as_ref().map(|s| (13, s.to_value())));
                map(m)
            }
            Answer::Accepted {
                actor: a,
                sequence,
                intent,
            } => {
                let mut m = head(a, sequence, 3);
                m.push((4, intent.to_value()));
                map(m)
            }
            Answer::Resolved {
                actor: a,
                sequence,
                outcome,
            } => {
                let mut m = head(a, sequence, 4);
                m.push((4, Value::Text(outcome.clone())));
                map(m)
            }
            Answer::Unread { reason } => {
                map(vec![(3, Value::Uint(5)), (4, Value::Text(reason.clone()))])
            }
            Answer::Kept {
                actor: a,
                sequence,
                edits,
                older,
            } => {
                let mut m = head(a, sequence, 6);
                let edits = edits.iter().map(crate::edit::kept::Edit::to_value);
                m.push((4, Value::Array(edits.collect())));
                m.push((5, Value::Uint(*older)));
                map(m)
            }
            Answer::Tried {
                actor: a,
                sequence,
                told,
            } => {
                let mut m = head(a, sequence, 7);
                m.push((4, told.clone()));
                map(m)
            }
        }
    }
}

// --- The first frame and the checker ------------------------------------------------------------------------------

/// The first frame each way (rule 12), which never changes: `{1: protocol version, 2: build hash}`, and, from a
/// world that cannot speak the client's version, `3: {1: "souls:protocol-version", 2: client's version, 3: world's
/// version}`. Nothing else is ever in it, so a client of any version reads a refusal of any later one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hello {
    pub protocol: u64,
    pub build: Vec<u8>,
    /// A version refusal: the client's version and the world's.
    pub refused: Option<(u64, u64)>,
    /// Any other refusal a later world puts in field 3, by its name, so an old client still learns what it was.
    pub other: Option<Name>,
}

impl Hello {
    pub fn to_bytes(&self) -> R<Vec<u8>> {
        let mut m = vec![
            (1, Value::Uint(self.protocol)),
            (2, Value::Bytes(self.build.clone())),
        ];
        if let Some((theirs, ours)) = self.refused {
            m.push((
                3,
                map(vec![
                    (1, Value::Text(name("souls:protocol-version"))),
                    (2, Value::Uint(theirs)),
                    (3, Value::Uint(ours)),
                ]),
            ));
        } else if let Some(why) = &self.other {
            m.push((3, map(vec![(1, Value::Text(why.clone()))])));
        }
        encode(&map(m)).or_else(|e| refuse("encoding", e.to_string()))
    }

    /// Reads a first frame: the same code in every version (rule 12). Its size is checked before parsing
    /// (`hello-too-large`). Field 3's name is read, and its two versions when they are there, so this reader reads any
    /// refusal a later world puts in the frame.
    pub fn read(bytes: &[u8]) -> R<Hello> {
        if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > HELLO_MOST {
            return refuse("hello-too-large", format!("at most {HELLO_MOST} bytes"));
        }
        let v = decode(bytes)
            .or_else(|e| refuse("encoding", e.to_string()))?
            .value;
        let bad = || refuse("hello-not-a-record", "{1: protocol, 2: build, 3: refusal}");
        let Value::Map(m) = v else { return bad() };
        let (Some(Value::Uint(protocol)), Some(Value::Bytes(build))) = (m.get(&1), m.get(&2))
        else {
            return bad();
        };
        let (refused, other) = match m.get(&3) {
            None => (None, None),
            Some(Value::Map(r)) => {
                let Some(Value::Text(why)) = r.get(&1) else {
                    return bad();
                };
                match (why.as_str(), r.get(&2), r.get(&3)) {
                    ("souls:protocol-version", Some(Value::Uint(a)), Some(Value::Uint(b))) => {
                        (Some((*a, *b)), None)
                    }
                    _ => (None, Some(why.clone())),
                }
            }
            Some(_) => return bad(),
        };
        Ok(Hello {
            protocol: *protocol,
            build: build.clone(),
            refused,
            other,
        })
    }
}

fn name(t: &str) -> Name {
    Name::new(t).unwrap_or_else(|| unreachable!("a fixed name"))
}

/// A world's answer to a client's first frame (rule 10): its own first frame, refusing in it when the versions differ.
pub fn answer_hello(client: &[u8], world_protocol: u64, world_build: &[u8]) -> R<Vec<u8>> {
    let c = Hello::read(client)?;
    Hello {
        protocol: world_protocol,
        build: world_build.to_vec(),
        refused: (c.protocol != world_protocol).then_some((c.protocol, world_protocol)),
        other: None,
    }
    .to_bytes()
}

/// A build's hash (rule 13): the SHA-256 multihash of its file's bytes, `1220` and 64 hex digits, as `sha256sum` gives.
pub fn build_hash(bytes: &[u8]) -> Vec<u8> {
    let mut out = vec![crate::ids::SHA2_256, 32];
    out.extend_from_slice(&sha256(bytes));
    out
}

/// A checker the client may run (rule 13): `replica` as WASM, loaded only when its bytes are the build asked for
/// (`checker-not-the-build`), a WASM module (`checker-not-wasm`) with no imports (`checker-has-imports`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checker {
    pub build: Vec<u8>,
}

fn leb(bytes: &[u8], at: &mut usize) -> R<u64> {
    let mut n = 0_u64;
    for shift in (0..64).step_by(7) {
        let Some(b) = bytes.get(*at) else {
            return refuse("checker-not-wasm", "a section runs past the end");
        };
        *at += 1;
        n |= u64::from(b & 0x7f) << shift;
        if b & 0x80 == 0 {
            return Ok(n);
        }
    }
    refuse("checker-not-wasm", "a length is too long")
}

impl Checker {
    pub fn load(bytes: &[u8], want: &[u8]) -> R<Checker> {
        let got = build_hash(bytes);
        if got != want {
            return refuse(
                "checker-not-the-build",
                format!("asked {}, got {}", to_hex(want), to_hex(&got)),
            );
        }
        if bytes.get(..8) != Some(b"\0asm\x01\0\0\0".as_slice()) {
            return refuse("checker-not-wasm", "no WASM header");
        }
        let mut at = 8;
        while at < bytes.len() {
            let id = bytes[at];
            at += 1;
            let len = usize::try_from(leb(bytes, &mut at)?).unwrap_or(usize::MAX);
            if id == 2 {
                let mut i = at;
                if leb(bytes, &mut i)? > 0 {
                    return refuse("checker-has-imports", "a checker runs with no imports");
                }
            }
            at = at.saturating_add(len);
        }
        if at != bytes.len() {
            return refuse("checker-not-wasm", "a section runs past the end");
        }
        Ok(Checker { build: got })
    }
}

// --- The fixtures -------------------------------------------------------------------------------------------------

/// The golden intents, as diagnostic notation (rule 14).
pub const FIXTURES: [(&str, &str); 10] = [
    ("act", include_str!("../fixtures/intents/act.diag")),
    ("move", include_str!("../fixtures/intents/move.diag")),
    (
        "fallbacks",
        include_str!("../fixtures/intents/fallbacks.diag"),
    ),
    ("hold", include_str!("../fixtures/intents/hold.diag")),
    ("follow", include_str!("../fixtures/intents/follow.diag")),
    ("queue", include_str!("../fixtures/intents/queue.diag")),
    ("cancel", include_str!("../fixtures/intents/cancel.diag")),
    ("replace", include_str!("../fixtures/intents/replace.diag")),
    ("edit", include_str!("../fixtures/intents/edit.diag")),
    ("reflex", include_str!("../fixtures/intents/reflex.diag")),
];

/// The intents goldens, one per line, `name kind hex`, as `fixtures/intents/goldens.txt` holds them: the native test
/// and the WASM build in Node both compare this with that file. WASM exports it only with the `vectors` feature.
#[cfg_attr(all(target_arch = "wasm32", feature = "vectors"), wasm_bindgen)]
pub fn intents_goldens() -> String {
    let mut lines = Vec::new();
    for (n, text) in FIXTURES {
        let line = crate::effects::fixture_bytes(text)
            .and_then(|b| Intent::read(&b).map(|i| (i, b)))
            .and_then(|(i, b)| i.kind().map(|k| (k, b)));
        lines.push(match line {
            Ok((k, b)) => format!("{n} {k:?} {}", to_hex(&b)),
            Err(r) => format!("{n} refused {r}"),
        });
    }
    // The first frame never changes: a client's, and a world on the next version refusing it.
    let build = build_hash(b"souls:build");
    let hello = Hello {
        protocol: PROTOCOL,
        build: build.clone(),
        refused: None,
        other: None,
    }
    .to_bytes();
    let refusal = hello
        .as_ref()
        .map_err(Clone::clone)
        .and_then(|h| answer_hello(h, PROTOCOL + 1, &build));
    for (n, b) in [("hello", hello), ("hello-refused", refusal)] {
        lines.push(match b {
            Ok(b) => format!("{n} Frame {}", to_hex(&b)),
            Err(r) => format!("{n} refused {r}"),
        });
    }
    lines.join("\n") + "\n"
}
