//! The history as a file beside the world keeps it, so that a start goes on with it: what an edit overwrote is in no log
//! entry and in no checkpoint, for a removal is logged by its node alone.
//!
//! - **Beside the world, never in it.** The bytes are a copy for the next start. Nothing else reads them, no entry, hash
//!   or checkpoint holds them, and a build that knows nothing of them opens the world as before. Without them, or with
//!   bytes that do not read whole, of another form ([`FORM`]) or of another world, a start has no history, as it had.
//! - **Bound.** The newest edits that stand, without a gap, and then the newest undone ones, as far as [`FILED_MOST`]
//!   bytes go.
//! - **What it can't say is for the caller:** [`Filed::version`] and [`Filed::taken`] tell where the world was, so one that
//!   went on without writing them is found out.
//!
//! A record is the array of its fields in the order written here, encoded by itself as bytes, so no record adds to the
//! depth of the one it is in.

use super::left::{At, Fact, Kept, Left, Reads, Stays, Under, Went, Why};
use super::{Batch, Beside, History, Sky, Step, Told, Turned, Write};
use crate::edit::safety::Stood;
use replica::edit::kept::{State, Thing};
use replica::effects::{Actor, Body, Cause, ChangeRec, Effect, Envelope, Rest, TimerRec};
use replica::encode::{Name, Value, decode, encode};
use replica::ids::{Hash, Id, Purpose, Scope};
use replica::pose::{Frame, Pose, Support, Vec3};
use replica::time::Micros;
use replica::tree::Place;
use replica::world_model::Audience;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The most bytes of edits a file holds: an eighth of what a running world keeps ([`super::KEPT_MOST`]).
pub const FILED_MOST: usize = 8 << 20;

/// The form of the records below. Another number is another form: its bytes are left alone.
const FORM: u64 = 1;

/// A history to be written, taken on the clock: the edits are shared, not copied.
pub struct Snapshot {
    done: Vec<Arc<Batch>>,
    undone: Vec<Arc<Batch>>,
    since: Vec<(Id, (Fact, Actor))>,
    beside: Beside,
    nothing: u64,
    made: u64,
    earlier: BTreeSet<Id>,
}

/// A history read back.
pub struct Filed {
    /// The zone it is of, and its version when the history was taken.
    pub zone: Id,
    pub version: u64,
    /// The last act of each creator that the history holds.
    pub taken: BTreeMap<Id, u64>,
    all: Snapshot,
}

impl History {
    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            done: self.done.iter().cloned().collect(),
            undone: self.undone.clone(),
            since: self.since.facts().collect(),
            beside: self.beside.clone(),
            nothing: self.nothing,
            made: self.made,
            earlier: self.earlier.clone(),
        }
    }

    /// This history, that of a start, going on with what an earlier run `filed`.
    pub fn going_on(mut self, filed: Filed) -> History {
        let all = filed.all;
        for b in all.done.iter().chain(&all.undone) {
            self.since.watch(b.told_of());
            self.kept += b.kept;
        }
        self.since.know(all.since);
        self.beside = all.beside;
        self.beside.retain(|(id, _), _| self.since.names(*id));
        (self.nothing, self.made) = (all.nothing, all.made);
        // Who edited before what it holds, not before this start.
        self.earlier = all.earlier;
        (self.done, self.undone) = (all.done.into(), all.undone);
        self
    }
}

impl Snapshot {
    /// The bytes of a file, with at most `most` of edits ([`FILED_MOST`]).
    pub fn bytes(&self, zone: Id, version: u64, taken: &BTreeMap<Id, u64>, most: usize) -> Vec<u8> {
        let mut left = most;
        let mut newest = |all: &[Arc<Batch>]| {
            let mut out = Vec::new();
            for b in all.iter().rev() {
                let v = b.put();
                let size = match &v {
                    Value::Bytes(b) => b.len(),
                    _ => 0,
                };
                // An older one is never kept without the newer: an undo that names none would reach past it.
                if size > left {
                    left = 0;
                    break;
                }
                left -= size;
                out.push(v);
            }
            out.reverse();
            Value::Array(out)
        };
        let (done, undone) = (newest(&self.done), newest(&self.undone));
        let body = Value::Array(vec![
            Value::Uint(FORM),
            zone.put(),
            version.put(),
            taken.put(),
            self.nothing.put(),
            self.made.put(),
            self.earlier.put(),
            self.since.put(),
            self.beside.put(),
            done,
            undone,
        ]);
        let body = encode(&body).unwrap_or_default();
        let mut out = Hash::of(Purpose::StatePrivate, &body).digest().to_vec();
        out.extend(body);
        out
    }
}

impl Filed {
    /// What [`Snapshot::bytes`] wrote; none of bytes cut short or changed, or of another form.
    pub fn read(bytes: &[u8]) -> Option<Filed> {
        let (hash, body) = bytes.split_at_checked(32)?;
        if Hash::of(Purpose::StatePrivate, body).digest() != hash {
            return None;
        }
        let Value::Array(all) = decode(body).ok()?.value else {
            return None;
        };
        let mut all = all.into_iter();
        if all.next()? != Value::Uint(FORM) {
            return None;
        }
        Some(Filed {
            zone: next(&mut all)?,
            version: next(&mut all)?,
            taken: next(&mut all)?,
            all: {
                let (nothing, made) = (next(&mut all)?, next(&mut all)?);
                let earlier = next(&mut all)?;
                let (since, beside) = (next(&mut all)?, next(&mut all)?);
                Snapshot {
                    nothing,
                    made,
                    earlier,
                    since,
                    beside,
                    done: next(&mut all)?,
                    undone: next(&mut all)?,
                }
            },
        })
    }
}

/// A value as the file has it. What does not read back is none, and the whole file with it.
trait Keep: Sized {
    fn put(&self) -> Value;
    fn get(v: Value) -> Option<Self>;
}

fn next<T: Keep>(all: &mut impl Iterator<Item = Value>) -> Option<T> {
    T::get(all.next()?)
}

fn sealed(v: &Value) -> Value {
    Value::Bytes(encode(v).unwrap_or_default())
}

fn opened(v: Value) -> Option<Value> {
    match v {
        Value::Bytes(b) => Some(decode(&b).ok()?.value),
        _ => None,
    }
}

fn items(v: Value) -> Option<std::vec::IntoIter<Value>> {
    match v {
        Value::Array(all) => Some(all.into_iter()),
        _ => None,
    }
}

/// Records, each the array of the fields named.
macro_rules! records {
    ($($of:ident { $($field:ident),* $(,)? })*) => {$(
        impl Keep for $of {
            fn put(&self) -> Value {
                sealed(&Value::Array(vec![$(self.$field.put()),*]))
            }
            fn get(v: Value) -> Option<$of> {
                let mut all = items(opened(v)?)?;
                Some($of { $($field: next(&mut all)?),* })
            }
        }
    )*};
}

records! {
    Batch {
        first, side, made, left, sky, inverse, never, turned_never, joined, stopped, timers, rows, turned, sky_stays,
        weather_stays, unshown, stood, put_beside, step, told, kept,
    }
    Turned { kept, timers, sky_stays, weather_stays }
    Sky { which, before, after }
    Told { at, things, more, state, turned, by, turned_by, size }
    Step { build, name }
    Kept { writes, left, within }
    Left { reads, kind, within, under, on, with }
    At { parent, slot, place, moving }
    Went { row, at }
    Stays { thing, kind, fact, why }
}

/// Plain values: how each is put, and read.
macro_rules! plain {
    ($($of:ty: |$this:ident| $put:expr, |$v:ident| $get:expr;)*) => {$(
        impl Keep for $of {
            fn put(&self) -> Value {
                let $this = self;
                $put
            }
            fn get($v: Value) -> Option<$of> {
                $get
            }
        }
    )*};
}

plain! {
    u64: |n| Value::Uint(*n), |v| match v { Value::Uint(n) => Some(n), _ => None };
    usize: |n| Value::Uint(*n as u64), |v| usize::try_from(u64::get(v)?).ok();
    bool: |b| Value::Uint(u64::from(*b)), |v| Some(u64::get(v)? == 1);
    Micros: |n| Value::Bytes(n.to_be_bytes().to_vec()), |v| match v {
        Value::Bytes(b) => Some(Micros::from_be_bytes(b.try_into().ok()?)),
        _ => None,
    };
    String: |s| Value::Bytes(s.clone().into_bytes()), |v| match v {
        Value::Bytes(b) => String::from_utf8(b).ok(),
        _ => None,
    };
    Name: |n| Value::Text(n.clone()), |v| match v { Value::Text(n) => Some(n), _ => None };
    Value: |v| sealed(v), |v| opened(v);
    Id: |id| id.to_value(), |v| replica::effects::read_id(&v).ok();
    Hash: |h| Value::Bytes(h.to_bytes()), |v| match v { Value::Bytes(b) => Hash::from_bytes(&b), _ => None };
    Vec3: |at| vec![at.x, at.y, at.z].put(), |v| {
        let mut all = items(v)?;
        Some(Vec3::new(next(&mut all)?, next(&mut all)?, next(&mut all)?))
    };
    Pose: |p| sealed(&p.to_value()), |v| Pose::from_value(&opened(v)?).ok();
    // A place is a pose in no frame that matters: its thing is beside it. Only what a slot holds has a slot there.
    Place: |p| Pose {
        frame: Frame { node: nobody(), slot: (p.support == Support::Slot).then_some(0) },
        position: p.position,
        orientation: p.orientation,
        support: p.support,
    }.put(), |v| Pose::get(v).map(|p| Place {
        position: p.position,
        orientation: p.orientation,
        support: p.support,
    });
    Thing: |t| sealed(&t.to_value()), |v| Thing::read(&opened(v)?);
    State: |s| Value::Uint(*s as u64), |v| match u64::get(v)? {
        0 => Some(State::Made),
        1 => Some(State::Undone),
        2 => Some(State::Redone),
        _ => None,
    };
    Under: |u| u.0.put(), |v| Keep::get(v).map(Under);
    Stood: |s| s.0.put(), |v| Keep::get(v).map(Stood);
    Actor: |a| match a {
        Actor::Soul(id) => (1u64, Some(*id)),
        Actor::Creator(id) => (2, Some(*id)),
        Actor::World => (3, None),
    }.put(), |v| match <(u64, Option<Id>)>::get(v)? {
        (1, Some(id)) => Some(Actor::Soul(id)),
        (2, Some(id)) => Some(Actor::Creator(id)),
        (3, None) => Some(Actor::World),
        _ => None,
    };
    Fact: |f| match f {
        Fact::Place => (1u64, 0u64),
        Fact::Field(k) => (2, *k),
        Fact::There => (3, 0),
        Fact::Join => (4, 0),
    }.put(), |v| match <(u64, u64)>::get(v)? {
        (1, _) => Some(Fact::Place),
        (2, k) => Some(Fact::Field(k)),
        (3, _) => Some(Fact::There),
        (4, _) => Some(Fact::Join),
        _ => None,
    };
    Why: |w| match *w {
        Why::Changed(by) => (1u64, (by, None)),
        Why::Edited => (2, (None, None)),
        Why::Holds(id) => (3, (None, Some(id))),
        Why::InUse => (4, (None, None)),
        Why::Gone => (5, (None, None)),
        Why::Nowhere => (6, (None, None)),
        Why::With(id) => (7, (None, Some(id))),
        Why::GoneOn(id) => (8, (None, Some(id))),
        Why::Behind(id) => (9, (None, Some(id))),
        Why::Taken(id) => (10, (None, id)),
        Why::Never => (11, (None, None)),
    }.put(), |v| match <(u64, (Option<Actor>, Option<Id>))>::get(v)? {
        (1, (by, _)) => Some(Why::Changed(by)),
        (2, _) => Some(Why::Edited),
        (3, (_, id)) => id.map(Why::Holds),
        (4, _) => Some(Why::InUse),
        (5, _) => Some(Why::Gone),
        (6, _) => Some(Why::Nowhere),
        (7, (_, id)) => id.map(Why::With),
        (8, (_, id)) => id.map(Why::GoneOn),
        (9, (_, id)) => id.map(Why::Behind),
        (10, (_, id)) => Some(Why::Taken(id)),
        (11, _) => Some(Why::Never),
        _ => None,
    };
    Reads: |r| match r {
        Reads::Nothing => (1u64, Value::Uint(0)),
        Reads::Place(at) => (2, at.put()),
        Reads::Field(hash) => (3, hash.put()),
        Reads::Fields(all) => (4, all.put()),
    }.put(), |v| match <(u64, Value)>::get(v)? {
        (1, _) => Some(Reads::Nothing),
        (2, at) => Keep::get(at).map(Reads::Place),
        (3, hash) => Keep::get(hash).map(Reads::Field),
        (4, all) => Keep::get(all).map(Reads::Fields),
        _ => None,
    };
    // A write and a timer as the log's own entries have them.
    Write: |w| entry(w.node, w.audience, Body::Changes(vec![ChangeRec {
        change: w.change.clone(),
        rest: Rest::new(),
    }])), |v| {
        let e = Effect::read(opened(v)?).ok()?;
        let (node, audience) = (e.envelope.node, e.envelope.audience);
        match e.body {
            Body::Changes(mut all) => all.pop().map(|c| Write { node, audience, change: c.change }),
            _ => None,
        }
    };
    TimerRec: |t| entry(nobody(), Audience::Everyone, Body::Timers(vec![t.clone()])), |v| {
        match Effect::read(opened(v)?).ok()?.body {
            Body::Timers(mut all) => all.pop(),
            _ => None,
        }
    };
}

/// The id that stands where a form wants one and none is meant.
fn nobody() -> Id {
    Id::new(Scope([0; 16]), 0).expect("a small counter")
}

fn entry(node: Id, audience: Audience, body: Body) -> Value {
    let envelope = Envelope {
        sequence: 0,
        at: 0,
        cause: Cause::World,
        actor: Actor::World,
        audience,
        node,
    };
    let (events, rest) = (None, Rest::new());
    sealed(
        &Effect {
            envelope,
            body,
            events,
            rest,
        }
        .to_value(),
    )
}

impl<T: Keep> Keep for Arc<T> {
    fn put(&self) -> Value {
        (**self).put()
    }
    fn get(v: Value) -> Option<Arc<T>> {
        T::get(v).map(Arc::new)
    }
}

impl<T: Keep> Keep for Option<T> {
    fn put(&self) -> Value {
        Value::Array(self.iter().map(Keep::put).collect())
    }
    fn get(v: Value) -> Option<Option<T>> {
        match items(v)?.next() {
            Some(v) => T::get(v).map(Some),
            None => Some(None),
        }
    }
}

impl<A: Keep, B: Keep> Keep for (A, B) {
    fn put(&self) -> Value {
        Value::Array(vec![self.0.put(), self.1.put()])
    }
    fn get(v: Value) -> Option<(A, B)> {
        let mut all = items(v)?;
        Some((next(&mut all)?, next(&mut all)?))
    }
}

impl<T: Keep> Keep for [T; 2] {
    fn put(&self) -> Value {
        Value::Array(self.iter().map(Keep::put).collect())
    }
    fn get(v: Value) -> Option<[T; 2]> {
        <(T, T)>::get(v).map(|(a, b)| [a, b])
    }
}

impl<T: Keep> Keep for Vec<T> {
    fn put(&self) -> Value {
        Value::Array(self.iter().map(Keep::put).collect())
    }
    fn get(v: Value) -> Option<Vec<T>> {
        items(v)?.map(T::get).collect()
    }
}

impl<T: Keep + Ord> Keep for BTreeSet<T> {
    fn put(&self) -> Value {
        Value::Array(self.iter().map(Keep::put).collect())
    }
    fn get(v: Value) -> Option<BTreeSet<T>> {
        items(v)?.map(T::get).collect()
    }
}

impl<K: Keep + Ord, T: Keep> Keep for BTreeMap<K, T> {
    fn put(&self) -> Value {
        let pair = |(k, v): (&K, &T)| Value::Array(vec![k.put(), v.put()]);
        Value::Array(self.iter().map(pair).collect())
    }
    fn get(v: Value) -> Option<BTreeMap<K, T>> {
        items(v)?.map(<(K, T)>::get).collect()
    }
}
