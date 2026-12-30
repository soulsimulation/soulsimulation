//! `worldd try <memory>`: a creator's acts tried by a stand-in in a throwaway copy (#11555). A served world starts this
//! process for one question ([`worldd::tryout`]), gives it the cut copy on its standard input and reads one answer. A
//! whole small world is started here as `serve` starts one, its log in memory, its clock moved by this program: the
//! stand-in joins beside the thing and its acts are a Soul's ordinary intents, so every need, walk, reach, effect and
//! timer is the world's own code.

use crate::serve;
use replica::apply::Replica;
use replica::effects::{Actor, Body, Change, Effect, Header, Part, TransferRec, read_id};
use replica::encode::{Name, Value, decode, encode, to_hex};
use replica::ids::{Id, Scope, Version};
use replica::intents::Intent;
use replica::pose::{Pose, Vec3};
use replica::rules::json::{self, Value as Json};
use replica::tree::Tree;
use replica::world_model::plain;
use sim::log::{Log, Mem};
use std::collections::BTreeMap;
use std::io::{Read as _, Write as _};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;
use worldd::answers::{self, Config, Join};
use worldd::bodies::Placed;
use worldd::checkers::Rules;
use worldd::tryout::{self, input, stopped};

type R<T> = Result<T, String>;

/// The stand-in Soul: no Soul of any world.
const STAND_IN: Scope = Scope([0x5a; 16]);
/// A tick, µs.
const TICK_US: i64 = 50_000;
/// The longest one act is waited for, and what follows it at once, in ticks.
const ACT_MOST: i64 = 3 * 60 * 20;
const AFTER: i64 = 20;
/// How long the copy goes on after the last act, for what begins by itself: ten minutes of its time.
const ON_MOST: i64 = 10 * 60 * 20;
/// It ends sooner where nothing is under way, nothing is due in those minutes and for this long nothing has changed.
const STILL_FOR: i64 = 60 * 20;
/// The most changes said of one act.
const CHANGES_MOST: usize = 120;

pub fn run(args: &[String]) -> i32 {
    if !bounds(args.get(2).and_then(|m| m.parse().ok())) {
        return 1;
    }
    let mut input = Vec::new();
    let told = match std::io::stdin().lock().read_to_end(&mut input) {
        Ok(_) => tried(&input),
        Err(e) => Err(format!("the copy did not come: {e}")),
    };
    let told = told.unwrap_or_else(|why| Value::Bytes(why.into_bytes()));
    let Ok(told) = encode(&told) else { return 1 };
    let mut out = std::io::stdout().lock();
    let said = out
        .write_all(tryout::MARK)
        .and_then(|()| out.write_all(&told))
        .and_then(|()| out.flush());
    i32::from(said.is_err())
}

/// This process's own bounds: `memory` bytes, the processor time a try may take, behind the world's clock in the
/// machine's order, and no longer than the thread that started it. False where its memory cannot be bound: it then does
/// nothing, for the world's own group ends with a process that takes too much of it.
#[must_use]
fn bounds(memory: Option<u64>) -> bool {
    use rustix::process::{Resource, Rlimit, nice, setrlimit};
    let most = |n: u64| Rlimit {
        current: Some(n),
        maximum: Some(n),
    };
    let _ = setrlimit(Resource::Cpu, most(4 * tryout::LONGEST.as_secs()));
    let _ = setrlimit(Resource::Core, most(0));
    let _ = nice(10);
    #[cfg(target_os = "linux")]
    {
        // What it can write to counts, not what it maps to read.
        let bound = memory.is_some_and(|m| setrlimit(Resource::Data, most(m)).is_ok());
        let kill = Some(rustix::process::Signal::KILL);
        let _ = rustix::process::set_parent_process_death_signal(kill);
        bound
    }
    #[cfg(not(target_os = "linux"))]
    memory.is_some()
}

/// What the world gave, by its fields.
struct Given(BTreeMap<u64, Value>);

impl Given {
    fn bytes(&self, field: u64) -> R<&[u8]> {
        match self.0.get(&field) {
            Some(Value::Bytes(b)) => Ok(b),
            _ => Err(format!("the copy says no field {field}")),
        }
    }

    fn text(&self, field: u64) -> R<&str> {
        std::str::from_utf8(self.bytes(field)?).map_err(|e| e.to_string())
    }

    fn list(&self, field: u64) -> R<&[Value]> {
        match self.0.get(&field) {
            Some(Value::Array(a)) => Ok(a),
            _ => Err(format!("the copy says no list {field}")),
        }
    }

    fn id(&self, field: u64) -> R<Id> {
        let v = self.0.get(&field).ok_or("the copy names no node")?;
        read_id(v).map_err(|e| e.to_string())
    }
}

fn number(v: &Value) -> Option<i64> {
    match v {
        Value::Uint(n) => i64::try_from(*n).ok(),
        Value::Nint(n) => i64::try_from(*n).ok().map(|n| -1 - n),
        _ => None,
    }
}

/// The small world while its acts are tried.
struct Copy {
    world: answers::World,
    store: Mem,
    /// The world as the log has it up to `read`, for what each act changed.
    seen: Replica,
    read: usize,
    /// How long the log was when it was read last.
    length: usize,
    names: BTreeMap<String, BTreeMap<u64, String>>,
    tick: i64,
    /// Whether nothing was in hand after the last tick, and when the next of what begins by itself is due.
    still: bool,
    due: Option<i64>,
    body: Option<Id>,
}

/// Tries the acts of `input` and says what came of them ([`tryout::ROWS`]).
#[allow(clippy::disallowed_methods)] // Its own end is wall time; the copy's world reads only the clock it is given.
pub(crate) fn tried(input: &[u8]) -> R<Value> {
    let began = Instant::now();
    let late = || began.elapsed() >= tryout::RUNS;
    let Value::Map(m) = decode(input).map_err(|e| e.to_string())?.value else {
        return Err("the copy is no record".into());
    };
    let given = Given(m);
    let mut w = started(&given)?;
    let soul = Id::new(STAND_IN, 1).ok_or("a stand-in's id")?;
    let basis = Version {
        lineage: w.seen.header().lineage,
        zone: w.seen.header().zone,
        epoch: serve::EPOCH,
        sequence: 0,
    }
    .to_value();
    let mut sequence = 1;
    let join = Intent {
        actor: Actor::Soul(soul),
        verb: Name::new(answers::JOIN).ok_or("joining")?,
        target: None,
        parameters: BTreeMap::new(),
        sequence,
        basis: basis.clone(),
        expiry: i64::MAX,
        resources: Vec::new(),
        fallbacks: Vec::new(),
        replaces: None,
        body: None,
        reflex: false,
    };
    let (frame, _) = w.act(&join, &late)?;
    let frame = frame.ok_or("the stand-in did not come into the copy in time")?;
    if kind_of(&frame) != Some(1) {
        let why = reason_of(&frame).unwrap_or_default();
        return Err(format!("no stand-in could stand beside it: {why}"));
    }
    w.changes()?;
    w.body = body_of(w.seen.tree(), soul);
    let acts = given.list(input::ACTS)?;
    let again = match given.0.get(&input::AGAIN) {
        Some(Value::Uint(n)) => *n,
        _ => 1,
    };
    let mut rows = Vec::new();
    let mut short = false;
    'tried: for _ in 0..again {
        for (k, act) in acts.iter().enumerate() {
            if late() {
                short = true;
                break 'tried;
            }
            let Value::Bytes(act) = act else {
                return Err("an act is no intent".into());
            };
            let act = replica::intent_decode::decode(act).map_err(|e| e.to_string())?;
            sequence += 1;
            let act = Intent {
                actor: Actor::Soul(soul),
                sequence,
                basis: basis.clone(),
                expiry: i64::MAX,
                replaces: None,
                body: None,
                reflex: false,
                ..act
            };
            let from = w.tick;
            let (frame, at) = w.act(&act, &late)?;
            w.go(AFTER, &late)?;
            short |= frame.is_none();
            let mut row = BTreeMap::from([
                (1, Value::Uint(k as u64)),
                (3, tryout::int(from * TICK_US)),
                (4, tryout::int(at * TICK_US)),
                (5, Value::Bytes(w.changes()?.into_bytes())),
            ]);
            row.extend(frame.map(|f| (2, Value::Bytes(f))));
            rows.push(Value::Map(row));
        }
    }
    // What begins by itself afterwards, in a row of its own: no act and no answer.
    let (from, till) = (w.tick, w.tick + ON_MOST);
    let (mut by_itself, mut changed) = (Rows::default(), from);
    let why = loop {
        if w.tick >= till {
            break stopped::WHOLE;
        } else if late() {
            break stopped::TIME;
        } else if short {
            break stopped::NOT;
        } else if w.tick - changed >= STILL_FOR && w.rests(till * TICK_US) {
            break stopped::STILL;
        }
        w.go(200, &late)?;
        if w.read_on(&mut by_itself)? {
            changed = w.tick;
        }
    };
    let last = BTreeMap::from([
        (3, tryout::int(from * TICK_US)),
        (4, tryout::int(w.tick * TICK_US)),
        (5, Value::Bytes(by_itself.into_json().into_bytes())),
    ]);
    // How far it got in its time is the machine's; short is a look that ended with something still to come in it.
    short |= w.tick < till && w.waits(till * TICK_US);
    rows.push(Value::Map(last));
    let mut told = BTreeMap::from([
        (tryout::ROWS, Value::Array(rows)),
        (tryout::RAN, tryout::int(w.tick * TICK_US)),
        (tryout::CUT_SHORT, Value::Uint(u64::from(short))),
        (tryout::STOPPED, Value::Uint(why)),
    ]);
    told.extend(w.body.map(|b| (tryout::STAND_IN, b.to_value())));
    w.world.stop();
    Ok(Value::Map(told))
}

/// The body of `soul`.
fn body_of(tree: &Tree, soul: Id) -> Option<Id> {
    (tree.links_at(soul).iter())
        .filter(|e| tree.ty(e).as_str() == "souls:body-of")
        .find_map(|e| Some(tree.link(e.link)?.1[0]))
}

/// The copy's world, started as `serve` starts one.
fn started(given: &Given) -> R<Copy> {
    let said = |r: replica::effects::Refusal| format!("{}: {}", r.name, r.detail);
    let Json::Obj(mut kinds) = json::parse(given.text(input::ENTRIES)?)? else {
        return Err("the copy's entries are no record".into());
    };
    // The body's own entry is made from its family's again, below, once the kinds are.
    kinds.retain(|(k, _)| k != "souls:body");
    let mut built = serve::build_with(None, given.text(input::FACTS)?, &kinds)?;
    replica::kinds::entry::family_forms(&mut kinds, plain(&built.body_kind));
    let ground = given.id(input::GROUND)?;
    if built.ground != ground {
        return Err("a world of this sort cannot be copied yet".into());
    }
    let imported = Part::read(&built.part).map_err(said)?.effects;
    let copied = Part::read(given.bytes(input::EFFECTS)?)
        .map_err(said)?
        .effects;
    let header = Header::read(given.bytes(input::HEADER)?).map_err(said)?;
    serve::kept_revisions(given.text(input::KEPT)?, &header, &mut built);
    let owners = serve::owners_in(given.text(input::OWNERS)?);
    serve::adopt(&mut built, header, &owners);
    let mut initial = Replica::start(built.header.stored()).map_err(said)?;
    (initial.tree_for_seal()).set_carried_kinds(built.carried.clone());
    // The start's own effects, then the copy's: a record each.
    let mut live = initial.frozen();
    let mut records = Vec::new();
    for mut effects in [imported, copied] {
        for (k, e) in effects.iter_mut().enumerate() {
            e.envelope.sequence = live.version() + k as u64;
        }
        let part = Part::of_effects(built.header.hash().to_bytes(), effects).map_err(said)?;
        live.apply(&part).map_err(said)?;
        records.push(encode(&part.to_value()).map_err(|e| e.to_string())?);
    }
    serve::known_kinds(&mut built, live.tree())?;
    let defined = worldd::activity_kinds::definitions(live.tree());
    let revisions = worldd::activity_kinds::revisions(live.tree());
    worldd::activity_kinds::admit(
        &mut built.rules.kinds,
        Some(live.tree()),
        &defined,
        &worldd::activity_kinds::of_definitions(&revisions),
        import_eden::GROUND,
    );
    let (mut log, _) = Log::open(Mem::with(Vec::new()), serve::EPOCH).map_err(said)?;
    let mut last = 0;
    for r in &records {
        last = log.append(r.clone()).map_err(said)?;
    }
    log.wait_durable(last + 1).map_err(said)?;
    let store = log.close();
    let (mut town, planner) = serve::recovered_towns(&built, &initial, &records, &[], &kinds)?;
    let (places, ..) = worldd::places::register(&mut town, &kinds);
    let runs = worldd::places::runs(&town, &kinds, &places);
    let mut names = names_of(&kinds);
    names.append(&mut names_of(&defined));
    let rules = Rules {
        kinds: Arc::new(Json::Obj(kinds)),
        moves: json::parse(given.text(input::MOVES)?).unwrap_or(Json::Obj(Vec::new())),
    };
    // Births try the ground round the thing, a metre out first.
    let along = |k: usize| {
        given
            .list(input::AT)?
            .get(k)
            .and_then(number)
            .ok_or_else(|| "the copy says no place".to_owned())
    };
    let entry = Vec3::new(along(0)?, 0, along(2)?);
    let mut cfg = Config::new(built.header.lineage, serve::EPOCH);
    cfg.lockstep = true;
    cfg.measures = false;
    cfg.engine = Some((built.rules.clone(), built.activities.clone()));
    cfg.laid = Arc::clone(&built.laid);
    cfg.judged = Arc::clone(&built.judged);
    cfg.join = Some(Join {
        entry: (ground, entry),
        family: serve::humanoid()?,
        kind: Name::new(&built.body_kind).ok_or("the body's kind")?,
        per_tick: 8,
    });
    cfg.built_bodies = Some(Box::new(move |placed: &Placed, builds| {
        serve::bodies(town, planner, ground, entry, placed, places, runs, builds)
    }));
    let world = answers::start(initial.frozen(), rules, store.clone(), cfg).map_err(said)?;
    Ok(Copy {
        world,
        store,
        seen: live,
        read: records.len(),
        length: 0,
        names,
        tick: 0,
        still: false,
        due: None,
        body: None,
    })
}

/// Each kind's own fields by their numbers.
fn names_of(entries: &[(String, Json)]) -> BTreeMap<String, BTreeMap<u64, String>> {
    let fields = |e: &Json| {
        let own = e.get("state")?.obj()?.iter();
        let named = own.filter_map(|(k, f)| match f.get("n")? {
            Json::Int(n) => Some((u64::try_from(*n).ok()?, k.clone())),
            _ => None,
        });
        Some(named.collect())
    };
    (entries.iter())
        .filter_map(|(k, e)| Some((k.clone(), fields(e)?)))
        .collect()
}

impl Copy {
    /// Runs `ticks` ticks, unless it is late.
    fn go(&mut self, ticks: i64, late: &dyn Fn() -> bool) -> R<()> {
        let to = self.tick + ticks;
        while self.tick < to && !late() {
            self.tick = (self.tick + 20).min(to);
            let (done, rx) = channel();
            let run = answers::Event::RunTo {
                tick: self.tick,
                done,
            };
            let stopped = "the copy's world stopped";
            self.world.events.send(run).map_err(|_| stopped)?;
            let ran = rx.recv().map_err(|_| stopped)?;
            (self.still, self.due) = (ran.still, ran.due);
        }
        Ok(())
    }

    /// Sends `act` and runs the copy until it is answered: the answer, none when it came to none in time, and the tick.
    fn act(&mut self, act: &Intent, late: &dyn Fn() -> bool) -> R<(Option<Vec<u8>>, i64)> {
        let (reply, rx): (_, Receiver<Vec<u8>>) = channel();
        let arrival = answers::Event::ArrivalAt {
            tick: self.tick + 1,
            bytes: encode(&act.to_value()).map_err(|e| e.to_string())?,
            reply,
        };
        let sent = self.world.events.send(arrival);
        sent.map_err(|_| "the copy's world stopped")?;
        let from = self.tick;
        while self.tick - from < ACT_MOST && !late() {
            self.go(4, late)?;
            for frame in rx.try_iter() {
                if answers::progress_of(&frame).is_none() && kind_of(&frame) != Some(3) {
                    return Ok((Some(frame), self.tick));
                }
            }
        }
        Ok((None, self.tick))
    }

    /// Whether `node` says nothing of the acts: the world's own, which has the sky's timers, and the stand-in's.
    fn aside(&self, node: Id) -> bool {
        let tree = self.seen.tree();
        let root = tree.node(tree.root()).map(|n| n.id());
        Some(node) == root || Some(node) == self.body || node.scope() == STAND_IN
    }

    /// Whether a thing's own timer falls due before `till`, by what [`Copy::read_on`] has read.
    fn waits(&self, till: i64) -> bool {
        let mut timers = self.seen.tree().timers().values();
        timers.any(|t| t.due < till && !self.aside(t.node))
    }

    /// Whether nothing is under way and nothing begins by itself before `till`: by the world's own word, as when it may
    /// sleep, which knows a ride or a fall that no timer of the tree tells, and by the timers as the log has them.
    fn rests(&self, till: i64) -> bool {
        self.still && self.due.is_none_or(|due| due >= till) && !self.waits(till)
    }

    /// What the log wrote since the last call, as JSON rows: things made, gone and moved, fields and links, events.
    fn changes(&mut self) -> R<String> {
        let mut rows = Rows::default();
        self.read_on(&mut rows)?;
        Ok(rows.into_json())
    }

    /// Reads what the log wrote since the last call into `rows`: whether anything changed but the world's own keeping and
    /// the stand-in, told in a row or not.
    fn read_on(&mut self, rows: &mut Rows) -> R<bool> {
        let log = {
            let log = self.store.0.lock().map_err(|_| "the copy's log")?;
            if log.bytes.len() == self.length {
                return Ok(false);
            }
            log.bytes.clone()
        };
        self.length = log.len();
        let records = sim::log::recover(&log).map_err(|e| e.to_string())?.records;
        let new = records.get(self.read..).unwrap_or(&[]).to_vec();
        self.read = records.len();
        let (told, mut changed) = (rows.said(), false);
        for rec in new.iter().filter(|r| !sim::recorder::is_input(r)) {
            let part = Part::read(rec).map_err(|e| e.to_string())?;
            for e in &part.effects {
                self.say(e, rows);
                changed |= !self.aside(e.envelope.node);
            }
            if !part.effects.is_empty() {
                self.seen.apply(&part).map_err(|e| e.to_string())?;
            }
        }
        Ok(changed || rows.said() > told)
    }

    /// The rows of one entry of the log, read before it is applied.
    fn say(&self, e: &Effect, rows: &mut Rows) {
        let at = e.envelope.at;
        let new = match &e.body {
            Body::Changes(cs) => cs
                .iter()
                .filter_map(|c| self.row(&c.change, rows))
                .collect(),
            // Into another thing, or a hand: it leaves for there, and its arrival says nothing more.
            Body::Transfer(TransferRec::Leave { node, pose, .. }) if Some(*node) != self.body => {
                vec![self.moved(*node, pose, rows)]
            }
            _ => Vec::new(),
        };
        for row in new {
            rows.push(at, row);
        }
        for ev in e.events.iter().flatten() {
            let fields = ev.fields.iter().map(|(k, v)| (k.to_string(), plainly(v)));
            let row = vec![
                ("did", Json::s("event")),
                ("event", Json::s(ev.name.as_str())),
                ("id", id(e.envelope.node)),
                ("fields", Json::Obj(fields.collect())),
            ];
            rows.push(at, row);
        }
    }

    /// The kind of `id`, that of what this stretch made included; empty when nobody knows it.
    fn kind(&self, id: Id, rows: &Rows) -> String {
        let tree = self.seen.tree();
        let there = tree.handle(id).and_then(|h| tree.node(h));
        let there = there.map(|n| n.kind().as_str().to_owned());
        (there.or_else(|| rows.kinds.get(&id).cloned())).unwrap_or_default()
    }

    fn moved(&self, node: Id, to: &Pose, rows: &Rows) -> Row {
        let slot = to.frame.slot.map(|s| ("slot", Json::Int(s.into())));
        let row = [
            ("did", Json::s("moved")),
            ("id", id(node)),
            ("kind", Json::s(&self.kind(node, rows))),
            ("in", id(to.frame.node)),
        ];
        row.into_iter().chain(slot).collect()
    }

    /// One change in words, none for what is the stand-in's own or the world's own keeping.
    fn row(&self, change: &Change, rows: &mut Rows) -> Option<Row> {
        let tree = self.seen.tree();
        let own = |id: &Id| Some(*id) == self.body;
        let link = |did: &str, ty: &Name, ends: &[Id; 2]| {
            (ty.as_str() != "souls:body-of").then(|| {
                vec![
                    ("did", Json::s(did)),
                    ("link", Json::s(ty.as_str())),
                    ("ends", Json::Arr(ends.iter().map(|e| id(*e)).collect())),
                ]
            })
        };
        match change {
            Change::Create {
                node, kind, pose, ..
            } if !own(node) => {
                rows.kinds.insert(*node, kind.as_str().to_owned());
                Some(vec![
                    ("did", Json::s("made")),
                    ("id", id(*node)),
                    ("kind", Json::s(kind.as_str())),
                    ("in", id(pose.frame.node)),
                ])
            }
            Change::Remove { node } => Some(vec![
                ("did", Json::s("gone")),
                ("id", id(*node)),
                ("kind", Json::s(&self.kind(*node, rows))),
            ]),
            Change::Reparent { node, pose, .. } if !own(node) => {
                Some(self.moved(*node, pose, rows))
            }
            Change::Set {
                node, field, to, ..
            } if !own(node) => {
                let kind = self.kind(*node, rows);
                let name = self.names.get(plain(&kind))?.get(field)?;
                let was = tree.handle(*node).and_then(|h| tree.node(h));
                let was = was.and_then(|n| n.fields().get(field));
                Some(vec![
                    ("did", Json::s("set")),
                    ("id", id(*node)),
                    ("kind", Json::s(&kind)),
                    ("field", Json::s(name)),
                    ("from", was.map_or(Json::Null, plainly)),
                    ("to", plainly(to)),
                ])
            }
            Change::Link { ty, ends, .. } => link("linked", ty, ends),
            Change::Unlink { link: l } => {
                let (ty, ends, ..) = tree.link(*l)?;
                link("unlinked", ty, &ends)
            }
            _ => None,
        }
    }
}

/// One change, by its words.
type Row = Vec<(&'static str, Json)>;

/// One act's changes, as they are said.
#[derive(Default)]
struct Rows {
    rows: Vec<Json>,
    more: usize,
    /// The kinds of what this stretch made, which the tree before it does not hold.
    kinds: BTreeMap<Id, String>,
}

impl Rows {
    fn push(&mut self, at: i64, row: Row) {
        if self.rows.len() == CHANGES_MOST {
            self.more += 1;
            return;
        }
        let at = ("at_ms".to_owned(), Json::Int((at / 1_000).into()));
        let row = row.into_iter().map(|(k, v)| (k.to_owned(), v));
        let row = std::iter::once(at).chain(row).collect();
        self.rows.push(Json::Obj(row));
    }

    /// How many changes it has been told, those past the most it says included.
    fn said(&self) -> usize {
        self.rows.len() + self.more
    }

    fn into_json(self) -> String {
        let mut o = vec![("changes".to_owned(), Json::Arr(self.rows))];
        if self.more > 0 {
            o.push(("more".to_owned(), Json::Int(self.more as i128)));
        }
        Json::Obj(o).to_json()
    }
}

/// An id as every client writes it.
fn id(id: Id) -> Json {
    Json::s(&format!("{}-{}", to_hex(&id.scope().0), id.counter()))
}

/// A value as JSON: numbers, names, ids, and bytes that are a short text; null for anything else.
fn plainly(v: &Value) -> Json {
    match v {
        Value::Text(t) => Json::s(t.as_str()),
        Value::Bytes(b) => match std::str::from_utf8(b) {
            Ok(t) if t.len() <= 200 => Json::s(t),
            _ => Json::Null,
        },
        Value::Uint(_) | Value::Nint(_) => number(v).map_or(Json::Null, |n| Json::Int(n.into())),
        _ => read_id(v).map_or(Json::Null, id),
    }
}

/// Field `field` of the answer in `frame`.
fn field_of(frame: &[u8], field: u64) -> Option<Value> {
    let Value::Map(m) = decode(frame).ok()?.value else {
        return None;
    };
    match m.get(&2)? {
        Value::Map(a) => a.get(&field).cloned(),
        _ => None,
    }
}

/// An answer's kind (1 a receipt, 2 a refusal, 3 taken and still to come).
fn kind_of(frame: &[u8]) -> Option<u64> {
    match field_of(frame, 3)? {
        Value::Uint(k) => Some(k),
        _ => None,
    }
}

fn reason_of(frame: &[u8]) -> Option<String> {
    match field_of(frame, 4)? {
        Value::Text(t) => Some(t.as_str().to_owned()),
        _ => None,
    }
}
