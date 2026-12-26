//! #9142: a joined build or take-apart that gets no further. For as long as no part of it moves and nobody comes nearer to
//! where the build has them stand, it makes no progress, whatever the reason is. After [`LED_SAID`] of that, each member
//! with nothing to do stands back out of the working space: whoever idles there may be what stops it, also where nothing
//! says so. One who comes back into it by itself is asked again after as long. The count begins again with the next
//! progress.
use super::*;

/// How many walks of one build are kept at the most.
const WALKS: usize = 32;

/// Where the build has one of its members stand, and how near it has come to that since a part last moved.
struct Told {
    who: Id,
    node: Id,
    to: Vec3,
    nearest: i64,
}

/// What a joined build was seen to do since it last made progress. In memory only.
pub(in crate::engine) struct NoProgress {
    /// Since when it makes none.
    since: Micros,
    /// Where each part its crews had was first seen since a part last moved, on the plan's ground.
    parts: BTreeMap<Id, Vec3>,
    /// Kept until a part moves: going to and fro between the same places is no progress.
    told: Vec<Told>,
    /// Who went or stood somewhere for the build as the last pass ended.
    at_work: BTreeSet<Id>,
    /// Who was asked to stand back since the last progress, and when last.
    asked: BTreeMap<Id, Micros>,
}

/// How far `a` is from `b`, up and down included.
fn off(a: Vec3, b: Vec3) -> i64 {
    apart(a, b).saturating_add(a.y.saturating_sub(b.y).saturating_abs())
}

impl NoProgress {
    fn new(now: Micros) -> Self {
        Self {
            since: now,
            parts: BTreeMap::new(),
            told: Vec::new(),
            at_work: BTreeSet::new(),
            asked: BTreeMap::new(),
        }
    }

    /// `part`, which a crew has or is to take, is at `at`.
    fn part(&mut self, part: Id, at: Vec3, now: Micros) {
        let first = *self.parts.entry(part).or_insert(at);
        if off(first, at) >= LED_NEARER {
            *self = Self {
                parts: BTreeMap::from([(part, at)]),
                at_work: std::mem::take(&mut self.at_work),
                ..Self::new(now)
            };
        }
    }

    /// `who` is to stand at `to` on `node`, and is `far` from it.
    fn goes(&mut self, who: Id, (node, to): (Id, Vec3), far: i64, now: Micros) {
        let same = |t: &&mut Told| (t.who, t.node) == (who, node) && off(t.to, to) < LED_NEARER;
        if let Some(t) = self.told.iter_mut().find(same) {
            if far + LED_NEARER <= t.nearest {
                t.nearest = far;
                self.since = now;
                self.asked.clear();
            }
            return;
        }
        if self.told.len() == WALKS {
            self.told.remove(0);
        }
        self.told.push(Told {
            who,
            node,
            to,
            nearest: far,
        });
    }

    fn stalled(&self, now: Micros) -> bool {
        now - self.since >= LED_SAID
    }

    /// Whether `who` may be asked to stand back: not while it was asked less than [`LED_SAID`] ago.
    fn asks(&self, who: Id, now: Micros) -> bool {
        self.asked.get(&who).is_none_or(|at| now - at >= LED_SAID)
    }
}

impl Engine {
    /// The members of build `activity` in `free` stand back where it has made no progress for [`LED_SAID`]: clear
    /// of the build, of its loose parts, of where its crew `crew` has its part and is to lay it, and of the ways and
    /// places of those who are to stand somewhere for it. One who is up on the build stays there: when it comes down is
    /// for the build's own turns to say, for nobody goes past another on the way. Whether anybody was sent.
    pub(super) fn stalled_stand_back(
        &mut self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (activity, plan, crew): (Id, Id, Option<Id>),
        free: &[&Member],
        now: Micros,
    ) -> bool {
        let c = &b.runner.controller;
        let Some(ground) = (tree.handle(plan)).and_then(|h| tree.node(h)?.parent()) else {
            return false;
        };
        let part = crew.and_then(|a| {
            let held = self.carries.get(&a).map(|k| k.board);
            held.or_else(|| named_load(tree, a))
        });
        let middle = |part: Id| {
            let h = tree.handle(part)?;
            let load = self.loads.get(plain(tree.node(h)?.kind().as_str()))?;
            let on = sim::ground::scene::xform_to(tree, h, tree.handle(ground)?).ok()?;
            on.point(load.middle).ok()
        };
        let at = part.and_then(|p| Some((p, middle(p)?)));
        let kept = (self.no_progress.entry(activity)).or_insert_with(|| NoProgress::new(now));
        if let Some((part, at)) = at {
            kept.part(part, at, now);
        }
        // One that never began, and one that stands finished, has nothing to get on with.
        let begun = self.unfinished.contains(&activity) || !kept.told.is_empty();
        if !begun || !kept.stalled(now) {
            return false;
        }
        let kept = &self.no_progress[&activity];
        let idle = |m: &&Member| {
            kept.asks(m.body, now)
                && (c.body(m.body)).is_some_and(|b| b.pose.frame.node == ground)
                && !kept.at_work.contains(&m.body)
                && !self.step_clears.contains_key(&m.body)
                && self.may_send(tree, c, (plan, part.unwrap_or(plan)), m)
        };
        let who: Vec<&Member> = free.iter().copied().filter(idle).collect();
        if who.is_empty() {
            return false;
        }
        let mut ways: Vec<Way> = Vec::new();
        for t in kept.told.iter().filter(|t| t.node == ground) {
            let wide = class_radius(c, t.who) * 1000;
            let from = (c.body(t.who))
                .filter(|m| m.pose.frame.node == ground && !who.iter().any(|w| w.body == t.who))
                .map_or(t.to, |m| m.pose.position);
            ways.push(([from, t.to], wide));
        }
        if let Some((on, laying)) = crew.and_then(|a| self.laying_ways(tree, c, a))
            && on == ground
        {
            ways.extend(laying);
        }
        let mut steps = self.stand_back_from(tree, b, (activity, plan), (&who, ways), now);
        // One who stands clear already is left as it stands.
        steps.retain(|(id, s)| {
            (c.body(*id)).is_some_and(|m| apart(m.pose.position, s.to.0) > LED_NEARER)
        });
        let sent = !steps.is_empty();
        let asked = who.iter().map(|m| (m.body, now));
        if let Some(kept) = self.no_progress.get_mut(&activity) {
            kept.asked.extend(asked);
        }
        self.step_clears.extend(steps);
        sent
    }

    /// Where this pass has the members of each build stand (`places`), and who works for one (`assigned` among them):
    /// read for [`Engine::stalled_stand_back`].
    pub(super) fn told_where(
        &mut self,
        tree: &Tree,
        c: &Controller,
        places: &[Place],
        assigned: &BTreeSet<Id>,
        now: Micros,
    ) {
        let mut builds = std::mem::take(&mut self.no_progress);
        for (build, kept) in &mut builds {
            let of = |a: Id| a == *build || member_parent(tree, a) == Some(*build);
            kept.at_work = (assigned.iter().copied())
                .filter(|id| self.member(*build, *id))
                .collect();
            for (_, who, _, node, to, _) in places.iter().filter(|p| of(p.0)) {
                kept.at_work.insert(*who);
                if let Ok(feet) = stands_on(tree, c, *node, *who) {
                    kept.goes(*who, (*node, *to), off(feet, *to), now);
                }
            }
        }
        self.no_progress = builds;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u64) -> Id {
        Id::new(Scope([9; 16]), n).unwrap()
    }

    fn at(x: i64) -> Vec3 {
        Vec3::new(x * 1000, 0, 0)
    }

    const S: Micros = 1_000_000;

    /// #9142: a build is stalled once no part has moved and nobody has come nearer for ten seconds; either starts the
    /// count again, and a crew that only takes shape again, or is told another place, does not.
    #[test]
    fn i9142_a_build_is_stalled_while_no_part_moves_and_nobody_comes_nearer() {
        let mut p = NoProgress::new(0);
        p.part(id(1), at(0), 0);
        p.goes(id(5), (id(2), at(5000)), 5_000_000, 0);
        assert!(!p.stalled(9 * S) && p.stalled(10 * S));
        // Nearer to where it is to stand.
        p.goes(id(5), (id(2), at(5000)), 4_000_000, 10 * S);
        assert!(!p.stalled(19 * S) && p.stalled(20 * S));
        // Another place, another part: neither is progress.
        p.goes(id(5), (id(2), at(8000)), 7_000_000, 20 * S);
        p.part(id(3), at(900), 20 * S);
        assert!(p.stalled(20 * S));
        // A part that is on its way.
        p.asked.insert(id(6), 20 * S);
        assert!(!p.asks(id(6), 29 * S) && p.asks(id(6), 30 * S));
        p.part(id(1), at(100), 21 * S);
        assert!(!p.stalled(30 * S) && p.stalled(31 * S));
        assert!(p.asked.is_empty() && p.told.is_empty());
    }

    /// #9142: one who goes to and fro between the same two places brings the build no further.
    #[test]
    fn i9142_going_to_and_fro_is_no_progress() {
        let mut p = NoProgress::new(0);
        let (a, z) = ((id(2), at(0)), (id(2), at(3000)));
        for s in 0..20i64 {
            // Three seconds each way.
            let x = (s % 6 - 3).abs() * 1_000_000;
            let (to, far) = if s % 6 < 3 { (a, x) } else { (z, 3_000_000 - x) };
            p.goes(id(5), to, far, s * S);
        }
        assert!(p.since <= 6 * S, "{}", p.since);
        assert!(p.stalled(16 * S));
    }

    /// The list of places does not grow without end.
    #[test]
    fn i9142_a_build_keeps_no_more_than_so_many_places() {
        let mut p = NoProgress::new(0);
        for n in 0..100 {
            p.goes(id(5), (id(2), at(n * 1000)), 1_000_000, 0);
        }
        assert_eq!(p.told.len(), WALKS);
    }
}
