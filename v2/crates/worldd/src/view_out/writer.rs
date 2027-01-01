//! The world's own view on disk: [`Writer`], what it wrote, and why a view is held back.

use super::*;

/// What a writer has written.
#[derive(Clone, Debug, Default)]
pub struct Written {
    pub parts: u64,
    pub entries: u64,
    /// Each part's file size, in number order.
    pub bytes: Vec<u64>,
}

/// One key's stream writer.
pub struct Writer {
    pub(super) dir: PathBuf,
    pub(super) header: Header,
    pub(super) copy: Replica,
    pub(super) anchor: (Micros, u64),
    pub(super) quiet_until: Option<Micros>,
    pub(super) window: Option<i64>,
    pub(super) pending: Vec<Value>,
    /// The open stretch's declared gaps (rule 7), and the sequence the view's next record would have with none.
    pub(super) gaps: Vec<(u64, u64)>,
    pub(super) expect: u64,
    /// A carried record waiting for its arrive, and the open stretch's carried records (rule 9).
    lead: Option<(u64, Value)>,
    pub(super) carried: Vec<Value>,
    pub(super) last_to: Option<Micros>,
    pub(super) written: Written,
    /// K16's store, for the text file beside each part of a public view (rule 10).
    pub(super) text: Option<Arc<Store>>,
    pub(super) public: bool,
    /// A resumed stream observes the supplied real clock through its recorded mappings.
    mapped_clock: bool,
    /// Observer-only provenance from a canonically validated durable head, when the checkpoint precedes it.
    pub(super) clock_seed: Option<Mapping>,
}

impl Writer {
    /// A writer of `key`'s stream under `root`: writes the bundle's header once and an empty pointer. `anchor` is a
    /// world time and the wall time, in ms since the Unix epoch, it fell at (rule 5).
    pub fn create(root: &Path, header: &Header, key: &Key, anchor: (Micros, u64)) -> R<Writer> {
        // The header first, then the stream's folder: a writer killed between the two leaves no folder without its
        // header (rule 4).
        let hp = root.join(stream::header_path(header));
        if let Some(parent) = hp.parent() {
            fs::create_dir_all(parent).map_err(io)?;
        }
        if !hp.exists() {
            write_whole(&hp, header.stored())?;
        }
        let dir = root.join(stream::dir(header, key));
        fs::create_dir_all(&dir).map_err(io)?;
        let w = Writer {
            dir,
            header: header.clone(),
            copy: Replica::start(header.stored())?,
            anchor,
            quiet_until: None,
            window: None,
            pending: Vec::new(),
            gaps: Vec::new(),
            expect: 0,
            lead: None,
            carried: Vec::new(),
            last_to: None,
            written: Written::default(),
            text: None,
            public: key.audience == Audience::Everyone,
            mapped_clock: false,
            clock_seed: None,
        };
        w.pointer()?;
        Ok(w)
    }

    /// A writer of `key`'s stream for a world whose log continues from `state` (a fork's state after the head of its
    /// log), and its part 0, which holds that state (rule 8). The records it is handed next start at `state.next`.
    pub fn fork(
        root: &Path,
        header: &Header,
        key: &Key,
        anchor: (Micros, u64),
        state: &State,
    ) -> R<Writer> {
        Writer::fork_with_text(root, header, key, anchor, state, None)
    }

    /// As [`Writer::fork`], with K16's store from part 0 on (rule 10): a state's references get their words too.
    pub fn fork_with_text(
        root: &Path,
        header: &Header,
        key: &Key,
        anchor: (Micros, u64),
        state: &State,
        text: Option<Arc<Store>>,
    ) -> R<Writer> {
        Self::seed(root, header, key, anchor, state, text, Start::Fork)
    }

    /// A checkpoint continuation, including recorded motion. `anchor`'s first value is real time; the public
    /// stream's anchor and subsequent idle observations are mapped into world time by the recorded timeline.
    /// Unlike a new fork, this represents an existing body's exact canonical hand-off, not a new movement.
    pub fn resume(
        root: &Path,
        header: &Header,
        key: &Key,
        anchor: (Micros, u64),
        state: &State,
    ) -> R<Writer> {
        Self::seed(root, header, key, anchor, state, None, Start::Resume(None))
    }

    /// As [`Writer::resume`], when the authoritative checkpoint precedes its first mapping. The caller has
    /// canonically applied the durable post-base part containing `mapping`; it seeds the observer only, never the
    /// replica state. That part must still be replayed once at its original physical/effect position.
    pub fn resume_with_mapping(
        root: &Path,
        header: &Header,
        key: &Key,
        anchor: (Micros, u64),
        state: &State,
        mapping: Mapping,
    ) -> R<Writer> {
        Self::seed(
            root,
            header,
            key,
            anchor,
            state,
            None,
            Start::Resume(Some(mapping)),
        )
    }

    pub(super) fn seed(
        root: &Path,
        header: &Header,
        key: &Key,
        anchor: (Micros, u64),
        state: &State,
        text: Option<Arc<Store>>,
        start: Start,
    ) -> R<Writer> {
        let (resume, clock_seed) = match start {
            Start::Fork => (false, None),
            Start::Resume(mapping) => (true, mapping),
        };
        if key.node != state.root {
            return Err(fault(
                "stream-start-node",
                "a fork's stream starts at the zone's root",
            ));
        }
        let top = state
            .nodes
            .get(&state.root)
            .ok_or_else(|| fault("stream-start-root", "the state has no root"))?;
        if !top.kind.as_str().starts_with("souls:place@") {
            return Err(fault("stream-start-root", "the root is not a souls:place"));
        }
        // The view's nodes, parents first.
        let mut viewed: Vec<(usize, Id, &NodeState)> = state
            .nodes
            .iter()
            .filter(|(id, n)| **id != state.root && n.audience == key.audience)
            .filter_map(|(id, n)| depth(state, *id).map(|d| (d, *id, n)))
            .collect();
        viewed.sort_by_key(|(d, id, _)| (*d, *id));
        if !resume && viewed.iter().any(|(_, _, n)| n.motion.is_some()) {
            return Err(fault(
                "stream-start-moving",
                "a node of the view is in motion",
            ));
        }
        if resume && (!state.in_flight.is_empty() || !state.arrived.is_empty()) {
            return Err(fault(
                "stream-start-transfer",
                "a checkpoint with transfer state needs a canonical transfer seed",
            ));
        }
        let header = with_kinds(header, &top.kind, viewed.iter().map(|(_, _, n)| &n.kind))?;

        let mut at = state
            .time
            .iter()
            .rev()
            .find_map(|t| match t {
                TimeEffect::Mapping(m) => Some(m.world_us),
                _ => None,
            })
            .unwrap_or(0);
        let everyone = key.audience == Audience::Everyone;
        let mut changes = Vec::new();
        let mut motions = Vec::new();
        if everyone {
            for (f, v) in top.fields.iter() {
                changes.push(Change::Set {
                    node: state.root,
                    field: *f,
                    to: v.clone(),
                    by: None,
                });
            }
        }
        for (_, id, n) in &viewed {
            let mut frame = vec![n.parent.unwrap_or(state.root).to_value()];
            frame.extend(n.slot.map(Value::Uint));
            let Some(Value::Map(mut place)) = n.place.clone() else {
                return Err(fault("stream-start-place", "a node with no place"));
            };
            place.insert(1, Value::Array(frame));
            let pose = Pose::from_value(&Value::Map(place))
                .map_err(|e| fault("stream-start-place", e.name()))?;
            if let Some(Value::Map(m)) = &n.motion {
                if m.len() != 4 || !(1..=4).all(|k| m.contains_key(&k)) {
                    return Err(fault(
                        "stream-start-motion",
                        "a recorded motion has four fields",
                    ));
                }
                let handoff = Value::Map(
                    [
                        (1, id.to_value()),
                        (2, m[&1].clone()),
                        (3, m[&4].clone()),
                        (4, m[&4].clone()),
                        (5, pose.to_value()),
                        (6, m[&2].clone()),
                        (7, m[&3].clone()),
                    ]
                    .into(),
                );
                let handoff = HandOff::from_value(&handoff)
                    .map_err(|e| fault("stream-start-motion", e.name()))?;
                at = at.max(handoff.at);
                motions.push(Change::Motion(handoff));
            } else if n.motion.is_some() {
                return Err(fault("stream-start-motion", "a recorded motion is a map"));
            }
            changes.push(Change::Create {
                node: *id,
                kind: n.kind.clone(),
                pose,
                audience: n.audience,
                fields: BTreeMap::clone(&n.fields),
            });
        }
        changes.extend(motions);
        let made =
            |e: &Id| viewed.iter().any(|(_, id, _)| id == e) || (everyone && *e == state.root);
        for (id, l) in &state.links {
            let owning = l.ends[usize::from(l.owner == End::Second)];
            if l.audience == key.audience && made(&owning) {
                changes.push(Change::Link {
                    link: *id,
                    ty: l.ty.clone(),
                    ends: l.ends,
                    owner: l.owner,
                    audience: l.audience,
                });
            }
        }
        let mut seed: Vec<(Id, Audience, Body)> = Vec::new();
        if !changes.is_empty() {
            let recs = changes.into_iter().map(|change| ChangeRec {
                change,
                rest: Rest::new(),
            });
            seed.push((state.root, key.audience, Body::Changes(recs.collect())));
        }
        if everyone && !state.time.is_empty() {
            seed.push((
                state.root,
                Audience::Everyone,
                Body::Time(state.time.clone()),
            ));
        }
        let mut timers: std::collections::BTreeMap<Id, Vec<TimerRec>> = Default::default();
        for (timer, t) in &state.timers {
            if made(&t.node) {
                timers.entry(t.node).or_default().push(TimerRec::Set {
                    timer: *timer,
                    due: t.due,
                    name: t.name.clone(),
                });
            }
        }
        for (node, list) in timers {
            let audience = state.nodes.get(&node).map_or(key.audience, |n| n.audience);
            seed.push((node, audience, Body::Timers(list)));
        }

        let k = u64::try_from(seed.len()).unwrap_or(u64::MAX);
        let first = state.next.checked_sub(k).ok_or_else(|| {
            fault(
                "stream-start-short",
                format!("{k} entries of state below sequence {}", state.next),
            )
        })?;
        // Validate every projected pose and motion, and the mapped anchor, before publishing any output.
        let anchor = if resume {
            (mapped_now(&state.time, clock_seed, anchor.0)?, anchor.1)
        } else {
            anchor
        };
        let mut w = Writer::create(root, &header, key, anchor)?;
        w.text = text;
        w.mapped_clock = resume;
        w.clock_seed = clock_seed;
        if seed.is_empty() {
            // The root alone: the first part declares the sequences before the fork (rule 7).
            return Ok(w);
        }
        let records = seed
            .into_iter()
            .zip(first..)
            .map(|((node, audience, body), sequence)| {
                Effect {
                    envelope: Envelope {
                        sequence,
                        at,
                        cause: Cause::World,
                        actor: Actor::World,
                        audience,
                        node,
                    },
                    body,
                    events: None,
                    rest: Rest::new(),
                }
                .to_value()
            })
            .collect();
        let gaps = if first > 0 {
            vec![(0, first)]
        } else {
            Vec::new()
        };
        w.write(
            at.div_euclid(stream::PERIOD_US),
            records,
            gaps,
            Vec::new(),
            true,
        )?;
        w.expect = state.next;
        Ok(w)
    }

    /// The stream's directory.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn written(&self) -> &Written {
        &self.written
    }

    /// Takes one frame of the tier's key (R3 rule 5) and writes every stretch it closes.
    pub fn frame(&mut self, bytes: &[u8]) -> R<()> {
        let v = decode(bytes)
            .map_err(|e| fault("encoding", e.to_string()))?
            .value;
        let Value::Map(mut m) = v else {
            return Err(fault("stream-frame", "a frame is a map"));
        };
        let Some(Value::Array(records)) = m.remove(&8) else {
            return Err(fault("stream-frame", "a frame has no records"));
        };
        for r in records {
            let Value::Map(rm) = &r else {
                return Err(fault("stream-frame", "a record is a map"));
            };
            if let Some(c) = Carried::read(&r)? {
                if c.pose.is_none() {
                    return Err(fault(
                        "stream-carried",
                        "a carried subtree (an arrival) does not name where it lands (a views revision 1 record)",
                    ));
                }
                if self.lead.is_some() {
                    return Err(fault(
                        "stream-carried",
                        "a carried subtree lands only with its arrive",
                    ));
                }
                self.lead = Some((c.sequence, r));
                continue;
            }
            let at = match rm.get(&2) {
                Some(Value::Uint(u)) => i64::try_from(*u).unwrap_or(i64::MAX),
                Some(Value::Nint(n)) => -1 - i64::try_from(*n).unwrap_or(i64::MAX - 1),
                _ => return Err(fault("stream-frame", "a record has no world time")),
            };
            let Some(Value::Uint(seq)) = rm.get(&1) else {
                return Err(fault("stream-frame", "a record has no sequence"));
            };
            let seq = *seq;
            if seq < self.expect {
                return Err(fault(
                    "stream-frame",
                    format!("record {seq} after {}", self.expect - 1),
                ));
            }
            let w = at.div_euclid(stream::PERIOD_US);
            if self.window.is_some_and(|x| x != w) {
                self.cut()?;
            }
            self.window = Some(w);
            if seq > self.expect {
                // The view skipped these (rule 7): said in the part, never left for the reader to guess.
                self.gaps.push((self.expect, seq - self.expect));
            }
            self.expect = seq + 1;
            if let Some((s, c)) = self.lead.take() {
                if s != seq {
                    return Err(fault(
                        "stream-carried",
                        format!(
                            "the subtree carried in at {s} has no arrive (record {seq} came next)"
                        ),
                    ));
                }
                // Into the part that holds its arrive (rule 9).
                self.carried.push(c);
            }
            self.pending.push(r);
        }
        Ok(())
    }

    /// Writes the open stretch, if any.
    pub fn flush(&mut self) -> R<()> {
        if let Some((s, _)) = self.lead {
            return Err(fault(
                "stream-carried",
                format!("the subtree carried in at {s} has no arrive"),
            ));
        }
        self.cut()
    }

    /// Says in the pointer that the world is still until `until` (world time); it writes nothing until then.
    pub fn quiet(&mut self, until: Option<Micros>) -> R<()> {
        self.quiet_until = until;
        self.pointer()
    }

    /// Told the world's time `now` (rule 11): writes the open stretch once its time and [`SETTLE_US`] have passed, and,
    /// with nothing open, marks the pointer quiet up to `now - SETTLE_US` every [`QUIET_EVERY_US`].
    pub fn idle(&mut self, now: Micros) -> R<()> {
        if self.lead.is_some() {
            // A carried subtree waits for its arrive, which belongs to the open stretch or a later one.
            return Ok(());
        }
        let settled = now.saturating_sub(SETTLE_US);
        if let Some(w) = self.window {
            if (w + 1) * stream::PERIOD_US > settled {
                return Ok(());
            }
            self.cut()?;
        }
        let due = match (self.quiet_until, self.last_to) {
            (Some(q), _) => settled >= q.saturating_add(QUIET_EVERY_US),
            (None, Some(to)) => settled > to,
            (None, None) => true,
        };
        if due {
            self.quiet(Some(settled))
        } else {
            Ok(())
        }
    }

    /// Includes mappings already accepted by the tier but not yet cut into a published part. A slowdown in the
    /// pending stretch must govern that stretch's settlement; the old published mapping cannot advance quiet time.
    fn observed_now(&self, real: Micros) -> R<Micros> {
        let mut mapping = mapping_at(self.copy.tree().time(), real)
            .or_else(|| self.clock_seed.filter(|m| m.real_us <= real));
        for value in &self.pending {
            if let Value::Map(record) = value
                && let Some(Value::Array(effects)) = record.get(&10)
            {
                for value in effects {
                    let effect = TimeEffect::from_value(value)
                        .map_err(|e| fault("stream-clock", e.name()))?;
                    if effect.to_value() != *value {
                        return Err(fault("stream-clock", "a noncanonical time effect"));
                    }
                    if let TimeEffect::Mapping(m) = effect
                        && m.real_us <= real
                    {
                        mapping = Some(m);
                    }
                }
            }
        }
        mapping
            .ok_or_else(|| fault("stream-clock", "no mapping at the observed real time"))?
            .world_at(real)
            .map_err(|e| fault("stream-clock", e.name()))
    }

    pub(super) fn idle_observed(&mut self, now: Micros) -> R<()> {
        if !self.mapped_clock {
            return self.idle(now);
        }
        if self.lead.is_some() {
            return Ok(());
        }
        let settled = self.observed_now(now)?.saturating_sub(SETTLE_US);
        if let Some(window) = self.window {
            if (window + 1) * stream::PERIOD_US > settled {
                return Ok(());
            }
            self.cut()?;
        }
        // cut() validates and applies the pending mapping; observe again before any quiet publication.
        self.idle(self.observed_now(now)?)
    }

    pub(super) fn pointer(&self) -> R<()> {
        let p = Pointer {
            newest: self.written.parts.checked_sub(1),
            period: stream::PERIOD_US,
            header: self.header.hash().to_bytes(),
            newest_to: self.last_to,
            anchor_world: self.anchor.0,
            anchor_wall_ms: self.anchor.1,
            quiet_until: self.quiet_until,
        };
        write_whole(&self.dir.join(POINTER), &p.to_bytes()?)
    }

    pub(super) fn cut(&mut self) -> R<()> {
        let Some(w) = self.window.take() else {
            return Ok(());
        };
        let records = std::mem::take(&mut self.pending);
        let gaps = std::mem::take(&mut self.gaps);
        let carried = std::mem::take(&mut self.carried);
        if records.is_empty() {
            return Ok(());
        }
        self.write(w, records, gaps, carried, false)
    }

    /// Writes one part of `records` in world-time window `w`, with the carried records its arrives land (rule 9),
    /// carrying the state hash when due or when `hashed`.
    pub(super) fn write(
        &mut self,
        w: i64,
        records: Vec<Value>,
        gaps: Vec<(u64, u64)>,
        carried: Vec<Value>,
        hashed: bool,
    ) -> R<()> {
        let first = match records.first() {
            Some(Value::Map(m)) => match m.get(&1) {
                Some(Value::Uint(s)) => *s,
                _ => return Err(fault("stream-frame", "a record has no sequence")),
            },
            _ => return Err(fault("stream-frame", "a record is a map")),
        };
        let entries = u64::try_from(records.len()).unwrap_or(u64::MAX);
        let text = match (&self.text, self.public) {
            (Some(store), true) => {
                let refs = replica::audience::references(&Value::Array(records.clone()));
                let words: Vec<Value> = refs
                    .into_iter()
                    .filter_map(|r| {
                        let w = store.read(r, &[]).ok()?;
                        Some(Value::Array(vec![r.to_value(), Value::Bytes(w)]))
                    })
                    .collect();
                Some(words)
            }
            _ => None,
        };
        let raw = encode(&Value::Map(
            [
                (1, Value::Bytes(self.header.hash().to_bytes())),
                (2, Value::Array(records)),
            ]
            .into(),
        ))
        .map_err(|e| fault("encoding", e.to_string()))?;
        let (from, to) = (w * stream::PERIOD_US, (w + 1) * stream::PERIOD_US);
        let mut sp = StreamPart {
            number: self.written.parts,
            from,
            to,
            first,
            entries,
            part: raw,
            hash: None,
            gaps,
            carried,
        };
        // Decoded once, and applied to the view's copy, before it is published (rule 2).
        let part = Part::read(&sp.part)?;
        self.copy
            .apply_view(&part, &sp.gaps, &sp.flights(&self.header)?)?;
        let number = sp.number;
        if hashed || (number + 1).is_multiple_of(HASH_EVERY) {
            sp.hash = Some(replica::hash::state_hash(self.copy.tree())?.to_bytes());
        }
        let bytes = sp.to_bytes()?;
        if let Some(words) = text {
            let b = encode(&Value::Array(words)).map_err(|e| fault("encoding", e.to_string()))?;
            write_whole(&self.dir.join(format!("{number}.text")), &b)?;
        }
        write_whole(&self.dir.join(number.to_string()), &bytes)?;
        self.written.parts += 1;
        self.written.entries += entries;
        self.written
            .bytes
            .push(u64::try_from(bytes.len()).unwrap_or(u64::MAX));
        self.last_to = Some(to);
        self.quiet_until = None;
        self.pointer()
    }
}

/// How long, in world time, the public pointer may stand still before the world says what holds it (#9104).
pub const HELD_SAY_US: Micros = 10_000_000;

/// Why a still world's public pointer does not move on (#9104), as [`PublicWriter::quiet_now`] finds it: each but the
/// last clears with time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hold {
    /// A half second is open, its records or chunks not yet in a part.
    Open,
    /// The world has not handed past the last quiet time (`reached`, #6893), so the next is not due.
    NotHanded,
    /// The part writer has a step waiting or at hand (#8092).
    Writing,
    /// The published state is not the world's public state, with nothing open or waiting: no record will make them
    /// one, so the pointer stays where it is until the next part.
    Differs,
}

impl Hold {
    pub fn name(self) -> &'static str {
        match self {
            Hold::Open => "stream-open",
            Hold::NotHanded => "stream-not-handed",
            Hold::Writing => "stream-writing",
            Hold::Differs => "stream-still-differs",
        }
    }
}

/// Since when, in world time, the public pointer has stood still, at which part count, and the reasons already said
/// (#9104).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeldBack {
    pub(super) since: Option<(Micros, u64)>,
    pub(super) said: std::collections::BTreeSet<Hold>,
}

impl HeldBack {
    /// The pointer moved on (a quiet pointer written): nothing holds it.
    pub fn moved(&mut self) {
        *self = HeldBack::default();
    }

    /// Held by `why` at world time `now`, `parts` published: the words to say when it has stood still for
    /// [`HELD_SAY_US`], each reason once until it moves on. A new part is a move.
    pub fn held(&mut self, why: Hold, now: Micros, parts: u64) -> Option<String> {
        if self.since.is_some_and(|(_, p)| p != parts) {
            self.moved();
        }
        let (since, _) = *self.since.get_or_insert((now, parts));
        if now.saturating_sub(since) < HELD_SAY_US || !self.said.insert(why) {
            return None;
        }
        Some(format!(
            "worldd: the public stream is held back: {} for {} ms of world time, {parts} parts published",
            why.name(),
            now.saturating_sub(since) / 1000
        ))
    }
}

fn mapping_at(time: &[TimeEffect], real: Micros) -> Option<Mapping> {
    time.iter().rev().find_map(|t| match t {
        TimeEffect::Mapping(m) if m.real_us <= real => Some(*m),
        _ => None,
    })
}

pub(super) fn mapped_now(time: &[TimeEffect], seed: Option<Mapping>, real: Micros) -> R<Micros> {
    let mapping = mapping_at(time, real)
        .or_else(|| seed.filter(|m| m.real_us <= real))
        .ok_or_else(|| fault("stream-clock", "no mapping at the observed real time"))?;
    mapping
        .world_at(real)
        .map_err(|e| fault("stream-clock", e.name()))
}

/// How far `id` is below the root, or none when it is not in the state's tree.
fn depth(state: &State, id: Id) -> Option<usize> {
    let mut at = id;
    for d in 0..=state.nodes.len() {
        if at == state.root {
            return Some(d);
        }
        at = state.nodes.get(&at)?.parent?;
    }
    None
}

/// `h` with `root` as its first kind and every kind in `used` listed (rule 8); `h` itself when it already is so.
fn with_kinds<'a>(h: &Header, root: &Name, used: impl Iterator<Item = &'a Name>) -> R<Header> {
    let mut missing: Vec<&Name> = Vec::new();
    for k in used {
        if !h.kinds.contains(k) && !missing.contains(&k) && k != root {
            missing.push(k);
        }
    }
    let first = h
        .kinds
        .iter()
        .find(|k| k.as_str().starts_with("souls:place@"));
    if first == Some(root) && missing.is_empty() {
        return Ok(h.clone());
    }
    let kinds = std::iter::once(root)
        .chain(h.kinds.iter().filter(|k| *k != root))
        .chain(missing)
        .map(|k| Value::Text(k.clone()))
        .collect();
    let Value::Map(mut m) = h.to_value() else {
        return Err(fault("encoding", "a header is a map"));
    };
    m.insert(6, Value::Array(kinds));
    Header::read(&encode(&Value::Map(m)).map_err(|e| fault("encoding", e.to_string()))?)
}

/// Follows `sub`, writing each frame, on its own thread, until `stop` is set and the queue is empty; then writes the
/// open stretch and gives the writer back. A snapshot delivery ends it with `stream-gap` (rule 6). `now` is the world's
/// clock, read only to tell the writer the world's time (rule 11), never by the writer itself (rule 5).
pub fn follow(
    mut writer: Writer,
    sub: Subscriber,
    stop: Arc<AtomicBool>,
    mut now: impl FnMut() -> Micros + Send + 'static,
) -> JoinHandle<R<Writer>> {
    std::thread::spawn(move || {
        loop {
            match sub.recv_timeout(Duration::from_millis(20)) {
                Some(Delivery::Frame { bytes, .. }) => writer.frame(&bytes)?,
                Some(Delivery::Snapshot { .. }) => {
                    return Err(fault(
                        "stream-gap",
                        "the writer fell behind the tier and was handed a snapshot",
                    ));
                }
                // A view's subscriber is never sent the index (E1).
                Some(Delivery::Index { .. }) => {}
                None if stop.load(Ordering::Relaxed) => break,
                None => {}
            }
            writer.idle_observed(now())?;
        }
        writer.flush()?;
        Ok(writer)
    })
}
