//! An ordinary carry to clear one ready raise. A temporary child has a named
//! load but no placement goal. Its consent ends with the current joins.
use super::*;
use replica::{kinds::solid, tree::Place};
use sim::activity::carry::overlap;

#[derive(Clone)]
pub(super) struct Shift {
    parent: Id,
    pub(super) plan: Id,
    pub(super) raise: (Id, u64),
    start: Place,
    path: Raise,
    foot: Vec3,
    frame: Place,
    stock: BTreeSet<Id>,
    ground: Id,
    site: Place,
    joins: Vec<Id>,
    pub(super) part: Id,
    pub(super) waiting: u64,
    pub(super) at: Vec3,
    lifted: bool,
    cancelled: bool,
}

struct Read {
    version: u64,
    pub(super) plan: Id,
    raise: (Id, u64),
    joins: Vec<Id>,
    veto: Option<Refusal>,
    until: Micros,
}

#[derive(Default)]
pub(in crate::engine) struct RaiseRoom {
    checked: BTreeMap<Id, Read>,
    active: BTreeMap<Id, Shift>,
    // A short or interrupted landing must not repeatedly pick up the same obstruction.
    stopped: BTreeMap<Id, (Id, u64, Id, Place, Vec<Id>)>,
}

pub(super) fn wait() -> Refusal {
    refusal(
        "member.raise-blocked",
        "The raise needs clear floor. Move the loose material clear of the turn and its standing place.",
    )
}

impl RaiseRoom {
    pub(super) fn retain(&mut self, live: impl Fn(&Id) -> bool, carries: &BTreeMap<Id, Carry>) {
        self.stopped.retain(|a, _| live(a));
        self.checked.retain(|a, _| live(a));
        self.active
            .retain(|a, s| live(&s.parent) || carries.contains_key(a));
    }
    pub(super) fn start(&mut self, child: Id, shift: Shift) {
        self.checked.remove(&shift.parent);
        self.stopped.remove(&shift.parent);
        self.active.insert(child, shift);
    }
    pub(super) fn shift(&self, child: Id) -> Option<Shift> {
        self.active.get(&child).cloned()
    }
    pub(super) fn cancel(&mut self, child: Id) {
        if let Some(s) = self.active.get_mut(&child) {
            s.cancelled = true;
        }
    }
    pub(super) fn lifted(&mut self, child: Id) {
        if let Some(s) = self.active.get_mut(&child) {
            s.lifted = true;
        }
    }
}

impl Shift {
    pub(super) fn clears(&self, fields: &BTreeMap<u64, Value>, pos: Vec3, turn: Quat) -> bool {
        if pos.y != 0 || apart(pos, self.at) > skills::route::AT_SPOT {
            return false;
        }
        let Ok(boxes) = solid::now(fields, pos, turn) else {
            return false;
        };
        let [b] = boxes.as_slice() else { return false };
        self.path.clear_to(
            &Fixed::with_heights(vec![b.ring], vec![[b.y0, b.y1]]),
            self.foot,
        )
    }
}

impl Engine {
    pub(in crate::engine) fn current_clearance(&self, tree: &Tree, crew: Id) -> R<()> {
        if let Some(s) = self.raise_room.active.get(&crew)
            && !self.check_pickup(tree, crew, s, s.parent)
        {
            return Err(wait());
        }
        Ok(())
    }

    fn joined_for(&self, tree: &Tree, crew: Id, s: &Shift) -> bool {
        let Some((plan, ms)) = self.scope(tree, s.parent) else {
            return false;
        };
        plan == s.plan
            && !s.cancelled
            && !self.scope_leaving(tree, s.parent)
            && member_parent(tree, crew) == Some(s.parent)
            && s.joins.iter().copied().eq(ms.iter().map(|m| m.intent))
            && self.activities.members(crew).is_some_and(|hands| {
                hands.len() == 2 && hands.iter().all(|m| ms.iter().any(|p| same_join(p, m)))
            })
            && goal_of(tree, crew).is_none()
    }

    pub(super) fn loaded_clearance(&self, tree: &Tree, crew: Id, s: &Shift) -> bool {
        let node = |id| tree.handle(id).and_then(|h| tree.node(h));
        self.joined_for(tree, crew, s)
            && crate::assembly::in_slot(tree, crew, sim::activity::carry::SLOT) == Some(s.part)
            && node(s.plan)
                .is_some_and(|n| n.parent() == Some(s.ground) && n.place() == Some(s.site))
            && node(s.raise.0).is_some_and(|n| {
                n.parent() == Some(s.ground) && n.slot().is_none() && n.place() == Some(s.frame)
            })
            && self.asm.as_ref().is_some_and(|a| {
                a.goal_admits(tree, &self.rules, s.plan, s.raise.1, Some(s.raise.0))
                    .is_ok()
                    && a.structure().waits(tree, s.plan).is_some_and(|ws| {
                        ws.get(&s.raise.1).is_some_and(Vec::is_empty)
                            && ws.get(&s.waiting).is_some_and(|d| d.contains(&s.raise.1))
                    })
            })
            && self.activities.members(s.parent).is_some_and(|ms| {
                s.stock.iter().all(|&id| {
                    node(id).is_some_and(|n| {
                        (id == s.part || n.parent() == Some(s.ground) && n.slot().is_none())
                            && n.audience() == replica::world_model::Audience::Everyone
                            && replica::who_may::ownership(tree, id).is_none()
                            && ms.iter().all(|m| !private(tree, s.plan, id, m.soul))
                    })
                })
            })
            && self.unclaimed(tree, s.parent, Some(crew), s.plan, &[s.waiting], &s.stock)
    }

    fn unclaimed(
        &self,
        tree: &Tree,
        parent: Id,
        except: Option<Id>,
        plan: Id,
        places: &[u64],
        stock: &BTreeSet<Id>,
    ) -> bool {
        self.activities.ids().into_iter().all(|a| {
            Some(a) == except
                || a == parent
                || (!named_load(tree, a).is_some_and(|id| stock.contains(&id))
                    && !self
                        .opened_on(tree, a)
                        .is_some_and(|id| stock.contains(&id))
                    && !self
                        .carry_commits
                        .get(&a)
                        .is_some_and(|(k, _)| stock.contains(&k.board))
                    && !goal_of(tree, a).is_some_and(|(g, k)| g == plan && places.contains(&k))
                    && self.build_parent(tree, a) != Some(plan))
        })
    }

    /// Only the child work checks see the dependent place, never the put path.
    pub(super) fn member_job(&self, tree: &Tree, child: Id) -> Option<(Id, u64)> {
        self.raise_room
            .active
            .get(&child)
            .map(|s| (s.plan, s.waiting))
            .or_else(|| goal_of(tree, child))
    }

    pub(super) fn finish_clearance(
        &mut self,
        tree: &mut Tree,
        c: &Controller,
        parent: Id,
        now: Micros,
    ) {
        let Some((&child, s)) = self
            .raise_room
            .active
            .iter()
            .find(|(_, s)| s.parent == parent)
        else {
            return;
        };
        if self.carries.contains_key(&child) {
            self.raise_room.lifted(child);
            return;
        }
        if self.working(c, child, now) || self.kept.contains_key(&child) {
            return;
        }
        if !s.lifted
            && !s.cancelled
            && self
                .activities
                .members(parent)
                .is_some_and(|ms| s.joins.iter().copied().eq(ms.iter().map(|m| m.intent)))
            && !self.scope_leaving(tree, parent)
        {
            return;
        }
        let rest = tree
            .handle(s.part)
            .and_then(|h| tree.node(h))
            .filter(|n| n.parent() == Some(s.ground) && n.slot().is_none());
        let blocked = rest
            .and_then(|n| {
                n.place()
                    .filter(|p| !s.lifted || !s.clears(n.fields(), p.position, p.orientation))
            })
            .map(|p| (s.plan, s.raise.1, s.part, p, s.joins.clone()));
        if named_load(tree, child) == Some(s.part) {
            if self
                .set_goal(
                    tree,
                    now,
                    child,
                    vec![(sim::activity::carry::F_LOAD, Value::Array(vec![]))],
                )
                .is_err()
            {
                return;
            }
            self.collect(None);
        }
        if let Some(stop) = blocked {
            self.raise_room.stopped.insert(parent, stop);
        }
        self.raise_room.active.remove(&child);
    }

    pub(super) fn before_raise(
        &mut self,
        tree: &Tree,
        (parent, plan): (Id, Id),
        raise: (Id, u64),
        members: &[Member],
        versions: &sim::ground::Versions,
        now: Micros,
    ) -> R<Option<Shift>> {
        let Some(n) = tree.handle(raise.0).and_then(|h| tree.node(h)) else {
            return Ok(None);
        };
        if !self.raise_specs.contains_key(plain(n.kind().as_str())) {
            return Ok(None);
        }
        let version = versions.of(n.parent().ok_or_else(wait)?);
        let joins = members.iter().map(|m| m.intent).collect::<Vec<_>>();
        if let Some(r) = self.raise_room.checked.get(&parent)
            && (r.version, r.plan, r.raise) == (version, plan, raise)
            && r.joins == joins
            && now < r.until
        {
            return r.veto.clone().map_or(Ok(None), Err);
        }
        let found = self.find_clearance(tree, parent, plan, raise, members, None);
        if let Ok(Some(s)) = &found {
            if self
                .raise_room
                .stopped
                .get(&parent)
                .is_some_and(|(g, k, id, at, old)| {
                    (*g, *k, *id, *at) == (plan, raise.1, s.part, s.start) && *old == joins
                })
            {
                return Err(wait());
            }
            return found;
        }
        self.raise_room.checked.insert(
            parent,
            Read {
                version,
                plan,
                raise,
                joins,
                until: now + 1_000_000,
                veto: found.clone().err(),
            },
        );
        found
    }

    pub(super) fn check_pickup(&self, tree: &Tree, crew: Id, s: &Shift, parent: Id) -> bool {
        let Some(ms) = self.activities.members(parent) else {
            return false;
        };
        s.parent == parent
            && s.joins.iter().copied().eq(ms.iter().map(|m| m.intent))
            && self.joined_for(tree, crew, s)
            && named_load(tree, crew) == Some(s.part)
            && goal_of(tree, crew).is_none()
            && self
                .find_clearance(tree, parent, s.plan, s.raise, ms, Some(crew))
                .is_ok_and(|v| {
                    v.is_some_and(|a| {
                        (
                            a.part, a.waiting, a.at, a.start, a.frame, a.path, a.site, a.stock,
                        ) == (
                            s.part,
                            s.waiting,
                            s.at,
                            s.start,
                            s.frame,
                            s.path,
                            s.site,
                            s.stock.clone(),
                        )
                    })
                })
    }

    fn find_clearance(
        &self,
        tree: &Tree,
        parent: Id,
        plan: Id,
        raise: (Id, u64),
        members: &[Member],
        except: Option<Id>,
    ) -> R<Option<Shift>> {
        let node = |id| tree.handle(id).and_then(|h| tree.node(h)).ok_or_else(wait);
        let (frame, slot) = raise;
        let bay = node(plan)?;
        let ground = bay.parent().ok_or_else(wait)?;
        let n = node(frame)?;
        let kind = plain(n.kind().as_str());
        let spec = *self.raise_specs.get(kind).ok_or_else(wait)?;
        let (at, p, lie, reverse) = self.raise_origin(tree, ground, (plan, slot), kind, spec)?;
        if !reverse
            || at.y != 0
            || n.parent() != Some(ground)
            || n.slot().is_some()
            || self
                .raise_here(tree, ground, (plan, slot), frame, at)?
                .is_some()
        {
            return Ok(None);
        }
        let normal = up(spec, (p, lie), at)?;
        let end = solid::now(n.fields(), at, normal.stand).map_err(|_| wait())?;
        let (fixed, _) = fixed_seated(tree, &self.loads, ground).map_err(|_| wait())?;
        let Some((ring, span)) = end
            .iter()
            .find_map(|b| fixed.hit_span(&b.ring, [b.y0, b.y1], &[]))
        else {
            return Ok(None);
        };
        let gh = tree.handle(ground).ok_or_else(wait)?;
        let children = tree.children(gh).ok_or_else(wait)?;
        let mut found = None;
        for &h in children {
            let Some(piece) = tree.node(h) else { continue };
            if piece.slot().is_some() || piece.id() == frame || piece.id() == plan {
                continue;
            }
            let Some(pose) = piece.place() else { continue };
            if !solid::now(piece.fields(), pose.position, pose.orientation).is_ok_and(|boxes| {
                boxes
                    .iter()
                    .any(|b| b.ring == *ring && [b.y0, b.y1] == span)
            }) {
                continue;
            }
            if found.replace(piece.id()).is_some() {
                return Err(wait());
            }
        }
        let Some(part) = found else { return Ok(None) };
        let piece = node(part)?;
        let k = plain(piece.kind().as_str());
        let Some(load) = self.loads.get(k) else {
            return Ok(None);
        };
        if load.crew != 2 || self.raise_specs.contains_key(k) {
            return Ok(None);
        }
        let asm = self.asm.as_ref().ok_or_else(wait)?;
        let waits = asm.structure().waits(tree, plan).ok_or_else(wait)?;
        if !waits.get(&slot).is_some_and(Vec::is_empty) || asm.skipped(plan, slot).is_some() {
            return Err(wait());
        }
        let allowed = &self
            .rules
            .kinds
            .get(bay.kind().as_str())
            .ok_or_else(wait)?
            .slots;
        let mut places = Vec::new();
        for (&id, choices) in allowed {
            if !choices.contains(k) || crate::assembly::in_slot(tree, plan, id).is_some() {
                continue;
            }
            if choices.len() != 1
                || !waits.get(&id).is_some_and(|v| v.contains(&slot))
                || asm.skipped(plan, id).is_some()
            {
                return Err(wait());
            }
            places.push(id);
        }
        let waiting = *places.first().ok_or_else(wait)?;
        let mut stock = BTreeSet::new();
        for &h in children {
            let q = tree.node(h).ok_or_else(wait)?;
            let id = q.id();
            if id != plan
                && self
                    .rules
                    .kinds
                    .get(q.kind().as_str())
                    .is_some_and(|t| t.slots.values().any(|s| s.contains(k)))
            {
                return Err(wait());
            }
            if plain(q.kind().as_str()) != k {
                continue;
            }
            if q.slot().is_some()
                || q.audience() != replica::world_model::Audience::Everyone
                || replica::who_may::ownership(tree, id).is_some()
                || members.iter().any(|m| private(tree, plan, id, m.soul))
            {
                return Err(wait());
            }
            stock.insert(id);
        }
        if stock.len() != places.len() || !stock.contains(&part) {
            return Err(wait());
        }
        if !self.unclaimed(tree, parent, except, plan, &places, &stock) {
            return Err(wait());
        }
        asm.goal_admits(tree, &self.rules, plan, slot, Some(frame))?;
        asm.goal_admits(tree, &self.rules, plan, waiting, Some(part))?;
        let pose = piece.place().ok_or_else(wait)?;
        if pose.position.y != 0
            || pose.orientation != Quat::IDENTITY
                && replica::kinds::solid::tilted(pose.orientation).map_err(|_| wait())?
        {
            return Err(wait());
        }
        let own = sim::ground::scene::solids_under(tree, tree.handle(frame).ok_or_else(wait)?, gh)
            .map_err(|_| wait())?;
        // A coincident installed solid belongs to the scene even if it has the same
        // outline. Do not guess which node a duplicated volume came from.
        let mut all: Vec<_> = fixed
            .quads
            .iter()
            .copied()
            .zip(fixed.heights.iter().copied())
            .collect();
        for volume in own
            .iter()
            .map(|b| (b.ring, [b.y0, b.y1]))
            .chain([(*ring, span)])
        {
            let mut indices = all.iter().enumerate().filter(|(_, v)| **v == volume);
            let (index, _) = indices.next().ok_or_else(wait)?;
            if indices.next().is_some() {
                return Err(wait());
            }
            all.remove(index);
        }
        let (quads, bands) = all.into_iter().unzip();
        let clear = Fixed::with_heights(quads, bands);
        let other = at
            .plus(Vec3::new(at.x - p.x, spec.half_thick, at.z - p.z))
            .map_err(|_| wait())?;
        let q = Quat::from_yaw_mdeg(180_000)
            .and_then(|q| q.then(lie))
            .map_err(|_| wait())?;
        let backwards = up(spec, (other, q), at)?;
        let path = if normal.clear_to(&clear, at) {
            normal
        } else if backwards.clear_to(&clear, at) {
            backwards
        } else {
            return Err(wait());
        };
        let lateral = normal
            .stand
            .unrotate(pose.position.minus(at).map_err(|_| wait())?)
            .map_err(|_| wait())?;
        let sign = if lateral.x < 0 { -1 } else { 1 };
        for extra in [650_000, 1_000_000, 1_350_000] {
            let delta = normal
                .stand
                .rotate(Vec3::new(
                    sign * (spec.half_width + extra) - lateral.x,
                    0,
                    0,
                ))
                .map_err(|_| wait())?;
            let dest = pose.position.plus(delta).map_err(|_| wait())?;
            let boxes = solid::now(piece.fields(), dest, pose.orientation).map_err(|_| wait())?;
            let [b] = boxes.as_slice() else {
                return Err(wait());
            };
            if clear
                .hit_but(&b.ring, [0, load.carried + b.y1], &[])
                .is_some()
                || overlap(ring, &b.ring)
            {
                continue;
            }
            let room = Fixed::with_heights(vec![b.ring], vec![[0, b.y1]]);
            if !path.clear_to(&room, at) {
                continue;
            }
            return Ok(Some(Shift {
                parent,
                plan,
                raise,
                joins: members.iter().map(|m| m.intent).collect(),
                part,
                waiting,
                at: dest,
                start: pose,
                path,
                foot: at,
                site: bay.place().ok_or_else(wait)?,
                frame: n.place().ok_or_else(wait)?,
                ground,
                stock,
                lifted: false,
                cancelled: false,
            }));
        }
        Err(wait())
    }
}
