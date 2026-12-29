//! #6503: what lies in the way where a crew of a joined build is to lay its part down to be raised, and it would tip.
//!
//! Read once in [`READ`] while that set-down is refused, never while the crew carries the part away: with where each
//! thing lay then. So whatever is moved from there, on that walk too, has the place tried again once the part is down
//! ([`crate::assembly::Assembly::skip_lying`]).
use super::*;
use crate::assembly::{Stated, Watched, all_met_at_rest, rested};
use sim::activity::Tested;
use sim::activity::carry::UNBALANCED;

/// How often it is read, µs of world time.
const READ: Micros = 1_000_000;

/// Why a part of the build's own is carried aside.
pub(super) const LAY: &str = "it lies where another part of this build is laid down to be raised";

/// How often a build takes one part of its own aside while that is in no place.
const TIMES: u32 = 3;

/// The builds' own parts that lie where another part is laid down to be raised, and who takes them aside (#11574).
#[derive(Default)]
pub(in crate::engine) struct OwnWay {
    /// The crews that take one aside, and whether they have it in their hands.
    crews: BTreeMap<Id, bool>,
    /// By part, how often that was done and when last.
    times: BTreeMap<Id, (u32, Micros)>,
}

impl OwnWay {
    /// Forgets the crews that `are` no more and the parts that are `loose` no more.
    pub(super) fn retain(&mut self, are: impl Fn(&Id) -> bool, loose: impl Fn(Id) -> bool) {
        self.crews.retain(|crew, _| are(crew));
        self.times.retain(|part, _| loose(*part));
    }

    /// `crew` is to take its part aside.
    pub(super) fn takes(&mut self, crew: Id) {
        self.crews.insert(crew, false);
    }

    pub(super) fn has(&self, crew: Id) -> bool {
        self.crews.contains_key(&crew)
    }

    /// `crew` has `part` in its hands.
    fn holds(&mut self, crew: Id, part: Id, now: Micros) {
        if self.crews.insert(crew, true) != Some(true) {
            let (times, last) = self.times.entry(part).or_default();
            (*times, *last) = (*times + 1, now);
        }
    }

    /// Whether `part` is to be taken aside now: each time after a longer wait, and [`TIMES`] times at the most.
    fn may(&self, part: Id, now: Micros) -> bool {
        let of = self.times.get(&part);
        of.is_none_or(|&(times, last)| {
            let wait = crate::assembly::minutes_after(times - 1) * 60_000_000;
            times < TIMES && now - last >= wait
        })
    }

    /// Whether it was taken aside as often as that is done.
    fn left(&self, part: Id) -> bool {
        self.times.get(&part).is_some_and(|t| t.0 >= TIMES)
    }
}

/// What lies in the way of one crew's part.
pub(in crate::engine) struct Lies {
    part: Id,
    read: Micros,
    /// All that lies in either way to lay the part down there, with where it lay: moving any of it may do.
    watch: Watched,
    /// What the build names of that, with whether it can be carried away. Only what everybody may know of.
    named: Vec<(Id, bool)>,
    /// The same in words, with what can be done about it.
    said: String,
}

impl Lies {
    /// What the build says of it: nothing, or a full stop and the sentences after it.
    pub(super) fn said(&self) -> &str {
        &self.said
    }

    /// Why the place is passed over. With one thing among those named that can be carried off, that one is what is waited
    /// for (#9242): nobody can say then that all of it stands there for good.
    fn reason(&self) -> Stated {
        let detail = format!(
            "its part would tip where it is laid down to be raised{}",
            self.said
        );
        let waits_for = self.named.iter().find(|t| t.1).or(self.named.first());
        Stated {
            refusal: refusal(UNBALANCED, detail),
            tested: waits_for.map(|&(thing, loose)| Tested::AtRest {
                thing: Some(thing),
                loose,
            }),
        }
    }
}

impl Engine {
    /// `crew`'s part would tip where it is laid down to be raised at `place`, `why`: what the build says of it, what lies
    /// there named.
    pub(super) fn tips_there(
        &mut self,
        tree: &Tree,
        crew: Id,
        place: (Id, u64),
        why: Refusal,
        now: Micros,
    ) -> Refusal {
        let Some(part) = self.carries.get(&crew).map(|k| k.board) else {
            return why;
        };
        let last = self.lies.get(&crew).filter(|l| l.part == part);
        if last.is_none_or(|l| now - l.read >= READ) {
            let (watch, named) = self.lies_there(tree, crew, place).unwrap_or_default();
            let lies = Lies {
                part,
                read: now,
                watch: watch.iter().map(|t| (*t, rested(tree, *t))).collect(),
                said: self.in_the_way_said(tree, &named),
                named,
            };
            self.lies.insert(crew, lies);
        }
        let said = self.lies.get(&crew).map_or("", |l| l.said.as_str());
        if said.is_empty() {
            return why;
        }
        refusal(
            why.name,
            format!("{}{said}", why.detail.trim_end_matches('.')),
        )
    }

    /// The crew that has let its part down has its place `place` passed over, for `reason` (the body it names stood at
    /// `stood`): where the part would tip, for what lay in the way there. Where that is another part that would do for
    /// the place, as one the build itself laid aside, that one is taken next.
    pub(super) fn passes_over(
        &mut self,
        tree: &Tree,
        (parent, crew): (Id, Id),
        place: (Id, u64),
        (reason, stood): (Stated, Option<Vec3>),
        now: Micros,
    ) -> Refusal {
        let joins = self.build_joins(parent);
        let lies = self.lies.remove(&crew);
        let would_do = |id: Id| {
            let node = |id| tree.node(tree.handle(id)?);
            let plan = node(place.0)?;
            let rules = self.rules.kinds.get(plan.kind().as_str())?;
            let admits = rules.slots.get(&place.1)?;
            let part = node(id).filter(|n| n.slot().is_none())?;
            Some(admits.contains(plain(part.kind().as_str())))
        };
        let tried = lies.as_ref().filter(|l| {
            let mut things = l.watch.iter();
            things.any(|w| would_do(w.0) == Some(true))
        });
        let tried = tried.map(|l| l.part);
        let Some(asm) = self.asm.as_mut() else {
            return reason.refusal;
        };
        match lies.filter(|_| reason.refusal.name == UNBALANCED) {
            Some(l) => {
                let named: Vec<Id> = l.named.iter().map(|t| t.0).collect();
                let reason = l.reason();
                let lies = (&named[..], l.watch, tried);
                asm.skip_lying(tree, place, reason, joins, lies, now)
            }
            None => asm.skip(tree, place, reason, joins, stood, now),
        }
    }

    /// What keeps `crew`'s part from being laid down to be raised at `place`, by id. First all of it: what lies under the
    /// part on the one side of the place and on the other, for moving any of it may do. Then what is named, each with
    /// whether it can be carried away: what shuts the other side, where only loose things do, else what lies under the
    /// part. Only what everybody may know of, and never the plan.
    #[allow(clippy::type_complexity)]
    fn lies_there(
        &self,
        tree: &Tree,
        crew: Id,
        place: (Id, u64),
    ) -> Option<(BTreeSet<Id>, Vec<(Id, bool)>)> {
        let k = self.carries.get(&crew)?;
        let (ground, load) = (k.ground, &k.load);
        let node = tree.node(tree.handle(k.board)?)?;
        let kind = plain(node.kind().as_str());
        let spec = *self.raise_specs.get(kind)?;
        let (lay, from, shut) = self
            .member_raise_lay(tree, ground, place, kind, spec, load)
            .ok()?;
        let outline = sim::activity::carry::resting_outline(load, load.lying(lay).ok()?).ok()?;
        // Nobody carries off what stands there for what is in it or lies on it (#9242).
        let met = |meets: &dyn Fn(&sim::activity::carry::Fixed) -> bool| {
            let mut met = all_met_at_rest(tree, ground, meets);
            (met.iter_mut()).for_each(|t| t.1 &= crate::assembly::may_go(tree, place.0, t.0));
            met
        };
        let beneath = |q: &sim::activity::carry::Quad| {
            met(&|f| {
                let f = f.seen_from(lay.0.y - load.rest);
                f.hit_but(q, [0, 2 * load.rest], &[]).is_some()
            })
        };
        let under = beneath(&outline);
        let shuts = shut.map_or_else(Vec::new, |(geo, slot)| {
            met(&|f| !geo.clear_to(&f.seen_from(slot.y), slot))
        });
        // Led to the other side already, it had no rest on the first either: the same outline, half round the place.
        let first = from.map_or_else(Vec::new, |at| {
            beneath(&outline.map(|p| [2 * at.x - p[0], 2 * at.z - p[1]]))
        });
        let all = under.iter().chain(&shuts).chain(&first).map(|t| t.0);
        let all = all.filter(|id| *id != place.0).collect();
        let open = |met: &[(Id, bool)]| {
            let seen = |id: Id| id != place.0 && self.open_obstacle(tree, id);
            !met.is_empty() && met.iter().all(|t| seen(t.0))
        };
        let named = if open(&shuts) && shuts.iter().all(|t| t.1) {
            shuts
        } else if open(&under) {
            under
        } else {
            Vec::new()
        };
        Some((all, named))
    }

    /// The loose part of the build's own that a place of `plan` is passed over for, as it lies where that place's part is
    /// laid down to be raised, with a place it is for that is not `ready` yet, and how many carry it (#11574). Only one
    /// that the build names, so one that everybody may know of.
    pub(super) fn own_in_the_way(
        &self,
        tree: &Tree,
        (plan, ready): (Id, &BTreeMap<u64, Vec<u64>>),
        loose: &[(Id, &str, u64)],
        now: Micros,
    ) -> Option<(u64, Id, u64)> {
        let asm = self.asm.as_ref()?;
        let of = tree.node(tree.handle(plan)?)?;
        let slots = &self.rules.kinds.get(of.kind().as_str())?.slots;
        ready.keys().find_map(|slot| {
            let said = asm.skipped(plan, *slot)?;
            let part = match said.tested? {
                Tested::AtRest {
                    thing: Some(thing),
                    loose: true,
                } if said.refusal.name == UNBALANCED => thing,
                _ => return None,
            };
            let (_, kind, crew) = loose.iter().find(|l| l.0 == part)?;
            let is_for = |(slot, needs): &(&u64, &Vec<u64>)| {
                !needs.is_empty()
                    && slots.get(*slot).is_some_and(|k| k.contains(*kind))
                    && asm.skipped_with(plan, **slot, part).is_none()
            };
            let (its, _) = ready.iter().find(is_for)?;
            (self.own_way.may(part, now)).then_some((*its, part, *crew))
        })
    }

    /// Where the first of `free` stand to take `part` aside, for its place: with how it lies and its load.
    #[allow(clippy::type_complexity)]
    pub(super) fn takes_aside<'a>(
        &'a self,
        tree: &Tree,
        c: &Controller,
        ground: Id,
        (place, part, crew): (u64, Id, u64),
        free: &[&Member],
    ) -> Option<(((Vec3, Quat), &'a Load), Work)> {
        let hands = free.get(..usize::try_from(crew).ok()?)?;
        let n = tree.node(tree.handle(part)?)?;
        let at = n.place().filter(|_| n.parent() == Some(ground))?;
        let pose = (at.position, at.orientation);
        let kind = plain(n.kind().as_str());
        let load = self.loads.get(kind)?;
        let bodies: Vec<_> = (hands.iter())
            .map(|m| (m.body, body_class(c, m.body)))
            .collect();
        let grips = self.grips.get(kind)?;
        let points = stations(
            load,
            grips,
            pose,
            &self.entries,
            n.kind(),
            &bodies,
            |_, _, _| None,
        );
        let middle = (pose.1.rotate(load.middle)).and_then(|v| pose.0.plus(v));
        let middle = middle.ok()?;
        let places = hands.iter().zip(points.ok()?).map(|(m, p)| {
            let (on, feet) = stands(c, m.body).ok()?;
            let near = check_delta(feet, p).and_then(|()| check_delta(middle, p));
            let face = sim::activity::carry::yaw_toward([middle.x - p.x, middle.z - p.z]);
            (on == ground && near.is_ok()).then_some((ground, p, face.ok()?))
        });
        let places = places.collect::<Option<Stations>>()?;
        Some(((pose, load), (Some((part, place)), places)))
    }

    /// `crew` has the `part` in its hands that it is to take aside, and does. What the build says.
    pub(super) fn lays_clear(
        &mut self,
        tree: &Tree,
        b: &mut crate::bodies::Bodies,
        (parent, crew): (Id, Id),
        part: Id,
        now: Micros,
    ) -> Refusal {
        self.own_way.holds(crew, part, now);
        let why = Stated {
            refusal: refusal(WAITS_FOR, format!("{}: {LAY}", show(part))),
            tested: None,
        };
        let cause = super::carried_aside::Because::Lay;
        self.looks_aside(tree, b, (parent, crew), (why.clone(), None), cause, now);
        match self.asides.get(&crew).and_then(Aside::goes) {
            Some(said) => said,
            // Nowhere near is there room: it is set down again where it is.
            None => self.rests_aside(tree, b, (parent, crew), (why, None), now),
        }
    }

    /// The things `named` that are in a part's way, in words, with who can take them out of it. Empty for none.
    fn in_the_way_said(&self, tree: &Tree, named: &[(Id, bool)]) -> String {
        let crew = |id: Id| {
            let node = tree.handle(id).and_then(|h| tree.node(h))?;
            let kind = node.kind();
            Some(self.loads.get(plain(kind.as_str()))?.crew)
        };
        let each: Vec<String> = (named.iter())
            .map(|(id, loose)| match crew(*id).filter(|_| *loose) {
                Some(n) if self.own_way.left(*id) => format!(
                    "{} (it takes {n} to carry it; this build took it aside {TIMES} times and it is in the way again)",
                    show(*id)
                ),
                Some(1) => format!("{} (one can carry it)", show(*id)),
                Some(n) => format!("{} (it takes {n} to carry it)", show(*id)),
                None => show(*id),
            })
            .collect();
        if each.is_empty() {
            return String::new();
        }
        // #9242: nobody lifts a part to find out whether what cannot be carried is still there.
        let does = match named.iter().any(|(_, loose)| *loose) {
            true => "Whoever may move it can take it aside",
            false => crate::assembly::CREATOR_CAN,
        };
        format!(
            ". In the way: {}. {does}: the build then goes on here by itself",
            each.join(", ")
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #9242: a stool that nobody can carry and a crate that somebody can lie in the way. The one that can be moved is what
    /// is waited for, whichever has the lower id. With only what nobody can carry, that is.
    #[test]
    fn i9242_what_can_be_carried_off_counts_whichever_is_named_first() {
        let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
        for (named, waits_for) in [
            ([(id(1), false), (id(2), true)], (id(2), true)),
            ([(id(1), true), (id(2), false)], (id(1), true)),
            ([(id(1), false), (id(2), false)], (id(1), false)),
        ] {
            let lies = Lies {
                part: id(9),
                read: 0,
                watch: Vec::new(),
                named: named.to_vec(),
                said: String::new(),
            };
            let (thing, loose) = waits_for;
            let thing = Some(thing);
            let tested = Some(Tested::AtRest { thing, loose });
            assert_eq!(lies.reason().tested, tested, "{named:?}");
        }
    }

    /// A part of the build's own is taken aside three times at the most, each time after a longer wait, and from the
    /// start again once it was in a place.
    #[test]
    fn i11574_a_build_takes_its_own_part_aside_only_so_often() {
        const MINUTE: Micros = 60_000_000;
        let id = |n| Id::new(replica::ids::Scope([7; 16]), n).unwrap();
        let (part, mut own) = (id(1), OwnWay::default());
        let mut now = 0;
        for (k, wait) in [1, 2].into_iter().enumerate() {
            let crew = id(10 + k as u64);
            assert!(own.may(part, now));
            own.takes(crew);
            // Asked on every pass, it counts once.
            own.holds(crew, part, now);
            own.holds(crew, part, now + 1);
            assert!(!own.may(part, now + wait * MINUTE - 1));
            now += wait * MINUTE;
        }
        own.takes(id(20));
        own.holds(id(20), part, now);
        assert!(own.left(part) && !own.may(part, now + 1000 * MINUTE));
        own.retain(|_| true, |_| false);
        assert!(own.may(part, now) && !own.left(part));
    }
}
