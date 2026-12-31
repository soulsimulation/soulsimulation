//! A town made anew after an edit: only what the edit touched is cut again.

use super::*;

impl Town {
    /// Off the clock thread: the ground as `part` leaves the tree `base` (a copy of this town's, as it stands when
    /// the part is checked; `header` is the zone's), with the versions of the nodes it touches bumped from `versions`.
    /// When the open ground is not touched, only the buildings whose floors are touched are read again, on the open
    /// ground in `basis` (#3276); otherwise, or when one of them cannot be read alone, the whole ground is built.
    pub fn rebuild(
        mut base: Tree,
        header: &Header,
        ground: Id,
        versions: &Versions,
        basis: &Basis,
        part: &Part,
    ) -> Result<Rebuilt, String> {
        Town::rebuild_on(&mut base, header, ground, versions, basis, part)
    }

    /// [`Town::rebuild`] on a copy the caller keeps: `base` is left as the part leaves it (G3b, #3449). Dropping a
    /// whole copy of Eden's tree costs tens of milliseconds, so a caller that reuses its copies (K8's spares) or drops
    /// them elsewhere does not pay it here.
    pub fn rebuild_on(
        base: &mut Tree,
        header: &Header,
        ground: Id,
        versions: &Versions,
        basis: &Basis,
        part: &Part,
    ) -> Result<Rebuilt, String> {
        crate::commit::off_clock();
        // What the part changes is read in the tree before it is applied to it in place: no second copy (G3b).
        let prerequisites = Arc::new(Self::prerequisites(base, part));
        let words = Arc::new(Self::word_sets(base, part));
        let mut ids = changed(base, part);
        // What an earlier part moved without its ground is cut with this one. It is behind for as long as `base` has it
        // where this ground does (#9242).
        let holder = |t: &Tree, n: Id| t.node(t.handle(n)?)?.parent();
        let mut behind = (*basis.behind).clone();
        behind.retain(|n, was| !ids.contains(n) && holder(base, *n) == *was);
        let left = basis.behind.iter().flat_map(|(n, was)| [Some(*n), *was]);
        for n in left.flatten().filter(|n| *n != ground) {
            if !ids.contains(&n) {
                ids.push(n);
            }
        }
        // The open ground's squares are cut again alone unless the part changes the ground's own node: a link that
        // only ends on it (a building's front door) changes its doorways, which the cut reads again with the squares
        // about them (`Index::recut`'s gates), not the ground itself (#8150).
        // #8366: nor when it changes only the ground's terrain (its tiles): the squares are cut again where the tiles
        // differ, on the new tiles.
        let terrain = crate::ground::terrain_only(part, ground);
        let cut_ids: Vec<Id> =
            if crate::ground::changed_itself(base, part).contains(&ground) && !terrain {
                ids.clone()
            } else {
                ids.iter().copied().filter(|&n| n != ground).collect()
            };
        // A part that holds a floor, a stair or a ladder of its own, or a frame whose standing place a joint makes or
        // unmakes (racks T9, T6), changes what is ground where it is. A part is in a thing (a bay, a crew) before or
        // after the change: the open ground is cut again about that thing, and the part read again as a building that
        // comes, goes or stands elsewhere is (#9242), with the floors held beside it there, whose edges may meet its own
        // (`crate::ground::scene::Scene::seams`).
        let in_thing = |t: &Tree, id: &Id| {
            t.handle(*id)
                .and_then(|h| t.node(h))
                .and_then(|n| n.parent())
                .is_some_and(|p| p != ground)
        };
        // Read before the change and after it: a part made straight into a bay holds its floor only after.
        let holds_ways = |t: &Tree, id: &Id| {
            t.handle(*id)
                .and_then(|h| t.children(h))
                .unwrap_or(&[])
                .iter()
                .any(|&c| {
                    t.node(c).is_some_and(|n| {
                        replica::world_model::plain(n.kind().as_str())
                            == crate::ground::scene::FLOOR
                    })
                })
        };
        let part_ways = |t: &Tree| -> BTreeSet<Id> {
            let ids = ids.iter().filter(|id| holds_ways(t, id) && in_thing(t, id));
            ids.filter_map(|id| t.node(t.handle(*id)?)?.parent())
                .collect()
        };
        let mut holders = part_ways(base);
        holders.extend(basis.behind.values().flatten().filter(|p| **p != ground));
        let mut touched = BTreeSet::new();
        grounds(base, &ids, &mut touched);
        let mut kids = basis.index.children(base, &ids);
        let old = basis
            .behind
            .keys()
            .filter_map(|n| Some((*n, basis.index.bounds(*n)?)));
        let old: BTreeMap<Id, Option<[i64; 4]>> = old.collect();
        kids.extend(old.keys());
        // How far what holds the change may reach, as it was and as it is (#9451).
        let mut beside = Beside::default();
        let reaches = |t: &Tree| (basis.index.fills(t, &ids), basis.index.fills_alone(t, &ids));
        let was = reaches(base);
        // The boxes of what changes, before it and after: the crossings by them the room check asks about again
        // (#8498). None with the check off.
        let boxes = |t: &Tree| match t.handle(ground).filter(|_| basis.room) {
            Some(gh) => About::filled(t, gh, &ids),
            None => Ok(Vec::new()),
        };
        let mut filled = boxes(base)?;
        filled.extend(old.values().flatten());
        let parent = |t: &Tree, n: Id| t.handle(n).and_then(|h| t.node(h)).and_then(|n| n.parent());
        let parents: BTreeMap<Id, Id> = touched
            .iter()
            .filter_map(|&f| Some((f, parent(base, f)?)))
            .collect();
        let (floors, looked) = (touched.clone(), looking(base, ground, &touched));
        base.apply(header, part)
            .map_err(|e| format!("{}: {}", e.name, e.detail))?;
        // A floor whose last room went may have treads now, and depends on what stands about it from here on (#9584): its
        // child of the ground is read again even where nothing shows yet, so that the next change beside it is seen.
        let bared = !looking(base, ground, &floors).is_subset(&looked);
        grounds(base, &ids, &mut touched);
        holders.extend(part_ways(base));
        if !holders.is_empty() || !basis.behind.is_empty() {
            touched.insert(ground);
        }
        let beside_it: BTreeSet<Id> = holders
            .iter()
            .filter_map(|p| base.children(base.handle(*p)?))
            .flatten()
            .filter_map(|h| Some(base.node(*h)?.id()))
            .filter(|n| is_building(base, *n))
            .collect();
        // A change on one thing's floor may cut back the treads of the floor beside it, which are the open ground's.
        let is = reaches(base);
        filled.extend(boxes(base)?);
        if touched.contains(&ground) {
            beside.fills = [was.0, is.0].concat();
        } else {
            beside.fills = [was.1, is.1].concat();
            beside.only = bared || basis.index.seen_beside(base, &beside);
            if beside.only {
                touched.insert(ground);
            }
        }
        beside.fills.extend(old.values().flatten());
        let mut versions = versions.clone();
        versions.bump(&touched);
        let (versions, base): (Versions, &Tree) = (versions, base);
        // The open ground's scene as the part leaves it, read at most once for every class, and only when a class's cut
        // reaches the open ground's edge (#6290, [`Town::recut`]).
        let edge_scene = EdgeScene::new();
        // One class's ground on its own basis: the standard class's, and each prepared class's with the same cut of
        // its own squares and the same read of its buildings (S13b), each built whole only when it must be.
        let class = |basis: &Basis| -> Result<(Fresh, Basis, Option<&'static str>), String> {
            let (mut why, mut joined) = (None, None);
            let fresh = if touched.contains(&ground) {
                // The buildings whose floors the part touches besides the open ground (a creator's new building, S13):
                // read again with the squares cut again, not the whole ground built.
                let things: Option<BTreeSet<Id>> = touched
                    .iter()
                    .filter(|&&f| f != ground)
                    .map(|&f| parent(base, f).or_else(|| parents.get(&f).copied()))
                    .chain(beside_it.iter().map(|n| Some(*n)))
                    .collect();
                let r = match things {
                    Some(things) => Town::recut(
                        &kids,
                        &beside,
                        base,
                        &cut_ids,
                        terrain,
                        basis,
                        &things,
                        &filled,
                        &edge_scene,
                    ),
                    None => Err("a floor of no building"),
                };
                match r {
                    Ok(f) => f,
                    Err(w) => {
                        why = Some(w);
                        Fresh::Whole(Box::new(Town::assemble_for(
                            base, ground, &versions, basis.size, 1, basis.room,
                        )?))
                    }
                }
            } else {
                match Town::reread(&parents, base, ground, &touched, &filled, basis) {
                    Ok((bs, j)) => {
                        joined = Some(j);
                        Fresh::Buildings(bs)
                    }
                    Err(w) => {
                        why = Some(w);
                        Fresh::Whole(Box::new(Town::assemble_for(
                            base, ground, &versions, basis.size, 1, basis.room,
                        )?))
                    }
                }
            };
            let mut after = match &fresh {
                Fresh::Whole(g) => g.3.clone(),
                Fresh::Squares(_, next, ..) => (**next).clone(),
                Fresh::Buildings(_) => basis.clone(),
            };
            if let Some(j) = joined {
                after.joined = Arc::new(j);
            }
            if !matches!(&fresh, Fresh::Whole(_)) {
                let mut layout = (*basis.layout).clone();
                let mut flags = (*basis.flags).clone();
                let mut floors = (*basis.floors).clone();
                let buildings = match &fresh {
                    Fresh::Squares(squares, _, bs) => {
                        for s in squares {
                            if !after.open.squares.contains_key(&s.at) {
                                layout.squares.remove(&s.at);
                                flags.remove(&s.at);
                                continue;
                            }
                            let end = layout.count + s.surface.len() as u32;
                            layout.squares.insert(s.at, (layout.count..end).collect());
                            layout.count = end;
                            flags.insert(s.at, s.on.clone());
                        }
                        bs
                    }
                    Fresh::Buildings(bs) => bs,
                    Fresh::Whole(_) => unreachable!(),
                };
                // Each building read again is known with its links and reach as it is read now, as a whole build knows
                // it (the open ground's gates are neither): the next edit reads it on what it is.
                let mut known = (*basis.known).clone();
                let mut reaches = (*basis.reach).clone();
                let mut ends = (*basis.ends).clone();
                let mut steps = (*basis.steps).clone();
                let mut asked = (*basis.asked).clone();
                for (building, surfaces) in buildings {
                    // Removed floors are absent from the canonical tree; stale immutable sources cannot be selected.
                    floors.retain(|id, _| base.handle(*id).is_some());
                    for (id, surface) in surfaces {
                        floors.insert(*id, Arc::new(surface.clone()));
                    }
                    if building.thing != ground && !is_building(base, building.thing) {
                        known.remove(&building.thing);
                        reaches.remove(&building.thing);
                        ends.remove(&building.thing);
                        steps.remove(&building.thing);
                        asked.remove(&building.thing);
                    } else if building.thing != ground {
                        asked.insert(building.thing, Arc::clone(&building.asked));
                        known.insert(building.thing, own_links(building));
                        match reach(building) {
                            Some(r) => reaches.insert(building.thing, r),
                            None => reaches.remove(&building.thing),
                        };
                        match ground_ends(building, ground, basis.size.radius_mm()) {
                            Some(r) => ends.insert(building.thing, r),
                            None => ends.remove(&building.thing),
                        };
                        match loose_steps(building) {
                            s if s.is_empty() => steps.remove(&building.thing),
                            s => steps.insert(building.thing, s),
                        };
                    }
                }
                after.layout = Arc::new(layout);
                after.flags = Arc::new(flags);
                after.floors = Arc::new(floors);
                after.known = Arc::new(known);
                after.reach = Arc::new(reaches);
                after.ends = Arc::new(ends);
                after.steps = Arc::new(steps);
                after.asked = Arc::new(asked);
                if basis.room {
                    let crossed = Arc::make_mut(&mut after.crossed);
                    for (building, _) in buildings {
                        crossed.remove(&building.thing);
                        crossed.extend(crossings(building));
                    }
                }
            }
            Ok((fresh, after, why))
        };
        // Each prepared class on a thread of its own beside the standard class's (#7076): a class reads the tree and its
        // own basis and writes nothing shared, so what each builds is what building them in turn gave, and they are
        // taken in the classes' order. An edit that builds the whole ground for several classes waits for the slowest
        // of them, not for their sum. A class the system gives no thread is built here, in its turn. Nothing kept per
        // thread carries into a class's thread: this one was checked off the clock above, and a class reads none.
        let (first, rest) = std::thread::scope(|s| {
            let class = &class;
            let rest: Vec<_> = basis
                .classes
                .iter()
                .map(|(&size, b)| {
                    let on = std::thread::Builder::new().spawn_scoped(s, move || class(b));
                    (size, b, on)
                })
                .collect();
            let first = class(basis);
            let rest: Vec<_> = rest
                .into_iter()
                .map(|(size, b, on)| {
                    let built = match on {
                        Ok(h) => h.join().unwrap_or_else(|e| std::panic::resume_unwind(e)),
                        Err(_) => class(b),
                    };
                    (size, built)
                })
                .collect();
            (first, rest)
        });
        let (fresh, mut after, why) = first?;
        after.behind = Arc::new(behind);
        let mut classes = BTreeMap::new();
        for (size, built) in rest {
            let (f, a, w) = built?;
            after.classes.insert(size, a);
            classes.insert(size, (f, w));
        }
        Ok(Rebuilt {
            prerequisites,
            words,
            after,
            before_layout: Arc::clone(&basis.layout),
            classes,
            touched,
            versions,
            fresh,
            why,
        })
    }

    /// The open ground's squares `part` changes, cut again alone from `after` (G3b, #3449, `crate::ground::open`),
    /// with the basis as they leave it, and the buildings `things` (those whose floors the part touches, S13) read
    /// again on them; refused with why when the whole ground must be built (a change the index cannot cut alone, one
    /// that moves the open ground's edge, or a building that cannot be read alone).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn recut(
        before: &BTreeSet<Id>,
        beside: &Beside,
        after: &Tree,
        ids: &[Id],
        terrain: bool,
        basis: &Basis,
        things: &BTreeSet<Id>,
        filled: &[[i64; 4]],
        edge_scene: &EdgeScene,
    ) -> Result<Fresh, &'static str> {
        let open = &basis.open;
        let cut = |sq: (i32, i32)| {
            if !open.squares.contains_key(&sq) {
                return None;
            }
            Some(
                open.meets
                    .iter()
                    .filter(|(s, _)| *s == sq)
                    .map(|(_, m)| m.clone())
                    .collect(),
            )
        };
        let now = || {
            let scene = edge_scene
                .get_or_init(|| crate::ground::Scene::of(after, basis.index.ground()).ok())
                .as_ref()
                .ok_or("the open ground's edge")?;
            OpenGround::of_scene(scene, basis.size.radius_mm())
                .map_err(|_| "the open ground's edge")
        };
        let edge = open
            .squares
            .keys()
            .fold([i32::MAX, i32::MAX, i32::MIN, i32::MIN], |e, &(i, j)| {
                [e[0].min(i), e[1].min(j), e[2].max(i), e[3].max(j)]
            });
        let edge_now = || Ok(now()?.edge());
        let r = basis.index.recut(
            before,
            beside,
            after,
            ids,
            basis.size.radius_mm(),
            terrain,
            (!open.apart && !open.squares.is_empty()).then_some(Edge {
                was: edge,
                now: &edge_now,
            }),
            &cut,
        )?;
        // The open ground is cut over the box of what stands on it (`OpenGround::squares`), so a change on a square at
        // that box's edge may move the edge in: a whole build would no longer cut the squares past it, and a body
        // standing there would have no ground (#6290). A change that moves it out already builds whole (a square not
        // cut before). On each edge the cut reaches, the edge holds when what stands on the open ground after the
        // change still reaches its square without being grown ([`Index::inner`], which reads no tree);
        // else the squares a whole build cuts are read from the scene, read once for every class and prepared, not
        // cut. A change that moves the edge builds the whole ground; but one that brings tiles, or takes some, was cut
        // in the squares a whole build cuts ([`crate::ground::open::Recut::tiled`]).
        let mut reached = [false; 4];
        for ((i, j), ..) in &r.squares {
            for (k, v) in [*i, *j, *i, *j].into_iter().enumerate() {
                reached[k] |= v == edge[k];
            }
        }
        if r.tiled {
            // The squares are known.
        } else if open.apart {
            // One cut only near its parts has the squares a whole build cuts, or is built whole: what came between them
            // brought squares of its own, and takes them with it, wherever in the box they lie (#10490).
            let near = now()?.squares();
            let has = |sq: &(i32, i32)| open.squares.contains_key(sq);
            if near.len() != open.squares.len() || !near.iter().all(has) {
                return Err("a change that moves the squares of a ground whose parts lie apart");
            }
        } else if reached.contains(&true) {
            let inner = r.index.inner();
            let sq = crate::ground::SQUARE * 1000;
            let holds = |k: usize| {
                inner.is_some_and(|b| {
                    let at = b[k].div_euclid(sq);
                    if k < 2 {
                        at <= i64::from(edge[k])
                    } else {
                        at >= i64::from(edge[k])
                    }
                })
            };
            if !(0..4).all(|k| !reached[k] || holds(k)) && now()?.edge() != Some(edge) {
                return Err("a change that moves the open ground's edge");
            }
        }
        let mut cut_open = (**open).clone();
        // The tops of the ground cover a body walks on (#5906): a change that brings, moves or takes cover gives the
        // open ground new ones; otherwise the terrain stays the one shared. Where they differ is kept (#6815).
        let mut tops_at = Vec::new();
        // #8366: new tiles give the open ground a new terrain, its tops over it, and every body or link's end standing
        // where they differ stands at another height: as tops that moved. So does one where the same edit moved a cover
        // (#10130): a road taken from under a step while land is raised elsewhere.
        if !r.terrain_at.is_empty() {
            let raw = r.index.terrain().ok_or("the terrain")?;
            let now = raw.with_tops(&r.index.tops());
            tops_at.extend(r.terrain_at.iter().copied());
            if let Some(t) = &cut_open.tops {
                tops_at.extend(t.tops_moved(&now));
            }
            cut_open.tops = Some(Arc::new(now));
            cut_open.terrain = Some(raw);
        } else if let (Some(raw), Some(t)) = (&cut_open.terrain, &cut_open.tops) {
            let now = raw.with_tops(&r.index.tops());
            if !now.same_tops(t) {
                tops_at = t.tops_moved(&now);
                cut_open.tops = Some(Arc::new(now));
            }
        }
        let tops_moved = !tops_at.is_empty();
        // The ground's doors (S13): a building placed or removed may bring or take one.
        cut_open.doors =
            ground_doors(after, basis.index.ground()).map_err(|_| "the ground's doors")?;
        let gates_moved = r.gates_moved || cut_open.doors != open.doors;
        let mut squares = Vec::new();
        let box_of = |sq: (i32, i32)| {
            let s = crate::ground::SQUARE * 1000;
            let (x, z) = (i64::from(sq.0) * s, i64::from(sq.1) * s);
            [x, z, x + s, z + s]
        };
        // The links whose meets on a square cut again changed: their buildings are read again on the new meets.
        let mut moved = BTreeSet::new();
        // And every link that meets a square whose pieces changed: a meet joins the ground only where its middle lies on
        // a piece, so the same meet may gain the ground or lose it (#8213). Its building is read again where a piece it
        // asked about is another now.
        let mut beside = BTreeSet::new();
        // A link whose door on the open ground came, went or is another: the building that holds it names its door.
        for l in open.doors.keys().chain(cut_open.doors.keys()) {
            if open.doors.get(l) != cut_open.doors.get(l) {
                moved.insert(*l);
            }
        }
        // The squares whose pieces the change changed, as boxes (µm).
        let mut reshaped = Vec::new();
        for (sq, pieces, meets, on, wet) in r.squares {
            Arc::make_mut(&mut cut_open.headroom).update(sq, &r.headroom);
            let same = open.squares.get(&sq).is_some_and(|old| **old == pieces);
            if !same {
                reshaped.push(box_of(sq));
            }
            let old: Vec<Meet> = cut(sq).unwrap_or_default();
            let links = old.iter().chain(&meets).map(|m| m.link);
            for l in links.collect::<BTreeSet<_>>() {
                let of = |v: &[Meet]| {
                    v.iter()
                        .filter(|m| m.link == l)
                        .cloned()
                        .collect::<Vec<_>>()
                };
                if of(&old) != of(&meets) {
                    moved.insert(l);
                } else if !same {
                    beside.insert(l);
                }
            }
            if old != meets {
                cut_open.meets.retain(|(s, _)| *s != sq);
                cut_open.meets.extend(meets.into_iter().map(|m| (sq, m)));
            }
            cut_open.squares.insert(sq, Arc::new(pieces.clone()));
            let surface = pieces.iter().cloned().zip(on.iter().cloned());
            squares.push(Square {
                at: sq,
                surface: surface
                    .map(|(p, on)| Arc::new(PieceCut::of(p, on)))
                    .collect(),
                map: Ready::of(pieces, wet),
                on,
            });
        }
        // The squares the ground no longer has (#11626), given with nothing on them: they leave the basis here, and the
        // map and the surface when they are put.
        for sq in r.gone {
            Arc::make_mut(&mut cut_open.headroom).update(sq, &Default::default());
            moved.extend(cut(sq).unwrap_or_default().iter().map(|m| m.link));
            reshaped.push(box_of(sq));
            cut_open.squares.remove(&sq);
            squares.push(Square {
                at: sq,
                surface: Vec::new(),
                map: Ready::of(Vec::new(), Vec::new()),
                on: Vec::new(),
            });
        }
        let has = &cut_open.squares;
        cut_open.meets.retain(|(s, _)| has.contains_key(s));
        // In the order a whole cut lists them: by square, z then x, and in each square as cut.
        cut_open.meets.sort_by_key(|(s, _)| (s.1, s.0));
        let basis = Basis {
            open: Arc::new(cut_open),
            index: r.index,
            ..basis.clone()
        };
        let ground = basis.index.ground();
        let mut things = things.clone();
        things.extend(crossed_at(after, &basis, filled));
        // A building near the change whose treads read otherwise for it: its floors are read again (#8213).
        things.extend(r.near.iter().filter(|&&k| is_building(after, k)));
        // Whether the pieces answer a building otherwise than when it was read. Most in a square that changed stand well
        // apart from what changed there: a tree taken from a yard moves no step into the house (#10130).
        let now = &basis.open;
        let on =
            |sq: (i32, i32), p: [i64; 2]| now.squares.get(&sq).is_some_and(|ps| on_pieces(ps, p));
        let square = |sq: (i32, i32)| now.squares.get(&sq).map(|ps| &ps[..]);
        let near = |p: [i64; 2]| nearest_dry(&square, p, END_ON_EDGE);
        let otherwise = |t: &Id| {
            let asked = basis.asked.get(t);
            asked.is_none_or(|asked| !asked.iter().all(|a| a.stands(&on, &near)))
        };
        let mut unowned = BTreeSet::new();
        let holder = |l: Id| {
            let mut known = basis.known.iter();
            let of = known.find(|(t, ls)| **t != ground && ls.contains(&l));
            // A floor's outline step that met no open ground before (another thing stood there) is known to no
            // building: its building is read again on the new meets, as a whole build reads it (#8213).
            of.map(|(t, _)| *t)
                .or_else(|| step_holder(after, &basis.index, l))
        };
        for (l, moved) in
            (moved.iter().map(|l| (*l, true))).chain(beside.iter().map(|l| (*l, false)))
        {
            match holder(l) {
                Some(t) if moved || otherwise(&t) => {
                    things.insert(t);
                }
                Some(_) => {}
                None => {
                    unowned.insert(l);
                }
            }
        }
        let cut: BTreeSet<(i32, i32)> = squares.iter().map(|s| s.at).collect();
        // New tops move where a link's end on the open ground stands (#6817): each building that reaches where the tops
        // differ, or has a link's end there, is read again on them, as a whole build reads it. Not every building
        // that reaches a square cut again is: that read a joined one and built the whole ground (#6815).
        for (t, r) in basis.reach.iter().chain(basis.ends.iter()) {
            if tops_at.iter().any(|b| overlap(*r, *b)) {
                things.insert(*t);
            }
        }
        // A link's end on the open ground stands on the nearest dry ground there (`Open::near`), read from the pieces
        // of the squares about it: where those pieces changed, though the link's meets did not, each building with a
        // link's end there is read again on them, as a whole build reads it (#8213: a cabin removed beside another's
        // step moved where that step lands by millimetres).
        for (t, r) in basis.ends.iter() {
            if reshaped.iter().any(|b| overlap(*r, *b)) && otherwise(t) {
                things.insert(*t);
            }
        }
        let mut basis = basis;
        let mut buildings = if things.is_empty() {
            Vec::new()
        } else {
            let (bs, joined) = Town::read_again(after, ground, &things, &basis, Some(&cut))?;
            basis.joined = Arc::new(joined);
            bs
        };
        // A link whose meets changed, or the pieces of a square it meets (#8213: a gate, as a step, has an end only
        // where its meet's middle lies on them), that no building holds, before the change or as read now, is the open
        // ground's own: a gate. The gates are read again, as a whole build reads them (without the links the buildings
        // hold now), when one is; when a building read again holds other links than before (a link may pass between it
        // and the gates); and when the ground's doorways or doors changed (S13).
        let held = |l: &Id| {
            buildings
                .iter()
                .any(|(b, _)| b.links.iter().any(|k| k.id == *l))
        };
        let none = BTreeSet::new();
        let changed_links = buildings
            .iter()
            .any(|(b, _)| own_links(b) != *basis.known.get(&b.thing).unwrap_or(&none));
        // New tops move the gates' ends on the open ground too (#6817): they are read again on them.
        if gates_moved || changed_links || tops_moved || unowned.iter().any(|l| !held(l)) {
            let mut known = (*basis.known).clone();
            for (b, _) in &buildings {
                known.insert(b.thing, own_links(b));
            }
            buildings.push(
                Town::gates(after, ground, &basis, &known).ok_or("the gates cannot be read")?,
            );
        }
        Ok(Fresh::Squares(squares, Box::new(basis), buildings))
    }

    /// Each building whose floors are in `touched`, read again from `after` on the open ground of `basis`, with its
    /// floors' surfaces, those it shares a step with read again with it ([`Town::read_again`]), and the open ground's
    /// gates read again when a link joins or leaves one (#7076: a thing set by a doorway may take its way from the
    /// building, and the doorway is then the open ground's own); with the class's `joined` as they leave it. `None`
    /// when the whole ground must be built: the open ground is touched, a building is new, gone or cannot be read.
    fn reread(
        before: &BTreeMap<Id, Id>,
        after: &Tree,
        ground: Id,
        touched: &BTreeSet<Id>,
        filled: &[[i64; 4]],
        basis: &Basis,
    ) -> Result<Group, &'static str> {
        if touched.contains(&ground) {
            return Err("the open ground");
        }
        let parent = |t: &Tree, n: Id| t.handle(n).and_then(|h| t.node(h)).and_then(|n| n.parent());
        let mut things = BTreeSet::new();
        for &f in touched {
            let of = parent(after, f).or_else(|| before.get(&f).copied());
            things.insert(of.ok_or("a floor of no building")?);
        }
        things.extend(crossed_at(after, basis, filled));
        let (mut bs, joined) = Town::read_again(after, ground, &things, basis, None)?;
        let none = BTreeSet::new();
        if bs
            .iter()
            .any(|(b, _)| own_links(b) != *basis.known.get(&b.thing).unwrap_or(&none))
        {
            let mut known = (*basis.known).clone();
            for (b, _) in &bs {
                known.insert(b.thing, own_links(b));
            }
            bs.push(Town::gates(after, ground, basis, &known).ok_or("the gates cannot be read")?);
        }
        Ok((bs, joined))
    }

    /// The open ground's own links (its gates) read again from `after` on the open ground of `basis` (G3b): the
    /// links no building of `known` holds.
    pub(super) fn gates(
        after: &Tree,
        ground: Id,
        basis: &Basis,
        known: &BTreeMap<Id, BTreeSet<Id>>,
    ) -> Option<(Building, BTreeMap<Id, Surface>)> {
        let open = &basis.open;
        let on =
            |sq: (i32, i32), p: [i64; 2]| open.squares.get(&sq).is_some_and(|ps| on_pieces(ps, p));
        let square = |sq: (i32, i32)| open.squares.get(&sq).map(|ps| &ps[..]);
        let near = |p: [i64; 2]| nearest_dry(&square, p, END_ON_EDGE);
        let o = Open {
            ground,
            place: crate::ground::scene::Xform::IDENTITY,
            meets: &open.meets,
            on: &on,
            near: &near,
            doors: &open.doors,
            terrain: open.tops.as_deref(),
            about: None,
        };
        let all: BTreeSet<Id> = known
            .iter()
            .filter(|(t, _)| **t != ground)
            .flat_map(|(_, ls)| ls.iter().copied())
            .collect();
        Some((Building::of_ground(after, o, &all).ok()?, BTreeMap::new()))
    }

    /// Each building of `things` read again from `after` on the open ground of `basis`, with its floors' surfaces, and
    /// the buildings that share a step with one of them (#3227) read again with them; with the class's `joined` as
    /// they leave it. `None` as [`Town::reread`] says. With `cut`, the open ground's squares cut again with it (S13):
    /// buildings may be new, any number of them (#10130): each is of the group, whose steps are found by its reach as
    /// it is read now.
    ///
    /// A step from one building's floor onto another's (`crate::links::floor_joins`) is the first's link with an end on
    /// the second's floor, so neither can be put on the map without the other (#7076). The group is every building of
    /// `things` and, in turn, each building within the reach of one of the group that shares a step with it after the
    /// change or may have before it (both were `joined`); they are read again and put on together
    /// ([`Map::replace_all`]), their steps found among them and every building within their reach, in the order a
    /// whole build reads them. However many there are (#10130): to read them costs less than the whole ground.
    fn read_again(
        after: &Tree,
        ground: Id,
        things: &BTreeSet<Id>,
        basis: &Basis,
        cut: Option<&BTreeSet<(i32, i32)>>,
    ) -> Result<Group, &'static str> {
        let gh = after.handle(ground).ok_or(ALONE)?;
        let open = &basis.open;
        let on =
            |sq: (i32, i32), p: [i64; 2]| open.squares.get(&sq).is_some_and(|ps| on_pieces(ps, p));
        let square = |sq: (i32, i32)| open.squares.get(&sq).map(|ps| &ps[..]);
        let near = |p: [i64; 2]| nearest_dry(&square, p, END_ON_EDGE);
        let about = basis.room.then(|| About::of(after, gh));
        let read = |thing: Id| {
            let o = Open {
                ground,
                place: xform_to(after, after.handle(thing)?, gh).ok()?,
                meets: &open.meets,
                on: &on,
                near: &near,
                doors: &open.doors,
                terrain: open.tops.as_deref(),
                about: about.as_ref(),
            };
            Building::read_checked(after, thing, Some(o), basis.size.radius_mm(), basis.room).ok()
        };
        // Each that is still there is read on its own, at a world's start several side by side ([`crate::pieces::spread`]).
        let there = |t: &Id| cut.is_none() || *t == ground || is_building(after, *t);
        let there: Vec<Id> = things.iter().copied().filter(there).collect();
        let now = crate::pieces::each(&there, |t| read(*t));
        let mut now: BTreeMap<Id, Option<Building>> = there.into_iter().zip(now).collect();
        let mut read_now = |t: Id| now.remove(&t).flatten().ok_or(ALONE);
        // Each building of the group as read now, none for one gone.
        let mut group: BTreeMap<Id, Option<Building>> = BTreeMap::new();
        for &thing in things {
            let old = match (basis.known.get(&thing), cut) {
                (Some(old), _) => old,
                // Listed neither before nor after: a part that is carried.
                (None, Some(_)) if !is_building(after, thing) => continue,
                (None, Some(_)) => {
                    group.insert(thing, Some(read_now(thing)?));
                    continue;
                }
                (None, None) => return Err(ALONE),
            };
            // A building removed with the squares it stood on cut again (S13): a building of nothing, whose floors
            // and links leave the map, when its links met the open ground on those squares only. So is a thing left
            // with no floor (#5216: a deck whose one floor was removed): a whole build lists it no longer.
            if cut.is_some() && thing != ground && !is_building(after, thing) {
                let elsewhere = |l: &Id| {
                    open.meets
                        .iter()
                        .any(|(sq, m)| m.link == *l && !cut.is_some_and(|c| c.contains(sq)))
                };
                if old.iter().any(elsewhere) {
                    return Err(ALONE);
                }
                group.insert(thing, None);
                continue;
            }
            group.insert(thing, Some(read_now(thing)?));
        }
        // A building with no reach whose floors hold something for this class to stand on is built whole; one with
        // nothing for this class to stand on shares no step (#7076): a whole build gives it no reach either.
        if group
            .values()
            .flatten()
            .any(|b| reach(b).is_none() && !bare(b))
        {
            return Err(ALONE);
        }
        // A step carried across an edge reaches further than `JOIN_REACH` for a wide body, and lands within
        // `MEET_ON` of the far floor: the boxes are grown by the rest, so a building whose floor such a step may land
        // on is within reach.
        let carried = 2 * (basis.size.radius_mm() + crate::ground::MARGIN + 1) * 1000
            + 2 * (crate::links::MEET_ON + 1) * 1000;
        let grow = (carried - 2 * JOIN_REACH).max(0);
        let boxes = |m: Id, b: Option<&Building>| -> Vec<[i64; 4]> {
            basis
                .reach
                .get(&m)
                .copied()
                .into_iter()
                .chain(b.and_then(reach))
                .map(|r| [r[0] - grow, r[1] - grow, r[2] + grow, r[3] + grow])
                .collect()
        };
        let wider = |b: [i64; 4]| [b[0] - grow, b[1] - grow, b[2] + grow, b[3] + grow];
        // The buildings within reach of each one of the group that a step may join to it, read (#8366: one that no
        // step can join to it says nothing about their steps, so it is not read), and the order a whole build reads
        // buildings in.
        let mut others: BTreeMap<Id, Building> = BTreeMap::new();
        let mut close_of: BTreeMap<Id, Vec<Id>> = BTreeMap::new();
        let order = tree_order(after, gh);
        let in_order = |ids: &mut Vec<Id>| ids.sort_by_key(|id| order.get(id).copied());
        let mut queue: Vec<Id> = group.keys().copied().collect();
        while let Some(m) = queue.pop() {
            let mine = boxes(m, group.get(&m).and_then(Option::as_ref));
            let close: Vec<Id> = basis
                .reach
                .iter()
                .filter(|(o, r)| **o != m && mine.iter().any(|b| overlap(*b, **r)))
                .map(|(o, _)| *o)
                .collect();
            // The steps that may join it and a building within its reach: its own as it is read now, and each of
            // theirs that may land on it. A step lands on the first building it meets in a whole build's order, so
            // every building one of these may land on is read, with those that hold them.
            let own = group.get(&m).and_then(Option::as_ref).map(loose_steps);
            let mut landing: Vec<[i64; 4]> =
                own.unwrap_or_default().into_iter().map(wider).collect();
            let mut needed: BTreeSet<Id> = BTreeSet::new();
            for o in close.iter().filter(|o| !group.contains_key(o)) {
                for s in basis.steps.get(o).into_iter().flatten().copied().map(wider) {
                    if mine.iter().any(|b| overlap(*b, s)) {
                        needed.insert(*o);
                        landing.push(s);
                    }
                }
            }
            needed.extend(close.iter().filter(|o| {
                !group.contains_key(o) && landing.iter().any(|s| overlap(*s, basis.reach[o]))
            }));
            needed.retain(|o| !others.contains_key(o));
            let needed: Vec<Id> = needed.into_iter().collect();
            for (o, b) in needed
                .iter()
                .zip(crate::pieces::each(&needed, |o| read(*o)))
            {
                others.insert(*o, b.ok_or(ALONE)?);
            }
            // Before the change: one that shared a step with a building within its reach that shared one too.
            let mut with: BTreeSet<Id> = BTreeSet::new();
            if basis.joined.contains(&m) {
                with.extend(close.iter().filter(|o| basis.joined.contains(o)));
            }
            // After it: a step from it onto one within its reach, or from one within its reach not yet of the group
            // onto it.
            if group.get(&m).is_some_and(Option::is_some) {
                let mut ids: Vec<Id> = std::iter::once(m)
                    .chain(close.iter().filter(|o| !group.contains_key(o)).copied())
                    .collect();
                in_order(&mut ids);
                let bs: Vec<&Building> = ids
                    .iter()
                    .filter_map(|id| group.get(id).and_then(Option::as_ref).or(others.get(id)))
                    .collect();
                for (i, b) in bs.iter().enumerate() {
                    if b.thing != m && b.loose.is_empty() {
                        continue;
                    }
                    for l in steps_from(&bs, i) {
                        let ends = step_owners(&bs, i, &l);
                        if ends.contains(&m) {
                            with.extend(ends);
                        }
                    }
                }
            }
            close_of.insert(m, close);
            for o in with {
                if group.contains_key(&o) {
                    continue;
                }
                let b = match others.remove(&o) {
                    Some(b) => b,
                    None => read(o).ok_or(ALONE)?,
                };
                group.insert(o, Some(b));
                queue.push(o);
            }
        }
        // Each one's steps, found among it, the buildings within its reach and those of the group whose reach meets
        // its own as they are now, in a whole build's order.
        let reaches: BTreeMap<Id, Vec<[i64; 4]>> = group
            .iter()
            .map(|(&id, b)| (id, boxes(id, b.as_ref())))
            .collect();
        let mut joins: Vec<(Id, crate::links::Link)> = Vec::new();
        let mut joined: BTreeSet<Id> = basis
            .joined
            .iter()
            .filter(|t| !group.contains_key(t))
            .copied()
            .collect();
        for (&m, b) in &group {
            if b.is_none() {
                continue;
            }
            let meets = |o: &Id| {
                reaches[&m]
                    .iter()
                    .any(|a| reaches[o].iter().any(|r| overlap(*a, *r)))
            };
            let mut ids: Vec<Id> = std::iter::once(m)
                .chain(
                    close_of[&m]
                        .iter()
                        .filter(|o| !group.contains_key(o))
                        .copied(),
                )
                .chain(
                    group
                        .iter()
                        .filter(|(o, b)| **o != m && b.is_some() && meets(o))
                        .map(|(o, _)| *o),
                )
                .collect();
            in_order(&mut ids);
            let bs: Vec<&Building> = ids
                .iter()
                .filter_map(|id| group.get(id).and_then(Option::as_ref).or(others.get(id)))
                .collect();
            let i = bs.iter().position(|b| b.thing == m).ok_or(ALONE)?;
            for l in steps_from(&bs, i) {
                joined.extend(step_owners(&bs, i, &l));
                joins.push((m, l));
            }
        }
        // The flights with no room among them (#8498): decided with everything of the group, as a whole build does.
        let all: Vec<&Building> = group.values().flatten().collect();
        crate::links::last_way::landings(&all, &mut joins);
        let mut out = Vec::new();
        for (thing, b) in group {
            let Some(mut b) = b else {
                let gone = Building {
                    thing,
                    links: Vec::new(),
                    floors: BTreeMap::new(),
                    place: crate::ground::scene::Xform::IDENTITY,
                    loose: Vec::new(),
                    feet: Vec::new(),
                    room: None,
                    asked: Arc::default(),
                };
                out.push((gone, BTreeMap::new()));
                continue;
            };
            for (_, l) in joins.iter().filter(|(o, _)| *o == thing) {
                b.join(l.clone());
            }
            let surfaces = b
                .floors
                .iter()
                .map(|(&f, (_, patch))| (f, Surface::new(f, patch.pieces.clone())))
                .collect();
            out.push((b, surfaces));
        }
        Ok((out, joined))
    }

    /// The `souls:kind` node at the root of `tree` that defines `kind`, if one does.
    pub(super) fn definition_of(tree: &Tree, kind: &Name) -> Option<Id> {
        use replica::kinds::defined;
        tree.children(tree.root())?
            .iter()
            .filter_map(|h| tree.node(*h))
            .find(|n| {
                defined::is_definition(n.kind().as_str())
                    && defined::named(n.fields()) == Some(kind.as_str())
            })
            .map(|n| n.id())
    }
}
