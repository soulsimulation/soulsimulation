//! One exact landing's map answer, for integration with the pending no-grip release (#9360).
//! Nothing here lowers a load or grants permission to move it. The owner must keep the
//! original occupied volume until a current physical check and this check both pass.
use super::*;
use crate::assembly::{Ready, Step};
use replica::tree::{Moved, Place};
use sim::edit::safety::Who;

type Kinds = BTreeMap<String, replica::world_model::Kind>;

#[derive(PartialEq)]
struct Source {
    // Also catches a reparent or field change that was subsequently reversed.
    changed: u64,
    parent: Id,
    slot: Option<u64>,
    kind: Name,
    pose: Place,
    motion: Option<Moved>,
    fields: BTreeMap<u64, Value>,
}

impl Source {
    fn read(live: &Replica, id: Id) -> Option<Self> {
        let node = live.tree().node(live.tree().handle(id)?)?;
        Some(Self {
            changed: *live.changed_at().get(&id)?,
            parent: node.parent()?,
            slot: node.slot(),
            kind: node.kind().clone(),
            pose: node.place()?,
            motion: node.moved(),
            fields: node.fields().clone(),
        })
    }
}

/// A new allocation for every submission, even another pickup of the same load.
/// No serial number is read back from a log or accepted from a caller.
struct Attempt {
    ready: Ready,
    board: Id,
    planned: u64,
    source: Source,
    crew: Source,
    frames: Vec<(Id, u64)>,
    map: Arc<sim::ground::Versions>,
    unmapped: u64,
    until: Micros,
}

#[derive(Default)]
pub(super) struct Pending(Option<Arc<Attempt>>);

impl Attempt {
    fn still_held(&self, live: &Replica) -> bool {
        live.version() >= self.planned
            && Source::read(live, self.board).as_ref() == Some(&self.source)
            && Source::read(live, self.ready.activity).as_ref() == Some(&self.crew)
            && self
                .frames
                .iter()
                .all(|(id, v)| live.changed_at().get(id) == Some(v))
    }
}

pub(super) struct Work(Arc<Attempt>);

pub(super) struct Answer {
    attempt: Arc<Attempt>,
    prepared: Option<PartMaps>,
    observers: Vec<Who>,
    moving: Vec<Who>,
    classes: BTreeMap<Id, Size>,
}

impl Pending {
    /// The pending load owns this slot. Dropping the slot, including on restart, revokes it.
    /// Replacing it retires the previous attempt even if the replacement is invalid.
    pub(super) fn issue(
        &mut self,
        live: &Replica,
        bodies: &Bodies,
        unmapped: u64,
        ready: Ready,
        until: Micros,
    ) -> Option<Work> {
        self.0 = None;
        if ready.step != Step::GenericLanding || !ready.holders.is_empty() {
            return None;
        }
        let mut transfers = ready.effects.iter().filter_map(|e| match &e.body {
            Body::Transfer(t) => Some(t),
            _ => None,
        });
        let (
            Some(TransferRec::Leave {
                transfer,
                node,
                lineage,
                zone,
                pose,
            }),
            Some(TransferRec::Arrive {
                transfer: arrive,
                carried,
            }),
            None,
        ) = (transfers.next(), transfers.next(), transfers.next())
        else {
            return None;
        };
        let board = *node;
        let source = Source::read(live, board)?;
        if transfer != arrive
            || !carried.is_empty()
            || *lineage != live.header().lineage
            || *zone != live.header().zone
            || source.parent != ready.activity
            || source.slot.is_none()
            || pose.frame.slot.is_some()
        {
            return None;
        }
        let frames = live
            .path(ready.activity)?
            .into_iter()
            .skip(1)
            .map(|id| Some((id, *live.changed_at().get(&id)?)))
            .collect::<Option<_>>()?;
        let attempt = Arc::new(Attempt {
            frames,
            crew: Source::read(live, ready.activity)?,
            ready,
            board,
            planned: live.version(),
            source,
            map: Arc::clone(&bodies.form_map),
            unmapped,
            until,
        });
        self.0 = Some(Arc::clone(&attempt));
        Some(Work(attempt))
    }

    /// None for a reply to a different attempt. Some(None) consumes a failed or stale
    /// check. On success the maps still have their surfaces and belong to this commit only.
    pub(super) fn take(
        &mut self,
        answer: Answer,
        live: &Replica,
        bodies: Option<&Bodies>,
        kinds: &Kinds,
        unmapped: u64,
        now: Micros,
    ) -> Option<Option<(Ready, buildsafe::PreparedMaps)>> {
        if !Arc::ptr_eq(self.0.as_ref()?, &answer.attempt) {
            return None;
        }
        self.0 = None;
        let request = Arc::clone(&answer.attempt);
        Some(
            bodies
                .and_then(|b| answer.current(live, b, kinds, unmapped, now))
                .map(|maps| (request.ready.clone(), maps)),
        )
    }
}

impl Work {
    pub(super) fn ready(&self) -> &Ready {
        &self.0.ready
    }

    /// Off clock, at the part checker's reply boundary. Use the same snapshot and
    /// prepared part as the checker. No maps or frozen copy are kept by the request.
    pub(super) fn answer(
        self,
        checked_on: &Replica,
        (returned, checked): PartChecked,
        snapshot: &buildsafe::BodySnapshot,
    ) -> Answer {
        let prepared = checked.ok().flatten().filter(|pm| {
            if !self.0.still_held(checked_on)
                || returned.by != self.ready().by
                || returned.activity != self.ready().activity
                || returned.step != self.ready().step
                || returned.holders != self.ready().holders
                || returned.effects != self.ready().effects
            {
                return false;
            }
            let Some(m) = &pm.maps else {
                return false;
            };
            if !pm.holders.is_empty() || !Arc::ptr_eq(&self.0.map, &m.before) {
                return false;
            }
            let mut effects = self.ready().town_part();
            if effects.len() != m.part.effects.len() {
                return false;
            }
            for (e, actual) in effects.iter_mut().zip(&m.part.effects) {
                // The worker assigns log positions on its own replica.
                e.envelope.sequence = actual.envelope.sequence;
            }
            effects == m.part.effects
        });
        let moving = snapshot.bodies.as_ref().clone();
        let observers = prepared
            .as_ref()
            .map(|pm| buildsafe::judged(pm.souls.clone(), &moving))
            .unwrap_or_default();
        Answer {
            attempt: self.0,
            prepared,
            observers,
            moving,
            classes: snapshot.classes.clone(),
        }
    }
}

impl Answer {
    fn current(
        self,
        live: &Replica,
        bodies: &Bodies,
        kinds: &Kinds,
        unmapped: u64,
        now: Micros,
    ) -> Option<buildsafe::PreparedMaps> {
        let a = &self.attempt;
        let pm = self.prepared?;
        if now >= a.until
            || a.unmapped != unmapped
            || !Arc::ptr_eq(&a.map, &bodies.form_map)
            || !a.still_held(live)
        {
            return None;
        }
        let moving = buildsafe::moving(bodies);
        let observers = buildsafe::judged(buildsafe::souls(live, kinds), &moving);
        let classes = bodies.classes();
        // Moving bodies are always judged anew, including their next corner.
        // Only those on a replaced surface need a certified rebind. Tree-only
        // people have no controller certificate, so keep those exact.
        let owners = |rows: &[Who]| {
            rows.iter()
                .map(|w| (w.body, w.soul))
                .collect::<BTreeSet<_>>()
        };
        let controlled = owners(&moving);
        let tree_only = |rows: &[Who]| {
            rows.iter()
                .filter(|w| !controlled.contains(&(w.body, w.soul)))
                .cloned()
                .collect::<Vec<_>>()
        };
        if controlled != owners(&self.moving)
            || tree_only(&observers) != tree_only(&self.observers)
            || classes != self.classes
        {
            return None;
        }
        pm.commit_verdict(&observers, &classes).ok()?;
        let maps = pm.maps?;
        bodies.check_map(&maps).ok()?;
        Some(maps)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fixture {
        live: Replica,
        kinds: Kinds,
        bodies: Bodies,
        ready: Ready,
    }

    impl Fixture {
        fn new() -> Self {
            let (live, rules, ground, ready) = engine::release_map_fixture();
            let mut town = sim::walk::town::Town::new(
                live.tree().frozen(),
                ground,
                sim::links::Doors::new(live.header().clone(), rules.clone(), live.version()),
            )
            .unwrap();
            town.prepare_classes([Size::Large]).unwrap();
            let bodies = Bodies::new(town, 50_000).unwrap();
            Self {
                live,
                kinds: rules.kinds,
                bodies,
                ready,
            }
        }

        fn issue(&self, pending: &mut Pending) -> Work {
            pending
                .issue(&self.live, &self.bodies, 7, self.ready.clone(), 90)
                .expect("one final transfer")
        }

        fn check(&self, work: Work) -> Answer {
            self.check_with(work, |_, _| {})
        }
        fn check_with(&self, work: Work, change: impl FnOnce(&mut Ready, &mut PartMaps)) -> Answer {
            let b = &self.bodies;
            let live = &self.live;
            let mut effects = work.ready().town_part();
            for (k, e) in effects.iter_mut().enumerate() {
                e.envelope.sequence = live.version() + k as u64;
            }
            let part = Arc::new(part_of(live.header(), &effects).unwrap());
            let source = buildsafe::MapBasis {
                version: live.version(),
                ground: b.town.ground,
                stamp: Arc::clone(&b.form_map),
                basis: b.town.basis(),
            };
            let snapshot = buildsafe::BodySnapshot {
                classes: b.classes(),
                bodies: Arc::new(buildsafe::moving(b)),
                movers: b
                    .runner
                    .controller
                    .ids()
                    .filter_map(|id| b.runner.controller.build_basis(id))
                    .collect(),
                ..Default::default()
            };
            let souls = buildsafe::souls(live, &self.kinds);
            assert!(!souls.is_empty());
            let known = sim::edit::safety::Known::of(&b.town);
            let (guard, class_guards, v) = sim::edit::safety::check_on_classes(
                live.tree(),
                live.header(),
                &part,
                &buildsafe::judged(souls.clone(), &snapshot.bodies),
                &known,
                &snapshot.classes,
            )
            .unwrap();
            assert!(v.is_empty(), "{v:?}");
            let maps = buildsafe::PreparedMaps::prepare_part(live, part, &source, &snapshot.movers)
                .unwrap();
            let mut pm = PartMaps {
                ground_check: None,
                maps: Some(maps),
                guard,
                class_guards,
                souls,
                holders: BTreeSet::new(),
            };
            let mut returned = work.ready().clone();
            change(&mut returned, &mut pm);
            work.answer(live, (returned, Ok(Some(pm))), &snapshot)
        }

        fn consume(&self, p: &mut Pending, a: Answer) -> Option<bool> {
            p.take(a, &self.live, Some(&self.bodies), &self.kinds, 7, 89)
                .map(|m| m.is_some())
        }
    }

    #[test]
    fn i9369_a_final_answer_is_one_use_and_local_to_this_pickup() {
        let f = Fixture::new();
        let mut slot = Pending::default();
        let first = f.issue(&mut slot);
        let current = f.issue(&mut slot);
        assert_eq!(f.consume(&mut slot, f.check(first)), None);
        let duplicate = Work(Arc::clone(&current.0));
        let a = f.check(current);
        assert_eq!(f.consume(&mut slot, a), Some(true));
        assert_eq!(f.consume(&mut slot, f.check(duplicate)), None);
        let late = f.check(f.issue(&mut slot));
        let mut restored = Pending::default();
        let fresh = f.issue(&mut restored);
        assert_eq!(f.consume(&mut restored, late), None);
        assert_eq!(f.consume(&mut restored, f.check(fresh)), Some(true));
    }

    #[test]
    fn i9369_changed_people_material_and_maps_retire_the_answer() {
        let f = Fixture::new();
        let mut slot = Pending::default();
        for case in 0..10 {
            let mut a = f.check(f.issue(&mut slot));
            let mut time = 89;
            let mut unmapped = 7;
            let mut b = Some(&f.bodies);
            let mut kinds = &f.kinds;
            let missing = Kinds::new();
            match case {
                0 => time += 1,
                1 => unmapped += 1,
                2 => b = None,
                3 => kinds = &missing,
                4 => a.prepared.as_mut().unwrap().maps = None,
                5 => {
                    a.classes.insert(a.observers[0].body, Size::Large);
                }
                6 => a.observers[0].pose.position.x += 1,
                7 => a.moving.push(a.observers[0].clone()),
                8 => {
                    a.prepared.as_mut().unwrap().maps.as_mut().unwrap().before =
                        Arc::new((*f.bodies.form_map).clone())
                }
                9 => {
                    a.observers.pop();
                }
                _ => unreachable!(),
            }
            assert!(
                matches!(slot.take(a, &f.live, b, kinds, unmapped, time), Some(None)),
                "case {case}"
            );
            assert!(slot.0.is_none());
        }
    }
    #[test]
    fn i9369_no_preview_or_mismatched_transfer_can_clear_a_final_landing() {
        let f = Fixture::new();
        let mut p = Pending::default();
        for case in 0..7 {
            let w = f.issue(&mut p);
            let a = f.check_with(w, |returned, pm| match case {
                0 => returned.step = Step::Probe,
                1 => returned.by = Some((returned.activity, returned.activity)),
                2 => returned.effects[0].envelope.at += 1,
                3 => returned.holders.push(returned.activity),
                4 => {
                    pm.holders.insert(returned.activity);
                }
                5 => returned.activity = pm.souls[0].body,
                6 => {
                    let part = &mut pm.maps.as_mut().unwrap().part;
                    let mut effects = part.effects.clone();
                    effects[0].envelope.at += 1;
                    *part = Arc::new(part_of(f.live.header(), &effects).unwrap());
                }
                _ => unreachable!(),
            });
            assert_eq!(f.consume(&mut p, a), Some(false), "{case}");
        }
        let previous = f.issue(&mut p);
        let mut preview = f.ready.clone();
        preview.step = Step::Probe;
        assert!(p.issue(&f.live, &f.bodies, 7, preview, 90).is_none());
        assert_eq!(f.consume(&mut p, f.check(previous)), None);
    }
    #[test]
    fn i9369_a_same_tick_edit_rechecks_the_tree_including_uncontrolled_people() {
        let f = Fixture::new();
        let mut slot = Pending::default();
        for case in 0..4 {
            let a = f.check(f.issue(&mut slot));
            let mut copy = f.live.frozen();
            let mut pose = a.observers[0].pose;
            let observer = a.observers[0].body;
            pose.position.x += 1;
            let board = a.attempt.board;
            let activity = a.attempt.ready.activity;
            let mut crew = Pose {
                frame: Frame {
                    node: a.attempt.crew.parent,
                    slot: a.attempt.crew.slot,
                },
                position: a.attempt.crew.pose.position,
                orientation: a.attempt.crew.pose.orientation,
                support: a.attempt.crew.pose.support,
            };
            let initial = crew;
            crew.position.z += 1;
            let (node, change) = match case {
                0 => (
                    board,
                    Change::Set {
                        node: board,
                        field: sim::ground::scene::F_SOLIDS,
                        to: Value::Array(vec![]),
                        by: None,
                    },
                ),
                1 => (
                    observer,
                    Change::Reparent {
                        node: observer,
                        from: pose.frame,
                        pose,
                    },
                ),
                _ => (
                    activity,
                    Change::Reparent {
                        node: activity,
                        from: crew.frame,
                        pose: crew,
                    },
                ),
            };
            let e = Effect {
                envelope: Envelope {
                    sequence: copy.version(),
                    at: 7_000_000,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience: replica::world_model::Audience::Everyone,
                    node,
                },
                body: Body::Changes(vec![ChangeRec {
                    change,
                    rest: Rest::new(),
                }]),
                events: None,
                rest: Rest::new(),
            };
            copy.apply(&part_of(copy.header(), &[e.clone()]).unwrap())
                .unwrap();
            if case == 3 {
                let mut reverse = e;
                reverse.envelope.sequence = copy.version();
                reverse.body = Body::Changes(vec![ChangeRec {
                    change: Change::Reparent {
                        node,
                        from: initial.frame,
                        pose: initial,
                    },
                    rest: Rest::new(),
                }]);
                copy.apply(&part_of(copy.header(), &[reverse]).unwrap())
                    .unwrap();
                assert!(Source::read(&copy, node).unwrap().pose == a.attempt.crew.pose);
            }
            assert!(
                matches!(
                    slot.take(a, &copy, Some(&f.bodies), &f.kinds, 7, 89),
                    Some(None)
                ),
                "case {case}"
            );
        }
    }
    #[test]
    fn i9369_a_real_controller_change_invalidates_the_check_but_retains_the_new_one() {
        use replica::bodies::{Class, Resource};
        let mut f = Fixture::new();
        let mut slot = Pending::default();
        let old = f.check(f.issue(&mut slot));
        let id = old.observers[0].body;
        let enter = |b: &mut Bodies, size, x| {
            let build = Build {
                size,
                ..Build::STANDARD
            };
            let ground = b.town.ground;
            let frame = Frame {
                node: ground,
                slot: None,
            };
            let at = Vec3::new(x, 0, 30_000_000);
            let moved = b.town.surfaces_for(size).unwrap()[&ground]
                .place_built(id, frame, at, Quat::IDENTITY, build)
                .unwrap();
            let family = Family {
                name: Name::new("souls:humanoid").unwrap(),
                resources: vec![Resource {
                    name: Name::new("souls:legs").unwrap(),
                    class: Class::Locomotion,
                    slot: None,
                }],
            };
            b.add_body_built(family, moved, build).unwrap();
        };
        enter(&mut f.bodies, Size::Standard, -40_000_000);
        assert_eq!(f.consume(&mut slot, old), Some(false));
        let walked = f.check(f.issue(&mut slot));
        assert!(f.bodies.runner.controller.remove(id));
        enter(&mut f.bodies, Size::Standard, -39_999_000);
        assert_ne!(walked.moving, buildsafe::moving(&f.bodies));
        assert_eq!(f.consume(&mut slot, walked), Some(true));
        let standard = f.check(f.issue(&mut slot));
        assert!(f.bodies.runner.controller.remove(id));
        enter(&mut f.bodies, Size::Large, -40_000_000);
        assert_eq!(f.consume(&mut slot, standard), Some(false));
        let large = f.check(f.issue(&mut slot));
        let (_, mut maps) = slot
            .take(large, &f.live, Some(&f.bodies), &f.kinds, 7, 89)
            .unwrap()
            .unwrap();
        assert_eq!(maps.rebinds.len(), 1);
        maps.reprepare(&[f.bodies.runner.controller.build_basis(id).unwrap()])
            .unwrap();
        let gone = f.check(f.issue(&mut slot));
        assert!(f.bodies.runner.controller.remove(id));
        assert_eq!(f.consume(&mut slot, gone), Some(false));
        let fresh = f.check(f.issue(&mut slot));
        assert_eq!(f.consume(&mut slot, fresh), Some(true));
    }

    #[test]
    fn i9418_cost_of_replacing_a_request() {
        use std::time::Instant;
        let f = Fixture::new();
        for count in [1, 4, 8, 4, 8] {
            for cancel_before_building in [false, true] {
                let mut slots = (0..count).map(|_| Pending::default()).collect::<Vec<_>>();
                let t = Instant::now();
                let first = slots.iter_mut().map(|p| f.issue(p)).collect::<Vec<_>>();
                let issue = t.elapsed().as_micros();
                let mut stale = vec![];
                let mut spent = 0;
                for (i, w) in first.into_iter().enumerate() {
                    let t = Instant::now();
                    if !cancel_before_building || i == 0 {
                        stale.push((i, f.check(w)));
                    }
                    spent += t.elapsed().as_micros();
                }
                let fresh = slots.iter_mut().map(|p| f.issue(p)).collect::<Vec<_>>();
                let t = Instant::now();
                let n = stale.len();
                for (i, a) in stale {
                    assert_eq!(f.consume(&mut slots[i], a), None);
                }
                let refuse = t.elapsed().as_micros();
                let t = Instant::now();
                let answers = fresh.into_iter().map(|w| f.check(w)).collect::<Vec<_>>();
                let built = t.elapsed().as_micros();
                let t = Instant::now();
                for (s, a) in slots.iter_mut().zip(answers) {
                    assert_eq!(f.consume(s, a), Some(true));
                }
                let consume = t.elapsed().as_micros();
                eprintln!(
                    "R18 repeated {count} issue={issue} cancel_before={cancel_before_building} completed_obsolete={n} spent={spent} refuse={refuse} build={built} take_and_drop={consume}"
                );
            }
        }
    }
}
