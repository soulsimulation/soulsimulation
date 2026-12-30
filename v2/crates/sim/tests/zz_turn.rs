//! lane5, a trial, never lands: what a route aims at just before and after a walker turned back at a square's corner.
mod common;
use common::{id, stand, town_of};
use replica::pose::Vec3;

#[test]
fn turns() {
    let text = std::fs::read_to_string(std::env::var("EDEN_FACTS").unwrap()).unwrap();
    let (mut t, _) = town_of(import_eden::load(&text).unwrap(), b"souls/zz-turn/1");
    let g = t.ground;
    for (name, from, to) in [
        ("seed 6 before", [64_592, 50_256], [38_079_755, -20_739_562]),
        ("seed 6 at the turn", [64_103, 48_944], [38_079_755, -20_739_562]),
        ("seed 6 after", [64_032, 49_168], [38_079_755, -20_739_562]),
        ("seed 12 before", [15_254, 18_932], [37_778_990, -24_772_334]),
        ("seed 12 at the turn", [15_886, 17_683], [37_778_990, -24_772_334]),
        ("seed 12 after", [15_567, 17_423], [37_778_990, -24_772_334]),
    ] {
        let b = stand(&t, id(1), g, Vec3::new(from[0] * 1000, 0, from[1] * 1000));
        eprintln!("== {name} {from:?}");
        let goal = Vec3::new(to[0], 0, to[1]);
        let legs = t.view().plan(&b, g, goal).map(|l| l.len());
        eprintln!("legs {legs:?}");
        let l = t.line(&b, goal);
        eprintln!("line {l:?}");
    }
}
