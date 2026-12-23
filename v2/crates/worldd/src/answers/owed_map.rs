//! #9369: a load put down with no walkers' map gets its map from the world as it then is.
//!
//! An ordinary set-down is written with the map prepared from it. A release nobody can wait for (the last carrier
//! retires or its client is gone, a landing no checker could map) is written at once, so the world has a solid the
//! walkers go through until a restart reads it. Every release passes [`Clock::owe_maps`] at its tick's end, whoever
//! wrote it: one whose load lies elsewhere in the walkers' tree is owed its map. The map is cut off the clock, judged
//! by the guard every edit's is, and installed only while the load still lies there on the same map with nobody buried
//! or cut off by it. Else nothing is installed and it is asked again. No body and no load is moved for it.
use super::*;
use replica::tree::{Place, Tree};
use replica::world_model::show;

/// How soon a map refused or gone stale is asked again: at first, and at most (each refusal doubles it).
const AGAIN: Micros = 50_000;
const AGAIN_MOST: Micros = 2_000_000;

/// Where a thing lies: its frame's node and its place in it, in no slot.
type Lies = (Id, Place);

pub(super) struct Owed {
    lies: Lies,
    /// Its asks out at the checker: one at a time.
    out: bool,
    at: Micros,
    wait: Micros,
    /// The last reason said, so a wait is named once.
    said: Option<&'static str>,
}

/// The releases still owed their map, and the asks sent so far, which number their transfers.
#[derive(Default)]
pub(super) struct Owing {
    loads: BTreeMap<Id, Owed>,
    asks: u64,
}

/// One owed map asked of the edit checker: the load, where it lies, the transfer its part is written as (in no log),
/// and the replica's version when asked.
pub(super) struct Ask {
    pub load: Id,
    pub lies: Lies,
    pub transfer: Id,
    pub planned: u64,
}

pub(super) type Back = (Id, Result<PartMaps, crate::setdown::PartRefusal>);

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
    Some((n.parent()?, n.place()?))
}

/// The load put where it lies, as a release's own transfer writes it, numbered from `next`.
fn part(header: &replica::effects::Header, ask: &Ask, next: u64) -> R<Part> {
    let (on, place) = ask.lies;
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
    part_of(
        header,
        &[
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
        ],
    )
}

/// Whether the checker's town already has the load there: it was built whole from the published copy, and would show no
/// change to guard.
pub(super) fn unseen(town: &sim::walk::town::Town, ask: &Ask) -> bool {
    lies(&town.tree, ask.load) == Some(ask.lies)
}

/// Off the clock: the ground with the load on it and G2's guard on that change, both from the checker's own town, whose
/// tree has the load where the walkers' has it. The published copy already has it at rest and would show no change.
pub(super) fn prepare(
    town: &sim::walk::town::Town,
    ask: &Ask,
    souls: Vec<sim::edit::safety::Who>,
    source: &buildsafe::MapBasis,
    snapshot: &buildsafe::BodySnapshot,
) -> Result<PartMaps, crate::setdown::PartRefusal> {
    let header = &town.doors.header;
    let p = part(header, ask, town.doors.next)?;
    let bodies = buildsafe::judged(souls.clone(), &snapshot.bodies);
    let known = sim::edit::safety::Known::of(town);
    let (guard, class_guards, found) = sim::edit::safety::check_on_classes(
        &town.tree,
        header,
        &p,
        &bodies,
        &known,
        &snapshot.classes,
    )
    .map_err(|detail| Refusal {
        name: "part.unsafe-check",
        detail,
    })?;
    crate::setdown::part_verdict(&found)?;
    let maps = buildsafe::PreparedMaps::prepare_on(
        &town.tree,
        header,
        Arc::new(p),
        source,
        &snapshot.movers,
    )
    .map_err(|r| Refusal {
        name: r.name,
        detail: r.detail,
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

impl Clock {
    /// Once a tick, its last commits written: the loads its parts released that lie elsewhere in the walkers' tree,
    /// and the owed maps due to be asked (again). A tick with no release and nothing owed reads its transfers alone.
    pub(super) fn owe_maps(&mut self, now: Micros) {
        let (Some(b), true) = (&self.bodies, self.edits.is_some()) else {
            return;
        };
        let live = self.replica.tree();
        for e in self.parts.iter().flat_map(|p| &p.effects) {
            let Body::Transfer(TransferRec::Leave { node, pose, .. }) = &e.body else {
                continue;
            };
            if pose.frame.slot.is_some()
                || !sim::ground::moves_solid(live, std::slice::from_ref(e))
            {
                continue;
            }
            match lies(live, *node) {
                Some(at) if lies(&b.town.tree, *node) != Some(at) => {
                    let out = self.owed.loads.get(node).is_some_and(|o| o.out);
                    self.owed.loads.insert(
                        *node,
                        Owed {
                            lies: at,
                            out,
                            at: now,
                            wait: AGAIN,
                            said: None,
                        },
                    );
                }
                _ => {}
            }
        }
        if self.owed.loads.is_empty() {
            return;
        }
        // Taken up, moved by an edit or mapped with another change since: nothing is owed for where it lay.
        let town = &b.town.tree;
        self.owed
            .loads
            .retain(|id, o| lies(live, *id) == Some(o.lies) && lies(town, *id) != Some(o.lies));
        let due: Vec<(Id, Lies)> = self
            .owed
            .loads
            .iter()
            .filter(|(_, o)| !o.out && o.at <= now)
            .map(|(id, o)| (*id, o.lies))
            .collect();
        let planned = self.replica.version();
        for (load, lies) in due {
            self.owed.asks += 1;
            let Some(transfer) = transfer(self.replica.header(), self.owed.asks) else {
                return;
            };
            let ask = Ask {
                load,
                lies,
                transfer,
                planned,
            };
            let sent = self
                .edits
                .as_ref()
                .is_some_and(|tx| tx.send(CheckJob::Owed(Box::new(ask))).is_ok());
            if !sent {
                return;
            }
            self.edit_job_out();
            if let Some(o) = self.owed.loads.get_mut(&load) {
                o.out = true;
            }
        }
    }

    /// The owed maps back since the last tick, each installed whole or not at all.
    pub(super) fn owed_maps(&mut self, now: Micros) {
        let mut kept = Vec::new();
        for (load, mut checked) in std::mem::take(&mut self.owed_back) {
            let done = self.owed_map(load, &mut checked);
            // Whatever was not installed is dropped off the clock.
            if let Ok(pm) = &mut checked {
                kept.extend(pm.maps.as_mut().map(|m| std::mem::take(&mut m.surfaces)));
            }
            let Some(o) = self.owed.loads.get_mut(&load) else {
                continue;
            };
            o.out = false;
            match done {
                Ok(()) => {
                    self.owed.loads.remove(&load);
                    eprintln!(
                        "worldd: carry.map-installed: {} is on the walkers' map where it was let go",
                        show(load)
                    );
                }
                Err(r) => {
                    o.at = now + o.wait;
                    o.wait = (o.wait * 2).min(AGAIN_MOST);
                    if !prepared_again(r.name) && o.said != Some(r.name) {
                        o.said = Some(r.name);
                        eprintln!(
                            "worldd: carry.map-owed: {} is not on the walkers' map yet: {r}",
                            show(load)
                        );
                    }
                }
            }
        }
        if !kept.is_empty()
            && let Some(tx) = &self.edits
        {
            let _ = tx.send(CheckJob::Release(kept));
        }
    }

    fn owed_map(
        &mut self,
        load: Id,
        checked: &mut Result<PartMaps, crate::setdown::PartRefusal>,
    ) -> R<()> {
        let stale = |detail: &str| Refusal {
            name: "edit.stale",
            detail: detail.into(),
        };
        let pm = checked.as_mut().map_err(|e| e.reason.clone())?;
        let b = self
            .bodies
            .as_mut()
            .ok_or_else(|| stale("no walkers to map for"))?;
        let maps = pm.maps.as_ref().ok_or_else(|| stale("no map"))?;
        // The map was cut for the load where it lay when it was asked. It must lie there still.
        let cut = maps.part.effects.iter().find_map(|e| match &e.body {
            Body::Transfer(TransferRec::Leave { node, pose, .. }) if *node == load => Some((
                pose.frame.node,
                Place {
                    position: pose.position,
                    orientation: pose.orientation,
                    support: pose.support,
                },
            )),
            _ => None,
        });
        if cut.is_none() || lies(self.replica.tree(), load) != cut {
            return Err(stale("the load lies elsewhere now"));
        }
        let refused = |r: Refused| Refusal {
            name: r.name,
            detail: r.detail,
        };
        b.check_map(maps).map_err(refused)?;
        let bodies = buildsafe::judged(pm.souls.clone(), &buildsafe::moving(b));
        pm.commit_verdict(&bodies, &b.classes())
            .map_err(|e| e.reason)?;
        let mut maps = pm.maps.take().ok_or_else(|| stale("no map"))?;
        let part = Arc::clone(&maps.part);
        let checker = maps.checker.take();
        // The world has the load there already: only the map is written.
        b.commit_map(maps, || {
            Ok(sim::edit::Committed {
                part: Arc::clone(&part),
                names: BTreeMap::new(),
            })
        })
        .map_err(refused)?;
        #[cfg(debug_assertions)]
        if std::env::var_os("WORLDD_TEST_MAP").is_some() {
            compare(self.replica.tree(), b, load);
        }
        if let Some(w) = &self.walkers {
            w.caught_up(part, checker);
        }
        Ok(())
    }
}

/// A served test's look (`WORLDD_TEST_MAP`): whether the walkers' map about `load` is the one a start builds from the
/// world as it is, for every class, each 20 mm.
#[cfg(debug_assertions)]
fn compare(live: &Tree, b: &Bodies, load: Id) {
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
    let (_, at) = lies(live, load).expect("where it lies");
    let (mut cells, mut shut, mut differ) = (0, 0, 0);
    for size in classes.into_iter().chain([Size::Standard]) {
        let on = |t: &sim::walk::town::Town| t.surfaces_for(size).and_then(|s| s.get(&ground)).cloned();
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
    eprintln!("worldd: test-map differ={differ} shut={shut} cells={cells}");
}
