//! A form asked for: started stage by stage and opened, or refused with the reason.

use super::*;

impl Forms {
    /// Hands an accepted form, bound into `steps` and `effects`, to a runner on `body` done at `node` for `intent`, and
    /// wakes it; the points it walks to are turned by the node's orientation in the tree ([`form_runner::turn`]). A
    /// resend of an intent whose effects are all in the log gets the first receipt, and one whose run is in progress
    /// joins it. Refused: `intent-expired` past the intent's expiry, `intent-key-reused` for an intent id
    /// seen with other contents, `form-running` while the body has a run of another actor in progress (its own Soul's
    /// run is left for the new one, #4187).
    #[allow(clippy::too_many_arguments)]
    pub fn start<G: Geometry, R: Reach>(
        &mut self,
        w: &mut World<'_, G, R>,
        body: Id,
        node: Id,
        intent: Intent,
        steps: Vec<Step>,
        effects: Vec<form_runner::Effect>,
        limits: Limits,
        now: Micros,
    ) -> Result<Asked, replica::effects::Refusal> {
        let noted = self.noted.remove(&intent.id).unwrap_or_default();
        let refuse = |name| {
            Err(replica::effects::Refusal {
                name,
                detail: replica::world_model::show(intent.id),
            })
        };
        if now > intent.expiry {
            return refuse("intent-expired");
        }
        if let Some(k) = self.applied.get(&intent.id) {
            if k.digest != intent.digest {
                return refuse("intent-key-reused");
            }
            if (0u64..)
                .zip(&effects)
                .all(|(n, _)| k.entries.contains_key(&n))
            {
                return Ok(Asked::Applied(Receipt {
                    intent: intent.id,
                    entries: k.entries.values().copied().collect(),
                }));
            }
        }
        if let Some(&run) = self.by_intent.get(&intent.id) {
            return match self.runs.get(&run) {
                Some(fr) if fr.intent.digest == intent.digest => Ok(Asked::Running(run)),
                _ => refuse("intent-key-reused"),
            };
        }
        if let Some(theirs) = anothers(w.tree, &effects, (node, body), &[], noted.leave) {
            return Err(self.theirs(w, body, theirs));
        }
        let limits = for_own_moves(w, &steps, limits);
        self.open(
            w, body, node, intent, steps, effects, None, limits, now, None, noted,
        )
    }

    /// Hands a long form ([`bind_stages`]) to a runner on `body` done at `node` for `intent`, from the stage the
    /// thing's stage field names on the tree (0 when unset or past the last), and wakes it (F11). A resend joins the
    /// run in progress, or gets the first receipt once the last stage is in the log; after a run that stopped, it
    /// starts again from the thing. Refused as [`Forms::start`] is.
    #[allow(clippy::too_many_arguments)]
    pub fn start_stages<G: Geometry, R: Reach>(
        &mut self,
        w: &mut World<'_, G, R>,
        body: Id,
        node: Id,
        intent: Intent,
        stages: Stages,
        limits: Limits,
        now: Micros,
    ) -> Result<Asked, Refusal> {
        let noted = self.noted.remove(&intent.id).unwrap_or_default();
        let refuse = |name| {
            Err(Refusal {
                name,
                detail: show(intent.id),
            })
        };
        if now > intent.expiry {
            return refuse("intent-expired");
        }
        if let Some(&run) = self.by_intent.get(&intent.id) {
            return match self.runs.get(&run) {
                Some(fr) if fr.intent.digest == intent.digest => Ok(Asked::Running(run)),
                _ => refuse("intent-key-reused"),
            };
        }
        if let Some(k) = self.applied.get(&intent.id) {
            if k.digest != intent.digest {
                return refuse("intent-key-reused");
            }
            if k.entries.contains_key(&(stages.list.len() as u64 - 1)) {
                return Ok(Asked::Applied(Receipt {
                    intent: intent.id,
                    entries: k.entries.values().copied().collect(),
                }));
            }
        }
        let done = w
            .tree
            .handle(node)
            .and_then(|h| w.tree.node(h))
            .and_then(|n| match n.fields().get(&stages.field) {
                Some(Value::Uint(d)) => usize::try_from(*d).ok(),
                _ => None,
            })
            .filter(|d| *d < stages.list.len())
            .unwrap_or(0);
        let steps = stages.list[done].steps.clone();
        let limits = for_own_moves(w, stages.list.iter().flat_map(|s| &s.steps), limits);
        let long = Long {
            stages,
            at: done,
            limits,
        };
        self.open(
            w,
            body,
            node,
            intent,
            steps,
            Vec::new(),
            Some(long),
            limits,
            now,
            None,
            noted,
        )
    }

    /// The number of the stage in progress of `body`'s run, when it is a long form's.
    pub fn stage(&self, body: Id) -> Option<usize> {
        let run = self.by_body.get(&body)?;
        self.runs.get(run)?.long.as_ref().map(|l| l.at)
    }

    /// Opens a run once its intent is known to be new: refused `form-running` or `thing-reserved`, else reserved,
    /// started and woken. A Soul's new act preempts its own run in progress (#4187): once nothing else refuses it, the
    /// old run is left now, as a cancel leaves it (`left`, its move cut, its reservation freed), and the new one
    /// starts in the same instant. `form-running` stays for a run of another actor on the body.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn open<G: Geometry, R: Reach>(
        &mut self,
        w: &mut World<'_, G, R>,
        body: Id,
        node: Id,
        intent: Intent,
        steps: Vec<Step>,
        effects: Vec<form_runner::Effect>,
        long: Option<Long>,
        limits: Limits,
        now: Micros,
        given: Option<RunId>,
        noted: Noted,
    ) -> Result<Asked, Refusal> {
        if let Some(p) = self.waiting.get(&body)
            && p.intent.id == intent.id
        {
            return Ok(Asked::Running(p.run));
        }
        let running = self.by_body.get(&body).copied();
        if let Some(old) = running
            && !(matches!(intent.actor, Actor::Soul(_))
                && self
                    .runs
                    .get(&old)
                    .is_some_and(|fr| fr.intent.actor == intent.actor))
        {
            return Err(replica::effects::Refusal {
                name: "form-running",
                detail: replica::world_model::show(body),
            });
        }
        // #11441: a place on ground that is worked on is not walked to for lying down in it.
        if let Some(p) = w.places.as_ref() {
            for s in &steps {
                if let Step::Sit {
                    slot,
                    lie: true,
                    stand: false,
                    on,
                } = s
                {
                    p.slots.may_lie(body, on.unwrap_or(node), Some(*slot))?;
                }
            }
        }
        // An act that waits behind its run's seat step (below) keeps its steps and effects as asked: it is turned and
        // fitted to the body's place once, when it starts and is opened again, never twice (nor its own seat's sit and
        // link dropped for a seat the run under way is leaving, #7193 review).
        // A run whose sit or rise a crossing body holds (P4e) has no move under way: it is left at once, below, and the
        // new act starts now, never queued behind a sit that would seat the body after its Soul asked otherwise.
        let asked = running
            .filter(|old| !self.seat_way.contains_key(old) && !self.rise_way.contains(old))
            .and_then(|old| self.runs.get(&old))
            .and_then(|fr| fr.runner.step())
            .is_some_and(posture)
            .then(|| (steps.clone(), effects.clone()));
        // A turned thing's points are walked to turned with it (C13, #3440).
        let mut steps = steps;
        if node != body
            && let Some(p) = w.tree.handle(node).and_then(|h| w.tree.node(h)?.place())
        {
            form_runner::turn(&mut steps, p.orientation)?;
        }
        if noted.either_way {
            either_way::nearer_first(w, body, node, &mut steps);
        }
        // A move on the body itself (a wave, a stretch) is made where it stands: no approach walk to its own point,
        // which a seated body's legs would refuse (`resource-held`, #4143). So is a move on the thing whose seat or
        // standing slot the body is in (a motorboat's key from its helm, a phone box's door from inside it): its legs
        // are the seat's. The move's reach is the world's, from the seat to the point (worldd's `Sight::reach_in_slot`), so
        // a seat out of reach of the point is refused `out-of-reach` (0.135 E13).
        // A form that leaves the body in that slot (no rise or sit of its own, nor the rise the binding adds to a form
        // that moves the actor, `form_runner::rises_out`) is done from inside: its own walks to the thing's points are
        // dropped too (a phone box opened from inside, 0.135 E17), never walked by legs the slot holds.
        let in_its_slot = w.places.as_ref().and_then(|p| p.slots.held_by(body)) == Some(node);
        // A form that seats the actor in the very slot of the thing it already holds (a sleep asked by a Soul lying
        // in that bed, #7193) is done where it is: its sit is not made again, so nothing rises and its walk is dropped
        // below, and a link of the actor's own it already holds on the thing is kept, not made a second time.
        let held_slot = w
            .places
            .as_ref()
            .and_then(|p| p.slots.held_place(body))
            .filter(|p| p.thing == node)
            .map(|p| p.place.slot);
        // Only a form whose one posture step is that sit (a sleep, a lie), in the posture the body holds there: one
        // that rises and sits again (sit-ups on an exercise chair) keeps its steps, and is refused for its taken slot
        // as before; so is a sit asked by a body lying there, or a lie by one sitting (#7272), never answered done in
        // the posture it did not ask for.
        let stance = w.places.as_ref().and_then(|p| p.slots.stance(body));
        let at_own = held_slot.filter(|held| {
            let mut posture = steps
                .iter()
                .filter(|s| matches!(s, Step::Sit { .. } | Step::Rise | Step::Settle { .. }));
            matches!(
                (posture.next(), posture.next()),
                (Some(Step::Sit { slot, on: None, stand: false, lie }), None) if slot == held
                    && stance == Some(if *lie { crate::controller::Stance::Lie } else { crate::controller::Stance::Sit })
            )
        });
        // #11308: so is one that seats the actor in the very place it holds on another thing, in the posture it holds
        // there (a Soul on a bench joins what its form would seat it on that bench for): it stays seated, its sit and
        // the walk to that place dropped, so nothing rises. Only when that walk is all the walking the form does. A
        // link of its own it already holds is kept ([`links::link`]): asked again, it is one member still. Never for a
        // rider ([`rides`]): its seat would carry the member off.
        let at_other = w
            .places
            .as_ref()
            .and_then(|p| p.slots.seated_in(body))
            .filter(|(thing, _)| *thing != node && !rides(w, body))
            .filter(|(thing, held)| {
                let mut posture = steps
                    .iter()
                    .filter(|s| matches!(s, Step::Sit { .. } | Step::Rise | Step::Settle { .. }));
                matches!(
                    (posture.next(), posture.next()),
                    (Some(Step::Sit { slot, on: Some(on), stand: false, lie }), None)
                        if (on, slot) == (thing, held)
                            && stance == Some(if *lie { crate::controller::Stance::Lie } else { crate::controller::Stance::Sit })
                ) && steps.iter().all(|s| match s {
                    Step::WalkTo { on, .. } => *on == Some(*thing),
                    _ => true,
                })
            });
        // It holds that seat alone, as its sit would have, when the sit was all it took of the thing.
        let touch = noted.touch.as_ref();
        let seat_only = (at_own.is_some() || at_other.is_some())
            && !slots_taken(node, &steps, &effects, long.is_some(), touch).is_empty();
        let mut effects = effects;
        if let Some(held) = at_own {
            steps.retain(
                |s| !matches!(s, Step::Sit { slot, on: None, stand: false, .. } if *slot == held),
            );
            let soul = match intent.actor {
                Actor::Soul(s) => s,
                _ => body,
            };
            effects.retain(|e| match e {
                form_runner::Effect::Link {
                    ty,
                    soul: s,
                    next: None,
                    ..
                } => {
                    let end = if *s { soul } else { body };
                    !w.tree
                        .links_at(node)
                        .iter()
                        .any(|l| w.tree.ty(l) == ty && l.other == end)
                }
                _ => true,
            });
        }
        if at_other.is_some() {
            steps.retain(|s| !matches!(s, Step::WalkTo { .. } | Step::Sit { .. }));
        }
        // #8530: a form that walks to a point of its own thing and makes a move there (a campfire's `light`: to its
        // `stand`, then a press at its logs), asked by a body seated in one of that thing's places that does not reach
        // the move's point from its seat (a log 2 m from the fire's middle), rises and walks to the point as written,
        // as a body seated elsewhere does: staying, it was refused `out-of-reach` from the seat with no way named.
        // Measured as the move measures itself from the seat; unknown, or a seat that moves (a boat's), stays.
        let rises_to_reach = in_its_slot
            && !steps
                .iter()
                .any(|s| matches!(s, Step::Rise | Step::Sit { .. } | Step::Settle { .. }))
            && w.places
                .as_ref()
                .and_then(|p| p.slots.held_by(body))
                .is_some()
            && !rides(w, body)
            && steps.windows(2).any(|pair| match pair {
                [
                    Step::WalkTo {
                        on: None,
                        approach: false,
                        ..
                    },
                    Step::Move {
                        name: mv,
                        at: Some(p),
                        on: None,
                        ..
                    },
                ] => named(w.library, w.tree, mv).is_some_and(|m| {
                    w.reach
                        .distance(body, &m.effector, None, node, p)
                        .is_some_and(|d| d > m.reach)
                }),
                _ => false,
            });
        let stays = in_its_slot
            && !rises_to_reach
            && !steps
                .iter()
                .any(|s| matches!(s, Step::Rise | Step::Sit { .. }));
        // A form that seats the actor in another place of the thing it already sits in, with no rise of its own (a
        // passenger's `ride` to the helm after its `board`, #7265), moves it over there from its seat (`Slots`): its
        // walks to the thing's points are dropped, never walked by legs the seat holds, and it never leaves the thing.
        // Only from a finished sit, never from a seat that moves with its cabin, and only in the posture it already
        // holds (a sit asked lying is not a move over, #7272): as `Slots` takes it.
        let seated_here = w
            .places
            .as_ref()
            .and_then(|p| Some((p.slots.seated_in(body)?, p.slots.stance(body)?)))
            .filter(|((thing, _), _)| *thing == node)
            .map(|((_, slot), stance)| (slot, stance));
        let moves_over = seated_here.is_some_and(|(held, stance)| {
            !steps.iter().any(|s| matches!(s, Step::Rise))
                && steps.iter().any(|s| match s {
                    Step::Sit {
                        slot,
                        lie,
                        stand,
                        on: None,
                    } => {
                        let asks = match (lie, stand) {
                            (true, _) => crate::controller::Stance::Lie,
                            (_, true) => crate::controller::Stance::Stand,
                            _ => crate::controller::Stance::Sit,
                        };
                        *slot != held && asks == stance
                    }
                    _ => false,
                })
        });
        if node == body || in_its_slot {
            steps.retain(|s| match s {
                Step::WalkTo {
                    on: None, approach, ..
                } => !*approach && !stays && !moves_over,
                // An approach to a thing argument (#6980) is the binding's, not the form's: dropped as the others.
                Step::WalkTo { approach, .. } => !*approach,
                _ => true,
            });
        }
        // An approach the binding put before a move at a point of the thing (`form_runner::approach`), or at a thing
        // argument (#6980), is not walked by a body that move already reaches from where it is, seated or standing
        // (#5796): it is dropped here, so a seated body is not stood up for it below. Measured as the move measures itself at its start (`Moves::start`): the
        // world's distance from the body to the point against the move's reach. Unknown is not near: the walk stays.
        // A form with a rise, a sit or a settle of its own moves the body and keeps its steps (a sit on the sofa asked
        // from a stool walks to the sofa, Eden indoor audit).
        if !steps
            .iter()
            .any(|s| matches!(s, Step::Rise | Step::Sit { .. } | Step::Settle { .. }))
            && let Some(k) = steps
                .iter()
                .position(|s| matches!(s, Step::WalkTo { approach: true, .. }))
            && let Some(Step::Move {
                name: mv,
                at: Some(p),
                on: None,
                ..
            }) = steps.get(k + 1)
            && let Some(m) = named(w.library, w.tree, mv)
            && w.reach
                .distance(body, &m.effector, None, node, p)
                .is_some_and(|d| d <= m.reach)
            // A round (#7374) holds the point itself: a thing's box within reach is not enough (a wide thing held at a
            // narrow point), so its approach stays unless the point is within reach.
            && (m.round.is_none()
                || w.reach.round(body, node, p).is_some_and(|(o, edge)| {
                    skills::round::flat(o) - edge <= m.reach
                }))
            // #8300: nor by one standing where a part its form turns would sweep: it walks clear first.
            && !w
                .reach
                .in_swing(body, node, &sets_of(&effects))
                .iter()
                .any(|(b, _)| *b == body)
        {
            steps.remove(k);
        }
        // A body held by a seat, a bed or a standing slot of another thing, asked to do a form here that walks (the
        // lamp across the room asked from the sofa, Eden indoor audit; a seated Soul's `take` of a book stack, trial
        // 0.137), first rises from that slot by the rise move (as a form that moves the actor does, `rises_out`), as a
        // person gets up to go: its legs are the slot's, so the walk was refused `resource-held`. Not from a thing that
        // moves (a ride, a boat): its seats are left by its own forms. Asked while a sit or rise is still under way, it
        // waits behind that run and is decided when it starts (#4187): after a sit it rises first, after a rise it
        // walks from where it stands. A form with a rise of its own keeps its steps. A sit, lie or settle of its own
        // does not free the legs before its walk: a sit on the café's sofa asked from a stool rises, walks and sits
        // (#6822). A walk the runner would skip (an approach to a hand step's thing already within reach, a cup by the
        // chair, #4086) needs no rise, so that take is made from the seat. Nor does a move the body reaches from its
        // seat: its approach was dropped above (#5796).
        let held_in = w
            .places
            .as_ref()
            .and_then(|p| p.slots.held_by(body).filter(|s| *s != node))
            .filter(|_| !rides(w, body));
        // #8860: a take of the form's own thing is made from the seat only where a seated body's arm reaches it (it
        // neither crouches nor stands up there); a lying body always rises for it. Where the world does not measure
        // the arm (a thing kept from the Soul in a closed container among them), as before.
        let takes = effects.iter().any(|e| {
            matches!(
                e,
                form_runner::Effect::Take {
                    what: form_runner::Of::This
                }
            )
        });
        let held = held_as(w, body);
        let lies = || {
            w.places.as_ref().and_then(|p| p.slots.stance(body))
                == Some(crate::controller::Stance::Lie)
        };
        let in_hand = || {
            let arm = takes
                .then(|| w.geometry.hand_reach(body, node, None, held))
                .flatten();
            match arm {
                Some(r) => r.reaches(0) && !lies(),
                None => w.geometry.within_reach(body, node) == Some(true),
            }
        };
        let rises_elsewhere = node != body
            && !in_its_slot
            && held_in.is_some()
            && !steps.iter().any(|s| matches!(s, Step::Rise))
            && steps.iter().enumerate().any(|(k, s)| match s {
                Step::WalkTo { approach, .. } => {
                    !(*approach && matches!(steps.get(k + 1), Some(Step::Hand)) && in_hand())
                }
                _ => false,
            });
        let gets_up = rises_elsewhere || rises_to_reach;
        if gets_up {
            steps.insert(0, Step::Rise);
        }
        // A form that would rise the body out of a slot of the node and link it to the node, asked by an actor already
        // linked so (a stage's `step_up` by a Soul on it), is refused before any step, by R2's name: nothing rises or
        // walks for an act whose effect cannot be (0.135 E17). Only on that rise-first path: elsewhere the link effect
        // is as it was.
        let soul = match intent.actor {
            Actor::Soul(s) => s,
            _ => body,
        };
        // A take of a thing in another body's hand is refused before any step, naming the holder (#5275): nothing
        // walks or reaches for it. Where the thing is counts this tick's entries (a take earlier in the tick). Its
        // effect asks again at contact (`amounts`), as every take into a hand does.
        for e in &effects {
            if let form_runner::Effect::Take { what } = e {
                let thing = match what {
                    form_runner::Of::This => node,
                    form_runner::Of::Node(id) => *id,
                };
                let at = amounts::View {
                    tree: w.tree,
                    out: &self.out,
                }
                .at(thing);
                hands::not_held_by_another(w.controller, at, body, thing)?;
                if !noted.pushes.contains(&thing) {
                    hands::not_pushed(
                        thing,
                        w.reach.pushed(&self.out, hands::Going::Thing(thing)),
                    )?;
                }
            }
        }
        let rises_first = (in_its_slot && !stays) || rises_elsewhere;
        let mut unlinked: Vec<&Name> = Vec::new();
        for e in effects.iter().filter(|_| rises_first) {
            if let form_runner::Effect::Unlink { ty, .. } = e {
                unlinked.push(ty);
            }
            if let form_runner::Effect::Link {
                ty,
                soul: s,
                next: None,
                ..
            } = e
                && !unlinked.contains(&ty)
            {
                let end = if *s { soul } else { body };
                if w.tree
                    .links_at(node)
                    .iter()
                    .any(|l| w.tree.ty(l) == ty && l.other == end)
                {
                    return Err(Refusal {
                        name: "already_linked",
                        detail: format!(
                            "{} is already a {} of {}",
                            show(end),
                            ty.as_str(),
                            show(node)
                        ),
                    });
                }
            }
        }
        // A form that only rises the actor out of its own slot of the thing and changes only the actor's own links (a
        // dancer's leave, a DJ's stop, #5873 review) holds at most that slot, never the whole thing: a member leaves
        // while others' turns run. Its own running turn is preempted as any is, below.
        // A leave (#7472): a run that starts with a rise out of a place the actor holds in the thing and hands the
        // actor `here` is always accepted. It holds only that place, whatever else it writes (a door it opens on its
        // way), and another run holding the thing whole does not refuse it. A form whose only steps are its own rises
        // carries its `here` in them (a piano's `stop`): it hands the actor out when it ends a role of the actor's own.
        // A leave of the actor's own role (#8306) is one also when the actor holds no place there (a DJ that went to
        // the floor and left it with the dancer's leave, its DJ's link kept): it has no place to hold, so it reserves
        // nothing, and nothing another run holds refuses it.
        let ends_role = effects
            .iter()
            .any(|e| matches!(e, form_runner::Effect::Unlink { all: false, .. }));
        let hands_out = long.is_none()
            && matches!(steps.first(), Some(Step::Rise))
            && (effects
                .iter()
                .any(|e| matches!(e, form_runner::Effect::Here))
                || (ends_role && steps.iter().all(|s| matches!(s, Step::Rise))));
        // So is one of a role with no place at all (#12207: a toast's guest, who stands), which has no step: it takes the
        // role down and gives back what it was lent. #12238: what it sets to a value it names (a talk no longer running)
        // waits for nobody either: who leads can always stop. Whoever is on the way there asks again as its own act lands.
        let gives_back = long.is_none()
            && steps.is_empty()
            && noted.leave
            && effects.iter().all(|e| {
                matches!(e, form_runner::Effect::Set { .. })
                    || own_ends_only(std::slice::from_ref(e))
            });
        let leaves = gives_back
            || hands_out
                && (ends_role
                    || w.places
                        .as_ref()
                        .and_then(|p| p.slots.held_place(body))
                        .is_some_and(|p| p.thing == node));
        // A leave of a place alone (#7485): one that writes no link holds the actor by nothing but the place it hands
        // it out of. Asked by a body that holds no place of the thing, it has nothing to leave, and is refused by name
        // before it writes anything else (a door it opens on its way). A leave that also unlinks a role is its role's.
        if hands_out
            && !leaves
            && !effects.iter().any(|e| {
                matches!(
                    e,
                    form_runner::Effect::Link { .. } | form_runner::Effect::Unlink { .. }
                )
            })
        {
            // The Soul's own run on this thing (#7494): one still on its way into a place of it (a sit to come, the
            // body in none yet) is stopped, as a cancel stops it, and the leave is accepted with nothing more to do.
            let own = self
                .by_body
                .get(&body)
                .and_then(|r| Some((*r, self.runs.get(r)?)))
                .filter(|(_, fr)| fr.node == node && fr.intent.actor == intent.actor);
            if let Some((_, fr)) = own
                && fr
                    .runner
                    .ahead()
                    .iter()
                    .any(|s| matches!(s, Step::Sit { on: None, .. }))
            {
                self.leave(w, body, None, now)?;
                return Ok(Asked::Applied(Receipt {
                    intent: intent.id,
                    entries: Vec::new(),
                }));
            }
            let next = if own.is_some() {
                "cancel the act under way on it"
            } else {
                "go into one of its places first"
            };
            return Err(Refusal {
                name: NOT_IN_PLACE,
                detail: format!(
                    "{} holds no place of {}; next: {next}",
                    show(body),
                    show(node)
                ),
            });
        }
        let own_slot = match leaves || rise_out_only(&steps, &effects, long.is_some()) {
            true => Some(
                w.places
                    .as_ref()
                    .and_then(|p| p.slots.held_place(body))
                    .filter(|p| p.thing == node)
                    .map(|p| (node, p.place.slot)),
            ),
            // #8301: a member's moves at its own place (a diner eating from its bowl) change nothing of the thing and
            // reserve none of it: the place is the body's already, so each member's run goes at once, and a form that
            // changes the thing (the bread passed) is not kept waiting on them.
            false if moves_only(&steps, &effects, long.is_some()) && held_slot.is_some() => {
                Some(None)
            }
            false => at_own
                .map(|held| (node, held))
                .or(at_other)
                .filter(|_| seat_only)
                .map(Some),
        };
        // (a rise put before them above is out of the place the body is in: the act itself does nothing with it)
        let there = &steps[usize::from(gets_up)..];
        let reserves = node != body
            && !self.shared.contains(&node)
            && !only_there(there, &effects, long.is_some())
            && !hands_on_only(there, &effects, long.is_some())
            && own_slot != Some(None);
        // A form that only takes seats reserves those seats, not its whole thing (#4575): two Souls sit on one bench
        // at once, while a form that moves, carries or changes the thing holds all of it.
        let taken = match (reserves, own_slot) {
            (true, Some(Some(slot))) => vec![slot],
            (true, _) => slots_taken(node, &steps, &effects, long.is_some(), touch),
            (false, _) => Vec::new(),
        };
        // #11315: one that only moves there holds its spots.
        let moves = reserves && taken.is_empty() && moves_there(there, &effects, long.is_some());
        let goes_to = spots(node, there);
        let links_only = own_links_only(&steps, &effects, long.is_some(), touch);
        let shares = !taken.is_empty() || links_only;
        // #8941: a run that waits on a still body in its way holds its thing at most to that wait's end
        // ([`WAY_WAIT`]); the words say for how many seconds more, at most.
        let reserved = |thing: Id, (holder, end): (Id, Option<Micros>)| Refusal {
            name: "thing-reserved",
            detail: match end {
                Some(end) => format!(
                    "{} is held by {} for at most {} s more, while its sit waits on a body in its way; next: ask \
                     again then, or once it is free",
                    show(thing),
                    show(holder),
                    (end.saturating_sub(now).max(0) + 999_999) / 1_000_000
                ),
                None => format!(
                    "{} is held by {}; next: wait until it is free, then ask again",
                    show(thing),
                    show(holder)
                ),
            },
        };
        // The body's own run, which this act preempts, holds nothing against it.
        let whole_holder = |forms: &Forms, thing: Id| {
            forms
                .reserved
                .get(&thing)
                .or_else(|| forms.pending_holder(thing))
                .and_then(|r| {
                    let fr = forms.runs.get(r)?;
                    Some((fr.body, forms.still_way.get(r).map(|(end, _)| *end)))
                })
                .filter(|(h, _)| *h != body)
        };
        // The thing held whole by another run refuses every form that reserves it or a place of it (a lecture's `finish`
        // under way refuses an `attend`).
        if reserves
            && !leaves
            && let Some(holder) = whole_holder(self, node)
        {
            return Err(reserved(node, holder));
        }
        let view = amounts::View {
            tree: w.tree,
            out: &self.out,
        };
        let act = noted.touch.as_ref();
        // #11315: whoever only moves at the thing keeps its spots there, and the thing as its act needs it.
        if reserves && !leaves {
            // (an act the forms know only by its steps counts as changing everything, but one that takes only a seat)
            let spoils = |theirs: &touch::Touch| match act {
                _ if moves => false,
                Some(act) => act.spoils(node, theirs, node, &[], &BTreeSet::new()),
                None => !shares,
            };
            match self.mover_there(node, body, &goes_to, &spoils) {
                Some((by, true)) => {
                    return Err(Refusal {
                        name: "thing-reserved",
                        detail: format!(
                            "{} is held by {} where this act is done; next: wait until it is free, then ask again, \
                             or use another place of it, if it has one",
                            show(node),
                            show(by)
                        ),
                    });
                }
                Some((by, false)) => return Err(reserved(node, (by, None))),
                None => {}
            }
        }
        let other = match (reserves && !leaves && !moves, shares) {
            (true, false) => {
                let full = self.full(&view, node, (body, intent.actor), act);
                self.other_seat_run(node, body, act, &full)
            }
            (true, true) if links_only => {
                let full = self.full(&view, node, (body, intent.actor), act);
                self.last_place(node, body, &full).map(|fr| (fr, true))
            }
            _ => None,
        };
        if let Some((other, walks)) = other {
            let left =
                || time_left(w, other).map_or_else(String::new, |s| format!(", about {s} s more"));
            if let Some(until) = self.kept(other.body).filter(|_| walks) {
                return Err(Refusal {
                    name: "thing-reserved",
                    detail: format!(
                        "what this act takes of {} is kept for {}, {}",
                        show(node),
                        show(other.body),
                        kept_from(
                            until,
                            now,
                            if links_only {
                                "choose something else, or "
                            } else {
                                ""
                            }
                        )
                    ),
                });
            }
            return Err(match walks {
                false => reserved(node, (other.body, None)),
                // (once that one is there the link is full, so asking then is no use)
                true if links_only => Refusal {
                    name: "thing-reserved",
                    detail: format!(
                        "the last place at {} is kept for {}, on its way to it{}; next: ask again only if it turns \
                         back, or choose something else",
                        show(node),
                        show(other.body),
                        left()
                    ),
                },
                true => Refusal {
                    name: "thing-reserved",
                    detail: format!(
                        "{} is held by {}, on its way to it{}: this act could change what that needs there; next: ask \
                         again once it is there",
                        show(node),
                        show(other.body),
                        left()
                    ),
                },
            });
        }
        // A leave holds only the place it frees: nothing another run holds or is on its way to refuses it, neither the
        // thing whole nor that place (#7472).
        for &(thing, slot) in taken.iter().filter(|_| !leaves) {
            if let Some(holder) = whole_holder(self, thing) {
                return Err(reserved(thing, holder));
            }
            // A seat is taken once another run reserves each of its places (one, or a slot's `most`, E16): the
            // second Soul racing for one seat is refused here, by the seat's own name, and stands where it stood. A
            // seat a body already sits in is the sit step's to refuse, as before.
            let most = w
                .places
                .as_ref()
                .and_then(|p| p.slots.place_in(thing, slot))
                .map_or(1, |p| usize::try_from(p.most()).unwrap_or(usize::MAX));
            let mut taken: BTreeSet<Id> = self.seat_holders(thing, slot).into_iter().collect();
            taken.remove(&body);
            if taken.len() >= most {
                // #10315: one the crowd keeps from it is not in it: until when is said, of several the first to give
                // up, for one place is free then.
                if let Some((by, until)) = self.first_to_give_up(&taken) {
                    return Err(Refusal {
                        name: "place-taken",
                        detail: format!(
                            "slot {slot} of {} is kept for {}, {}",
                            show(thing),
                            show(by),
                            kept_from(until, now, "ask for another place, or ")
                        ),
                    });
                }
                return Err(Refusal {
                    name: "place-taken",
                    detail: format!(
                        "slot {slot} of {} is taken by {}; next: ask for another place, or wait until it is free",
                        show(thing),
                        taken
                            .iter()
                            .map(|b| show(*b))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                });
            }
        }
        if let Some(old) = running {
            // A seat taken or left, or a ground posture, runs to its end first, as a cancel lets it: the body is never
            // left half seated nor moved off a legal path. The new act waits, numbered now, and starts as the old run
            // is left after that step (`wake`); a later act takes its place, and the one it replaces ends `left`.
            if let Some((steps, effects)) = asked {
                self.last += 1;
                let run = self.last;
                let waiting = Waiting {
                    run,
                    node,
                    intent,
                    steps,
                    effects,
                    long,
                    limits,
                    noted,
                };
                if let Some(p) = self.waiting.insert(body, waiting) {
                    self.ended.push(Ended {
                        run: p.run,
                        body,
                        at: now,
                        how: name("left"),
                        why: None,
                        next: None,
                        said: None,
                    });
                }
                return Ok(Asked::Started(run));
            }
            self.finish(w, old, name("left"), now);
        }
        let link = match reserves {
            true => Some(w.mint.mint().map_err(|e| Refusal {
                name: "id-counter-exhausted",
                detail: e.to_string(),
            })?),
            false => None,
        };
        let run = given.unwrap_or_else(|| {
            self.last += 1;
            self.last
        });
        let open = Open {
            run,
            body,
            node,
            intent: intent.id,
            actor: intent.actor,
            link,
        };
        let changes = link
            .map(|link| ChangeRec {
                change: Change::Link {
                    link,
                    ty: name(if moves { MOVES_AT } else { RESERVES }),
                    ends: [body, node],
                    owner: End::Second,
                    audience: Audience::Everyone,
                },
                rest: Rest::new(),
            })
            .into_iter()
            .collect();
        let fields = BTreeMap::from([(1, Value::Uint(run)), (2, body.to_value())]);
        self.out
            .push(entry(&open, now, changes, name(STARTED), fields));
        if link.is_some() && !shares && !moves {
            self.reserved.insert(node, run);
        }
        if link.is_some() && moves {
            self.movers.entry(node).or_default().insert(run);
        }
        for key in &taken {
            self.slot_runs.entry(*key).or_default().insert(run);
        }
        if link.is_some() && shares {
            self.sharing.entry(node).or_default().insert(run);
        }
        // The kinds a short form makes where the body stands (#6520), pinned as their creates are: the runner asks
        // the world for their places when its steps are done, and waits for them under a move's deadline.
        let here: Vec<Name> = if long.is_some() {
            Vec::new()
        } else {
            effects
                .iter()
                .filter_map(|e| {
                    let made = pin_made(self.header.as_ref(), e);
                    match made.as_ref().unwrap_or(e) {
                        form_runner::Effect::Make {
                            kind,
                            into: form_runner::Place::Here,
                            ..
                        } => Some(kind.clone()),
                        _ => None,
                    }
                })
                .collect()
        };
        let placing = if here.is_empty() { 0 } else { limits.step_move };
        let due = now.saturating_add(span(&steps, &limits).saturating_add(placing));
        let mut runner = Runner::new(steps, node, limits);
        runner.makes(here);
        runner.puts(&effects);
        runner.held(held);
        runner.leave(noted.leave);
        let kinds = amounts::kinds_named(w.tree, node, &effects);
        self.runs.insert(
            run,
            FormRun {
                body,
                node,
                intent,
                kinds,
                effects,
                runner,
                walk: None,
                mv: None,
                words: None,
                held: link.map(|l| (node, l)),
                slots_held: taken,
                spots: match moves {
                    true => goes_to,
                    false => BTreeSet::new(),
                },
                long,
                due,
                noted,
                walked: false,
                round: None,
                rounding: false,
                round_held: None,
                turned: None,
                goes: None,
            },
        );
        self.by_body.insert(body, run);
        self.by_intent.insert(intent.id, run);
        self.wake(w, run, Woke::Start, now);
        Ok(Asked::Started(run))
    }
}
