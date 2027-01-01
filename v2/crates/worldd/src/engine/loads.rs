//! Loads as the engine reads them, what rests where, and who broke off.

use super::*;

impl Engine {
    /// #8784: the one node every member of `activity` with a body stands on (where [`stands`] reads it: a seated or
    /// riding one on the node its place is on); None when they stand on several, or none has a body.
    pub(super) fn members_floor(&self, c: &Controller, activity: Id) -> Option<Id> {
        one_node(c, self.activities.members(activity)?)
    }

    /// The move target of a member still taking its place, if another body.
    pub(crate) fn place_partner(&self, activity: Id, body: Id) -> Option<Id> {
        self.activities.place_partner(activity, body, &self.library)
    }

    /// Current shared activities, including the started parent that joins working crews and waiting holders.
    pub fn activity_groups(&self) -> Vec<(Id, Vec<Id>)> {
        self.activities
            .memberships()
            .filter(|(id, _, _)| self.activities.started(*id))
            .map(|(id, _, members)| (id, members.iter().map(|m| m.body).collect()))
            .collect()
    }

    /// [`break_off`], its why kept for the crew's next put ([`Engine::not_held`]).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn broke_off(
        &mut self,
        c: &Controller,
        carry: &mut Carry,
        tree: &mut Tree,
        now: Micros,
        here: Option<((Vec3, replica::pose::Quat), Option<i64>)>,
        why: &'static str,
        by: Option<(Id, Id)>,
    ) -> R<()> {
        self.broke_off_with(c, carry, tree, now, here, why, by, BTreeMap::new())
    }

    // An obstruction in a crew's account can become a wait shared with the whole build,
    // including later joiners. Only a public, still visible node can be identified.
    pub(super) fn open_obstacle(&self, tree: &Tree, id: Id) -> bool {
        tree.handle(id).and_then(|h| tree.node(h)).is_some_and(|n| {
            n.audience() == replica::world_model::Audience::Everyone
                && shown_as(tree, Some(&self.closed), id) == id
                && !matches!(replica::who_may::ownership(tree, id), Some((_, true, _)))
        })
    }

    /// [`Engine::broke_off`], its `souls:carry-set-down` with the fields `more` too (#5441: who was off its place).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn broke_off_with(
        &mut self,
        c: &Controller,
        carry: &mut Carry,
        tree: &mut Tree,
        now: Micros,
        here: Option<((Vec3, replica::pose::Quat), Option<i64>)>,
        why: &'static str,
        by: Option<(Id, Id)>,
        more: BTreeMap<u64, Value>,
    ) -> R<()> {
        // #9202: read before the break-off, which may end the crew's goal. Only a way that ended by itself: nobody asked
        // for this set-down, nobody left, and the world was not started again meanwhile.
        let short = (interrupted_delivery(why, by, here) && !carry.lowering() && !carry.lifting())
            .then(|| {
                let place = goal_of(tree, carry.activity)?;
                let parent = steps::member_parent(tree, carry.activity)?;
                // A separation may also name a person. Never publish that as a fixed obstacle.
                let met = more.get(&6).and_then(|v| read_id(v).ok()).filter(|&t| {
                    self.open_obstacle(tree, t)
                        && tree
                            .handle(t)
                            .and_then(|h| tree.node(h))
                            .and_then(|n| self.rules.kinds.get(n.kind().as_str()))
                            .is_some_and(|k| k.owner == "thing")
                        && tree
                            .handle(t)
                            .and_then(|h| {
                                sim::ground::scene::solids_under(tree, h, tree.root()).ok()
                            })
                            .is_some_and(|v| !v.is_empty())
                });
                Some((place, parent, met))
            })
            .flatten();
        let began = !carry.lowering();
        break_off(carry, &mut self.activities, tree, now, here, why, by, more)?;
        if began && self.out_of_hands(c, tree, carry, by.map(|b| b.1)) {
            let word = by.map_or((now, Actor::World, Cause::World), |(i, s)| {
                (now, Actor::Soul(s), Cause::Intent(i))
            });
            let_go(&mut self.activities, tree, carry.activity, word);
        }
        if let Some((place, parent, met)) = short {
            self.count_set_down(tree, parent, place, (why, met), now);
        }
        self.set_down_why.insert(carry.activity, (why, now));
        self.waiting_said.remove(&carry.activity);
        self.load_said.remove(&carry.activity);
        self.kept.remove(&carry.activity);
        Ok(())
    }

    /// `part.not-held` for crew `activity`'s put (#5067): why its part was set down, when it broke off on the way.
    pub(super) fn not_held(&self, activity: Id) -> Refusal {
        match self.set_down_why.get(&activity) {
            Some((why, at)) => refusal(
                "part.not-held",
                format!(
                    "{} holds nothing: its carry broke off and its part was set down ({why}, at {at} µs); next: take \
                     it again (part take <crew> <part>), every carrier at its grip",
                    show(activity)
                ),
            ),
            None => refusal("part.not-held", show(activity)),
        }
    }

    /// The engine carrying each load whose kind `entries` states as its entry says (0.135 C2): `entries` is the
    /// world's kinds, an object of entries, read by [`Stated::read`] (#7136: one that does not read is not carried).
    pub fn with_loads(self, entries: &Arc<Json>) -> Engine {
        let stated = Stated::read(entries);
        self.with_stated(entries, stated)
    }

    /// The engine carrying the loads `stated` read from `entries` (0.135 C2). The entries are kept, so a touch
    /// reaches a seated body at its seat (0.135 E21, [`feet_of`]).
    pub fn with_stated(mut self, entries: &Arc<Json>, stated: Stated) -> Engine {
        self.update_loads(entries, stated);
        self
    }

    /// The engine knowing what the world's facts say of the points their things list, which a start asks
    /// ([`Engine::starting_geometry`]).
    pub fn with_laid(mut self, laid: &Arc<import_eden::FactPlaces>) -> Engine {
        self.laid = Arc::clone(laid);
        self
    }

    /// #8844: a slot's point as the world's entries give it whenever it is asked ([`crate::edit_places::point_of`]),
    /// for a body seated in a place its thing lists no point for: what a give, and the walkers' follower guard, read it
    /// by. It reads the engine's entries as they are then (`seat_entries`), never a copy of them as they were.
    pub fn slot_points(&self) -> Arc<sim::setdown::SlotPoints> {
        let handle = Arc::clone(&self.seat_entries);
        Arc::new(move |t: &Tree, thing, slot| {
            let entries = Arc::clone(&handle.read().unwrap_or_else(|e| e.into_inner()));
            crate::edit_places::point_of(t, &entries, thing, slot)
        })
    }

    /// The rules that say how many hands a thing takes, as the world's kinds and entries give it (#9282).
    pub(crate) fn hand_rules(&self) -> &Rules {
        &self.rules
    }

    /// #9283: the holds a ladder's kind gives it, as the world's entries give them whenever it is asked
    /// ([`crate::edit_places::holds_of`]).
    pub fn kind_holds(&self) -> Arc<sim::links::climb::KindHolds> {
        let handle = Arc::clone(&self.seat_entries);
        Arc::new(move |t: &Tree, link| {
            let entries = Arc::clone(&handle.read().unwrap_or_else(|e| e.into_inner()));
            crate::edit_places::holds_of(t, &entries, link)
        })
    }

    /// The entries [`Engine::slot_points`] reads now: the same allocation until a definition changes them.
    pub(crate) fn place_entries(&self) -> Arc<Json> {
        Arc::clone(&self.seat_entries.read().unwrap_or_else(|e| e.into_inner()))
    }

    pub(super) fn update_loads(&mut self, entries: &Arc<Json>, stated: Stated) {
        let rules = [&mut self.rules, &mut self.activities.rules];
        for (rules, filled) in rules.into_iter().zip(self.held_filled.iter_mut()) {
            held_in_hands(&mut rules.kinds, entries, filled);
        }
        // #9948: what a Soul left behind is put down clear of things that state a size and no boxes.
        self.rules.sizes = replica::tree::Sizes::all(entries);
        self.entries = Arc::clone(entries);
        // #8844: every reader of a seated body's place reads these entries from now on.
        *self.seat_entries.write().unwrap_or_else(|e| e.into_inner()) = Arc::clone(entries);
        // A give reaches a taker seated where the entries put it.
        self.activities.slot_points = Some(self.slot_points());
        self.held_boxes = crate::assembly::held_box_kinds(entries);
        self.closed = crate::assembly::closed_kinds(entries);
        // #5434: the roles apart from their activity's crew, as the entries state them.
        self.activities.set_apart(apart_roles(entries));
        self.activities.set_newer(stated.newer);
        self.activities.set_worked(steps::worked_kinds(entries));
        self.loads = stated.loads;
        self.grips = stated.grips;
        self.hand_overs = stated.hand_overs;
        self.raise_specs = stated.raises;
        self.unread = stated.unread;
    }

    /// #7136: `entry.unread` for a kind whose entry states a load, its grips or a raise that does not read
    /// ([`Stated`]), so its carry, lift, take or raise is refused by that name; any other kind passes.
    pub(crate) fn readable(&self, kind: &str) -> R<()> {
        self.unread.get(kind).map_or(Ok(()), |why| Err(why.clone()))
    }

    /// Missing resting geometry from the same admitted entries the physical load reader uses. Creator definitions
    /// are resolved by their exact full kind first; boot definitions follow the existing adoption policy. Existing
    /// F_SOLIDS (including explicit empty geometry) always wins. Publish these with their prepared map, before a
    /// body observes a new resting placement, and before the first body intent at startup.
    ///
    /// #7496: so do a thing's slot points (F_SLOTS), where it has none and its entry holds things in slots at a point
    /// ([`thing_slot_rows`]): a thing seeded before its entry had them (Eden's washing lines) holds what hangs on it
    /// where its entry says, as one a creator places does (`crate::buildsafe`). Like the solids, they are given at
    /// start and again at every take, seating and lift (`Clock::parts_out`), to any node in the world still without.
    pub fn resting_geometry(&self, tree: &Tree, now: Micros) -> R<Vec<Effect>> {
        self.resting(tree, now, false)
    }

    /// The resting geometry a world records at start-up ([`Engine::resting_geometry`]), and, at start-up only, the
    /// points of the places its entry has beside those a thing lists ([`added_slot_rows`]: a release added them), and what
    /// a slot of several holds at its one point stood at the slot's places ([`Engine::seated_apart`], #7748). A take,
    /// a seating or a lift while the world runs gives the geometry alone: what it seats chose its place already. One that
    /// somebody put down before its kind's entry listed its boxes gets those ([`standing`], #11384).
    pub fn starting_geometry(&self, tree: &Tree, now: Micros) -> R<Vec<Effect>> {
        self.resting(tree, now, true)
    }

    /// #9440: asked at every lift, seating and set-down, so it looks up each kind once and only for a thing without
    /// its boxes or its slot points; nothing it looks up outlives the call but the joined-part rule ([`Resting`]).
    pub(super) fn resting(&self, tree: &Tree, now: Micros, start: bool) -> R<Vec<Effect>> {
        use sim::ground::scene::{F_SLOTS, F_SOLIDS};
        let mut effects = Vec::new();
        // The things without one of the two, in the order of their ids.
        let mut without: Vec<(Id, Handle)> = Vec::new();
        let mut stack = vec![tree.root()];
        while let Some(h) = stack.pop() {
            let Some(n) = tree.node(h) else { continue };
            let f = n.fields();
            // At a start, one that lists places too: its entry may have more by now ([`added_slot_rows`]).
            if !f.contains_key(&F_SOLIDS) || !f.contains_key(&F_SLOTS) || start {
                without.push((n.id(), h));
            }
            stack.extend(tree.children(h).unwrap_or(&[]));
        }
        without.sort_unstable_by_key(|w| w.0);
        // The kinds the world's history defines: a start-written definition admits its kind whether or not these
        // rules name it yet (serve's walk map is projected before `added_kinds` names it, the writer after, #7101).
        let written: std::cell::OnceCell<std::collections::BTreeSet<String>> = Default::default();
        let written = |kind: &str| {
            let all = written.get_or_init(|| {
                let defined = replica::kinds::defined::nodes(tree).into_iter();
                defined.map(|(_, full, _)| full).collect()
            });
            all.contains(kind)
        };
        // The entries by the kind each states, the first of a kind.
        let mut stated: BTreeMap<&str, &Json> = BTreeMap::new();
        for (_, e) in self.entries.obj().unwrap_or(&[]) {
            if let Some(kind) = e.get("kind").and_then(Json::str) {
                stated.entry(kind).or_insert(e);
            }
        }
        let mut kinds: BTreeMap<&str, Option<KindRest>> = BTreeMap::new();
        let mut given: BTreeMap<Id, Value> = BTreeMap::new();
        let mut outdated = Vec::new();
        let nodes: Vec<_> = without
            .into_iter()
            .filter_map(|(id, h)| Some((id, h, tree.node(h)?)))
            .collect();
        for (id, h, node) in &nodes {
            let (id, fields) = (*id, node.fields());
            let (has_solids, has_slots) = (
                fields.contains_key(&F_SOLIDS),
                fields.contains_key(&F_SLOTS),
            );
            let kind = node.kind().as_str();
            let rest = kinds.entry(kind).or_insert_with(|| {
                let exact = replica::kinds::defined::entry_named(tree, kind);
                let entry = exact.map(std::borrow::Cow::Owned).or_else(|| {
                    // Restored creator definitions are admitted by their exact stored record, independently of
                    // the boot catalogue. Only the catalogue fallback requires a boot/import rule.
                    if !self.rules.kinds.contains_key(kind) && !written(kind) {
                        return None;
                    }
                    stated
                        .get(plain(kind))
                        .map(|e| std::borrow::Cow::Borrowed(*e))
                })?;
                Some(KindRest {
                    solids: sim::ground::scene::solids_for_entry(&entry),
                    slots: thing_slot_rows(&entry),
                    pointed: match start {
                        true => replica::tree::Sizes::of(&entry).pointed,
                        false => BTreeSet::new(),
                    },
                    entry,
                })
            });
            let Some(rest) = rest else { continue };
            let mut sets = Vec::new();
            // #12015: one that a start left without boxes, since they would shut something in, stays so where it stands
            // while the world runs. Taken away from there it gets them, and is marked no more.
            let held_back = !start && sim::borders::held_back(fields);
            // #7101: as a placement reads it: a thing walked by its own stair (its entry's, or the one its facts
            // seeded), shaped, or holding parts rests with no box from its entry.
            if !has_solids
                && (!held_back || self.in_hands(tree, *h))
                && let Some(solids) = rest
                    .solids
                    .as_ref()
                    .map_err(|detail| refusal("part.geometry", detail.clone()))?
                && !crate::buildsafe::rests_unboxed(
                    &rest.entry,
                    fields,
                    &self.resting.structure(&self.entries),
                )
                && !crate::buildsafe::walked_by_own_stair(tree, *h, &rest.entry)
            {
                sets.push((F_SOLIDS, solids.clone()));
                if held_back {
                    sets.push((sim::decks::F_LAID, Value::Uint(0)));
                }
            }
            if !has_slots
                && let Some(rows) = &rest.slots
                && import_eden::entry_name(kind, fields) == plain(kind)
            {
                given.insert(id, rows.clone());
                sets.push((F_SLOTS, rows.clone()));
            }
            if start
                && has_slots
                && let Some(rows) = &rest.slots
            {
                let of = KindPlaces {
                    kind,
                    entry: &rest.entry,
                    pointed: &rest.pointed,
                    rows,
                    laid: self.laid.kinds.get(plain(kind)),
                };
                // Whatever is not known as a thing is taken for a body, which nothing moves at a start.
                let body = |k: &str| self.rules.kinds.get(k).is_none_or(|k| k.owner != "thing");
                let within = |n: u64| {
                    let children = tree.children(*h).unwrap_or(&[]).iter();
                    let there =
                        children.filter_map(|c| tree.node(*c).filter(|c| c.slot() == Some(n)));
                    there.map(|c| body(c.kind().as_str())).max()
                };
                let seeded = self.laid.things.contains(&id);
                if let Some(rows) = added_slot_rows(&of, fields, seeded, &within) {
                    given.insert(id, rows.clone());
                    sets.push((F_SLOTS, rows));
                }
            }
            // #11384: one that was put down before its kind's entry listed its boxes.
            if start && has_solids {
                let rows = given.get(&id).or_else(|| fields.get(&F_SLOTS));
                outdated.extend(self.outdated((id, kind), &rest.entry, fields, rows));
            }
            if sets.is_empty() {
                continue;
            }
            effects.push(crate::carrier::entry(
                tree,
                id,
                sets.into_iter()
                    .map(|(field, to)| replica::effects::Change::Set {
                        node: id,
                        field,
                        to,
                        by: None,
                    })
                    .collect(),
                now,
                Cause::World,
                Actor::World,
            )?);
        }
        if start {
            let (real, kept) = self.real_boxes(tree, outdated, now)?;
            // The maps ask at 0, the log at the world's own time: so a start says it once.
            if let Some(said) = standing::said(real.len(), &kept).filter(|_| now > 0) {
                println!("{said}");
            }
            effects.extend(real);
            effects.extend(self.seated_apart(tree, &given, now)?);
        }
        Ok(effects)
    }

    /// Whether a body holds the node `h`, itself or in what it holds.
    pub(super) fn in_hands(&self, tree: &Tree, h: Handle) -> bool {
        let up = |h: &Handle| tree.node(*h)?.parent().and_then(|p| tree.handle(p));
        std::iter::successors(up(&h), up).any(|h| {
            let kind = tree
                .node(h)
                .and_then(|n| self.rules.kinds.get(n.kind().as_str()));
            kind.is_some_and(|k| k.owner == "family")
        })
    }

    /// #7748: what a slot of several holds at its one point (seeded so, or held before the slot named its places)
    /// stands at the slot's free places, turned as the slot hangs it: the world's one choice
    /// (`sim::ground::scene::slot_spot`), as a creator's place and a Soul's put take it. A holder already at one of the
    /// slot's places keeps it, the first at each; a holder a creator stood elsewhere in the slot keeps its spot. `given`
    /// are the slots fields given this start, before the tree holds them.
    fn seated_apart(
        &self,
        tree: &Tree,
        given: &BTreeMap<Id, Value>,
        now: Micros,
    ) -> R<Vec<Effect>> {
        use replica::pose::{Frame, Pose, Support};
        use sim::ground::scene::{F_SLOTS, same_spot, slot_has_places, slot_spot, slot_spots};
        let mut effects = Vec::new();
        for (id, node) in tree.to_state().nodes {
            let Some(slots) = given.get(&id).or_else(|| node.fields.get(&F_SLOTS)) else {
                continue;
            };
            let Some(h) = tree.handle(id) else { continue };
            let mut by_slot: BTreeMap<u64, Vec<(Id, Pose)>> = BTreeMap::new();
            for c in tree.children(h).unwrap_or(&[]) {
                let Some(n) = tree.node(*c) else { continue };
                // Only a thing that holds nothing of its own, of a kind the world's rules know as a thing: never a
                // body, nor anything a body or another thing is in. Those keep their pose, left to the judged paths
                // (a put, a seating, a creator's place), which check support, reach and what they would cut off.
                let plain_thing = self
                    .rules
                    .kinds
                    .get(n.kind().as_str())
                    .is_some_and(|k| k.owner == "thing")
                    && tree.children(*c).is_none_or(<[_]>::is_empty);
                if let (Some(k), Some(p)) = (n.slot(), n.place())
                    && plain_thing
                    && slot_has_places(slots, k)
                {
                    by_slot.entry(k).or_default().push((
                        n.id(),
                        Pose {
                            frame: Frame {
                                node: id,
                                slot: Some(k),
                            },
                            position: p.position,
                            orientation: p.orientation,
                            support: Support::Slot,
                        },
                    ));
                }
            }
            for (k, holders) in by_slot {
                let Some((spots, _)) = slot_spots(slots, k) else {
                    continue;
                };
                let mut taken: Vec<Vec3> = Vec::new();
                let mut moved = Vec::new();
                for (child, pose) in holders {
                    let at_place = spots.iter().any(|s| same_spot(*s, pose.position));
                    if at_place && !taken.iter().any(|t| same_spot(*t, pose.position)) {
                        taken.push(pose.position);
                    } else if pose.position == Vec3::ZERO || at_place {
                        moved.push((child, pose));
                    }
                }
                for (child, from) in moved {
                    let Some((position, turn)) = slot_spot(slots, k, &taken) else {
                        break;
                    };
                    taken.push(position);
                    let to = Pose {
                        position,
                        orientation: turn,
                        ..from
                    };
                    effects.push(crate::carrier::entry(
                        tree,
                        child,
                        vec![replica::effects::Change::Reparent {
                            node: child,
                            from: from.frame,
                            pose: to,
                        }],
                        now,
                        Cause::World,
                        Actor::World,
                    )?);
                }
            }
        }
        Ok(effects)
    }

    /// Whom the agreed activities wait for (#8136), for [`Engine::at_own`].
    pub fn agreed_members(&self) -> BTreeSet<Id> {
        self.activities.agreed_members()
    }

    /// Whether an agreed activity may begin at the next tick (#8136): the world doesn't sleep before it has looked.
    pub fn agreed_free(&self, c: &Controller) -> bool {
        self.activities.agreed_free(c)
    }

    /// The earliest due time of the activities and the boats on their loops (O2: when a sleeping world must be up).
    pub fn next_due(&self) -> Option<Micros> {
        // B10: an unstarted activity's expiry is due too, so a sleeping world wakes to end it.
        match (self.due.next_due(), self.activities.next_expiry()) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    #[cfg(test)]
    pub(crate) fn test_fitting(&mut self, asm: crate::assembly::Assembly, key: Id, load: Load) {
        self.asm = Some(asm);
        self.set_held.insert(key, (load, None, false));
    }

    #[cfg(test)]
    pub(crate) fn test_fit_written(&mut self, key: Id, step: crate::assembly::Step) {
        self.asm.as_mut().unwrap().written(key, step, true);
    }
}
