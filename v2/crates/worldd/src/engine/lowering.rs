//! The landing checks for immediate retirement while a load is lowering.
use super::*;
use replica::kinds::sizes::Size;
use sim::edit::safety::Who;

/// Keep just the inputs used by the successful guard, never the
/// prepared maps. The world can change during the descent.
#[derive(Clone, Debug)]
pub(crate) struct LandingProof {
    pub(crate) basis: Arc<sim::ground::Versions>,
    pub(crate) judged: BTreeMap<Id, Who>,
    pub(crate) classes: BTreeMap<Id, Size>,
    pub(crate) unmapped: u64,
}

impl Engine {
    /// Retain a proof only if the actual bodies are still among
    /// those checked. A new arrival or a new class needs judgment.
    pub(crate) fn check_retirement(
        &mut self,
        bodies: &crate::bodies::Bodies,
        leaving: Id,
        unmapped: u64,
    ) {
        let mut sample = None;
        for (a, p) in &mut self.probes {
            if !self
                .activities
                .members(*a)
                .is_some_and(|m| m.len() == 1 && m[0].body == leaving)
            {
                continue;
            }
            for probe in p {
                let Some(proof) = &probe.proof else { continue };
                let (people, classes) = sample
                    .get_or_insert_with(|| (crate::buildsafe::moving(bodies), bodies.classes()));
                if !Arc::ptr_eq(&proof.basis, &bodies.form_map)
                    || proof.unmapped != unmapped
                    || people.iter().any(|w| {
                        w.body != leaving
                            && (proof.judged.get(&w.body) != Some(w)
                                || classes.get(&w.body) != proof.classes.get(&w.body))
                    })
                {
                    probe.proof = None;
                }
            }
        }
    }

    /// The other people who could rely on a route past the new rest.
    /// Include everyone in the open ground's scene, even on a different
    /// level or on a link. An unknown frame cannot prove exclusion.
    fn retirement_observers(tree: &Tree, c: &Controller, ground: Id, retiring: Option<Id>) -> bool {
        let scene = |mut id: Id| loop {
            let n = tree.node(tree.handle(id)?)?;
            if replica::world_model::plain(n.kind().as_str()) == sim::ground::scene::GROUND {
                return Some(id);
            }
            id = n.parent()?;
        };
        let root = scene(ground);
        c.ids().any(|id| {
            Some(id) != retiring
                && (root.is_none()
                    || c.body(id)
                        .and_then(|m| scene(m.pose.frame.node))
                        .is_none_or(|v| Some(v) == root))
        })
    }

    /// No holder survives this tick (#7270). Check the current track
    /// first. If its rest is no longer legal, search from the actual
    /// occupied pose, never the carrying height or the preview's end.
    pub(super) fn retirement_rest(
        &self,
        c: &Controller,
        tree: &Tree,
        carry: &mut Carry,
        now: Micros,
        retiring: Option<Id>,
        was_lowering: bool,
    ) -> Option<([i64; 2], &'static str)> {
        use sim::activity::carry::outline_at;
        let ground = carry.ground;
        let here = carry.lowering_here()?;
        let (at, Some(level)) = here else { return None };
        let (fixed, _) = fixed_seated(tree, &self.loads, ground).ok()?;
        let points = self.slot_points();
        let places = carry_room::PlacesNow {
            points: &*points,
            now,
        };
        let bodies =
            |q: &sim::activity::carry::Quad| under(c, tree, (ground, level), q, &[], places);
        let clear = |q: &sim::activity::carry::Quad, band: [i64; 2]| {
            crate::setdown::landing_blockers(tree, (&self.entries, now), c, ground, q, band)
                .is_ok_and(|v| v.is_empty())
        };
        let h = carry.hoist?;
        let (_, high) = outline_at(&carry.load, at, 0).ok()?;
        let valid = |plan: &mut Carry, check_routes: bool| -> Result<(), &'static str> {
            if plan.descent_change(&fixed).map_err(|r| r.name)? != 0 {
                return Err("carry.support-changed");
            }
            let end = plan.hoist.as_mut().ok_or("carry.landing-state")?;
            let (q, band) = outline_at(&plan.load, end.to, 0).map_err(|r| r.name)?;
            if !clear(&q, [band[0], high[1].max(band[1])]) {
                return Err(replica::edit::BURIES);
            }
            // An unjudged replacement can be made with other people
            // nearby only if it takes no walking ground away. Reject
            // obviously tall candidates before doing a full preview.
            if check_routes && sim::ground::blocks(band[0], band[1], true, level) {
                return Err("carry.landing-unjudged");
            }
            end.t1 = now;
            self.direct_landing_clear(tree, plan, now, check_routes)
                .map_err(|r| r.name)
        };
        // An unfinished step across must be judged again from here:
        // a body may have arrived along its way.
        let check_routes = Self::retirement_observers(tree, c, ground, retiring);
        let reason = if h.at.0.x == h.to.0.x && h.at.0.z == h.to.0.z {
            // A simultaneous retirement before lowering starts keeps
            // #7353's immediate release. A track already underway may
            // rely on its probe only while the same judgment holds.
            let prior = retiring.is_some()
                && self.probes.get(&carry.activity).is_some_and(|p| {
                    p.iter()
                        .any(|x| x.board == carry.board && x.rest == h.rest && x.proof.is_some())
                });
            match valid(
                carry,
                check_routes && (h.clock.changed_rest || (was_lowering && !prior)),
            ) {
                Ok(()) => return Some(([0, 0], "")),
                Err(rule) => rule,
            }
        } else {
            "carry-load-blocked"
        };
        if at.1.rotate(Vec3::new(0, 1_000_000, 0)).ok()? != Vec3::new(0, 1_000_000, 0) {
            return None;
        }
        let mut plan = carry.planning_copy();
        plan.track.clear();
        plan.hoist = None;
        let straight = plan.release_borne(&fixed, Some(here));
        let try_place = |plan: &mut Carry, d: [i64; 2]| {
            plan.hoist = None;
            plan.aside = Some(d);
            plan.release(tree, now, ground, Some(here), "souls:partner-left")
                .is_ok()
                && valid(plan, check_routes).is_ok()
        };
        let d = if straight && try_place(&mut plan, [0, 0]) {
            [0, 0]
        } else {
            plan.hoist = None;
            plan.planning_copy()
                .accepted_asides(
                    Some(here),
                    &fixed,
                    bodies,
                    |d, q, band| {
                        (!check_routes || !sim::ground::blocks(band[0], band[1], true, level))
                            && clear(q, band)
                            && try_place(&mut plan, d)
                    },
                    1,
                )
                .ok()?
                .first()
                .copied()?
        };
        let mut end = plan.hoist?;
        end.transfer = h.transfer;
        end.by = h.by;
        end.t0 = h.t0;
        carry.hoist = Some(end);
        Some((d, reason))
    }

    /// A final retirement can succeed without fulfilling the explicit
    /// request already on the way down. Check the actual transfer in
    /// the original rest frame. A change of support height alone is OK.
    pub(super) fn retirement_reply(
        &mut self,
        tree: &Tree,
        carry: &Carry,
        requested: Option<sim::activity::carry::Hoist>,
        supported: bool,
    ) {
        let Some(h) = requested else { return };
        let Some((id, soul)) = h.by else { return };
        if self.answering.get(&carry.activity) != Some(&id) {
            return;
        }
        let (ground, at, turn) = h.rest;
        if supported
            && tree
                .handle(carry.board)
                .and_then(|b| tree.node(b))
                .is_some_and(|n| {
                    n.parent() == Some(ground)
                        && n.slot().is_none()
                        && n.place().is_some_and(|p| {
                            p.position.x == at.x && p.position.z == at.z && p.orientation == turn
                        })
                })
        {
            return;
        }
        let detail = if supported {
            "The last carrier left. The load had to rest at another place. Inspect its position before continuing."
        } else {
            "The last carrier left without a safe rest. The load remains unsupported at its last position."
        };
        self.answering.remove(&carry.activity);
        self.interrupted_landings
            .push((id, soul, refusal("act.interrupted", detail)));
    }

    /// A sufficient test for a new emergency rest, never a replacement
    /// for the normal off-clock guard. A loose load on open ground adds
    /// no walkable top. Its boxes must all be low enough to step over
    /// even at the lowest terrain under each (as in ground preparation).
    /// A floor may connect to other levels: no such shortcut there.
    fn leaves_walks_open(tree: &Tree, carry: &Carry) -> bool {
        use sim::ground::scene::{self, Terrain};
        let (Some(ground), Some(load)) = (tree.handle(carry.ground), tree.handle(carry.board))
        else {
            return false;
        };
        if tree
            .node(ground)
            .is_none_or(|n| replica::world_model::plain(n.kind().as_str()) != scene::GROUND)
        {
            return false;
        }
        let Ok(terrain) = Terrain::of(tree, carry.ground) else {
            return false;
        };
        let Ok(solids) = scene::solids_under(tree, load, ground) else {
            return false;
        };
        !solids.is_empty()
            && solids.iter().all(|s| {
                let height = scene::box_over_ground(terrain.as_ref(), s);
                let top = scene::box_over_lowest(terrain.as_ref(), s);
                let bottom = height - (s.y1 - s.y0);
                top <= sim::ground::BODY_LOW * 1000 && !sim::ground::blocks(bottom, top, true, 0)
            })
    }

    /// A direct fallback bypasses the map drain. Preview only the last
    /// step, only when someone else is lowering or an unjudged new
    /// placement must leave routes intact. Nothing is kept.
    pub(super) fn direct_landing_clear(
        &self,
        live: &Tree,
        carry: &Carry,
        now: Micros,
        check_routes: bool,
    ) -> R<()> {
        let mut others = self
            .lowering_poses()
            .filter(|c| c.activity != carry.activity)
            .peekable();
        if !check_routes && others.peek().is_none() {
            return Ok(());
        }
        let mut copy = carry.planning_copy();
        let mut tree = live.frozen();
        let mut mint = self.mint.clone();
        if !copy.lower(&mut tree, now, || {
            mint.mint()
                .map_err(|e| refusal("id-counter-exhausted", e.to_string()))
        })? {
            return Err(refusal(
                "carry.landing-state",
                "the landing has not reached its rest",
            ));
        }
        if check_routes && !Self::leaves_walks_open(&tree, carry) {
            return Err(refusal(
                "carry.landing-unjudged",
                "the new rest could close a route",
            ));
        }
        for other in others {
            clear_of_lowering(other, &tree, &[carry.board])?;
        }
        Ok(())
    }
}
