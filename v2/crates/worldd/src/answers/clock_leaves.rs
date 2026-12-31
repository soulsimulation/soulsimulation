//! Bodies that are born and bodies that leave.

use super::*;

impl Clock {
    /// This tick's births (C3, K10): each body born, its node and link written, a join among its Soul's waiting
    /// intents answered with that entry, and its other intents taken now.
    pub(super) fn births(&mut self, now: Micros) {
        let (Some(l), Some(b)) = (self.life.as_mut(), self.bodies.as_mut()) else {
            return;
        };
        if l.life.waiting() == 0 {
            return;
        }
        // Every reach below is judged from one place, the town's own entry (`Town::entry`, on dry ground), as each spot
        // a birth takes is (`Floors::sealed`).
        let sealed =
            |(node, at): (Id, Vec3)| sim::mover::Floors::sealed(&b.town, node, at, Build::STANDARD);
        // The open ground round where the host puts Souls (`world.json`'s arrival, else its entry); then, when it holds
        // no free place, the ground-level floor with a way out that holds that point (a world entered under a roof:
        // verdelis-eden's dome). Both are passed over when the point is walled off from the entry (#5006).
        let host = !sealed(l.at);
        let floor = (host && l.at.0 == b.town.ground)
            .then(|| b.town.entry_floor(l.at.1))
            .flatten();
        // Last, the town's entry itself, when it is neither of those: a host's arrival walled off from it, or with no
        // ground round it, never keeps a world from being joined (#5006).
        let main = b
            .town
            .entry()
            .filter(|&e| e != l.at && Some(e) != floor)
            .map(|e| birth_ring(l.entry, e));
        let floor = floor.map(|e| birth_ring(l.entry, e));
        // Before all of those, the place the world's creator names on its root (#5006, `replica::arrival`), read from
        // the tree each tick a birth waits, so a new arrival holds from the next birth with no restart. Its rings are
        // tried first and the others after them, so a place whose rings hold no free spot never keeps a birth waiting;
        // a place whose middle no walk from the entry reaches (walled in since it was named) is passed over.
        let arrival = replica::arrival::point(self.replica.tree())
            .filter(|&(ground, at)| ground == l.at.0 && !sealed((ground, at)))
            .map(|at| birth_ring(l.entry, at));
        let standing = Rings(
            arrival
                .iter()
                .chain(host.then_some(&l.ring))
                .chain(&floor)
                .chain(&main)
                .collect(),
        );
        // What each waiting Soul's body is born wearing (#11034, `crate::worn`): read here, before the births, for its
        // build says where the body has room.
        let mut dressed: BTreeMap<Id, worn::Dress> = BTreeMap::new();
        for soul in l.unborn.iter().map(|h| h.0).collect::<BTreeSet<_>>() {
            let join = (l.unborn.iter().filter(|h| h.0 == soul))
                .filter_map(|h| Intent::read(&h.1).ok())
                .find(|i| i.verb.as_str() == JOIN);
            let known = worn::Known {
                join: join.as_ref().map(|i| &i.parameters),
                paired: self.paired_looks.get(&soul),
                wearing: self.wear.as_ref(),
                fits: &|build| b.town.surfaces_for(build.size).is_some(),
            };
            dressed.insert(soul, self.wardrobe.dress(soul, &known));
        }
        let build_of = |soul: Id| {
            dressed
                .get(&soul)
                .map_or(skills::wear::DEFAULT, |d| d.build)
        };
        let mut born = b.births_built(&mut l.life, now, &standing, &l.family, &build_of);
        let mut taken = Vec::new();
        for x in &mut born {
            // The world's body kind, as its header pins it (K10 writes the plain name).
            for c in &mut x.changes {
                if let Change::Create {
                    kind, node, fields, ..
                } = c
                {
                    *kind = l.kind.clone();
                    if *node == x.body
                        && let Some(wears) = dressed.get(&x.soul).and_then(|d| d.wears.as_ref())
                    {
                        fields.extend([wears.field()]);
                    }
                }
            }
            let (mine, rest) = std::mem::take(&mut l.unborn)
                .into_iter()
                .partition(|h| h.0 == x.soul);
            l.unborn = rest;
            self.wardrobe.answered(x.soul);
            taken.push((x.clone(), mine));
        }
        // A birth that found no place after the whole search is withdrawn, and its Soul's waiting intents are refused
        // by its name (`birth-no-free-place`, `birth-off-surface`): never left with no answer.
        let mut refused = Vec::new();
        let held: Vec<(Id, &'static str)> = l
            .unborn
            .iter()
            .map(|h| h.0)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .filter_map(|s| Some((s, l.life.held_back(s)?)))
            .collect();
        for (soul, why) in held {
            // What it wears never keeps a Soul out: it is tried once more in the usual size, at the next tick (#11034).
            if (dressed.get(&soul)).is_some_and(|d| self.wardrobe.no_room(soul, d)) {
                l.life.try_again(soul);
                continue;
            }
            self.wardrobe.answered(soul);
            l.life.withdraw(soul);
            let (mine, rest) = std::mem::take(&mut l.unborn)
                .into_iter()
                .partition::<Vec<_>, _>(|h| h.0 == soul);
            l.unborn = rest;
            refused.extend(
                mine.into_iter()
                    .map(|(_, bytes, reply, stamps)| (why, bytes, reply, stamps)),
            );
        }
        for (why, bytes, reply, stamps) in refused {
            let (Ok(intent), Some(key)) = (Intent::read(&bytes), actor_key(&bytes)) else {
                continue;
            };
            let detail = match why {
                sim::life::OFF_SURFACE => {
                    "no ground this body can stand on and leave within 16 m of where Souls arrive; next: act \
                     life:join again once the world's creator has named another place (souls-god arrival <place>)"
                }
                _ => {
                    "no free place to stand within 16 m of where Souls arrive; next: act life:join again once a \
                     body there has moved"
                }
            };
            let said = Refusal {
                name: why,
                detail: detail.to_owned(),
            };
            let a = self.refused(intent.actor, intent.sequence, &said);
            self.answered(key, intent.sequence, None, None, &a, (vec![reply], stamps));
        }
        for (x, mine) in taken {
            let mut later: Vec<(Vec<u8>, Reply, Stamps)> = Vec::new();
            let mut join = None;
            for (_, bytes, reply, stamps) in mine {
                let is_join =
                    join.is_none() && Intent::read(&bytes).is_ok_and(|i| i.verb.as_str() == JOIN);
                if is_join {
                    join = Some((bytes, reply, stamps));
                } else {
                    later.push((bytes, reply, stamps));
                }
            }
            self.told.insert(x.soul);
            let dress = dressed.remove(&x.soul);
            self.born(x, join, dress, now);
            for (bytes, reply, stamps) in later {
                self.arrival(&bytes, reply, stamps, now);
            }
        }
    }

    /// Writes one birth: the body's node (named by `join`'s words when it is one) and its link to its Soul. A join is
    /// answered with that entry; one sent again, or stale, is answered as any repeat.
    pub(super) fn born(
        &mut self,
        x: sim::life::Born,
        join: Option<(Vec<u8>, Reply, Stamps)>,
        dress: Option<worn::Dress>,
        now: Micros,
    ) {
        let mut changes = x.changes;
        let mut cause = (Cause::World, Actor::World);
        let mut answer = None;
        if let Some((bytes, reply, stamps)) = join {
            let read = Intent::read(&bytes).ok().zip(actor_key(&bytes));
            match read.map(|(i, k)| {
                let fresh = matches!(self.sequences.seen(&k, i.sequence), Seen::Fresh);
                (i, k, fresh)
            }) {
                Some((mut intent, key, true)) if !expired(intent.expiry, now) => {
                    // #7565, #11034: what the body is born wearing is carried in the join the world records.
                    if let Some(dress) = &dress {
                        let wearing = self.wear.as_ref();
                        (intent.parameters).extend(worn::recorded(x.soul, dress, wearing));
                    }
                    let mut kept = Vec::new();
                    let value = words::keep(
                        intent.to_value(),
                        &self.text,
                        Audience::Everyone,
                        x.body,
                        &mut kept,
                    );
                    if let (Ok(value), Some(id)) = (value, Id::new(self.lineage, self.next_intent))
                    {
                        self.next_intent += 1;
                        if let Some(Change::Create { fields, .. }) = changes.first_mut() {
                            fields.extend(words::naming(&value));
                        }
                        cause = (Cause::Intent(id), intent.actor);
                        self.inputs.push(Input::Intent {
                            id,
                            soul: x.body,
                            verb: intent.verb.clone(),
                            words: None,
                        });
                        answer = Some((id, intent, key, value, reply, stamps));
                    } else {
                        // Words refused: the body is born unnamed, and the join is taken as any intent.
                        self.arrival(&bytes, reply, stamps, now);
                    }
                }
                _ => self.arrival(&bytes, reply, stamps, now),
            }
        }
        let node = match changes.first() {
            Some(Change::Create { pose, .. }) => pose.frame.node,
            _ => self.replica.header().zone,
        };
        let effect = Effect {
            envelope: Envelope {
                sequence: self.replica.version(),
                at: now,
                cause: cause.0,
                actor: cause.1,
                audience: Audience::Everyone,
                node,
            },
            body: Body::Changes(
                changes
                    .into_iter()
                    .map(|change| ChangeRec {
                        change,
                        rest: Rest::new(),
                    })
                    .collect(),
            ),
            events: None,
            rest: Rest::new(),
        };
        let written = self.write(effect);
        if let Err(r) = &written {
            eprintln!("worldd: a birth was not written: {r}");
        }
        if let Some((id, intent, key, value, reply, stamps)) = answer {
            let a = match written {
                Ok(()) => edit_receipt(
                    (intent.actor, intent.sequence, id),
                    self.receipts.entries(id).to_vec(),
                    BTreeMap::new(),
                    crate::undo::said::and(
                        None,
                        dress.and_then(|d| d.gone).map(|words| (worn::GONE, words)),
                    ),
                ),
                Err(r) => self.refused(intent.actor, intent.sequence, &r),
            };
            self.answered(
                key,
                intent.sequence,
                Some(id),
                Some(value),
                &a,
                (vec![reply], stamps),
            );
        }
    }

    /// #9493: whether `soul` cannot leave the world yet: it alone holds a load whose landing is not judged
    /// ([`Engine::retire_owed`]). Letting go now would leave the load in the air. From `until` on it leaves regardless.
    pub(super) fn leave_waits(&mut self, soul: Id, until: Micros, now: Micros) -> bool {
        let body = self.life.as_ref().and_then(|l| l.life.body_of(soul));
        match (body, self.engine.as_mut(), self.bodies.as_ref()) {
            (Some(body), Some(e), Some(b)) if now < until => {
                e.retire_owed(&self.replica, b, self.ground_writes.unmapped, body, now)
            }
            _ => false,
        }
    }

    /// What `soul`'s body holds alone, if a load ([`Engine::alone_holding`]).
    pub(super) fn holds_alone(&self, soul: Id) -> Option<(Id, bool, Option<Micros>)> {
        let body = self.life.as_ref()?.life.body_of(soul)?;
        self.engine.as_ref()?.alone_holding(body)
    }

    /// The accepted leaves that waited: each whose load is down, or whose wait is over, is done now.
    pub(super) fn leaves_again(&mut self, now: Micros) {
        for mut w in std::mem::take(&mut self.leaves_waiting) {
            let holds = self.holds_alone(w.soul);
            let same = holds.is_some() && w.asked.1 == holds && now < w.asked.0 + LEAVE_ASKED;
            if same && now < w.until {
                self.leaves_waiting.push(w);
                continue;
            }
            if self.leave_waits(w.soul, w.until, now) {
                w.asked = (now, self.holds_alone(w.soul));
                self.leaves_waiting.push(w);
                continue;
            }
            let asked = (w.key, w.intent.sequence, w.value);
            let to = (w.waiters, w.stamps);
            self.leave(w.soul, (w.id, false), asked, &w.intent, to, now);
        }
    }

    /// A leave (C3): `soul`'s body retired by K10's path, its link ended and its node removed in one entry, the move
    /// it was making ended `retired`; answered with that entry, or refused by name.
    pub(super) fn leave(
        &mut self,
        soul: Id,
        (id, fresh): (Id, bool),
        (key, sequence, value): (Vec<u8>, u64, Value),
        intent: &Intent,
        (waiters, stamps): (Vec<Reply>, Stamps),
        now: Micros,
    ) {
        let actor = intent.actor;
        // The entry is the body's own (T6 rule 6: it writes its own node and link).
        let mut node = self.replica.header().zone;
        let mut held = Vec::new();
        let mut leaving = Vec::new();
        let mut wore = None;
        if let Some(body) = self.life.as_ref().and_then(|l| l.life.body_of(soul)) {
            node = body;
            // #11034: what it comes back in.
            let tree = self.replica.tree();
            wore = tree.handle(body).and_then(|h| tree.node(h)).and_then(|n| {
                worn::Wears::of(n.fields(), self.wear.as_ref().map(|w| &w.catalogue))
            });
            // #9016: what it holds is put where its ride has it by the clock, not at a tick the world owes.
            let clock = self.opened(now);
            held = self.held(body, clock);
            // A form's run on the body is ended first, while the body is still the controller's: at once, not when the
            // step it is in ends, for its links go with the body. All that tells of its end is written here, before the
            // body goes, as everything this leave writes is.
            let (ending, acts) =
                self.forms
                    .gone(self.replica.tree(), self.bodies.as_mut(), body, now);
            if !ending.is_empty()
                && let Err(r) = self.commit_free(ending)
            {
                eprintln!("worldd: the end of a leaving Soul's act was not written: {r}");
            }
            for (act, how) in acts {
                self.role_parts.2.ended(act, how == "done", now);
                self.form_ended(act, how, None, None, Default::default(), now);
            }
            // And every activity it is in, as a leave (0.135 A2): its partners are not left holding with a ghost.
            if let (Some(e), Some(b)) = (self.engine.as_mut(), self.bodies.as_mut()) {
                leaving = e.retiring(
                    &self.replica,
                    b,
                    self.ground_writes.unmapped,
                    body,
                    id,
                    soul,
                    now,
                );
            }
            // #8297: and every thing whose own leave passes a link on or takes back what it gave, as that leave: a
            // table's turn goes to the next player and the hand it dealt is taken back, never set down with the rest.
            // Written by itself: refused, the Soul still leaves and those links are only taken down. Removing the body
            // takes only the links that end at it, so one from its Soul would stay with a Soul that has gone.
            let left = self
                .forms
                .retire_leaves(self.replica.tree(), soul, body, now);
            if !left.is_empty() {
                let tree = self.replica.tree();
                let unlinks: Vec<Effect> = acts::ends_taken(tree, &left)
                    .into_iter()
                    .filter_map(|(node, link)| taken_down(tree, node, link, now))
                    .collect();
                if let Err(r) = self.try_own(left) {
                    eprintln!(
                        "worldd: leave-unwritten: things left by a retire keep what they gave, their links only taken down: {r}"
                    );
                    self.write_own(unlinks, "links left by a retire");
                }
                let tree = self.replica.tree();
                held.retain(|(thing, ..)| tree.handle(*thing).is_some());
            }
        }
        let retired = match (self.life.as_mut(), self.bodies.as_mut()) {
            (Some(l), Some(b)) => b.retire(&mut l.life, soul, now),
            _ => Err(Refusal {
                name: "soul-not-embodied",
                detail: String::new(),
            }),
        };
        let (r, open) = match retired {
            Ok(x) => x,
            Err(r) => {
                let a = self.refused(actor, sequence, &r);
                let id = (!fresh).then_some(id);
                return self.answered(key, sequence, id, Some(value), &a, (waiters, stamps));
            }
        };
        // One retired for good never comes back: nothing is kept of it.
        let ends = (self.directory.as_ref()).is_some_and(|(d, _)| d.retired.contains(&soul));
        if !ends {
            let paired = self.paired_looks.get(&soul);
            self.wardrobe.keep(&self.text, soul, wore, paired);
        }
        // An accepted one was numbered and recorded when it was accepted.
        if fresh {
            self.next_intent += 1;
            self.inputs.push(Input::Intent {
                id,
                soul: r.body,
                verb: intent.verb.clone(),
                words: None,
            });
        }
        // What it held is set down where it stood (a leave of its hand and an arrive on the ground, in the same part),
        // before the node goes: a leave never takes a thing out of the world with the body.
        let header = self.replica.header().clone();
        let mut effects = leaving;
        for (thing, pose, rides) in held {
            let Some(transfer) = self.life.as_mut().and_then(|l| l.mint.mint().ok()) else {
                continue;
            };
            let entry = |node, body| Effect {
                envelope: words::envelope(0, now, id, actor, node),
                body,
                events: None,
                rest: Rest::new(),
            };
            let on = pose.frame.node;
            effects.push(entry(
                thing,
                Body::Transfer(TransferRec::Leave {
                    transfer,
                    node: thing,
                    lineage: header.lineage,
                    zone: header.zone,
                    pose,
                }),
            ));
            effects.push(entry(
                on,
                Body::Transfer(TransferRec::Arrive {
                    transfer,
                    carried: Vec::new(),
                }),
            ));
            // #8926: left on a seat that runs about its thing, it rides on with the seat: on the seat's own course,
            // which every reader of a node's place follows, until the world puts it down where riders get off.
            if let Some((slot, course)) = rides {
                if let Some(c) = course {
                    effects.push(entry(
                        thing,
                        Body::Changes(vec![ChangeRec {
                            change: Change::Set {
                                node: thing,
                                field: replica::schedule::F_COURSE,
                                to: c,
                                by: None,
                            },
                            rest: Rest::new(),
                        }]),
                    ));
                }
                // Read from the tree first if nothing was yet (a leave in the first tick after a restart): what rode
                // on from before stays aboard.
                sim::setdown::aboard(&mut self.aboard, self.replica.tree())
                    .insert(thing, (on, slot, 0));
            }
        }
        effects.push(Effect {
            envelope: words::envelope(0, now, id, actor, node),
            body: Body::Changes(
                r.changes
                    .into_iter()
                    .map(|change| ChangeRec {
                        change,
                        rest: Rest::new(),
                    })
                    .collect(),
            ),
            events: None,
            rest: Rest::new(),
        });
        let a = match self.write_all(effects) {
            Ok(()) => Answer::Receipt {
                actor,
                sequence,
                intent: id,
                entries: self.receipts.entries(id).to_vec(),
                names: BTreeMap::new(),
            },
            Err(e) => self.refused(actor, sequence, &e),
        };
        if let Some(i) = open
            && let Some(o) = self.open.get(&i)
        {
            let (actor, sequence) = (o.actor, o.sequence);
            self.end(i, |c| c.refusal(actor, sequence, "retired"));
        }
        self.answered(key, sequence, Some(id), Some(value), &a, (waiters, stamps));
    }

    /// What `body` holds (its node's children) and, for each, its pose set down on the node the body stands on,
    /// where it is this tick (C3: a leave never takes a thing out of the world with the body). The body's place is the
    /// controller's, read by the one function that knows it, so one in a slot is at the slot's point and one on a rise
    /// at the rise's height (#8813); the tree's only when the controller has none in a frame the tree has. A slot
    /// its thing lists no point for is at its entry's (#8827); in one whose point is not known, the body counts as at
    /// the thing's middle. Never refused.
    ///
    /// #8926: what a rider leaves from a seat that runs about its thing stays on the seat: put in the thing at the
    /// point the seat's run has it at now, with the seat's slot and the seat's own course to ride on by (the third of
    /// each: [`Clock::left_put`] puts it down where the seat's riders get off). Never at once at a stop the seat has
    /// not come to. A seat with no way off (no stop in reach, an unreadable run, no points from its entry) leaves it at
    /// the seat's own stand point ([`sim::setdown::left_on`]), and only with none at the thing's middle; the world then
    /// puts it down from there, by the same check.
    #[allow(clippy::type_complexity)]
    pub(super) fn held(
        &self,
        body: Id,
        now: Micros,
    ) -> Vec<(Id, Pose, Option<(u64, Option<Value>)>)> {
        let tree = self.replica.tree();
        let Some(h) = tree.handle(body) else {
            return Vec::new();
        };
        let Some(n) = tree.node(h) else {
            return Vec::new();
        };
        let (Some(parent), Some(birth)) = (n.parent(), n.place()) else {
            return Vec::new();
        };
        let told = self
            .bodies
            .as_ref()
            .and_then(|b| b.runner.controller.body(body))
            .map(|b| (b.pose.frame, b.pose.position, b.pose.support));
        let last = Frame {
            node: parent,
            slot: n.slot(),
        };
        let points = |thing, slot| crate::edit_places::point_of(tree, &self.boot, thing, slot);
        let (on, at, rides) = told
            .into_iter()
            .chain([(last, birth.position, birth.support)])
            .find_map(|(frame, p, support)| {
                if let (Some((at, rides)), Some(slot)) =
                    (sim::setdown::left_on(tree, frame, &points, now), frame.slot)
                {
                    let course = sim::setdown::slot_course(tree, frame).filter(|_| rides);
                    return Some((frame.node, at, Some((slot, course))));
                }
                let mut at = sim::setdown::body_on(tree, frame, p, &points, now).ok()?;
                // On the surface below a body above it (a jump), not in the air.
                if let Support::Surface { height, .. } = support {
                    at.y = at.y.saturating_sub(height);
                }
                Some((frame.node, at, None))
            })
            .unwrap_or((parent, birth.position, None));
        tree.children(h)
            .unwrap_or(&[])
            .iter()
            .filter_map(|&c| {
                let c = tree.node(c)?;
                let pose = Pose {
                    frame: Frame {
                        node: on,
                        slot: None,
                    },
                    position: at,
                    orientation: Quat::IDENTITY,
                    support: match &rides {
                        Some((_, Some(_))) => Support::None,
                        _ => Support::Surface {
                            surface: on,
                            height: 0,
                        },
                    },
                };
                Some((c.id(), pose, rides.clone()))
            })
            .collect()
    }

    /// #8926: each thing a Soul left on a seat that runs about its thing is put down by the world once its seat stands
    /// where riders get off: beside that stop's stand point, by a set-down's ordinary choice of a place
    /// ([`Engine::put_left`]: on a surface, clear of other things and of every body, the stand point itself kept free
    /// for the riders who are stood there), and its course is ended. Until then it rides: nothing is written. A seat
    /// with no run to read is put down from its own stand point at once. A thing taken off the ride meanwhile only has
    /// its course ended. One no place fits rides on with its seat and is tried again half a minute on; one walkers would go
    /// round is left on the seat (its put needs the walkers' maps made again, off the clock), and asked again only as
    /// often. Each put is written as it is chosen, so the next thing's place is chosen clear of it. Where the seat stands
    /// is read by the clock, never at the start of a tick the world owes (#9166).
    ///
    /// `crews` as in [`Clock::set_downs`].
    pub(super) fn left_put(&mut self, crews: &[PartChecked], now: Micros) {
        use replica::schedule::{F_COURSE, course::Course};
        // After a restart: every thing on a course that is one of its parent's seats' own.
        sim::setdown::aboard(&mut self.aboard, self.replica.tree());
        if self.aboard.as_ref().is_none_or(BTreeMap::is_empty)
            || now.rem_euclid(1_000_000) >= self.tick_us
        {
            return;
        }
        // #9166: where a seat stands is judged by the clock, as the leave that left the thing on it is (#9016): a tick a
        // restarted world still owes starts where the ride has been, and would put the thing down at a stop it has left.
        let clock = self.opened(now);
        // What is written later counts too: it was worked out before, and its place is taken.
        let lands: Vec<_> = self.landing(crews).into_iter().flatten().collect();
        let riding = self.aboard.clone().unwrap_or_default();
        let mut done = Vec::new();
        let mut waits = Vec::new();
        for (thing, (ride, slot, wait)) in riding {
            if now < wait {
                continue;
            }
            let tree = self.replica.tree();
            let Some(n) = tree.handle(thing).and_then(|h| tree.node(h)) else {
                done.push(thing);
                continue;
            };
            let on_course = n.fields().get(&F_COURSE).and_then(Course::read).is_some();
            let ended = |audience| Effect {
                envelope: Envelope {
                    sequence: 0,
                    at: now,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience,
                    node: thing,
                },
                body: Body::Changes(vec![ChangeRec {
                    change: Change::Set {
                        node: thing,
                        field: F_COURSE,
                        to: Value::Map(BTreeMap::new()),
                        by: None,
                    },
                    rest: Rest::new(),
                }]),
                events: None,
                rest: Rest::new(),
            };
            // Taken off the ride since (picked up, moved by a creator): only its course ends, in a part of its own.
            if n.parent() != Some(ride) || n.slot().is_some() {
                let mine = if on_course {
                    vec![ended(n.audience())]
                } else {
                    Vec::new()
                };
                self.left_write(thing, mine, true, (&mut done, &mut waits));
                continue;
            }
            let frame = Frame {
                node: ride,
                slot: Some(slot),
            };
            let points = |thing, slot| crate::edit_places::point_of(tree, &self.boot, thing, slot);
            let own = sim::setdown::slot_course(tree, frame);
            // Its seat's run was laid again (another start): it rides that, as its seat does.
            if on_course
                && let Some(c) = &own
                && n.fields().get(&F_COURSE) != Some(c)
            {
                let mut e = ended(n.audience());
                e.body = Body::Changes(vec![ChangeRec {
                    change: Change::Set {
                        node: thing,
                        field: F_COURSE,
                        to: c.clone(),
                        by: None,
                    },
                    rest: Rest::new(),
                }]);
                self.left_write(thing, vec![e], false, (&mut done, &mut waits));
                continue;
            }
            // Where its riders get off here, as the places have the stop (the stand point a rider is stood at, moved
            // clear of a wall as the case may be).
            let registered = self
                .bodies
                .as_ref()
                .filter(|_| on_course)
                .and_then(|b| b.slots.off_at(ride, slot, clock));
            let (floor, local) = match registered {
                Some(None) => continue,
                Some(Some(at)) => at,
                // A seat the places hold no run of: as the tree and its entry have it; with no run to read at all,
                // at its own stand point.
                None => {
                    if on_course
                        && own.is_some()
                        && !sim::setdown::rests(tree, frame, &points, clock)
                    {
                        continue;
                    }
                    let stand = sim::setdown::way_off(tree, frame, &points, clock)
                        .or_else(|| Some(points(ride, slot)?.stand));
                    let floor = tree
                        .handle(ride)
                        .and_then(|h| tree.node(h))
                        .and_then(|r| Some((r.parent()?, r.place()?)));
                    let (Some(stand), Some((floor, placed))) = (stand, floor) else {
                        continue;
                    };
                    let Ok(local) = placed
                        .orientation
                        .rotate(stand)
                        .and_then(|v| v.plus(placed.position))
                    else {
                        continue;
                    };
                    (floor, local)
                }
            };
            // On the floor under it: the stand point's height is its entry's, and the ground there may be higher or
            // lower (a station up a mountain, a ride on a slope).
            let span = [local.x - 1, local.z - 1, local.x + 1, local.z + 1];
            let local = sim::ground::scene::Terrain::within(tree, floor, span)
                .ok()
                .flatten()
                .and_then(|t| t.height_at(local.x, local.z))
                .map_or(local, |y| Vec3::new(local.x, y, local.z));
            let planned = match (self.engine.as_mut(), self.bodies.as_mut()) {
                (Some(e), Some(b)) => {
                    let who = buildsafe::moving(b);
                    let mut keep =
                        crate::setdown::stood(tree, &self.boot, &who, &b.classes(), clock);
                    // The stand point itself, kept free for the riders who are stood there.
                    if let Ok(x) = sim::ground::scene::xform_to(
                        tree,
                        tree.handle(floor).unwrap_or(tree.root()),
                        tree.root(),
                    ) && let Ok(p) = x.point(local)
                    {
                        keep.push((p, replica::kinds::sizes::Size::Standard));
                    }
                    e.put_left(tree, &mut b.town, thing, (floor, local), &keep)
                }
                _ => continue,
            };
            if left_tried_again(&planned) {
                // No place fits here, or walkers go round it (its put needs their maps made again, off the clock): it
                // rides on, and is tried again in half a minute (at this stop or the next), never each second: a try
                // reads every footprint in the world.
                if let Err(r) = &planned {
                    eprintln!(
                        "worldd: {} left on {} is not put down yet, by {local:?} of {}: {r}",
                        replica::world_model::show(thing),
                        replica::world_model::show(ride),
                        replica::world_model::show(floor)
                    );
                }
                waits.push(thing);
                continue;
            }
            let Ok(p) = planned else { continue };
            // An act or a crew puts something there, in this tick or once its map is written: it rides on, and is tried
            // again in a second.
            if let Some(e) = &self.engine
                && crate::setdown::lands_there(tree, e.hand_rules(), &p, &lands)
            {
                continue;
            }
            let audience = n.audience();
            let course = n.fields().contains_key(&F_COURSE);
            let mut effects: Vec<Effect> = Vec::new();
            effects.extend(p.entries.into_iter().map(|(node, audience, body)| Effect {
                envelope: Envelope {
                    sequence: 0,
                    at: now,
                    cause: Cause::World,
                    actor: Actor::World,
                    audience,
                    node,
                },
                body,
                events: None,
                rest: Rest::new(),
            }));
            if course {
                effects.push(ended(audience));
            }
            // Written at once, so the next thing's place is chosen clear of this one (two left on one seat).
            self.left_write(thing, effects, true, (&mut done, &mut waits));
        }
        if let Some(a) = self.aboard.as_mut() {
            for t in waits {
                if let Some(w) = a.get_mut(&t) {
                    w.2 = now + 30_000_000;
                }
            }
        }
        if let Some(a) = self.aboard.as_mut() {
            for t in done {
                a.remove(&t);
            }
        }
    }

    /// #8926: writes `effects` for `thing`, left on a ride, as a part of their own. Once they are written, a `finished`
    /// thing is no longer aboard (put down, or taken off the ride). A part the world refuses leaves it aboard, tried again
    /// half a minute on.
    fn left_write(
        &mut self,
        thing: Id,
        effects: Vec<Effect>,
        finished: bool,
        (done, waits): (&mut Vec<Id>, &mut Vec<Id>),
    ) {
        let written = if effects.is_empty() {
            Ok(())
        } else {
            self.try_own(effects)
        };
        match written {
            Ok(()) if finished => done.push(thing),
            Ok(()) => {}
            Err(r) => {
                eprintln!(
                    "worldd: what {} left on a ride needs was not written: {r}",
                    replica::world_model::show(thing)
                );
                waits.push(thing);
            }
        }
    }
}
