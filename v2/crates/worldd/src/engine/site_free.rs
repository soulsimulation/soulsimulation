//! The ground a joined build works on, up or down, and whoever sleeps there (#11441). Nobody moves a sleeper, so the site
//! gives way: a build is refused at its proposal while somebody sleeps on its ground ([`Engine::site_free`]), and while
//! one is open that ground is no place to lie down ([`Engine::grounds_changed`], kept by [`sim::slots::worked`]). A build
//! that has begun goes on round one who lay there before.
//!
//! What is in the way is what is in a running build's way: the ways its crews take, as [`super::asks_aside`] tests who
//! stands in them.
use super::*;
use replica::intents::Said;
use sim::slots::worked::Worked;

/// The refusal of a build whose ground somebody sleeps on.
const SLEEPS_THERE: &str = "site.somebody-sleeps";
/// How often the grounds of the open builds are read again, µs of world time: a part laid down or taken up changes them,
/// and reading them goes over all that lies on the ground (5 ms among 7,500 things).
const READ: Micros = 5_000_000;
/// The rings a free place for a plan is looked for on, round where it is: how far apart, and how many.
const RING: i64 = 2_000_000;
const RINGS: i64 = 12;
/// How much higher or lower than under the plan's middle the ground of a free place may be, µm.
const LEVEL: i64 = 300_000;

/// How far apart the points are at which the ground of a free place is looked at, µm.
const CELL: i64 = 500_000;

/// The grounds its open builds work on, as the engine last gave them to the bodies.
#[derive(Default)]
pub(in crate::engine) struct Grounds {
    /// Every activity there was when they were read.
    of: Vec<Id>,
    /// When they are read again.
    next: Micros,
    held: Vec<Worked>,
    /// Who sleeps at this step.
    asleep: BTreeSet<Id>,
    /// What a proposal at each assembly was last found to be over, and when.
    asked: BTreeMap<Id, Asked>,
}

/// How long an answer to a proposal holds for the next one at the same assembly, µs: finding it takes 10 ms at most, and
/// nobody makes the world spend that at each of its steps.
const ANSWER: Micros = 1_000_000;

/// What a proposal at an assembly was found to be over, and what that was found by.
struct Asked {
    at: Micros,
    kind: Name,
    stands: Option<(Vec3, replica::pose::Quat)>,
    asleep: Vec<Sleeper>,
    found: Option<Found>,
}

/// Somebody asleep on the ground of a build.
#[derive(Clone, Copy)]
struct Found {
    who: Id,
    at: [i64; 2],
    /// The part they sleep beside, when they are nowhere else on that ground.
    beside: Option<Id>,
    apart: bool,
    /// The nearest place at which the whole plan has free ground, and how far off.
    free: Option<([i64; 2], i64)>,
}

/// Somebody asleep: where, on which floor, and their radius, µm.
type Sleeper = (Id, (Id, [i64; 2]), i64);

/// The ground one build works on, and the loose parts among it: each a stretch of its ways.
struct Site {
    ground: Worked,
    parts: Vec<(Id, usize)>,
    /// None of its places is filled, so its plan can be put up elsewhere.
    empty: bool,
    apart: bool,
}

impl Engine {
    /// Refuses `a` where it proposes or offers a joined build on ground that somebody sleeps on.
    pub fn site_free(
        &mut self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        a: &Act,
        now: Micros,
    ) -> Result<(), Told> {
        if self.lockstep || !self.lockstep || !matches!(a.verb, Verb::Propose | Verb::Offer) {
            return Ok(());
        }
        // What does not read is refused as before, by the act itself.
        let (Ok(kind), Some(thing)) = (param_kind(&a.params, 1, "kind"), a.target) else {
            return Ok(());
        };
        if self.member_mode(&kind) != Some("assembly") {
            return Ok(());
        }
        let asleep: Vec<Sleeper> = (sleepers(b).into_iter())
            .filter(|(who, ..)| *who != a.body)
            .collect();
        if asleep.is_empty() {
            return Ok(());
        }
        let stands = (tree.handle(thing))
            .and_then(|h| tree.node(h)?.place().map(|p| (p.position, p.orientation)));
        self.grounds.asked.retain(|_, k| now < k.at + ANSWER);
        let same = |k: &&Asked| k.kind == kind && k.stands == stands && k.asleep == asleep;
        let found = match self.grounds.asked.get(&thing).filter(same) {
            Some(known) => known.found,
            None => {
                let found = self.slept_on(tree, b, (a.id, &kind, thing), &asleep);
                let asked = Asked {
                    at: now,
                    kind,
                    stands,
                    asleep,
                    found,
                };
                self.grounds.asked.insert(thing, asked);
                found
            }
        };
        let Some(found) = found else {
            return Ok(());
        };
        let who = found.who;
        let seen = shown_as(tree, Some(&self.closed), who) == who
            && replica::who_may::private_to(tree, who, a.soul).is_none();
        let who = match seen {
            true => format!(
                "{} sleeps at {}, {} m",
                show(who),
                metres(found.at[0]),
                metres(found.at[1])
            ),
            false => "somebody sleeps".to_owned(),
        };
        let place = match found.beside {
            Some(part) => format!("beside part {}, which this needs", show(part)),
            None if found.apart => "on or under what this takes down".to_owned(),
            None => "on this build's ground".to_owned(),
        };
        let wake = "propose this again once they are gone";
        let step = match (found.beside, found.free) {
            (Some(_), _) => format!("lay out another part like it, or {wake}"),
            (None, Some(([x, z], far))) => format!(
                "have the plan put at {}, {} m, {} m from where it is, or {wake}",
                metres(x),
                metres(z),
                metres(far)
            ),
            (None, None) => wake.to_owned(),
        };
        let said = Said {
            what: format!("{who} {place}; nobody moves a sleeper"),
            step: Some(step),
            ..Said::default()
        };
        Err(Told {
            refusal: refusal(SLEEPS_THERE, said.words()),
            place: None,
            next: None,
            said: Some(Box::new(said)),
        })
    }

    /// Who of `asleep` is on the ground that build `by` of `kind` would work on at assembly `thing`: the first of them.
    fn slept_on(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (by, kind, thing): (Id, &Name, Id),
        asleep: &[Sleeper],
    ) -> Option<Found> {
        let site = self.work_site(tree, &b.town, (by, kind, thing), asleep)?;
        let on = |w: &Worked| asleep.iter().find(|(_, at, r)| w.holds(*at, *r)).copied();
        let (who, (floor, at), radius) = on(&site.ground)?;
        // Beside a part the build needs, and nowhere else on its ground.
        let is_part = |i: &usize| site.parts.iter().any(|(_, k)| k == i);
        let mut rest = site.ground.clone();
        let mut i = 0..;
        rest.ways.retain(|_| i.next().is_some_and(|i| !is_part(&i)));
        let beside = on(&rest).is_none().then(|| {
            let p = Vec3::new(at[0], 0, at[1]);
            let by = |(_, i): &&(Id, usize)| {
                let (way, by) = site.ground.ways[*i];
                floor == site.ground.floor && off_way(p, way) < by + radius
            };
            site.parts.iter().find(by).map(|(part, _)| *part)
        });
        let beside = beside.flatten();
        let free = match beside {
            Some(_) => None,
            None => self.free_near(tree, b, (thing, &site), asleep),
        };
        Some(Found {
            who,
            at,
            beside,
            apart: site.apart,
            free,
        })
    }

    /// The grounds the open builds work on, when they are not what the bodies were given last: read again every
    /// [`READ`] while one is open, and at once when an activity begins or ends. A build counts from its proposal, with no
    /// member yet, so that nobody falls asleep between that and the first join.
    pub fn grounds_changed(
        &mut self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        now: Micros,
    ) -> Option<Vec<Worked>> {
        let all = self.activities.ids();
        if self.lockstep || !self.lockstep {
            return None;
        }
        if all == self.grounds.of && now < self.grounds.next {
            if self.grounds.next < Micros::MAX {
                self.grounds.asleep = b.sleepers().collect();
            }
            return None;
        }
        let builds = (self.activities.memberships())
            .filter(|(_, kind, _)| self.member_mode(kind) == Some("assembly"));
        let builds: Vec<(Id, Name)> = builds.map(|(id, kind, _)| (id, kind.clone())).collect();
        let next = match builds.is_empty() {
            true => Micros::MAX,
            false => now + READ,
        };
        let asleep = match builds.is_empty() {
            true => Vec::new(),
            false => sleepers(b),
        };
        let ground = |(id, kind): &(Id, Name)| {
            let thing = tree.node(tree.handle(*id)?)?.parent()?;
            let site = self.work_site(tree, &b.town, (*id, kind, thing), &asleep)?;
            Some(site.ground)
        };
        let held: Vec<Worked> = builds.iter().filter_map(ground).collect();
        let changed = (held != self.grounds.held).then(|| held.clone());
        self.grounds.of = all;
        self.grounds.next = next;
        self.grounds.held = held;
        self.grounds.asleep = asleep.into_iter().map(|(who, ..)| who).collect();
        changed
    }

    /// Whether `body` sleeps while a build is open: its crews go round them at once, for nobody can ask them aside.
    pub(in crate::engine) fn sleeps(&self, body: Id) -> bool {
        self.grounds.asleep.contains(&body)
    }

    /// The ground build `by` of `kind` works on at assembly `thing`: none once that is finished, or taken down whole.
    fn work_site(
        &self,
        tree: &Tree,
        town: &sim::walk::town::Town,
        (by, kind, thing): (Id, &Name, Id),
        asleep: &[Sleeper],
    ) -> Option<Site> {
        let h = tree.handle(thing)?;
        let filled = crate::assembly::filled(tree, thing);
        let apart = self.member_takes_apart(kind);
        let site = match apart {
            true => WorkSite::at(tree, self.asm.as_ref(), town, thing).filter(|_| filled > 0)?,
            false => self.unfinished(tree, town, thing)?,
        };
        let floor = tree.handle(site.floor)?;
        let placed = || {
            let parts = tree.children(h).unwrap_or(&[]).iter().copied();
            parts.filter(|p| tree.node(*p).is_some_and(|n| n.slot().is_some()))
        };
        let (mut ways, mut parts) = (Vec::new(), Vec::new());
        if apart {
            // What is in its place comes straight down or is handed down beside it: as wide as the part is.
            ways.extend(placed().filter_map(|p| {
                let load = self.loads.get(plain(tree.node(p)?.kind().as_str()))?;
                let on = sim::ground::scene::xform_to(tree, p, floor).ok()?;
                Some(middle_of_lay(&own_outline(load, &on)?))
            }));
        } else {
            ways.extend(site.places.iter().map(|p| ([*p, *p], STEP_CLEAR_WORK)));
            ways.extend(self.fills(tree, &site));
            let lays = self.lays(tree, site.floor, (thing, None));
            ways.extend(lays.iter().map(clear_of_lay));
            for (part, way) in self.needs(tree, &site, asleep) {
                parts.push((part, ways.len()));
                ways.push((way, STEP_CLEAR_WORK));
            }
        }
        for (_, by) in &mut ways {
            *by += STEP_CLEAR_MORE;
        }
        let floors = |p| {
            let on = tree.children(p).unwrap_or(&[]).iter();
            on.filter_map(|f| Some(tree.node(*f)?.id()))
        };
        let up = placed().flat_map(floors);
        let up = up.filter(|f| town.surfaces.contains_key(f)).collect();
        let n = i64::try_from(site.places.len()).ok()?;
        let sum = |of: fn(&Vec3) -> i64| site.places.iter().map(of).sum::<i64>() / n;
        let middle = [sum(|p| p.x), sum(|p| p.z)];
        let ground = Worked {
            by,
            floor: site.floor,
            ways,
            up,
            middle,
        };
        Some(Site {
            ground,
            parts,
            empty: filled == 0,
            apart,
        })
    }

    /// What the parts take up on the plan that go into the open places of `site`, each as it is once in its place, and
    /// the room of who carries it there.
    fn fills(&self, tree: &Tree, site: &WorkSite) -> Vec<Way> {
        let read = || {
            let (h, floor) = (tree.handle(site.id)?, tree.handle(site.floor)?);
            let plan = tree.node(h)?;
            let kind = plan.kind().as_str();
            let slots = &self.rules.kinds.get(kind)?.slots;
            let turns = &self.asm.as_ref()?.slot_turns;
            let parts = tree.children(h).unwrap_or(&[]).iter();
            let filled: BTreeSet<u64> = parts.filter_map(|p| tree.node(*p)?.slot()).collect();
            let on = sim::ground::scene::xform_to(tree, h, floor).ok()?;
            let points = sim::ground::scene::slot_points(tree, h, floor).ok()?;
            let open = points.into_iter().filter(|(k, _)| !filled.contains(k));
            let fill = |(k, pos): (u64, Vec3)| {
                let turn = crate::assembly::slot_turn(turns, kind, k).ok()?;
                let rot = on.rot.then(turn).ok()?;
                let x = sim::ground::scene::Xform { pos, rot };
                let loads = slots
                    .get(&k)?
                    .iter()
                    .filter_map(|part| self.loads.get(part));
                let lays: Vec<Way> = loads
                    .filter_map(|load| Some(clear_of_lay(&own_outline(load, &x)?)))
                    .collect();
                Some(lays)
            };
            Some(open.filter_map(fill).flatten().collect())
        };
        read().unwrap_or_default()
    }

    /// The loose parts on its ground that the open places of `site` need, one each, and where each lies along its length:
    /// first those nobody sleeps beside, the nearest first. What lies about beyond that stops nobody.
    fn needs(&self, tree: &Tree, site: &WorkSite, asleep: &[Sleeper]) -> Vec<(Id, [Vec3; 2])> {
        let read = || {
            let (h, floor) = (tree.handle(site.id)?, tree.handle(site.floor)?);
            let slots = &(self.rules.kinds.get(tree.node(h)?.kind().as_str())?).slots;
            let parts = tree.children(h).unwrap_or(&[]).iter();
            let filled: BTreeSet<u64> = parts.filter_map(|p| tree.node(*p)?.slot()).collect();
            let mut open: Vec<&BTreeSet<String>> = (slots.iter())
                .filter(|(k, kinds)| {
                    !filled.contains(k) && kinds.iter().any(|kind| self.loads.contains_key(kind))
                })
                .map(|(_, kinds)| kinds)
                .collect();
            open.sort_by_key(|kinds| kinds.len());
            let slept_by = |way: [Vec3; 2]| {
                asleep.iter().any(|(_, (on, [x, z]), r)| {
                    *on == site.floor
                        && off_way(Vec3::new(*x, 0, *z), way)
                            < STEP_CLEAR_WORK + STEP_CLEAR_MORE + r
                })
            };
            let loose = |p: &Handle| {
                let n = tree.node(*p).filter(|n| n.slot().is_none())?;
                let kind = plain(n.kind().as_str());
                let load = (open.iter().any(|kinds| kinds.contains(kind)))
                    .then(|| self.loads.get(kind))??;
                let on = sim::ground::scene::xform_to(tree, *p, floor).ok()?;
                let a = on.point(load.middle.minus(load.long).ok()?).ok()?;
                let z = on.point(load.middle.plus(load.long).ok()?).ok()?;
                let (gap, _) = site.nearest([(a.x + z.x) / 2, (a.z + z.z) / 2])?;
                Some((slept_by([a, z]), gap, n.id(), kind.to_owned(), [a, z]))
            };
            let lying = tree.children(floor).unwrap_or(&[]).iter();
            let mut lying: Vec<_> = lying.filter_map(loose).collect();
            lying.sort_by_key(|(slept, gap, id, ..)| (*slept, *gap, *id));
            let mut out = Vec::new();
            for kinds in open {
                if let Some(i) = lying.iter().position(|(_, _, _, k, _)| kinds.contains(k)) {
                    let (_, _, id, _, way) = lying.remove(i);
                    out.push((id, way));
                }
            }
            Some(out)
        };
        read().unwrap_or_default()
    }

    /// The place nearest where the plan of `site` is at which its places and the ground its parts are laid down on are
    /// ground to stand on, level, and nobody sleeps or builds there: in its floor's frame, and how far off. None for one
    /// with a part in its place.
    fn free_near(
        &self,
        tree: &Tree,
        b: &crate::bodies::Bodies,
        (thing, site): (Id, &Site),
        asleep: &[Sleeper],
    ) -> Option<([i64; 2], i64)> {
        let ground = &site.ground;
        let n = tree.node(tree.handle(thing)?)?;
        let at = (n.place().filter(|_| site.empty && !site.apart))?.position;
        if n.parent() != Some(ground.floor) {
            return None;
        }
        let surface = b.town.surfaces.get(&ground.floor)?;
        let height = |[x, z]: [i64; 2]| {
            let frame = replica::pose::Frame {
                node: ground.floor,
                slot: None,
            };
            let (at, facing) = (Vec3::new(x, 0, z), replica::pose::Quat::IDENTITY);
            let on = surface.place(ground.floor, frame, at, facing).ok()?;
            Some(on.pose.position.y)
        };
        let own = |i: &usize| !site.parts.iter().any(|(_, k)| k == i);
        let ways: Vec<Way> = (0..ground.ways.len())
            .filter(own)
            .map(|i| ground.ways[i])
            .collect();
        // Along each stretch and at both sides of it, as far as a crew walks: one in each cell of [`CELL`].
        let points: BTreeMap<[i64; 2], [i64; 2]> = (ways.iter())
            .flat_map(|([p, q], by)| {
                let off = [[0, 0], [*by, 0], [-by, 0], [0, *by], [0, -by]];
                let mid = Vec3::new((p.x + q.x) / 2, 0, (p.z + q.z) / 2);
                [*p, mid, *q].map(|s| off.map(|[x, z]| [s.x + x, s.z + z]))
            })
            .flatten()
            .map(|p| (p.map(|v| v.div_euclid(CELL)), p))
            .collect();
        // Nor on the plan of another assembly, begun or not (#9242), or where an open build works.
        let work = WorkSite::at(tree, self.asm.as_ref(), &b.town, thing)?;
        let far = RING * RINGS + STEP_CLEAR_FAR + STEP_CLEAR_MOST;
        let plans = self.others_within(tree, &b.town, &work, far);
        let others: Vec<Way> = (self.grounds.held.iter())
            .filter(|w| w.floor == ground.floor && w.by != ground.by)
            .flat_map(|w| w.ways.iter().copied())
            .chain(plans)
            .collect();
        let free = |[dx, dz]: [i64; 2]| {
            let over = |p: Vec3| Vec3::new(p.x + dx, p.y, p.z + dz);
            let moved = Worked {
                ways: ways
                    .iter()
                    .map(|([p, q], by)| ([over(*p), over(*q)], *by))
                    .collect(),
                up: BTreeSet::new(),
                ..*ground
            };
            let level = height([at.x + dx, at.z + dz]);
            !asleep.iter().any(|(_, at, r)| moved.holds(*at, *r))
                && level.is_some_and(|level| {
                    points.values().all(|[x, z]| {
                        let p = [x + dx, z + dz];
                        let on = Vec3::new(p[0], 0, p[1]);
                        !others.iter().any(|(w, by)| off_way(on, *w) < *by)
                            && height(p).is_some_and(|y| (y - level).abs() <= LEVEL)
                    })
                })
        };
        let round = (1..=RINGS).flat_map(|k| ROUND.iter().map(move |dir| (k * RING, dir)));
        for (far, (c, s)) in round {
            let by = [far * c / 1000, far * s / 1000];
            if free(by) {
                return Some(([at.x + by[0], at.z + by[1]], far));
            }
        }
        None
    }
}

/// Everybody asleep, where they lie.
fn sleepers(b: &crate::bodies::Bodies) -> Vec<Sleeper> {
    let c = &b.runner.controller;
    let one = |id| Some((id, join_place(c, &b.slots, id)?, class_radius(c, id) * 1000));
    b.sleepers().filter_map(one).collect()
}
