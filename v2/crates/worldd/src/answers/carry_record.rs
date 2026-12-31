//! What a checkpoint keeps of the answers: set-downs, lifts, forms and waiting carries.

use super::*;

/// One actor's kept answers in a carry: its bytes, its last sequence, and its kept (sequence, answer frame) pairs.
pub(super) type Kept = (Vec<u8>, u64, Vec<(u64, Vec<u8>)>);

/// #8311: an act taken and not yet answered, by its identity: its intent id, its actor's key and sequence, its
/// expiry and the digest of its bytes as they arrived (as [`acts::intent`]'s). A world stopped while it is open forgets the act, never its id: the log's entries name that id as their
/// cause, and what the act did is known by it (a form's effects are kept by intent, `sim::forms`). Sent again after the
/// restart, the act is taken under the same id, so what it did is not done again and it is answered as it would have
/// been. Never a payload to replay: the act is the one sent again, its bytes the same; another request under the same
/// key and sequence is refused `intent-key-reused`, as a form's is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Reopened {
    pub(super) id: Id,
    pub(super) key: Vec<u8>,
    pub(super) sequence: u64,
    pub(super) expiry: Micros,
    pub(super) digest: [u8; 32],
}

impl Reopened {
    pub(super) fn to_value(&self) -> Value {
        Value::Array(vec![
            self.id.to_value(),
            Value::Bytes(self.key.clone()),
            Value::Uint(self.sequence),
            Value::Uint(u64::try_from(self.expiry).unwrap_or(0)),
            Value::Bytes(self.digest.to_vec()),
        ])
    }

    pub(super) fn read(value: &Value) -> R<Self> {
        let bad = || Refusal {
            name: "opened-act",
            detail: "expected [intent id, actor key, sequence, expiry, digest]".into(),
        };
        let Value::Array(row) = value else {
            return Err(bad());
        };
        let [
            id,
            Value::Bytes(key),
            Value::Uint(sequence),
            Value::Uint(expiry),
            Value::Bytes(digest),
        ] = row.as_slice()
        else {
            return Err(bad());
        };
        Ok(Reopened {
            id: replica::effects::read_id(id).map_err(|_| bad())?,
            key: key.clone(),
            sequence: *sequence,
            expiry: Micros::try_from(*expiry).map_err(|_| bad())?,
            digest: digest.as_slice().try_into().map_err(|_| bad())?,
        })
    }
}

/// Each row of a list of open acts, read alone: a bad row is set aside, the others kept.
pub(super) fn read_each_opened(restart: &mut Restart, value: &Value) -> Vec<Reopened> {
    let Value::Array(rows) = value else {
        set_aside(
            restart,
            Err(Refusal {
                name: "opened-act",
                detail: "open acts are not a list".into(),
            }),
        );
        return Vec::new();
    };
    rows.iter()
        .filter_map(|row| match Reopened::read(row) {
            Ok(r) => Some(r),
            Err(e) => {
                set_aside(restart, Err(e));
                None
            }
        })
        .collect()
}

/// Only the identity of an accepted request, never a payload to replay or a physical outcome.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct SetDownAnswer {
    pub(super) id: Id,
    pub(super) key: Vec<u8>,
    pub(super) actor: Actor,
    pub(super) sequence: u64,
}

pub(super) fn setdown_answer_error(detail: &str) -> Refusal {
    Refusal {
        name: "setdown-answer",
        detail: detail.into(),
    }
}

impl SetDownAnswer {
    fn actor_value(&self) -> Value {
        let (kind, id) = match self.actor {
            Actor::Soul(id) => (1, id),
            Actor::Creator(id) => (2, id),
            Actor::World => return Value::Map(BTreeMap::from([(1, Value::Uint(3))])),
        };
        Value::Map(BTreeMap::from([(1, Value::Uint(kind)), (2, id.to_value())]))
    }

    pub(super) fn to_value(&self) -> Value {
        Value::Array(vec![
            self.id.to_value(),
            Value::Bytes(self.key.clone()),
            self.actor_value(),
            Value::Uint(self.sequence),
        ])
    }

    pub(super) fn read(value: &Value) -> R<Self> {
        let bad = || {
            setdown_answer_error(
                "expected [intent id, authenticated actor key, actor, user sequence]",
            )
        };
        let Value::Array(row) = value else {
            return Err(bad());
        };
        let [
            id,
            Value::Bytes(key),
            Value::Map(actor),
            Value::Uint(sequence),
        ] = row.as_slice()
        else {
            return Err(bad());
        };
        let id = replica::effects::read_id(id).map_err(|_| bad())?;
        if id.counter() == 0 || actor.len() != 2 {
            return Err(bad());
        }
        let who = actor
            .get(&2)
            .and_then(|v| replica::effects::read_id(v).ok())
            .ok_or_else(bad)?;
        let actor = match actor.get(&1) {
            Some(Value::Uint(1)) => Actor::Soul(who),
            Some(Value::Uint(2)) => Actor::Creator(who),
            _ => return Err(bad()),
        };
        let mut context = Self {
            id,
            key: Vec::new(),
            actor,
            sequence: *sequence,
        };
        // This is the same canonical field-1 encoding used by actor_key at intake, including creators.
        if encode(&context.actor_value()).ok().as_deref() != Some(key.as_slice()) {
            return Err(setdown_answer_error(
                "the authenticated request key does not match its actor",
            ));
        }
        context.key = key.clone();
        Ok(context)
    }
}

pub(super) fn add_setdown_answer(
    pending: &mut BTreeMap<Id, SetDownAnswer>,
    context: SetDownAnswer,
    lineage: Scope,
    next_intent: u64,
) -> R<()> {
    if context.id.scope() != lineage || context.id.counter() >= next_intent {
        return Err(setdown_answer_error(
            "the pending intent is not reserved in this world's lineage",
        ));
    }
    if pending.contains_key(&context.id)
        || pending
            .values()
            .any(|p| p.key == context.key && p.sequence == context.sequence)
    {
        return Err(setdown_answer_error(
            "conflicting accepted intent or authenticated user sequence",
        ));
    }
    pending.insert(context.id, context);
    Ok(())
}

pub(super) fn retire_setdown_answer(
    pending: &mut BTreeMap<Id, SetDownAnswer>,
    row: &BTreeMap<u64, Value>,
) -> R<()> {
    let id = row.get(&3).and_then(|v| replica::effects::read_id(v).ok());
    let identified = id.and_then(|id| pending.get(&id)).or_else(|| {
        pending.values().find(|p| {
            row.get(&1) == Some(&Value::Bytes(p.key.clone()))
                && row.get(&2) == Some(&Value::Uint(p.sequence))
        })
    });
    let Some(context) = identified else {
        return Ok(());
    };
    if id != Some(context.id)
        || row.get(&1) != Some(&Value::Bytes(context.key.clone()))
        || row.get(&2) != Some(&Value::Uint(context.sequence))
    {
        return Err(setdown_answer_error(
            "a terminal row conflicts with its accepted request identity",
        ));
    }
    let frame = match row.get(&4) {
        Some(Value::Bytes(bytes)) => {
            decode(bytes)
                .map_err(|_| setdown_answer_error("unreadable terminal answer"))?
                .value
        }
        _ => return Err(setdown_answer_error("missing terminal answer")),
    };
    let Value::Map(frame) = frame else {
        return Err(setdown_answer_error("terminal frame is not a map"));
    };
    let Some(Value::Map(answer)) = frame.get(&2) else {
        return Err(setdown_answer_error("missing terminal answer record"));
    };
    if answer.get(&1) != Some(&context.actor_value())
        || answer.get(&2) != Some(&Value::Uint(context.sequence))
        || !matches!(answer.get(&3), Some(Value::Uint(1 | 2)))
    {
        return Err(setdown_answer_error(
            "terminal answer actor or sequence conflicts with acceptance",
        ));
    }
    match answer.get(&3) {
        Some(Value::Uint(1)) if answer.get(&4) == Some(&context.id.to_value()) => {}
        Some(Value::Uint(2)) if matches!(answer.get(&4), Some(Value::Text(_))) => {}
        _ => {
            return Err(setdown_answer_error(
                "terminal outcome conflicts with its accepted intent",
            ));
        }
    }
    let id = context.id;
    pending.remove(&id);
    Ok(())
}

/// The format of what a checkpoint's seed holds ([`Carry`]), as `worldd schemas` names it to a rollback's check
/// (#9726). Raised with any key or row shape that a build before it would refuse (`checkpoint-carry`).
pub const CARRY_FORMAT: u64 = 1;

/// What a restart needs besides the tree, kept in a checkpoint's seed (K5 keeps the seed opaque; K18c, #3176):
/// `{1: [[actor, last sequence, [[sequence, answer frame], ...]], ...], 2: next intent counter, 3: [body row, ...]
/// (`crate::bodies::row`), 4: the tick, 5: the active order starts, 6: the wind-down's state, one record of the rule
/// per body (S6), 7: when the wind-down began counting, 8: whose clients are away (#5378), 9: pending set-down answer
/// identities (#5911), 10: open acts, 11: unfinished ordinary turns (#9359)}`. Without it a restart from
/// a checkpoint would forget the answers kept for repeats, the bodies that had not moved since, how long each body's
/// agent had been silent, and since when each Soul's client has been away.
#[derive(Debug, Default)]
pub(super) struct Carry {
    pub(super) sequences: Vec<Kept>,
    pub(super) next_intent: u64,
    pub(super) placed: Placed,
    /// #7265: the place each body moving over moves from, written as its row's fourth item.
    pub(super) held: HeldFrom,
    pub(super) tick: i64,
    pub(super) orders: Vec<Value>,
    /// The wind-down's state: what [`skills::wind_down::WindDown::resume`] reads before the log's records after it.
    pub(super) wind: Vec<Value>,
    /// When the wind-down began counting the bodies no record names: the world's first start (S6).
    pub(super) wind_since: Option<i64>,
    /// #5378: whose clients are away (`crate::away::Away::to_value`), field 8.
    pub(super) away: Option<Value>,
    /// Accepted set-down identities that have no terminal answer in this checkpoint's prefix, field 9.
    pub(super) pending_setdowns: Vec<SetDownAnswer>,
    /// Field 9's rows that did not read, set aside by name at the restart ([`set_aside`]).
    pub(super) pending_unread: Vec<Refusal>,
    /// #8311: the acts taken and not answered, field 10: each taken under its id again when sent again after a restart.
    pub(super) opened: Vec<Reopened>,
    /// Field 11. Unfinished ordinary lifts, only while they change tilt.
    pub(super) turns: LiftHistory,
}

impl Carry {
    pub(super) fn of(
        sequences: &Sequences,
        next_intent: u64,
        placed: Placed,
        tick: i64,
        orders: &[Effect],
        wind: &[Effect],
    ) -> Carry {
        Carry {
            sequences: sequences
                .kept()
                .map(|(a, last, kept)| (a.to_vec(), last, kept.cloned().collect()))
                .collect(),
            next_intent,
            placed,
            held: HeldFrom::new(),
            tick,
            orders: orders.iter().map(Effect::to_value).collect(),
            wind: wind.iter().map(Effect::to_value).collect(),
            wind_since: None,
            away: None,
            pending_setdowns: Vec::new(),
            pending_unread: Vec::new(),
            turns: LiftHistory::default(),
            opened: Vec::new(),
        }
    }

    pub(super) fn to_bytes(&self) -> Vec<u8> {
        let sequences = self
            .sequences
            .iter()
            .map(|(a, last, kept)| {
                Value::Array(vec![
                    Value::Bytes(a.clone()),
                    Value::Uint(*last),
                    Value::Array(
                        kept.iter()
                            .map(|(s, f)| {
                                Value::Array(vec![Value::Uint(*s), Value::Bytes(f.clone())])
                            })
                            .collect(),
                    ),
                ])
            })
            .collect();
        let mut m = BTreeMap::from([
            (1, Value::Array(sequences)),
            (2, Value::Uint(self.next_intent)),
            (
                3,
                Value::Array(
                    self.placed
                        .iter()
                        .map(|(id, (p, s))| {
                            bodies::row_from(*id, p, *s, self.held.get(id).copied())
                        })
                        .collect(),
                ),
            ),
        ]);
        if let Ok(t) = u64::try_from(self.tick) {
            m.insert(4, Value::Uint(t));
        }
        if !self.orders.is_empty() {
            m.insert(5, Value::Array(self.orders.clone()));
        }
        if !self.wind.is_empty() {
            m.insert(6, Value::Array(self.wind.clone()));
        }
        if let Some(t) = self.wind_since.and_then(|t| u64::try_from(t).ok()) {
            m.insert(7, Value::Uint(t));
        }
        if let Some(a) = &self.away {
            m.insert(8, a.clone());
        }
        if !self.pending_setdowns.is_empty() {
            m.insert(
                9,
                Value::Array(
                    self.pending_setdowns
                        .iter()
                        .map(SetDownAnswer::to_value)
                        .collect(),
                ),
            );
        }
        if !self.turns.0.is_empty() || !self.turns.1.is_empty() {
            m.insert(11, tilt::stored(&self.turns.0, &self.turns.1));
        }
        if !self.opened.is_empty() {
            m.insert(
                10,
                Value::Array(self.opened.iter().map(Reopened::to_value).collect()),
            );
        }
        encode(&Value::Map(m)).unwrap_or_default()
    }

    /// The carry a checkpoint's seed holds. A seed that is not a map is no carry (`None`): an empty one (a checkpoint
    /// from before K18c) or a fork's random seed (`sim::checkpoint::fork`). A carry is read whole or refused
    /// (`checkpoint-carry`): a key this build does not read, a field of another type, or a row in a shape it does not
    /// read is never dropped. A build put back after a newer one would otherwise restart the world from part of what
    /// the newer one kept, and checkpoint it again without the rest (#5211: Eden's terrain went that way). Fields 4
    /// to 11 may be absent, as in a carry from before each was added. A body's row in a known shape whose id or pose
    /// its own reader refuses is passed over, as before: the body is still in the tree.
    pub(super) fn read(seed: &[u8]) -> R<Option<Carry>> {
        fn bad(what: String) -> Refusal {
            Refusal {
                name: "checkpoint-carry",
                detail: what,
            }
        }
        fn rows(m: &BTreeMap<u64, Value>, k: u64) -> R<&[Value]> {
            match m.get(&k) {
                None => Ok(&[]),
                Some(Value::Array(rows)) => Ok(rows),
                Some(_) => Err(bad(format!("the carry's field {k} is not a list"))),
            }
        }
        fn uint(m: &BTreeMap<u64, Value>, k: u64) -> R<Option<u64>> {
            match m.get(&k) {
                None => Ok(None),
                Some(Value::Uint(n)) => Ok(Some(*n)),
                Some(_) => Err(bad(format!(
                    "the carry's field {k} is not an unsigned integer"
                ))),
            }
        }
        let Ok(Value::Map(m)) = decode(seed).map(|d| d.value) else {
            return Ok(None);
        };
        // A key more raises [`CARRY_FORMAT`].
        if let Some(k) = m.keys().find(|k| !(1..=11).contains(*k)) {
            return Err(bad(format!(
                "the carry holds key {k}, which this build does not read"
            )));
        }
        let mut c = Carry {
            tick: -1,
            ..Carry::default()
        };
        for r in rows(&m, 1)? {
            let shape =
                || bad("a kept answers row is not [actor, last, [[sequence, frame], ...]]".into());
            let Value::Array(r) = r else {
                return Err(shape());
            };
            let [Value::Bytes(a), Value::Uint(last), Value::Array(kept)] = r.as_slice() else {
                return Err(shape());
            };
            let kept = kept
                .iter()
                .map(|k| match k {
                    Value::Array(p) => match p.as_slice() {
                        [Value::Uint(s), Value::Bytes(f)] => Ok((*s, f.clone())),
                        _ => Err(shape()),
                    },
                    _ => Err(shape()),
                })
                .collect::<R<Vec<_>>>()?;
            c.sequences.push((a.clone(), *last, kept));
        }
        c.next_intent = uint(&m, 2)?.unwrap_or(0);
        for r in rows(&m, 3)? {
            // `bodies::row`: `[body, pose]`, or `[body, pose, stance]` with a stance this build knows, or
            // `bodies::row_from`'s `[body, pose, stance, from]`.
            let known = match r {
                Value::Array(p) => {
                    p.len() == 2
                        || (p.len() == 3 && matches!(p[2], Value::Uint(1..=3)))
                        || (p.len() == 4
                            && matches!(p[2], Value::Uint(1..=3))
                            && matches!(p[3], Value::Uint(_)))
                }
                _ => false,
            };
            if !known {
                return Err(bad(
                    "a body's row is not [body, pose] or [body, pose, stance 1 to 3]".into(),
                ));
            }
            if let Some((id, pose, stance)) = bodies::read_row(r) {
                c.placed.insert(id, (pose, stance));
                if let Some(k) = bodies::read_from(r) {
                    c.held.insert(id, k);
                }
            }
        }
        if let Some(t) = uint(&m, 4)? {
            c.tick = i64::try_from(t).unwrap_or(i64::MAX);
        }
        c.orders = rows(&m, 5)?.to_vec();
        c.wind = rows(&m, 6)?.to_vec();
        c.wind_since = uint(&m, 7)?.and_then(|t| i64::try_from(t).ok());
        c.away = match m.get(&8) {
            None => None,
            Some(a @ Value::Map(_)) => Some(a.clone()),
            Some(_) => return Err(bad("the carry's field 8 is not a map".into())),
        };
        for row in rows(&m, 9)? {
            match SetDownAnswer::read(row) {
                Ok(context) => c.pending_setdowns.push(context),
                Err(e) => c.pending_unread.push(e),
            }
        }
        if let Some(v) = m.get(&11) {
            (c.turns.0, c.turns.1) = tilt::read(v).ok_or_else(|| {
                bad("the active lifts in field 11 are malformed or have an unknown version".into())
            })?;
        }
        for row in rows(&m, 10)? {
            match Reopened::read(row) {
                Ok(r) => c.opened.push(r),
                Err(e) => c.pending_unread.push(e),
            }
        }
        Ok(Some(c))
    }
}

/// The part of worldd's checkpoint carry needed to recover an ordinary
/// lift. A replay observes each committed part on the state immediately
/// before it, just as the live clock does when committing the pickup.
/// No part outside normal replay has to be read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LiftHistory(pub(super) tilt::Turns, pub(super) tilt::Notices);

impl LiftHistory {
    /// Read a checkpoint seed, including older ones without this field.
    pub fn read(seed: &[u8]) -> R<Self> {
        Ok(Carry::read(seed)?.map(|c| c.turns).unwrap_or_default())
    }

    /// Write a carry for a standalone simulation with no pending client
    /// orders. A served world keeps its other clock fields alongside it.
    pub fn seed(&self) -> Vec<u8> {
        Carry {
            turns: self.clone(),
            ..Carry::default()
        }
        .to_bytes()
    }

    /// Account for a committed part in log order.
    pub fn replay(&mut self, tree: &replica::tree::Tree, part: &Part) {
        for t in tilt::admissions(tree, &part.effects) {
            self.0.insert(t.crew, t);
        }
        tilt::advance(&mut self.0, &mut self.1, &part.effects);
    }

    /// Supply the recorded admissions before Engine::restore validates
    /// them against the live slots, memberships, bodies and last poses.
    pub fn install(&self, e: &mut Engine) {
        e.turn_origins = self.0.clone();
        e.turn_notices = self.1.clone();
    }
}

/// The newest checkpoint in `dir` that this build reads whole: its records ([`checkpoint::restore`]) and its carry
/// ([`Carry::read`]). One whose carry is refused is passed over for the one before, like one whose record is. Every
/// reader of a served world's checkpoints takes them through here, so each starts from the same one.
pub fn restore(dir: &std::path::Path) -> R<Option<checkpoint::Restored>> {
    checkpoint::restore_checked(dir, &|seed| Carry::read(seed).map(|_| ()))
}

/// The wind-down's records and the Souls' acts reduced to what its resume reads (S6): each body's last record of the
/// rule, each Soul's last act and the last thing done in what a body takes part in, in their order.
/// [`skills::wind_down::WindDown::resume`] takes a body's state from its last record and lets a later act of its Soul own
/// it, so a record or an act before those changes nothing.
pub(super) fn wind_carry(effects: &[Effect]) -> Vec<Effect> {
    let mut last: BTreeMap<(u8, Id), usize> = BTreeMap::new();
    for (i, e) in effects.iter().enumerate() {
        if let Some((body, _)) = skills::wind_down::read(e) {
            last.insert((0, body), i);
        } else if let Some((body, _)) = skills::wind_down::read_part_taken(e) {
            last.insert((2, body), i);
        } else if let Actor::Soul(soul) = e.envelope.actor {
            last.insert((1, soul), i);
        }
    }
    let mut kept: Vec<usize> = last.into_values().collect();
    kept.sort_unstable();
    kept.into_iter().map(|i| effects[i].clone()).collect()
}

/// Effects carried as values, read back as a part of `header`'s.
pub(super) fn carried_effects(
    header: &replica::effects::Header,
    values: Vec<Value>,
) -> R<Vec<Effect>> {
    let v = Value::Map(BTreeMap::from([
        (1, Value::Bytes(header.hash().to_bytes())),
        (2, Value::Array(values)),
    ]));
    let bytes = encode(&v).map_err(|e| Refusal {
        name: "encoding",
        detail: e.to_string(),
    })?;
    Ok(Part::read(&bytes)?.effects)
}

/// Keep only active order starts in original arrival order, including across checkpoint/tail overlap.
pub(super) fn remember_orders(active: &mut Vec<Effect>, effects: &[Effect]) {
    for e in effects {
        for ev in e.events.iter().flatten() {
            let Some(id) = ev.fields.get(&1) else {
                continue;
            };
            if ev.name.as_str() == "souls:order-ended" {
                active.retain(|e| {
                    !e.events
                        .iter()
                        .flatten()
                        .any(|ev| ev.fields.get(&1) == Some(id))
                });
            } else if ev.name.as_str() == "souls:order"
                && !active.iter().any(|e| {
                    e.events
                        .iter()
                        .flatten()
                        .any(|ev| ev.fields.get(&1) == Some(id))
                })
            {
                active.push(e.clone());
            }
        }
    }
}
