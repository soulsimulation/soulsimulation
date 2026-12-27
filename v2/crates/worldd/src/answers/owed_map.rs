//! #9369: a load put down with no walkers' map gets its map from the world as it then is.
//!
//! An ordinary set-down is written with the map prepared from it. A release nobody can wait for (the last carrier
//! retires or its client is gone, a landing no checker could map) is written at once, so the world has a solid the
//! walkers go through until a restart reads it. Every release passes [`Clock::owe_maps`] at its tick's end, whoever
//! wrote it: one whose load lies elsewhere in the walkers' tree is owed its map. The map is cut off the clock, judged
//! by the guard every edit's is, and installed only while the load still lies there on the same map with nobody buried
//! or cut off by it. Else nothing is installed and it is asked again. No body and no load is moved for it.
//!
//! Beside people on foot somebody has nearly always taken a step since the map was cut. When every guard holds and only
//! that is so, the map is kept and the bodies alone are placed on it again off the clock, as an edit's are (B12b). In a
//! crowd of 50 a load had waited 42 s: 16 of its 21 refusals were `edit.body-stale`, two seconds apart.
//!
//! Its map and those the line's jobs make ([`Turns`]) take turns, one at a time (#10418): two made side by side would lose
//! each other.
//!
//! A thing that goes over the ground by itself (#4932, #10182) stands only between two of its ways. While it stands and
//! somebody is about, it is owed its map like a load put down, so they go round it instead of standing before it until it
//! leaves; once it has gone on, the walkers are owed the ground it stood on. With nobody about a stop costs no map.
//!
//! Whoever sits in the load came with it: that it lies there takes nothing from them. Whether they could still get out
//! when they get up is judged as for anybody, so a load that would shut its own rider in waits for its map too.
use super::*;
use crate::measures::OWED_MAPS;
use replica::schedule::{F_STEER, calls::F_CALLS};
use replica::tree::{Place, Tree};
use replica::world_model::show;

/// How soon a map refused or gone stale is asked again: at first, and at most (each refusal doubles it).
const AGAIN: Micros = 50_000;
const AGAIN_MOST: Micros = 2_000_000;
/// The same for a stale answer: nothing stands in the way, the world only moved on, so the next ask may well do. About
/// 70 ms of one thread each in Eden.
const STALE_MOST: Micros = 200_000;
/// How long a load is owed before a stale answer is said.
const STALE_SAID: Micros = 3_000_000;
/// How often one map's bodies are placed again before it is asked for anew, so another load's turn comes.
const PLACED_MOST: u32 = 20;
/// The same while others wait in the line for their maps ([`Turns`]).
const PLACED_BESIDE: u32 = 4;
/// How long a map something stands in the way of waits when neither that nor the ground changes.
const BLOCKED: Micros = 60_000_000;

/// Where a thing lies: its frame's node and its place in it, in no slot; and whether it has gone on from there by
/// itself ([`sim::ground::scene::under_way`]), and is nothing to go round any more.
type Lies = (Id, Place, bool);

/// What a refused map waits on: the ground it was refused on, and each body in its way as it stood then (none: only
/// the ground). Either one changed is worth another ask; until then the answer would be the same.
struct Waits {
    ground: Arc<sim::ground::Versions>,
    by: Vec<(Id, Option<Pose>)>,
}

struct Owed {
    lies: Lies,
    /// Asked no sooner than this, and what a refusal waits on ([`BLOCKED`] at most). None: a stale answer, asked again.
    at: Micros,
    wait: Micros,
    /// How long the next stale answer waits.
    stale: Micros,
    waits: Option<(Waits, Micros)>,
    /// The reasons said, each once.
    said: BTreeSet<&'static str>,
    /// Since when it is owed, and how often each reason kept it waiting: said once it is installed.
    since: Micros,
    refused: BTreeMap<&'static str, u32>,
    /// How often the bodies about it were placed again on a map that held: one had walked on, come or gone.
    placed: u32,
    /// Whether what comes of it is said: not at every stop of a thing that comes and goes.
    says: bool,
}

impl Owed {
    fn new(lies: Lies, now: Micros, says: bool) -> Owed {
        Owed {
            lies,
            at: now,
            wait: AGAIN,
            stale: AGAIN,
            waits: None,
            said: BTreeSet::new(),
            since: now,
            refused: BTreeMap::new(),
            placed: 0,
            says,
        }
    }

    fn due(&self, now: Micros, b: &Bodies) -> bool {
        self.at <= now
            && self.waits.as_ref().is_none_or(|(w, longest)| {
                *longest <= now
                    || !Arc::ptr_eq(&w.ground, &b.form_map)
                    || w.by.iter().any(|(id, pose)| stands(b, *id) != *pose)
            })
    }
}

fn stands(b: &Bodies, body: Id) -> Option<Pose> {
    Some(b.runner.controller.build_basis(body)?.moved.pose)
}

/// The releases still owed their map. One map is asked for at a time, each on the ground the last one left: maps
/// prepared side by side would each make the others stale. A load that must wait lets the next one go first.
#[derive(Default)]
pub(super) struct Owing {
    loads: BTreeMap<Id, Owed>,
    /// The asks sent so far, which number their transfers, and the one out.
    asks: u64,
    out: Option<u64>,
    /// The tick the bodies were asked for in, for a later tick's ask to read.
    primed: Option<i64>,
}

impl Owing {
    /// Whether any load is still owed its map.
    pub(super) fn any(&self) -> bool {
        !self.loads.is_empty()
    }

    /// Whether an owed map is asked for and not back yet.
    pub(super) fn is_out(&self) -> bool {
        self.out.is_some()
    }

    /// Whether one is due and waits for its turn, or for the bodies of the next tick.
    pub(super) fn waits(&self) -> bool {
        self.primed.is_some()
    }

    /// The loads still owed their map.
    pub(super) fn loads(&self) -> impl Iterator<Item = Id> + '_ {
        self.loads.keys().copied()
    }
}

/// One owed map asked for: the load, where it lies, and the transfer its part is written as (in no log).
pub(super) struct Ask {
    pub n: u64,
    pub load: Id,
    pub lies: Lies,
    pub transfer: Id,
    /// What the world has in the fields that say whether it goes on its way ([`WAY`]).
    pub way: [Value; 2],
}

/// The fields that say whether a thing goes over the ground by itself, and has no place there meanwhile.
const WAY: [u64; 2] = [F_STEER, F_CALLS];

/// What `tree` has in them of the thing `id`: an empty map for a field it does not have, as one is that was taken away.
fn way_of(tree: &Tree, id: Id) -> [Value; 2] {
    let node = tree.handle(id).and_then(|h| tree.node(h));
    WAY.map(|f| {
        let held = node.as_ref().and_then(|n| n.fields().get(&f).cloned());
        held.unwrap_or(Value::Map(BTreeMap::new()))
    })
}

/// Why there is no map yet, and what that waits on (None: the ask was stale).
pub(super) struct NoMap {
    reason: Refusal,
    waits: Option<Waits>,
}

impl NoMap {
    pub(super) fn stale(detail: &str) -> NoMap {
        NoMap {
            reason: Refusal {
                name: "edit.stale",
                detail: detail.into(),
            },
            waits: None,
        }
    }
}

/// An ask's answer, on its way back to the clock.
pub struct Back {
    n: u64,
    load: Id,
    lies: Lies,
    map: Result<PartMaps, NoMap>,
    /// How often its bodies were placed again.
    placed: u32,
}

impl From<Refusal> for NoMap {
    fn from(reason: Refusal) -> NoMap {
        NoMap {
            reason,
            waits: None,
        }
    }
}

/// What came of a map at the clock: installed, or its bodies walked on and are placed again from where they are.
enum Done {
    Installed,
    Walked(Vec<sim::controller::BuildBasis>),
}

impl Back {
    /// The same answer with no map, as placing its bodies again failed (#10427).
    pub(super) fn failed(&self) -> Back {
        Back {
            map: Err(check_jobs::failed(check_jobs::PLACED).into()),
            ..*self
        }
    }

    /// Off the clock: the bodies of a map that only walked on, placed on it again ([`PLACED_MOST`]).
    pub(super) fn place_again(mut self, bases: &[sim::controller::BuildBasis]) -> Back {
        self.placed += 1;
        let placed = match self.map.as_mut().map(|pm| pm.maps.as_mut()) {
            Ok(Some(maps)) => maps.reprepare(bases),
            _ => return self,
        };
        if let Err(r) = placed {
            self.map = Err(refused(r));
        }
        self
    }
}

fn refused(r: Refused) -> NoMap {
    NoMap {
        reason: Refusal {
            name: r.name,
            detail: r.detail,
        },
        waits: None,
    }
}

/// The scope of the transfers only the walkers' trees are told, never the log's, named as a motion's are
/// ([`motion_effects`]): an ask made again is a new transfer, which a tree told of an earlier one takes.
fn transfer(header: &replica::effects::Header, n: u64) -> Option<Id> {
    let h = replica::ids::sha256(format!("souls/worldd/owed-map/{}", show(header.zone)).as_bytes());
    let mut scope = [0u8; 16];
    scope.copy_from_slice(&h[..16]);
    Id::new(Scope(scope), n)
}

fn lies(tree: &Tree, id: Id) -> Option<Lies> {
    let n = tree.node(tree.handle(id)?)?;
    if n.slot().is_some() {
        return None;
    }
    Some((
        n.parent()?,
        n.place()?,
        sim::ground::scene::under_way(n.fields()),
    ))
}

/// The load put where it lies, as a release's own transfer writes it, numbered from `next`; and that it goes on from
/// there or no longer does, where `tree`, the walkers', has it otherwise.
fn part(header: &replica::effects::Header, tree: &Tree, ask: &Ask, next: u64) -> R<Part> {
    let (on, place, _) = ask.lies;
    let entry = |k: u64, node, body| Effect {
        envelope: Envelope {
            sequence: next + k,
            at: 0,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node,
        },
        body,
        events: None,
        rest: Rest::new(),
    };
    let pose = Pose {
        frame: Frame {
            node: on,
            slot: None,
        },
        position: place.position,
        orientation: place.orientation,
        support: place.support,
    };
    let mut out = vec![
        entry(
            0,
            ask.load,
            Body::Transfer(TransferRec::Leave {
                transfer: ask.transfer,
                node: ask.load,
                lineage: header.lineage,
                zone: header.zone,
                pose,
            }),
        ),
        entry(
            1,
            on,
            Body::Transfer(TransferRec::Arrive {
                transfer: ask.transfer,
                carried: Vec::new(),
            }),
        ),
    ];
    let fields = WAY
        .into_iter()
        .zip(way_of(tree, ask.load).into_iter().zip(&ask.way));
    let differ = fields.filter(|(_, (was, is))| was != *is);
    let sets: Vec<Change> = differ
        .map(|(f, (_, is))| crate::carrier::set(ask.load, f, is.clone()))
        .collect();
    if !sets.is_empty() {
        let (cause, actor) = (Cause::World, Actor::World);
        let mut e = crate::carrier::entry(tree, ask.load, sets, 0, cause, actor)?;
        e.envelope.sequence = next + 2;
        out.push(e);
    }
    part_of(header, &out)
}

/// Whether the checker's town already has the load there: it was built whole from the published copy, and would show no
/// change to guard.
pub(super) fn unseen(town: &sim::walk::town::Town, ask: &Ask) -> bool {
    lies(&town.tree, ask.load) == Some(ask.lies)
}

/// Off the clock: the ground with the load on it and G2's guard on that change, both from a copy of the checker's own
/// town, whose tree has the load where the walkers' has it. The published copy already has it at rest and would show no
/// change.
fn prepare(
    town: &sim::walk::town::Town,
    ask: &Ask,
    souls: Vec<Who>,
    source: &buildsafe::MapBasis,
    snapshot: &buildsafe::BodySnapshot,
) -> Result<PartMaps, NoMap> {
    // Something is in the way: the bodies it names as the snapshot has them.
    let blocked = |reason: Refusal, by: &[Id]| {
        let stood = |id: &Id| {
            let m = snapshot.movers.iter().find(|m| m.moved.id == *id);
            (*id, m.map(|m| m.moved.pose))
        };
        let waits = (!prepared_again(reason.name)).then(|| Waits {
            ground: Arc::clone(&source.stamp),
            by: by.iter().map(stood).collect(),
        });
        NoMap { reason, waits }
    };
    let header = &town.doors.header;
    let p = part(header, &town.tree, ask, town.doors.next).map_err(|e| blocked(e, &[]))?;
    let bodies = buildsafe::judged(souls.clone(), &snapshot.bodies);
    let known = Known::of(town);
    let unchecked = |detail| {
        let name = "part.unsafe-check";
        blocked(Refusal { name, detail }, &[])
    };
    let classes = &snapshot.classes;
    let sizes = bodies.iter().filter_map(|w| classes.get(&w.body).copied());
    let (mut guard, mut class_guards, _) =
        sim::edit::safety::guard_kept_classes(&town.tree, header, &p, &known, sizes)
            .map_err(unchecked)?;
    for g in std::iter::once(&mut guard).chain(class_guards.values_mut()) {
        g.along(&town.tree, ask.load);
    }
    let found = sim::edit::safety::judge_by_class(&guard, &class_guards, classes, &bodies)
        .map_err(|e| unchecked(e.to_string()))?;
    crate::setdown::part_verdict(&found)
        .map_err(|e| blocked(e.reason, &in_the_way(&found, &bodies)))?;
    let mut near = Vec::new();
    let maps = buildsafe::PreparedMaps::prepare_on(
        &town.tree,
        header,
        Arc::new(p),
        source,
        &snapshot.movers,
        &mut near,
    )
    .map_err(|r| {
        let (name, detail) = (r.name, r.detail);
        blocked(Refusal { name, detail }, &near)
    })?;
    Ok(PartMaps {
        ground_check: None,
        maps: Some(maps),
        guard,
        class_guards,
        souls,
        holders: BTreeSet::new(),
    })
}

/// The bodies a guard's verdict names.
fn in_the_way(found: &[edit::Unsafe], bodies: &[Who]) -> Vec<Id> {
    let named: BTreeSet<Id> = found
        .iter()
        .filter_map(|u| bodies.iter().find(|w| w.soul == u.soul || w.body == u.soul))
        .map(|w| w.body)
        .collect();
    named.into_iter().collect()
}

/// The edit checker's part of an ask, and all it does for one: it copies its town, whose ground is that of every edit
/// committed (`town`), and waits for nothing. The map is prepared from the copy on a thread of its own, so an edit or a
/// set-down that comes meanwhile is checked at once. Its answer always comes: `events` gets one for every ask. False when
/// the clock is gone.
pub(super) fn ask(
    ask: Ask,
    town: Result<sim::walk::town::Town, NoMap>,
    souls: Vec<Who>,
    snapshot: Arc<buildsafe::BodySnapshot>,
    events: &Sender<Event>,
) -> bool {
    let (n, load, lies) = (ask.n, ask.load, ask.lies);
    let back = move |map| {
        Event::Owed(Box::new(Back {
            n,
            load,
            lies,
            map,
            placed: 0,
        }))
    };
    let town = match town {
        Ok(town) => town,
        Err(e) => return events.send(back(Err(e))).is_ok(),
    };
    let to = events.clone();
    let spawned = thread::Builder::new()
        .name("owed-map".into())
        .spawn(move || {
            let began = std::time::Instant::now();
            let map =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match &snapshot.map {
                    Some(source) => prepare(&town, &ask, souls, source, &snapshot),
                    None => Err(NoMap::stale("no walkers' map to add the load to")),
                }));
            let failed = |_| Err(check_jobs::failed(check_jobs::PLACED).into());
            // A served test's large world: the map takes this long to cut.
            #[cfg(debug_assertions)]
            if let Some(ms) = std::env::var("WORLDD_TEST_OWED_SLOW_MS")
                .ok()
                .and_then(|v| v.parse().ok())
            {
                thread::sleep(Duration::from_millis(ms));
            }
            OWED_MAPS.took(u64::try_from(began.elapsed().as_micros()).unwrap_or(u64::MAX));
            let _ = to.send(back(map.unwrap_or_else(failed)));
        });
    match spawned {
        Ok(_) => true,
        Err(e) => {
            let e = NoMap::stale(&format!("no thread to prepare the map: {e}"));
            let map = Err(e);
            let back = Back {
                n,
                load,
                lies,
                map,
                placed: 0,
            };
            events.send(Event::Owed(Box::new(back))).is_ok()
        }
    }
}

impl Clock {
    /// Once a tick, its last commits written: what is owed a map, and the ask that is due, as the health file says.
    pub(super) fn owe_maps(&mut self, now: Micros) {
        self.owe(now);
        OWED_MAPS.owed(self.owed.loads.len(), self.owed.out.is_some());
    }

    /// The loads the tick's parts released that lie elsewhere in the walkers' tree, and the owed map due to be asked
    /// for (again). A tick with no release and nothing owed reads its transfers alone.
    fn owe(&mut self, now: Micros) {
        let (Some(b), true) = (&self.bodies, self.edits.is_some()) else {
            return;
        };
        let live = self.replica.tree();
        for e in self.parts.iter().flat_map(|p| &p.effects) {
            let Body::Transfer(TransferRec::Leave { node, pose, .. }) = &e.body else {
                continue;
            };
            if pose.frame.slot.is_some() || !sim::ground::moves_solid(live, std::slice::from_ref(e))
            {
                continue;
            }
            match lies(live, *node) {
                Some(at) if lies(&b.town.tree, *node) != Some(at) => {
                    self.owed.loads.insert(*node, Owed::new(at, now, true));
                }
                _ => {}
            }
        }
        // What comes and goes by itself: where it stands, while somebody is about or the walkers have it elsewhere yet;
        // and the ground it has left.
        for (id, near) in self.engine.iter().flat_map(|e| e.comes_and_goes()) {
            let (Some(is), Some(has)) = (lies(live, id), lies(&b.town.tree, id)) else {
                continue;
            };
            let owed = is != has && if is.2 { !has.2 } else { near || !has.2 };
            let asked = self.owed.loads.get(&id).is_some_and(|o| o.lies == is);
            if owed && !asked {
                self.owed.loads.insert(id, Owed::new(is, now, false));
            }
        }
        if self.owed.loads.is_empty() {
            self.owed.primed = None;
            return;
        }
        // Taken up, moved by an edit or mapped with another change since: nothing is owed for where it lay.
        let town = &b.town.tree;
        self.owed
            .loads
            .retain(|id, o| lies(live, *id) == Some(o.lies) && lies(town, *id) != Some(o.lies));
        if self.owed.out.is_some() {
            return;
        }
        // One is asked for at a time in the whole world. First the one that has been due longest, then by id: a load whose
        // answers go stale is due again after its pause, so it goes behind every other that was due meanwhile.
        let due = self.owed.loads.iter().filter(|(_, o)| o.due(now, b));
        let Some((load, lies)) = due
            .min_by_key(|(id, o)| (o.at, **id))
            .map(|(id, o)| (*id, o.lies))
        else {
            self.owed.primed = None;
            return;
        };
        let Some(edits) = &self.edits else { return };
        // The bodies are built at a tick's commits when asked for: asked for now and read by the next tick's ask, so
        // the checker's thread waits for none.
        match self.owed.primed {
            None => {
                edits.walkers.want();
                self.owed.primed = Some(self.tick);
                return;
            }
            Some(tick) if tick == self.tick => return,
            // #10418: while another map is made it would only make the two lose each other. It is next.
            Some(_) if edits.maps_asked().0 => return,
            Some(_) => {}
        }
        self.owed.primed = None;
        self.owed.asks += 1;
        let n = self.owed.asks;
        let Some(transfer) = transfer(self.replica.header(), n) else {
            return;
        };
        let ask = Ask {
            n,
            load,
            lies,
            transfer,
            way: way_of(live, load),
        };
        #[cfg(debug_assertions)]
        if std::env::var_os("WORLDD_TEST_MAP").is_some() {
            eprintln!("worldd: test-owed: {} is asked for", show(load));
        }
        edits.turns.borrow_mut().last = false;
        if edits.send(CheckJob::Owed(Box::new(ask))).is_ok() {
            self.edit_job_out();
            self.owed.out = Some(n);
            OWED_MAPS.asked();
        }
    }

    /// An owed map came back, or word that there is none: counted once, and kept for the next tick.
    pub(super) fn owed_back(&mut self, back: Back) {
        if self.owed.out == Some(back.n) {
            self.owed.out = None;
            self.edit_job_back();
            self.owed_back.push(back);
        }
    }

    /// The checker's thread ended: its count is already taken off, and no late answer is counted again.
    pub(super) fn owed_gone(&mut self) {
        self.owed.out = None;
    }

    /// The owed map back since the last tick, installed whole or not at all, for a load still owed it.
    pub(super) fn owed_maps(&mut self, now: Micros) {
        let mut kept = Vec::new();
        let mut backs = std::mem::take(&mut self.owed_back);
        backs.sort_by_key(|b| b.load);
        for mut back in backs {
            let load = back.load;
            // This tick's edits and crews' parts are written by now: the load must lie where its map was cut for in
            // the world as it is, not only as the last tick left it.
            let there = lies(self.replica.tree(), load) == Some(back.lies);
            #[cfg(debug_assertions)]
            if std::env::var_os("WORLDD_TEST_OWED_HELD").is_some() {
                let first = self.owed.out.is_none();
                self.owed.out = there.then_some(back.n);
                if there {
                    if first {
                        eprintln!("worldd: test-owed: the map of {} is held", show(load));
                    }
                    self.owed_back.push(back);
                    continue;
                }
                eprintln!("worldd: test-owed: {} is let go of", show(load));
            }
            let owed = there && self.owed.loads.get(&load).map(|o| o.lies) == Some(back.lies);
            let mut done = owed.then(|| self.owed_map(load, &mut back.map));
            if let Some(Ok(Done::Walked(bases))) = done {
                let n = back.n;
                // #10418: fewer times while others wait for their maps; it is asked for anew behind the next of them.
                let waited_for = self.edits.as_ref().is_some_and(|q| q.maps_asked().1);
                let most = if waited_for {
                    PLACED_BESIDE
                } else {
                    PLACED_MOST
                };
                let sent = back.placed < most
                    && self.edits.as_ref().is_some_and(|edits| {
                        // Kept whole for the surfaces its bodies are placed on: dropped by nobody here.
                        let map = std::mem::replace(&mut back.map, Err(NoMap::stale("sent back")));
                        let back = Back { map, ..back };
                        edits
                            .send(CheckJob::PlaceOwed(Box::new((back, bases))))
                            .is_ok()
                    });
                if sent {
                    if let Some(o) = self.owed.loads.get_mut(&load) {
                        o.placed += 1;
                    }
                    self.edit_job_out();
                    self.owed.out = Some(n);
                    continue;
                }
                done = Some(Err(refused(Refused {
                    op: None,
                    name: "edit.body-stale",
                    detail: sim::controller::BODY_MOVED.into(),
                })));
            }
            // Whatever was not installed is dropped off the clock.
            if let Ok(pm) = &mut back.map {
                kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
            }
            let (Some(done), Some(o)) = (done, self.owed.loads.get_mut(&load)) else {
                continue;
            };
            let Err(no) = done else {
                let placed = o.placed;
                let waited = (now - o.since) / 1_000;
                let refused: Vec<String> =
                    o.refused.iter().map(|(r, n)| format!("{n} {r}")).collect();
                let says = o.says;
                self.owed.loads.remove(&load);
                OWED_MAPS.installed();
                if !says {
                    continue;
                }
                eprintln!(
                    "worldd: carry.map-installed: {} is on the walkers' map where it was let go, after {waited} ms; bodies placed again: {placed}; refused before: {}",
                    show(load),
                    if refused.is_empty() {
                        "never".into()
                    } else {
                        refused.join(", ")
                    },
                );
                continue;
            };
            *o.refused.entry(no.reason.name).or_default() += 1;
            #[cfg(debug_assertions)]
            if std::env::var_os("WORLDD_TEST_MAP").is_some() {
                eprintln!("worldd: test-owed: {}: {}", show(load), no.reason);
            }
            // A stale answer is common and says nothing by itself: said once it has gone on for a while
            // ([`STALE_SAID`]). Something in the way is said at once.
            let stale = no.waits.is_none();
            let (wait, most) = if stale {
                (&mut o.stale, STALE_MOST)
            } else {
                (&mut o.wait, AGAIN_MOST)
            };
            // #10427: what could not be worked out is not asked again at once.
            o.at = now
                + (*wait).max(if no.reason.name == EDIT_FAILED {
                    check_jobs::WAIT
                } else {
                    0
                });
            *wait = (*wait * 2).min(most);
            let say = o.says && !stale || now - o.since >= STALE_SAID;
            let name = no.reason.name;
            o.waits = no.waits.map(|w| (w, now + BLOCKED));
            if say && o.said.insert(name) {
                eprintln!(
                    "worldd: carry.map-owed: {} is not on the walkers' map yet: {}",
                    show(load),
                    no.reason
                );
            }
        }
        if !kept.is_empty()
            && let Some(tx) = &self.edits
        {
            let _ = tx.send(CheckJob::Release(kept));
        }
    }

    fn owed_map(&mut self, load: Id, checked: &mut Result<PartMaps, NoMap>) -> Result<Done, NoMap> {
        let pm = match checked {
            Ok(pm) => pm,
            Err(e) => return Err(std::mem::replace(e, NoMap::stale(""))),
        };
        let none = || NoMap::stale("no walkers to map for");
        let b = self.bodies.as_mut().ok_or_else(none)?;
        let maps = pm.maps.as_mut().ok_or_else(none)?;
        if let Some(bases) = b.check_map_or_walked(maps).map_err(refused)? {
            return Ok(Done::Walked(bases));
        }
        if let Some(o) = self.owed.loads.get_mut(&load) {
            o.placed += maps.here;
        }
        let bodies = buildsafe::judged(pm.souls.clone(), &buildsafe::moving(b));
        pm.commit_verdict(&bodies, &b.classes()).map_err(|e| {
            let by = in_the_way(&e.unsafe_bodies, &bodies);
            let waits = (!prepared_again(e.reason.name)).then(|| Waits {
                ground: Arc::clone(&b.form_map),
                by: by.into_iter().map(|id| (id, stands(b, id))).collect(),
            });
            NoMap {
                reason: e.reason,
                waits,
            }
        })?;
        let mut maps = pm.maps.take().ok_or_else(none)?;
        let part = Arc::clone(&maps.part);
        let checker = maps.checker.take();
        // The world has the load there already: only the map is written.
        b.commit_map(&mut maps, || {
            Ok(sim::edit::Committed {
                part: Arc::clone(&part),
                names: BTreeMap::new(),
            })
        })
        .map_err(refused)?;
        #[cfg(debug_assertions)]
        if std::env::var_os("WORLDD_TEST_MAP").is_some() {
            let others = self.owed.loads.keys().filter(|id| **id != load).count();
            compare(self.replica.tree(), b, load, others);
        }
        if let Some(w) = &self.walkers {
            w.caught_up(part, checker);
        }
        Ok(Done::Installed)
    }
}

/// A served test's look (`WORLDD_TEST_OWN_TOWN`, #9568): whether the checker's own town, once it has taken in the parts
/// up to `edited`, has every piece of ground that one built whole from the world as published has, and no other, for
/// every class. Said once for each such version.
#[cfg(debug_assertions)]
pub(super) fn compare_own(copy: &Replica, edited: u64, own: &sim::walk::town::Town) {
    static SAID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    if std::env::var_os("WORLDD_TEST_OWN_TOWN").is_none()
        // a publisher that is late: that copy holds no ground of the last edits, and a later idle turn looks again
        || copy.version() < edited
        || SAID.swap(edited, std::sync::atomic::Ordering::Relaxed) == edited
    {
        return;
    }
    let doors = sim::links::Doors::new(
        own.doors.header.clone(),
        own.doors.rules.clone(),
        copy.version(),
    );
    let classes: Vec<Size> = [Size::Small, Size::Medium, Size::Large, Size::Giant]
        .into_iter()
        .filter(|s| own.surfaces_for(*s).is_some())
        .collect();
    let mut whole = sim::walk::town::Town::new(copy.tree().frozen(), own.ground, doors)
        .expect("the world's ground");
    whole.prepare_classes(classes.clone()).expect("its classes");
    let (mut pieces, mut differ) = (0, 0);
    for size in classes.into_iter().chain([Size::Standard]) {
        let all = |t: &sim::walk::town::Town| -> Vec<String> {
            let mut out: Vec<String> = t
                .surfaces_for(size)
                .into_iter()
                .flatten()
                .flat_map(|(node, s)| {
                    // One cut again leaves an empty piece at its number (`Map::empty_piece`), which is no ground.
                    let cut = s.pieces().into_iter();
                    cut.filter(|p| !p.triangles.is_empty())
                        .map(move |p| format!("{} {p:?}", show(*node)))
                })
                .collect();
            out.sort();
            out
        };
        let (a, b) = (all(own), all(&whole));
        pieces += b.len();
        differ += usize::from(a != b);
        let only = |a: &[String], b: &[String]| -> Vec<String> {
            let mut only = a.iter().filter(|p| !b.contains(p));
            only.by_ref().take(3).cloned().collect()
        };
        if a != b {
            let (own, whole) = (only(&a, &b), only(&b, &a));
            eprintln!("worldd: test-own-town differs for {size:?}: {own:?}, built whole {whole:?}");
        }
    }
    eprintln!("worldd: test-own-town: at {edited} pieces={pieces} classes that differ={differ}");
}

/// A served test's look (`WORLDD_TEST_MAP`): whether the walkers' map about `load` is the one a start builds from the
/// world as it is, for every class, each 20 mm. `others`: the things still owed theirs, which a start has already.
#[cfg(debug_assertions)]
pub(super) fn compare(live: &Tree, b: &Bodies, load: Id, others: usize) {
    let ground = b.town.ground;
    let doors = sim::links::Doors::new(
        b.town.doors.header.clone(),
        b.town.doors.rules.clone(),
        b.town.doors.next,
    );
    let classes: Vec<Size> = [Size::Small, Size::Medium, Size::Large, Size::Giant]
        .into_iter()
        .filter(|s| b.town.surfaces_for(*s).is_some())
        .collect();
    // Built off the clock's thread, as a start's is.
    let (tree, sizes) = (live.frozen(), classes.clone());
    let fresh = thread::spawn(move || {
        let mut t = sim::walk::town::Town::new(tree, ground, doors).expect("a start's map");
        t.prepare_classes(sizes).expect("its classes");
        t
    })
    .join()
    .expect("a start's map");
    let (_, at, _) = lies(live, load).expect("where it lies");
    let (mut cells, mut shut, mut differ) = (0, 0, 0);
    for size in classes.into_iter().chain([Size::Standard]) {
        let on =
            |t: &sim::walk::town::Town| t.surfaces_for(size).and_then(|s| s.get(&ground)).cloned();
        let (Some(now), Some(then)) = (on(&b.town), on(&fresh)) else {
            continue;
        };
        for i in -150..=150 {
            for k in -150..=150 {
                let p = [at.position.x + i * 20_000, at.position.z + k * 20_000];
                let (a, b) = (now.holds(p), then.holds(p));
                cells += 1;
                shut += usize::from(!b);
                differ += usize::from(a != b);
            }
        }
    }
    eprintln!("worldd: test-map differ={differ} shut={shut} cells={cells} others={others}");
}
