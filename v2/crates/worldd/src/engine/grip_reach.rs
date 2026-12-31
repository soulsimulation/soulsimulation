//! Grips: the reach to them, the contact they need, and one handed over.

use super::*;

impl Engine {
    /// Says who holds which grip of `load`, riding `activity`'s slot as it is now on `tree` (#5067, [`grips::assign`]):
    /// its first two holders its front and back ([`Engine::holds_for`], #9096), `sides` its side carriers and their places, in [`grips::CARRY`] from
    /// `by`'s time. A load of no grips has no holds. A failure is said and changes nothing: the carry goes on.
    pub(super) fn grip(
        &mut self,
        tree: &mut Tree,
        activity: Id,
        load: Id,
        sides: &[(Id, [i64; 2])],
        phase: &str,
        by: (Micros, Actor, Cause),
    ) {
        let holds = (|| -> R<Holds> {
            let n = tree
                .handle(load)
                .and_then(|h| tree.node(h))
                .ok_or_else(|| refusal("carry-grips", show(load)))?;
            let at = n
                .place()
                .ok_or_else(|| refusal("carry-grips", show(load)))?;
            let held = (at.position, at.orientation);
            let holds = self.holds_for(tree, activity, (load, n.kind().as_str()), held, sides)?;
            Ok(Holds {
                load,
                phase: phase.to_owned(),
                since: by.0,
                until: None,
                holds,
            })
        })();
        let said = holds.and_then(|h| {
            self.activities.next = tree.next();
            self.activities.carry_grips(tree, activity, &h, by)
        });
        if let Err(r) = said {
            eprintln!("worldd: the grips of {} were not said: {r}", show(activity));
        }
    }

    /// The carriers still holding crew `activity`'s part, for the reach of their grips (#5067 item 3): each hold kept on
    /// its node whose body stands on the crew's ground, where it holds the part (the middle of its hands) in the crew's
    /// node's frame. Empty when it keeps no holds.
    pub(super) fn reaches(
        &self,
        tree: &Tree,
        c: &Controller,
        slots: &Slots,
        activity: Id,
    ) -> Vec<crate::assembly::Carrier> {
        match holds_on(tree, activity) {
            Some(h) => self.reaches_of(tree, c, slots, activity, &h),
            None => Vec::new(),
        }
    }

    /// [`Engine::reaches`] for holds `h` of crew `activity`, said or not (FOR-FABLE 6: a fed part's carrier who let go).
    pub(super) fn reaches_of(
        &self,
        tree: &Tree,
        c: &Controller,
        slots: &Slots,
        activity: Id,
        h: &Holds,
    ) -> Vec<crate::assembly::Carrier> {
        self.holds_reach(tree, slots, activity, h)
            .into_iter()
            .filter_map(|(ground, carrier)| {
                // #9122: where it stands, in the crew's ground's frame, whatever node it stands on.
                let feet = stands_on(tree, c, ground, carrier.body).ok()?;
                // #5434: one that does not stand on a floor reaches nothing ([`stands_to_hold`]).
                let stands = stands_to_hold(c, carrier.body);
                let reach = crate::assembly::reach_standing(stands, carrier.reach);
                Some(crate::assembly::Carrier {
                    feet,
                    reach,
                    more: reach_more(c, carrier.body),
                    ..carrier
                })
            })
            .collect()
    }

    /// The ground crew `activity`'s holds are read on: its carry's own (#8784: its carriers' floor, whose frame its
    /// node's pose is read in), its set-in's own (its carry ends where its part's track starts; #9963: on a building's
    /// floor too, while its node lives on the open ground), else its node's.
    pub(super) fn crew_ground(&self, tree: &Tree, activity: Id) -> Option<Id> {
        self.carries
            .get(&activity)
            .or_else(|| self.carry_landings.get(&activity).map(|(carry, _)| carry))
            .map(|k| k.ground)
            .or_else(|| self.asm.as_ref()?.set_in_ground(activity))
            .or_else(|| {
                tree.handle(activity)
                    .and_then(|n| tree.node(n))
                    .and_then(|n| n.parent())
            })
    }

    /// Each contact of holds `h` with crew `activity`'s part, before where its body stands is read
    /// ([`Engine::reaches_of`]; #6300: the controller's tick asks with where its step would stand it): the crew's
    /// ground, where its feet must be for the contact to count, and the contact with no feet yet, nor how much farther its body
    /// reaches than most.
    pub(super) fn holds_reach(
        &self,
        tree: &Tree,
        slots: &Slots,
        activity: Id,
        h: &Holds,
    ) -> Vec<(Id, crate::assembly::Carrier)> {
        let Some(ground) = self.crew_ground(tree, activity) else {
            return Vec::new();
        };
        self.contact_carriers(tree, ground, activity, h, |b| slots.reach_of(b))
    }

    pub(super) fn contact_carriers(
        &self,
        tree: &Tree,
        ground: Id,
        activity: Id,
        h: &Holds,
        reach: impl Fn(Id) -> i64,
    ) -> Vec<(Id, crate::assembly::Carrier)> {
        let Some(at) = tree
            .handle(h.load)
            .and_then(|n| tree.node(n))
            .filter(|n| n.parent() == Some(activity))
            .and_then(|n| n.place())
        else {
            return Vec::new();
        };
        let grips = tree
            .handle(h.load)
            .and_then(|n| tree.node(n))
            .and_then(|n| self.grips.for_kind(n.kind().as_str()));
        h.holds
            .iter()
            .filter_map(|hold| {
                let [a, b] = hold.hands;
                let mid = Vec3::new((a.x + b.x) / 2, (a.y + b.y) / 2, (a.z + b.z) / 2);
                let g = at.orientation.rotate(mid).ok()?;
                // Both hands' contacts on the crew's ground: admission checks each of an authored pair (#7755).
                let contact = |p| {
                    at.orientation.rotate(p).ok().map(|p| {
                        Vec3::new(
                            at.position.x + p.x,
                            at.position.y + p.y,
                            at.position.z + p.z,
                        )
                    })
                };
                let authored = grips.is_some_and(|g| crate::assembly::authored_hands(g, hold));
                let carrier = crate::assembly::Carrier {
                    hands: match authored {
                        true => Some([contact(a)?, contact(b)?]),
                        false => None,
                    },
                    body: hold.body,
                    feet: Vec3::ZERO,
                    more: 0,
                    reach: reach(hold.body),
                    grip: Vec3::new(
                        at.position.x + g.x,
                        at.position.y + g.y,
                        at.position.z + g.z,
                    ),
                };
                Some((ground, carrier))
            })
            .collect()
    }

    /// The fixed geometry of each ground a carry is on, read again where it is stale (0.135 C7, [`FixedRead`]): the
    /// walkers' ground has changed since (`versions`, G3's) or a carry on it has begun or ended (a load taken, lifted
    /// or set down, which no walker's map sees); each carry by its activity and when it began, as a crew's id outlives
    /// its carry (set down, then taking another part). Returns the grounds that could not be read, each with why.
    pub(super) fn read_fixed(
        &mut self,
        tr: &Tree,
        versions: &sim::ground::Versions,
    ) -> BTreeMap<Id, String> {
        let mut on: BTreeMap<Id, Vec<(Id, Micros)>> = BTreeMap::new();
        for (a, c) in &self.carries {
            let began = c.track.first().map_or(0, |s| s.0);
            on.entry(c.ground).or_default().push((*a, began));
        }
        // Set-downs can change fixed material even when the walking map stays current.
        for s in self.stance_face.values() {
            on.entry(s.ground).or_default();
        }
        let mut unread = BTreeMap::new();
        for (ground, carries) in on {
            let fresh = self
                .fixed
                .get(&ground)
                .is_some_and(|(v, c, _, _)| v == versions && *c == carries);
            if fresh {
                continue;
            }
            // #5571: with the parts seated on it, which no walker's map holds.
            match fixed_seated(tr, &self.loads, ground) {
                Ok((g, seated)) => {
                    self.fixed
                        .insert(ground, (versions.clone(), carries, g, seated));
                }
                Err(e) => {
                    self.fixed.remove(&ground);
                    unread.insert(ground, e);
                }
            }
        }
        unread
    }

    /// #9123: each carry whose every member now stands on another floor than the one it works on is handed over to
    /// that floor ([`handed_to`], [`Carry::move_onto`]): one transform of its state at this tick, nothing moved in the
    /// world; the floor is kept on its node at once ([`F_FLOOR`](sim::activity::carry::F_FLOOR), so a restart sets
    /// the load down there), and its led walk's goal and turn are said in the new frame too. From then on its steps,
    /// its set-down and its break-off are that floor's. A carry kept from a break-off or on its way down stays.
    /// Whether any was handed over.
    pub(super) fn hand_over(&mut self, tree: &mut Tree, c: &Controller, now: Micros) -> bool {
        // Off: no carry is ever handed over, and nothing here runs.
        if !self.through {
            return false;
        }
        let mut any = false;
        let ids: Vec<Id> = self.carries.keys().copied().collect();
        for a in ids {
            if self.kept.contains_key(&a) {
                continue;
            }
            let Some(members) = self.activities.members(a) else {
                continue;
            };
            let Some(carry) = self.carries.get_mut(&a) else {
                continue;
            };
            let bodies: Vec<Id> = members
                .iter()
                .take(2)
                .map(|m| m.body)
                .chain(carry.sides.iter().map(|s| s.0))
                .collect();
            if carry.lowering() || bodies.len() < 2 {
                continue;
            }
            let Some(to) = handed_to(tree, c, carry, &bodies) else {
                continue;
            };
            let from = carry.ground;
            if let Err(r) = carry.move_onto(tree, to) {
                eprintln!("worldd: the carry {} was not handed over: {r}", show(a));
                continue;
            }
            if let Err(r) = carry.keep_floor(tree, now) {
                eprintln!("worldd: a carry's floor was not kept: {r}");
            }
            any = true;
            self.crossing.remove(&a);
            // What was kept for it in the old floor's frame: a pass round a body, why a tick held it.
            self.passes.remove(&a);
            self.joint_held.remove(&a);
            if let Some(led) = self.led.get_mut(&a) {
                let onto = |p: Vec3| crate::swing::into_frame(tree, from, p, to);
                led.goal = led.goal.and_then(onto);
                led.turn = led.turn.and_then(|(g, h)| {
                    let at = onto(Vec3::new(g[0], 0, g[1]))?;
                    let ahead = onto(Vec3::new(g[0] + h[0], 0, g[1] + h[1]))?;
                    Some(([at.x, at.z], [ahead.x - at.x, ahead.z - at.z]))
                });
            }
        }
        any
    }

    /// The carries' say in the bodies' step that follows (#6300, [`CarryJoint`]): each crew's bodies and its load
    /// take every tick of the controller together, or the crew stands. The fixed geometry of the carries' grounds is
    /// read here, before the bodies step ([`Engine::read_fixed`]), into the cache the engine's tick reads: the tick
    /// checks no step its controller has judged, so the two never judge one step twice.
    pub fn joint<'a>(
        &'a mut self,
        live: &'a Tree,
        versions: &sim::ground::Versions,
    ) -> CarryJoint<'a> {
        for step in self.stance_face.values_mut() {
            step.check_ground(versions);
        }
        self.joint_held.clear();
        self.crossing.clear();
        self.joint_asked.clear();
        if !self.carries.is_empty() || !self.stance_face.is_empty() {
            self.read_fixed(live, versions);
        }
        CarryJoint {
            e: self,
            live,
            loads: BTreeMap::new(),
            places_at: None,
            booked: Default::default(),
        }
    }

    pub(super) fn take(&mut self, carry: &mut Carry, by: Option<(Id, Id)>) {
        let effects: Vec<Effect> = carry.log.parts.drain(..).flatten().collect();
        self.push(effects, by);
    }

    pub(super) fn push(&mut self, effects: Vec<Effect>, by: Option<(Id, Id)>) {
        for mut e in effects {
            if let Some((intent, soul)) = by
                && !steps::own_leave_row(&e)
                && !said_to_one(&e)
            {
                e.envelope.cause = Cause::Intent(intent);
                e.envelope.actor = Actor::Soul(soul);
            }
            self.out.push(e);
        }
    }

    /// Moves the writers' entries to [`Engine::out`], caused by `by`'s intent and acted by its Soul.
    pub(super) fn collect(&mut self, by: Option<(Id, Id)>) {
        let mut effects: Vec<Effect> = self.activities.stream.drain(..).collect();
        for c in self.carries.values_mut() {
            effects.extend(c.log.parts.drain(..).flatten());
        }
        self.push(effects, by);
    }

    /// Where a wait for work done off the clock thread (a commit out with the edit checker, a seating tried again
    /// for a stale map) is counted from, when it starts in the tick that starts at `now` (#8305, by #8614's rule for
    /// an act's open time): the newest tick due by the clock, when this one runs late. A world behind its clock runs
    /// its owed ticks back to back, each at its own past start: counted from there, a wait of ten world seconds is
    /// over in a fraction of a real one, before the work can come back. On time it is `now`. The clock's reading is
    /// an input from outside: counted from past the tick's start it is told to the recorder ([`Engine::counted_late`]),
    /// and a replay given it back counts from the same world time and gives the wait up at the same tick.
    pub(crate) fn opened(&mut self, now: Micros) -> Micros {
        let from = self.newest_due.map_or(now, |due| due.max(now));
        if from > now {
            self.counted_late = Some(from);
        }
        from
    }
}
