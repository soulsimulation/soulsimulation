//! Whose clients are away (#5378, T8 of #5269): the gateway tells the world when a Soul's client connects and when
//! its last one goes ([`PRESENCE`]), and tells it every Soul connected each time it connects to the world. The world
//! keeps, for each Soul, since when its client has been away ([`Away::since`]): a general fact of the world, read today
//! by group activities (a member away [`GONE_AFTER`] is taken out of its activities, `crate::engine::Engine::gone`).
//!
//! - **An ordinary logged input.** Each word the clock thread takes is recorded as `sim::recorder::Input::Presence`
//!   with the tick that took it, and [`Away::apply`] is the only way it changes who is away and since when, so a run fed
//!   back from its inputs gives the same result. From when the time away is counted after a start ([`Away::begins`]) is
//!   the machine's clock's to say, and no input: it is not in the log.
//! - **Unknown until told.** A world starts knowing nobody's presence, as after a restart: nothing is gone until the
//!   gateway's first whole word, which comes as it connects. A world no gateway tells (a test's, a tool's) never takes
//!   anyone out.
//! - **A gateway that goes** is taken as a whole word with nobody here: its Souls' clients cannot reach the world. Only
//!   the connection that sent the newest whole word speaks for the gateway; a word or an end on an older one (a
//!   gateway being replaced) is passed over.
//! - **Asked once.** A Soul away [`GONE_AFTER`] is given to the engine once, for its activities ([`Away::leaving`]) and for
//!   the place it keeps ([`Away::gone`]). One that is the only holder of a part is asked again by the engine when its crew
//!   changes; one refused for a passing reason (its part on its way up) is asked again after [`AGAIN`].
//! - **Awake while one is due.** A world with a Soul due here does not go to sleep (at most [`GONE_AFTER`]).
//! - **Counted while the world runs** (#10926). Since when a Soul is away is kept over a restart, but nobody can be here
//!   while the world is down or loads, nor in the ticks it owes after a stop, which it runs back to back: none of that is
//!   counted ([`Away::begins`]). What a Soul was away before the stop is counted where others wait for it: a crew lets it
//!   go on the tick it would have without the restart (#9372). For the place it keeps (a wheel, a seat, a turn, a part it
//!   holds alone) the whole of [`GONE_AFTER`] begins again where loading ended, so whoever is back within it finds
//!   themselves there, however long the world was down.

use std::collections::{BTreeMap, BTreeSet};

use replica::encode::{Value, decode, encode};
use replica::ids::{Id, Scope};
use replica::time::{MICROS_PER_SECOND, Micros};
use sim::recorder::Input;

pub use replica::activity::GONE_AFTER;

/// The key of the gateway's presence frame to the world: `{33: {1: [[grant, 1 here | 0 away], ...], 2: 1 whole | 0}}`,
/// the grant `soul-<scope hex>-<counter>` as the tokens file writes it (as `crate::answers::STATES`' rows).
pub const PRESENCE: u64 = 33;

/// How long after a Soul the engine could not free for a passing reason is asked again.
pub const AGAIN: Micros = 10 * MICROS_PER_SECOND;

/// How many Souls gone lose the place they keep in one tick at most, the longest away first: two minutes after a start
/// everybody who has not come back is due at once.
pub const EACH_TICK: usize = 4;

/// A presence frame's rows (Soul, here) and whether it is whole; `None` when `bytes` is not one. A grant that is not a
/// Soul's is passed over.
pub fn read_frame(bytes: &[u8]) -> Option<(Vec<(Id, bool)>, bool)> {
    // A map of one entry under key 33: no other frame on the gateway's connection (an intent, an ask) is.
    if !bytes.starts_with(&[0xa1, 0x18, PRESENCE as u8]) {
        return None;
    }
    let Value::Map(m) = decode(bytes).ok()?.value else {
        return None;
    };
    let Some(Value::Map(p)) = m.get(&PRESENCE) else {
        return None;
    };
    let rows = match p.get(&1) {
        Some(Value::Array(rows)) => rows
            .iter()
            .filter_map(|r| match r {
                Value::Array(r) => match r.as_slice() {
                    [Value::Bytes(g), Value::Uint(h)] => Some((soul_of(g)?, *h == 1)),
                    _ => None,
                },
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    Some((rows, matches!(p.get(&2), Some(Value::Uint(1)))))
}

/// A presence frame ([`PRESENCE`]) of `rows` (grant text, here).
pub fn frame(rows: &[(String, bool)], whole: bool) -> Vec<u8> {
    let rows = rows
        .iter()
        .map(|(g, here)| {
            Value::Array(vec![
                Value::Bytes(g.as_bytes().to_vec()),
                Value::Uint(u64::from(*here)),
            ])
        })
        .collect();
    let p = BTreeMap::from([(1, Value::Array(rows)), (2, Value::Uint(u64::from(whole)))]);
    encode(&Value::Map(BTreeMap::from([(PRESENCE, Value::Map(p))]))).unwrap_or_default()
}

/// The Soul a grant's text names, `soul-<scope hex>-<counter>`.
fn soul_of(grant: &[u8]) -> Option<Id> {
    let text = std::str::from_utf8(grant).ok()?;
    let mut parts = text.split('-');
    let (kind, scope, counter) = (parts.next()?, parts.next()?, parts.next()?);
    if kind != "soul" || parts.next().is_some() || scope.len() != 32 {
        return None;
    }
    let mut s = [0u8; 16];
    for (i, b) in s.iter_mut().enumerate() {
        *b = u8::from_str_radix(scope.get(2 * i..2 * i + 2)?, 16).ok()?;
    }
    Id::new(Scope(s), counter.parse().ok()?)
}

/// The world's word of whose clients are away.
#[derive(Debug)]
pub struct Away {
    /// How long a Soul is away before it is gone: [`GONE_AFTER`]; a test world shortens it.
    after: Micros,
    /// Whether a gateway has told the world every Soul connected since it started.
    known: bool,
    /// The gateway connection that sent the newest whole word.
    from: Option<u64>,
    /// The Souls whose clients are connected.
    here: BTreeSet<Id>,
    /// Since when each Soul known away has been away, µs of world time.
    since: BTreeMap<Id, Micros>,
    /// When each away Soul next loses the place it keeps, and the Soul.
    due: BTreeSet<(Micros, Id)>,
    /// When each away Soul that was asked to leave its place is asked again, and the Soul ([`Away::later`]).
    later: BTreeSet<(Micros, Id)>,
    /// When each away Soul next leaves its activities, and the Soul.
    leaves: BTreeSet<(Micros, Id)>,
    /// This start's first tick, and the newest tick due as it ran. None before.
    began: Option<(Micros, Micros)>,
}

impl Default for Away {
    fn default() -> Away {
        Away::after(GONE_AFTER)
    }
}

impl Away {
    /// Nobody's presence known yet; a Soul away `after` is gone.
    pub fn after(after: Micros) -> Away {
        Away {
            after,
            known: false,
            from: None,
            here: BTreeSet::new(),
            since: BTreeMap::new(),
            due: BTreeSet::new(),
            later: BTreeSet::new(),
            leaves: BTreeSet::new(),
            began: None,
        }
    }

    /// The world runs its first tick since it started, the one at `first`, `newest` the newest tick due then. The ticks a
    /// world owes, for the time it was down and the time it loaded, run back to back between the two, and nobody could be
    /// back before `newest`. Any later tick is passed over.
    pub fn begins(&mut self, first: Micros, newest: Micros) {
        if self.began.is_some() {
            return;
        }
        self.began = Some((first, newest));
        self.all_due();
    }

    /// Each Soul away is due from its since.
    fn all_due(&mut self) {
        let souls = || self.since.iter();
        let due = souls().map(|(s, t)| (self.place_until(*t), *s)).collect();
        let leaves = souls().map(|(s, t)| (self.member_until(*t), *s)).collect();
        (self.due, self.leaves) = (due, leaves);
        self.later.clear();
    }

    /// A presence frame on gateway connection `conn`: the input to record and apply at the next tick, or `None` when
    /// it is a change from a connection that no longer speaks for the gateway.
    pub fn told(&mut self, conn: u64, rows: Vec<(Id, bool)>, whole: bool) -> Option<Input> {
        if whole {
            self.from = Some(conn);
        } else if self.from != Some(conn) {
            return None;
        }
        let (here, away): (Vec<_>, Vec<_>) = rows.into_iter().partition(|(_, h)| *h);
        Some(Input::Presence {
            here: here.into_iter().map(|r| r.0).collect(),
            away: away.into_iter().map(|r| r.0).collect(),
            whole,
        })
    }

    /// Gateway connection `conn` ended: when it spoke for the gateway, a whole word with nobody here.
    pub fn ended(&mut self, conn: u64) -> Option<Input> {
        if self.from != Some(conn) {
            return None;
        }
        self.from = None;
        Some(Input::Presence {
            here: Vec::new(),
            away: Vec::new(),
            whole: true,
        })
    }

    /// A gateway's whole word as it is recorded: its `away` names each Soul it makes away, every one of `embodied` (the
    /// world's Souls) and every Soul here before that it does not name here, so the recorded word is applied, replayed
    /// and restored alike without the world's Souls. Any other word is as it was.
    pub fn resolve(&self, input: Input, embodied: impl IntoIterator<Item = Id>) -> Input {
        let Input::Presence {
            here,
            away,
            whole: true,
        } = input
        else {
            return input;
        };
        let listed: BTreeSet<Id> = here.iter().copied().collect();
        let away: BTreeSet<Id> = away
            .into_iter()
            .chain(embodied)
            .chain(self.here.iter().copied())
            .filter(|s| !listed.contains(s))
            .collect();
        Input::Presence {
            here,
            away: away.into_iter().collect(),
            whole: true,
        }
    }

    /// Takes a recorded presence word ([`Away::resolve`]) at `now`. Any other input is passed over.
    pub fn apply(&mut self, input: &Input, now: Micros) {
        let Input::Presence { here, away, whole } = input else {
            return;
        };
        if *whole {
            self.known = true;
            let now_here: BTreeSet<Id> = here.iter().copied().collect();
            self.since.retain(|s, _| !now_here.contains(s));
            for s in away {
                self.left(*s, now);
            }
            self.here = now_here;
        } else {
            for s in here {
                self.since.remove(s);
                self.here.insert(*s);
            }
            for s in away {
                self.here.remove(s);
                self.left(*s, now);
            }
        }
        self.due.retain(|(_, s)| self.since.contains_key(s));
        self.later.retain(|(_, s)| self.since.contains_key(s));
        self.leaves.retain(|(_, s)| self.since.contains_key(s));
    }

    fn left(&mut self, soul: Id, now: Micros) {
        if let std::collections::btree_map::Entry::Vacant(e) = self.since.entry(soul) {
            e.insert(now);
            self.due.insert((self.place_until(now), soul));
            self.leaves.insert((self.member_until(now), soul));
        }
    }

    /// Until when one away since `since` keeps its place: the whole time, begun again where this start's loading ended.
    fn place_until(&self, since: Micros) -> Micros {
        self.began.map_or(since, |(_, newest)| since.max(newest)) + self.after
    }

    /// Until when one away since `since` stays in its activities: the time the world runs, before this start and after it.
    fn member_until(&self, since: Micros) -> Micros {
        match self.began {
            // Its last tick before the start is the one before `first`.
            Some((first, newest)) if since < first => since + (newest - first) + self.after,
            _ => self.place_until(since),
        }
    }

    /// Since when `soul`'s client has been away, if the world knows it is.
    pub fn since(&self, soul: Id) -> Option<Micros> {
        self.since.get(&soul).copied()
    }

    /// Whether `soul`'s client has been away [`GONE_AFTER`] at `now`, as far as the world knows: the place it keeps is
    /// another's to take.
    pub fn is_gone(&self, soul: Id, now: Micros) -> bool {
        self.known
            && self
                .since(soul)
                .is_some_and(|since| now >= self.place_until(since))
    }

    /// The Souls that leave their activities by `now`, away [`GONE_AFTER`] or more, not yet given to the engine for that
    /// (or due again), with since when: every one on the tick it is due, as its crew waits for it. Nothing before the
    /// first whole word.
    pub fn leaving(&mut self, now: Micros) -> Vec<(Id, Micros)> {
        let mut out = Vec::new();
        while self.known
            && let Some(&(at, soul)) = self.leaves.first()
            && at <= now
        {
            self.leaves.pop_first();
            if let Some(&since) = self.since.get(&soul) {
                out.push((soul, since));
            }
        }
        out
    }

    /// `soul`, still away, could not be let go of its activities: asked again [`AGAIN`] after `now`, for its place too once
    /// that is another's to take.
    pub fn leaves_again(&mut self, soul: Id, now: Micros) {
        if self.since.contains_key(&soul) {
            self.leaves.insert((now + AGAIN, soul));
        }
        if self.is_gone(soul, now) {
            self.again(soul, now);
        }
    }

    /// `soul`, still away, is at a place in its activity that nobody waits for: it leaves that when it loses its place.
    pub fn leaves_with_place(&mut self, soul: Id) {
        if let Some(since) = self.since(soul) {
            self.leaves.insert((self.place_until(since), soul));
        }
    }

    /// The Souls that lose the place they keep by `now`, away [`GONE_AFTER`] or more, not yet given to the engine for that
    /// (or due again), with since when; each is taken off the due list, [`EACH_TICK`] at most, the rest at the next
    /// ticks. Nothing before the first whole word.
    pub fn gone(&mut self, now: Micros) -> Vec<(Id, Micros)> {
        if !self.known {
            return Vec::new();
        }
        while let Some(&(at, soul)) = self.later.first()
            && at <= now
        {
            self.later.pop_first();
            self.due.insert((at, soul));
        }
        let mut out = Vec::new();
        while out.len() < EACH_TICK
            && let Some(&(at, soul)) = self.due.first()
            && at <= now
        {
            self.due.pop_first();
            if let Some(&since) = self.since.get(&soul) {
                out.push((soul, since));
            }
        }
        out
    }

    /// `soul`, still away, could not be taken from its place: asked again [`AGAIN`] after `now`.
    pub fn again(&mut self, soul: Id, now: Micros) {
        if self.since.contains_key(&soul) {
            self.due.insert((now + AGAIN, soul));
        }
    }

    /// `soul`, still away, was asked to leave its place and may not be able to: asked again [`AGAIN`] after `now` while the
    /// world runs. Unlike [`Away::again`] it keeps no world awake: there may never be room for it to stand.
    pub fn later(&mut self, soul: Id, now: Micros) {
        if self.since.contains_key(&soul) {
            self.later.insert((now + AGAIN, soul));
        }
    }

    /// What a checkpoint carries of it: `{1: 1 known | 0, 2: [Soul here, ...], 3: [[Soul, since µs], ...]}`. Which
    /// gateway connection speaks is not carried (a new start has none yet).
    pub fn to_value(&self) -> Value {
        let ids = |s: &mut dyn Iterator<Item = Id>| Value::Array(s.map(|i| i.to_value()).collect());
        let since = self
            .since
            .iter()
            .map(|(s, t)| {
                Value::Array(vec![
                    s.to_value(),
                    Value::Uint(u64::try_from(*t).unwrap_or(0)),
                ])
            })
            .collect();
        Value::Map(BTreeMap::from([
            (1, Value::Uint(u64::from(self.known))),
            (2, ids(&mut self.here.iter().copied())),
            (3, Value::Array(since)),
        ]))
    }

    /// Takes back what [`Away::to_value`] carried, each Soul away due again from its since; `None` when it does not
    /// read.
    pub fn carried(&mut self, v: &Value) -> Option<()> {
        let Value::Map(m) = v else { return None };
        let list = |k| match m.get(&k) {
            Some(Value::Array(a)) => Some(a.as_slice()),
            None => Some(&[][..]),
            _ => None,
        };
        let mut here = BTreeSet::new();
        for v in list(2)? {
            here.insert(replica::effects::read_id(v).ok()?);
        }
        let mut since = BTreeMap::new();
        for r in list(3)? {
            let Value::Array(r) = r else { return None };
            let [s, Value::Uint(t)] = r.as_slice() else {
                return None;
            };
            since.insert(
                replica::effects::read_id(s).ok()?,
                Micros::try_from(*t).ok()?,
            );
        }
        self.known = matches!(m.get(&1), Some(Value::Uint(1)));
        self.here = here;
        self.since = since;
        self.all_due();
        Some(())
    }

    /// The next time a Soul is due, for a clock that sleeps between ticks (O2).
    pub fn next_due(&self) -> Option<Micros> {
        let firsts = [&self.due, &self.leaves].map(|d| d.first().map(|d| d.0));
        firsts.into_iter().flatten().min().filter(|_| self.known)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u64) -> Id {
        Id::new(Scope([7; 16]), n).expect("an id")
    }

    fn grant(s: Id) -> String {
        format!(
            "soul-{}-{}",
            replica::encode::to_hex(&s.scope().0),
            s.counter()
        )
    }

    #[test]
    fn a_frame_reads_back_its_souls_and_a_creator_is_passed_over() {
        let (a, b) = (id(1), id(2));
        let f = frame(
            &[
                (grant(a), true),
                (grant(b), false),
                ("creator-00-1".into(), true),
            ],
            true,
        );
        assert_eq!(read_frame(&f), Some((vec![(a, true), (b, false)], true)));
        assert_eq!(read_frame(&encode(&Value::Uint(3)).unwrap()), None);
    }

    #[test]
    fn i10926_a_soul_is_gone_from_two_minutes_on_until_it_is_back() {
        let s = id(1);
        let mut a = Away::default();
        let ends = |a: &Away, at: Micros| a.is_gone(s, at);
        assert!(!ends(&a, 10 * GONE_AFTER), "unknown until told");
        let word = |a: &mut Away, here: bool, whole: bool, now: Micros| {
            let told = a.told(1, vec![(s, here)], whole).expect("the gateway's");
            a.apply(&told, now);
        };
        word(&mut a, true, true, 0);
        assert!(!ends(&a, GONE_AFTER), "here");
        word(&mut a, false, false, 5);
        assert!(!ends(&a, 4 + GONE_AFTER) && ends(&a, 5 + GONE_AFTER));
        // Given to the engine once, it is gone still.
        a.gone(5 + GONE_AFTER);
        assert!(ends(&a, 5 + 2 * GONE_AFTER));
        word(&mut a, true, false, 6 + 2 * GONE_AFTER);
        assert!(!ends(&a, 5 + 4 * GONE_AFTER), "back");
    }

    #[test]
    fn t8_a_soul_away_is_gone_after_two_minutes_once_and_back_is_never_gone() {
        let (a, b, c) = (id(1), id(2), id(3));
        let mut w = Away::default();
        // Before any whole word, nothing is gone, whatever is said.
        let i = w.told(1, vec![(a, false)], false);
        assert_eq!(i, None, "a change from a connection that never spoke whole");
        let i = w.told(1, vec![(a, true)], true).expect("a whole word");
        let i = w.resolve(i, [a, b, c]);
        w.apply(&i, 0);
        assert_eq!((w.since(a), w.since(b)), (None, Some(0)));
        assert!(w.gone(GONE_AFTER - 1).is_empty());
        assert_eq!(w.gone(GONE_AFTER), vec![(b, 0), (c, 0)]);
        assert!(w.gone(GONE_AFTER).is_empty(), "given once");
        // c could not be freed: asked again.
        w.again(c, GONE_AFTER);
        assert_eq!(w.gone(GONE_AFTER + AGAIN), vec![(c, 0)]);
        // a goes at 10 s and comes back before its two minutes: never gone.
        let i = w.told(1, vec![(a, false)], false).expect("a change");
        let i = w.resolve(i, [a, b, c]);
        w.apply(&i, 10_000_000);
        let i = w.told(1, vec![(a, true)], false).expect("a change");
        let i = w.resolve(i, [a, b, c]);
        w.apply(&i, 20_000_000);
        assert!(w.gone(10_000_000 + GONE_AFTER).is_empty());
        // The connection ends: everyone away from then.
        let i = w.ended(1).expect("the gateway's");
        let i = w.resolve(i, [a, b, c]);
        w.apply(&i, 30_000_000);
        assert_eq!(w.since(a), Some(30_000_000));
        assert_eq!(w.gone(30_000_000 + GONE_AFTER), vec![(a, 30_000_000)]);
        // A replaced gateway's end is passed over.
        let i = w.told(2, vec![(a, true)], true).expect("the new gateway");
        let i = w.resolve(i, [a, b, c]);
        w.apply(&i, 40_000_000);
        assert_eq!(w.ended(1), None);
        assert_eq!(w.since(a), None);
        // What a checkpoint carries reads back whole: the same Souls here, away since the same times.
        let mut back = Away::default();
        back.carried(&w.to_value()).expect("it reads");
        assert_eq!(back.to_value(), w.to_value());
        assert_eq!((back.since(a), back.since(b)), (None, Some(0)));
    }

    /// #10926: eighty gone at once leave their activities on that tick, and lose their places over twenty, each once.
    #[test]
    fn i10926_many_gone_at_once_are_spread_over_the_ticks() {
        let mut w = Away::default();
        let all: BTreeSet<Id> = (1..=80).map(id).collect();
        let i = w.told(1, all.iter().map(|s| (*s, false)).collect(), true);
        w.apply(&i.expect("a whole word"), 0);
        assert!(w.leaving(GONE_AFTER - 1).is_empty());
        assert_eq!(w.leaving(GONE_AFTER).len(), 80, "no crew waits longer");
        assert!(w.leaving(GONE_AFTER).is_empty(), "each once");
        let mut given = BTreeSet::new();
        for tick in 0..20 {
            let now = GONE_AFTER + tick * 50_000;
            assert_eq!(w.next_due(), Some(GONE_AFTER), "the rest are due");
            let gone = w.gone(now);
            assert_eq!(gone.len(), EACH_TICK);
            given.extend(gone.into_iter().map(|g| g.0));
        }
        assert_eq!(given, all);
        assert_eq!(w.next_due(), None);
    }

    /// #10926: a world down for an hour counts none of it. Everybody away keeps their place for the whole time again from
    /// its first tick on, by the newest one due, whether they went before it stopped or are not there as it starts. Their
    /// crews let them go when they were away for that time while the world ran. Since when they are away stays.
    #[test]
    fn i10926_the_time_a_world_is_down_counts_for_nobody() {
        let (a, b) = (id(1), id(2));
        let mut before = Away::default();
        let i = before.told(1, vec![(a, false), (b, true)], true);
        before.apply(&i.expect("a whole word"), 0);
        let mut w = Away::default();
        w.carried(&before.to_value()).expect("it reads");
        let (stopped, start) = (30 * MICROS_PER_SECOND, 3_600 * MICROS_PER_SECOND);
        w.begins(stopped, start);
        w.begins(start + GONE_AFTER, start + GONE_AFTER);
        // The ticks it owes come first, back to back, and the gateway's word with one of them.
        assert!(!w.is_gone(a, start - 5) && w.gone(start - 5).is_empty());
        let i = w.told(1, vec![(a, false), (b, false)], true);
        w.apply(&i.expect("a whole word"), start - 5);
        let left = start + GONE_AFTER - stopped;
        assert!(w.leaving(left - 1).is_empty());
        assert_eq!(w.leaving(left), vec![(a, 0)], "30 s of it before the stop");
        assert!(!w.is_gone(a, start + GONE_AFTER - 1));
        assert!(w.gone(start + GONE_AFTER - 1).is_empty());
        assert!(w.leaving(start + GONE_AFTER - 1).is_empty());
        assert!(w.is_gone(a, start + GONE_AFTER));
        assert_eq!(w.leaving(start + GONE_AFTER), vec![(b, start - 5)]);
        assert_eq!(w.gone(start + GONE_AFTER), vec![(a, 0), (b, start - 5)]);
    }

    /// #9372: a world started again on the tick a Soul is due lets its crew go on without it on that tick. Its place is
    /// kept for the whole time from there, and one that holds a part alone stays at it as long.
    #[test]
    fn i10926_a_crew_waits_no_longer_for_a_restart() {
        let (a, b) = (id(1), id(2));
        let mut w = Away::default();
        let i = w.told(1, vec![(a, false), (b, false)], true);
        w.apply(&i.expect("a whole word"), 0);
        w.begins(GONE_AFTER, GONE_AFTER);
        assert_eq!(w.next_due(), Some(GONE_AFTER), "the world stays awake");
        assert_eq!(w.leaving(GONE_AFTER), vec![(a, 0), (b, 0)]);
        w.leaves_with_place(b);
        assert!(!w.is_gone(a, GONE_AFTER) && w.gone(GONE_AFTER).is_empty());
        assert!(w.leaving(2 * GONE_AFTER - 1).is_empty());
        assert_eq!(w.leaving(2 * GONE_AFTER), vec![(b, 0)]);
        assert_eq!(w.gone(2 * GONE_AFTER), vec![(a, 0), (b, 0)]);
        assert_eq!(w.next_due(), None);
    }

    /// #12211: one asked to leave its place is asked again each [`AGAIN`] while it is away, which keeps no world awake,
    /// and no more once it is back.
    #[test]
    fn i12211_one_who_may_not_get_up_is_asked_again_and_keeps_no_world_awake() {
        let a = id(1);
        let mut w = Away::default();
        let i = w.told(1, vec![(a, false)], true);
        w.apply(&i.expect("a whole word"), 0);
        let mut at = GONE_AFTER;
        for _ in 0..3 {
            w.leaving(at);
            assert_eq!(w.gone(at), vec![(a, 0)]);
            w.later(a, at);
            assert!(w.gone(at + AGAIN - 1).is_empty(), "not every tick");
            assert_eq!(w.next_due(), None, "the world may sleep");
            at += AGAIN;
        }
        let i = w.told(1, vec![(a, true)], false).expect("the gateway's");
        w.apply(&i, at - 1);
        assert!(w.gone(at).is_empty(), "back");
        w.later(a, at);
        assert!(w.gone(at + AGAIN).is_empty());
    }
}
