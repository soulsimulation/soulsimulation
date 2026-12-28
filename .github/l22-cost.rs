//! Trial only: what reading a building's boxes costs, on Eden's own buildings.
use sim::ground::scene::{solids_under, xform_to};
use std::time::Instant;

#[test]
fn l22_cost() {
    let text = std::fs::read_to_string(std::env::var("EDEN_FACTS").unwrap()).unwrap();
    let im = import_eden::load(&text).unwrap();
    let t = &im.tree;
    let mut all = Vec::new();
    let mut stack = vec![t.root()];
    while let Some(h) = stack.pop() {
        let kids: Vec<_> = t.children(h).unwrap().to_vec();
        let floor = kids.iter().copied().find(|&c| {
            replica::world_model::plain(t.node(c).unwrap().kind().as_str()) == import_eden::FLOOR
        });
        stack.extend(kids);
        let Some(floor) = floor.filter(|_| h != t.root()) else { continue };
        let mut took = Vec::new();
        let mut boxes = 0;
        for _ in 0..50 {
            let was = Instant::now();
            let mut b = solids_under(t, h, h).unwrap();
            let of = xform_to(t, floor, h).unwrap();
            for s in &mut b {
                for c in &mut s.ring {
                    let q = of.back(replica::pose::Vec3::new(c[0], 0, c[1])).unwrap();
                    *c = [q.x, q.z];
                }
            }
            boxes = std::hint::black_box(b).len();
            took.push(was.elapsed().as_micros());
        }
        took.sort_unstable();
        all.push((took[25], boxes));
    }
    all.sort_unstable();
    println!("COST {} buildings: median {:?}, most {:?} (us, boxes)", all.len(), all[all.len() / 2], &all[all.len() - 3..]);
}
