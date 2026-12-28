//! #11668: a refusal names a free spot only when the world takes the edit with the thing there. Until then the spot was
//! found among the things alone, and whoever followed it was refused a second time: a bench put on a bench was sent to
//! right before the first one's seats.
use super::k18d::{place, row};
use super::undo_places::Seats;
use super::*;

/// A box `half` (mm, x and z) round the thing's own middle, `high` mm high.
fn solid([hx, hz]: [i64; 2], high: i64) -> (u64, Value) {
    let one = row(&[0, 0, hx, hz, 0, 0, high, 0, 0]);
    (import_eden::F_SOLIDS, Value::Array(vec![one]))
}

/// A seat numbered `n` at x mm, as the library's seats have it.
fn seat(n: i64, x: i64) -> Value {
    row(&[n, x, 465, 20, 0, 1])
}

fn entry(name: &str) -> (u64, Value) {
    let name = Name::new(name).unwrap();
    (import_eden::F_ENTRY, Value::Text(name))
}

/// A box to stand something on or behind. It is no seat, though the chair's kind stands for it: a seat left free would forbid
/// the edits that shut it off.
fn no_seat(half: [i64; 2], high: i64) -> BTreeMap<u64, Value> {
    BTreeMap::from([
        solid(half, high),
        entry("eden:mars_fidelity_tool_library_bookshelf_timber"),
    ])
}

fn bench() -> BTreeMap<u64, Value> {
    BTreeMap::from([
        solid([800, 275], 871),
        entry("eden:bench"),
        (
            import_eden::F_SLOTS,
            Value::Array(vec![seat(1, -400), seat(2, 400)]),
        ),
    ])
}

fn chair() -> BTreeMap<u64, Value> {
    BTreeMap::from([
        solid([220, 209], 915),
        entry("eden:chair"),
        (import_eden::F_SLOTS, Value::Array(vec![seat(1, 0)])),
    ])
}

/// The position of the first place of `ops`.
fn first(ops: &mut [Op]) -> &mut Vec3 {
    ops.iter_mut()
        .find_map(|op| match op {
            Op::Place { at, .. } => Some(&mut at.position),
            _ => None,
        })
        .expect("a place")
}

impl Seats {
    fn tries(&self, ops: &[Op]) -> Got {
        let (w, seq) = (&self.w, self.seq());
        member_bay::try_edit_from(w, &self.socket, self.author, seq, ops, true)
    }

    /// `ops` refused for what stands there: the refusal's words.
    fn through(&self, what: &str, ops: &[Op]) -> String {
        let got = self.tries(ops);
        println!("#11668 {what}: {} {}", got.reason, got.detail);
        let refused = (got.kind, got.reason.as_str());
        assert_eq!(refused, (2, "edit.overlaps-thing"), "{what}: {got:?}");
        got.detail
    }

    /// `ops` refused with a free spot for its first place, which is sent there next, as whoever reads the words would: the
    /// world takes it, and nothing is shut off by it. The spot, and what was made.
    fn sent_where_told(&self, what: &str, mut ops: Vec<Op>) -> ([i64; 3], BTreeMap<u64, Id>) {
        let said = self.through(what, &ops);
        let (_, after) = said.split_once("free spot: (").expect("a free spot");
        let (at, _) = after.split_once(") m").unwrap();
        let at: Vec<i64> = at
            .split(", ")
            .map(|v| (v.parse::<f64>().unwrap() * 1e6).round() as i64)
            .collect();
        *first(&mut ops) = Vec3::new(at[0], at[1], at[2]);
        let got = self.tries(&ops);
        println!("#11668 {what}, there: {} {}", got.reason, got.detail);
        assert_eq!(got.kind, 1, "{what}, where it was told: {got:?}");
        assert!(!got.detail.contains("shuts off"), "{what}: {got:?}");
        ([at[0], at[1], at[2]], got.names)
    }

    /// The seat world's chair with other `fields`, `x` m and `z` m from where the Souls start.
    fn thing(&self, at: [i64; 2], fields: BTreeMap<u64, Value>) -> Op {
        let mut op = self.chair(at);
        if let Op::Place { fields: f, .. } = &mut op {
            *f = fields;
        }
        op
    }
}

/// A bench put on a bench is sent to where both can be sat on, and both are. The nearest place that is clear of the first
/// bench's box is right before its seats, where one gets up from it.
#[test]
fn i11668_a_bench_on_a_bench_is_sent_to_where_both_are_sat_on() {
    let s = Seats::new("i11668-bench");
    let _served = s.serve();
    let (mut ada, a) = s.soul(0);
    let there = s.edit(&[s.thing([10, 4], bench())])[&1];
    let ops = vec![s.thing([10, 4], bench())];
    let (_, made) = s.sent_where_told("a bench on a bench", ops);
    for bench in [there, made[&1]] {
        s.sits((&mut ada, a), bench, None, false);
    }
}

/// None is named that no try passed, and the refusal says why: another thing of the same edit has no room either, or the
/// edit is so large that it is not tried.
#[test]
fn i11668_no_spot_is_named_that_the_world_would_refuse() {
    let s = Seats::new("i11668-none");
    let _served = s.serve();
    let post = || BTreeMap::from([solid([300, 300], 900)]);
    let named = |n: u64, at| {
        let mut op = s.thing(at, post());
        if let Op::Place { name, .. } = &mut op {
            *name = n;
        }
        op
    };
    s.edit(&[named(1, [10, 4]), named(2, [30, 4])]);
    let two = s.through("two of one edit", &[named(1, [10, 4]), named(2, [30, 4])]);
    for part in [
        "no spot within 5 m was found that the world would take, ",
        " of the nearest tried and refused, the first edit.overlaps-thing: ",
    ] {
        assert!(two.contains(part), "{part:?} in {two:?}");
    }
    let mut many = vec![named(1, [10, 4])];
    many.extend((0..64).map(|n| named(n as u64 + 2, [n % 16, 6 + n / 16])));
    let many = s.through("one of many", &many);
    assert!(many.contains("the world would take for so large an edit"));
    for said in [two, many] {
        assert!(!said.contains("free spot: ("), "{said:?}");
    }
}

/// On the upper floor of the test building, in the room whose one door is to the corridor: a chair put on a table against
/// the wall is sent to a place in the same room. A screen put on a cupboard beside the door is not sent to before the door,
/// where nobody would get in any more.
#[test]
fn i11668_a_spot_in_a_room_leaves_its_door_open() {
    let (text, named) = seat_world();
    let s = Seats::of("i11668-room", &text, named, clear_row(&text));
    let _served = s.serve();
    let up = s.im.nodes["building/floor-1"];
    let kind = s.im.tree.handle(s.im.nodes[named]).unwrap();
    let kind = s.im.tree.node(kind).unwrap().kind().clone();
    let on = Support::Surface {
        surface: up,
        height: 0,
    };
    let put = |[x, z]: [i64; 2], fields| {
        let at = Vec3::new(x * 1_000, testworld::STOREY * 1_000, z * 1_000);
        place(1, kind.clone(), Ref::Node(up), at, on, fields)
    };
    // The room's east wall is the building's outer one, whose inner face is at 7.8 m.
    let table = no_seat([400, 700], 750);
    s.edit(&[put([7_390, 3_500], table)]);
    let ops = vec![put([7_450, 3_500], chair())];
    let ([x, _, z], made) = s.sent_where_told("a chair on a table at the wall", ops);
    let room = 7_800_000 - 220_000;
    assert!(x <= room && z > 650_000, "in the same room: {x}, {z}");
    // With no free seat in it that would be cut off, for which an edit is refused, the room may be shut, and it is said.
    s.edit(&[Op::Remove {
        node: Ref::Node(made[&1]),
    }]);
    // The door from the corridor stands at x 2.8 m; before it, from the cupboard on, a screen 1.8 m wide.
    let cupboard = no_seat([300, 600], 2_000);
    s.edit(&[put([4_700, 1_270], cupboard)]);
    let screen = || no_seat([900, 100], 2_500);
    let before = s.tries(&[put([2_800, 950], screen())]);
    assert!(before.detail.contains("shuts off"), "{before:?}");
    s.edit(&[Op::Remove {
        node: Ref::Node(before.names[&1]),
    }]);
    let ops = vec![put([4_100, 950], screen())];
    s.sent_where_told("a screen on a cupboard beside the door", ops);
}
