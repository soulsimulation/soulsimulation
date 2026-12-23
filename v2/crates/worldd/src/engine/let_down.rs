//! #9493: a load that hangs in the air with nobody at it ([`F_LEFT_IN_AIR`]) comes down when a place
//! takes it.
//!
//! 1. **A place is looked for beside the clock** ([`Search`]), on a copy of the world and a thread of its own, so a slow
//!    one holds up nothing and never ends the world (#9464), and one that finds none costs the clock next to nothing.
//!    It looks at [`LOOKS`] places at most: straight down, then ring by ring to the load's own length, each judged as a
//!    crew's break-off judges it (`Carry::release_borne`).
//! 2. **The clock takes the first place with nobody in the way**, anywhere between where the load hangs and where it will
//!    lie, and sends one change through the walkers' maps and their guards ([`crate::assembly::Step::LetDown`]): the
//!    load lies there, and its node no longer says it hangs. No crew is made for it and nobody holds it.
//! 3. **Just before it is written** the live world is asked all of it again ([`Engine::still_lets_down`]).
//!
//! The whole world has one search a second at most, the load that has waited longest first; each load has one in 1 s to
//! 60 s, sooner once somebody who was in its way has moved, and none while a restart still owes a crew's load. While
//! somebody is under it no place is taken. One that leans is only counted: setting it upright takes hands.
use super::lowering::{Slow, let_go_at, pose_now};
use super::*;
use replica::kinds::solid::Solid;
use replica::pose::{Frame, Pose, Quat, Support};
use sim::activity::carry::{F_LEFT_IN_AIR, Quad, RESTS_ON, overlap, rest_top, resting_outline};
use sim::ground::scene::Terrain;
use std::collections::VecDeque;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// The most places one search looks at.
const LOOKS: usize = 512;
/// How far apart the rings of places are, µm.
const RING: i64 = 100_000;
/// The most places the clock judges in one tick.
const JUDGED: usize = 8;
/// The shortest time between two searches, µs of world time.
const LOOK_LEAST: Micros = replica::time::MICROS_PER_SECOND;
/// How long a search is waited for, µs of world time: its load is not looked at again before the next start.
const LOST: Micros = 20 * replica::time::MICROS_PER_SECOND;

/// Why a let-down prepared a moment ago is not written: the world is no longer the one its place was found in.
const CHANGED: &str = "carry.let-down-changed";

/// A load that hangs, and when a place is looked for again.
pub(super) struct Hung {
    /// The world time it was let go at.
    pub(super) since: Micros,
    slow: Slow,
    /// When it was looked at last; none before the first time.
    pub(super) looked: Option<Micros>,
    /// It leans: no place is looked for.
    pub(super) leans: bool,
    /// Its search never came back.
    lost: bool,
}

impl Hung {
    pub(super) fn new(since: Micros, now: Micros) -> Hung {
        Hung {
            since,
            slow: Slow::new(0, now),
            looked: None,
            leans: false,
            lost: false,
        }
    }
}

/// A search for places under way.
struct Search {
    load: Id,
    /// Where the load hung then, as its node says it.
    at: Value,
    since: Micros,
    back: Mutex<Receiver<Vec<Place>>>,
}

/// The places a search found that are not tried yet, nearest first, and the bodies met at those that were.
struct Found {
    load: Id,
    at: Value,
    places: VecDeque<Place>,
    near: BTreeSet<Id>,
}

/// What is under way for the loads that hang: one search, the places it found, one let-down sent to be written.
#[derive(Default)]
pub(super) struct LettingDown {
    search: Option<Search>,
    found: Option<Found>,
    going: Option<(Id, Place)>,
    /// When the next search may begin.
    next: Micros,
}

/// The world without a load that hangs, so that its own boxes are nothing it could meet or rest on.
struct Without {
    tree: Tree,
    fixed: Fixed,
}

impl Without {
    /// `tree` without `h`, and its ground's fixed geometry and seated parts as they are then. It reads the whole ground,
    /// so a search does it on its own thread.
    fn of(
        mut tree: Tree,
        mut log: sim::slots::hands::Log,
        loads: &BTreeMap<String, Load>,
        h: &Hanging,
        now: Micros,
    ) -> R<Without> {
        use replica::effects::{Body, Change, ChangeRec, Rest};
        let load = h.carry.board;
        let gone = Body::Changes(vec![ChangeRec {
            change: Change::Remove { node: load },
            rest: Rest::new(),
        }]);
        log.write(&mut tree, now, vec![(load, h.carry.audience, gone)])?;
        let (fixed, _) = fixed_seated(&tree, loads, h.carry.ground)
            .map_err(|e| refusal("carry.ground-unread", e))?;
        Ok(Without { tree, fixed })
    }
}

/// Where a load hangs, on its ground.
struct Hanging {
    carry: Carry,
    lay: (Vec3, Quat),
    /// Its middle there: where a crew's node would be.
    middle: Vec3,
}

/// A place it can lie at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Place {
    at: Vec3,
    /// Its middle, still as high as it hangs, and the height of the ground under it.
    middle: Vec3,
    floor: i64,
}

/// Whether one of the axes of a thing turned `o` stands upright, to a millimetre in a metre.
fn upright(o: Quat) -> bool {
    const UNIT: i64 = 1_000_000;
    [
        Vec3::new(UNIT, 0, 0),
        Vec3::new(0, UNIT, 0),
        Vec3::new(0, 0, UNIT),
    ]
    .into_iter()
    .any(|a| {
        o.rotate(a)
            .is_ok_and(|v| v.x.abs().max(v.z.abs()) <= UNIT / 1000)
    })
}

/// Whether `load` leans where it is.
pub(super) fn leans(tree: &Tree, load: Id) -> bool {
    (tree.handle(load).and_then(|h| tree.node(h)))
        .and_then(|n| n.place())
        .is_some_and(|p| !upright(p.orientation))
}

/// The height of ground `ground` under `at`, in its frame: a floor's own, or the open ground's.
fn floor_under(w: &Without, ground: Id, at: Vec3) -> i64 {
    w.fixed.level().unwrap_or_else(|| {
        let near = [at.x - 1, at.z - 1, at.x + 1, at.z + 1];
        let terrain = Terrain::within(&w.tree, ground, near).ok().flatten();
        Terrain::ground(terrain.as_ref(), at.x, at.z, at.y)
    })
}

impl Hanging {
    /// The load at `middle` over `floor`, as a crew whose node is there would hold it.
    fn over(&self, middle: Vec3, floor: i64) -> Load {
        self.carry.load.at_height(middle.y, floor)
    }

    /// Where it lies set down from `middle`, if it may: nothing at the height it hangs on the way straight across,
    /// nothing under it there but what it comes to rest on, and balanced on that, the ground or a lower box.
    fn place(&self, w: &Without, middle: Vec3) -> Option<Place> {
        let floor = floor_under(w, self.carry.ground, middle);
        let on_floor = |m: Vec3| (Vec3::new(m.x, floor, m.z), Quat::IDENTITY);
        let load = self.over(middle, floor);
        let fixed = w.fixed.seen_from(floor);
        let (_, [low, high]) = load.as_held().ok()?;
        let from = resting_outline(&load, on_floor(self.middle)).ok()?;
        let to = resting_outline(&load, on_floor(middle)).ok()?;
        let top = rest_top(&fixed, &load, on_floor(middle), &[]).ok()?;
        let clear = |q: &Quad, from: i64| fixed.hit_but(q, [from, high], &[]).is_none();
        if !hull(&from, &to).iter().all(|q| clear(q, low + RESTS_ON)) || !clear(&to, top + RESTS_ON)
        {
            return None;
        }
        let here = ((middle, Quat::IDENTITY), Some(floor));
        if !self.carry.release_borne(&w.fixed, Some(here)) {
            return None;
        }
        let on = Vec3::new(middle.x, floor + top, middle.z);
        let (at, _) = load.resting(on, Quat::IDENTITY).ok()?;
        (at.y <= self.lay.0.y).then_some(Place { at, middle, floor })
    }

    /// The places that take it, nearest first, of the [`LOOKS`] nearest.
    fn places(&self, w: &Without) -> Vec<Place> {
        const ROUND: [[i64; 2]; 16] = [
            [1_000_000, 0],
            [0, 1_000_000],
            [-1_000_000, 0],
            [0, -1_000_000],
            [707_107, 707_107],
            [-707_107, 707_107],
            [-707_107, -707_107],
            [707_107, -707_107],
            [923_880, 382_683],
            [382_683, 923_880],
            [-382_683, 923_880],
            [-923_880, 382_683],
            [-923_880, -382_683],
            [-382_683, -923_880],
            [382_683, -923_880],
            [923_880, -382_683],
        ];
        let half = self.carry.load.half;
        let far = 2 * half.x.max(half.y).max(half.z);
        let beside = (1..=far / RING)
            .flat_map(|r| ROUND.map(|[x, z]| [r * RING * x / 1_000_000, r * RING * z / 1_000_000]));
        let m = self.middle;
        std::iter::once([0, 0])
            .chain(beside)
            .take(LOOKS)
            .filter_map(|[x, z]| self.place(w, Vec3::new(m.x + x, m.y, m.z + z)))
            .collect()
    }

    /// Everything it takes up from where it hangs to where it lies at `place`: its outline at both and across, each from
    /// its underside at rest to its top as it hangs. The solids at rest, and how far each reaches up from there.
    fn room(&self, place: &Place) -> R<(Vec<Solid>, i64)> {
        let load = self.over(place.middle, place.floor);
        let node = |m: Vec3| (Vec3::new(m.x, place.floor, m.z), Quat::IDENTITY);
        let from = resting_outline(&load, node(self.middle))?;
        let to = resting_outline(&load, node(place.middle))?;
        let rise = self.lay.0.y - place.at.y;
        let y0 = self.middle.y - load.rest - rise;
        let solid = |ring: Quad| Solid {
            ring,
            y0,
            y1: y0 + 2 * load.rest,
        };
        Ok((hull(&from, &to).into_iter().map(solid).collect(), rise))
    }
}

/// The outlines that cover what `a` sweeps as it goes straight across to `b`: both, and the strip of each side.
fn hull(a: &Quad, b: &Quad) -> Vec<Quad> {
    if a == b {
        return vec![*a];
    }
    let strips = (0..4).filter_map(|i| {
        let j = (i + 1) % 4;
        let (e, d) = (
            [a[j][0] - a[i][0], a[j][1] - a[i][1]],
            [b[i][0] - a[i][0], b[i][1] - a[i][1]],
        );
        let wide = i128::from(e[0]) * i128::from(d[1]) != i128::from(e[1]) * i128::from(d[0]);
        wide.then_some([a[i], a[j], b[j], b[i]])
    });
    [*a, *b].into_iter().chain(strips).collect()
}

impl Engine {
    /// `load` as it hangs on `tree` where its node says it was let go; none when it is anywhere else, its kind states no
    /// load, or it leans.
    fn hanging(&self, tree: &Tree, load: Id) -> Option<Hanging> {
        let n = tree.node(tree.handle(load)?)?;
        if n.slot().is_some() || let_go_at(tree, load)?.0 != pose_now(tree, load)? {
            return None;
        }
        let (ground, at) = (n.parent()?, n.place()?);
        let lay = (at.position, at.orientation);
        if !upright(lay.1) {
            return None;
        }
        let kind = self.loads.for_kind(n.kind().as_str())?;
        let m = lay.1.rotate(kind.middle).ok()?;
        let (header, rules) = (self.header.clone(), self.rules.clone());
        let mut carry = Carry::new(load, load, ground, n.audience(), header, rules);
        carry.load = kind.held_at(Vec3::new(-m.x, -m.y, -m.z), lay.1).ok()?;
        carry.check_released_box(tree, &self.entries, Quat::IDENTITY);
        let middle = lay.0.plus(m).ok()?;
        Some(Hanging { carry, lay, middle })
    }

    /// The world `live` without `h`.
    fn world_without(&self, live: &Tree, h: &Hanging, now: Micros) -> R<Without> {
        let log = sim::slots::hands::Log::new(self.header.clone(), self.rules.clone(), live.next());
        Without::of(live.frozen(), log, &self.loads, h, now)
    }

    /// The bodies anywhere `h` passes on its way to `place`.
    fn in_its_way(
        &self,
        live: &Tree,
        c: &Controller,
        h: &Hanging,
        place: &Place,
        now: Micros,
    ) -> R<BTreeSet<Id>> {
        let (room, rise) = h.room(place)?;
        let by = (&*self.entries, now);
        crate::setdown::descent_blockers(live, by, c, h.carry.ground, &room, rise)
            .map(|v| v.into_iter().collect())
    }

    /// Whether a crew is at `h` or near it, and the bodies straight under it, down to the ground: no place is any good
    /// while either is there, for its way to each begins where it hangs.
    fn under_it(
        &self,
        w: &Without,
        live: &Tree,
        c: &Controller,
        h: &Hanging,
        now: Micros,
    ) -> R<(bool, BTreeSet<Id>)> {
        let (middle, floor) = (h.middle, floor_under(w, h.carry.ground, h.middle));
        let on = Vec3::new(middle.x, floor, middle.z);
        let (at, _) = h.carry.load.resting(on, Quat::IDENTITY)?;
        let at = Vec3::new(at.x, at.y.min(h.lay.0.y), at.z);
        let below = Place { at, middle, floor };
        let crew = self.other_hands(live, h, &below)?;
        Ok((crew, self.in_its_way(live, c, h, &below, now)?))
    }

    /// Whether a crew has the load `h` in its hands or is about to, or has another on its way near `h`'s to `place`.
    fn other_hands(&self, live: &Tree, h: &Hanging, place: &Place) -> R<bool> {
        let load = h.carry.board;
        let (room, _) = h.room(place)?;
        let in_slot =
            |a: &Id| crate::assembly::in_slot(live, *a, sim::activity::carry::SLOT) == Some(load);
        let near = |k: &Carry| {
            let node = || Some(live.node(live.handle(k.activity)?)?.place()?.position);
            let at = (k.hoist.map(|h| h.at.0))
                .or_else(|| k.track.last().map(|t| t.1))
                .or_else(node);
            let reach = 2 * k.load.half.x.max(k.load.half.y).max(k.load.half.z);
            at.is_none_or(|p| {
                let square = [[-1, -1], [1, -1], [1, 1], [-1, 1]]
                    .map(|[x, z]: [i64; 2]| [p.x + x * reach, p.z + z * reach]);
                room.iter().any(|s| overlap(&s.ring, &square))
            })
        };
        let lifts = self.carry_commits.values().map(|l| &l.0);
        let mut carries = self.active_and_pending().map(|(_, k)| k).chain(lifts);
        Ok(self.taking.keys().any(in_slot)
            || carries.any(|k| k.board == load || (k.ground == h.carry.ground && near(k))))
    }

    /// #9493: looks for a place for one of the loads that hang, or takes the first one found with nobody in the way.
    pub(super) fn let_down(&mut self, live: &Tree, c: &Controller, now: Micros) {
        if self.in_air.down.going.is_some() {
            return;
        }
        if let Some(s) = self.in_air.down.search.take() {
            let back = s.back.lock().unwrap_or_else(|e| e.into_inner());
            // A lockstep clock waits for every result it asked another thread for, so two runs write the same records.
            let got = if self.lockstep {
                back.recv().map_err(|_| TryRecvError::Disconnected)
            } else {
                back.try_recv()
            };
            drop(back);
            match got {
                Err(TryRecvError::Empty) if now <= s.since + LOST => {
                    self.in_air.down.search = Some(s);
                    return;
                }
                Err(TryRecvError::Empty) => {
                    eprintln!("worldd: {} hangs, and its search is lost", show(s.load));
                    if let Some(k) = self.in_air.loads.get_mut(&s.load) {
                        k.lost = true;
                    }
                }
                // A thread that ended without a word found none.
                got => {
                    self.in_air.down.found = Some(Found {
                        load: s.load,
                        at: s.at,
                        places: got.unwrap_or_default().into(),
                        near: BTreeSet::new(),
                    });
                }
            }
        }
        if let Some(f) = self.in_air.down.found.take() {
            self.try_places(live, c, f, now);
            return;
        }
        if now < self.in_air.down.next || self.restart_owes() {
            return;
        }
        // The one looked at longest ago, first of all one never looked at.
        let due = (self.in_air.loads.iter())
            .filter(|(_, k)| !k.leans && !k.lost && k.slow.due(c, now))
            .min_by_key(|(id, k)| (k.looked, k.since, **id))
            .map(|(id, _)| *id);
        if let Some(load) = due {
            self.in_air.down.next = now + LOOK_LEAST;
            if let Err(r) = self.look_for(live, load, now) {
                eprintln!("worldd: no place is looked for {}: {r}", show(load));
            }
            if let Some(k) = self.in_air.loads.get_mut(&load) {
                k.looked = Some(now);
                k.slow.judged(c, &BTreeSet::new(), now);
            }
        }
    }

    /// Begins a search for `load`.
    fn look_for(&mut self, live: &Tree, load: Id, now: Micros) -> R<()> {
        let (Some(h), Some(at)) = (self.hanging(live, load), pose_now(live, load)) else {
            return Ok(());
        };
        let (tree, loads) = (live.frozen(), self.loads.clone());
        let log = sim::slots::hands::Log::new(self.header.clone(), self.rules.clone(), tree.next());
        let (tx, rx) = channel();
        std::thread::Builder::new()
            .name("let-down-search".into())
            .spawn(move || {
                #[cfg(debug_assertions)]
                test_slow(load);
                let places = match Without::of(tree, log, &loads, &h, now) {
                    Ok(w) => h.places(&w),
                    Err(r) => {
                        eprintln!("worldd: no place is found for {}: {r}", show(load));
                        Vec::new()
                    }
                };
                let _ = tx.send(places);
            })
            .map_err(|e| refusal("carry.no-thread", e.to_string()))?;
        self.in_air.down.search = Some(Search {
            load,
            at,
            // From how far the clock has got (#8305): a world behind it runs its owed ticks back to back.
            since: self.opened(now),
            back: Mutex::new(rx),
        });
        Ok(())
    }

    /// Sends `f`'s load to the first of its places that still takes it with nobody in the way, [`JUDGED`] a tick.
    fn try_places(&mut self, live: &Tree, c: &Controller, mut f: Found, now: Micros) {
        let load = f.load;
        // Nothing takes it: the live world need not be read for that.
        if f.places.is_empty() && f.near.is_empty() {
            return;
        }
        let still = pose_now(live, load).is_some_and(|at| at == f.at);
        let Some(h) = self.hanging(live, load).filter(|_| still) else {
            return;
        };
        let read = (self.world_without(live, &h, now))
            .and_then(|w| Ok((self.under_it(&w, live, c, &h, now)?, w)));
        let ((crew, under), w) = match read {
            Ok(read) => read,
            Err(r) => {
                eprintln!("worldd: {} is not let down: {r}", show(load));
                return;
            }
        };
        eprintln!(
            "TRIAL at {now}: {} places, first {:?}; crew {crew}, under {under:?}",
            f.places.len(),
            f.places.iter().take(4).map(|p| p.at).collect::<Vec<_>>()
        );
        if crew || !under.is_empty() {
            f.near.extend(under);
            f.places.clear();
        }
        for _ in 0..JUDGED {
            let Some(place) = f.places.pop_front() else {
                if let Some(k) = self.in_air.loads.get_mut(&load) {
                    k.slow.watch(c, &f.near);
                }
                return;
            };
            match self.takes_it(&w, live, c, &h, &place, now) {
                Ok(()) => match self.down_to(live, &h, &place, now) {
                    Ok(effects) => {
                        self.carry_ready.push(crate::assembly::Ready {
                            by: None,
                            activity: load,
                            step: crate::assembly::Step::LetDown,
                            effects,
                            holders: Vec::new(),
                        });
                        self.in_air.down.going = Some((load, place));
                        break;
                    }
                    Err(r) => eprintln!("worldd: {} is not let down: {r}", show(load)),
                },
                Err((why, bodies)) => {
                    eprintln!(
                        "TRIAL place {:?} refused at {now}: {why}; bodies {bodies:?}",
                        place.at
                    );
                    f.near.extend(bodies);
                }
            }
        }
        // The rest is for the next tick, or for when this one is refused.
        self.in_air.down.found = Some(f);
    }

    /// Whether `h` may go down to `place` as the world is now: no crew has it or is about to, nor another load near it;
    /// the place bears it at the same height with nothing new on it or on the way; and nobody is in the way. Else why,
    /// and who.
    fn takes_it(
        &self,
        w: &Without,
        live: &Tree,
        c: &Controller,
        h: &Hanging,
        place: &Place,
        now: Micros,
    ) -> Result<(), (Refusal, BTreeSet<Id>)> {
        let none = |r: Refusal| (r, BTreeSet::new());
        if h.place(w, place.middle) != Some(*place) {
            return Err(none(refusal(CHANGED, "the place is not as it was")));
        }
        if self.other_hands(live, h, place).map_err(none)? {
            return Err(none(refusal(CHANGED, "a crew is at it or near it")));
        }
        let bodies = self.in_its_way(live, c, h, place, now).map_err(none)?;
        if bodies.is_empty() {
            Ok(())
        } else {
            Err((refusal(CHANGED, "somebody is in the way"), bodies))
        }
    }

    /// The one part that lets `h` down to `place`: its new pose, and its node no longer says it hangs.
    fn down_to(&self, live: &Tree, h: &Hanging, place: &Place, now: Micros) -> R<Vec<Effect>> {
        use replica::effects::{Body, Change, ChangeRec, Rest};
        let (load, ground) = (h.carry.board, h.carry.ground);
        let on = Frame {
            node: ground,
            slot: None,
        };
        let moved = Change::Reparent {
            node: load,
            from: on,
            pose: Pose {
                frame: on,
                position: place.at,
                orientation: h.lay.1,
                support: Support::Surface {
                    surface: ground,
                    height: 0,
                },
            },
        };
        let hangs_no_more = Change::Set {
            node: load,
            field: F_LEFT_IN_AIR,
            to: Value::Array(Vec::new()),
            by: None,
        };
        let changes = [moved, hangs_no_more].map(|change| ChangeRec {
            change,
            rest: Rest::new(),
        });
        let part = vec![(load, h.carry.audience, Body::Changes(changes.to_vec()))];
        let mut tree = live.frozen();
        let (header, rules) = (self.header.clone(), self.rules.clone());
        let mut log = sim::slots::hands::Log::new(header, rules, tree.next());
        log.write(&mut tree, now, part)?;
        Ok(log.parts.drain(..).flatten().collect())
    }

    /// Asked of the live world just before `r`, a let-down, is written: whether its load still goes down to its place.
    pub fn still_lets_down(
        &self,
        live: &Tree,
        c: &Controller,
        r: &crate::assembly::Ready,
        now: Micros,
    ) -> R<()> {
        let gone = || refusal(CHANGED, "it hangs there no more");
        let (load, place) = (self.in_air.down.going.as_ref())
            .filter(|(load, _)| *load == r.activity)
            .ok_or_else(gone)?;
        let h = self.hanging(live, *load).ok_or_else(gone)?;
        let w = self.world_without(live, &h, now)?;
        self.takes_it(&w, live, c, &h, place, now)
            .map_err(|(why, _)| why)
    }

    /// A let-down was written, or refused: then the next of its places is tried.
    pub(super) fn let_down_written(&mut self, r: &crate::assembly::Ready, written: bool) {
        self.retried.remove(&r.activity);
        eprintln!(
            "TRIAL written {written}: {:?}",
            self.in_air.down.going.as_ref().map(|g| g.1.at)
        );
        self.in_air.down.going = None;
        if written {
            self.in_air.down.found = None;
            self.in_air.loads.remove(&r.activity);
            eprintln!("worldd: {} hung in the air and lies now", show(r.activity));
        }
    }
}

/// A debug build's slow search: `WORLDD_TEST_SEARCH_MS` is `<ms>`, or `<ms>@<load>` for one load only.
#[cfg(debug_assertions)]
fn test_slow(load: Id) {
    let Ok(v) = std::env::var("WORLDD_TEST_SEARCH_MS") else {
        return;
    };
    let (ms, only) = v.split_once('@').map_or((&*v, None), |(m, l)| (m, Some(l)));
    if only.is_none_or(|l| l == show(load))
        && let Ok(ms) = ms.parse()
    {
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }
}
