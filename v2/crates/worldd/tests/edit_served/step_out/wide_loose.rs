//! #9261: a crew that puts a wide part down loose steps back as it comes down, as far as its own bodies need, so it
//! lands on nobody's feet. The sheet's own places for its carriers are 350 mm beyond its ends: room for a small and a
//! standard body, not for a large one (500 mm). Before, a put was refused `part.way-blocked` with a set-down as its next
//! step, and that set-down laid the part on the carriers' feet.
use super::*;
use replica::effects::{Body as Entry, Change};

/// How far beyond the part's end each carrier takes it, µm: a plywood sheet's own places.
const BEYOND: i64 = 350_000;

/// A tabletop 2 m by 0.9 m and 60 mm thick, a kind of this test's own: a wide part that is no sheet.
const TABLETOP: &str = r#"{"format": "souls-entry/1", "kind": "yard:tabletop", "owner": "thing",
  "state": {"hold_crew": {"n": 28, "type": "int", "unit": "count", "default": 1, "audience": {"rule": "everyone"}},
            "carry_crew": {"n": 29, "type": "int", "unit": "count", "default": 2, "audience": {"rule": "everyone"}}},
  "points": {"grip_l": {"role": "grip", "at_mm": [-1000, 30, 0]}, "grip_r": {"role": "grip", "at_mm": [1000, 30, 0]},
             "seat_l": {"role": "joint", "connector": "vase_seat", "mates": "vase_foot", "at_mm": [0, 60, 0], "yaw_mdeg": 0}},
  "geometry": {"bounds_mm": [2000, 60, 900], "solids_mm": [[0, 0, 1000, 450, 0, 0, 60]]},
  "children": {"crew": {"kind": "mars:carry_activity", "most": 2}},
  "motion": {"how": "two_hands"}, "loose": {"ever": true}, "text": {"card": "card"}, "card": {"text": "card"}}"#;

/// What is joined to a tabletop, whose link names it, so the tabletop is a part a crew may take.
const VASE: &str = r#"{"format": "souls-entry/1", "kind": "yard:vase", "owner": "thing",
  "links": {"joint": {"n": 1, "from": "yard:tabletop", "most": 1, "most_per": 1, "audience": {"rule": "everyone"}}},
  "points": {"foot": {"role": "joint", "connector": "vase_foot", "mates": "vase_seat", "at_mm": [0, 0, 0], "yaw_mdeg": 0}},
  "geometry": {"bounds_mm": [100, 200, 100]},
  "motion": {"how": "two_hands"}, "loose": {"ever": true}, "text": {"card": "card"}, "card": {"text": "card"}}"#;

/// A part laid down loose: its kind, and half its outline along and across its crew's line, µm.
#[derive(Clone, Copy)]
struct Wide(&'static str, [i64; 2]);

const SHEET: Wide = Wide("mars:plywood_sheet", [914_500, 609_500]);
const TABLE: Wide = Wide("yard:tabletop", [1_000_000, 450_000]);

/// A crew whose two wear `worn`, holding `part` again in the yard, each [`BEYOND`] past its end, a block's near face
/// `block` µm east of where it's then put, if any. Its span.
fn holding(tag: &str, part: Wide, worn: [Option<&str>; 2], block: Option<i64>) -> (StandCrew, i64) {
    let half = part.1[0] + BEYOND;
    let mut c = crew_in_the_yard(
        tag,
        &|d| {
            std::fs::write(d.join("yard_tabletop.json"), TABLETOP).unwrap();
            std::fs::write(d.join("yard_vase.json"), VASE).unwrap();
            std::fs::write(d.join("yard_block.json"), BLOCK).unwrap();
        },
        &mut |edit, y| {
            let (x, z) = (52 * M, -32 * M);
            let laid = edit(vec![on_ground(y.w, y.rules, part.0, (x, z))])[&1];
            if let Some(face) = block {
                let at = (GOAL.0 + face + 100_000, GOAL.1);
                edit(vec![on_ground(y.w, y.rules, "yard:block", at)]);
            }
            Some((laid, v3(x + half, 0, z), v3(x - half, 0, z)))
        },
        worn,
    );
    let whole = (half + 999) / 1000 * 1000;
    let span = taken_again(tag, &mut c, [whole; 2]);
    let (end, _) = c.led(v3(GOAL.0 + span / 2, 0, GOAL.1), span);
    assert_eq!(end.kind, 1, "carried to where it goes: {end:?}");
    rest(&c.w, &[c.fb, c.bb]);
    (c, span)
}

/// The part's middle and its two directions along and across, on the plan, from its node's pose.
type Lies = (Vec3, [Vec3; 2]);

fn lies(at: Vec3, turn: Quat) -> Lies {
    let to = |v| turn.rotate(v).unwrap();
    (at, [to(Vec3::new(M, 0, 0)), to(Vec3::new(0, 0, M))])
}

/// How far `p` is from the outline, on the plan, µm: 0 on it.
fn off(part: Wide, (at, axes): Lies, p: Vec3) -> i64 {
    let beyond = |k: usize| {
        let (dx, dz) = (i128::from(p.x - at.x), i128::from(p.z - at.z));
        let v = axes[k];
        let along = (dx * i128::from(v.x) + dz * i128::from(v.z)) / i128::from(M);
        (along.abs() - i128::from(part.1[k])).max(0)
    };
    (beyond(0).pow(2) + beyond(1).pow(2)).isqrt() as i64
}

/// At every record from the `from`th on in which the part is lower than it was held, and where it lies at the end, no
/// carrier's body is over its outline. How near each comes, µm.
fn nobody_under(c: &StandCrew, part: Wide, from: usize, feet: [Vec3; 2], worn: [Option<&str>; 2]) {
    let radius = worn.map(|w| class_worn(w).radius_mm() * 1000);
    let bodies = [c.fb, c.bb];
    let (copy, _) = served_copy(&c.w);
    let t = copy.tree();
    let x = xform_to(t, t.handle(c.fa).unwrap(), t.handle(c.g).unwrap()).unwrap();
    let end = lies(x.pos, x.rot);
    let (mut at, mut held, mut low) = (feet, None, None);
    let mut nearest = [i64::MAX; 2];
    let (mut last, mut track) = (None, Vec::new());
    for p in &logged_all(&c.w)[from..] {
        if let Some(Value::Array(rows)) = p.rest.get(&answers::BODIES) {
            for (id, pose, _) in rows.iter().filter_map(worldd::bodies::read_row) {
                if let Some(k) = bodies.iter().position(|b| *b == id) {
                    at[k] = pose.position;
                }
            }
        }
        for e in &p.effects {
            let Entry::Changes(changes) = &e.body else {
                continue;
            };
            for change in changes {
                match &change.change {
                    Change::Motion(h) if h.node == c.crew => {
                        last = Some(h.pose.position);
                        held.get_or_insert(h.pose.position.y);
                    }
                    _ => {}
                }
            }
        }
        if let (Some(node), Some(high)) = (last, held)
            && node.y < high - 1_000
        {
            low.get_or_insert(at);
            track.push((node, at));
        }
    }
    let node_end = last.expect("the crew's node moved");
    assert!(!track.is_empty(), "SETUP: the part came down by samples");
    for (node, at) in track.iter().chain([&(node_end, at)]) {
        // It comes down turned as it lies at the end: its middle is as far from the node as then.
        let middle = Vec3::new(
            end.0.x + node.x - node_end.x,
            0,
            end.0.z + node.z - node_end.z,
        );
        for k in 0..2 {
            nearest[k] = nearest[k].min(off(part, (middle, end.1), at[k]));
        }
    }
    say!(
        "the two stood at {feet:?}, at {low:?} as it began to come down, {at:?} at the end; nearest to its outline \
         {nearest:?} µm, their radii {radius:?}"
    );
    for k in 0..2 {
        assert!(
            nearest[k] >= radius[k],
            "carrier {k} is under the part: {} µm from its outline, its radius {}",
            nearest[k],
            radius[k]
        );
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Put,
    SetDown,
}

/// [`holding`]'s crew lays its part down at the first asking, and it comes down on nobody. A crew that needs no step
/// takes none.
fn laid(tag: &str, part: Wide, worn: [Option<&str>; 2], way: Way) {
    let (mut c, _) = holding(tag, part, worn, None);
    let at = rest(&c.w, &[c.fb, c.bb]);
    let feet = [at[0], at[1]];
    let from = logged_all(&c.w).len();
    let crew = c.crew;
    let got = match way {
        Way::Put => c.hands[0].act("part:put", crew, Goes::point(c.g).params()),
        Way::SetDown => c.hands[0].act("carry:set-down", crew, BTreeMap::new()),
    };
    say!("laid down: {got:?}");
    assert_eq!(got.kind, 1, "at the first asking: {got:?}");
    let ends = rest(&c.w, &[c.fb, c.bb]);
    let (parent, _, there) = where_is(&c.w, c.fa);
    assert_eq!(parent, Some(c.g), "the part lies on the ground");
    assert!(
        plan(there, v3(GOAL.0, 0, GOAL.1)) < 300_000,
        "there: {there:?}"
    );
    nobody_under(&c, part, from, feet, worn);
    for k in 0..2 {
        if BEYOND >= class_worn(worn[k]).radius_mm() * 1000 && way == Way::SetDown {
            assert_eq!(ends[k], feet[k], "carrier {k} needs no step and takes none");
        }
    }
    both_walk_off(&mut c, v3(GOAL.0, 0, GOAL.1));
}

#[test]
fn i9261_a_standard_and_a_large_carrier_put_a_sheet_down_and_none_is_under_it() {
    laid("p9261a", SHEET, [None, Some(LARGE)], Way::Put);
}

#[test]
fn i9261_a_small_and_a_large_carrier_put_a_sheet_down_and_none_is_under_it() {
    laid("p9261b", SHEET, [Some(SMALL), Some(LARGE)], Way::Put);
}

#[test]
fn i9261_a_standard_and_a_large_carrier_set_a_sheet_down_and_none_is_under_it() {
    laid("p9261c", SHEET, [None, Some(LARGE)], Way::SetDown);
}

#[test]
fn i9261_a_small_and_a_large_carrier_set_a_sheet_down_and_none_is_under_it() {
    laid("p9261d", SHEET, [Some(SMALL), Some(LARGE)], Way::SetDown);
}

/// A wide part that is no sheet.
#[test]
fn i9261_a_large_and_a_standard_carrier_put_a_tabletop_down_and_none_is_under_it() {
    laid("p9261e", TABLE, [Some(LARGE), None], Way::Put);
}

#[test]
fn i9261_a_large_and_a_standard_carrier_set_a_tabletop_down_and_none_is_under_it() {
    laid("p9261f", TABLE, [Some(LARGE), None], Way::SetDown);
}

/// Two standard carriers need no step.
#[test]
fn i9261_two_standard_carriers_put_and_set_a_sheet_down_as_before() {
    laid("p9261g", SHEET, [None, None], Way::Put);
    laid("p9261h", SHEET, [None, None], Way::SetDown);
}

/// A large front with a block 40 mm behind the ground its body may stand on, where it needs 150 mm: the put and the
/// set-down say so in the same words, the block named, and the part stays held, nobody moved.
#[test]
fn i9261_a_carrier_with_no_room_to_step_back_is_told_what_is_behind_it() {
    let room = (Size::Large.radius_mm() + sim::ground::MARGIN + 1) * 1000 + 40_000;
    let face = SHEET.1[0] + BEYOND + room;
    let (mut c, _) = holding("p9261i", SHEET, [Some(LARGE), None], Some(face));
    let feet = rest(&c.w, &[c.fb, c.bb]);
    let (crew, goes) = (c.crew, Goes::point(c.g));
    let put = c.hands[0].act("part:put", crew, goes.params());
    say!("the put: {put:?}");
    let down = c.hands[0].act("carry:set-down", crew, BTreeMap::new());
    say!("the set-down: {down:?}");
    let (copy, _) = served_copy(&c.w);
    let t = copy.tree();
    let block = t
        .children(t.handle(c.g).unwrap())
        .unwrap()
        .iter()
        .filter_map(|h| t.node(*h))
        .find(|n| n.kind().as_str().starts_with("yard:block@"))
        .unwrap()
        .id();
    for got in [&put, &down] {
        assert_eq!(
            (got.kind, got.reason.as_str()),
            (2, "part.way-blocked"),
            "{got:?}"
        );
        assert!(
            got.detail
                .starts_with(&format!("{} has no room to step back", show(c.fb))),
            "names the carrier: {}",
            got.detail
        );
        assert!(
            got.detail.contains(&show(block)),
            "names the block: {}",
            got.detail
        );
    }
    assert_eq!(put.detail, down.detail, "one rule, one answer");
    assert_eq!(where_is(&c.w, c.fa).0, Some(crew), "the part stays held");
    assert_eq!(rest(&c.w, &[c.fb, c.bb]), feet, "nobody moved");
}
