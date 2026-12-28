//! #10418: several set-downs and pick-ups share one new map of the walkers', and are written in one tick.
//!
//! What moves a thing walkers go round is written with a new map, made off the clock from the map the world has, and one
//! map is written a tick. When each act had one of its own, a line of fifty formed where a hundred people carry things,
//! and whoever put a stool down stood with it for three seconds. So the checker's thread takes all that stand at the
//! front of the line ([`Turns`]) at once: each is looked at in the line's order, on the world as those before it leave
//! it, and one map is cut for all. The more wait, the more go at once.
//!
//! Each still has its own answer, and is judged as when it goes alone, off the clock and again as it is written. A map is
//! good for all it was made for or for none. So one that stands no longer when they are written is answered or looked at
//! again by itself ([`Clock::set_downs`], [`Clock::helds`]), and the others stand first in the line again.
//!
//! Two that would each stand alone but not together (they close a way between them) are never both written: the map is
//! then made for the first half of them, down to one, and the rest stand first in the line again. Who is first is the
//! line's order, which the acts alone decide, so it is the same in every run of the same acts.
//!
//! Acts on two things may still have something in common: both take from one count, or one needs what the other changes.
//! So as they are written each is asked and worked out on the world as those before it leave it
//! ([`Clock::writes_after`]), by what asks one that goes alone: together they write what they would one after another.
use super::*;
use crate::measures::SHARED_MAPS;
use replica::effects::Header;
use sim::edit::safety::Guard;
use sim::walk::town::Town;

/// One of the acts that share a map.
enum One {
    SetDown(Id, Box<crate::setdown::Checked>),
    Held(Id),
}

/// The map several acts share (none where walkers go round nothing they move), and G2's guard on all of them together
/// where one of them puts something down: each alone may leave a way open that they close together.
struct Shared {
    maps: Option<buildsafe::PreparedMaps>,
    guard: Option<(Guard, BTreeMap<Size, Guard>)>,
    /// What opens again what one alone shuts (#11564), and whether one of them changes what stands.
    openers: crate::follows::Openers,
    shapes: bool,
    /// Whether they are judged only for who is shut in, whose way to what lets them out they may bar (#11730).
    bars_only: bool,
}

/// Several that were not written in this tick.
struct Unwritten {
    /// Those that stand first in the line again.
    again: Vec<One>,
    /// Why; none when one of them stands no longer.
    why: Option<Refusal>,
    /// How many of them go together next, at most, when not all do.
    most: Option<usize>,
}

/// What came of several jobs looked at together.
#[derive(Default)]
pub struct Several {
    /// Those the map was made for, in the order they are written in.
    ones: Vec<One>,
    shared: Option<Shared>,
    souls: Vec<Who>,
    /// What each other one came to, as when it goes alone.
    set_down: Vec<(Id, Result<SetDownChecked, Told>)>,
    held: Vec<(Id, R<Option<buildsafe::PreparedMaps>>)>,
    /// Those with no part in this map, in their order.
    left: Vec<CheckJob>,
}

/// What the checker's thread looks at them with.
pub(super) struct On<'a> {
    pub copy: &'a Replica,
    pub snapshot: &'a buildsafe::BodySnapshot,
    pub kinds: &'a BTreeMap<String, replica::world_model::Kind>,
    pub entries: &'a replica::rules::json::Value,
    pub closed: &'a crate::closed::Closed,
    pub jobs: &'a check_jobs::Jobs,
    /// Called as a set-down is planned.
    pub planned: &'a dyn Fn(),
}

impl CheckJob {
    /// Whether it can share a map with others of the line.
    pub(super) fn shares(&self) -> bool {
        matches!(self, CheckJob::SetDown(_) | CheckJob::Held(_))
    }

    /// The version of the world it was asked on.
    fn asked_on(&self) -> u64 {
        match self {
            CheckJob::SetDown(a) => a.planned,
            CheckJob::Held(job) => job.2,
            _ => 0,
        }
    }
}

/// The version of the world the last of `work` was asked on.
pub(super) fn asked_on(work: &[CheckJob]) -> u64 {
    work.iter().map(CheckJob::asked_on).max().unwrap_or(0)
}

/// None of `work` was looked at: all of it goes back to the line.
pub(super) fn unseen(work: Vec<CheckJob>) -> Several {
    Several {
        left: work,
        ..Several::default()
    }
}

/// `effects` as one part, numbered from `next`.
pub(crate) fn numbered(header: &Header, next: u64, effects: &mut [Effect]) -> R<Part> {
    for (e, n) in effects.iter_mut().zip(next..) {
        e.envelope.sequence = n;
    }
    part_of(header, effects)
}

/// A refusal of the map's as a set-down's or a form's asker is told it.
fn plain(r: Refused) -> Refusal {
    Refusal {
        name: r.name,
        detail: r.detail,
    }
}

/// Off the clock: each of `work` checked in its order, on the world as those before it leave it, and one map cut for all
/// that stand. Where that map does not hold, the first half of them is tried, down to one alone.
///
/// The ground they are planned on is the copy's, without what those before it did. So only the first is refused here: any
/// other that does not stand is looked at again once those are written, and then it is the first.
pub(super) fn check(
    work: Vec<CheckJob>,
    on: &On,
    set_downs: &mut Option<(replica::tree::Rules, Minter)>,
    town: &mut buildsafe::TownCopy,
) -> Several {
    let Some(source) = &on.snapshot.map else {
        return unseen(work);
    };
    let (copy, header) = (on.copy, on.copy.header());
    let ground = buildsafe::open_ground(copy);
    let classes = &on.snapshot.classes;
    let souls = buildsafe::souls(copy, on.kinds);
    let bodies = buildsafe::judged(souls.clone(), &on.snapshot.bodies);
    let mut preview = copy.frozen();
    let mut out = Several::default();
    let mut stand: Vec<(usize, CheckJob, One, Vec<Effect>)> = Vec::new();
    let mut left: Vec<(usize, CheckJob)> = Vec::new();
    let mut failed = false;
    for (at, job) in work.into_iter().enumerate() {
        // Nobody more is looked at after a check that failed: it may have left the world it looked at half made.
        if failed {
            left.push((at, job));
            continue;
        }
        let first = stand.is_empty();
        match job {
            CheckJob::SetDown(a) => {
                let said = ("set-down", check_jobs::SET_DOWN);
                let checked: Result<_, Told> = on.jobs.on_town(town, said, |town| {
                    (on.planned)();
                    let (rules, mint) = set_downs.as_mut().ok_or(Refusal {
                        name: "setdown-off",
                        detail: String::new(),
                    })?;
                    let t = town.on(copy, ground, false);
                    let kept = (on.entries, on.closed);
                    let souls = souls.clone();
                    let c = crate::setdown::check(
                        &a, &preview, kept, t, rules, mint, &bodies, classes, souls,
                    )?;
                    let (cause, entries) = (Cause::Intent(a.id), c.entries.clone());
                    let next = preview.version();
                    let p = sim::setdown::part(header, next, a.at, a.soul, cause, entries)?;
                    preview.apply(&p)?;
                    Ok((c, p))
                });
                match checked {
                    Ok((c, p)) => {
                        let one = One::SetDown(a.id, Box::new(c));
                        stand.push((at, CheckJob::SetDown(a), one, p.effects));
                    }
                    Err(t) => {
                        failed = t.refusal.name == EDIT_FAILED;
                        match first {
                            true => out.set_down.push((a.id, Err(t))),
                            false => left.push((at, CheckJob::SetDown(a))),
                        }
                    }
                }
            }
            CheckJob::Held(job) => {
                let mut effects = job.1.clone();
                let made = on.jobs.caught("held", || {
                    let p = numbered(header, preview.version(), &mut effects)?;
                    preview.apply(&p).map(|()| p)
                });
                match made.unwrap_or_else(|| Err(check_jobs::failed(check_jobs::HELD))) {
                    Ok(p) => {
                        let one = One::Held(job.0);
                        stand.push((at, CheckJob::Held(job), one, p.effects));
                    }
                    Err(r) => {
                        failed = r.name == EDIT_FAILED;
                        match first {
                            true => out.held.push((job.0, Err(r))),
                            false => left.push((at, CheckJob::Held(job))),
                        }
                    }
                }
            }
            job => left.push((at, job)),
        }
    }
    while !stand.is_empty() {
        let mut effects: Vec<Effect> = stand.iter().flat_map(|s| s.3.iter().cloned()).collect();
        let puts = stand.iter().any(|s| matches!(s.2, One::SetDown(..)));
        // One that changes what stands of a thing is judged alone too (#11564), for that alone.
        let shapes = |s: &(usize, CheckJob, One, Vec<Effect>)| {
            matches!(s.2, One::Held(_)) && crate::follows::changes_what_stands(&s.3)
        };
        let whole = (puts && stand.len() > 1) || stand.iter().any(shapes);
        // While somebody is shut in, what else is held is judged too, for them alone (#11730).
        let held = !whole && stand.iter().any(|s| matches!(s.2, One::Held(_)));
        // A low thing's too, which alone goes down with none and is owed one ([`owed_map`]).
        let new_map = stand.iter().any(|s| match &s.2 {
            One::SetDown(_, c) => c.walk || sim::ground::walked_round(copy.tree(), c.thing),
            One::Held(_) => true,
        });
        let inside = |t: &Town| sim::edit::safety::anybody_inside(&Known::of(t), &bodies, classes);
        let said = ("several", check_jobs::HELD);
        let shared: R<Shared> = on.jobs.on_town(town, said, |town| {
            let p = Arc::new(numbered(header, copy.version(), &mut effects)?);
            let (mut openers, one_shapes) = (Default::default(), stand.iter().any(shapes));
            let guard = match town.on(copy, ground, false) {
                Some(t) if whole || (held && inside(t)) => {
                    let opens = crate::follows::Entries(on.entries);
                    let (tree, known) = (copy.tree(), Known::of(t).inside(&opens, &bodies));
                    // Each judged as its body's, as one set-down is ([`crate::setdown::check`]): G2's bodies name
                    // their Soul by its body, so what a body holds is not counted in use by it.
                    let mut theirs = Vec::with_capacity(effects.len());
                    for s in &stand {
                        let (.., one, its) = s;
                        for mut e in its.iter().cloned() {
                            if shapes(s) && !crate::follows::says_what_stands(&e) {
                                continue;
                            }
                            if let One::SetDown(_, c) = one {
                                e.envelope.actor = Actor::Soul(c.body);
                            }
                            theirs.push(e);
                        }
                    }
                    let theirs = numbered(header, copy.version(), &mut theirs)?;
                    let judged = sim::edit::safety::check_on_classes(
                        tree, header, &theirs, &bodies, &known, classes,
                    );
                    let (guard, by_class, found) = judged.map_err(|detail| Refusal {
                        name: "setdown.unsafe-check",
                        detail,
                    })?;
                    match stand.len() {
                        _ if !whole => crate::follows::bars_nobody(found)?,
                        1 => {
                            openers = crate::follows::openers(copy, on.entries, &stand[0].3)?;
                            let guards = (&guard, &by_class);
                            let locks = &on.snapshot.locks;
                            crate::follows::stays(
                                found,
                                &bodies,
                                guards,
                                (classes, locks),
                                &openers,
                            )?;
                        }
                        _ => {
                            crate::setdown::part_verdict(&found).map_err(|r| r.reason)?;
                            if one_shapes {
                                let guards = (&guard, &by_class);
                                crate::follows::parts_nobody(&bodies, guards, classes)?;
                            }
                        }
                    }
                    Some((guard, by_class))
                }
                _ => None,
            };
            let movers = &on.snapshot.movers;
            let made = || buildsafe::PreparedMaps::prepare_part(copy, p, source, movers);
            let maps = new_map.then(made).transpose().map_err(plain)?;
            Ok(Shared {
                maps,
                guard,
                openers,
                shapes: one_shapes,
                bars_only: !whole,
            })
        });
        match shared {
            Ok(shared) => {
                out.shared = Some(shared);
                break;
            }
            Err(r) if stand.len() == 1 => match stand.pop() {
                Some((_, _, One::SetDown(id, c), _)) => out.set_down.push((
                    id,
                    match c.walk {
                        true => Err(r.into()),
                        false => Ok((*c, None)),
                    },
                )),
                Some((_, _, One::Held(id), _)) => out.held.push((id, Err(r))),
                None => {}
            },
            Err(_r) => {
                #[cfg(debug_assertions)]
                if std::env::var_os("WORLDD_TEST_MAP").is_some() {
                    let many = stand.len();
                    eprintln!("worldd: test-several: {many} do not stand together: {_r}");
                }
                let rest = stand.split_off(stand.len().div_ceil(2));
                left.extend(rest.into_iter().map(|(at, job, ..)| (at, job)));
            }
        }
    }
    left.sort_by_key(|(at, _)| *at);
    out.left = left.into_iter().map(|(_, job)| job).collect();
    out.ones = stand.into_iter().map(|(_, _, one, _)| one).collect();
    out.souls = souls;
    out
}

impl Clock {
    /// Several jobs are back from the checker's thread. One that is left alone goes the way of one alone.
    pub(super) fn several_back(&mut self, back: Several) {
        self.edit_job_back();
        let Several {
            mut ones,
            shared,
            souls,
            set_down,
            held,
            left,
        } = back;
        if let Some(q) = &self.edits {
            let mut turns = q.turns.borrow_mut();
            turns.out.clear();
            turns.most = (ones.is_empty() && !left.is_empty()).then_some(1);
        }
        self.set_down.extend(set_down);
        self.held_back.extend(held);
        for job in left.into_iter().rev() {
            self.first_again(job);
        }
        let Some(shared) = shared else { return };
        if ones.len() > 1 {
            self.several = Some(Several {
                ones,
                shared: Some(shared),
                souls,
                ..Several::default()
            });
            return;
        }
        match ones.pop() {
            Some(One::SetDown(id, c)) => {
                self.set_down.push((id, Ok((*c, shared.maps))));
            }
            Some(One::Held(id)) => {
                let Shared {
                    mut maps,
                    guard,
                    openers,
                    shapes,
                    ..
                } = shared;
                if let (Some(maps), Some((guard, by_class))) = (&mut maps, guard) {
                    let judged = crate::follows::Judged {
                        guard,
                        by_class,
                        souls,
                        openers,
                        shapes,
                    };
                    maps.standing = Some(Box::new(judged));
                }
                self.held_back.push((id, Ok(maps)));
            }
            None => {}
        }
    }

    /// `job` stands first in the line again; with no checker it is refused by that name.
    fn first_again(&mut self, job: CheckJob) {
        let set_down = matches!(job, CheckJob::SetDown(_));
        let act = job.turn().map(Turn::act);
        if self.asks_in_turn(job, true) {
            return;
        }
        let gone = Refusal {
            name: EDIT_NO_CHECKER,
            detail: no_checker().detail,
        };
        match act {
            Some(id) if set_down => self.set_down.push((id, Err(gone.into()))),
            Some(id) => self.held_back.push((id, Err(gone))),
            None => {}
        }
    }

    /// Whether act `id` is one of those whose map is back and waits to be written.
    pub(super) fn is_one_of_several(&self, id: Id) -> bool {
        let mut ones = self.several.iter().flat_map(|s| &s.ones);
        ones.any(|one| match one {
            One::SetDown(k, _) | One::Held(k) => *k == id,
        })
    }

    /// The acts whose shared map came back: all written in this tick as one part, or none of them. One that stands no
    /// longer is given to the tick's own set-downs and pick-ups ([`Clock::set_downs`], [`Clock::helds`]), which answer it
    /// or ask for it again, and the others stand first in the line again.
    pub(super) fn several(&mut self, crews: &[PartChecked], now: Micros) {
        let Some(back) = self.several.take() else {
            return;
        };
        let (acts, Some(mut shared)) = (back.ones.len(), back.shared) else {
            return;
        };
        match self.write_several((back.ones, back.souls), &mut shared, crews, now) {
            Ok(()) => SHARED_MAPS.written(acts),
            Err(Unwritten {
                again,
                why: _why,
                most,
            }) => {
                SHARED_MAPS.unwritten();
                #[cfg(debug_assertions)]
                if std::env::var_os("WORLDD_TEST_MAP").is_some() {
                    let one = || "one of them stands no longer".to_string();
                    let why = _why.as_ref().map_or_else(one, ToString::to_string);
                    eprintln!("worldd: test-several: {acts} not written: {why}");
                }
                if let Some(q) = &self.edits {
                    q.turns.borrow_mut().most = most;
                }
                self.stand_again(again, now);
            }
        }
        if let (Some(q), Some(maps)) = (&self.edits, &mut shared.maps) {
            let kept = std::mem::take(&mut maps.surfaces);
            let _ = q.send(CheckJob::Release(vec![kept]));
        }
    }

    /// What `one` writes as the world is now, asked again as when it goes alone; `None` when it is to be planned again,
    /// or nobody waits for it any more.
    fn writes(
        &mut self,
        one: &One,
        landing: &[Vec<crate::setdown::Landing>; 2],
        now: Micros,
    ) -> Option<Result<Vec<Effect>, Told>> {
        match one {
            One::SetDown(id, c) => self.set_down_writes(*id, c, landing, now),
            One::Held(id) => Some(self.held_writes(*id, now)?.map_err(Told::from)),
        }
    }

    /// The same on the world as `after` has it, where those written before it are written already; `after` then has what
    /// it writes too.
    fn writes_after(
        &mut self,
        one: &One,
        after: &mut Replica,
        landing: &[Vec<crate::setdown::Landing>; 2],
        now: Micros,
    ) -> Option<Result<Vec<Effect>, Told>> {
        std::mem::swap(&mut self.replica, after);
        let mut writes = self.writes(one, landing, now);
        if let Some(Ok(effects)) = &mut writes {
            let part = numbered(self.replica.header(), self.replica.version(), effects);
            if let Err(r) = part.and_then(|p| self.replica.apply(&p)) {
                writes = Some(Err(r.into()));
            }
        }
        std::mem::swap(&mut self.replica, after);
        writes
    }

    /// `ones` written as one part through their map, or none of them.
    fn write_several(
        &mut self,
        (ones, souls): (Vec<One>, Vec<Who>),
        shared: &mut Shared,
        crews: &[PartChecked],
        now: Micros,
    ) -> Result<(), Unwritten> {
        // What does not hold for all may never hold: the next goes alone. Not when the map only went on.
        let unwritten = |again, why: Refusal| Unwritten {
            again,
            most: (why.name != "edit.stale").then_some(1),
            why: Some(why),
        };
        if let (Some(b), Some(maps)) = (&self.bodies, &mut shared.maps)
            && let Err(r) = b.check_map(maps)
        {
            return Err(unwritten(ones, plain(r)));
        }
        let (landing, many) = (self.landing(crews), ones.len());
        let (mut stand, mut all, mut lens) = (Vec::new(), Vec::new(), Vec::new());
        let mut after = self.replica.frozen();
        let mut ones = ones.into_iter();
        while let Some(one) = ones.next() {
            let why = match self.writes_after(&one, &mut after, &landing, now) {
                Some(Ok(effects)) => {
                    lens.push(effects.len());
                    all.extend(effects);
                    stand.push(one);
                    continue;
                }
                Some(Err(t)) => Some(t.refusal),
                None => None,
            };
            // What it comes to without those before it.
            match (self.writes(&one, &landing, now), one) {
                // Only what they do is in its way, and they are not written yet: they go first, then it is asked again.
                (Some(Ok(_)), one) => {
                    let most = Some(stand.len().max(1));
                    stand.push(one);
                    stand.extend(ones);
                    return Err(Unwritten {
                        again: stand,
                        why,
                        most,
                    });
                }
                (Some(Err(t)), One::SetDown(id, _)) => self.set_down.push((id, Err(t))),
                (None, One::SetDown(id, c)) => self.set_down.push((id, Ok((*c, None)))),
                (Some(Err(t)), One::Held(id)) => self.held_back.push((id, Err(t.refusal))),
                (None, One::Held(id)) => self.held_back.push((id, Ok(None))),
            }
        }
        drop(after);
        if stand.len() < many {
            return Err(Unwritten {
                again: stand,
                why: None,
                most: None,
            });
        }
        let part = match self.commit_several(all, shared, souls, now) {
            Ok(part) => part,
            Err(r) => return Err(unwritten(stand, r)),
        };
        self.unsealed = true;
        if let Some(w) = &self.walkers {
            let made = shared.maps.as_mut().map(|m| m.checker.take());
            w.moved(&part, self.replica.version(), made);
        }
        self.receipts.index(&part.effects);
        self.effects.extend(part.effects.iter().cloned());
        self.keep_part(Arc::clone(&part));
        #[cfg(debug_assertions)]
        if let (Some(b), Some(_)) = (&self.bodies, std::env::var_os("WORLDD_TEST_MAP")) {
            eprintln!("worldd: test-several: {many} written");
            let put = stand.iter().find_map(|one| match one {
                One::SetDown(_, c) => Some(c.thing),
                One::Held(_) => None,
            });
            if let Some(thing) = put {
                owed_map::compare(self.replica.tree(), b, thing, 0);
            }
        }
        let mut written = part.effects.as_slice();
        for (one, len) in stand.into_iter().zip(lens) {
            let (its, rest) = written.split_at(len);
            written = rest;
            match one {
                One::SetDown(id, c) => {
                    self.set_down_out.remove(&id);
                    self.set_down_done(id, c.thing);
                }
                One::Held(id) => {
                    if let Some(h) = self.held.remove(&id) {
                        self.held_written(id, h.since, its, now);
                    }
                }
            }
        }
        Ok(())
    }

    /// `effects`, of several acts, as one part through the map they share, judged against the bodies as they stand now.
    fn commit_several(
        &mut self,
        mut effects: Vec<Effect>,
        shared: &mut Shared,
        souls: Vec<Who>,
        now: Micros,
    ) -> R<Arc<Part>> {
        outside_lowering(self.engine.as_ref(), &self.replica, &effects, None, now)?;
        let Some(b) = self.bodies.as_mut() else {
            return Err(Refusal {
                name: "edit.map-unchecked",
                detail: "there are no walkers to have a map".into(),
            });
        };
        if let Some((guard, by_class)) = &shared.guard {
            let bodies = buildsafe::judged(souls, &buildsafe::moving(b));
            let classes = b.classes();
            let found = sim::edit::safety::judge_by_class(guard, by_class, &classes, &bodies);
            let found = found.map_err(|u| Refusal {
                name: sim::edit::safety::CLASS_UNCHECKED,
                detail: u.to_string(),
            })?;
            match shared.bars_only {
                true => crate::follows::bars_nobody(found)?,
                false => crate::setdown::part_verdict(&found).map_err(|r| r.reason)?,
            }
            if shared.shapes {
                crate::follows::parts_nobody(&bodies, (guard, by_class), &classes)?;
            }
        }
        let (replica, structure) = (&mut self.replica, &self.structure);
        for (e, n) in effects.iter_mut().zip(replica.version()..) {
            e.envelope.sequence = n;
        }
        let mut write = || {
            sim::commit::write_guarded(replica, &effects, structure)
                .map(|part| sim::edit::Committed {
                    part,
                    names: BTreeMap::new(),
                })
                .map_err(|r| Refused {
                    op: None,
                    name: r.name,
                    detail: r.detail,
                })
        };
        let done = match &mut shared.maps {
            Some(maps) => b.commit_map(maps, write),
            None => write(),
        };
        done.map(|c| c.part).map_err(plain)
    }

    /// `ones`, not written for no fault of their own, stand first in the line again, to be looked at on the world as it
    /// is now.
    fn stand_again(&mut self, ones: Vec<One>, now: Micros) {
        let (version, clock) = (self.replica.version(), self.opened(now));
        for one in ones.into_iter().rev() {
            let job = match one {
                One::SetDown(id, _) => {
                    let Some((a, _)) = self.set_down_out.get_mut(&id) else {
                        continue;
                    };
                    (a.planned, a.at, a.clock) = (version, now, clock);
                    CheckJob::SetDown(a.clone())
                }
                One::Held(id) => {
                    let Some(h) = self.held.get(&id) else {
                        continue;
                    };
                    CheckJob::Held(Box::new((id, h.first.clone(), version)))
                }
            };
            self.first_again(job);
        }
    }
}
