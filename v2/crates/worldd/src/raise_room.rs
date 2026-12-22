//! An ordinary carry to clear one ready raise. A temporary child has a named
//! load but no placement goal. Its consent ends with the current joins.
use super::*;
use replica::kinds::solid;
use sim::activity::carry::overlap;

#[derive(Clone)]
pub(super) struct Shift {
    parent: Id,
    plan: Id,
    raise: (Id, u64),
    joins: Vec<Id>,
    pub(super) part: Id,
    pub(super) waiting: u64,
    pub(super) at: Vec3,
    lifted: bool,
    cancelled: bool,
}

struct Read {
    version: u64,
    plan: Id,
    raise: (Id, u64),
    joins: Vec<Id>,
    found: R<Option<Shift>>,
    until: Micros,
}

#[derive(Default)]
pub(in crate::engine) struct RaiseRoom {
    checked: BTreeMap<Id, Read>,
    active: BTreeMap<Id, Shift>,
}

#[track_caller]
pub(super) fn wait() -> Refusal {
    static ERR:std::sync::atomic::AtomicU32=std::sync::atomic::AtomicU32::new(0);
    if ERR.fetch_add(1,std::sync::atomic::Ordering::Relaxed)<15 {
        eprintln!("RAISE WAIT {}",std::panic::Location::caller().line());
    }
    refusal(
        "member.raise-blocked",
        "The raise needs clear floor. Move the loose material clear of the turn and its standing place.",
    )
}

impl RaiseRoom {
    pub(super) fn retain(&mut self, live: impl Fn(&Id) -> bool, carries: &BTreeMap<Id, Carry>) {
        self.checked.retain(|a, _| live(a));
        self.active
            .retain(|a, s| live(&s.parent) || carries.contains_key(a));
    }
    pub(super) fn start(&mut self, child: Id, shift: Shift) {
        self.checked.remove(&shift.parent);
        eprintln!("RAISE START {} {} {:?}",shift.raise.1,shift.waiting,shift.at); self.active.insert(child, shift);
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

impl Engine {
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
        if named_load(tree, child).is_some() {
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
            return r.found.clone();
        }
        let found = self.find_clearance(tree, parent, plan, raise, members, None);
        self.raise_room.checked.insert(
            parent,
            Read {
                version,
                plan,
                raise,
                joins,
                until: now + 1_000_000,
                found: found.clone(),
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
            && !s.cancelled
            && named_load(tree, crew) == Some(s.part)
            && goal_of(tree, crew).is_none()
            && self
                .find_clearance(tree, parent, s.plan, s.raise, ms, Some(crew))
                .is_ok_and(|v| {
                    v.is_some_and(|a| (a.part, a.waiting, a.at) == (s.part, s.waiting, s.at))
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
        for a in self.activities.ids() {
            if Some(a) == except || a == parent {
                continue;
            }
            if named_load(tree, a)
                .or_else(|| self.opened_on(tree, a))
                .is_some_and(|id| stock.contains(&id))
                || goal_of(tree, a).is_some_and(|(g, s)| g == plan && places.contains(&s))
                || self.build_parent(tree, a) == Some(plan)
            {
                return Err(wait());
            }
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
        let (quads, bands) = fixed
            .quads
            .iter()
            .copied()
            .zip(fixed.heights.iter().copied())
            .filter(|(q, h)| {
                !(*q == *ring && *h == span
                    || own.iter().any(|b| b.ring == *q && [b.y0, b.y1] == *h))
            })
            .unzip();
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
                lifted: false,
                cancelled: false,
            }));
        }
        Err(wait())
    }
}
