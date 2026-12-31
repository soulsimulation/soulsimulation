//! Where a load is laid down: the place looked for, judged and held.

use super::*;

impl Engine {
    /// Where a lone holder `holder` lays its seated `part` down beside its bay (0.135 A2): its ground, the middle of
    /// its resting place at carrying height (C3's set-down takes it down from there), its turn, and its load. The holder
    /// must be within reach of it. The sides of the part in its bay's frame are tried out of the bay first, then the
    /// free side nearest the holder, never into the bay: each a resting place [`LAY_OUT`] out, the part lying along
    /// that side. A side is taken when the plan area the part sweeps from where it stands to where it rests (their
    /// hull, as C4's route check sweeps a lift) is clear of fixed geometry (`carry::Fixed`), of every other part the
    /// joined-part rule reads at any height, and of every body but its holder's, and its resting outline of its holder
    /// too; else `laydown.no-room`, stated over a body that alone is in the way of a side (#9563): one the crew may be
    /// told of before one it may not.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lay_place(
        &self,
        tree: &Tree,
        c: &Controller,
        holder: Id,
        part: Id,
        reach: bool,
        skip: &[Id],
    ) -> Result<(Id, Vec3, replica::pose::Quat, Load), crate::assembly::Stated> {
        use sim::activity::carry::{Fixed, Quad, outline, overlap};
        let node = |id: Id| tree.handle(id).and_then(|h| tree.node(h));
        let pn = node(part).ok_or_else(|| refusal("part-missing", show(part)))?;
        let load = self
            .loads
            .for_kind(pn.kind().as_str())
            .copied()
            .unwrap_or_else(Load::board);
        let (ground, at) = stands(c, holder)?;
        let (ph, gh) = match (tree.handle(part), tree.handle(ground)) {
            (Some(p), Some(g)) => (p, g),
            _ => return Err(refusal("part-missing", show(part)).into()),
        };
        let x = sim::ground::scene::xform_to(tree, ph, gh).map_err(|e| refusal("part-pose", e))?;
        if reach && apart(at, x.pos) > crate::assembly::GRASP {
            return Err(refusal("part.out-of-reach", show(part)).into());
        }
        let fixed = Fixed::of(tree, ground).map_err(|e| refusal("laydown.geometry", e))?;
        // Every other part the rule reads, at any height, as a square about its middle as wide as it is long; by its
        // own outline where nobody else can take the part over (#7794).
        let close =
            (self.activities.holder(holder)).is_some_and(|crew| self.nobody_takes_over(tree, crew));
        let is_part = |k: &str| self.asm.as_ref().is_some_and(|s| s.is_part(k));
        let mut others: Vec<Quad> = Vec::new();
        let mut stack = vec![tree.root()];
        while let Some(h) = stack.pop() {
            stack.extend(tree.children(h).unwrap_or(&[]).iter().copied());
            let Some(n) = tree.node(h) else { continue };
            if n.id() == part || skip.contains(&n.id()) || !is_part(n.kind().as_str()) {
                continue;
            }
            let Ok(o) = sim::ground::scene::xform_to(tree, h, gh) else {
                continue;
            };
            let l = self
                .loads
                .for_kind(n.kind().as_str())
                .copied()
                .unwrap_or_else(Load::board);
            if let Some(own) = close.then(|| steps::own_outline(&l, &o)).flatten() {
                others.push(own);
                continue;
            }
            let m = o
                .rot
                .rotate(l.middle)
                .map_or(o.pos, |v| Vec3::new(o.pos.x + v.x, 0, o.pos.z + v.z));
            let r = l.half_length;
            others.push([
                [m.x - r, m.z - r],
                [m.x + r, m.z - r],
                [m.x + r, m.z + r],
                [m.x - r, m.z + r],
            ]);
        }
        // Bodies on this ground, in its frame (`place_of`), each a square of a body's radius; its holder apart.
        let radius = sim::ground::HUMAN_RADIUS * 1000;
        let square = |p: [i64; 2]| -> Quad {
            [
                [p[0] - radius, p[1] - radius],
                [p[0] + radius, p[1] - radius],
                [p[0] + radius, p[1] + radius],
                [p[0] - radius, p[1] + radius],
            ]
        };
        let (mut bodies, mut own) = (Vec::new(), None);
        for id in c.ids() {
            let Some(m) = c.body(id) else { continue };
            let (on, p) = sim::index::place_of(m);
            if on != ground {
                continue;
            }
            match id == holder {
                true => own = Some(square(p)),
                false => bodies.push((id, square(p))),
            }
        }
        // The bodies alone in the way of a side no wall or part blocks (E16): named in the refusal, so the holder
        // can ask them to stand clear.
        let mut in_way: BTreeSet<Id> = BTreeSet::new();
        // A side only the holder's own body stands on: it steps aside and lays it down again.
        let mut own_only = false;
        // The part's own footprint where it stands, and its own fixed outlines, which it leaves.
        let (lx, lz) = (
            load.half_length.max(load.half_width),
            load.half_width.min(load.half_length),
        );
        let own_plan = close.then(|| steps::own_outline(&load, &x)).flatten();
        let unit = |v: Vec3| x.rot.rotate(v).map(|r| [r.x, r.z]);
        let to_holder = [at.x - x.pos.x, at.z - x.pos.z];
        let bay_at = pn
            .parent()
            .and_then(|b| tree.handle(b))
            .and_then(|bh| sim::ground::scene::xform_to(tree, bh, gh).ok())
            .map_or(x.pos, |b| b.pos);
        let outward = [x.pos.x - bay_at.x, x.pos.z - bay_at.z];
        let dot = |d: &[i64; 2], v: [i64; 2]| {
            i128::from(d[0]) * i128::from(v[0]) + i128::from(d[1]) * i128::from(v[1])
        };
        // Each side as a vector LAY_OUT long, along the part's own axes (exact, not rounded to a diagonal).
        let mut sides: Vec<[i64; 2]> = [
            Vec3::new(LAY_OUT, 0, 0),
            Vec3::new(-LAY_OUT, 0, 0),
            Vec3::new(0, 0, LAY_OUT),
            Vec3::new(0, 0, -LAY_OUT),
        ]
        .into_iter()
        .filter_map(|v| unit(v).ok())
        .collect();
        sides.retain(|d| dot(d, outward) >= 0);
        sides.sort_by_key(|d| (dot(d, outward) <= 0, -dot(d, to_holder)));
        // Its own fixed outlines, and those of the parts it is joined to (`skip`, which it slides off): those lying
        // wholly within one of their plan footprints where they stand.
        let boxes: Vec<[i64; 4]> = std::iter::once(part)
            .chain(skip.iter().copied())
            .filter_map(|id| self.plan_box(tree, id, gh))
            .collect();
        let mine = |q: &Quad| {
            boxes.iter().any(|b| {
                q.iter()
                    .all(|p| p[0] >= b[0] && p[0] <= b[2] && p[1] >= b[1] && p[1] <= b[3])
            })
        };
        let scaled = |d: [i64; 2], by: i64| {
            [
                (i128::from(d[0]) * i128::from(by) / i128::from(LAY_OUT)) as i64,
                (i128::from(d[1]) * i128::from(by) / i128::from(LAY_OUT)) as i64,
            ]
        };
        let free = sides.into_iter().find_map(|d| {
            let c0 = [x.pos.x + d[0], x.pos.z + d[1]];
            let along = [-d[1], d[0]];
            let a = scaled(along, load.half_length);
            let rest = outline(
                [c0[0] + a[0], c0[1] + a[1]],
                [c0[0] - a[0], c0[1] - a[1]],
                &load,
            );
            // The sweep: from the part's far edge behind where it stands to the far edge of where it rests, as wide as
            // the larger of the two. Read by its own outline, it stands only as deep as it is.
            let lz = own_plan.as_ref().map_or(lz, |q| {
                let behind =
                    |p: &[i64; 2]| -dot(&d, [p[0] - x.pos.x, p[1] - x.pos.z]) / i128::from(LAY_OUT);
                q.iter().map(behind).max().map_or(lz, |b| b.max(0) as i64)
            });
            let (from, to) = (scaled(d, -lz), scaled(d, LAY_OUT + load.half_width));
            let mid = [
                x.pos.x + (from[0] + to[0]) / 2,
                x.pos.z + (from[1] + to[1]) / 2,
            ];
            let half_d = (LAY_OUT + load.half_width + lz) / 2;
            let e = scaled(d, half_d);
            let sweep_load = Load {
                half_length: half_d,
                half_width: load.half_length.max(lx),
                ..load
            };
            let sweep = outline(
                [mid[0] + e[0], mid[1] + e[1]],
                [mid[0] - e[0], mid[1] - e[1]],
                &sweep_load,
            );
            let fixed_hit = fixed
                .within([
                    sweep.iter().map(|p| p[0]).min().unwrap_or(0),
                    sweep.iter().map(|p| p[1]).min().unwrap_or(0),
                    sweep.iter().map(|p| p[0]).max().unwrap_or(0),
                    sweep.iter().map(|p| p[1]).max().unwrap_or(0),
                ])
                .into_iter()
                .filter(|q| !mine(q))
                .any(|q| overlap(&sweep, q));
            let walled = fixed_hit || others.iter().any(|q| overlap(&sweep, q));
            let standing: Vec<Id> = bodies
                .iter()
                .filter(|(_, b)| overlap(&sweep, b))
                .map(|(id, _)| *id)
                .collect();
            let mine = own.as_ref().is_some_and(|b| overlap(&rest, b));
            let clear = !walled && standing.is_empty() && !mine;
            own_only |= !walled && standing.is_empty() && mine;
            if !walled {
                in_way.extend(standing);
            }
            clear.then_some((c0, along))
        });
        let Some((c0, along)) = free else {
            // E16: a refusal names a next step. Bodies standing where it would lie are named (they may be asked to
            // stand clear): two at most, and only those everyone may see, the rest counted, so it fits an answer. A
            // side only the holder stands on: it steps aside. With every side walled, another Soul joining the crew
            // can take it down with this one.
            let detail = if !in_way.is_empty() {
                format!(
                    "{}: {} stand{} where it would lie; next: ask them to stand clear, then lay it down again",
                    show(part),
                    named(tree, &in_way),
                    if in_way.len() == 1 { "s" } else { "" }
                )
            } else if own_only && self.activities.unclaimed_in(holder).is_some() {
                // #7773: this holder is bound to the part ([`Engine::bound_unclaimed`]): it cannot step aside.
                format!(
                    "{}: its holder stands where it would lie and is bound to it; next: ask another Soul to join this \
                     crew, and the world lets the holder go",
                    show(part)
                )
            } else if own_only {
                format!(
                    "{}: its holder stands where it would lie; next: step aside, then lay it down again",
                    show(part)
                )
            } else {
                // #9084: a member of the crew whose hands are not on the part (a helper that joined with them full)
                // is named, with the step it takes: no other Soul need join.
                let idle: BTreeSet<Id> = sim::slots::hands::on_load(tree, holder)
                    .and_then(|on| {
                        let named = holders_on(tree, on.activity, part).unwrap_or_default();
                        self.activities.members(on.activity).map(|ms| {
                            ms.iter()
                                .map(|m| m.body)
                                .filter(|b| *b != holder && !named.contains(b))
                                .collect()
                        })
                    })
                    .unwrap_or_default();
                // R101: one body named, one that everyone may see, else "someone"; its next step an act that works.
                let seen = |b: &Id| {
                    tree.handle(*b)
                        .and_then(|h| tree.node(h))
                        .is_some_and(|n| n.audience() == replica::world_model::Audience::Everyone)
                };
                let who = idle
                    .iter()
                    .find(|b| seen(b))
                    .map_or("someone".to_owned(), |b| show(*b));
                match idle.first() {
                    Some(_) => format!(
                        "{}: no side clear of walls and parts; {who} in this crew has no hands on it; next: {who} \
                         frees its hands (hands:set-down) and asks part:unseat with this crew, or {} cancels its leave",
                        show(part),
                        show(holder)
                    ),
                    None => format!(
                        "{}: no side clear of walls and parts; next: ask another Soul to join this crew, then take it \
                         down together (part:unseat)",
                        show(part)
                    ),
                }
            };
            let crew = sim::slots::hands::on_load(tree, holder).map(|on| on.activity);
            let told = |b: &&Id| crew.is_some_and(|crew| self.told_of(tree, crew, **b));
            let by = in_way.iter().find(told).or(in_way.first());
            let name = "laydown.no-room";
            return Err(match by {
                Some(by) => crate::assembly::in_the_way(name, tree, &self.closed, *by, |_| detail),
                None => refusal(name, detail).into(),
            });
        };
        // At the ground's height where it rests (raised or sloped terrain), as C4's set-down rests a load at its
        // carriers' feet; read near its bay's base (its own, out of a bay), never near a far-off holder's feet.
        let base = sim::ground::scene::Terrain::within(
            tree,
            ground,
            [c0[0] - 1, c0[1] - 1, c0[0] + 1, c0[1] + 1],
        )
        .ok()
        .flatten();
        let floor = sim::ground::scene::Terrain::ground(base.as_ref(), c0[0], c0[1], bay_at.y);
        let place = Vec3::new(c0[0], floor + load.carried, c0[1]);
        Ok((
            ground,
            place,
            sim::activity::carry::yaw_toward(along)?,
            load,
        ))
    }

    /// The plan box of part `id` where it stands, in the frame of ground `gh` (µm): its long axis's ends (its kind's
    /// load, C4) widened by its half width and 10 mm.
    fn plan_box(&self, tree: &Tree, id: Id, gh: replica::tree::Handle) -> Option<[i64; 4]> {
        let h = tree.handle(id)?;
        let l = self
            .loads
            .for_kind(tree.node(h)?.kind().as_str())
            .copied()
            .unwrap_or_else(Load::board);
        let x = sim::ground::scene::xform_to(tree, h, gh).ok()?;
        let a = x.point(l.middle.plus(l.long).ok()?).ok()?;
        let b = x.point(l.middle.minus(l.long).ok()?).ok()?;
        let w = l.half_width + 10_000;
        Some([
            a.x.min(b.x) - w,
            a.z.min(b.z) - w,
            a.x.max(b.x) + w,
            a.z.max(b.z) + w,
        ])
    }

    /// Whether `quad` (a resting outline on `ground`, µm) is clear of fixed geometry (`part`'s own outlines aside), of
    /// every other part B18 reads, at any height, and of every body but `skip`'s.
    pub(super) fn room_at(
        &self,
        tree: &Tree,
        c: &Controller,
        ground: Id,
        part: Id,
        quad: &sim::activity::carry::Quad,
        skip: Id,
    ) -> bool {
        use sim::activity::carry::{Fixed, overlap};
        let (Some(gh), Some(ph)) = (tree.handle(ground), tree.handle(part)) else {
            return false;
        };
        let Ok(fixed) = Fixed::of(tree, ground) else {
            return false;
        };
        let Ok(x) = sim::ground::scene::xform_to(tree, ph, gh) else {
            return false;
        };
        let hw = tree
            .node(ph)
            .and_then(|n| self.loads.for_kind(n.kind().as_str()))
            .map_or(0, |l| l.half_width)
            + 10_000;
        let mine = |q: &sim::activity::carry::Quad| {
            q.iter()
                .all(|p| (p[0] - x.pos.x).abs() <= hw && (p[1] - x.pos.z).abs() <= hw)
        };
        let b = [
            quad.iter().map(|p| p[0]).min().unwrap_or(0),
            quad.iter().map(|p| p[1]).min().unwrap_or(0),
            quad.iter().map(|p| p[0]).max().unwrap_or(0),
            quad.iter().map(|p| p[1]).max().unwrap_or(0),
        ];
        if fixed
            .within(b)
            .into_iter()
            .any(|q| !mine(q) && overlap(quad, q))
        {
            return false;
        }
        let is_part = |k: &str| self.asm.as_ref().is_some_and(|s| s.is_part(k));
        let mut stack = vec![tree.root()];
        while let Some(h) = stack.pop() {
            stack.extend(tree.children(h).unwrap_or(&[]).iter().copied());
            let Some(n) = tree.node(h) else { continue };
            if n.id() == part || !is_part(n.kind().as_str()) {
                continue;
            }
            let Ok(o) = sim::ground::scene::xform_to(tree, h, gh) else {
                continue;
            };
            let r = self
                .loads
                .for_kind(n.kind().as_str())
                .map_or(1_000_000, |l| l.half_length);
            let sq = [
                [o.pos.x - r, o.pos.z - r],
                [o.pos.x + r, o.pos.z - r],
                [o.pos.x + r, o.pos.z + r],
                [o.pos.x - r, o.pos.z + r],
            ];
            if overlap(quad, &sq) {
                return false;
            }
        }
        let radius = sim::ground::HUMAN_RADIUS * 1000;
        !c.ids()
            .filter(|id| *id != skip)
            .filter_map(|id| c.body(id))
            .any(|m| {
                let (on, p) = sim::index::place_of(m);
                on == ground
                    && overlap(
                        quad,
                        &[
                            [p[0] - radius, p[1] - radius],
                            [p[0] + radius, p[1] - radius],
                            [p[0] + radius, p[1] + radius],
                            [p[0] - radius, p[1] + radius],
                        ],
                    )
            })
    }

    /// A lone holder `holder` of crew `activity` lays its seated `part` down beside its bay ([`Engine::lay_place`]), at
    /// rest as its kind's entry lays it (C3's set-down, C4's load); written through the walkers' maps as a seating is,
    /// and refused by B18 when another part hangs by it: asked here already, so that one that cannot be written is never
    /// sent to have maps made (#7794). Then its holder may leave. The hold ends in the same commit, as
    /// at a carry's set-down and at a lowering's end: the hands on the part let go of it ([`grips::RELEASED`]) and are
    /// free for whatever its Soul does next, the crew's node is on the ground again ([`Engine::off_the_part`]), and the
    /// shares kept for holders who went ([`sim::structure::F_KEPT`]) are kept no more (#9776). Refused at its commit,
    /// the hold is as it was.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lay_down(
        &mut self,
        tree: &mut Tree,
        c: &Controller,
        by: (Id, Id),
        activity: Id,
        holder: Id,
        part: Id,
        now: Micros,
    ) -> R<()> {
        let node = |id: Id| tree.handle(id).and_then(|h| tree.node(h));
        let pn = node(part).ok_or_else(|| refusal("part-missing", show(part)))?;
        if node(activity).and_then(|n| n.parent()) != Some(part) {
            return Err(refusal("part.not-held", show(activity)));
        }
        let bay = pn.parent();
        let in_bay = pn.parent().and_then(&node).is_some_and(|b| {
            self.asm
                .as_ref()
                .is_some_and(|s| s.is_bay(b.kind().as_str()))
        });
        if !in_bay {
            return Err(refusal("part.not-seated", show(part)));
        }
        let audience = node(activity)
            .map(|n| n.audience())
            .ok_or_else(|| refusal("activity-missing", show(activity)))?;
        let (ground, place, yaw, load) = self
            .lay_place(tree, c, holder, part, true, &[])
            .map_err(|why| self.stated(activity, why))?;
        let mut carry = Carry::new(
            activity,
            part,
            ground,
            audience,
            self.header.clone(),
            self.rules.clone(),
        );
        carry.load = load;
        carry.track.push((now, place, yaw));
        let transfer = self
            .mint
            .mint()
            .map_err(|e| refusal("id-counter-exhausted", e.to_string()))?;
        let was = tree.frozen();
        carry.set_down_here(tree, now, ground, None, transfer)?;
        let moved: Vec<Effect> = carry.log.parts.drain(..).flatten().collect();
        if let Some(asm) = &self.asm {
            asm.structure().check(&was, &moved)?;
        }
        let n = self.activities.stream.len();
        let foot = Vec3::new(place.x, place.y - carry.load.carried, place.z);
        let over = self.hold_over(tree, now, by, (activity, audience), ground, (foot, yaw));
        if let Err(r) = over {
            // Nothing of a refused lay-down is said later: its crew holds the part as before.
            self.activities.stream.truncate(n);
            return Err(r);
        }
        let effects: Vec<Effect> = (moved.into_iter())
            .chain(self.activities.stream.drain(n..))
            .map(|mut e| {
                e.envelope.cause = Cause::Intent(by.0);
                e.envelope.actor = Actor::Soul(by.1);
                e
            })
            .collect();
        let asm = self
            .asm
            .as_mut()
            .ok_or_else(|| refusal("seating-off", "the world's kinds join no parts"))?;
        // #5374: the bay's waits, in the same part.
        let mut effects = effects;
        effects.extend(asm.waits_written(tree, now, bay));
        asm.ready.push(crate::assembly::Ready {
            by: Some(by),
            activity,
            step: crate::assembly::Step::Laid,
            effects,
            holders: Vec::new(),
        });
        self.laying.insert(activity);
        Ok(())
    }

    /// Crew `activity`'s hold on a part its last holder lays down is over, written with the activities' entries: its
    /// kept shares end, its node goes from under the part to `at` in the frame of `floor` ([`Engine::off_the_part`]) and
    /// its hands let go.
    fn hold_over(
        &mut self,
        tree: &mut Tree,
        now: Micros,
        by: (Id, Id),
        (activity, audience): (Id, replica::world_model::Audience),
        floor: Id,
        at: (Vec3, replica::pose::Quat),
    ) -> R<()> {
        if kept_of(tree, activity) > 0 {
            self.mark(tree, now, activity, audience, 0)?;
        }
        self.off_the_part(tree, now, (activity, audience), floor, at)?;
        regrip(
            &mut self.activities,
            tree,
            activity,
            grips::RELEASED,
            None,
            (now, Actor::Soul(by.1), Cause::Intent(by.0)),
        )
    }

    /// Whether no part of crew `activity` waits to be written after a try that went stale ([`Engine::retry`]).
    pub(crate) fn first_try(&self, activity: Id) -> bool {
        !self.retried.contains_key(&activity) && !self.seat_since.contains_key(&activity)
    }

    /// A part `r` (not a take) whose walkers' maps went stale before its commit (0.135 A2: a retiring holder's body
    /// left meanwhile; #5067: a raise's or a seating's end while bodies walk): prepared again from the world as it is
    /// then, once a tick, at most [`RETRIES`] times; `false` when it has been, and it is refused. A seating at the end
    /// of a raise's or a set-in's track (FOR-FABLE 15) is under way: it is prepared again for up to the world's seat wait
    /// ([`SEAT_WAIT`]) of world time from its first stale try, counted from where the clock has got to then
    /// ([`Engine::opened`], #8305), and its raise does not count that as a commit that never
    /// came back. Past it a raise stops held where it stands (`raise.map-busy`, never turned back); a set-in is refused.
    pub fn retry(&mut self, r: crate::assembly::Ready, now: Micros, live: &Tree) -> bool {
        if self.overtaken(&r).is_err()
            || r.step == crate::assembly::Step::GenericLanding && !self.same_landing(&r)
        {
            return false;
        }
        if r.step.seating() {
            let since = match self.seat_since.get(&r.activity) {
                Some(since) => *since,
                None => {
                    let since = self.opened(now);
                    self.seat_since.insert(r.activity, since);
                    since
                }
            };
            if now.saturating_sub(since) > self.seat_wait {
                self.seat_since.remove(&r.activity);
                // A raise stops held where it stands; a set-in's seating is refused as before.
                return self.raise_busy(&r, now, live);
            }
        } else {
            let n = self.retried.entry(r.activity).or_insert(0);
            *n += 1;
            if *n > RETRIES {
                self.retried.remove(&r.activity);
                return false;
            }
        }
        // It came back: a raise waits anew for its take, as for its end (#10418).
        self.raise_waits(r.activity);
        if matches!(
            r.step,
            crate::assembly::Step::GenericLift | crate::assembly::Step::GenericLanding
        ) {
            if self.ready_current(&r).is_err() {
                return false;
            }
            self.carry_ready.push(r);
            return true;
        }
        match self.asm.as_mut() {
            Some(asm) => {
                asm.ready.push(r);
                true
            }
            None => false,
        }
    }

    /// Half of `part` in its own frame, µm (its entry's bounds): where its ends and faces are.
    pub(super) fn half_width(&self, tree: &Tree, part: Id) -> Option<Vec3> {
        let n = tree.handle(part).and_then(|h| tree.node(h))?;
        Some(self.loads.for_kind(n.kind().as_str())?.half)
    }

    /// The load `part` is as its kind's entry states it, turned as it is held in its crew's slot (0.135 C4's
    /// `Load`), so a carry that breaks off sets it down the way it is held.
    pub(super) fn held_load(&self, tree: &Tree, part: Id, admitted: Option<Load>) -> Option<Load> {
        let n = tree.handle(part).and_then(|h| tree.node(h))?;
        let l = admitted
            .as_ref()
            .or_else(|| self.loads.for_kind(n.kind().as_str()))?;
        let (at, turn) = n.place().map(|p| (p.position, p.orientation))?;
        Some(l.held_at(at, turn).unwrap_or(Load { turn, ..*l }))
    }

    /// The takes and seatings to commit through the walkers' maps (0.135 A2, `crate::answers`), and the seatings
    /// refused when their track ended (the intent, its Soul and why).
    pub fn assembled(&mut self) -> (Vec<crate::assembly::Ready>, Vec<(Id, Id, Refusal)>) {
        let mut ready = std::mem::take(&mut self.carry_ready);
        let mut refused = match self.asm.as_mut() {
            Some(s) => {
                ready.append(&mut s.ready);
                std::mem::take(&mut s.refused)
            }
            None => Vec::new(),
        };
        refused.append(&mut self.interrupted_landings);
        (ready, refused)
    }

    /// The crews' parts that go to the edit checker's thread as this tick ends ([`Engine::assembled`]); no carry's.
    pub fn to_assemble(&self) -> &[crate::assembly::Ready] {
        self.asm.as_ref().map_or(&[], |s| s.ready.as_slice())
    }

    /// A crew's load at its lowering track's last sample (#7128): its final move out of the crew's slot onto the
    /// ground, the track said ended and the grips let go, made on a copy of `live` and sent to be committed with the
    /// walkers' maps ([`crate::assembly::Step::GenericLanding`]). Nothing of it is written until then; the carry is
    /// kept in [`Engine::carry_landings`] meanwhile, its load where its track left it.
    pub(super) fn prepare_landing(
        &mut self,
        live: &Tree,
        activity: Id,
        mut carry: Carry,
        now: Micros,
    ) -> R<()> {
        let h = carry
            .hoist
            .ok_or_else(|| refusal("carry.landing-state", "no lowering track"))?;
        let mut candidate = live.frozen();
        // The landing's own time: its track's end, or now when that has passed.
        let now = now.max(h.t1);
        let mint = &mut self.mint;
        let result = carry.lower(&mut candidate, now, || {
            mint.mint()
                .map_err(|e| refusal("id-counter-exhausted", e.to_string()))
        });
        let mut effects: Vec<Effect> = carry.log.parts.drain(..).flatten().collect();
        // The live carry still holds the load: its track is kept until the landing is written.
        carry.hoist = Some(h);
        if !matches!(result, Ok(true)) {
            self.carries.insert(activity, carry);
            return result.and_then(|_| {
                Err(refusal(
                    "carry.landing-state",
                    "the lowering has not reached its last sample",
                ))
            });
        }
        let word = h.by.map_or((now, Actor::World, Cause::World), |(i, s)| {
            (now, Actor::Soul(s), Cause::Intent(i))
        });
        for e in &mut effects {
            e.envelope.actor = word.1;
            e.envelope.cause = word.2;
        }
        let start = self.activities.stream.len();
        self.activities.next = candidate.next();
        let said = self.activities.carry_track(
            &mut candidate,
            activity,
            carry.board,
            "souls:released",
            (h.t0, now),
            None,
            word,
        );
        if let Err(error) = said {
            self.activities.stream.truncate(start);
            self.carries.insert(activity, carry);
            return Err(error);
        }
        let_go(&mut self.activities, &mut candidate, activity, word);
        effects.extend(self.activities.stream.drain(start..));
        // The transfer effect includes the actual load, transfer id,
        // target pose and the time and sequence of this preparation.
        // The operation id alone can survive a changed rest.
        use replica::effects::{Body, TransferRec};
        let Some(transfer)=effects.iter().find(|e|{
            matches!(&e.body,Body::Transfer(TransferRec::Leave{node,..}) if *node==carry.board)
        }).cloned() else {
            self.carries.insert(activity,carry);
            return Err(refusal("carry.landing-state","missing landing transfer"));
        };
        let identity = LandingIdentity {
            transfer,
            release: release_hands(&effects, activity),
            holders: self.holders(activity),
        };
        self.carry_ready.push(crate::assembly::Ready {
            by: h.by,
            activity,
            step: crate::assembly::Step::GenericLanding,
            effects,
            holders: identity.holders.clone(),
        });
        self.carry_landings.insert(activity, (carry, identity));
        Ok(())
    }

    pub(super) fn active_and_pending(&self) -> impl Iterator<Item = (&Id, &Carry)> {
        self.carries
            .iter()
            .chain(self.carry_landings.iter().map(|(key, p)| (key, &p.0)))
    }

    pub(super) fn same_landing(&self, r: &crate::assembly::Ready) -> bool {
        self.carry_landings
            .get(&r.activity)
            .is_some_and(|(carry, identity)| {
                carry.hoist.is_some_and(|h| h.by == r.by)
                    && r.effects.contains(&identity.transfer)
                    && identity.holders == r.holders
                    && identity.release == release_hands(&r.effects, r.activity)
            })
    }

    /// A landing waiting for a checker still occupies the same held
    /// material pose as a lowering in progress. Never guess its height
    /// from the requested rest or the ordinary carrying height.
    pub(crate) fn lowering_poses(&self) -> impl Iterator<Item = &Carry> {
        self.active_and_pending()
            .map(|(_, c)| c)
            .filter(|c| c.lowering())
    }

    /// #9352. On a restarted level slide keep the assigned contacts that
    /// can reach all the way to rest. As on a feed, fewer than the full
    /// crew suffice only over continuous bearing. Nobody joins or leaves.
    pub(super) fn slide_holds(
        &self,
        live: &Tree,
        carry: &Carry,
        (fixed, seated): (&Fixed, &Seated),
        shift: i64,
        crew: Option<(&Controller, &Slots)>,
    ) -> R<Option<Holds>> {
        self.check_departure(live, carry, shift, crew)?;
        // The restart creates this release, and break_off keeps its phase
        // through subsequent departures while the lowering is in flight.
        let Some(h) = carry
            .hoist
            .filter(|h| h.phase == sim::activity::carry::Phase::Release("souls:world-restarted"))
        else {
            return Ok(None);
        };
        let Some(mut active) = holds_on(live, carry.activity) else {
            return Ok(None);
        };
        // A second restart sees only the latest grips. A sole hand on the
        // original feed (#9361) and a sole hand left by this operation have
        // different obligations. A refused put's RETURN is unrelated.
        let reduced = active.phase == grips::SUPPORTED_RETURN;
        if !reduced && (active.phase != grips::CARRY || active.holds.len() < 2) {
            return Ok(None);
        }
        let unavailable = || {
            if reduced {
                Err(refusal(
                    crate::held_way::UNHELD,
                    "the slide needs support and a hand in reach",
                ))
            } else {
                // No proven reduction. Leave the original recovery alone.
                Ok(None)
            }
        };
        if h.from.0.y != h.to.0.y || h.from.1 != h.to.1 || (h.from.0 == h.to.0 && !reduced) {
            return unavailable();
        }
        let Some((controller, slots)) = crew else {
            return unavailable();
        };
        if self.crew_ground(live, carry.activity) != Some(carry.ground)
            || active.load != carry.board
            || active.until.is_some()
            || shift != 0
        {
            return unavailable();
        }
        let contacts = self.reaches_of(live, controller, slots, carry.activity, &active);
        let mut seen = BTreeSet::new();
        let mut kept = BTreeSet::new();
        for g in &active.holds {
            let Some(contact) = contacts.iter().find(|contact| contact.body == g.body) else {
                return unavailable();
            };
            if !seen.insert(g.body)
                || !sim::slots::hands::on_load(live, g.body).is_some_and(|bound| {
                    bound.activity == carry.activity && bound.load == carry.board
                })
                || crate::assembly::out_of_reach(&[*contact], h.at).is_err()
            {
                return unavailable();
            }
            if crate::assembly::out_of_reach(&[*contact], h.to).is_ok() {
                kept.insert(g.body);
            }
        }
        if !reduced && kept.len() == seen.len() {
            return Ok(None);
        }
        let bears = carry.bears_while_sliding(fixed).unwrap_or(false)
            && carry.on_seated_material(live, &self.entries, &seated.fixed, |k| {
                seated.parts.get(k).map(|p| p.0)
            });
        if !bears || !crate::held_way::enough(kept.len(), carry.load.crew as usize, || bears) {
            return unavailable();
        }
        if reduced {
            return if kept == seen {
                Ok(None)
            } else {
                unavailable()
            };
        }
        active.holds.retain(|g| kept.contains(&g.body));
        active.phase = grips::SUPPORTED_RETURN.to_owned();
        Ok(Some(active))
    }

    /// Recheck a prepared end against the ground at the write, including
    /// earlier writes in this drain. A replaced end has no receipt. Give
    /// the original track back to the clock, with its last visible pose,
    /// grips and request intact. Never promote it to a direct landing.
    pub fn landing_changed(
        &mut self,
        live: &Tree,
        r: &crate::assembly::Ready,
        crew: Option<(&Controller, &Slots)>,
    ) -> bool {
        // Discard even failures before retry, fallback or reply. They
        // must never touch a replacement for the same crew.
        if !self.same_landing(r) {
            return true;
        }
        let activity = r.activity;
        let (carry, identity) = &self.carry_landings[&activity];
        // A client going away changes membership before the grip row
        // reaches the replica. A preparation in this same tick may
        // still have read the previous assignments. Judge the actual
        // row again at commit, including a reassigned hand on the
        // same body. A joined crew has its own release history.
        let pickup = carry
            .hoist
            .is_some_and(|h| h.phase == sim::activity::carry::Phase::Release(LIFT_RETURN));
        let current = (!pickup && steps::member_parent(live, activity).is_some())
            || (identity.holders == self.holders(activity)
                && match (&identity.release, holds_on(live, activity)) {
                    (None, None) => !pickup,
                    (Some(released), Some(h)) => {
                        (!pickup || h.phase == grips::LIFT)
                            && h.load == carry.board
                            && h.load == released.load
                            && h.holds == released.holds
                    }
                    _ => false,
                });
        if current
            && carry.check_box_current(live).is_ok()
            && fixed_seated(live, &self.loads, carry.ground).is_ok_and(|(fixed, seated)| {
                matches!(carry.descent_change(&fixed), Ok(0))
                    && matches!(
                        self.slide_holds(live, carry, (&fixed, &seated), 0, crew),
                        Ok(None)
                    )
            })
            && self
                .return_room(
                    live,
                    crew.map(|p| p.0),
                    carry,
                    carry.hoist.map_or(0, |h| h.t1),
                )
                .is_ok()
        {
            return false;
        }
        self.resume_landing(r);
        true
    }

    /// Keep the same request and grips on a stale rest or a conflict
    /// with another occupied lowering. The clock will say why it waits.
    pub(crate) fn resume_landing(&mut self, r: &crate::assembly::Ready) {
        if !self.same_landing(r) {
            return;
        }
        let activity = r.activity;
        let Some((carry, _)) = self.carry_landings.remove(&activity) else {
            return;
        };
        self.fixed.remove(&carry.ground);
        self.carries.insert(activity, carry);
        self.retried.remove(&activity);
    }

    /// The verdict on `carry`'s landing as `plan` would set it going down now, on a copy of `live` (#7353): the
    /// guard's, off the clock, from a judge-only part ([`crate::assembly::Step::Probe`]) sent the first time that rest is
    /// asked, while none of the crew's is out. Clear also when the guard refused it for something other than a body (as
    /// a landing so refused is set down on the clock, [`Engine::landing_unmapped`]).
    pub(super) fn judge_landing(
        &mut self,
        live: &Tree,
        carry: &Carry,
        now: Micros,
        plan: impl FnOnce(&mut Carry, &mut Tree) -> R<()>,
    ) -> R<Judged> {
        self.judge_rest(live, carry, now, None, |_, p, t| plan(p, t))
    }

    pub(super) fn judge_rest(
        &mut self,
        live: &Tree,
        carry: &Carry,
        now: Micros,
        fit: Option<(Id, Micros)>,
        plan: impl FnOnce(&Self, &mut Carry, &mut Tree) -> R<()>,
    ) -> R<Judged> {
        if fit.is_some() && !self.judges {
            return Ok(Judged::Pending);
        }
        if !self.judges {
            return Ok(Judged::Clear);
        }
        let activity = carry.activity;
        let mut copy = carry.planning_copy();
        let mut tree = live.frozen();
        plan(self, &mut copy, &mut tree)?;
        // Where it would rest: its track's end, or (set down at once, as a carry found after a restart with no sample
        // is) where its last sample has it.
        let rest = match copy.hoist {
            Some(h) => h.rest,
            None => {
                let (_, at, turn) = copy.track.last().copied().unwrap_or((
                    now,
                    Vec3::ZERO,
                    replica::pose::Quat::IDENTITY,
                ));
                (copy.ground, at, turn)
            }
        };
        // #9665: what was refused stands until a load that looks for another place has been through them all, or the first
        // would be asked again before the last was.
        let round = self.goes_through_places(activity);
        let probes = self.probes.entry(activity).or_default();
        probes.retain(|p| {
            p.answer
                .as_ref()
                .is_none_or(|(at, v)| now < at + PROBE_KEPT || round && v.is_err())
        });
        if let Some(p) = probes
            .iter()
            .find(|p| p.fit == fit && p.board == carry.board && p.rest == rest)
        {
            return Ok(match &p.answer {
                None => Judged::Pending,
                Some((_, Ok(()))) => Judged::Clear,
                Some((_, Err(v))) if v.is_empty() => Judged::Failed,
                Some((_, Err(v))) => Judged::Refused(v.clone()),
            });
        }
        if let Some(p) = probes.iter_mut().find(|p| p.answer.is_none()) {
            // One request out per activity, across both kinds. An ordinary
            // order waiting for that slot will rerun, never inherit a result.
            p.ordinary_waiting |= fit.is_none();
            return Ok(Judged::Pending);
        }
        // Asked too often without a verdict (its maps late each time): judged by its own guard as it lands instead.
        if fit.is_none()
            && !copy
                .hoist
                .is_some_and(|h| h.phase == sim::activity::carry::Phase::Release(LIFT_RETURN))
            && self
                .unjudged
                .get(&activity)
                .is_some_and(|n| *n >= PROBE_TRIES)
        {
            self.unjudged.remove(&activity);
            return Ok(Judged::Clear);
        }
        // Its set-down and landing as they would be written: the track run to its end on the copy, ids minted from a
        // copy of the engine's counter, so nothing of it is the world's.
        let mut mint = self.mint.clone();
        let landed = match copy.hoist {
            Some(h) => copy.lower(&mut tree, h.t1.max(now), || {
                mint.mint()
                    .map_err(|e| refusal("id-counter-exhausted", e.to_string()))
            })?,
            None => true,
        };
        if !landed {
            return Err(refusal(
                "carry.landing-state",
                "a planned set-down did not reach its rest",
            ));
        }
        let effects: Vec<Effect> = copy.log.parts.drain(..).flatten().collect();
        eprintln!(
            "worldd: carry.landing-judged: {}'s landing is judged before it goes down",
            show(carry.board)
        );
        let request = crate::assembly::Ready {
            by: None,
            activity,
            step: crate::assembly::Step::Probe,
            effects,
            holders: self.holders(activity),
        };
        self.probes.entry(activity).or_default().push(Probe {
            fit,
            ordinary_waiting: false,
            pending: Some(Box::new(request.clone())),
            proof: None,
            board: carry.board,
            rest,
            answer: None,
        });
        self.carry_ready.push(request);
        Ok(Judged::Pending)
    }

    /// An engine whose landings a checker judges off the clock (#7353, [`Engine::judge_landing`]).
    pub fn with_judges(mut self, judges: bool) -> Self {
        self.judges = judges;
        self
    }

    /// Whether crew `activity`'s carry broke off while a walk led it and is kept while its landing is judged (#7408):
    /// the walk stops now, with the break-off's reason.
    pub(super) fn stopping(&self, activity: Id) -> bool {
        self.broke.contains_key(&activity) && self.kept.contains_key(&activity)
    }

    /// Whether crew `activity`'s load is about to go down (#7408): its landing judged off the clock now, or kept as it
    /// was and judged clear within [`PROBE_KEPT`] of `now` (it goes down on the next tick). A last member's leave waits
    /// for it, as for a lowering.
    pub(super) fn judging(&self, activity: Id, now: Micros) -> bool {
        self.probe_out(activity)
            || (self.kept.contains_key(&activity)
                && self
                    .probes
                    .get(&activity)
                    .and_then(|p| p.last())
                    .is_some_and(|p| matches!(p.answer, Some((t, Ok(()))) if now - t < PROBE_KEPT)))
    }

    /// Whether any crew's landing is being judged off the clock (#7408): the world is not still meanwhile, so its
    /// answer is read before it sleeps.
    /// #9464: nor while a restart still owes a load its first try, or one is tried beside the clock.
    pub fn landing_judged(&self) -> bool {
        // #9493: but for one whose client is lost: no place took it, and a wake asks again.
        self.restart_owes()
            || self
                .carries
                .keys()
                .any(|a| self.slow.get(a).is_none_or(|s| !s.lost) && self.probe_out(*a))
            || self.trials.values().any(crate::stalled::Trial::awaited)
    }

    /// Whether crew `activity`'s landing was last refused by its guard (#7408), however long ago: a last member's leave
    /// never brings it straight down then; it is left where it is held.
    pub(super) fn landing_refused(&self, activity: Id) -> bool {
        self.refused.contains(&activity)
    }

    /// Whether crew `activity`'s landing is being judged off the clock (#7353): a probe of it out, its answer not back.
    pub(super) fn probe_out(&self, activity: Id) -> bool {
        self.probes
            .get(&activity)
            .is_some_and(|p| p.iter().any(|x| x.answer.is_none()))
    }

    /// The guard's verdict on crew `r.activity`'s judge-only landing (#7353): `Ok`, refused naming the Souls (none: it
    /// could not be worked out, #10427), or
    /// `None` when it could not be judged in time (its maps stale: asked again). The acts held meanwhile run again.
    pub(crate) fn probe_answered(
        &mut self,
        r: &crate::assembly::Ready,
        answer: Option<Result<(), Vec<replica::edit::Unsafe>>>,
        proof: Option<LandingProof>,
        now: Micros,
    ) {
        let Some(probes) = self.probes.get_mut(&r.activity) else {
            return;
        };
        let Some(i) = probes.iter().position(|p| {
            p.pending.as_ref().is_some_and(|sent| {
                sent.step == r.step
                    && sent.by == r.by
                    && sent.holders == r.holders
                    && sent.effects == r.effects
            })
        }) else {
            return;
        };
        if probes[i].fit.is_some() {
            let wake = probes[i].ordinary_waiting;
            match answer {
                Some(a) => {
                    probes[i].pending = None;
                    probes[i].answer = Some((now, a));
                    probes[i].proof = proof;
                }
                None => {
                    probes.remove(i);
                }
            }
            if wake {
                self.unhold(r.activity);
            }
            return;
        }
        match answer {
            Some(a) => {
                self.unjudged.remove(&r.activity);
                // #10427: worked out again: it comes down, or waits for whoever is in its way as any load does.
                let known = !matches!(&a, Err(v) if v.is_empty());
                if known && self.unworked.remove(&r.activity) {
                    self.no_ground.remove(&r.activity);
                }
                match &a {
                    Ok(()) => self.refused.remove(&r.activity),
                    Err(_) => self.refused.insert(r.activity),
                };
                // Only the most recent successful check may
                // supply a prior judgment for immediate retirement.
                if proof.is_some() {
                    for p in probes.iter_mut() {
                        p.proof = None;
                    }
                }
                probes[i].pending = None;
                probes[i].proof = proof;
                probes[i].answer = Some((now, a));
            }
            None => {
                probes.remove(i);
                let n = self.unjudged.entry(r.activity).or_default();
                *n = n.saturating_add(1);
            }
        }
        self.unhold(r.activity);
    }

    /// The bodies holding crew `activity`'s load (#7128): its members, who cannot change while it carries
    /// ([`carrying`]).
    pub(crate) fn holders(&self, activity: Id) -> Vec<Id> {
        self.activities
            .members(activity)
            .unwrap_or_default()
            .iter()
            .map(|m| m.body)
            .collect()
    }

    /// A landing refused for a reason other than bodies in its way (#7128: no ground, a stale map past its retries,
    /// no checker): set down on the clock from then, as before this cut, so a load never hangs at its track's end.
    pub fn landing_unmapped(&mut self, activity: Id) {
        self.probes.remove(&activity);
        if self.goes_back(activity) {
            return;
        }
        self.landings_unmapped.insert(activity);
    }

    /// `e` as the world says it: where crew part `r` was refused at its commit for a body its seating would leave no way
    /// out, that body and the part are named, and one of its own carriers is not put there again
    /// ([`crate::assembly::Assembly::would_shut_in`], #11574).
    pub(crate) fn shut_in_said(
        &mut self,
        tree: &Tree,
        r: &crate::assembly::Ready,
        mut e: crate::setdown::PartRefusal,
        (c, now): (Option<&Controller>, Micros),
    ) -> crate::setdown::PartRefusal {
        if e.name == replica::edit::CUTS_OFF
            && r.step.seating()
            && let Some(u) = e.unsafe_bodies.first()
            && let Some(asm) = self.asm.as_mut()
        {
            let at = c.and_then(|c| Some(c.body(u.soul)?.pose.position));
            if let Some(said) = asm.would_shut_in(tree, r.activity, (u.soul, at), now) {
                e.reason = said;
            }
        }
        e
    }

    /// Whether crew `activity`'s prepared landing is a load going back down to where it was lifted from, which is never
    /// set down on the clock.
    pub(super) fn goes_back(&self, activity: Id) -> bool {
        self.carry_landings
            .get(&activity)
            .and_then(|p| p.0.hoist)
            .is_some_and(|h| h.phase == sim::activity::carry::Phase::Release(LIFT_RETURN))
    }

    /// #10427: `r`, when it is such a landing ([`Engine::goes_back`]), is not looked at again yet: the crew holds on, and
    /// the acts held meanwhile run again, as after one that was refused. Whether it is.
    pub(crate) fn goes_back_later(&mut self, r: &crate::assembly::Ready) -> bool {
        let back = r.step == crate::assembly::Step::GenericLanding && self.goes_back(r.activity);
        if back {
            self.resume_landing(r);
            self.unhold(r.activity);
        }
        back
    }

    /// The bodies a landing waits for (#7128), said by the world as `souls:landing-waiting` on the crew: field 1 the
    /// crew, field 2 each finding as the checker named it (its rule's name, the Soul, the frame, the point, and the
    /// thing it uses with how, or nothing). Said when the bodies it waits for change; nothing when none.
    pub fn landing_wait(
        &mut self,
        ready: &crate::assembly::Ready,
        now: Micros,
        live: &Tree,
        findings: &[replica::edit::Unsafe],
    ) -> R<Vec<Effect>> {
        if ready.step != crate::assembly::Step::GenericLanding
            || self.landing_waits.get(&ready.activity).map(Vec::as_slice) == Some(findings)
        {
            return Ok(Vec::new());
        }
        if findings.is_empty() {
            // A refused timeout return is prepared again, never written
            // without a verdict. Keep the reason on this live crew only.
            let a = ready.activity;
            let Some((k, _)) = self.carry_landings.get(&a) else {
                return Ok(Vec::new());
            };
            if !k
                .hoist
                .is_some_and(|h| h.phase == sim::activity::carry::Phase::Release(LIFT_RETURN))
                || !self.same_landing(ready)
            {
                return Ok(Vec::new());
            }
            let mut copy = live.frozen();
            let e = &mut self.activities;
            let start = e.stream.len();
            let next = e.next;
            e.next = copy.next();
            let said = e.set_down_waiting_for(
                &mut copy,
                a,
                k.board,
                ("carry.landing-state", LIFT_RETURN),
                (None, None),
                &[],
                (now, Actor::World, Cause::World),
            );
            e.next = next;
            let effects = e.stream.drain(start..).collect();
            said?;
            self.landing_waits.insert(a, Vec::new());
            return Ok(effects);
        }
        let signed = |n: i64| {
            u64::try_from(n).map_or_else(|_| Value::Nint(n.unsigned_abs() - 1), Value::Uint)
        };
        let facts = findings
            .iter()
            .map(|f| {
                Value::Array(vec![
                    Value::Bytes(f.name.as_bytes().to_vec()),
                    f.soul.to_value(),
                    f.node.to_value(),
                    Value::Array(vec![signed(f.at.x), signed(f.at.y), signed(f.at.z)]),
                    Value::Array(
                        f.thing
                            .map(|(thing, usage)| {
                                vec![
                                    thing.to_value(),
                                    Value::Uint(match usage {
                                        replica::edit::Use::In => 0,
                                        replica::edit::Use::On => 1,
                                        replica::edit::Use::Holds => 2,
                                    }),
                                ]
                            })
                            .unwrap_or_default(),
                    ),
                ])
            })
            .collect();
        let mut effect = crate::carrier::entry(
            live,
            ready.activity,
            Vec::new(),
            now,
            Cause::World,
            Actor::World,
        )?;
        effect.events = Some(vec![replica::effects::Event {
            name: Name::new("souls:landing-waiting").expect("a fixed event name"),
            fields: BTreeMap::from([(1, ready.activity.to_value()), (2, Value::Array(facts))]),
            changes: Vec::new(),
            rest: replica::effects::Rest::new(),
        }]);
        self.landing_waits.insert(ready.activity, findings.to_vec());
        Ok(vec![effect])
    }

    /// #9131: each grip of crew `activity`'s load as its node holds it: where it is and who holds it, and the hold of
    /// one who takes it there ([`grips::hold_at`], its body not set). In the entry's order, then the points only one
    /// apart from the crew takes it at ([`grips::HAND_OVER`]); none for a load of no grips.
    pub(super) fn grips_held(
        [grips, over]: [&BTreeMap<String, Vec<Grip>>; 2],
        loads: &BTreeMap<String, Load>,
        tree: &Tree,
        activity: Id,
    ) -> Vec<(crate::held_way::Grip, grips::Hold)> {
        let Some(h) = holds_on(tree, activity) else {
            return Vec::new();
        };
        let Some(n) = tree.handle(h.load).and_then(|n| tree.node(n)) else {
            return Vec::new();
        };
        let kind = n.kind().as_str();
        let (Some(at), Some(l)) = (n.place(), loads.for_kind(kind)) else {
            return Vec::new();
        };
        let at = (at.position, at.orientation);
        grip_points([grips, over], (kind, l), (h.load, at), &h.holds)
    }

    /// Each carrier's hold of crew `activity`'s load of `kind`, in its slot at `held`, its side carriers at `sides`;
    /// none for a kind that states no grips.
    pub(super) fn holds_for(
        &self,
        tree: &Tree,
        activity: Id,
        (load, kind): (Id, &str),
        held: (Vec3, replica::pose::Quat),
        sides: &[(Id, [i64; 2])],
    ) -> R<Vec<grips::Hold>> {
        // #9096: its first two holders, as the take chose its ends ([`grips::holders_first`]).
        let bodies: Vec<Id> = self
            .activities
            .members(activity)
            .unwrap_or_default()
            .iter()
            .map(|m| m.body)
            .collect();
        let (front, back) =
            match grips::holders_first(&bodies, holds_on(tree, activity).as_ref(), load)[..] {
                [f, b, ..] => (f, b),
                _ => return Err(refusal("carry-grips", show(activity))),
            };
        match (self.grips.for_kind(kind), self.loads.for_kind(kind)) {
            (Some(g), Some(l)) => grips::assign(g, l, held, front, back, sides),
            _ => Ok(Vec::new()),
        }
    }

    /// Whether each carrier of a prepared lift, take or raise still has the hands its grip takes (#8800), just before its
    /// commit: ticks pass while the walkers' maps are prepared, and a carrier may have taken something up in them.
    pub fn hands_current(
        &self,
        c: &Controller,
        tree: &Tree,
        ready: &crate::assembly::Ready,
    ) -> R<()> {
        use replica::effects::{Body, TransferRec};
        if let (crate::assembly::Step::Taken, Some((part, two))) =
            (ready.step, self.raise_hands(ready.activity))
        {
            return hands_free(c, tree, &self.rules, part, two.into_iter());
        }
        let sides = match ready.step {
            crate::assembly::Step::GenericLift => {
                self.carry_commits.get(&ready.activity).map(|l| &l.0.sides)
            }
            crate::assembly::Step::Taken => self.taking.get(&ready.activity).map(|t| &t.4),
            _ => None,
        };
        let into = replica::pose::Frame {
            node: ready.activity,
            slot: Some(sim::activity::carry::SLOT),
        };
        let load = ready.effects.iter().find_map(|e| match &e.body {
            Body::Transfer(TransferRec::Leave { node, pose, .. }) if pose.frame == into => {
                Some((*node, (pose.position, pose.orientation)))
            }
            _ => None,
        });
        let (Some(sides), Some((load, held))) = (sides, load) else {
            return Ok(());
        };
        let Some(n) = tree.handle(load).and_then(|h| tree.node(h)) else {
            return Ok(());
        };
        let holds = self.holds_for(tree, ready.activity, (load, n.kind().as_str()), held, sides)?;
        let carriers = holds.iter().map(|h| (h.body, h.needs()));
        hands_free(c, tree, &self.rules, load, carriers)
    }

    /// Nothing is written into a hand that a crew's load has (#8800, [`sim::slots::hands::still_off_load`]).
    pub fn still_off_load(&self, c: &Controller, tree: &Tree, effects: &[Effect]) -> R<()> {
        sim::slots::hands::still_off_load(c, tree, &self.rules, effects)
    }
}
