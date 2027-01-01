//! A form's effects handed to the log, and what is told of it.

use super::*;

impl Forms {
    /// A Soul's act on `node`, at commit: form `form` of the thing's kind `entry` (a `souls-entry/1` entry) is bound,
    /// who may is checked on the tree as it stands ([`may`], with `audiences` the members of each audience and `names`
    /// the directory's names), and the run starts ([`Forms::start`]). A resend of an intent already accepted is not
    /// checked again. Refused: the binder's refusals, `not-permitted` naming who may, and [`Forms::start`]'s.
    #[allow(clippy::too_many_arguments)]
    pub fn commit<G: Geometry, R: Reach>(
        &mut self,
        w: &mut World<'_, G, R>,
        audiences: &BTreeMap<Id, BTreeSet<Id>>,
        names: &dyn Fn(Id) -> Option<String>,
        body: Id,
        node: Id,
        entry: &replica::rules::json::Value,
        form: &str,
        intent: Intent,
        limits: Limits,
        now: Micros,
    ) -> Result<Asked, Refusal> {
        let args = form_runner::Args::new();
        // No argument binds no thing to put or take: no grips to read.
        self.commit_with(
            w,
            audiences,
            names,
            body,
            node,
            entry,
            form,
            &args,
            None,
            &|_| Vec::new(),
            intent,
            limits,
            now,
        )
    }

    /// [`Forms::commit`] with the act's arguments `args` (F14, #3384), bound into the form's steps and effects
    /// ([`form_runner::bind_with`], [`form_runner::bind_effects_args`]). Refused as [`Forms::commit`] is, and
    /// `arg-missing` for an argument the form uses and the act does not give. `toward` is the thing argument a move is
    /// at or toward, as [`crate::reach::targets`] returns it: the approach to that move walks to it (#6980). `grips`
    /// are the grips of the things it puts or takes, read where their kinds are (#8567,
    /// [`crate::slots::hand_places::Grips`]).
    #[allow(clippy::too_many_arguments)]
    pub fn commit_with<G: Geometry, R: Reach>(
        &mut self,
        w: &mut World<'_, G, R>,
        audiences: &BTreeMap<Id, BTreeSet<Id>>,
        names: &dyn Fn(Id) -> Option<String>,
        body: Id,
        node: Id,
        entry: &replica::rules::json::Value,
        form: &str,
        args: &form_runner::Args,
        toward: Option<Id>,
        grips: crate::slots::hand_places::Grips<'_>,
        intent: Intent,
        limits: Limits,
        now: Micros,
    ) -> Result<Asked, Refusal> {
        // A long form (F11) binds as its stages; any other as its steps and effects.
        let bound = match bind_stages_with(entry, form, args)? {
            Some(mut stages) => {
                if let Some(t) = toward {
                    for stage in &mut stages.list {
                        crate::reach::approach_argument(&mut stage.steps, t);
                    }
                }
                Err(stages)
            }
            None => {
                let mut steps = form_runner::bind_with(entry, form, args)?;
                if let Some(t) = toward {
                    crate::reach::approach_argument(&mut steps, t);
                }
                Self::to_role_place(w, body, node, entry, form, &mut steps);
                let effects = form_runner::bind_effects_args(entry, form, args)?;
                // #8375: a put or take walks to the stand point that reaches its place.
                let build = w
                    .controller
                    .build(body)
                    .unwrap_or(crate::slots::STANDARD_BUILD);
                crate::slots::hand_places::aim_walk(
                    (w.tree, self.rules()),
                    node,
                    entry,
                    &effects,
                    grips,
                    build,
                    &mut steps,
                )?;
                Ok((steps, effects))
            }
        };
        let known =
            self.by_intent.contains_key(&intent.id) || self.applied.contains_key(&intent.id);
        if !known {
            self.may_or_linking(w.tree, audiences, names, body, node, entry, form)?;
            other_slots(w, &self.slots_of, body, entry, form, args)?;
        }
        let act = touch::Act {
            node,
            entry,
            form,
            args,
        };
        let binding = bound.as_ref().ok();
        self.note(
            w.tree,
            (intent.id, body),
            &act,
            binding.map(|(s, e)| (&s[..], &e[..])),
        );
        match bound {
            Ok((steps, effects)) => self.start(w, body, node, intent, steps, effects, limits, now),
            Err(stages) => self.start_stages(w, body, node, intent, stages, limits, now),
        }
    }

    /// #7914: a role's join done from beyond the role's reach ([`form_runner::role_reach`]: a member who stays where it
    /// is, near the thing) first walks `body` to the thing ([`form_runner::to_role_place`]), as the act starts, so it is a member
    /// only once it is there; a body seated elsewhere rises first, as for any walk. A body within that reach, seated or
    /// standing, is not moved. Measured as a move measures its reach (`Reach::distance`, from the body where it stands
    /// or sits to the thing); unknown is not near.
    #[allow(clippy::too_many_arguments)]
    pub fn to_role_place<G: Geometry, R: Reach>(
        w: &World<'_, G, R>,
        body: Id,
        node: Id,
        entry: &replica::rules::json::Value,
        form: &str,
        steps: &mut Vec<Step>,
    ) {
        let Some(within) = form_runner::role_reach(entry, form) else {
            return;
        };
        let near = w
            .reach
            .distance(
                body,
                &replica::moves::Effector::Body,
                None,
                node,
                &name(form_runner::TO_THING),
            )
            .is_some_and(|d| d <= within);
        if near {
            return;
        }
        // A thing standing on another (a bottle on a table) is walked to by what it stands on, the thing on the floor
        // under it: a walk is planned on a floor, and from that thing's outline.
        let floors = w.places.as_ref().and_then(|p| {
            p.floors.for_build(
                w.controller
                    .build(body)
                    .unwrap_or(crate::slots::STANDARD_BUILD),
            )
        });
        let parent = |n: Id| w.tree.handle(n).and_then(|h| w.tree.node(h)?.parent());
        let mut on = node;
        while let (Some(f), Some(up)) = (floors, parent(on))
            && !f.contains_key(&up)
            && parent(up).is_some()
        {
            on = up;
        }
        form_runner::to_role_place(steps, (on != node).then_some(on));
    }

    /// Keeps what act `intent`'s entry says of it, before [`Forms::start`]: whether its form needs a thing in the
    /// actor's hand (#5608: a `hand` need that `holds` a kind, or `held_by_actor`; its run's moves use what that hand
    /// holds and are given no empty hand), and what it needs and changes of its thing (#9214, [`touch`]) and whether it
    /// is a leave (#9728), from its steps and effects as `bound` (none for a long form), and what its needs read of the
    /// thing on `tree`, which they were decided on. The run takes it as it opens; a start that does not open drops it.
    pub fn note(
        &mut self,
        tree: &Tree,
        (intent, body): (Id, Id),
        act: &touch::Act<'_>,
        bound: Option<(&[Step], &[form_runner::Effect])>,
    ) {
        let needs = act
            .entry
            .get("forms")
            .and_then(|f| f.get(act.form))
            .and_then(|f| f.get("needs"))
            .and_then(replica::rules::json::Value::arr)
            .unwrap_or(&[]);
        let uses_held =
            needs.iter().any(
                |n| match n.get("need").and_then(replica::rules::json::Value::str) {
                    Some("hand") => n.get("holds").is_some(),
                    Some("held_by_actor") => true,
                    _ => false,
                },
            );
        let is = |n: &replica::rules::json::Value, key: &str, to: &str| {
            n.get(key).and_then(replica::rules::json::Value::str) == Some(to)
        };
        let holds = needs
            .iter()
            .filter(|n| is(n, "need", "hand"))
            .filter_map(|n| n.get("holds").and_then(replica::rules::json::Value::str))
            .map(|k| plain(k).to_owned())
            .collect();
        // The thing a need names by an argument, or its own.
        let thing_of = |n: &replica::rules::json::Value| match n.get("thing") {
            None => Some(act.node),
            Some(t) => match act.args.get(t.get("arg")?.str()?)? {
                form_runner::Arg::Node(id) => Some(*id),
                _ => None,
            },
        };
        let held = needs
            .iter()
            .filter(|n| is(n, "need", "held_by_actor"))
            .filter_map(thing_of)
            .collect();
        let pushes = needs
            .iter()
            .filter(|n| is(n, "need", "moves") && is(n, "by", "push"))
            .filter_map(thing_of)
            .collect();
        let touch = bound.and_then(|(steps, effects)| touch::Touch::of(act, steps, effects));
        // #9211: with no need of its own thing either, an act that ties it is asked again as it lands.
        let again = bound.is_some_and(|(_, effects)| ties(effects))
            || touch.as_ref().is_some_and(touch::Touch::needs_state);
        let asked = again.then(|| (act.form.to_owned(), act.args.clone()));
        let seen = touch.as_ref().map(|t| t.seen(&judged(tree), act.node));
        let leave = bound.is_some_and(|(s, e)| amounts::lets_go(act.entry, act.form, s, e));
        let lets_go = leave || lets_go(tree, act.node, body, act.entry, act.form);
        self.noted.insert(
            intent,
            Noted {
                uses_held,
                holds,
                held,
                touch,
                asked,
                seen: seen.unwrap_or_default(),
                pushes,
                named: BTreeSet::new(),
                leave,
                lets_go,
                either_way: act
                    .entry
                    .get("forms")
                    .and_then(|f| f.get(act.form)?.get("either_way"))
                    == Some(&replica::rules::json::Value::Bool(true)),
            },
        );
    }

    /// Writes run `run`'s effects at `at`, but no key already written or waiting to be. Each effect's entries, worked
    /// out against the tree and what is already in [`Forms::out`], go in order, the first carrying its key; they are
    /// one part. All of the run's effects or none: a refusal takes back what this call wrote and is returned.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn emit(
        &mut self,
        tree: &Tree,
        controller: &Controller,
        mint: &mut Minter,
        within_reach: &dyn Fn(Id) -> Option<Result<(), String>>,
        pushed: &dyn Fn(&[Effect], hands::Going<'_>) -> Option<String>,
        body_place: &dyn Fn(Id, u64) -> bool,
        used: &dyn Fn(&Controller) -> Vec<(Id, Id)>,
        pick: &dyn Fn(&form_runner::Effect) -> bool,
        run: RunId,
        at: Micros,
    ) -> Result<(), Refusal> {
        let Some(fr) = self.runs.get(&run) else {
            return Ok(());
        };
        let id = fr.intent.id;
        let hands = controller
            .claims(fr.body)
            .map(|b| hands(b.family()))
            .unwrap_or_default();
        let reserved = self.in_use_against(tree, run);
        // #8725: the things whose places bodies use, none taken or put from under its body.
        let used = used(controller);
        let (len, mut keys) = (self.out.len(), Vec::new());
        // The places the world planned for the things made where the body stands (#6520), in the effects' order.
        let mut places = self
            .runs
            .get_mut(&run)
            .map(|fr| fr.runner.take_places())
            .unwrap_or_default()
            .into_iter();
        let Some(fr) = self.runs.get(&run) else {
            return Ok(());
        };
        let mut offered: Vec<Offered> = Vec::new();
        let mut full = false;
        for (n, e) in (0u64..).zip(&fr.effects) {
            // Each make here takes its own place, in the effects' order, whether or not it is written now.
            let place = match e {
                form_runner::Effect::Make {
                    into: form_runner::Place::Here,
                    ..
                } => places.next(),
                _ => None,
            };
            let done = self
                .applied
                .get(&id)
                .is_some_and(|k| k.entries.contains_key(&n));
            if done || self.pending.contains(&(id, n)) || !pick(e) {
                continue;
            }
            let cx = amounts::Cx {
                view: amounts::View {
                    tree,
                    out: &self.out,
                },
                limits: &self.limits,
                defs: &self.defs,
                header: self.header.as_ref(),
                body: fr.body,
                soul: match fr.intent.actor {
                    Actor::Soul(s) => s,
                    _ => fr.body,
                },
                hands: &hands,
                controller,
                node: fr.node,
                reserved: &reserved,
                used: &used,
                now: at,
                stocks: &self.stocks,
                timed: &self.timed,
                within_reach,
                pushed,
                pushes: &fr.noted.pushes,
                body_place,
                kinds: &fr.kinds,
                rules: &self.hand_rules,
            };
            // #11753: as it lands too, an act that only moves amounts and finds none to move is refused, never called done;
            // one whose target is full by now is done, and says that nothing was needed.
            if n == 0 && !fr.noted.leave {
                full = cx.already(&fr.effects);
                if let Some((_, r)) = cx.nothing_to_move(&fr.effects) {
                    self.out.truncate(len);
                    return Err(r);
                }
            }
            // #6929: an activity over is told to each member at its own node, the effect's key on the first.
            if let form_runner::Effect::End { why, roles } = e {
                let view = amounts::View {
                    tree,
                    out: &self.out,
                };
                // Every holder of a role, then every body whose run at the thing will link it to one (a dancer still
                // walking to its place or dancing its turn), by run.
                let mut members = links::holders(&view, fr.node, roles);
                for r in self.runs.values().filter(|r| {
                    r.node == fr.node
                        && r.effects.iter().any(|x| {
                            matches!(x, form_runner::Effect::Link { ty, .. } if roles.contains(ty))
                        })
                }) {
                    if !members.contains(&r.body) {
                        members.push(r.body);
                    }
                }
                let told = over(tree, &members, fr.node, why, roles);
                keys.push((id, n));
                for (i, (node, audience, ev)) in told.into_iter().enumerate() {
                    let key = (i == 0).then(|| Event {
                        name: name(KEY),
                        fields: BTreeMap::from([
                            (1, Value::Uint(n)),
                            (2, int(fr.intent.expiry)),
                            (3, Value::Bytes(fr.intent.digest.to_vec())),
                        ]),
                        changes: Vec::new(),
                        rest: Rest::new(),
                    });
                    self.out.push(Effect {
                        envelope: Envelope {
                            sequence: 0,
                            at,
                            cause: Cause::Intent(id),
                            actor: fr.intent.actor,
                            audience,
                            node,
                        },
                        body: Body::Changes(Vec::new()),
                        events: Some(key.into_iter().chain(ev).collect()),
                        rest: Rest::new(),
                    });
                }
                continue;
            }
            // #6929: a role link written at a thing whose activity is over, while a member told so still holds a
            // role there: its body is told too, at once, after the link.
            let late = match e {
                form_runner::Effect::Link { ty, .. } => self.joins_over(tree, fr.node, fr.body, ty),
                _ => None,
            };
            let made = pin_made(self.header.as_ref(), e);
            let e = made.as_ref().unwrap_or(e);
            let worked = match e {
                form_runner::Effect::Make {
                    kind,
                    into: form_runner::Place::Here,
                    set,
                } => match place {
                    Some(place) => cx.made_here(kind, set, place),
                    None => Err(Refusal {
                        name: "effect-not-built",
                        detail: format!("no place planned for {}", kind.as_str()),
                    }),
                },
                // #9728: a leave stands when the thing left is gone, without what it would change on that thing.
                _ if fr.noted.leave && cx.falls_away(e) => Ok(Vec::new()),
                _ => cx.entries(mint, e),
            };
            let entries = match worked {
                Ok(x) => x,
                Err(r) => {
                    self.out.truncate(len);
                    return Err(r);
                }
            };
            if let (form_runner::Effect::Offer { kind, to, by }, Actor::Soul(soul)) =
                (e, fr.intent.actor)
                && let Ok((thing, asked)) = cx.offered(kind, to)
            {
                offered.push(Offered {
                    intent: id,
                    soul,
                    giver: fr.body,
                    thing,
                    asked,
                    within: Within {
                        at: fr.node,
                        by: by.clone(),
                        to: to.clone(),
                    },
                });
            }
            keys.push((id, n));
            if let Some(counted) = recount::Counted::of(e, &cx, &entries) {
                self.counts.insert((id, n), counted);
            }
            for (i, (node, audience, body)) in entries.into_iter().enumerate() {
                let key = (i == 0).then(|| Event {
                    name: name(KEY),
                    fields: BTreeMap::from([
                        (1, Value::Uint(n)),
                        (2, int(fr.intent.expiry)),
                        (3, Value::Bytes(fr.intent.digest.to_vec())),
                    ]),
                    changes: match &body {
                        Body::Changes(c) => (0..c.len() as u64).collect(),
                        _ => Vec::new(),
                    },
                    rest: Rest::new(),
                });
                self.out.push(Effect {
                    envelope: Envelope {
                        sequence: 0,
                        at,
                        cause: Cause::Intent(id),
                        actor: fr.intent.actor,
                        audience,
                        node,
                    },
                    body,
                    events: key.map(|k| vec![k]),
                    rest: Rest::new(),
                });
            }
            if let (Some(why), form_runner::Effect::Link { .. }) = (late, e) {
                let roles = self
                    .over
                    .get(&fr.node)
                    .map(|o| o.roles.clone())
                    .unwrap_or_default();
                for (node, audience, ev) in over(tree, &[fr.body], fr.node, &why, &roles) {
                    self.out.push(Effect {
                        envelope: Envelope {
                            sequence: 0,
                            at,
                            cause: Cause::Intent(id),
                            actor: fr.intent.actor,
                            audience,
                            node,
                        },
                        body: Body::Changes(Vec::new()),
                        events: ev.map(|ev| vec![ev]),
                        rest: Rest::new(),
                    });
                }
            }
        }
        self.pending.extend(keys);
        self.offered.extend(offered);
        if full && let Some(fr) = self.runs.get_mut(&run) {
            fr.words = Some(amounts::FULL_ALREADY.to_owned());
        }
        Ok(())
    }
}
