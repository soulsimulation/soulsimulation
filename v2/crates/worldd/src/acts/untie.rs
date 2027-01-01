//! Ties ended: who is away, what it held, and where it stands then.

use super::*;

impl Acts {
    /// Reads the ties of the world as it stands, once ([`Acts::tie_from_state`]). The world asks it before anything
    /// moves a body in its first tick (#9535): a body whose thing's own form takes it out in that tick (a duet's
    /// `leave_primo`) is in no seat when the tick ends, so its tie would be missed then, and a link that leave does not
    /// take down itself would stay.
    pub fn read_ties(&mut self, tree: &Tree, b: &Bodies) {
        if !std::mem::replace(&mut self.tied, true) {
            self.tie_from_state(tree, b);
        }
    }

    /// The ties of the world as it stands, read once at the first tick (a restart's seated bodies, K18c): each body
    /// seated in a seat of another thing that a link from it to a node holds, where that node's entry has a form that
    /// sits the actor on a slot argument and makes that link from it. A tie a form made since is kept.
    /// A body with links to several things from that one seat (#11308: a guest at a table who listens to the band from
    /// its chair) has a tie to each, the first its own and the others as displaced ones, so it leaves them all with it.
    fn tie_from_state(&mut self, tree: &Tree, b: &Bodies) {
        self.near_from_state(tree, b);
        self.about_from_state(tree, b);
        for (body, on, _) in b.slots.seated() {
            if self.ties.contains_key(&body) {
                continue;
            }
            let Some(slot) = b.slots.held_place(body).map(|p| p.place.slot) else {
                continue;
            };
            let soul = soul_of_body(tree, body);
            for l in ends_at(tree, body, soul) {
                let Some((ty, ..)) = tree.link(l.link) else {
                    continue;
                };
                let node = l.other;
                let Some(n) = tree.handle(node).and_then(|h| tree.node(h)) else {
                    continue;
                };
                let Some(entry) = entry_in(&self.kinds, tree, &n) else {
                    continue;
                };
                // Each form's tie that holds the body here with this link: whether one is a standing hold, and
                // what the thing's own leave by rising sets (#6608).
                let held: Vec<Tie> = entry
                    .get("forms")
                    .and_then(Json::obj)
                    .unwrap_or(&[])
                    .iter()
                    .filter_map(|(form, _)| {
                        let all = seat_args(&entry, form, on, slot);
                        tie_of(&entry, form, &all, node, soul)
                            .filter(|t| t.links.iter().any(|x| x == ty.as_str()))
                    })
                    .collect();
                let stand = held.iter().any(|t| t.stand);
                // A seat of the form's own thing (a sleeper in its tent, a pianist at its bench) is a tie as another
                // thing's is (#6608), one it stands up from when away only where others need it
                // ([`Acts::stands_when_away`]).
                let Some((sets, near)) = held.into_iter().map(|t| (t.sets, t.near)).next() else {
                    continue;
                };
                let tie = Tie {
                    node,
                    on,
                    slot,
                    links: Vec::new(),
                    soul,
                    seated: true,
                    stand,
                    own: false,
                    sets,
                    near,
                    placeless: false,
                    began: None,
                };
                let mine = |(who, t): &(Id, Tie)| *who == body && t.node == node;
                let t = if self.ties.get(&body).is_none_or(|t| t.node == node) {
                    self.ties.entry(body).or_insert(tie)
                } else {
                    let at = self.displaced.iter().position(mine).unwrap_or_else(|| {
                        self.displaced.push((body, tie));
                        self.displaced.len() - 1
                    });
                    &mut self.displaced[at].1
                };
                if !t.links.iter().any(|x| x == ty.as_str()) {
                    t.links.push(ty.as_str().to_owned());
                }
            }
        }
    }

    /// #9221: the links bodies held about a thing before a restart ([`AboutLink`]).
    fn about_from_state(&mut self, tree: &Tree, b: &Bodies) {
        for body in b.runner.controller.ids().collect::<Vec<_>>() {
            for l in ends_at(tree, body, soul_of_body(tree, body)) {
                let Some((
                    ty,
                    [_, target],
                    replica::world_model::End::Second,
                    replica::world_model::Audience::Everyone,
                )) = tree.link(l.link)
                else {
                    continue;
                };
                if target != l.other {
                    continue;
                }
                let link = AboutLink {
                    body,
                    node: target,
                    ty: ty.as_str().to_owned(),
                    began: None,
                    in_hand: false,
                };
                let known = |a: &AboutLink| (a.body, a.node, &a.ty) == (body, target, &link.ty);
                if link.current(&self.kinds, tree).is_some() && !self.about.iter().any(known) {
                    self.about.push(link);
                }
            }
        }
        self.about.extend(self.about_left(tree));
    }

    /// The links held about a thing whose Soul has no body in the world: one that left it under an engine that kept
    /// such a link (0.200). Watched under the Soul's own id, which is nowhere near the thing, so the first
    /// [`Acts::end_about`] ends each and leaves the thing as its own leave does.
    fn about_left(&self, tree: &Tree) -> Vec<AboutLink> {
        let mut out = Vec::new();
        let mut stack = vec![tree.root()];
        while let Some(h) = stack.pop() {
            stack.extend(tree.children(h).unwrap_or(&[]).iter().copied());
            for l in tree.links_of(h).unwrap_or(&[]) {
                let gone = tree.handle(l.other).is_none()
                    && !tree
                        .links_at(l.other)
                        .iter()
                        .any(|e| plain(tree.ty(e)) == "souls:body-of");
                let Some((_, [soul, node], replica::world_model::End::Second, _)) =
                    tree.link(l.link).filter(|_| gone)
                else {
                    continue;
                };
                let link = AboutLink {
                    body: soul,
                    node,
                    ty: tree.ty(l).as_str().to_owned(),
                    began: None,
                    in_hand: false,
                };
                if soul == l.other && link.current(&self.kinds, tree).is_some() {
                    out.push(link);
                }
            }
        }
        out
    }

    /// #9221: ends each link held about a thing ([`AboutLink`]) whose body went beyond its distance or is away, told
    /// which at the thing. One not made yet is kept while its body's form at the thing runs.
    fn end_about(&mut self, tree: &Tree, b: &Bodies, out: &mut Untied) {
        let (forms, away) = (&self.forms, &self.away_stood);
        self.about.retain_mut(|a| {
            let held = ends_at(tree, a.body, soul_of_body(tree, a.body)).find(|l| {
                l.other == a.node
                    && matches!(tree.link(l.link), Some((ty,[_,target],replica::world_model::End::Second,replica::world_model::Audience::Everyone))
                        if target == a.node && ty.as_str() == a.ty)
            });
            let Some(link) = held.map(|l| l.link) else {
                return forms.at_node(a.body) == Some(a.node);
            };
            let Some((within,membership))=a.current(&self.kinds,tree) else {return false};
            let now = b.pose(a.body);
            let near = |reach| crate::parts::placed_near(tree, now, a.body, a.node, reach);
            if a.began.is_none() {
                let thing = tree.handle(a.node).and_then(|h| tree.node(h));
                a.in_hand = thing.and_then(|n| n.parent()) == Some(a.body);
            }
            let stood = a.began.or(now);
            a.began = stood;
            let stands = stood.zip(now).is_some_and(|((from, was), (on, at))| {
                let gap = |x: i64, y: i64| i128::from(x - y).pow(2);
                from == on && gap(was.x, at.x) + gap(was.z, at.z) <= i128::from(STOOD).pow(2)
            });
            let beside = stands && !a.in_hand && near(within.saturating_add(LET_IN_BESIDE));
            let far = !(near(within) || beside);
            let why = if far {
                OUT_OF_REACH
            } else if away.contains(&a.body) {
                AWAY
            } else if membership
                .as_ref()
                .is_some_and(|m| m.ended(&self.kinds, tree, a.node, link, a.body))
            {
                "souls:membership-ended"
            } else {
                return true;
            };
            out.links.push((a.node, link));
            out.why.insert(link, (a.body, why));
            let sets = a.leave_sets(&self.kinds, tree);
            if !sets.is_empty() {
                out.leaves.push(Leave {
                    node: a.node,
                    links: vec![a.ty.clone()],
                    sets,
                });
            }
            // Retain the declaration through the unlink commit, then forget
            // it when the link is gone. A failed write can be tried next tick.
            true
        });
    }

    /// #9221: whether `body` holds a link it keeps only while about the thing ([`AboutLink`]).
    pub fn held_about(&self, body: Id) -> bool {
        self.about.iter().any(|a| a.body == body)
    }

    /// #7943: the ties of members of a near role who stood off their seat before a restart ([`Tie::near`]): each body
    /// in no seat that holds a link to a thing whose entry says how far that link reaches ([`held_within`]). Its seat is not
    /// known (none holds it), so it is kept while the body stays near, as before the restart, and ends beyond that.
    fn near_from_state(&mut self, tree: &Tree, b: &Bodies) {
        let seated: BTreeSet<Id> = b
            .slots
            .seated()
            .into_iter()
            .map(|(body, ..)| body)
            .collect();
        for body in b.runner.controller.ids().collect::<Vec<_>>() {
            if seated.contains(&body) || self.ties.contains_key(&body) {
                continue;
            }
            let soul = soul_of_body(tree, body);
            for l in ends_at(tree, body, soul) {
                let Some((ty, ..)) = tree.link(l.link) else {
                    continue;
                };
                let node = l.other;
                let Some(n) = tree.handle(node).and_then(|h| tree.node(h)) else {
                    continue;
                };
                let Some(entry) = entry_in(&self.kinds, tree, &n) else {
                    continue;
                };
                let Some(kind) = entry.get("kind").and_then(Json::str) else {
                    continue;
                };
                let Some((role, near)) = entry
                    .get("roles")
                    .and_then(Json::obj)
                    .unwrap_or(&[])
                    .iter()
                    .filter(|(role, _)| replica::audience::link_type(kind, role) == ty.as_str())
                    // Only a role taken by a form of the thing's: a crew's members are the crew's to let go.
                    .filter(|(role, _)| taken_by_form(&entry, role))
                    .find_map(|(role, _)| Some((role.clone(), held_within(&entry, role)?)))
                else {
                    continue;
                };
                // One whose place sits or lays it got up from a seat; any other near role never had one.
                let places = entry.get("roles").and_then(|r| r.get(&role)?.get("places"));
                let posture = places.and_then(|p| p.get("posture")).and_then(Json::str);
                let here = places.and_then(|p| p.get("in")).and_then(Json::str) == Some("here");
                let placeless = here && posture.is_none_or(|p| p == "stand");
                if placeless && link_within(&entry, &role).is_some() {
                    continue; // watched as held about the thing ([`AboutLink`])
                }
                let sets = leave_sets(&entry, &[role.as_str()]);
                self.ties.entry(body).or_insert(Tie {
                    node,
                    on: node,
                    slot: NO_SLOT,
                    links: vec![ty.as_str().to_owned()],
                    soul,
                    seated: true,
                    stand: false,
                    own: false,
                    sets,
                    near: Some(near),
                    placeless,
                    began: None,
                });
            }
        }
    }

    /// E14b: the links to end because their body left the seat or standing place its form put it in, by any act but a
    /// form of the tie's own thing (a walk, a rise, a form of another thing, an activity's place walk, a carry, a
    /// restart's eject), in the tick it leaves ([`Tie::settle`]): each `(node, link)`, for one world entry at the node,
    /// as the form's own unlink takes it down. A dancer who walks off the floor is no longer one of its dancers. A form
    /// of the tie's own thing is left to end first, so its own unlink (the lecture's `leave`) is never written twice,
    /// and a standing hold it walks off keeps its links (#5774: a pool player's `rack`). A tie whose body never
    /// reached its seat is dropped once no run holds the body.
    ///
    /// #6608: with them, each tie ended so whose thing's own leave by rising sets fields ([`Untied::leaves`]): written
    /// when none of its links is left at the thing.
    pub fn untie(&mut self, tree: &Tree, bodies: Option<&Bodies>, now: Micros) -> Untied {
        let Some(b) = bodies else {
            self.ties.clear();
            self.displaced.clear();
            self.about.clear();
            return Untied::default();
        };
        self.read_ties(tree, b);
        let mut out = Untied::default();
        self.end_about(tree, b, &mut out);
        let mut left: Vec<(Id, Id, Id)> = Vec::new();
        let forms = &self.forms;
        let away = &mut self.away_stood;
        let mut end = |body: Id, t: &Tie| {
            let mut ended = false;
            for l in ends_at(tree, body, t.soul) {
                if l.other == t.node
                    && let Some((ty, ..)) = tree.link(l.link)
                    && t.links.iter().any(|n| n == ty.as_str())
                {
                    out.links.push((t.node, l.link));
                    ended = true;
                }
            }
            if ended {
                left.push((body, t.node, t.soul));
            }
            if ended && !t.sets.is_empty() {
                out.leaves.push(Leave {
                    node: t.node,
                    links: t.links.clone(),
                    sets: t.sets.clone(),
                });
            }
        };
        let mut gone: Vec<(Id, Id, &'static str)> = Vec::new();
        self.ties.retain(|body, t| {
            let stood_away = away.contains(body);
            if t.placeless && t.began.is_none() && forms.at_node(*body) != Some(t.node) {
                t.began = b.pose(*body);
            }
            let Some(links) = t.settle(*body, b, forms.at_node(*body), stood_away, |t| {
                near(tree, b, *body, t)
            }) else {
                return true;
            };
            away.remove(body);
            if links {
                // #7943, #8136: whoever went too far, or was away, is told so; who gave its place up knows it
                if stood_away {
                    gone.push((*body, t.node, AWAY));
                } else if tie_reaches(tree, b.pose(*body), *body, t) == Some(false) {
                    gone.push((*body, t.node, OUT_OF_REACH));
                }
                end(*body, t);
            }
            false
        });
        self.displaced.retain_mut(|(body, t)| {
            let Some(links) = t.settle(*body, b, forms.at_node(*body), false, |t| {
                t.slot == NO_SLOT && near(tree, b, *body, t)
            }) else {
                return true;
            };
            if links {
                if tie_reaches(tree, b.pose(*body), *body, t) == Some(false) {
                    gone.push((*body, t.node, OUT_OF_REACH));
                }
                end(*body, t);
            }
            false
        });
        for (body, node, why) in gone {
            let soul = soul_of_body(tree, body);
            for l in ends_at(tree, body, soul).filter(|l| l.other == node) {
                if out.links.contains(&(node, l.link)) {
                    out.why.entry(l.link).or_insert((body, why));
                }
            }
        }
        // #8297: a thing whose own leave does more than take links down is left as that leave leaves it, each leaver
        // after the ones before it.
        if !left.is_empty() {
            let in_use = self.forms.in_use();
            for (body, node, soul) in left {
                self.leave_as_its_own(tree, node, soul, body, &in_use, &mut out.written, now);
            }
            // One its leave takes down that the tie did not name ends with the rest should the entries be refused.
            out.links.extend(ends_taken(tree, &out.written));
        }
        out.links.sort();
        out.links.dedup();
        out
    }

    /// #8297: leaves `node` as its own leave would for `soul` (its body `body`), by the links it holds there, when that
    /// leave does more than take links down ([`more_than_unlinks`]): the world's entries are put on the end of `written`,
    /// each seeing those before it ([`sim::forms::leave_links`]). Nothing is written when the thing has no such leave.
    #[allow(clippy::too_many_arguments)]
    fn leave_as_its_own(
        &mut self,
        tree: &Tree,
        node: Id,
        soul: Id,
        body: Id,
        in_use: &[Id],
        written: &mut Vec<Effect>,
        now: Micros,
    ) {
        let Some(effects) = self.own_leave(tree, node, soul, body) else {
            return;
        };
        let left = sim::forms::leave_links(
            tree,
            node,
            soul,
            body,
            &effects,
            self.forms.amounts(),
            in_use,
            written,
            &mut self.mint,
            now,
            None,
        );
        if let Some(r) = &left.unpassed {
            eprintln!(
                "worldd: {} left {}: link taken down, not passed on: {r}",
                replica::world_model::show(soul),
                replica::world_model::show(node)
            );
        }
    }

    /// The effects of `node`'s own leave for the links `soul` or its body `body` holds there ([`more_than_unlinks`]).
    pub(super) fn own_leave(
        &self,
        tree: &Tree,
        node: Id,
        soul: Id,
        body: Id,
    ) -> Option<Vec<skills::form_runner::Effect>> {
        let n = tree.handle(node).and_then(|h| tree.node(h))?;
        let entry = entry_in(&self.kinds, tree, &n)?;
        let kind = entry.get("kind").and_then(Json::str)?;
        let held: Vec<String> = tree
            .links_at(soul)
            .iter()
            .chain(tree.links_at(body).iter())
            .filter(|l| l.other == node)
            .map(|l| tree.ty(l).as_str().to_owned())
            .collect();
        more_than_unlinks(&entry, kind, &held)
    }

    /// #8297: the world's entries that leave each thing `soul` (its body `body`) is linked to as the thing's own leave
    /// would, when that leave does more than take links down ([`Acts::leave_as_its_own`]), for a Soul retired at `now`:
    /// its turn passed on and the hand a table gave it taken back, never set down with what else it held.
    pub fn retire_leaves(&mut self, tree: &Tree, soul: Id, body: Id, now: Micros) -> Vec<Effect> {
        let in_use = self.forms.in_use();
        let mut out = Vec::new();
        for node in linked_things(tree, soul, body) {
            self.leave_as_its_own(tree, node, soul, body, &in_use, &mut out, now);
        }
        // A link held only about a thing goes with its Soul, and the thing is left as its own leave leaves it. One tied
        // to an activity too is taken down with the body, and one the thing's own leave took down above is done.
        let mut gone = unlinked(&out);
        for l in ends_at(tree, body, soul) {
            let Some((ty, ..)) = tree.link(l.link) else {
                continue;
            };
            let about = AboutLink {
                body,
                node: l.other,
                ty: ty.as_str().to_owned(),
                began: None,
                in_hand: false,
            };
            if !matches!(about.current(&self.kinds, tree), Some((_, None))) || !gone.insert(l.link)
            {
                continue;
            }
            let unlink = replica::effects::Change::Unlink { link: l.link };
            let everyone = replica::world_model::Audience::Everyone;
            out.push(by_world(about.node, everyone, vec![unlink], now));
            let left = Leave {
                node: about.node,
                sets: about.leave_sets(&self.kinds, tree),
                links: vec![about.ty],
            };
            if !left.sets.is_empty() {
                out.extend(left.written(tree, &gone, now));
            }
        }
        out
    }

    /// #7943: whether `body` holds a near role's place off its seat (it stood to use a thing there): its tie kept while
    /// it stays near, not in the seat it was put in. The world takes it out when its Soul is away too long, as it
    /// stands up one still seated ([`Acts::still_seated`]).
    pub fn held_near(&self, tree: &Tree, bodies: Option<&Bodies>, body: Id) -> bool {
        let (Some(t), Some(b)) = (self.ties.get(&body), bodies) else {
            return false;
        };
        t.near.is_some()
            && t.seated
            && !b.slots.holders_in(t.on, t.slot).contains(&body)
            && near(tree, b, body, t)
    }

    /// Whether `body`'s Soul has a form act running or waiting to run (`Forms::running`). A run in a repeated move (a
    /// dance held until the Soul's next act) is not: joining an activity is that next act, so its place walk ends it.
    pub fn acting(&self, body: Id) -> bool {
        self.forms.running(body) && !self.forms.in_repeat(body)
    }

    /// Whether `body` sits in the seat of another thing its form took, still linked by it (E14b): an act stopped
    /// after its seat was taken is answered so ([`STILL_SEATED`]).
    pub fn still_seated(&self, tree: &Tree, bodies: Option<&Bodies>, body: Id) -> bool {
        let (Some(t), Some(b)) = (self.ties.get(&body), bodies) else {
            return false;
        };
        b.slots.holders_in(t.on, t.slot).contains(&body)
            && ends_at(tree, body, t.soul).any(|l| {
                l.other == t.node
                    && tree
                        .link(l.link)
                        .is_some_and(|(ty, ..)| t.links.iter().any(|n| n == ty.as_str()))
            })
    }

    /// #5774: the world is lifting `body` out of its hold because its Soul is away ([`crate::bodies::Bodies::stand_away`]):
    /// when it leaves, a standing hold's links end too ([`Acts::untie`]). A form the body starts next clears it.
    pub fn stood_away(&mut self, body: Id) {
        self.away_stood.insert(body);
    }

    /// #5774: `body`'s Soul acted again: the world is no longer standing it up for being away. A hold it leaves later
    /// ends its links as any present body's does ([`Acts::untie`]): by its own rise, yes; by a form of the hold's own
    /// thing, no.
    pub fn acted(&mut self, body: Id) {
        self.away_stood.remove(&body);
    }

    /// #6485: the world's entries that take `soul` (its body `body`), away since `since`, out of each thing whose own
    /// leave does more than take links down ([`more_than_unlinks`]): it passes a link on (a turn) or takes back what the
    /// thing gave (#8297). It is written as the world, in order ([`sim::forms::leave_links`]): the turn it held goes to
    /// the next member, or, when it was the last, is only taken down. A membership change only: the body is not moved and the form is not run for it. The first entry at each
    /// thing carries `souls:member-gone` (1 the thing, 2 the body, 3 the Soul, 4 since when it has been away, 5 `1` when a
    /// link it passed on found nobody left to take it: the round is over; 6, #7028, the refusal's name when a link could
    /// not be passed on and was only taken down, the round over), so the rest are told why. 2 and 3 are `souls:somebody`
    /// for a body not everyone there may see (#9552, [`crate::engine::told_of`]). A member away
    /// holds up no round: without this a turn whose holder's agent dropped would wait for it.
    pub fn away_leaves(
        &mut self,
        tree: &Tree,
        soul: Id,
        body: Id,
        since: Micros,
        now: Micros,
    ) -> Vec<Effect> {
        use replica::effects::{Event, Rest};
        use replica::encode::Value;
        let nodes = linked_things(tree, soul, body);
        // #7028: its write refused [`AWAY_TRIES`] times since it went away, nothing is passed on: its links are only
        // taken down, so a turn never stays with it while the world is awake.
        let no_pass = self
            .away_refused
            .get(&soul)
            .filter(|&&(at, n)| at == since && n >= AWAY_TRIES)
            .map(|&(_, n)| Refusal {
                name: "away-leave-unwritten",
                detail: format!("the world's write of this leave was refused {n} times"),
            });
        if nodes.is_empty() {
            return Vec::new();
        }
        let closed = crate::assembly::closed_kinds(&self.kinds);
        let in_use = self.forms.in_use();
        let mut out = Vec::new();
        for node in nodes {
            let Some(effects) = self.own_leave(tree, node, soul, body) else {
                continue;
            };
            let first = out.len();
            let sim::forms::LeftLinks { ended, unpassed } = sim::forms::leave_links(
                tree,
                node,
                soul,
                body,
                &effects,
                self.forms.amounts(),
                &in_use,
                &mut out,
                &mut self.mint,
                now,
                no_pass.clone(),
            );
            // #9552: one that not everyone there may see is somebody, by the rule of a crew's own word.
            let named = crate::engine::told_of(tree, &closed, node, false, body);
            let who = |id: Id| match named {
                true => id.to_value(),
                false => Value::Text(Name::new("souls:somebody").expect("a name")),
            };
            let mut fields = BTreeMap::from([
                (1, node.to_value()),
                (2, who(body)),
                (3, who(soul)),
                (4, Value::Uint(u64::try_from(since).unwrap_or(0))),
                (5, Value::Uint(u64::from(ended))),
            ]);
            // #7028: a link it held that could not be passed on was only taken down (the round over); the world says
            // why, by the refusal's name.
            if let Some(r) = &unpassed {
                eprintln!(
                    "worldd: away {} at {}: link taken down, not passed on: {r}",
                    replica::world_model::show(soul),
                    replica::world_model::show(node)
                );
                if let Some(why) = Name::new(r.name) {
                    fields.insert(6, Value::Text(why));
                }
            }
            if let Some(e) = out.get_mut(first) {
                let changes = match &e.body {
                    Body::Changes(c) => (0..c.len() as u64).collect(),
                    _ => Vec::new(),
                };
                e.events = Some(vec![Event {
                    name: Name::new(replica::activity::MEMBER_GONE).expect("a name"),
                    fields,
                    changes,
                    rest: Rest::new(),
                }]);
            }
        }
        out
    }

    /// #7028: the world's write of `soul`'s leave ([`Acts::away_leaves`]), away since `since`, answered at `now`: written,
    /// its refusals are forgotten; refused, the refusal is named, counted, and the Soul is asked again shortly
    /// ([`crate::away::Away::again`]), the next ask reading the tree as it is then. Once refused [`AWAY_TRIES`] times,
    /// the next ask passes nothing on and only takes its links down (`away-leave-unwritten`).
    pub fn away_leave_answered(
        &mut self,
        away: &mut crate::away::Away,
        soul: Id,
        since: Micros,
        now: Micros,
        written: R<()>,
    ) {
        let Err(r) = written else {
            self.away_refused.remove(&soul);
            return;
        };
        let tries = match self.away_refused.get(&soul) {
            Some(&(at, n)) if at == since => n + 1,
            _ => 1,
        };
        self.away_refused.insert(soul, (since, tries));
        eprintln!(
            "worldd: away-leave-unwritten: {} refused {tries} of {AWAY_TRIES} times, asked again: {r}",
            replica::world_model::show(soul)
        );
        away.again(soul, now);
    }

    /// #5759, #5774: whether `body`'s form holds it where it stands up when its Soul is away: a seat of another thing (a
    /// lecture's listener on the hall's bench), or a standing slot it was handed into (a speaker at its lectern, a
    /// dealer at the deck), never a seat or bed of the form's own thing (a sleeper in its tent), but one that others
    /// need free ([`Acts::seat_others_need`]).
    pub fn stands_when_away(&self, tree: &Tree, body: Id) -> bool {
        self.ties
            .get(&body)
            .is_some_and(|t| t.on != t.node || t.stand || self.seat_others_need(tree, t))
    }

    /// #12211: whether tie `t` holds a role its thing cannot go on without (`need: required`) and anybody may take
    /// (`open`): a player at a table for two. Whoever else would play there waits for that very seat. Never on a thing
    /// that carries who sits in it (`ride`, `vehicle`): nobody is put off a boat because their client has gone.
    fn seat_others_need(&self, tree: &Tree, t: &Tie) -> bool {
        let Some(n) = tree.handle(t.node).and_then(|h| tree.node(h)) else {
            return false;
        };
        let Some(entry) = entry_in(&self.kinds, tree, &n) else {
            return false;
        };
        if entry.get("ride").is_some() || entry.get("vehicle").is_some() {
            return false;
        }
        let Some(kind) = entry.get("kind").and_then(Json::str) else {
            return false;
        };
        let roles = entry.get("roles").and_then(Json::obj).unwrap_or(&[]);
        roles.iter().any(|(role, r)| {
            r.get("need").and_then(Json::str) == Some("required")
                && r.get("open") == Some(&Json::Bool(true))
                && t.links.contains(&replica::audience::link_type(kind, role))
        })
    }
}
