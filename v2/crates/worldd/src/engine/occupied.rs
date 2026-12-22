//! An ordinary carry is absent from the walkers' map. Only creator
//! material writes need this additional check at commit. Lowerings,
//! including prepared transfers, keep their existing separate checks.
use super::*;
use replica::effects::{Body, Change, TransferRec};
use replica::kinds::solid::{F_SOLIDS, corners, row_corners};
use sim::ground::scene::{F_SLOTS, Xform, carried, xform_to};

type Points = [Vec3; 8];

fn changed(effects: &[Effect], mut visit: impl FnMut(Id, bool)) {
    for effect in effects {
        match &effect.body {
            Body::Transfer(TransferRec::Leave { node, .. }) => visit(*node, true),
            Body::Changes(rows) => {
                for row in rows {
                    match &row.change {
                        Change::Reparent { node, .. } => visit(*node, true),
                        Change::Motion(h) => visit(h.node, true),
                        Change::Create { node, fields, .. } if fields.contains_key(&F_SOLIDS) => {
                            visit(*node, false)
                        }
                        Change::Set { node, field, .. } | Change::Rows { node, field, .. }
                            if matches!(*field, F_SLOTS | F_SOLIDS) =>
                        {
                            visit(*node, *field == F_SLOTS)
                        }
                        _ => (),
                    }
                }
            }
            _ => (),
        }
    }
}

pub(crate) fn changes_material(effects: &[Effect]) -> bool {
    let mut any = false;
    changed(effects, |_, _| any = true);
    any
}

fn occupied() -> Refusal {
    refusal(
        "carry.occupied",
        "A carried load occupies this place. Move the edit clear or wait for the crew to pass.",
    )
}

/// Find the fixed material actually moved or added by the edit. A
/// changed field affects its own rows only. A changed slot or pose can
/// move every descendant. Track visits so nested edits share one walk.
fn affected(tree: &Tree, effects: &[Effect]) -> BTreeSet<Id> {
    let mut roots = Vec::new();
    let mut visit = BTreeSet::new();
    let mut nodes = BTreeSet::new();
    changed(effects, |id, descend| {
        if descend {
            roots.push(id);
        } else {
            nodes.insert(id);
        }
    });
    while let Some(id) = roots.pop() {
        if !visit.insert(id) {
            continue;
        }
        nodes.insert(id);
        if let Some(children) = tree.handle(id).and_then(|h| tree.children(h)) {
            roots.extend(
                children
                    .iter()
                    .filter_map(|h| tree.node(*h).map(|n| n.id())),
            );
        }
    }
    nodes
}

fn fixed(tree: &Tree, id: Id, frame: Id) -> R<Vec<Points>> {
    let Some(mut h) = tree.handle(id) else {
        return Ok(Vec::new());
    };
    let root = h;
    let Some(rows) = tree.node(h).and_then(|n| n.fields().get(&F_SOLIDS)) else {
        return Ok(Vec::new());
    };
    let Some(to) = tree.handle(frame) else {
        return Ok(Vec::new());
    };
    while h != to {
        if carried(tree, h) {
            return Ok(Vec::new());
        }
        let Some(parent) = tree
            .node(h)
            .and_then(|n| n.parent())
            .and_then(|n| tree.handle(n))
        else {
            return Ok(Vec::new());
        };
        h = parent;
    }
    let x = xform_to(tree, root, to).map_err(|_| occupied())?;
    boxes(rows, x)
}

fn boxes(rows: &Value, x: Xform) -> R<Vec<Points>> {
    let Value::Array(list) = rows else {
        return Err(occupied());
    };
    list.iter()
        .map(|r| row_corners(r, x.pos, x.rot).map_err(|_| occupied()))
        .collect()
}

fn frame_of(tree: &Tree, mut id: Id) -> R<Id> {
    loop {
        let n = tree
            .handle(id)
            .and_then(|h| tree.node(h))
            .ok_or_else(occupied)?;
        if plain(n.kind().as_str()) == sim::ground::scene::GROUND || n.place().is_none() {
            return Ok(id);
        }
        let Some(parent) = n.parent() else {
            return Ok(id);
        };
        id = parent;
    }
}

fn transform(tree: &Tree, id: Id, frame: Id) -> R<Xform> {
    xform_to(
        tree,
        tree.handle(id).ok_or_else(occupied)?,
        tree.handle(frame).ok_or_else(occupied)?,
    )
    .map_err(|_| occupied())
}

impl Engine {
    // Trial only. Both published and checked slot poses on a level feed.
    fn trial_steering(&self,live:&Tree,preview:&Tree)->R<()>{
        let mut keys=self.set_held.keys().copied().collect::<BTreeSet<_>>();
        keys.extend(self.riding.iter().map(|r|r.0));
        keys.extend(self.carries.keys().copied());
        keys.extend(self.carry_landings.keys().copied());
        let pending=if self.out.is_empty()&&self.forms_out.is_empty(){None}else{Some(self.member_tree(live)?)};
        for crew in keys {
            for state in std::iter::once(live).chain(pending.as_ref()){
                let Some(h)=holds_on(state,crew) else{continue};
                if h.phase==grips::RELEASED {continue;}
                let Some(part)=state.handle(h.load).and_then(|b|state.node(b)) else{continue};
                let Some(load)=self.loads.for_kind(part.kind().as_str()) else{continue};
                if load.crew<=1||part.parent()!=Some(crew){continue;}
                let Some(slot)=part.place() else{continue};
                let Some(frame)=state.handle(crew).and_then(|a|state.node(a)).and_then(|a|a.parent()) else{continue};
                let a=transform(state,crew,frame)?;
                let mut poses=vec![(a.pos,a.rot)];
                if let Some(s)=self.asm.as_ref().and_then(|a|a.fitting().find(|x|x.0==crew)).map(|r|r.1)
                    && s.ground==frame && s.checked.1!=poses[0]{poses.push(s.checked.1);}
                if h.holds.len()!=1{poses.clear();}
                if let Some(a)=self.asm.as_ref(){poses.extend(a.trial_limited(crew));}
                if poses.is_empty(){continue;}
                let before=seated(live,&self.loads,frame,Some(0)).unwrap();
                let after=seated(preview,&self.loads,frame,Some(0)).unwrap();
                if std::env::var_os("MEASURE").is_none(){eprintln!("PROOF FUTURE {} {:?} {:?}",poses.len(),poses.first(),poses.last());}
                let start=poses[0];let end=*poses.last().unwrap();
                assert!(poses.iter().all(|r|r.0.y==start.0.y&&r.0.z==start.0.z&&r.1==start.1));
                let d=[end.0.x-start.0.x,end.0.z-start.0.z];
                for (p,q) in [start]{
                    let origin=p.plus(q.rotate(slot.position).map_err(|_|occupied())?).map_err(|_|occupied())?;
                    let rot=q.then(slot.orientation).map_err(|_|occupied())?;
                    if !matches!(rot.parts(),[_,0,_,0]){continue;}
                    let supports=|tree:&Tree,fixed:&Seated|->Option<Vec<Span>>{
                        let held=tree.node(tree.handle(h.load)?)?;
                        let rows=replica::kinds::solid::now(held.fields(),origin,rot).ok()?;
                        let [b]=rows.as_slice() else{return None};
                        let (full,band)=held_outline(state,(crew,h.load),load,(p,q))?;
                        if b.y0!=band[0]{return None;}

                        let mut found=vec![];
                        for (i,(id,_,[lo,hi])) in fixed.parts.iter().enumerate(){
                            if *id==h.load||*hi!=b.y0||lo>=hi{continue;}
                            let support=tree.node(tree.handle(*id)?)?;
                            if support.fields().contains_key(&F_SOLIDS)&&matches!(transform(tree,*id,frame).ok()?.rot.parts(),[_,0,_,0]){if let Some(x)=span([&b.ring,&full],&fixed.fixed.quads[i],d){found.push(x);}}
                        }
                        Some(found)
                    };
                    let Some(old)=supports(live,&before)else{continue};
                    let new=supports(preview,&after).unwrap_or_default();
                    if std::env::var_os("MEASURE").is_none(){eprintln!("PROOF {p:?} {old:?} {new:?}");}
                    if covers(old)&&!covers(new){
                        return Err(refusal(crate::held_way::UNHELD,"A crew is using this support. Keep another support under the part or wait until the crew takes its weight."));
                    }
                }
            }
        }
        Ok(())
    }
    pub(crate) fn active_loads(&self) -> bool {
        !self.set_held.is_empty()||!self.riding.is_empty()||!self.carry_landings.is_empty()||!self.carries.is_empty()
    }

    pub(crate) fn clear_of_loads(&self, live: &Tree, preview: &Tree, effects: &[Effect]) -> R<()> {
        if !self.active_loads() {
            return Ok(());
        }
        if changes_material(effects) {
            if std::env::var_os("MEASURE").is_some(){
                let mut times=vec![];
                for _ in 0..31 {
                    let now=std::time::Instant::now();
                    let _=std::hint::black_box(self.trial_steering(live,preview));
                    times.push(now.elapsed().as_nanos());
                }
                times.sort();eprintln!("COST {} {}",times[15],times[29]);
            }
            self.trial_steering(live,preview)?;
        }
        let touched = affected(preview, effects);
        if touched.is_empty() {
            return Ok(());
        }
        // The controller has stepped. The crew effects that survived
        // that step are written after creator edits. Check those as
        // well as the last recorded pose, never a proposed step.
        let mut pending = None;
        let mut frames = BTreeMap::new();
        for carry in self.carries.values().filter(|c| !c.lowering()) {
            let frame = frame_of(live, carry.ground)?;
            // A changed ancestor may move the whole crew relative to
            // otherwise unchanged material. A creator cannot transport
            // a crew with a live carry by moving its work surface.
            for id in [carry.activity, carry.ground] {
                if touched.contains(&id) && live.handle(id).is_some() {
                    let old = transform(live, id, frame)?;
                    let new = transform(preview, id, frame)?;
                    if old.pos != new.pos || old.rot != new.rot {
                        return Err(occupied());
                    }
                }
            }
            let additions = match frames.entry(frame) {
                std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::btree_map::Entry::Vacant(e) => {
                    let mut added = Vec::new();
                    for &id in &touched {
                        let now = fixed(preview, id, frame)?;
                        if now.is_empty() {
                            continue;
                        }
                        let old = fixed(live, id, frame)?.into_iter().collect::<BTreeSet<_>>();
                        added.extend(now.into_iter().filter(|s| !old.contains(s)));
                    }
                    e.insert(added)
                }
            };
            if additions.is_empty() {
                continue;
            }
            if pending.is_none() && (!self.out.is_empty() || !self.forms_out.is_empty()) {
                pending = Some(self.member_tree(live).map_err(|_| occupied())?);
            }
            let attached = |tree: &Tree| {
                tree.handle(carry.board)
                    .and_then(|h| tree.node(h))
                    .is_some_and(|n| n.parent() == Some(carry.activity))
            };
            let mut held = Vec::new();
            if attached(live) {
                held.extend(self.held_material(live, carry, frame)?);
            }
            if let Some(tree) = &pending {
                held.extend(self.held_material(tree, carry, frame)?);
            } else if !attached(live) {
                return Err(occupied());
            }
            for held in held {
                for added in additions.iter() {
                    if super::penetration::intersects(&held, added) != Some(false) {
                        return Err(occupied());
                    }
                }
            }
        }
        Ok(())
    }
}

impl Engine {
    fn held_material(&self, live: &Tree, carry: &Carry, frame: Id) -> R<Vec<Points>> {
        let node = |id| {
            live.handle(id)
                .and_then(|h| live.node(h))
                .ok_or_else(occupied)
        };
        let part = node(carry.board)?;
        if part.parent() != Some(carry.activity) || part.slot() != Some(sim::activity::carry::SLOT)
        {
            return Err(occupied());
        }
        let slot = part.place().ok_or_else(occupied)?;
        let pose = transform(live, carry.activity, frame)?;
        let recorded = part.fields().get(&F_SOLIDS);
        if matches!(recorded,Some(Value::Array(rows)) if rows.is_empty()) {
            return Ok(Vec::new());
        }
        let kind = part.kind().as_str();
        let exact = replica::kinds::defined::entry_named(live, kind);
        let entry = exact.as_ref().or_else(|| {
            self.entries
                .obj()?
                .iter()
                .map(|(_, e)| e)
                .find(|e| e.get("kind").and_then(Json::str) == Some(plain(kind)))
        });
        let matches = |l: &Load| l.half == carry.load.half && l.middle == carry.load.middle;
        let entry = entry.filter(|e| Load::of(e).is_ok_and(|l| matches(&l)));
        let from_entry = entry
            .map(sim::ground::scene::solids_for_entry)
            .transpose()
            .map_err(|_| occupied())?
            .flatten();
        // The held reader may supply the geometry from the active
        // entry only for an admitted load of that shape. A missing
        // entry by itself supplies neither material nor a veto.
        let rows = match recorded {
            Some(rows) => rows,
            None => match from_entry
                .as_ref()
                .filter(|_| self.loads.for_kind(kind).is_some_and(matches))
            {
                Some(rows) => rows,
                None => return Ok(Vec::new()),
            },
        };
        // A single exact row derived from an odd bound loses 0.5 mm
        // at either end. Only the recognized box occupies that strip.
        let half = carry.load.half;
        let full = Some(rows) == from_entry.as_ref()
            && (half.x % 1000 != 0 || half.z % 1000 != 0)
            && entry.is_some_and(|e| {
                e.get("geometry")
                    .is_some_and(|g| g.get("solids_mm").is_none())
            });
        let mut out = Vec::new();
        {
            let x = Xform {
                pos: pose.point(slot.position).map_err(|_| occupied())?,
                rot: pose.rot.then(slot.orientation).map_err(|_| occupied())?,
            };
            out.extend(boxes(rows, x)?);
            if full {
                out.push(corners(carry.load.middle, half, x.pos, x.rot).map_err(|_| occupied())?);
            }
        }
        Ok(out)
    }
}
// Trial only, bounded fixture coordinates. Intersect open parameter intervals
// on every separating axis of both translated shapes and a level top.
type Span=((i128,i128),(i128,i128));
fn later(a:(i128,i128),b:(i128,i128))->bool {a.0*b.1>b.0*a.1}
fn covers(mut v:Vec<Span>)->bool{
    v.sort_by(|a,b|(a.0.0*b.0.1).cmp(&(b.0.0*a.0.1)));
    let mut last=(0,1);
    for (lo,hi) in v{
        if !later(last,lo){return false}
        if later(hi,last){last=hi}
        if later(last,(1,1)){return true}
    }
    false
}
fn span(moving:[&[[i64;2];4];2],top:&[[i64;2];4],d:[i64;2])->Option<Span>{
    let mut lo=(-1,1);
    let mut hi=(2,1);
    for q in moving{
        for a in [q,top]{
            assert!(a.iter().flatten().chain(d.iter()).all(|v|v.abs()<=100_000_000));
            for k in 0..4{
                let (p,r)=(a[k],a[(k+1)%4]);
                let x=i128::from(p[1]-r[1]);
                let z=i128::from(r[0]-p[0]);
                let at=|pt:[i64;2]|x*i128::from(pt[0])+z*i128::from(pt[1]);
                let (t,f)=((*top).map(at),(*q).map(at));
                let mut l=t.iter().min()? - f.iter().max()?;
                let mut h=t.iter().max()? - f.iter().min()?;
                let mut m=at(d);
                if m==0{if l>=0||h<=0{return None;}continue;}
                if m<0{(l,h,m)=(-h,-l,-m);}
                if later((l,m),lo){lo=(l,m);}
                if later(hi,(h,m)){hi=(h,m);}
                if !later(hi,lo){return None}
            }
        }
    }
    Some((lo,hi))
}
