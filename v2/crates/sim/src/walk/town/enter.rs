//! A new town checked and put in the old one's place, and its entrance.

use super::*;

impl Town {
    /// Whether setting `field` on `node` of `tree` sets a thing's words ([`replica::fields::sets_words`]).
    pub(super) fn words(tree: &Tree, node: Id, field: u64) -> bool {
        tree.handle(node)
            .and_then(|h| tree.node(h))
            .is_some_and(|n| replica::fields::sets_words(n.fields(), field))
    }

    /// The sets of `part` that set a thing's words in `tree` ([`Town::words`]), `(node, field)`: the one predicate both
    /// [`Town::prerequisites`] and [`Town::install_then`] leave words out by (#7607).
    pub(super) fn word_sets(tree: &Tree, part: &Part) -> BTreeSet<(Id, u64)> {
        part.effects
            .iter()
            .filter_map(|e| match &e.body {
                replica::effects::Body::Changes(cs) => Some(cs),
                _ => None,
            })
            .flatten()
            .filter_map(|c| match &c.change {
                replica::effects::Change::Set { node, field, .. }
                    if Self::words(tree, *node, *field) =>
                {
                    Some((*node, *field))
                }
                _ => None,
            })
            .collect()
    }

    /// Retain only the part's referenced nodes and their ancestry, before applying it to canonical facts.
    /// Installation projects absent nodes in the same transaction as the part. Existing nodes are never repaired:
    /// their frames must accept the retained transfers/motions, and independent door writes remain untouched.
    pub(super) fn prerequisites(tree: &Tree, part: &Part) -> Vec<replica::effects::Effect> {
        use replica::effects::{Body, Change, ChangeRec, Effect, Envelope, Rest, TransferRec};
        use replica::pose::{HandOff, Pose};
        let mut refs = BTreeSet::new();
        for effect in &part.effects {
            // #7581: a thing's words move, support and seat nothing: an effect that only sets them needs no projection.
            if let Body::Changes(cs) = &effect.body
                && cs.iter().all(|c| {
                    matches!(&c.change, Change::Set { node, field, .. } if Self::words(tree, *node, *field))
                })
            {
                continue;
            }
            refs.insert(effect.envelope.node);
            match &effect.body {
                Body::Changes(cs) => {
                    for c in cs {
                        match &c.change {
                            Change::Create { pose, kind, .. } => {
                                refs.insert(pose.frame.node);
                                // A kind the world defines in its history: its definition, which a town built before
                                // a start wrote it lacks (the kinds a release added, #6802).
                                if let Some(d) = Self::definition_of(tree, kind) {
                                    refs.insert(d);
                                }
                            }
                            Change::Set { node, field, .. } if Self::words(tree, *node, *field) => {
                            }
                            Change::Remove { node }
                            | Change::Set { node, .. }
                            | Change::Rows { node, .. } => {
                                refs.insert(*node);
                            }
                            Change::Reparent { node, from, pose } => {
                                refs.extend([*node, from.node, pose.frame.node]);
                            }
                            Change::Motion(m) => {
                                refs.extend([m.node, m.pose.frame.node]);
                            }
                            Change::Link { ends, .. } => {
                                refs.extend(ends);
                            }
                            Change::Unlink { link } => {
                                if let Some((_, ends, ..)) = tree.link(*link) {
                                    refs.extend(ends);
                                }
                            }
                        }
                    }
                }
                Body::Transfer(TransferRec::Leave { node, pose, .. }) => {
                    refs.extend([*node, pose.frame.node]);
                }
                _ => {}
            }
        }
        let mut nodes = BTreeMap::new();
        for id in refs {
            let mut at = tree.handle(id);
            while let Some(node) = at.and_then(|h| tree.node(h)) {
                let Some(parent) = node.parent() else {
                    break;
                };
                if nodes.contains_key(&node.id()) {
                    break;
                }
                let Some(place) = node.place() else {
                    break;
                };
                let pose = Pose {
                    frame: Frame {
                        node: parent,
                        slot: node.slot(),
                    },
                    position: place.position,
                    orientation: place.orientation,
                    support: place.support,
                };
                let mut cs = vec![ChangeRec {
                    change: Change::Create {
                        node: node.id(),
                        kind: node.kind().clone(),
                        pose,
                        audience: node.audience(),
                        fields: node.fields().clone(),
                    },
                    rest: Rest::new(),
                }];
                if let Some(m) = node.moved() {
                    cs.push(ChangeRec {
                        change: Change::Motion(HandOff {
                            node: node.id(),
                            at: m.at,
                            from: m.owner,
                            to: m.owner,
                            pose,
                            linear: m.linear,
                            angular: m.angular,
                        }),
                        rest: Rest::new(),
                    });
                }
                nodes.insert(
                    node.id(),
                    (
                        node.depth(),
                        Effect {
                            envelope: Envelope {
                                sequence: 0,
                                at: 0,
                                cause: Cause::World,
                                actor: Actor::World,
                                audience: node.audience(),
                                node: parent,
                            },
                            body: Body::Changes(cs),
                            events: None,
                            rest: Rest::new(),
                        },
                    ),
                );
                at = tree.handle(parent);
            }
        }
        let mut nodes: Vec<_> = nodes.into_values().collect();
        nodes.sort_by_key(|(depth, _)| *depth);
        nodes.into_iter().map(|(_, effect)| effect).collect()
    }

    /// Keep an active landing on the prepared dry cut, including a point
    /// on a square edge. The controller owns the endpoint until it lands.
    pub fn check_landings(&self, r: &Rebuilt, c: &Controller) -> Result<(), Refusal> {
        let square = |v: i64| v.div_euclid(crate::ground::SQUARE * 1000) as i32;
        let cells = |v: i64| square(v.saturating_sub(1))..=square(v);
        for (size, p, height) in c.dry_landings(self.ground) {
            let b = r.after.classes.get(&size).unwrap_or(&r.after);
            let xz = [p.x, p.z];
            let held = b.size == size
                && cells(p.x).any(|x| {
                    cells(p.z).any(|z| {
                        b.square((x, z))
                            .is_some_and(|s| exits::piece_of(s, p).is_some())
                    })
                });
            let cut = &b.open;
            if !held || !cut.headroom.permits(cut.tops.as_deref(), height, xz, xz) {
                return Err(refusal("edit.body-support-changed", "landing blocked"));
            }
        }
        Ok(())
    }

    /// Lookup-only preflight before the caller commits the same prepared map and part.
    pub fn check_install(&self, r: &Rebuilt) -> Result<(), Refusal> {
        if !r.classes.keys().eq(self.classes.keys()) {
            return Err(refusal(
                "body-class-unprepared",
                "class geometry changed since preparation",
            ));
        }
        Installing::check(
            &self.map,
            &self.link_at,
            &self.buildings,
            self.ground,
            &r.fresh,
        )?;
        for (size, (fresh, _)) in &r.classes {
            let g = &self.classes[size];
            Installing::check(&g.map, &g.link_at, &g.buildings, self.ground, fresh)?;
        }
        Ok(())
    }

    /// On the tick `part` commits: commits it through the zone's one write, its effects numbered from the zone's next
    /// sequence (doors may have opened since it was checked), and installs the ground `r` built for it, in the same
    /// call: the whole ground swapped in, or each building read again replaced on the map. The walks planned on the
    /// changed ground are listed in [`Town::stale`], and the lines of corners on it are dropped. A refused part
    /// installs nothing.
    pub fn install(&mut self, r: Rebuilt, part: &Part) -> Result<(), Refusal> {
        self.install_then(&mut Some(r), part, || Ok(())).map(drop)
    }

    /// The ground the installs cut again since the last call (#8794).
    pub fn take_recut(&mut self) -> Recut {
        std::mem::take(&mut self.recut)
    }

    /// The ground the installs cut again since this was last called (#12300): asked as each part's place classes are sent
    /// to be judged, so it is the part's own cut, [`Town::take_recut`]'s being the tick's.
    pub fn take_cut_here(&mut self) -> Recut {
        std::mem::take(&mut self.cut_here)
    }

    /// Whether an install cut ground again since [`Town::take_recut`] was last called.
    pub fn was_recut(&self) -> bool {
        !self.recut.is_empty()
    }

    /// The world wrote `part` without its ground: somebody who holds it had no place there. The ground stays as it was
    /// where the part's things were, and where they are now, until the next change, which cuts it there too (#9242).
    pub fn left_behind(&mut self, part: &Part) {
        let behind = Arc::make_mut(&mut self.basis.behind);
        for n in changed(&self.tree, part) {
            let held = self
                .tree
                .handle(n)
                .and_then(|h| self.tree.node(h)?.parent());
            behind.entry(n).or_insert(held);
        }
        behind.remove(&self.ground);
    }

    /// `part`, one that was read from its bytes ([`Part::read`]), and the ground made ready for it put in place.
    /// All map and tree input checks precede the paired live write. Its refusal rolls the town tree back;
    /// its success leaves only installation of already checked geometry, with no fallible input check.
    /// `ground` is taken by a success alone: a refusal leaves it with the caller, who may let go of it off its clock. A
    /// success gives back what the ground was read from until now, for the same (#10130).
    pub fn install_then<T>(
        &mut self,
        ground: &mut Option<Rebuilt>,
        part: &Part,
        commit: impl FnOnce() -> Result<T, Refusal>,
    ) -> Result<(T, Left), Refusal> {
        let Some(r) = ground.as_ref() else {
            return Err(refusal("edit.stale", "the prepared ground is taken"));
        };
        // What the threads' route searches found joins the map before it changes (N17b): no scratch outlives its map.
        self.keep_scratches();
        self.check_install(r)?;
        let mut p = part.clone();
        let mut effects: Vec<_> = r
            .prerequisites
            .iter()
            .filter(|e| {
                let replica::effects::Body::Changes(cs) = &e.body else {
                    unreachable!()
                };
                let replica::effects::Change::Create { node, .. } = &cs[0].change else {
                    unreachable!()
                };
                self.tree.handle(*node).is_none()
            })
            .cloned()
            .collect();
        // #7581: a word set on a node the town neither holds nor is given is not the town's: it is left out, so it
        // never projects the node or judges where it sits.
        let given: BTreeSet<Id> = effects
            .iter()
            .chain(&p.effects)
            .flat_map(|e| match &e.body {
                replica::effects::Body::Changes(cs) => cs.as_slice(),
                _ => &[],
            })
            .filter_map(|c| match &c.change {
                replica::effects::Change::Create { node, .. } => Some(*node),
                _ => None,
            })
            .collect();
        let has = |n: &Id| self.tree.handle(*n).is_some() || given.contains(n);
        // #7607: by the predicate the prerequisites were judged by (a thing's words, never an activity's members), and
        // only an effect this leaves with no change goes: one that had none keeps its place.
        let mut emptied = Vec::with_capacity(p.effects.len());
        let mut whole = true;
        for e in &mut p.effects {
            let mut gone = false;
            if let replica::effects::Body::Changes(cs) = &mut e.body {
                let had = cs.len();
                cs.retain(|c| match &c.change {
                    replica::effects::Change::Set { node, field, .. } => {
                        has(node) || !r.words.contains(&(*node, *field))
                    }
                    _ => true,
                });
                whole &= cs.len() == had;
                gone = had > 0 && cs.is_empty();
            }
            emptied.push(gone);
        }
        let mut gone = emptied.into_iter();
        p.effects.retain(|_| !gone.next().unwrap_or(false));
        let copied = effects.len();
        effects.append(&mut p.effects);
        p.effects = effects;
        for (k, e) in p.effects.iter_mut().enumerate() {
            e.envelope.sequence = self.doors.next + k as u64;
        }
        // The part was read from its bytes: whole, and with nothing before it, it reads back as itself under the town's
        // numbers. So it is taken as it is, and the clock doesn't write a land edit's rows out and read them back once
        // more (#10541). A debug build does, and compares.
        let again = |p: &Part| {
            let bytes = encode(&p.to_value()).map_err(|e| refusal("encoding", e.to_string()))?;
            Part::read(&bytes)
        };
        if copied > 0 || !whole {
            p = again(&p)?;
        } else {
            debug_assert!(
                again(&p).is_ok_and(|read| {
                    (&read.header, &read.effects, &read.rest) == (&p.header, &p.effects, &p.rest)
                }),
                "a part taken as it is reads back otherwise"
            );
        }
        // #7607: the nodes copied in are the world's, as it admitted them: applied, not judged again; the part's own
        // effects are committed with the map's rules.
        let committed = self.tree.commit_copied_then(
            &self.doors.header,
            &p,
            copied,
            &self.doors.rules,
            commit,
        )?;
        self.doors.next += p.effects.len() as u64;
        let Some(Rebuilt {
            mut touched,
            versions,
            fresh,
            classes,
            after,
            ..
        }) = ground.take()
        else {
            unreachable!("read above")
        };
        for scratch in &mut self.scratches {
            scratch.other.clear();
        }
        self.spots.invalidate_geometry();
        // A change that cuts squares again changes the open ground there only (and the buildings read again): the
        // squares any class cut again (S13b: a larger body's cut reaches further); all of it when a class was built whole.
        // The floors of every building read again are changed ground, those read again only with one that shares a step
        // with them as well (#7076): they are put on the map again.
        for f in std::iter::once(&fresh).chain(classes.values().map(|(f, _)| f)) {
            if let Fresh::Buildings(bs) | Fresh::Squares(_, _, bs) = f {
                touched.extend(bs.iter().flat_map(|(b, _)| b.floors.keys().copied()));
            }
        }
        let cut: Option<BTreeSet<(i32, i32)>> = fresh.cut().and_then(|first| {
            let mut cut: BTreeSet<_> = first.collect();
            for (f, _) in classes.values() {
                match f {
                    Fresh::Whole(_) => return None,
                    _ => cut.extend(f.cut().into_iter().flatten()),
                }
            }
            Some(cut)
        });
        let ground = self.ground;
        for recut in [&mut self.recut, &mut self.cut_here] {
            let floors = touched.iter().copied().filter(|n| *n != ground);
            recut.floors.extend(floors);
            match &cut {
                Some(cut) => recut.squares.extend(cut),
                None => recut.whole |= touched.contains(&ground),
            }
        }
        let mut left = Left::default();
        for (size, (f, _)) in classes {
            let (Some(g), Some(b)) = (self.classes.get_mut(&size), after.classes.get(&size)) else {
                unreachable!("check_install matched the prepared classes");
            };
            Installing::of(g).put(ground, (f, b.clone()), &versions, &mut left);
        }
        Installing {
            map: &mut self.map,
            surfaces: &mut self.surfaces,
            buildings: &mut self.buildings,
            basis: &mut self.basis,
            link_at: &mut self.link_at,
            passages: &mut self.passages,
            square_pieces: &mut self.square_pieces,
        }
        .put(ground, (fresh, after), &versions, &mut left);
        self.versions = versions;
        // The wet surfaces follow the map's wet pieces (#3225).
        if self.water.built {
            self.water
                .cut(&self.map, ground, self.basis.open.terrain.as_ref());
        }
        // How far along its squares a walk first reaches a square cut again (0: where it starts), if it does.
        let reaches = |who: &Id| match &cut {
            None => Some(0),
            Some(cut) => self
                .planned_squares
                .get(who)
                .and_then(|s| s.iter().position(|q| cut.contains(q))),
        };
        let changed = |n: &Id| touched.contains(n) && (*n != ground || cut.is_none());
        let mut stale = Vec::new();
        for (&who, planned) in &self.planned {
            let mut rank = None;
            for (k, (n, _)) in planned.iter().enumerate() {
                if changed(n) {
                    rank = Some(k);
                    break;
                }
                if *n == ground
                    && touched.contains(n)
                    && let Some(r) = reaches(&who)
                {
                    rank = Some(k + r);
                    break;
                }
            }
            if let Some(rank) = rank {
                stale.push((who, rank));
            }
        }
        for (who, rank) in stale {
            let r = self.stale.entry(who).or_insert(rank);
            *r = (*r).min(rank);
        }
        // A line of corners on the open ground is dropped when it runs within a metre of a square cut again.
        let sq = crate::ground::SQUARE * 1000;
        let near: Vec<[i64; 4]> = cut
            .iter()
            .flatten()
            .map(|&(i, j)| {
                let (x, z) = (i64::from(i) * sq, i64::from(j) * sq);
                [
                    x - 1_000_000,
                    z - 1_000_000,
                    x + sq + 1_000_000,
                    z + sq + 1_000_000,
                ]
            })
            .collect();
        let crosses = |l: &Line| {
            l.points.windows(2).any(|w| {
                let b = [
                    w[0][0].min(w[1][0]),
                    w[0][1].min(w[1][1]),
                    w[0][0].max(w[1][0]),
                    w[0][1].max(w[1][1]),
                ];
                near.iter().any(|n| overlap(*n, b))
            })
        };
        self.lines.retain(|(_, l)| {
            !(changed(&l.node) || (l.node == ground && touched.contains(&ground) && crosses(l)))
        });
        Ok((committed, left))
    }

    /// The route map, each node's surface, the buildings and the basis for a rebuild, read from `tree` at `versions`.
    pub(super) fn assemble_for(
        tree: &Tree,
        ground: Id,
        versions: &Versions,
        size: Size,
        threads: usize,
        room: bool,
    ) -> Result<Assembled, String> {
        // One cut of the open ground and one read of its buildings, shared with the map (S5, 0.133): the squares cut
        // on at most `threads` threads, and the buildings the map read, in the same order as reading them again gave.
        let open = OpenGround::of(tree, ground, size.radius_mm())?;
        // The terrain, read once: the surface, the basis and the index share it (M15, #5514).
        let terrain = open.terrain().cloned().map(Arc::new);
        // The index of the open ground's children reads the terrain alone; the tops a body walks on come from the
        // ground cover it finds, as a local edit's do ([`Town::recut`]). It reads nothing the cut makes, so a start
        // reads it beside the cut (#7618: a quarter second of every start). A thread of its own does not see
        // `scene::without_under_boxes`' flag, which is per thread; nor did the cut's threads before it. Its only
        // callers are checks that cut one floor or the open ground on the calling thread, never a town on threads.
        let (cuts, index) = if threads > 1 {
            std::thread::scope(|s| {
                let index = crate::threads::part(s, || Index::of(tree, ground, terrain.clone()));
                let cuts = open.cut_all(threads);
                (cuts, index.join())
            })
        } else {
            (
                open.cut_all(threads),
                Index::of(tree, ground, terrain.clone()),
            )
        };
        let index = index?;
        let tops = terrain
            .as_ref()
            .map(|t| Arc::new(t.with_tops(&index.tops())));
        // The map and the open ground's own surface, from the same cut: on two threads when it may fan out.
        let headroom = Arc::new(open.headroom().clone());
        let ground_of = || {
            let (mut pieces, mut meets, mut squares) = (Vec::new(), Vec::new(), BTreeMap::new());
            let mut square_pieces = BTreeMap::new();
            let mut square_flags = BTreeMap::new();
            for ((i, j), p) in &cuts {
                let (i, j) = (*i, *j);
                let first = pieces.len() as u32;
                square_flags.insert((i, j), open.on_terrain(&p.pieces));
                square_pieces.insert((i, j), (first..first + p.pieces.len() as u32).collect());
                squares.insert((i, j), Arc::new(p.pieces.clone()));
                pieces.extend(p.pieces.iter().cloned());
                meets.extend(p.meets.iter().cloned().map(|m| ((i, j), m)));
            }
            let on = open.on_terrain(&pieces);
            let mut surface = Surface::new(ground, pieces);
            if let Some(t) = &tops {
                surface = surface.on_terrain_shared(Arc::clone(t), on);
            }
            surface.set_headroom(&headroom);
            (surface, meets, squares, square_pieces, square_flags)
        };
        let map_of = || {
            Map::build_cut(
                tree,
                ground,
                size,
                &|n| versions.of(n),
                &open,
                tops.as_deref(),
                &cuts,
                threads,
                room,
            )
        };
        let (built, ground_part) = if threads > 1 {
            std::thread::scope(|s| {
                let part = crate::threads::part(s, ground_of);
                let built = map_of();
                (built, part.join())
            })
        } else {
            (map_of(), ground_of())
        };
        let (map, mut read, joins) = built?;
        let (surface, meets, squares, square_pieces, square_flags) = ground_part;
        let mut surfaces = BTreeMap::new();
        let gdoors = ground_doors(tree, ground)?;
        surfaces.insert(ground, surface);
        // The map's reads end with the open ground's gates (its `of_ground`).
        let gates = read.pop().ok_or("the map read no open ground")?;
        let mut buildings = read;
        for b in &buildings {
            for (&floor, (_, patch)) in &b.floors {
                surfaces.insert(floor, Surface::new(floor, patch.pieces.clone()));
            }
        }
        // The open ground's own links: gates in walls and fences (the map read them with the same doorways).
        let known: BTreeMap<Id, BTreeSet<Id>> = buildings
            .iter()
            .map(|b| (b.thing, b.links.iter().map(|l| l.id).collect()))
            .collect();
        buildings.push(gates);
        let mut joined = BTreeSet::new();
        // The map's joins: its reads, gates last, are this list (S5).
        for (i, l) in joins {
            joined.insert(buildings[i].thing);
            let far = l.ends.iter().flatten().map(|e| e.floor);
            joined.extend(far.filter_map(|f| {
                let owner = buildings.iter().find(|b| b.floors.contains_key(&f))?;
                Some(owner.thing)
            }));
            buildings[i].join(l);
        }
        let reach = buildings
            .iter()
            .filter(|b| b.thing != ground)
            .filter_map(|b| Some((b.thing, reach(b)?)))
            .collect();
        let ends = buildings
            .iter()
            .filter(|b| b.thing != ground)
            .filter_map(|b| Some((b.thing, ground_ends(b, ground, size.radius_mm())?)))
            .collect();
        let steps = buildings
            .iter()
            .filter(|b| b.thing != ground)
            .map(|b| (b.thing, loose_steps(b)))
            .filter(|(_, s)| !s.is_empty())
            .collect();
        let crossed = (buildings.iter().filter_map(crossings)).collect();
        let asked = (buildings.iter().filter(|b| b.thing != ground))
            .map(|b| (b.thing, Arc::clone(&b.asked)))
            .collect();
        let basis = Basis {
            layout: Arc::new(SurfaceLayout {
                count: surfaces[&ground].pieces().len() as u32,
                squares: square_pieces.clone(),
            }),
            flags: Arc::new(square_flags),
            floors: Arc::new(
                surfaces
                    .iter()
                    .filter(|(id, _)| **id != ground)
                    .map(|(&id, s)| (id, Arc::new(s.clone())))
                    .collect(),
            ),
            size,
            room,
            classes: BTreeMap::new(),
            index,
            open: Arc::new(OpenCut {
                apart: open.apart(),
                headroom,
                squares,
                meets,
                doors: gdoors,
                terrain,
                tops,
            }),
            known: Arc::new(known),
            reach: Arc::new(reach),
            ends: Arc::new(ends),
            steps: Arc::new(steps),
            crossed: Arc::new(crossed),
            asked: Arc::new(asked),
            joined: Arc::new(joined),
            behind: Arc::default(),
        };
        Ok((map, surfaces, buildings, basis, square_pieces))
    }

    /// The ground-level floor (level 0) of a building on the open ground that holds the entry point `at` (µm, the
    /// open ground's frame) for today's walking body and has an open way to the open ground (an unblocked link with an
    /// end on each), with the point in that floor's frame: where births go when the open ground round an entry holds
    /// no place (verdelis-eden's dome garden covers its entry at (0, 0), and the open ground is cut out under it). A
    /// floor above the ground and a sealed one are never taken. `None` when no such floor holds it.
    pub fn entry_floor(&self, at: Vec3) -> Option<(Id, Vec3)> {
        let holds = |node: Id, p: Vec3| {
            self.surfaces.get(&node).is_some_and(|s| {
                s.place(node, Frame { node, slot: None }, p, Quat::IDENTITY)
                    .is_ok()
            })
        };
        let ground = self.ground;
        self.buildings.iter().find_map(|b| {
            let p = crate::links::back(&b.place, at).ok()?;
            b.floors.iter().find_map(|(&node, &(level, _))| {
                let out = b.links.iter().any(|l| {
                    l.blocked.is_none()
                        && matches!(&l.ends, [Some(x), Some(y)]
                            if (x.floor == node && y.floor == ground) || (y.floor == node && x.floor == ground))
                });
                (level == 0 && out && holds(node, p)).then_some((node, p))
            })
        })
    }

    /// Sets the world's entry, where Souls are born (`at`, µm, the open ground's frame): the main ground is the part
    /// that holds it, and dry ground no walk from there reaches is sealed off ([`crate::mover::Floors::sealed`]), for
    /// each body size on its own map. Taken on dry ground: the open ground at `at`, else the floor that holds it
    /// ([`Town::entry_floor`], where births go then), else the open ground's nearest dry point to it. With none, no
    /// entry is known and no ground is sealed. Never chosen by size: a small island's dry ground in a large sea is the
    /// main ground when the entry is on it.
    pub fn set_entry(&mut self, at: Vec3) {
        self.entry = self.entry_from(at);
    }

    /// The world's entry as a start on this ground takes it ([`Town::set_entry`]) from the one another town of the same
    /// world took: where that is still dry, itself. A thing put on the very place moves it to the nearest dry one, so
    /// what is sealed off is still told apart.
    pub fn enter_anew(&mut self, entry: Option<(Id, Vec3)>) {
        self.entry = entry.and_then(|(node, at)| {
            if self.map.spot_near(node, at, AT_EDGE).is_some() {
                return Some((node, at));
            }
            let on_ground = |b: &Building| {
                let floor = b.floors.contains_key(&node);
                floor.then(|| b.place.point(at).ok()).flatten()
            };
            let at = if node == self.ground {
                Some(at)
            } else {
                self.buildings.iter().find_map(on_ground)
            };
            self.entry_from(at?)
        });
    }

    fn entry_from(&self, at: Vec3) -> Option<(Id, Vec3)> {
        let ground = self.ground;
        let dry = |node: Id, p: Vec3| self.map.spot_near(node, p, AT_EDGE).is_some();
        if dry(ground, at) {
            Some((ground, at))
        } else if let Some((node, p)) = self.entry_floor(at).filter(|&(n, p)| dry(n, p)) {
            Some((node, p))
        } else {
            self.surfaces.get(&ground).and_then(|s| {
                s.nearest_where(at, &|p| dry(ground, p))
                    .map(|(_, p)| (ground, p))
            })
        }
    }

    /// The world's entry as another town of the same world took it ([`Town::entry`]): for a copy its places are filed on
    /// off the clock, so ground sealed off there is sealed off here.
    pub fn enter(&mut self, entry: Option<(Id, Vec3)>) {
        self.entry = entry;
    }

    /// Whether a body of `size` may walk from `at` (µm, `node`'s frame) to the open ground somewhere, on its own map: true on
    /// the open ground itself. `None` with no dry ground for it at `at`. It asks nothing of the world's entry, as
    /// [`Floors::sealed`] does: the entry may lie in a place that size cannot leave, and all outside is sealed then (#11969).
    ///
    /// [`Floors::sealed`]: crate::mover::Floors::sealed
    pub fn walks_out(&self, size: Size, node: Id, at: Vec3) -> Option<bool> {
        let (map, ..) = self.geometry(size).ok()?;
        let spot = map.spot_near(node, at, AT_EDGE)?;
        Some(map.may_reach_node(spot.piece, self.ground))
    }

    /// Whether `at` (µm, `node`'s frame) is dry ground no walk from `from` reaches, for a body of `size`: [`Floors::sealed`]
    /// with `from` for the world's entry. The edit checker's copy of the town has no entry of its own: a creator's
    /// arrival place is judged there from the served town's ([`Town::entry`], #5006).
    ///
    /// [`Floors::sealed`]: crate::mover::Floors::sealed
    pub fn cut_off(&self, from: (Id, Vec3), node: Id, at: Vec3, size: Size) -> bool {
        self.geometry(size)
            .is_ok_and(|(m, ..)| sealed_on(m, Some(from), node, at))
    }

    /// The doorway or stair whose passage `p` (µm, `node`'s frame) lies in, as the spot tables keep walkers out of it
    /// ([`passage_named`], a walker's clearance): the thing it belongs to and the link's kind (#5254).
    pub fn passage_at(&self, node: Id, p: Vec3) -> Option<(Id, Kind)> {
        passage_named(&self.buildings, &self.passages, self.ground, node, p, None)
    }

    /// The world's entry as [`Town::set_entry`] took it, on dry ground: where the main ground is judged from. `None`:
    /// none known, and no ground is sealed.
    pub fn entry(&self) -> Option<(Id, Vec3)> {
        self.entry
    }

    /// The main ground as a start prints it: how many of the standard map's dry pieces are in the entry's part (the
    /// main ground), and how many in all. `None` when no entry is known.
    pub fn main_ground(&self) -> Option<(usize, usize)> {
        let (node, at) = self.entry?;
        let main = self.map.spot_near(node, at, AT_EDGE)?;
        let parts = self.map.parts(crate::routes::HANDS);
        let dry: Vec<u32> = (0..parts.len() as u32)
            .filter(|&q| self.map.piece(q).ground == crate::gaits::Ground::Dry)
            .collect();
        let main_part = parts[main.piece as usize];
        let held = dry
            .iter()
            .filter(|&&q| parts[q as usize] == main_part)
            .count();
        Some((held, dry.len()))
    }

    /// How far body `b`'s feet lie below what it stands on (#5916, [`BODY_SUNK`]), µm, when that is more than
    /// [`crate::ground::scene::SUNK`]: a body standing on the open ground below its height there, the terrain or the
    /// top of the ground cover or low box it stands in, however high over the terrain that top is there
    /// ([`crate::ground::scene::Terrain::top_over`]: on a slope, a top's downhill side). `None` for a
    /// body that stands on no surface of the open ground (on a floor, in a seat, afloat) or where there is no terrain.
    /// A body inside a higher box stands on no ground at all, which the never-stuck ladder walks it out of.
    pub fn sunk(&self, b: &Body) -> Option<i64> {
        if b.pose.frame.node != self.ground || !matches!(b.pose.support, Support::Surface { .. }) {
            return None;
        }
        let t = self.basis.open.tops.as_ref()?;
        let (x, z) = (b.pose.position.x, b.pose.position.z);
        // Against the highest top there however high it stands over the terrain (`height_at` reads it too since #5984).
        let h = t.height_at(x, z)?.max(t.top_over(x, z).unwrap_or(i64::MIN));
        let below = h - b.pose.position.y;
        (below > crate::ground::scene::SUNK).then_some(below)
    }

    /// `body` found again on its node's ground as it is now (its piece and triangle), where it stands, its velocity
    /// kept; refused when it stands on none (`off-ground`).
    pub fn relocate(&self, body: &Body) -> Result<Body, Refusal> {
        let node = node_of(body);
        // On the ground it stands on (#3225): a body in the water is found again on the water's surface.
        let mut b = self
            .surfaces_on(self.size_of(body.id), self.water.ground(body.id))
            .ok_or_else(|| refusal("body-class-unprepared", "no prepared geometry"))?
            .get(&node)
            .ok_or_else(|| refusal("no-surface", show(node)))?
            .place_built(
                body.id,
                body.pose.frame,
                body.pose.position,
                body.pose.orientation,
                replica::kinds::sizes::Build {
                    size: self.size_of(body.id),
                    hover_mm: match body.pose.support {
                        Support::Surface { height, .. } => height / 1000,
                        Support::Slot | Support::Volume { .. } | Support::Track | Support::None => {
                            0
                        }
                    },
                    height_mm: body.height_mm,
                    ..replica::kinds::sizes::Build::STANDARD
                },
            )?;
        b.linear = body.linear;
        Ok(b)
    }
}
