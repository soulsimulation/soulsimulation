//! `souls:edit`'s question 11 (#11555): a creator has acts tried by a stand-in in a throwaway copy of what stands round
//! a thing, and is told what came of them. Nothing of it is written in the world.
//!
//! **A process of its own.** The copy is a whole small world: this same program started as `worldd try`, which reads
//! the cut copy on its standard input, runs the world's own code on a clock it moves itself (`Config::lockstep`), and
//! writes one answer. It gets no path of the world's folder, no variable of its environment and no socket. It has a
//! bound of its own on memory and processor time, a lower priority than the clock, and ends with the thread that
//! started it. Where no such process can be, the try is refused by name: it never runs in the world's own process.
//!
//! **What is copied** ([`cut`]): the thing with everything it stands in or on, and what stands within [`ROUND_UM`] of
//! it, [`THINGS_MOST`] nodes at most, with their own ids; the definitions of the kinds a creator made; the land there.
//! Left out: every body with what it holds, every activity, what not everyone may see and, for an operator of the site,
//! what is in a closed container. A timer that waits in the world does not wait in the copy.

use crate::answers::Event;
use crate::closed::Closed;
use replica::effects::{
    Actor, Body, Cause, Change, ChangeRec, Effect, Envelope, Header, Part, Refusal, Rest,
};
use replica::encode::{Value, encode};
use replica::ids::Id;
use replica::intents::Target;
use replica::kinds::defined;
use replica::pose::{Frame, Pose, Vec3};
use replica::rules::json::Value as Json;
use replica::tree::{Handle, Tree};
use replica::world_model::{Audience, End, plain};
use sim::frozen::Publisher;
use std::collections::BTreeSet;
use std::io::{Read as _, Write as _};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

type R<T> = Result<T, Refusal>;

/// How far from the thing what stands there is copied, µm.
pub const ROUND_UM: i64 = 15_000_000;
/// How far from the thing the land is copied, µm.
const LAND_UM: i64 = 64_000_000;
/// The most nodes a copy holds.
pub const THINGS_MOST: usize = 3_000;
/// The longest a try takes, on the machine's clock: then it is ended, whatever it was at.
pub const LONGEST: Duration = Duration::from_secs(12);
/// How long the copy goes on by itself, so that it can still say what it has seen.
pub const RUNS: Duration = Duration::from_secs(7);
/// The memory a try may take at most, and the least it is started with.
const MEMORY: u64 = 768 << 20;
const MEMORY_LEAST: u64 = 256 << 20;
/// Stands before the answer on the child's standard output: a start's own lines go before it.
pub const MARK: &[u8] = b"\nsouls-try-answer\n";
/// The most bytes of an answer.
const ANSWER_MOST: usize = 256 << 10;

/// What a try's world is made from, the same for every try of a world: held from its start.
pub struct Base {
    /// This program.
    pub program: PathBuf,
    /// The world's facts, its kinds text (a fork's pins are read from its kept lines), its kinds' owners and its moves'
    /// reach: files of its folder, read at the first try.
    pub facts: PathBuf,
    pub kept: PathBuf,
    pub owners: PathBuf,
    pub moves: PathBuf,
    /// The world's header, as stored.
    pub header: Vec<u8>,
    /// The ground, the plain name of a body's kind, and the activity kinds' full names.
    pub ground: Id,
    pub body: String,
    pub activities: BTreeSet<String>,
}

/// [`Base`]'s files as a try takes them.
pub struct Texts {
    /// The facts with no thing, door, place or land in them.
    pub facts: String,
    pub kept: String,
    pub owners: String,
    pub moves: String,
}

impl Texts {
    fn read(base: &Base) -> R<Texts> {
        let facts = std::fs::read_to_string(&base.facts).map_err(|e| Refusal {
            name: "try.failed",
            detail: format!("the world's facts do not read: {}", e.kind()),
        })?;
        let or_none = |p: &PathBuf| std::fs::read_to_string(p).unwrap_or_default();
        Ok(Texts {
            facts: bare(&facts).map_err(|detail| Refusal {
                name: "try.failed",
                detail,
            })?,
            kept: or_none(&base.kept),
            owners: or_none(&base.owners),
            moves: or_none(&base.moves),
        })
    }
}

/// A world's `facts` with its kinds and its name, and nothing in it.
pub fn bare(facts: &str) -> Result<String, String> {
    let Json::Obj(mut f) = replica::rules::json::parse(facts)? else {
        return Err("the world's facts are no record".into());
    };
    f.retain(|(k, _)| k != "ground" && k != "given");
    for (k, v) in &mut f {
        match k.as_str() {
            "things" | "doors" | "places" => *v = Json::Arr(Vec::new()),
            "bake" | "byRef" => *v = Json::Obj(Vec::new()),
            _ => {}
        }
    }
    Ok(Json::Obj(f).to_json())
}

/// The fields of what the child reads: a map by these.
pub mod input {
    pub const FACTS: u64 = 1;
    pub const KEPT: u64 = 2;
    pub const HEADER: u64 = 3;
    pub const OWNERS: u64 = 4;
    pub const MOVES: u64 = 5;
    pub const ENTRIES: u64 = 6;
    /// The effects that make the copy, after the start's own.
    pub const EFFECTS: u64 = 7;
    pub const ABOUT: u64 = 8;
    pub const AT: u64 = 9;
    pub const ACTS: u64 = 10;
    pub const AGAIN: u64 = 11;
    pub const GROUND: u64 = 12;
}

/// One question: who asks, the acts and how often, and the version the copy must hold.
pub struct Ask {
    pub actor: Actor,
    pub acts: Vec<Vec<u8>>,
    pub again: u64,
    pub version: u64,
}

fn refused<T>(name: &'static str, detail: impl Into<String>) -> R<T> {
    Err(Refusal {
        name,
        detail: detail.into(),
    })
}

/// The thread that answers a world's tries, one after another; it ends with the world.
pub fn start(
    base: Base,
    publisher: Arc<Publisher>,
    (entries, closed): (Arc<Json>, Arc<Closed>),
    events: Sender<Event>,
) -> std::io::Result<Sender<Ask>> {
    let (tx, rx): (Sender<Ask>, Receiver<Ask>) = channel();
    std::thread::Builder::new()
        .name("try".into())
        .spawn(move || {
            let mut texts = None;
            for ask in rx {
                let copy = publisher.wait_for(ask.version, Duration::from_secs(1));
                let one = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    // Before anything is read for it: what this process takes to cut a copy counts too.
                    let memory = room(crate::memory_room::left_at_its_highest())?;
                    let hides = replica::operator::acts(ask.actor).then_some(&*closed);
                    let read = match texts.take() {
                        Some(t) => t,
                        None => Texts::read(&base)?,
                    };
                    let read = texts.insert(read);
                    let (input, left_out) = cut(copy.tree(), (&base, read), &entries, hides, &ask)?;
                    drop(copy);
                    let mut told = run(&base.program, input, memory)?;
                    if let Value::Map(m) = &mut told {
                        m.insert(LEFT_OUT, Value::Uint(left_out));
                    }
                    Ok(told)
                }));
                let one = one.unwrap_or_else(|_| refused("try.failed", "the try ended early"));
                if events.send(Event::Tried(Box::new(one))).is_err() {
                    break;
                }
            }
        })?;
    Ok(tx)
}

/// The answer's own fields: `{1: [row, ...], 2: how long the copy ran, µs, 3: the stand-in's body, 4: 1 when its time was
/// up with an act not done or a thing's timer still to come, 5: how many nodes the copy left out for its size, 6: why it
/// looked no longer at what begins by itself ([`stopped`])}`, a row `{1: which act, 2: its answer as a Soul gets it, 3:
/// when it was sent, 4: when it was answered, 5: what changed till the next, as JSON}`; the last row, of no act, is that look
/// from 3 to 4.
pub const ROWS: u64 = 1;
pub const RAN: u64 = 2;
pub const STAND_IN: u64 = 3;
pub const CUT_SHORT: u64 = 4;
pub const LEFT_OUT: u64 = 5;
pub const STOPPED: u64 = 6;

/// Why a try looked no longer at what begins by itself after the last act. How long it did is its last row's.
pub mod stopped {
    /// It looked the whole ten minutes.
    pub const WHOLE: u64 = 0;
    /// Nothing was under way, nothing was due within the ten minutes, and for a minute nothing had changed.
    pub const STILL: u64 = 1;
    /// The time of a try was up, on the machine's clock.
    pub const TIME: u64 = 2;
    /// An act came to no end: it did not look at all.
    pub const NOT: u64 = 3;
}

/// The first thing the acts name: the one they are tried at.
fn about(acts: &[Vec<u8>]) -> R<Id> {
    let mut named = acts.iter().filter_map(|a| {
        let i = replica::intent_decode::decode(a).ok()?;
        match i.target {
            Some(Target::Node(id)) => Some(id),
            _ => None,
        }
    });
    match named.next() {
        Some(id) => Ok(id),
        None => refused("try.no-thing", "the first act names no thing of the world"),
    }
}

/// What the child reads of the world at `tree`, and how many nodes were left out for the copy's size.
pub fn cut(
    tree: &Tree,
    (base, read): (&Base, &Texts),
    entries: &Json,
    hides: Option<&Closed>,
    ask: &Ask,
) -> R<(Vec<u8>, u64)> {
    let id = about(&ask.acts)?;
    let gone = || {
        Refusal {
        name: "try.no-thing",
        detail: "it isn't there, or somebody holds it, or it is shut away; put it down in the open first"
            .into(),
    }
    };
    let ground = tree.handle(base.ground).ok_or_else(gone)?;
    // The thing's own way up to the ground: the one that stands on it, with all it holds, is copied first.
    let mut top = tree.handle(id).ok_or_else(gone)?;
    loop {
        let n = tree.node(top).ok_or_else(gone)?;
        if left_out(tree, base, hides, top) {
            return Err(gone());
        }
        match n.parent() {
            Some(p) if p == base.ground => break,
            Some(p) => top = tree.handle(p).ok_or_else(gone)?,
            None => return Err(gone()),
        }
    }
    let here = |h: Handle| {
        sim::ground::scene::xform_to(tree, h, ground)
            .ok()
            .map(|x| x.pos)
    };
    let at = tree.handle(id).and_then(here).ok_or_else(gone)?;
    let far = |p: Vec3| (p.x - at.x).abs().max((p.z - at.z).abs());
    let mut round: Vec<(i64, Id, Handle)> = Vec::new();
    for &c in tree.children(ground).unwrap_or(&[]) {
        let (Some(n), Some(p)) = (tree.node(c), here(c)) else {
            continue;
        };
        let d = if c == top { -1 } else { far(p) };
        if d <= ROUND_UM && !left_out(tree, base, hides, c) {
            round.push((d, n.id(), c));
        }
    }
    round.sort();
    let mut effects = Vec::new();
    // The kinds a creator made, where the world keeps them.
    let mut kinds = Vec::new();
    for (node, ..) in defined::nodes(tree) {
        kinds.extend(tree.handle(node).and_then(|h| made(tree, h)));
    }
    let root = tree.node(tree.root()).map(|n| n.id()).ok_or_else(gone)?;
    effects.extend(effect(root, kinds));
    let land = tree.node(ground).map(|n| land(n.fields(), base.ground, at));
    effects.extend(effect(base.ground, land.unwrap_or_default()));
    let (mut taken, mut too_many) = (BTreeSet::new(), 0);
    for (_, _, h) in round {
        let mut all = Vec::new();
        let mut todo = vec![h];
        while let Some(h) = todo.pop() {
            all.push(h);
            let kids = tree.children(h).unwrap_or(&[]).iter().rev();
            todo.extend(kids.filter(|c| !left_out(tree, base, hides, **c)));
        }
        if taken.is_empty() && all.len() > THINGS_MOST {
            let n = all.len();
            return refused(
                "try.too-much",
                format!("it is one with {n} things, and a try copies {THINGS_MOST} at most"),
            );
        }
        if taken.len() + all.len() > THINGS_MOST {
            too_many += all.len() as u64;
            continue;
        }
        taken.extend(all.iter().filter_map(|h| Some(tree.node(*h)?.id())));
        let all = all.into_iter().filter_map(|h| made(tree, h)).collect();
        effects.extend(effect(base.ground, all));
    }
    let mut links = BTreeSet::new();
    for id in &taken {
        links.extend(tree.links_at(*id).iter().map(|e| e.link));
    }
    for link in links {
        let Some((ty, ends, owner, audience)) = tree.link(link) else {
            continue;
        };
        if audience == Audience::Everyone && ends.iter().all(|e| taken.contains(e)) {
            let node = ends[usize::from(owner == End::Second)];
            let change = Change::Link {
                link,
                ty: ty.clone(),
                ends,
                owner,
                audience,
            };
            effects.extend(effect(node, vec![change]));
        }
    }
    if let Some(closed) = hides {
        effects
            .iter_mut()
            .for_each(|e| without_kept(tree, closed, e));
    }
    for (k, e) in effects.iter_mut().enumerate() {
        e.envelope.sequence = k as u64;
    }
    let header = Header::read(&base.header)?.hash().to_bytes();
    let part = Part::of_effects(header, effects)?;
    let bytes = |t: &str| Value::Bytes(t.as_bytes().to_vec());
    let input = Value::Map(
        [
            (input::FACTS, bytes(&read.facts)),
            (input::KEPT, bytes(&read.kept)),
            (input::HEADER, Value::Bytes(base.header.clone())),
            (input::OWNERS, bytes(&read.owners)),
            (input::MOVES, bytes(&read.moves)),
            (input::ENTRIES, bytes(&entries.to_json())),
            (input::EFFECTS, Value::Bytes(encoded(part.to_value())?)),
            (input::ABOUT, id.to_value()),
            (
                input::AT,
                Value::Array([at.x, at.y, at.z].map(int).to_vec()),
            ),
            (
                input::ACTS,
                Value::Array(ask.acts.iter().cloned().map(Value::Bytes).collect()),
            ),
            (input::AGAIN, Value::Uint(ask.again)),
            (input::GROUND, base.ground.to_value()),
        ]
        .into(),
    );
    Ok((encoded(input)?, too_many))
}

fn encoded(v: Value) -> R<Vec<u8>> {
    match encode(&v) {
        Ok(b) => Ok(b),
        Err(e) => refused("try.failed", format!("the copy is not written: {e}")),
    }
}

pub fn int(v: i64) -> Value {
    u64::try_from(v).map_or_else(|_| Value::Nint(v.unsigned_abs() - 1), Value::Uint)
}

/// Whether a copy leaves out the node at `h`, with all it holds.
fn left_out(tree: &Tree, base: &Base, hides: Option<&Closed>, h: Handle) -> bool {
    let Some(n) = tree.node(h) else { return true };
    let kind = n.kind().as_str();
    n.audience() != Audience::Everyone
        || plain(kind) == base.body
        || base.activities.contains(kind)
        || hides.is_some_and(|c| c.hides(tree, n.id()))
}

/// Leaves out of what `e` makes the fields that its kind keeps to some, for an operator of the site: each is in the copy as
/// if it had never been set.
fn without_kept(tree: &Tree, closed: &Closed, e: &mut Effect) {
    let Body::Changes(changes) = &mut e.body else {
        return;
    };
    for c in changes {
        let Change::Create {
            node, kind, fields, ..
        } = &mut c.change
        else {
            continue;
        };
        for n in closed.kept_from(tree, None, *node) {
            fields.remove(&n);
        }
        if let Some(own) = defined::entry_named(tree, kind.as_str()) {
            for n in replica::unnamed::kept_fields(&own) {
                fields.remove(&n);
            }
        }
    }
}

/// The change that makes the node at `h` as it stands.
fn made(tree: &Tree, h: Handle) -> Option<Change> {
    let n = tree.node(h)?;
    let at = n.place()?;
    Some(Change::Create {
        node: n.id(),
        kind: n.kind().clone(),
        pose: Pose {
            frame: Frame {
                node: n.parent()?,
                slot: n.slot(),
            },
            position: at.position,
            orientation: at.orientation,
            support: at.support,
        },
        audience: n.audience(),
        fields: n.fields().clone(),
    })
}

/// The ground's own fields, the land no further than [`LAND_UM`] from `at`.
fn land(fields: &std::collections::BTreeMap<u64, Value>, node: Id, at: Vec3) -> Vec<Change> {
    use sim::ground::scene::{F_TILE_SIZE, F_TILES};
    let number = |v: &Value| match v {
        Value::Uint(n) => i64::try_from(*n).ok(),
        Value::Nint(n) => i64::try_from(*n).ok().map(|n| -1 - n),
        _ => None,
    };
    let side = fields.get(&F_TILE_SIZE).and_then(number).unwrap_or(0) * 1_000;
    let near = |row: &Value| {
        let Value::Array(r) = row else { return true };
        let along = |k: usize, p: i64| {
            let Some(t) = r.get(k).and_then(number) else {
                return true;
            };
            let from = t.saturating_mul(side);
            from - LAND_UM <= p && p <= from + side + LAND_UM
        };
        side <= 0 || (along(0, at.x) && along(1, at.z))
    };
    let mut out = Vec::new();
    for (field, v) in fields {
        let to = match v {
            Value::Array(rows) if *field == F_TILES => {
                Value::Array(rows.iter().filter(|r| near(r)).cloned().collect())
            }
            v => v.clone(),
        };
        out.push(Change::Set {
            node,
            field: *field,
            to,
            by: None,
        });
    }
    out
}

/// One effect of the world's own with `changes`, its place in the log set by the child; none for no change.
fn effect(node: Id, changes: Vec<Change>) -> Option<Effect> {
    let rec = |change| ChangeRec {
        change,
        rest: Rest::new(),
    };
    (!changes.is_empty()).then(|| Effect {
        envelope: Envelope {
            sequence: 0,
            at: 0,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node,
        },
        body: Body::Changes(changes.into_iter().map(rec).collect()),
        events: None,
        rest: Rest::new(),
    })
}

/// The memory a try may take of the `left` bytes ([`crate::memory_room`]; none where nothing bounds this process): half of
/// it, [`MEMORY`] at most. Refused when that is less than a try needs, for a child killed for memory ends the world's unit.
fn room(left: Option<u64>) -> R<u64> {
    let most = left.map_or(MEMORY, |n| (n / 2).min(MEMORY));
    match most >= MEMORY_LEAST {
        true => Ok(most),
        false => refused(
            "try.busy",
            "the world has no memory to spare for a try now; ask again later",
        ),
    }
}

/// Runs the child on `input`, with `memory` bytes at most, and reads its answer.
#[allow(clippy::disallowed_methods)] // The bound is wall time on a child process; no world reads it (K7).
fn run(program: &std::path::Path, input: Vec<u8>, memory: u64) -> R<Value> {
    let began = Instant::now();
    let child = Command::new(program)
        .args(["try", &memory.to_string()])
        .env_clear()
        // As the world's own unit has it: fewer threads' heaps, each of which counts.
        .env("MALLOC_ARENA_MAX", "2")
        .current_dir("/")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => return refused("try.busy", format!("a try cannot be started now: {e}")),
    };
    let (Some(mut to), Some(from)) = (child.stdin.take(), child.stdout.take()) else {
        let _ = child.kill();
        let _ = child.wait();
        return refused("try.failed", "a try has no way to be asked");
    };
    // A child that ends early closes its end: that shows in its answer.
    let _writer = std::thread::spawn(move || to.write_all(&input));
    let (tx, rx) = channel();
    let _reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        // Its start's own lines and one answer: a child that writes more is broken.
        let _ = from.take(4 << 20).read_to_end(&mut out);
        let _ = tx.send(out);
    });
    let out = rx.recv_timeout(LONGEST.saturating_sub(began.elapsed()));
    let in_time = out.is_ok();
    let _ = child.kill();
    let _ = child.wait();
    let out = out.unwrap_or_default();
    let at = out.windows(MARK.len()).rposition(|w| w == MARK);
    let answer = at.map(|k| &out[k + MARK.len()..]);
    match answer.and_then(|a| replica::encode::decode(a).ok()) {
        Some(d) if answer.is_some_and(|a| a.len() <= ANSWER_MOST) => match d.value {
            // A refusal of the child's own, in its words.
            Value::Bytes(why) => refused("try.failed", String::from_utf8_lossy(&why).into_owned()),
            told => Ok(told),
        },
        Some(_) => refused(
            "try.too-much",
            "what came of it is more than one answer holds",
        ),
        None if in_time => refused("try.failed", "the try ended without an answer"),
        None => refused("try.too-long", format!("it took more than {LONGEST:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_try_takes_half_of_what_is_left_and_is_refused_where_that_is_too_little() {
        let mb = |n: u64| n << 20;
        assert_eq!(room(None).ok(), Some(MEMORY));
        assert_eq!(room(Some(mb(8_000))).ok(), Some(MEMORY));
        assert_eq!(room(Some(mb(1_000))).ok(), Some(mb(500)));
        assert_eq!(room(Some(mb(512))).ok(), Some(MEMORY_LEAST));
        assert_eq!(room(Some(mb(511))).unwrap_err().name, "try.busy");
    }
}
