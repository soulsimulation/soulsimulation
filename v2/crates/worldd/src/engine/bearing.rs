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

    fn covered(&self, tree: &Tree, ground: Id, seated: &Seated) -> Option<bool> {
        let frame = tree.handle(ground)?;
        let mut spans = Vec::new();
        for (i, (id, _, [lo, hi])) in seated.parts.iter().enumerate() {
            if *hi != self.y || lo >= hi {
                continue;
            }
            let handle = tree.handle(*id)?;
            let node = tree.node(handle)?;
            if !node.fields().contains_key(&F_SOLIDS)
                || !matches!(
                    xform_to(tree, handle, frame).ok()?.rot.parts(),
                    [_, 0, _, 0]
                )
            {
                continue;
            }
            if let Some(span) =
                Span::contact(self.shapes.each_ref(), &seated.fixed.quads[i], self.delta)
            {
                spans.push(span);
            }
        }
        Some(Span::covered(spans))
    }
}

pub(super) fn observe(
    tree: &Tree,
    crew: Id,
    load: &Load,
    fixed: Option<&Seated>,
    step: (&crate::assembly::Setting, Pose, bool),
    at: Micros,
    point: &str,
) {
    let (s, next, back) = step;
    let Some(h) = holds_on(tree, crew) else {
        return;
    };
    let Some(bodies) = grips::holders_of(Some(&h), s.part) else {
        return;
    };
    if bodies.len() >= load.crew as usize || h.phase == grips::RELEASED {
        return;
    }
    let path = Slide::at(tree, crew, s.part, load, [s.checked.1, next]);
    let ok = path
        .as_ref()
        .and_then(|p| p.covered(tree, s.ground, fixed?));
    let here = Slide::at(tree, crew, s.part, load, [next, next])
        .and_then(|p| p.covered(tree, s.ground, fixed?));
    eprintln!(
        "CONTACT {point} {} {} {} {} {back} {} {} {} {} {} {} {} {} {ok:?} {here:?} {} {}",
        at / 50_000,
        s.part.counter(),
        bodies.len(),
        load.crew,
        s.fed.len(),
        s.taken.len(),
        s.checked.1.0.x,
        s.checked.1.0.y,
        s.checked.1.0.z,
        next.0.x,
        next.0.y,
        next.0.z,
        fixed.is_some(),
        h.phase
    );
}
