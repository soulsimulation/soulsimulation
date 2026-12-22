//! A level slide with fewer than the full crew needs continuous contact
//! under both the held outline and the material recorded on the load.
use super::*;
use replica::kinds::solid::{F_SOLIDS, now};
use replica::pose::Quat;
use sim::activity::carry::Quad;
use sim::ground::scene::xform_to;
use span::Span;

mod span;

type Pose = (Vec3, Quat);

struct Slide {
    shapes: [Quad; 2],
    y: i64,
    delta: [i64; 2],
}
impl Slide {
    fn at(
        tree: &Tree,
        crew: Id,
        part: Id,
        load: &Load,
        [(p, q), (end, turn)]: [Pose; 2],
    ) -> Option<Self> {
        if p.y != end.y || q != turn {
            return None;
        }
        let node = tree.node(tree.handle(part)?)?;
        let slot = node.place()?;
        let orientation = q.then(slot.orientation).ok()?;
        if !matches!(orientation.parts(), [_, 0, _, 0]) {
            return None;
        }
        let at = p.plus(q.rotate(slot.position).ok()?).ok()?;
        let boxes = now(node.fields(), at, orientation).ok()?;
        let [material] = boxes.as_slice() else {
            return None;
        };
        let (full, band) = held_outline(tree, (crew, part), load, (p, q))?;
        if material.y0 != band[0] || material.y1 <= material.y0 {
            return None;
        }
        Some(Self {
            shapes: [full, material.ring],
            y: material.y0,
            delta: [end.x.checked_sub(p.x)?, end.z.checked_sub(p.z)?],
        })
    }

    fn spans(&self, tree: &Tree, ground: Id, seated: &Seated) -> Option<Vec<Span>> {
        let frame = tree.handle(ground)?;
        let mut spans = Vec::new();
        // The seated index is a list of candidates. Count only rows on
        // the actual installed node, never a cached top or a kind's box.
        let mut seen = BTreeSet::new();
        for (id, _, [lo, hi]) in &seated.parts {
            if *hi != self.y || lo >= hi || !seen.insert(*id) {
                continue;
            }
            let Some(handle) = tree.handle(*id) else {
                continue;
            };
            let node = tree.node(handle)?;
            if !node.fields().contains_key(&F_SOLIDS) || node.slot().is_none() {
                continue;
            }
            let mut parent = handle;
            while parent != frame && !sim::ground::scene::carried(tree, parent) {
                let Some(next) = tree.node(parent)?.parent().and_then(|p| tree.handle(p)) else {
                    break;
                };
                parent = next;
            }
            if parent != frame {
                continue;
            }
            let x = xform_to(tree, handle, frame).ok()?;
            if !matches!(x.rot.parts(), [_, 0, _, 0]) {
                continue;
            }
            let rows = now(node.fields(), x.pos, x.rot).ok()?;
            for row in &rows {
                if row.y1 != self.y
                    || row.y0 >= row.y1
                    || rows.len() > 1 && row.y1 - row.y0 >= replica::kinds::place::FLAT * 1000
                {
                    continue;
                }
                if let Some(span) = Span::contact(self.shapes.each_ref(), &row.ring, self.delta) {
                    spans.push(span);
                }
            }
        }
        Some(spans)
    }
}

fn needed() -> Refusal {
    refusal(
        crate::held_way::UNHELD,
        "A crew is using this support. Keep another support under the part or wait until the crew takes its weight.",
    )
}

fn assigned(tree: &Tree, crew: Id, h: &Holds) -> BTreeSet<Id> {
    h.holds
        .iter()
        .map(|v| v.body)
        .filter(|b| {
            sim::slots::hands::on_load(tree, *b)
                .is_some_and(|g| g.activity == crew && g.load == h.load)
        })
        .collect()
}

impl Engine {
    /// Test the visible grip record and any accepted movement awaiting
    /// publication. A pending pickup can change both the crew's slot and
    /// its position; use its own slot to read the two material outlines.
    pub(super) fn keep_bearing(
        &self,
        live: &Tree,
        preview: &Tree,
        pending: Option<&Tree>,
    ) -> R<()> {
        let mut keys = self.set_held.keys().copied().collect::<BTreeSet<_>>();
        keys.extend(self.riding.iter().map(|r| r.0));
        keys.extend(self.carries.keys().copied());
        keys.extend(self.carry_landings.keys().copied());
        for (i, state) in std::iter::once(live).chain(pending).enumerate() {
            let mut frames = BTreeMap::new();
            let mut after_step = None;
            for &crew in &keys {
                let Some(h) = holds_on(state, crew).filter(|h| h.phase != grips::RELEASED) else {
                    continue;
                };
                let Some(node) = state
                    .handle(h.load)
                    .and_then(|v| state.node(v))
                    .filter(|n| n.parent() == Some(crew))
                else {
                    continue;
                };
                let Some(load) = self.loads.for_kind(node.kind().as_str()) else {
                    continue;
                };
                let required = load.crew as usize;
                if required < 2 {
                    continue;
                }
                let Some(parent) = state
                    .handle(crew)
                    .and_then(|v| state.node(v))
                    .and_then(|n| n.parent())
                else {
                    continue;
                };
                let holders = assigned(state, crew, &h);
                let carry = self
                    .carries
                    .get(&crew)
                    .or_else(|| self.carry_landings.get(&crew).map(|r| &r.0))
                    .filter(|c| c.board == h.load);
                let setting = self.asm.as_ref().and_then(|a| {
                    a.fitting()
                        .find(|q| q.0 == crew && q.1.part == h.load)
                        .map(|q| q.1)
                });
                let ground = setting
                    .map(|s| s.ground)
                    .or_else(|| carry.map(|c| c.ground))
                    .unwrap_or(parent);

                let mut paths = Vec::new();
                if holders.len() < required {
                    let here = xform_to(
                        state,
                        state.handle(crew).ok_or_else(needed)?,
                        state.handle(ground).ok_or_else(needed)?,
                    )
                    .map_err(|_| needed())?;
                    let pose = (here.pos, here.rot);
                    paths.push([pose; 2]);
                    if let Some(s) = setting {
                        if pose != s.checked.1 {
                            paths.push([pose, s.checked.1]);
                            paths.push([s.checked.1; 2]);
                        }
                    }
                    if let Some(lower) = carry
                        .and_then(|c| c.hoist)
                        .filter(|_| h.phase == grips::SUPPORTED_RETURN)
                    {
                        paths.push([lower.at, lower.to]);
                    }
                }
                if setting.is_some()
                    && let Some(span) = self
                        .asm
                        .as_ref()
                        .and_then(|a| a.bearing_span(crew, &holders, required))
                {
                    if span[0].0.y != span[1].0.y || span[0].1 != span[1].1 {
                        paths.push([span[0]; 2]);
                        paths.push([span[1]; 2]);
                    } else {
                        paths.push(span);
                    }
                }
                for path in paths {
                    let Some(slide) = Slide::at(state, crew, h.load, load, path) else {
                        continue;
                    };
                    if i > 0 && after_step.is_none() {
                        after_step = Some(self.member_tree(preview).map_err(|_| needed())?);
                    }
                    let next = after_step.as_ref().unwrap_or(preview);
                    let (before, after) = match frames.entry(ground) {
                        std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
                        std::collections::btree_map::Entry::Vacant(e) => e.insert((
                            seated(state, &self.loads, ground, Some(0)).map_err(|_| needed())?,
                            seated(next, &self.loads, ground, Some(0)).map_err(|_| needed())?,
                        )),
                    };
                    let old = slide.spans(state, ground, before).ok_or_else(needed)?;
                    if !old.is_empty() {
                        let new = Slide::at(next, crew, h.load, load, path)
                            .and_then(|p| p.spans(next, ground, after))
                            .ok_or_else(needed)?;
                        if !Span::preserves(old, new) {
                            return Err(needed());
                        }
                    }
                    // A supported return already has a stricter promise
                    // through its balanced endpoint. Keep it as well.
                    if h.phase == grips::SUPPORTED_RETURN
                        && let Some(c) = carry
                    {
                        let borne = |t: &Tree, s: &Seated| {
                            c.on_seated_material(t, &self.entries, &s.fixed, |k| {
                                s.parts.get(k).map(|p| p.0)
                            })
                        };
                        if borne(state, before) && !borne(next, after) {
                            return Err(needed());
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

/// Before the mover commits either a controller sample or a catch-up
/// step, use only actual hands that stay on through this sample.
pub(super) fn advance(tree:&Tree,crew:Id,load:&Load,fixed:&BTreeMap<Id,FixedRead>,tracks:&mut crate::assembly::Assembly,at:Micros)->bool{
    let now=std::time::Instant::now();
    let result=measure(tree,crew,load,fixed,tracks,at);
    let elapsed=now.elapsed().as_nanos();
    eprintln!("COST MOVE {} {elapsed} {result}",at/50_000);
    result
}
fn measure(
    tree: &Tree,
    crew: Id,
    load: &Load,
    fixed: &BTreeMap<Id, FixedRead>,
    tracks: &mut crate::assembly::Assembly,
    at: Micros,
) -> bool {
    if load.crew < 2 || !tracks.feeding(crew) {
        return true;
    }
    let active = holds_on(tree, crew)
        .map(|h| assigned(tree, crew, &h))
        .unwrap_or_default();
    let count = active.len();
    let Some(left) = tracks.keeping_hands(crew, at, active) else {
        return true;
    };
    if left >= load.crew as usize {
        return true;
    }
    let Some((s, node, back)) = tracks.fit_step(crew, at) else {
        return true;
    };
    if s.blocked.is_some() || at < s.checked.0 {
        return false;
    }
    let start = if count < load.crew as usize {
        s.checked.1
    } else {
        node
    };
    let covers = || {
        let slide = Slide::at(tree, crew, s.part, load, [start, node])?;
        slide
            .spans(tree, s.ground, &fixed.get(&s.ground)?.3)
            .map(Span::covered)
    };
    if left > 0 && covers() == Some(true) {
        return true;
    }
    s.blocked = Some(needed().into());
    s.halted = back;
    false
}
