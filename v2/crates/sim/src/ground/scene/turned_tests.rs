//! E211 (#5463): a turned thing's walk boxes follow its turn, as [`solids_of`] reads them.
use super::*;

/// A frame 2.4 m tall: two posts 0.1 m square, 2 m apart along x, standing on a square floor.
const FRAME: &str = r#"{
      "format": "souls/import-eden/1",
      "kinds": [{"ref": "core-hall@1", "hash": "aa", "name": "core:hall", "form": "point"},
                {"ref": "core-frame@1", "hash": "ab", "name": "core:frame", "form": "point"}],
      "things": [
        {"id": "e_hall", "def": "core-hall@1", "ref": "core-hall@1", "parent": null, "pose": [0, 0, 0, 0],
         "world": [0, 0, 0, 0], "scale_ppm": 1000000, "name": "test-hall",
         "floors": [{"level": 0, "y": 0, "polygon": [[-6000, -6000], [6000, -6000], [6000, 6000], [-6000, 6000]]}],
         "rooms": [{"id": "hall", "name": "Hall", "floor": 0, "pose": [0, 0, 0, 0], "height": 2400,
                    "polygon": [[-6000, -6000], [6000, -6000], [6000, 6000], [-6000, 6000]]}]},
        {"id": "e_frame", "def": "core-frame@1", "ref": "core-frame@1", "parent": "e_hall",
         "pose": [0, 0, 0, 0], "world": [0, 0, 0, 0], "scale_ppm": 1000000,
         "slot": {"room": "hall"}, "name": "frame",
         "solids": [[-1000, 0, 50, 50, 0, 0, 2400, 0, 0], [1000, 0, 50, 50, 0, 0, 2400, 0, 0]]}
      ],
      "doors": [],
      "places": [],
      "bake": {"things": 2},
      "byRef": {"core-hall@1": 1}
    }"#;

/// Each box's plan bounds `[x0, z0, x1, z1]` and its height span, mm (rounded).
fn spans(out: &[Solid]) -> Vec<([i64; 4], i64, i64)> {
    let mm = |v: i64| (v + v.signum() * 500) / 1000;
    out.iter()
        .map(|s| {
            let xs = s.ring.map(|p| p[0]);
            let zs = s.ring.map(|p| p[1]);
            let (x0, x1) = (*xs.iter().min().unwrap(), *xs.iter().max().unwrap());
            let (z0, z1) = (*zs.iter().min().unwrap(), *zs.iter().max().unwrap());
            ([mm(x0), mm(z0), mm(x1), mm(z1)], mm(s.y0), mm(s.y1))
        })
        .collect()
}

/// #7893: Eden's washing lines (`most` 3) each held two linens in their one slot, and the auditor, which knew only
/// a seat's places, named `slot-over-full` on every pass. A thing slot holds what its slots row says.
#[test]
fn a_thing_slot_holds_its_rows_most() {
    let u = Value::Uint;
    let slots = Value::Array(vec![
        Value::Array(vec![u(1), u(0), u(1500), u(0), u(0), u(3)]),
        Value::Array(vec![u(2), u(0), u(65), u(0)]),
    ]);
    assert_eq!(slot_most(&slots, 1), Some(3));
    assert_eq!(
        slot_most(&slots, 2),
        Some(1),
        "a row with no capacity holds one"
    );
    assert_eq!(slot_most(&slots, 3), None, "a slot the field does not have");
}

#[test]
fn a_lying_frames_walk_boxes_lie_with_it() {
    let im = import_eden::load(FRAME).expect("the frame loads");
    let h = im.tree.handle(im.nodes["e_frame"]).unwrap();
    // Laid on its back: a quarter turn about +x (its up to +z), its lowest face lifted to the floor (0.05 m).
    let [w, _, s, _] = yaw(90_000).unwrap().parts();
    let lying = Xform {
        pos: Vec3::new(0, 50_000, 0),
        rot: Quat::new(w, s, 0, 0).unwrap(),
    };
    let mut out = Vec::new();
    solids_of(&im.tree, h, &lying, &mut out).unwrap();
    // Each post lies along +z, 2.4 m long and 0.1 m wide, its top 0.1 m off the floor: never a box 2.4 m tall
    // and of no width at its foot.
    assert_eq!(
        spans(&out),
        vec![
            ([-1050, 0, -950, 2400], 0, 100),
            ([950, 0, 1050, 2400], 0, 100)
        ]
    );
    // Standing (no turn), its walk boxes are as before.
    out.clear();
    solids_of(&im.tree, h, &Xform::IDENTITY, &mut out).unwrap();
    assert_eq!(
        spans(&out),
        vec![
            ([-1050, -50, -950, 50], 0, 2400),
            ([950, -50, 1050, 50], 0, 2400)
        ]
    );
}

#[test]
fn a_lying_frame_also_turned_about_the_vertical_keeps_its_walk_boxes_turned_with_it() {
    let im = import_eden::load(FRAME).expect("the frame loads");
    let h = im.tree.handle(im.nodes["e_frame"]).unwrap();
    let [w, _, s, _] = yaw(90_000).unwrap().parts();
    let roll = Quat::new(w, s, 0, 0).unwrap();
    let lift = Vec3::new(0, 50_000, 0);
    let flat = Xform {
        pos: lift,
        rot: roll,
    };
    let mut lying = Vec::new();
    solids_of(&im.tree, h, &flat, &mut lying).unwrap();
    // The same lying frame, then turned 30 degrees about the vertical (an oblique turn: a yaw and a tilt).
    let turn = yaw(30_000).unwrap();
    let oblique = Xform {
        pos: lift,
        rot: turn.then(roll).unwrap(),
    };
    let mut out = Vec::new();
    solids_of(&im.tree, h, &oblique, &mut out).unwrap();
    assert_eq!(out.len(), 2);
    for (a, b) in out.iter().zip(&lying) {
        // Its walk boxes are the lying frame's, turned the same 30 degrees, within a few µm of rounding.
        for (p, q) in a.ring.iter().zip(&b.ring) {
            let q = turn.rotate(Vec3::new(q[0], 0, q[1])).unwrap();
            assert!(
                (p[0] - q.x).abs() <= 3 && (p[1] - q.z).abs() <= 3,
                "{p:?} against {q:?}"
            );
        }
        assert_eq!((a.y0, a.y1), (b.y0, b.y1));
    }
}

#[test]
fn a_frame_on_its_side_reads_its_walk_boxes_along_its_z() {
    let im = import_eden::load(FRAME).expect("the frame loads");
    let h = im.tree.handle(im.nodes["e_frame"]).unwrap();
    // On its side: a quarter turn about +z, so its own x points up (its up to -x); the low post's face on the
    // floor (lifted 1.05 m). Its x's plan is nothing, so the plan box runs along its z.
    let [w, _, s, _] = yaw(90_000).unwrap().parts();
    let side = Xform {
        pos: Vec3::new(0, 1_050_000, 0),
        rot: Quat::new(w, 0, 0, s).unwrap(),
    };
    let mut out = Vec::new();
    solids_of(&im.tree, h, &side, &mut out).unwrap();
    // Each post lies along -x, 2.4 m long and 0.1 m wide: one on the floor, the other 2 m above it.
    assert_eq!(
        spans(&out),
        vec![
            ([-2400, -50, 0, 50], 0, 100),
            ([-2400, -50, 0, 50], 2000, 2100)
        ]
    );
}
