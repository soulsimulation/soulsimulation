//! #6503: what lies in the way where a crew of a joined build is to lay its part down to be raised, and it would tip.
//!
//! Read once in [`READ`] while that set-down is refused, never while the crew carries the part away: with where each
//! thing lay then. So whatever is moved from there, on that walk too, has the place tried again once the part is down
//! ([`crate::assembly::Assembly::skip_lying`]).
use super::*;
use crate::assembly::{Rested, Stated, all_met_at_rest, rested};
use sim::activity::Tested;
use sim::activity::carry::UNBALANCED;

/// How often it is read, µs of world time.
const READ: Micros = 1_000_000;

/// What lies in the way of one crew's part.
pub(in crate::engine) struct Lies {
    part: Id,
    read: Micros,
    /// All that lies in either way to lay the part down there, with where it lay: moving any of it may do.
    watch: Vec<(Id, Option<Rested>)>,
    /// What the build names of that, with whether it can be carried away. Only what everybody may know of.
    named: Vec<(Id, bool)>,
    /// The same in words, with what can be done about it.
    said: String,
}

impl Lies {
    /// What the build says of it: nothing, or a full stop and the sentences after it.
    pub(super) fn said(&self) -> &str {
        &self.said
    }

    /// Why the place is passed over.
    fn reason(&self) -> Stated {
        let detail = format!(
            "its part would tip where it is laid down to be raised{}",
            self.said
        );
        Stated {
            refusal: refusal(UNBALANCED, detail),
            tested: (self.named.first()).map(|&(thing, loose)| Tested::AtRest {
                thing: Some(thing),
                loose,
            }),
        }
    }
}

impl Engine {
    /// `crew`'s part would tip where it is laid down to be raised at `place`, `why`: what the build says of it, what lies
    /// there named.
    pub(super) fn tips_there(
        &mut self,
        tree: &Tree,
        crew: Id,
        place: (Id, u64),
        why: Refusal,
        now: Micros,
    ) -> Refusal {
        let Some(part) = self.carries.get(&crew).map(|k| k.board) else {
            return why;
        };
        let last = self.lies.get(&crew).filter(|l| l.part == part);
        if last.is_none_or(|l| now - l.read >= READ) {
            let (watch, named) = self.lies_there(tree, crew, place).unwrap_or_default();
            let lies = Lies {
                part,
                read: now,
                watch: watch.iter().map(|t| (*t, rested(tree, *t))).collect(),
                said: self.in_the_way_said(tree, &named),
                named,
            };
            self.lies.insert(crew, lies);
        }
        let said = self.lies.get(&crew).map_or("", |l| l.said.as_str());
        if said.is_empty() {
            return why;
        }
        refusal(
            why.name,
            format!("{}{said}", why.detail.trim_end_matches('.')),
        )
    }

    /// The crew that has let its part down has its place `place` passed over, for `reason` (the body it names stood at
    /// `stood`): where the part would tip, for what lay in the way there. Where that is another part that would do for
    /// the place, as one the build itself laid aside, that one is taken next.
    pub(super) fn passes_over(
        &mut self,
        tree: &Tree,
        (parent, crew): (Id, Id),
        place: (Id, u64),
        (reason, stood): (Stated, Option<Vec3>),
        now: Micros,
    ) -> Refusal {
        let joins = self.build_joins(parent);
        let lies = self.lies.remove(&crew);
        let would_do = |id: Id| {
            let node = |id| tree.node(tree.handle(id)?);
            let plan = node(place.0)?;
            let rules = self.rules.kinds.get(plan.kind().as_str())?;
            let admits = rules.slots.get(&place.1)?;
            let part = node(id).filter(|n| n.slot().is_none())?;
            Some(admits.contains(plain(part.kind().as_str())))
        };
        let tried = lies.as_ref().filter(|l| {
            let mut things = l.watch.iter();
            things.any(|w| would_do(w.0) == Some(true))
        });
        let tried = tried.map(|l| l.part);
        let Some(asm) = self.asm.as_mut() else {
            return reason.refusal;
        };
        match lies.filter(|_| reason.refusal.name == UNBALANCED) {
            Some(l) => {
                let named: Vec<Id> = l.named.iter().map(|t| t.0).collect();
                let reason = l.reason();
                let lies = (&named[..], l.watch, tried);
                asm.skip_lying(tree, place, reason, joins, lies, now)
            }
            None => asm.skip(tree, place, reason, joins, stood, now),
        }
    }

    /// What keeps `crew`'s part from being laid down to be raised at `place`, by id. First all of it: what lies under the
    /// part on the one side of the place and on the other, for moving any of it may do. Then what is named, each with
    /// whether it can be carried away: what shuts the other side, where only loose things do, else what lies under the
    /// part. Only what everybody may know of, and never the plan.
    #[allow(clippy::type_complexity)]
    fn lies_there(
        &self,
        tree: &Tree,
        crew: Id,
        place: (Id, u64),
    ) -> Option<(BTreeSet<Id>, Vec<(Id, bool)>)> {
        let k = self.carries.get(&crew)?;
        let (ground, load) = (k.ground, &k.load);
        let node = tree.node(tree.handle(k.board)?)?;
        let kind = plain(node.kind().as_str());
        let spec = *self.raise_specs.get(kind)?;
        let (lay, from, shut) = self
            .member_raise_lay(tree, ground, place, kind, spec, load)
            .ok()?;
        let outline = sim::activity::carry::resting_outline(load, load.lying(lay).ok()?).ok()?;
        let beneath = |q: &sim::activity::carry::Quad| {
            all_met_at_rest(tree, ground, &|f| {
                let f = f.seen_from(lay.0.y - load.rest);
                f.hit_but(q, [0, 2 * load.rest], &[]).is_some()
            })
        };
        let under = beneath(&outline);
        let shuts = shut.map_or_else(Vec::new, |(geo, slot)| {
            all_met_at_rest(tree, ground, &|f| !geo.clear_to(&f.seen_from(slot.y), slot))
        });
        // Led to the other side already, it had no rest on the first either: the same outline, half round the place.
        let first = from.map_or_else(Vec::new, |at| {
            beneath(&outline.map(|p| [2 * at.x - p[0], 2 * at.z - p[1]]))
        });
        let all = under.iter().chain(&shuts).chain(&first).map(|t| t.0);
        let all = all.filter(|id| *id != place.0).collect();
        let open = |met: &[(Id, bool)]| {
            let seen = |id: Id| id != place.0 && self.open_obstacle(tree, id);
            !met.is_empty() && met.iter().all(|t| seen(t.0))
        };
        let named = if open(&shuts) && shuts.iter().all(|t| t.1) {
            shuts
        } else if open(&under) {
            under
        } else {
            Vec::new()
        };
        Some((all, named))
    }

    /// The things `named` that are in a part's way, in words, with who can take them out of it. Empty for none.
    fn in_the_way_said(&self, tree: &Tree, named: &[(Id, bool)]) -> String {
        let crew = |id: Id| {
            let node = tree.handle(id).and_then(|h| tree.node(h))?;
            let kind = node.kind();
            Some(self.loads.get(plain(kind.as_str()))?.crew)
        };
        let each: Vec<String> = (named.iter())
            .map(|(id, loose)| match crew(*id).filter(|_| *loose) {
                Some(1) => format!("{} (one can carry it)", show(*id)),
                Some(n) => format!("{} (it takes {n} to carry it)", show(*id)),
                None => show(*id),
            })
            .collect();
        if each.is_empty() {
            return String::new();
        }
        format!(
            ". In the way: {}. Whoever may move it can take it aside: the build then goes on here by itself",
            each.join(", ")
        )
    }
}
