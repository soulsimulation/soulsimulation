//! An act that begins.

use super::*;

impl Acts {
    /// Starts the act's first candidate that starts (`(node, form)` in rank order) for intent `intent` on `body`, or
    /// the first refusal. A resend of an intent whose run is going joins it; one whose effects are logged gets them.
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        &mut self,
        tree: &Tree,
        bodies: Option<&mut Bodies>,
        body: Id,
        candidates: &[(Id, String)],
        args: &Args,
        intent: Intent,
        tick: u64,
        now: Micros,
    ) -> Result<Asked, Told> {
        let mut bodies = bodies;
        let mut first = None;
        // #9480: the step the first refusal states, when it is one of the rules' or a wait for a ride, or the place it
        // says to walk to.
        let mut next = None;
        let mut said = None;
        let mut place = None;
        // #9990: the candidate refused first, and the arguments it had by then.
        let mut asked = None;
        let mut bound = skills::form_runner::Args::new();
        // #7417: the Soul a tie's links from the Soul end at (the body itself without joins), as the forms link it.
        let soul = match intent.actor {
            Actor::Soul(s) => s,
            _ => body,
        };
        let by_soul = matches!(intent.actor, Actor::Soul(_));
        let claims = bodies.as_deref().map(|b| &b.runner.controller);
        let asks = sim::forms::amounts::Asks {
            hands: claims
                .and_then(|c| c.claims(body))
                .map_or(0, |c| sim::slots::hands::hands(c.family()).len()),
            soul,
        };
        // Outside a held batch, the places are read afresh for this start, at its first `here` selector.
        let near = self.here.clone().unwrap_or_default();
        for (node, form) in candidates {
            if first.is_none() {
                asked = Some((node, form));
            }
            let found = tree
                .handle(*node)
                .and_then(|h| tree.node(h))
                .map(|n| (entry_of(&n).to_owned(), entry_in(&self.kinds, tree, &n)));
            // A thing already gone is refused by name here, never handed to the runner (F4's known gap): what is
            // missing and the way on (#8531), not its id alone.
            let Some((kind, entry)) = found else {
                first.get_or_insert(refusal("thing-missing", gone_words(*node)));
                continue;
            };
            // #8878: a thing the Soul may not see, or gone in this tick, is answered as one not in the world, before
            // anything is judged or walked: so near or far, with a way or none, held or not, one answer, and no walk
            // shows where it is.
            let lost = |id: Id| {
                let world = (tree, &self.forms.out[..]);
                by_soul && self.closed.sight(world, id, soul_of(tree, body)) != InView::Shown
            };
            if lost(*node) {
                first.get_or_insert(refusal("thing-missing", gone_words(*node)));
                continue;
            }
            let Some(entry) = entry else {
                first.get_or_insert(refusal("no_such_kind", kind));
                continue;
            };
            let entry: &Json = &entry;
            // #11180: an act with a word this version doesn't know is refused before anybody walks to it.
            if let Some(word) = newer::of_act(entry, form) {
                first.get_or_insert(refusal(newer::REFUSED, newer::says(form, word)));
                continue;
            }
            // #12050: nor is one offered that needs a place the thing does not have.
            if bodies
                .as_deref()
                .is_some_and(|b| lacks_its_place(tree, &self.kinds, &b.slots, (*node, entry), form))
            {
                let shown = replica::world_model::show(*node);
                first.get_or_insert(refusal(
                    "form-not-offered",
                    format!(
                        "{shown} offers no {form}: it has no place of its own for that; next: choose a thing that has \
                         one, then ask again"
                    ),
                ));
                continue;
            }
            // What an act of a body's own kind writes on that body (its posture) is its own Soul's to say: refused by
            // name before anything starts. One that writes nothing there (a wave) is done as before.
            if *node != body && writes_on_a_body(tree, *node, entry, form) {
                first.get_or_insert(refusal(
                    "not-permitted",
                    "who may: the Soul whose body it is; next: do it at your own body, or ask that Soul",
                ));
                continue;
            }
            // A whole number the form takes as a `count`, an `int` or a `duration` is that value (#3703, #3713); any
            // other is a slot of the node by number (C12).
            let (counts, slots) = numbers(entry, form, &args.slots);
            let mut all = match skills::form_runner::args_in(entry, &args.things, &slots) {
                Ok(all) => all,
                Err(e) => {
                    first.get_or_insert(e);
                    continue;
                }
            };
            by_own_name(entry, form, *node, &mut all);
            // #8878: so is a thing the caller names; a place it names on such a thing is answered as a place of a thing
            // not in the world is (#8745): no such slot.
            let named_hidden = all.iter().find_map(|(key, a)| match a {
                skills::form_runner::Arg::Node(t) if lost(*t) => {
                    Some(refusal("thing-missing", gone_words(*t)))
                }
                skills::form_runner::Arg::Slot(on, s) if lost(*on) => {
                    Some(refusal("slot-unknown", format!("{key}: slot {s}")))
                }
                _ => None,
            });
            // What the asker names, its thing among them: asked again as a walk ends and as the effects land.
            let named: BTreeSet<Id> = match by_soul {
                true => (all.values())
                    .filter_map(|a| match a {
                        skills::form_runner::Arg::Node(t)
                        | skills::form_runner::Arg::Slot(t, _) => Some(*t),
                        _ => None,
                    })
                    .chain([*node])
                    .collect(),
                false => BTreeSet::new(),
            };
            if let Some(r) = named_hidden {
                first.get_or_insert(r);
                continue;
            }
            // #8878, from #8882: a body that sits or lies in a place of a thing inside a closed container would name
            // that thing to everybody by its pose. Refused before anything starts, also to a Soul that sees in.
            if by_soul
                && let Some(r) = into_out_of_sight(tree, &self.closed, entry, form, *node, &all)
                    .and_then(|on| out_of_sight(tree, &self.closed, on))
            {
                first.get_or_insert(r);
                continue;
            }
            let mut ambiguous = None;
            for (key, value) in counts.iter().chain(&args.values) {
                if all.insert(key.clone(), value.clone()).is_some() {
                    ambiguous = Some(key.clone());
                    break;
                }
            }
            if let Some(key) = ambiguous {
                first.get_or_insert(refusal("arg-ambiguous", key));
                continue;
            }
            // #10154: an argument left out that states its value has it, for the needs, the steps and the effects alike.
            skills::form_runner::fill_stated(entry, form, body, &mut all);
            // A body's slot the caller left out, which the form selects from the thing's free slots, is the free one
            // whose stand point is nearest the body (C19's pick); a thing with none free is refused by name (#3802).
            // One the caller named that another body holds is refused `place-taken`, also before any walk. A seat
            // of another thing (E14b): one named that another body holds is refused `place-taken` too, and one left
            // out that the form selects `in` its `parent` or `here` is the free seat of the thing its selector ranks
            // ([`other_seat`]).
            let (mut picked, mut none_free, mut taken, mut other) = (false, None, None, None);
            // #9767: the seat of another thing taken of several equally near.
            let mut evenly = None;
            if let (Some(b), Some(f)) = (
                bodies.as_deref(),
                entry.get("forms").and_then(|f| f.get(form)),
            ) {
                let own = b.slots.place(*node).is_some();
                let names = entry.get("slots").and_then(Json::obj).unwrap_or(&[]);
                for (key, take) in f.get("takes").and_then(Json::obj).unwrap_or(&[]) {
                    if let Some(skills::form_runner::Arg::Slot(on, s)) = all.get(key) {
                        // Refused by the names the form runner's commit gives (`Forms::other_slots`, E14), here
                        // before the needs read the slot: a body, a thing private to another, an undeclared slot.
                        if let Some(e) = other_refused(
                            tree,
                            Entries::of(&self.kinds, &self.closed),
                            b,
                            body,
                            key,
                            *on,
                            *s,
                        ) {
                            other = Some(e);
                        } else if let Some(e) =
                            not_its_own(tree, &self.kinds, (key, take), *node, (*on, *s))
                        {
                            other = Some(e);
                        } else if let Some(e) = put_there(f, key, *node, &all).and_then(|t| {
                            named_refused(
                                tree,
                                &self.kinds,
                                self.forms.rules(),
                                asks,
                                key,
                                t,
                                *on,
                                *s,
                            )
                        }) {
                            other = Some(e);
                        } else if let Some(e) = b
                            .slots
                            .ground_refused(body, *on, Some(*s))
                            .filter(|_| b.slots.holder_in(*on, *s) != Some(body))
                        {
                            other = Some(e);
                        } else if b.slots.holder_in(*on, *s).is_some_and(|h| h != body) {
                            taken =
                                Some(slot_name(tree, &self.kinds, *on, *s).unwrap_or(key.clone()));
                        } else if b.slots.holder_in(*on, *s) == Some(body)
                            && let Some(Err(e)) =
                                own_seat(tree, &self.kinds, b, (entry, f, key), (*node, body), now)
                        {
                            // #11308: its own seat, named, is judged as the one it is given is.
                            other = Some(e);
                        }
                        continue;
                    }
                    if !selects_body_slot(f, key) {
                        continue;
                    }
                    if !all.contains_key(key)
                        && let Some(chosen) = take.get("select").and_then(|select| {
                            let taken = |t: Id, s: u64| self.seat_reserved(b, t, s, body, now);
                            other_seat(
                                tree,
                                &self.kinds,
                                &near,
                                b,
                                (entry, f, select),
                                *node,
                                body,
                                key,
                                &taken,
                                now,
                            )
                        })
                    {
                        match chosen {
                            Ok((on, s, even)) => {
                                all.insert(key.clone(), skills::form_runner::Arg::Slot(on, s));
                                picked = true;
                                evenly = even.then_some((on, s));
                            }
                            Err(e) => other = Some(e),
                        }
                        continue;
                    }
                    if !own {
                        continue;
                    }
                    if let Some(skills::form_runner::Arg::Name(n)) = all.get(key) {
                        let slot = names.iter().position(|(m, _)| m == n).map(|i| i as u64 + 1);
                        // Taken when every place of it is held, by others (a tent's two sleepers, E16); refused for its
                        // ground when nobody could stand at it to take it (#8794).
                        if let Some(e) = slot
                            .filter(|s| !b.slots.holders_in(*node, *s).contains(&body))
                            .and_then(|s| b.slots.ground_refused(body, *node, Some(s)))
                        {
                            other = Some(e);
                        } else if slot.is_some_and(|s| {
                            b.slots.all_held(*node, s)
                                && !b.slots.holders_in(*node, s).contains(&body)
                        }) {
                            taken = Some(n.clone());
                        }
                        continue;
                    }
                    if all.contains_key(key) {
                        continue;
                    }
                    // A seat another Soul's run is on its way to is not free (#4575): two Souls asking for a seat at
                    // one moment are given different seats. Nor is one whose cabin is away from its own stop now (N14):
                    // a big wheel is boarded at a gondola that waits at the platform.
                    // Only the argument's own choices, when it lists them (a role's own places, #7036).
                    let forms = &self.forms;
                    let unlisted = |s: u64| !a_choice(take, names, s);
                    // A body seated or lying in one of this thing's slots the argument may choose is given that
                    // slot: it is where it is (a sleep asked by a Soul lying in the bed, #7193), never moved to
                    // another. One standing in a place keeps the pick as before (a step from spot to spot), and so
                    // does one held in another posture than the form's (a sit asked lying there, #7272): it is never
                    // answered done in the posture it did not ask for.
                    let stance = b.slots.stance(body);
                    let held = b
                        .slots
                        .held_place(body)
                        .filter(|p| p.thing == *node && !unlisted(p.place.slot))
                        .filter(|p| match (seats_once(f), stance) {
                            (Some(step), Some(sim::controller::Stance::Lie)) => {
                                lays(step, names, p.place.slot)
                            }
                            (Some(step), Some(sim::controller::Stance::Sit)) => {
                                !lays(step, names, p.place.slot)
                            }
                            _ => false,
                        })
                        .map(|p| p.place.slot);
                    // #11813: of places that come to the platform one after another, the one that is there when it is.
                    let soonest = || {
                        let taken = |s| forms.seat_taken(&b.slots, *node, s, body) || unlisted(s);
                        let pace = b.paces().walk();
                        (b.slots).free_soonest(&b.runner.controller, body, *node, pace, now, &taken)
                    };
                    let stands = b.stands_by(body, *node);
                    let free = held.or_else(soonest).or_else(|| {
                        b.slots
                            .free_unless(&b.runner.controller, body, *node, &|s| {
                                forms.seat_taken(&b.slots, *node, s, body)
                                    || !b.slots.at_stop(*node, s, stands, now)
                                    || unlisted(s)
                            })
                    });
                    match free.and_then(|s| names.get(usize::try_from(s).ok()?.checked_sub(1)?)) {
                        Some((n, _)) => {
                            all.insert(key.clone(), skills::form_runner::Arg::Name(n.clone()));
                            picked = true;
                        }
                        None => none_free = Some(key.clone()),
                    }
                }
            }
            if let Some(name) = taken {
                first.get_or_insert(refusal("place-taken", name));
                continue;
            }
            if let Some(key) = none_free {
                // N14: none free only because every free slot's cabin is away: say so, and when the next with a free place is
                // back.
                let away = bodies.as_deref().and_then(|b| {
                    let taken = |s| self.forms.seat_taken(&b.slots, *node, s, body);
                    let free = b
                        .slots
                        .free_unless(&b.runner.controller, body, *node, &taken);
                    free.and_then(|_| {
                        let stands = b.stands_by(body, *node);
                        b.slots
                            .boardable_seat_unless(*node, stands, now, Some(body), &taken)
                            .err()
                    })
                });
                // #8794: or because nobody can stand at those nobody holds.
                let why = away.or_else(|| {
                    let r = bodies.as_deref()?.slots.ground_refused(body, *node, None);
                    r.map(Told::from)
                });
                // #10926: or because the one left is a place nobody is given unasked.
                let why = why.or_else(|| {
                    let r = bodies.as_deref()?.slots.only_by_name(*node);
                    r.map(Told::from)
                });
                let e = why.unwrap_or_else(|| none_free_refusal(&key).into());
                if first.is_none() {
                    next = e.next;
                }
                first.get_or_insert(e.refusal);
                continue;
            }
            if let Some(e) = other.take() {
                first.get_or_insert(e);
                continue;
            }
            // A thing the caller left out, which the form describes by a selector, is bound by it now (#3914); a
            // selector that finds nothing is refused by name, before any walk.
            let mut none_selected = None;
            let mut selected: Vec<(String, Id)> = Vec::new();
            // The body's place in the zone's frame now ([`body_where`]): a rider where its seat's run has it (#8971).
            let pose = bodies
                .as_deref()
                .and_then(|b| b.runner.controller.body(body))
                .map(|b| b.pose);
            let body_at = body_where(tree, &self.kinds, body, pose.as_ref(), now);
            // The act's node where it is now ([`node_where`]): a target in a seat that runs where its run has it (#8990).
            let node_at = node_where(tree, &self.kinds, *node, now);
            // Where it stands now, when it is in no slot: one in a slot rises first (#8799).
            let here = body_at.filter(|_| {
                bodies
                    .as_deref()
                    .and_then(|b| b.runner.controller.body(body))
                    .is_some_and(|b| b.pose.frame.slot.is_none())
            });
            // How much further than a standard body it reaches (#6521), as the run's own hand contact counts it.
            let more = bodies
                .as_deref()
                .and_then(|b| b.runner.controller.build(body))
                .map_or(0, |b| b.size.reach_more_mm() * 1000);
            let build = bodies
                .as_deref()
                .and_then(|b| b.runner.controller.build(body))
                .unwrap_or(sim::slots::STANDARD_BUILD);
            if let Some(f) = entry.get("forms").and_then(|f| f.get(form)) {
                for (key, take) in f.get("takes").and_then(Json::obj).unwrap_or(&[]) {
                    if all.contains_key(key)
                        || take.get("type").and_then(Json::str) != Some("thing")
                    {
                        continue;
                    }
                    let Some(select) = take.get("select") else {
                        continue;
                    };
                    let at = (body_at, node_at);
                    let entries = Entries::of(&self.kinds, &self.closed);
                    let world = (tree, entries, &self.forms.out[..]);
                    let arg = (f, key.as_str(), select);
                    match thing_to_use(world, &near, arg, (*node, body), at, now, true) {
                        Ok(Some(t)) => {
                            all.insert(key.clone(), skills::form_runner::Arg::Node(t));
                            selected.push((key.clone(), t));
                            picked = true;
                        }
                        Ok(None) => {
                            none_selected = Some((key.clone(), select, None));
                            break;
                        }
                        Err(()) => {}
                    }
                }
            }
            // A thing's place on another thing the caller left out (#8745), after the things: a missing thing is told
            // before its place. None free is told as nothing selected is.
            // A put of a thing the body does not carry walks to the place's stand point, from where its reach was measured:
            // the argument, the thing it is on, the stand point's name and its point from that thing (#8799).
            let mut to_stand: Option<(String, Id, Name, Vec3)> = None;
            // Whether the walk before the put ends on its point, the thing being perhaps out of reach from a walk's usual end
            // (#8799); and that point, µm in the zone's frame, for a place of the act's own thing.
            let mut on_spot = false;
            let mut own_end: Option<Vec3> = None;
            // A place the put may be made into from beside its thing: the argument, the thing, the stand point's name, and
            // what must be in reach there. The spot is looked for once nothing else refuses the act (#8799).
            let mut to_spot: Option<(String, Id, Name, Vec<Id>)> = None;
            if none_selected.is_none()
                && let Some(f) = entry.get("forms").and_then(|f| f.get(form))
            {
                let is_body = |id: Id| {
                    bodies
                        .as_deref()
                        .is_some_and(|b| b.runner.controller.body(id).is_some())
                };
                for (key, take) in f.get("takes").and_then(Json::obj).unwrap_or(&[]) {
                    if all.contains_key(key)
                        || !selects_other_slot(take)
                        || selects_body_slot(f, key)
                    {
                        continue;
                    }
                    let thing = put_there(f, key, *node, &all);
                    let pick = |refuses: &dyn Fn(Id, u64) -> Option<Shut>| {
                        other_place(
                            tree,
                            Entries::of(&self.kinds, &self.closed),
                            &near,
                            take,
                            *node,
                            body,
                            (body_at, node_at),
                            &is_body,
                            refuses,
                            key,
                            now,
                        )
                    };
                    let around = thing.and_then(|t| Around::thing(tree, self.forms.rules(), t));
                    let refuses = |on: Id, s: u64| refused_there(around.as_ref(), asks, on, s);
                    let needs = if walks_to(f, key) {
                        put_needs(tree, &self.closed, f, key, (*node, None), body, &all)
                    } else {
                        Vec::new()
                    };
                    let stand = |on: Id, s: u64| {
                        let n = tree.node(tree.handle(on)?)?;
                        let e = entry_in(&self.kinds, tree, &n)?;
                        let (_, name, p) = stand_of(&e, s)?;
                        Some((Name::new(name)?, p))
                    };
                    let reached = |on: Id, s: u64| {
                        stand(on, s)
                            .and_then(|(_, p)| carried_mm(tree, on, p, now))
                            .map_or(Ok(None), |from| {
                                put_from(tree, &self.kinds, &needs, (from, from), (here, now), more)
                            })
                    };
                    // The first place the put is sure from (#8799), its stand point walked to; with none, the first the put
                    // may reach from some spot beside: the walk goes to such a spot where one is found, else as any walk
                    // to the thing does, and the put judges it; with none, the first there is, to say how far it is.
                    // Whether there is one of the second is noted as the first is looked for, so the places are looked through
                    // at most twice.
                    let by = |on: Id| may_reach_beside(tree, &self.kinds, &needs, on, (more, now));
                    let some_beside = std::cell::Cell::new(false);
                    let mut found = if needs.is_empty() {
                        pick(&refuses)
                    } else {
                        pick(&|on, s| {
                            if let Some(no) = refuses(on, s) {
                                return Some(no);
                            }
                            let no = reached(on, s).is_err();
                            if no && !some_beside.get() {
                                some_beside.set(by(on));
                            }
                            no.then_some(Shut::Unfit)
                        })
                    };
                    let mut beside = needs.is_empty();
                    if !beside && matches!(found, Ok(Err(_))) {
                        let looked = some_beside.get();
                        found = pick(&|on, s| {
                            refuses(on, s).or_else(|| (looked && !by(on)).then_some(Shut::Unfit))
                        });
                        beside = looked && matches!(found, Ok(Ok(_)));
                    }
                    // #9075: a place on a thing riding one under way now is refused as away before it is measured, as
                    // a place of the act's own thing is below; not for a body riding it.
                    let away = match &found {
                        Ok(Ok((on, _))) => {
                            under_way(tree, bodies.as_deref().map(|b| &b.slots), *on, now).filter(
                                |c| {
                                    let up = |id: &Id| tree.node(tree.handle(*id)?)?.parent();
                                    !std::iter::successors(Some(body), up).any(|id| id == *c)
                                },
                            )
                        }
                        _ => None,
                    };
                    if let Some(carrier) = away {
                        let from = body_measured(tree, body, body_at);
                        let e = under_way_refusal(bodies.as_deref(), carrier, now, from);
                        if first.is_none() {
                            next = e.next;
                        }
                        other = Some(e.refusal);
                        break;
                    }
                    match found {
                        Ok(Ok((on, s))) => {
                            let end = match reached(on, s) {
                                _ if beside => None,
                                Ok(end) => end,
                                Err((t, measured)) => {
                                    other = Some(refusal(
                                        "out-of-reach",
                                        place_too_far(key, t, on, measured),
                                    ));
                                    break;
                                }
                            };
                            if let Some((name, [x, y, z])) =
                                stand(on, s).filter(|_| !needs.is_empty())
                            {
                                if beside {
                                    to_spot = Some((key.clone(), on, name, needs.clone()));
                                } else {
                                    let turn = tree
                                        .handle(on)
                                        .and_then(|h| tree.node(h)?.place())
                                        .map_or(replica::pose::Quat::IDENTITY, |p| p.orientation);
                                    let at = match end {
                                        Some(end) => into_frame(tree, on, end, now),
                                        None => Some(Vec3::new(x * 1000, y * 1000, z * 1000)),
                                    }
                                    .and_then(|p| turn.rotate(p).ok());
                                    on_spot = at.is_some() && end.is_some();
                                    to_stand = at.map(|at| (key.clone(), on, name, at));
                                }
                            }
                            all.insert(key.clone(), skills::form_runner::Arg::Slot(on, s));
                            picked = true;
                        }
                        Ok(Err(no)) => {
                            let unfit = thing.filter(|_| no.unfit).map(|t| (t, no.taken));
                            none_selected = take.get("select").map(|s| (key.clone(), s, unfit));
                            break;
                        }
                        Err(e) => {
                            other = Some(e);
                            break;
                        }
                    }
                }
            }
            if let Some(e) = other {
                first.get_or_insert(e);
                continue;
            }
            // #11936: a steer that names no place is told where it can go, whether or not something is near.
            if let Some((key, ..)) = &none_selected
                && steers_to(entry, form) == Some(key.as_str())
                && sim::forms::may(tree, &BTreeMap::new(), &|_| None, body, *node, entry, form)
                    .is_ok()
                && let Some(told) = self.steer_where(tree, body, (*node, entry), (form, key), now)
            {
                if first.is_none() {
                    next = told.next;
                }
                first.get_or_insert(told.refusal);
                continue;
            }
            // The same on level ground, where the engine searches the ways: its refusal is this act's.
            if let Some((key, ..)) = &none_selected
                && steers_to(entry, form) == Some(key.as_str())
                && sim::forms::may(tree, &BTreeMap::new(), &|_| None, body, *node, entry, form)
                    .is_ok()
                && crate::engine::driven::drives(entry)
            {
                let said = (form.to_owned(), key.clone());
                self.steers
                    .insert(intent.id, (*node, BTreeMap::new(), Some(said)));
                return Ok(Asked::Applied(sim::forms::Receipt {
                    intent: intent.id,
                    entries: Vec::new(),
                }));
            }
            // Nothing selected is told only to one who may do the form and stands within its reach, so a far act
            // is never a way to learn what a hiding place holds; what the body itself holds hides nothing (#8185).
            // Either says what the selector looked for, where, and the next step ([`sought`]).
            if let Some((key, select, unfit)) = none_selected {
                let none = BTreeMap::<Id, BTreeSet<Id>>::new();
                let own = select.get("in").and_then(Json::str) == Some("held");
                let named: Result<(), (Refusal, _)> =
                    sim::forms::may(tree, &none, &|_| None, body, *node, entry, form)
                        .map_err(|e| (e, None))
                        .and_then(|()| {
                            if own
                                || within_reach(tree, entry, body, (body_at, node_at), *node, more)
                            {
                                // #8122: read from the cells the selector itself built; with none built (no
                                // `here` set was read), nothing is said of the world.
                                let ids: Vec<&str> = match select.get("kind") {
                                    None => Vec::new(),
                                    Some(Json::Arr(l)) => l.iter().filter_map(Json::str).collect(),
                                    Some(k) => k.str().into_iter().collect(),
                                };
                                let told = |id: Id| self.closed.tells_of(tree, id, Some(body));
                                let nowhere = near.get().is_some_and(|h| !h.has_out(&ids, &told));
                                let off = off_this_floor(
                                    (tree, &self.kinds, bodies.as_deref()),
                                    (near.get(), &told),
                                    select,
                                    *node,
                                    body,
                                    (body_at, node_at),
                                    now,
                                );
                                let (all, off) = ((false, nowhere), off.as_ref());
                                let (words, step) =
                                    sought(&key, select, &self.kinds, all, unfit, off);
                                Err((refusal(NONE_SELECTED, words), step))
                            } else {
                                let far = (true, false);
                                let (words, step) =
                                    sought(&key, select, &self.kinds, far, None, None);
                                Err((refusal("out-of-reach", words), step))
                            }
                        });
                if let Err((e, step)) = named
                    && first.is_none()
                {
                    next = step;
                    // #9480: `walk to it` says where as a fact too, the words as they were: by the thing the asker named,
                    // never what was sought in it. A thing under way, or in somebody's hand, is not walked to.
                    if e.name == "out-of-reach"
                        && !in_anothers_hand(tree, bodies.as_deref(), *node, body)
                        && under_way(tree, bodies.as_deref().map(|b| &b.slots), *node, now)
                            .is_none()
                    {
                        let stand = self.with(tree, bodies.as_deref_mut(), (tick, now), |_, w| {
                            w.reach.form_stand(body, *node)
                        });
                        place = stand.map(|stand| {
                            Box::new(replica::effects::Place {
                                stand,
                                about: Some(*node),
                                bare: e.detail.clone(),
                            })
                        });
                    }
                    first = Some(e);
                }
                continue;
            }
            // #8809: a place the caller named, asked again now that the selectors have chosen the things, still before
            // any walk: a thing a selector picked is judged as one the caller named ([`named_refused`]). Its other
            // refusals were asked above. A place of the asked thing is asked by its name.
            if bodies.is_some()
                && let Some(f) = entry.get("forms").and_then(|f| f.get(form))
                && let Some(e) = all.iter().find_map(|(key, a)| {
                    let (on, s) = match a {
                        skills::form_runner::Arg::Slot(on, s) => (*on, *s),
                        skills::form_runner::Arg::Name(n) => {
                            let names = entry.get("slots").and_then(Json::obj)?;
                            let i = names.iter().position(|(m, _)| m == n)?;
                            (*node, u64::try_from(i).ok()? + 1)
                        }
                        _ => return None,
                    };
                    let thing = put_there(f, key, *node, &all)?;
                    let rules = self.forms.rules();
                    named_refused(tree, &self.kinds, rules, asks, key, thing, on, s)
                })
            {
                first.get_or_insert(e);
                continue;
            }
            // A thing's place the caller left out, which the form selects from this thing's free slots (a stand of a
            // rack, #7196), is the free one its selector ranks from the body; none free is refused by name, as a
            // body's seat is. After the things are chosen: a missing bicycle is told before its stand.
            let mut no_place = None;
            if let Some(f) = entry.get("forms").and_then(|f| f.get(form)) {
                for (key, take) in f.get("takes").and_then(Json::obj).unwrap_or(&[]) {
                    if all.contains_key(key)
                        || !selects_thing_slot(take)
                        || selects_body_slot(f, key)
                    {
                        continue;
                    }
                    let anchor = slot_anchor(tree, take, *node, (body_at, node_at));
                    let thing = put_there(f, key, *node, &all);
                    let around = thing.and_then(|t| Around::thing(tree, self.forms.rules(), t));
                    let refuses = |s: u64| refused_there(around.as_ref(), asks, *node, s);
                    // The first place the put is sure from (#8799); with none, the first there is: told below.
                    let needs = if walks_to(f, key) {
                        put_needs(tree, &self.closed, f, key, (*node, Some(*node)), body, &all)
                    } else {
                        Vec::new()
                    };
                    let too_far = |s: u64| {
                        let ends = || {
                            let (name, _, p) = stand_of(entry, s)?;
                            let stand = carried_mm(tree, *node, p, now)?;
                            let mut with = all.clone();
                            with.insert(
                                key.clone(),
                                skills::form_runner::Arg::Name(name.to_owned()),
                            );
                            let own = (*node, entry);
                            let world = (tree, self.forms.rules());
                            let from = walked_to(world, &self.kinds, own, form, &with, build)
                                .and_then(|(_, at)| carried_when(tree, Some(*node), at, Some(now)))
                                .unwrap_or(stand);
                            Some((stand, from))
                        };
                        !needs.is_empty()
                            && ends().is_some_and(|ends| {
                                put_from(tree, &self.kinds, &needs, ends, (here, now), more)
                                    .is_err()
                            })
                    };
                    let pick = |refuses: &dyn Fn(u64) -> Option<Shut>| {
                        free_place_of(tree, *node, entry, take, (anchor, now), refuses)
                    };
                    let mut found = if needs.is_empty() {
                        pick(&refuses)
                    } else {
                        pick(&|s| refuses(s).or_else(|| too_far(s).then_some(Shut::Unfit)))
                    };
                    if !needs.is_empty() && found.is_err() {
                        found = pick(&refuses);
                    }
                    match found {
                        Ok(name) => {
                            all.insert(key.clone(), skills::form_runner::Arg::Name(name));
                            picked = true;
                        }
                        Err(no) => {
                            // None of them takes it, free or not: waiting for one to be free would not help.
                            let unfit = thing.filter(|_| no.unfit && !no.taken);
                            // One of them is free but for something loose there: said, with what it is.
                            let blocked = thing.zip(no.blocked).and_then(|(t, s)| {
                                let rules = self.forms.rules();
                                named_refused(tree, &self.kinds, rules, asks, key, t, *node, s)
                            });
                            no_place = Some((key.clone(), unfit, blocked));
                            break;
                        }
                    }
                }
            }
            // A thing so chosen that the form puts into a place of its own, with no take of it first (a bicycle
            // wheeled into a rack's stand, #7196 review), is one the body holds, or one within reach of where the put
            // is made ([`put_point`]: the place's stand point, else its own; the act's thing when the place is not
            // known): the body walks there alone, so one further off is refused `out-of-reach` by its name before any
            // walk, never moved to the place from afar. Told before a place none free: the bicycle first. One the caller
            // named is measured so too when the form walks to the place it goes into (#8799): not one the form needs in
            // the hand, which is refused as not held however far it is, and not for a place kept from the Soul in a closed
            // container, which the refusal would tell the nearness of.
            if let Some(f) = entry
                .get("forms")
                .and_then(|f| f.get(form))
                .filter(|_| !hidden_from(tree, &self.closed, *node, body))
            {
                for (key, _) in f.get("takes").and_then(Json::obj).unwrap_or(&[]) {
                    if let Some(skills::form_runner::Arg::Node(t)) = all.get(key)
                        && !selected.iter().any(|(_, c)| c == t)
                        && let Some(into) = put_into(f, key)
                        && matches!(all.get(into), Some(skills::form_runner::Arg::Name(_)))
                        && walks_to(f, into)
                        && !needs_in_hand(f, key)
                        && put_needs(
                            tree,
                            &self.closed,
                            f,
                            into,
                            (*node, Some(*node)),
                            body,
                            &all,
                        )
                        .contains(t)
                    {
                        selected.push((key.clone(), *t));
                    }
                }
            }
            // #9075: no body is walked toward a thing under way (#3603). An act that walks to a thing, or puts into a
            // place, riding one under way now (a can in a punt on its loop, a berth on a moving float, a place
            // `other_place` chose or the caller named on such a thing) is refused as away; one at rest at a stop, even
            // away from its home, is reached where it is. Not for a body riding the same thing, nor a hand step made
            // where the body stands, which walks nowhere.
            let slots = bodies.as_deref().map(|b| &b.slots);
            let riding = |carrier: Id| {
                let up = |id: &Id| tree.node(tree.handle(*id)?)?.parent();
                std::iter::successors(Some(body), up).any(|id| id == carrier)
            };
            let mut toward: Vec<Id> = Vec::new();
            if let Some(f) = entry.get("forms").and_then(|f| f.get(form)) {
                for e in f.get("effects").and_then(Json::arr).unwrap_or(&[]) {
                    if e.get("change").and_then(Json::str) != Some("reparent") {
                        continue;
                    }
                    match e.get("into") {
                        Some(Json::Str(into))
                            if !matches!(into.as_str(), "actor_hand" | "here") =>
                        {
                            toward.push(*node);
                        }
                        Some(into) => {
                            match into.get("arg").and_then(Json::str).and_then(|k| all.get(k)) {
                                Some(skills::form_runner::Arg::Slot(on, _)) => toward.push(*on),
                                Some(skills::form_runner::Arg::Name(_)) => toward.push(*node),
                                _ => {}
                            }
                        }
                        None => {}
                    }
                }
            }
            // The walks as the run binds them: a move at a thing argument approached at that thing (#6980), and each
            // stage of a long form (F11).
            let (resolved, argument) = sim::reach::targets(entry, form, &all)
                .map_or_else(|_| (entry.clone(), None), |(e, t)| (e, t));
            let mut lists = match sim::forms::bind_stages_with(&resolved, form, &all) {
                Ok(Some(stages)) => stages.list.into_iter().map(|s| s.steps).collect(),
                _ => skills::form_runner::bind_with(&resolved, form, &all)
                    .map(|s| vec![s])
                    .unwrap_or_default(),
            };
            for steps in &mut lists {
                if let Some(t) = argument {
                    sim::reach::approach_argument(steps, t);
                }
                for s in steps.iter() {
                    if let skills::form_runner::Step::WalkTo { on, .. } = s {
                        toward.push(on.unwrap_or(*node));
                    }
                }
            }
            if first.is_none()
                && let Some(carrier) = toward
                    .iter()
                    .find_map(|t| under_way(tree, slots, *t, now).filter(|c| !riding(*c)))
            {
                let from = body_measured(tree, body, body_at);
                let e = under_way_refusal(bodies.as_deref(), carrier, now, from);
                (first, next) = (Some(e.refusal), e.next);
                continue;
            }
            let far_off = entry.get("forms").and_then(|f| f.get(form)).and_then(|f| {
                selected.iter().find_map(|(key, t)| {
                    let n = tree.handle(*t).and_then(|h| tree.node(h));
                    let put_at = put_point(entry, f, key, &all)
                        .and_then(|p| {
                            let micro = |v: i64| v.checked_mul(1000);
                            let local = Vec3::new(micro(p[0])?, micro(p[1])?, micro(p[2])?);
                            carried_when(tree, Some(*node), local, Some(now))
                        })
                        .or_else(|| node_where(tree, &self.kinds, *node, now));
                    if !puts_in_place(f, key) || n.as_ref().and_then(|n| n.parent()) == Some(body) {
                        return None;
                    }
                    // The stand point the place names (`stand`), by its name in the entry.
                    let stand = put_slot(f, key, &all)
                        .and_then(|s| entry.get("slots")?.get(s)?.get("stand")?.str())
                        .and_then(Name::new);
                    // None: the thing or the place has no known point, so there is nothing to measure.
                    let Some((e, (from, at))) = n
                        .and_then(|n| entry_in(&self.kinds, tree, &n))
                        .zip(put_at.zip(node_where(tree, &self.kinds, *t, now)))
                    else {
                        return Some((key.clone(), *t, None, stand, put_at));
                    };
                    let measured = reach_measured(&e, from, at, more);
                    if measured.0 > measured.1 {
                        return Some((key.clone(), *t, Some(measured), stand, put_at));
                    }
                    // Within reach of the place's stand point; and of where the walk ends, when the form walks to the
                    // place (#8799): it goes to the stand point that reaches the place, and ends on it, or as much nearer
                    // the thing as the put needs.
                    if !put_into(f, key).is_some_and(|into| walks_to(f, into)) {
                        return None;
                    }
                    let world = (tree, self.forms.rules());
                    let (point, walked) =
                        walked_to(world, &self.kinds, (*node, entry), form, &all, build)?;
                    let walked = carried_when(tree, Some(*node), walked, Some(now))?;
                    match put_reach(&e, walked, at, here, more) {
                        PutReach::Usual => None,
                        PutReach::At(end) => {
                            (on_spot, own_end) = (true, Some(end));
                            None
                        }
                        PutReach::Not(gap, reach) => {
                            let measured = Some((gap, reach));
                            Some((key.clone(), *t, measured, Some(point), Some(walked)))
                        }
                    }
                })
            });
            if let Some((key, thing, measured, stand, put_at)) = far_off {
                // An earlier refusal is the one answered: no stand point is searched for (#8744).
                if first.is_some() {
                    continue;
                }
                // #9075: a thing on a course of its own away from its stop (a punt rowed out) is told so, and when it is
                // back, as below: not a stand point on it to walk to.
                if let Some(Err(e)) = bodies.as_deref().map(|b| b.slots.boardable(*node, now)) {
                    (first, next) = (Some(e.refusal), e.next);
                    continue;
                }
                // Asked of a thing in a closed container that keeps it from the Soul, neither how far its place is from
                // the thing nor where one stands at it is told (#8799).
                let hidden = |id: Id| hidden_from(tree, &self.closed, id, body);
                let words = match measured {
                    None => key,
                    Some(_) if hidden(*node) || hidden(thing) => key,
                    Some(_) if in_anothers_hand(tree, bodies.as_deref(), thing, body) => {
                        held_too_far_to_put(&key, thing)
                    }
                    Some(measured) => {
                        let place = stand.map_or(Err(None), |p| {
                            self.with(tree, bodies.as_deref_mut(), (tick, now), |_, w| {
                                w.reach.put_stand(body, *node, &p, put_at)
                            })
                        });
                        too_far_to_put(&key, thing, measured, place)
                    }
                };
                first = Some(refusal("out-of-reach", words));
                continue;
            }
            if let Some((key, unfit, blocked)) = no_place {
                first.get_or_insert(match (blocked, unfit) {
                    (Some(blocked), _) => blocked,
                    (None, Some(thing)) => none_takes_refusal(&key, thing, *node),
                    (None, None) => none_free_refusal(&key),
                });
                continue;
            }
            if first.is_none() {
                bound.clone_from(&all);
            }
            let incompatible = entry
                .get("forms")
                .and_then(|f| f.get(form))
                .and_then(|f| f.get("takes"))
                .and_then(Json::obj)
                .unwrap_or(&[])
                .iter()
                .find_map(|(key, take)| {
                    let fits = match take.get("type").and_then(Json::str) {
                        Some("part") => all
                            .get(key)
                            .map(|a| matches!(a, skills::form_runner::Arg::Name(_))),
                        Some("text") => all
                            .get(key)
                            .map(|a| matches!(a, skills::form_runner::Arg::Text(_))),
                        _ => return None,
                    };
                    match fits {
                        Some(true) => None,
                        Some(false) => Some(refusal("arg-type", key)),
                        None => Some(refusal("arg-missing", key)),
                    }
                });
            if let Some(e) = incompatible {
                first.get_or_insert(e);
                continue;
            }
            // A thing on a course away from its stop (a punt out on the water, #3603) is refused before any walk to it, and
            // so is one that goes from stop to stop and would have left before the asker is there (#10182).
            // Not a vehicle's own steer (#11276): who steers sits in it, and is walked nowhere.
            let from = body_measured(tree, body, body_at);
            let boarded = bodies
                .as_deref()
                .filter(|_| steers_to(entry, form).is_none());
            let boards = boarded.map(|b| match from {
                Some(from) => {
                    let walk = b.paces().walk();
                    b.slots.boardable_from(*node, now, from, walk)
                }
                None => b.slots.boardable(*node, now),
            });
            if let Some(Err(e)) = boards {
                if first.is_none() {
                    next = e.next;
                }
                first.get_or_insert(e.refusal);
                continue;
            }
            // A form that sits in a ride's seat that moves with its cabin (N14) is refused before any walk while no cabin
            // stands at its stop, saying when the next is back; but not where its own comes while it walks there, or soon
            // after (#11813).
            let own = || {
                let f = entry.get("forms")?.get(form)?;
                let names = entry.get("slots")?.obj()?;
                (f.get("takes")?.obj()?.iter()).find_map(|(key, _)| match all.get(key) {
                    Some(skills::form_runner::Arg::Name(n)) if selects_body_slot(f, key) => {
                        let k = names.iter().position(|(m, _)| m == n)?;
                        u64::try_from(k + 1).ok()
                    }
                    _ => None,
                })
            };
            let comes = |b: &Bodies| {
                let (c, pace) = (&b.runner.controller, b.paces().walk());
                own().is_some_and(|s| b.slots.cabin_in_time(c, body, (*node, s), pace, now))
            };
            let sits = entry
                .get("forms")
                .and_then(|f| f.get(form))
                .and_then(|f| f.get("steps"))
                .and_then(Json::arr)
                .unwrap_or(&[])
                .iter()
                .any(|s| matches!(s.get("step").and_then(Json::str), Some("sit" | "lie")));
            if sits
                && let Some(Err(e)) = bodies.as_deref().filter(|b| !comes(b)).map(|b| {
                    let taken = |s| self.forms.seat_taken(&b.slots, *node, s, body);
                    let stands = b.stands_by(body, *node);
                    b.slots
                        .boardable_seat_unless(*node, stands, now, Some(body), &taken)
                })
            {
                if first.is_none() {
                    next = e.next;
                }
                first.get_or_insert(e.refusal);
                continue;
            }
            // The same complete arguments reach target resolution, step binding and effects.
            let (entry, thing) = match targets(entry, form, &all) {
                Ok(t) => t,
                Err(e) => {
                    first.get_or_insert(e);
                    continue;
                }
            };
            // Who may, then every need of the form, decided by the world on its own state (#3888): an act whose
            // intent the forms already hold is its run or its receipt, never checked again.
            let mut permitted = false;
            if !self.forms.known(intent.id) {
                let audiences = BTreeMap::<Id, BTreeSet<Id>>::new();
                // The binder's refusals and who may's come first, from the run's own path below: a form the binder or who
                // may refuses is left to it, so its refusal is the same as before.
                let bound = match sim::forms::bind_stages_with(&entry, form, &all) {
                    Ok(Some(_)) => true,
                    Ok(None) => skills::form_runner::bind_with(&entry, form, &all)
                        .and_then(|_| skills::form_runner::bind_effects_args(&entry, form, &all))
                        .is_ok(),
                    Err(_) => false,
                } || crate::needs::place_not_listed(&entry, form, &all);
                permitted = bound
                    && self
                        .forms
                        .may_or_linking(tree, &audiences, &|_| None, body, *node, &entry, form)
                        .is_ok();
                if permitted
                    && let Err(e) = crate::needs::check(
                        tree,
                        bodies.as_deref(),
                        Entries::of(&self.kinds, &self.closed),
                        &self.forms.out,
                        body,
                        *node,
                        &entry,
                        form,
                        &all,
                        now,
                    )
                    .and_then(|()| {
                        crate::needs::hand_reach(
                            tree,
                            &entry,
                            form,
                            &all,
                            body,
                            (body_at, node_at),
                            *node,
                            (more, away_back(tree, bodies.as_deref(), *node, now)),
                        )
                    })
                    .and_then(|()| {
                        // A thing the asker names is held to what the world's own pick is, before anything is done.
                        let entries = Entries::of(&self.kinds, &self.closed);
                        let world = (tree, entries, &self.forms.out[..]);
                        let at = (body_at, node_at);
                        // (what a Soul may see is asked of what that Soul names)
                        let none = BTreeMap::new();
                        let asked = AskedAt::Start(if by_soul { &args.things } else { &none });
                        named_right(world, &entry, form, &all, (*node, body), at, asked, now)
                            .map_err(Told::from)
                    })
                    .and_then(|()| {
                        // #8375: a put or a take at a place of the thing's slot that no point a body works from there
                        // brings within an arm of its shoulder is refused `place-out-of-reach`, before any walk.
                        let build = bodies
                            .as_deref()
                            .and_then(|b| b.runner.controller.build(body))
                            .unwrap_or(sim::slots::STANDARD_BUILD);
                        match skills::form_runner::bind_effects_args(&entry, form, &all) {
                            Ok(effects) => {
                                let held = held_grips(&self.kinds, tree, &effects);
                                sim::slots::hand_places::check_hand_places(
                                    (tree, self.forms.rules()),
                                    *node,
                                    &entry,
                                    &effects,
                                    &|t| held.get(&t).cloned().unwrap_or_default(),
                                    build,
                                )
                                .map_err(Told::from)
                            }
                            Err(_) => Ok(()),
                        }
                    })
                {
                    if first.is_none() {
                        (next, said) = (e.next, e.said);
                    }
                    first.get_or_insert(e.refusal);
                    continue;
                }
            }
            // #7365: a form whose walk point no body reaches, as the start worked it out and its clients read it, is
            // refused by that reason's name before any walk, never `souls:no-way` after one, while the thing is where
            // it was judged.
            // The fact is judged for a standard body: a body of another class is left to its own walk, unless the
            // listing is proved for every class (#7681: read off the place-classes fact).
            let standard = bodies
                .as_deref()
                .and_then(|b| b.runner.controller.build(body))
                .is_none_or(|b| b.size == replica::kinds::sizes::Size::Standard);
            if (standard || self.no_reach.all_classes(*node, form))
                && !self.forms.known(intent.id)
                && let Some(e) = self.no_reach.refusal(tree, *node, form)
            {
                // #9046: a listing proved for every class whose thing's place classes are being judged again (its
                // ground changed since) may be stale: said so by name, never refused on it.
                let e = match self.no_reach.all_classes(*node, form)
                    && self.places_out.judging(*node)
                {
                    true => Refusal {
                        name: sim::slots::PLACE_JUDGING,
                        detail: format!(
                            "{form} walks to a place of {}: which bodies can stand to take it is being worked out \
                             again; next: ask again in a moment",
                            crate::no_reach::id_text(*node)
                        ),
                    },
                    false => e,
                };
                first.get_or_insert(e);
                continue;
            }
            // #11276: the form its kind's vehicle names as its steer drives it. It has no run of its own: who may and
            // what it needs are asked above, and the rest is the engine's steer, whose answer is this act's.
            if permitted && let Some(key) = steers_to(&entry, form) {
                // #11936: one that names no place, on level ground: the engine searches where it can go and refuses it so.
                if !args.things.contains_key(key) && crate::engine::driven::drives(&entry) {
                    let said = (form.to_owned(), key.to_owned());
                    self.steers
                        .insert(intent.id, (*node, BTreeMap::new(), Some(said)));
                    return Ok(Asked::Applied(sim::forms::Receipt {
                        intent: intent.id,
                        entries: Vec::new(),
                    }));
                }
                let at = match args.things.get(key) {
                    // #11936: with where it can go, for a thing steered on water.
                    None => match self.steer_where(tree, body, (*node, &entry), (form, key), now) {
                        Some(told) => {
                            if first.is_none() {
                                next = told.next;
                            }
                            Err(told.refusal)
                        }
                        None => Err(refusal(
                            "steer-needs-a-point",
                            format!("{key}: the thing to steer to; next: name it"),
                        )),
                    },
                    Some(t) => {
                        let pose = (bodies.as_deref())
                            .and_then(|b| b.runner.controller.body(*t))
                            .map(|b| b.pose);
                        steer_point(tree, &self.kinds, (*node, &entry), (*t, pose.as_ref()), now)
                            .ok_or_else(|| refusal("thing-missing", gone_words(*t)))
                    }
                };
                match at {
                    Ok(params) => {
                        self.steers.insert(intent.id, (*node, params, None));
                        return Ok(Asked::Applied(sim::forms::Receipt {
                            intent: intent.id,
                            entries: Vec::new(),
                        }));
                    }
                    Err(e) => {
                        first.get_or_insert(e);
                        continue;
                    }
                }
            }
            // A form's code hatch (F8, #3713) checks the act before any walk, and its answered fields are written
            // with the form's effects, in place of the form's own sets of those fields.
            let hatched = match self.hatch_sets(tree, *node, &entry, form, &all) {
                Ok(h) => h,
                Err(e) => {
                    first.get_or_insert(e);
                    continue;
                }
            };
            // #9940: what the act's effects would be refused for as they land, whatever changes on the way, is told now.
            let ahead = bodies.as_deref().filter(|_| permitted).and_then(|b| {
                self.refused_ahead(
                    tree,
                    b,
                    (body, *node),
                    (&entry, form, &all),
                    hatched.as_deref(),
                    &intent,
                    now,
                )
            });
            // #11753: one whose wish is true already is done below, where nobody is told a state they may not read.
            let (needless, ahead) = match ahead {
                Some(e) if e.refusal.name == sim::forms::amounts::NOTHING_NEEDED => {
                    let open = !self.moves_kept(tree, *node, &entry, form, &all);
                    (open.then_some(e.refusal.detail), None)
                }
                e => (None, e),
            };
            if let Some(e) = ahead {
                if first.is_none() {
                    next = e.next;
                }
                first.get_or_insert(e.refusal);
                continue;
            }
            // #11558: the world's own rule, once the core has nothing against it.
            if permitted
                && by_soul
                && let Some(e) = self.ruled_out(
                    tree,
                    bodies.as_deref(),
                    (body, *node),
                    (&entry, form, &all),
                    now,
                )
            {
                if first.is_none() {
                    (next, said) = (e.next, e.said);
                }
                first.get_or_insert(e.refusal);
                continue;
            }
            // Done where it stands, with nothing written: no walk, no move, and its end says why.
            if let Some(words) = needless {
                self.needless.insert(intent.id, words);
                return Ok(Asked::Applied(sim::forms::Receipt {
                    intent: intent.id,
                    entries: Vec::new(),
                }));
            }
            let was = match thing {
                Some(t) => self.toward.insert(body, t),
                None => self.toward.remove(&body),
            };
            // A move made toward its thing argument (`bow_to toward=<Soul>`, `point toward=`) is made facing it: the
            // body turns to it first, as a walk's end turns it (trial of 25 Nov: a bow to a Soul faced away from it). Only
            // a new act turns it: one the forms hold already is its run or its receipt.
            if let (Some(t), Some(b)) = (thing, bodies.as_deref_mut())
                && !self.forms.known(intent.id)
                && moves_toward(&entry, form)
            {
                b.face_to(tree, body, t);
            }
            // F3's reservation is a link from the body: until bodies are nodes of the tree, a form reserves nothing.
            if tree.handle(body).is_none() {
                self.forms.shared(*node);
            }
            let audiences = BTreeMap::<Id, BTreeSet<Id>>::new();
            // #8567: the grips of what the form puts or takes, read here, where the kinds are.
            let held = skills::form_runner::bind_effects_args(&entry, form, &all)
                .map(|effects| held_grips(&self.kinds, tree, &effects))
                .unwrap_or_default();
            if let Some((key, on, name, needs)) = to_spot {
                let at = self.with(tree, bodies.as_deref_mut(), (tick, now), |_, w| {
                    w.reach.spot_beside(body, on, &needs)
                });
                on_spot = at.is_some();
                to_stand = at.map(|at| (key, on, name, at));
            }
            // #11543: a rule of the world's own says how fast this Soul goes to the thing, asked as its act starts.
            let limits = match bodies.as_deref_mut() {
                Some(b) if by_soul && b.pace_rule.is_some() => {
                    let act = (intent.id, body);
                    if !self.forms.known(intent.id) {
                        b.ask_pace(tree, act, None, now);
                    }
                    limits_at(b.pace(act, None))
                }
                b => limits(b.as_deref()),
            };
            let r = self.with(tree, bodies.as_deref_mut(), (tick, now), |forms, w| {
                if !picked && hatched.is_none() && all.is_empty() {
                    return forms.commit(
                        w,
                        &audiences,
                        &|_| None,
                        body,
                        *node,
                        &entry,
                        form,
                        intent,
                        limits,
                        now,
                    );
                }
                // #11112: an act with stages has no steps or effects of its own to bind below: its stages are bound with
                // its arguments, and run.
                if hatched.is_none() && sim::forms::staged(&entry, form) {
                    return forms.commit_with(
                        w,
                        &audiences,
                        &|_| None,
                        body,
                        *node,
                        &entry,
                        form,
                        &all,
                        thing,
                        &|t| held.get(&t).cloned().unwrap_or_default(),
                        intent,
                        Limits { on_spot, ..limits },
                        now,
                    );
                }
                // Thing, slot and value arguments (F4, C12, C24, C25): bound here, as `Forms::commit` binds none yet.
                let mut steps = skills::form_runner::bind_with(&entry, form, &all)?;
                // An approach to a move at the thing argument walks to that thing (#6980).
                if let Some(t) = thing {
                    sim::reach::approach_argument(&mut steps, t);
                }
                sim::forms::Forms::to_role_place(w, body, *node, &entry, form, &mut steps);
                if let Some((key, thing, stand, from)) = &to_stand {
                    for s in &mut steps {
                        if let skills::form_runner::Step::WalkTo {
                            point,
                            at,
                            on: Some(on),
                            approach: false,
                            ..
                        } = s
                            && *on == *thing
                            && point.as_str() == key
                        {
                            (*point, *at) = (stand.clone(), *from);
                        }
                    }
                }
                let mut effects = skills::form_runner::bind_effects_args(&entry, form, &all)?;
                // #8375: a put or take walks to the stand point that reaches its place, the one the check above found.
                let build = w
                    .controller
                    .build(body)
                    .unwrap_or(sim::slots::STANDARD_BUILD);
                let grips = |t: Id| held.get(&t).cloned().unwrap_or_default();
                sim::slots::hand_places::aim_walk(
                    (w.tree, forms.rules()),
                    *node,
                    &entry,
                    &effects,
                    &grips,
                    build,
                    &mut steps,
                )?;
                if let Some(end) = own_end.and_then(|p| into_frame(w.tree, *node, p, now))
                    && let Some((_, at)) = own_walk(&mut steps)
                {
                    *at = end;
                }
                if let Some(sets) = hatched {
                    answer_by(&mut effects, sets);
                }
                forms.may_or_linking(w.tree, &audiences, &|_| None, body, *node, &entry, form)?;
                // A slot of another thing is checked as `Forms::commit` checks it (E14): no body, nothing private
                // to another, a slot its kind declares or a seat the world holds.
                forms.other_slots(w, body, &entry, form, &all)?;
                let act = sim::forms::touch::Act {
                    node: *node,
                    entry: &entry,
                    form,
                    args: &all,
                };
                forms.note(w.tree, (intent.id, body), &act, Some((&steps, &effects)));
                forms.start(
                    w,
                    body,
                    *node,
                    intent,
                    steps,
                    effects,
                    Limits { on_spot, ..limits },
                    now,
                )
            });
            match r {
                Ok(a) => {
                    if let Asked::Started(run) | Asked::Running(run) = a {
                        self.runs.insert(run, intent.id);
                    }
                    if let Asked::Started(run) = a {
                        self.forms.named(run, named);
                        let told = everyones(&mut self.everyones, &self.kinds, tree, *node, &entry)
                            .then(|| ToldAct::of(&entry, form, *node, &all))
                            .flatten()
                            .filter(|t| t.open(tree, &self.closed));
                        match told {
                            Some(t) => self.told.insert(intent.id, t),
                            None => self.told.remove(&intent.id),
                        };
                        self.sources.remove(&intent.id);
                        if moves_amounts(&entry, form) {
                            let of = (*node, form.to_owned(), all.clone());
                            self.sources.insert(intent.id, of);
                        }
                        match evenly {
                            Some(place) => self.evenly.insert(intent.id, place),
                            None => self.evenly.remove(&intent.id),
                        };
                        match bodies.as_deref().and_then(|b| walk_driver(b, body)) {
                            Some(d) => self.beside.insert(body, d),
                            None => self.beside.remove(&body),
                        };
                    }
                    if let Asked::Started(_) = a {
                        let about = about_links(&entry, form, *node, body);
                        if !about.is_empty() {
                            // A refused form must leave every previously held type tracked.
                            self.about.retain(|a| {
                                (a.body, a.node) != (body, *node)
                                    || !about.iter().any(|new| a.ty == new.ty)
                            });
                            self.about.extend(about);
                            self.away_stood.remove(&body);
                        }
                    }
                    if let Asked::Started(_) = a
                        && let Some(mut t) = tie_of(&entry, form, &all, *node, soul)
                    {
                        // Its ties to this thing from this seat are one (#11308): a second role there joins the first,
                        // and one displaced since is its own again.
                        let mut joins = |old: &Tie| {
                            let one = (old.node, old.on, old.slot) == (t.node, t.on, t.slot);
                            if one && old.seated {
                                t.links.extend(old.links.iter().cloned());
                                t.links.sort();
                                t.links.dedup();
                            }
                            one
                        };
                        self.displaced
                            .retain(|(who, old)| *who != body || !joins(old));
                        let older = self.ties.remove(&body).filter(|old| !joins(old));
                        self.ties.insert(body, t);
                        // A tie of another thing whose seat the body still holds ends when it leaves that seat.
                        if let Some(old) = older
                            && old.node != *node
                            && old.seated
                        {
                            self.displaced.push((body, old));
                        }
                        self.away_stood.remove(&body);
                    }
                    return Ok(a);
                }
                Err(e) => {
                    // A refused act leaves the body's run as it was.
                    match was {
                        Some(t) => self.toward.insert(body, t),
                        None => self.toward.remove(&body),
                    };
                    first.get_or_insert(e);
                }
            }
        }
        let told = Told {
            refusal: first.unwrap_or_else(|| refusal("no_candidate", "")),
            place,
            next,
            said,
        };
        let entry = asked.filter(|_| by_soul).and_then(|(node, form)| {
            let n = tree.node(tree.handle(*node)?)?;
            Some((*node, form, entry_in(&self.kinds, tree, &n)?))
        });
        let Some((node, form, entry)) = entry else {
            return Err(told);
        };
        let act = ways::Act {
            body,
            node,
            entry: &entry,
            form,
            args: &bound,
        };
        let on = ways::On {
            tree,
            bodies: bodies.as_deref(),
            near: &near,
            now,
            out: &Default::default(),
            asked: &Default::default(),
            deep: 0,
        };
        Err(self.with_a_way(on, act, told))
    }

    /// #9990: what the act form `form` of `node` left out, for a put that names a place, refused before a start: what
    /// each takes and an example, and what stands in the way, if anything does.
    pub(crate) fn put_left_out(
        &self,
        tree: &Tree,
        bodies: Option<&Bodies>,
        (body, node, form): (Id, Id, &str),
        args: &Args,
        now: Micros,
    ) -> Told {
        let missing = |detail: String| Told::from(refusal("arg-missing", detail));
        let entry = (tree.handle(node))
            .and_then(|h| tree.node(h))
            .and_then(|n| entry_in(&self.kinds, tree, &n));
        let Some(entry) = entry else {
            return missing(String::new());
        };
        let mut given = args.values.clone();
        let things = args.things.iter();
        given.extend(things.map(|(k, id)| (k.clone(), skills::form_runner::Arg::Node(*id))));
        let act = ways::Act {
            body,
            node,
            entry: &entry,
            form,
            args: &given,
        };
        // What is near is read once for a batch, as a start reads it.
        let near = self.here.clone().unwrap_or_default();
        let on = ways::On {
            tree,
            bodies,
            near: &near,
            now,
            out: &Default::default(),
            asked: &Default::default(),
            deep: 0,
        };
        self.with_a_way(on, act, missing(String::new()))
    }
}
