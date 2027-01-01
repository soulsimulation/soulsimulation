//! How an activity begins and how a body comes into it: proposed, joined, seated in its role, started.

use super::*;

impl Activities {
    /// Proposes an activity of `kind` under `place`: its node, with no members, expiring after the kind's
    /// `proposal_lasts`. Reserves nothing. `activity-kind-unknown`, `place-missing`, `activity-open-here` (#10278).
    pub fn propose(
        &mut self,
        tree: &mut Tree,
        mint: &mut Minter,
        ask: Ask,
        kind: &Name,
        place: Id,
    ) -> R<Id> {
        let Some(k) = self
            .kinds
            .get(kind)
            .filter(|_| !self.withdrawn.contains(kind))
        else {
            return refuse("activity-kind-unknown", kind.as_str());
        };
        let audience = tree
            .handle(place)
            .and_then(|h| tree.node(h))
            .map(|n| n.audience())
            .ok_or_else(|| Refusal {
                name: "place-missing",
                detail: show(place),
            })?;
        self.no_second(tree, kind, place, ask.at)?;
        let node = Node {
            revision: k.revision,
            state: State::Proposed,
            expires: ask.at.saturating_add(k.proposal_lasts),
            members: Vec::new(),
            pairs: Vec::new(),
        };
        let id = minted(mint)?;
        let create = create(&self.rules, id, kind, place, audience, &node);
        self.write(
            tree,
            place,
            audience,
            ask,
            "souls:activity-proposed",
            vec![create],
        )?;
        let bound = self.binds(tree, kind, place);
        self.live.insert(
            id,
            Live {
                kind: kind.clone(),
                audience,
                node,
                drivers: BTreeMap::new(),
                moves: BTreeMap::new(),
                bound,
                under: place,
                under_kind: kind_of(tree, place),
            },
        );
        self.crew_again(id);
        Ok(id)
    }

    /// `ask.soul` joins `activity` with `body` at `place` (#5372: a role by name, or [`ANY`] free place), against the
    /// activity's `revision`: the membership link, owned by the activity, and the member written on its node. A join
    /// already made by `ask.intent` returns its link and writes nothing. An activity is open while it has a free place:
    /// proposed and not past its expiry, or started, when the joiner's role claims are taken now. `activity-missing`,
    /// `activity-expired`, `activity-revision-stale`, `role-unknown`, `role-taken`, `activity-full`, `already-member`,
    /// `body-in-activity`, T9's refusals by name.
    #[allow(clippy::too_many_arguments)]
    pub fn join(
        &mut self,
        tree: &mut Tree,
        mint: &mut Minter,
        c: &mut Controller,
        ask: Ask,
        body: Id,
        activity: Id,
        place: &Name,
        revision: u64,
    ) -> R<Id> {
        let Some(l) = self.live.get(&activity) else {
            return refuse("activity-missing", show(activity));
        };
        if let Some(m) = l.node.members.iter().find(|m| m.intent == ask.intent) {
            return Ok(m.link);
        }
        // #7320: its kind was withdrawn; it ends at the next tick.
        if self.withdrawn.contains(&l.kind) {
            return refuse("activity-kind-unknown", l.kind.as_str());
        }
        // #5372: open while it has a free place, proposed and not past its expiry, or started.
        if self.past_expiry(activity, l, ask.at) {
            return refuse("activity-expired", show(activity));
        }
        if revision != l.node.revision {
            return refuse(
                "activity-revision-stale",
                format!(
                    "{} is at revision {}, the join names {revision}",
                    show(activity),
                    l.node.revision
                ),
            );
        }
        if l.node.members.iter().any(|m| m.body == body) {
            return refuse("already-member", show(body));
        }
        let k = &self.kinds[&l.kind];
        let role = &match Self::place_in(k, &self.by_name_only(&l.kind), activity, l, place) {
            Err(r) if place.as_str() == ANY && l.node.members.len() < k.most => {
                return Err(self.no_role(&l.kind, r));
            }
            role => role?,
        };
        self.readable(&l.kind, role)?;
        let link = minted(mint)?;
        let mut node = l.node.clone();
        let me = Member {
            role: role.clone(),
            body,
            soul: ask.soul,
            link,
            intent: ask.intent,
        };
        let kind = l.kind.clone();
        node.members.push(me.clone());
        let audience = l.audience;
        let set = self.members_set(&kind, activity, &mut node);
        // B10: the role's link on the activity's thing, in the join's part.
        let bound: Vec<Bound> = match parent(tree, activity) {
            Some(place) => self
                .role_link(tree, mint, &kind, place, &me)?
                .into_iter()
                .collect(),
            None => Vec::new(),
        };
        // #5372: one who joins a started activity takes its role's claims now, as a group offer's later accept does.
        let driver = self.claim_joiner(c, activity, body, &me.role)?;
        let changes = vec![Change::Link {
            link,
            ty: name(MEMBER),
            ends: [body, activity],
            owner: End::Second,
            audience,
        }]
        .into_iter()
        .chain(set)
        .collect::<Vec<_>>();
        if let Err(r) = self.write_with(
            tree,
            activity,
            audience,
            ask,
            "souls:activity-joined",
            changes,
            bound,
        ) {
            if let Some(d) = driver {
                let _ = c.release(body, d);
            }
            return Err(r);
        }
        if let Some(l) = self.live.get_mut(&activity) {
            l.node = node;
        }
        self.crew_again(activity);
        self.seat_joiner(activity, body, driver);
        Ok(link)
    }

    /// The role claims of `body` joining `activity` in `role` after it started (#5372's join, and a group offer's later
    /// accept, 0.134 T3), taken now; None when it has not started (its claims are taken at its start, with every
    /// member's). `body-in-activity` (naming the activity that holds it), T9's refusals by name.
    pub(super) fn claim_joiner(
        &self,
        c: &mut Controller,
        activity: Id,
        body: Id,
        role: &Name,
    ) -> R<Option<Driver>> {
        let Some(l) = self
            .live
            .get(&activity)
            .filter(|l| l.node.state == State::Started)
        else {
            return Ok(None);
        };
        if self.member_scopes.contains(&activity) {
            return Ok(None);
        }
        if let Some(other) = self.holds_of(&l.kind).get(&body) {
            return refuse(
                "body-in-activity",
                format!("{} is held by {}", show(body), show(*other)),
            );
        }
        let k = &self.kinds[&l.kind];
        let role = k.role(role).expect("the joiner's role");
        Ok(Some(c.claim(body, &shape_of(k, role, l.bound))?))
    }

    /// A joiner of a started activity, written ([`Activities::claim_joiner`]'s `driver`): its claims held for
    /// `activity`, and it takes its place (0.135 G3; in a shape sized by its count, every member takes its place again,
    /// #6481) and its members face their new middle (#423). Nothing when it joined before the start.
    pub(super) fn seat_joiner(&mut self, activity: Id, body: Id, driver: Option<Driver>) {
        let Some(d) = driver else {
            return;
        };
        let Some(l) = self.live.get_mut(&activity) else {
            return;
        };
        l.drivers.insert(body, d);
        let kind = l.kind.clone();
        self.hold(&kind, body, activity);
        // #6481: a shape sized by its count takes one more place, so every member takes its place again; in pairs
        // (#6491) the joiner alone takes the free place it was given, and its partner's move is tried again.
        let k = &self.kinds[&kind];
        let only = (!k.shaped() || k.paired().is_some()).then_some(body);
        if let Some(p) = self.live.get(&activity).and_then(|l| l.node.partner(body)) {
            self.unstall(activity, p);
        }
        self.mark_places(activity, only);
        self.to_face.push(activity);
    }

    /// The role a join naming `place` takes in `activity` (live as `l`), of `kind` (#5372): the role of that name while
    /// one of its places is free, or with [`ANY`] the role [`ActivityKind::next_role`] gives (a free place, the
    /// fewest members, then the kind's order). A role has [`ActivityKind::places`] places. `role-unknown`, `role-taken` (who holds it,
    /// and the free places by the names a join sends: `free: mars:back, mars:side (4)`), `activity-full`.
    pub(super) fn place_in(
        kind: &ActivityKind,
        apart: &BTreeSet<Name>,
        activity: Id,
        l: &Live,
        place: &Name,
    ) -> R<Name> {
        let free = |r: &replica::activity::Role| {
            let held = l.node.members.iter().filter(|m| m.role == r.name).count();
            kind.places(r).saturating_sub(held)
        };
        if place.as_str() != ANY && kind.role(place).is_none() {
            return refuse("role-unknown", place.as_str());
        }
        if l.node.members.len() >= kind.most {
            return refuse(
                "activity-full",
                format!("{}: {} members", show(activity), kind.most),
            );
        }
        if place.as_str() == ANY {
            return match next_in_crew(kind, apart, &l.node.members) {
                Some(r) => Ok(r.name.clone()),
                None => refuse(
                    "activity-full",
                    format!("{}: {} members", show(activity), l.node.members.len()),
                ),
            };
        }
        let Some(role) = kind.role(place) else {
            return refuse("role-unknown", place.as_str());
        };
        if free(role) > 0 {
            return Ok(role.name.clone());
        }
        let by: Vec<String> = l
            .node
            .members
            .iter()
            .filter(|m| m.role == role.name)
            .map(|m| show(m.body))
            .collect();
        let open: Vec<String> = kind
            .roles
            .iter()
            .filter(|r| free(r) > 0)
            .map(|r| match kind.places(r) {
                1 => r.name.as_str().to_owned(),
                _ => format!("{} ({})", r.name.as_str(), free(r)),
            })
            .collect();
        refuse(
            "role-taken",
            format!(
                "{} by {}; free: {}",
                role.name.as_str(),
                by.join(", "),
                if open.is_empty() {
                    "none".to_owned()
                } else {
                    open.join(", ")
                }
            ),
        )
    }

    /// Who a join naming `place` in `activity` must stand near, and how near, µm (#5372, the kind's distance; as near to
    /// the assembly it works on does as well, worldd's `WorkSite`, #9184): its
    /// opener (the first member) and twice the `within` of the role it would take (the largest of its kind's roles'
    /// when that role states none: a lecture's speaker), as a dance's accept is checked. None when it has no member
    /// yet, its kind states no `within`, or the join is refused anyway (a proposal past its expiry at `now` too).
    pub fn join_reach(&self, activity: Id, place: &Name, now: Micros) -> Option<(Id, i64)> {
        let (kind, role) = self.join_role(activity, place, now)?;
        let opener = self.live.get(&activity)?.node.members.first()?.body;
        let within = role
            .within
            .or_else(|| kind.roles.iter().filter_map(|r| r.within).max())?;
        Some((opener, within.saturating_mul(2)))
    }

    /// The kind of `activity` and the role a join naming `place` would take in it at `now`. None when the join is refused
    /// anyway (a proposal past its expiry too).
    pub fn join_role(
        &self,
        activity: Id,
        place: &Name,
        now: Micros,
    ) -> Option<(&ActivityKind, &replica::activity::Role)> {
        let l = self
            .live
            .get(&activity)
            .filter(|l| !self.past_expiry(activity, l, now))?;
        let kind = self.kinds.get(&l.kind)?;
        let role = Self::place_in(kind, &self.by_name_only(&l.kind), activity, l, place).ok()?;
        Some((kind, kind.role(&role)?))
    }

    /// Starts `activity` at a member's ask: every role filled, and every role's claims taken on its member's body
    /// through the controller, all or none. `activity-missing`, `not-a-member`, `activity-started`,
    /// `activity-expired`, `roles-unfilled`, `body-in-activity` (naming the activity that holds it), and T9's
    /// refusals by name, naming the body.
    pub fn start(&mut self, tree: &mut Tree, c: &mut Controller, ask: Ask, activity: Id) -> R<()> {
        self.start_as(tree, c, ask, activity, false)
    }

    /// Refuses `l` while a role it needs is free. #6373: each needs its `least` members (none for an optional role).
    pub(super) fn filled(&self, l: &Live) -> R<()> {
        let open: Vec<&str> = self.kinds[&l.kind]
            .roles
            .iter()
            .filter(|r| l.node.members.iter().filter(|m| m.role == r.name).count() < r.least)
            .map(|r| r.name.as_str())
            .collect();
        match open.is_empty() {
            true => Ok(()),
            false => refuse("roles-unfilled", open.join(", ")),
        }
    }

    /// Refuses `l` while another activity holds a member of it, naming that one.
    pub(super) fn held_elsewhere(&self, l: &Live) -> R<()> {
        for m in &l.node.members {
            if let Some(other) = self.holds_of(&l.kind).get(&m.body) {
                return refuse(
                    "body-in-activity",
                    format!("{} is held by {}", show(m.body), show(*other)),
                );
            }
        }
        Ok(())
    }

    /// Starts a parent membership scope after the world's entry and plan admission. Required roles and the
    /// member's ask are checked normally; only child activities may claim and move these bodies.
    pub fn start_members(
        &mut self,
        tree: &mut Tree,
        c: &mut Controller,
        ask: Ask,
        activity: Id,
    ) -> R<()> {
        self.start_as(tree, c, ask, activity, true)
    }

    fn start_as(
        &mut self,
        tree: &mut Tree,
        c: &mut Controller,
        ask: Ask,
        activity: Id,
        members_only: bool,
    ) -> R<()> {
        let Some(l) = self.live.get(&activity) else {
            return refuse("activity-missing", show(activity));
        };
        if !l.node.members.iter().any(|m| m.soul == ask.soul) {
            return refuse("not-a-member", show(ask.soul));
        }
        if l.node.state == State::Started {
            return refuse("activity-started", show(activity));
        }
        if self.past_expiry(activity, l, ask.at) {
            return refuse("activity-expired", show(activity));
        }
        let kind = &self.kinds[&l.kind];
        self.filled(l)?;
        if members_only {
            let audience = l.audience;
            self.write(
                tree,
                activity,
                audience,
                ask,
                "souls:activity-started",
                vec![
                    Change::Set {
                        node: activity,
                        field: F_STATE,
                        to: Value::Uint(2),
                        by: None,
                    },
                    Change::Set {
                        node: activity,
                        field: F_MEMBER_SCOPE,
                        to: Value::Uint(1),
                        by: None,
                    },
                ],
            )?;
            self.live
                .get_mut(&activity)
                .expect("validated activity")
                .node
                .state = State::Started;
            self.member_scopes.insert(activity);
            return Ok(());
        }
        self.held_elsewhere(l)?;
        let shapes: Vec<_> = l
            .node
            .members
            .iter()
            .map(|m| {
                let role = kind.role(&m.role).expect("a member's role");
                (m.body, shape_of(kind, role, l.bound))
            })
            .collect();
        for (body, shape) in &shapes {
            let Some(claims) = c.claims(*body) else {
                return refuse("body-unknown", show(*body));
            };
            claims.plan(Driver::MAX, shape).map_err(|r| Refusal {
                name: r.name,
                detail: format!("{}: {}", show(*body), r.detail),
            })?;
        }
        let mut drivers = BTreeMap::new();
        for (body, shape) in &shapes {
            match c.claim(*body, shape) {
                Ok(d) => {
                    drivers.insert(*body, d);
                }
                Err(r) => {
                    for (b, d) in drivers {
                        let _ = c.release(b, d);
                    }
                    return Err(r);
                }
            }
        }
        let (audience, kind) = (l.audience, l.kind.clone());
        let set = Change::Set {
            node: activity,
            field: F_STATE,
            to: Value::Uint(2),
            by: None,
        };
        if let Err(r) = self.write(
            tree,
            activity,
            audience,
            ask,
            "souls:activity-started",
            vec![set],
        ) {
            for (b, d) in drivers {
                let _ = c.release(b, d);
            }
            return Err(r);
        }
        for body in drivers.keys() {
            self.hold(&kind, *body, activity);
        }
        if let Some(l) = self.live.get_mut(&activity) {
            l.node.state = State::Started;
            l.drivers = drivers;
        }
        self.begun.push(activity);
        self.to_face.push(activity);
        self.mark_places(activity, None);
        Ok(())
    }

    /// Whether the places of `activity`'s members are still to be laid, on free ground (#11932): not once it has
    /// started, nor those of one bound to its thing (B10), which is played there.
    pub fn lays_places(&self, activity: Id) -> bool {
        !self.started(activity) && self.live.get(&activity).is_some_and(|l| !l.bound)
    }
}
