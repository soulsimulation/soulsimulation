//! A thing that stands up along its line (#11141): its boxes come with it in one edit, keep a body out, and follow every
//! edit of its line, its place and the ground.

use super::*;
use sim::edit::safety::Who;

/// A closed ring, 8 by 8 m, on level ground, mm.
pub(super) const RING: [[i64; 2]; 5] = [
    [-64_000, 56_000],
    [-56_000, 56_000],
    [-56_000, 64_000],
    [-64_000, 64_000],
    [-64_000, 56_000],
];
pub(super) const MIDDLE: [i64; 2] = [-60_000, 60_000];
pub(super) const OUTSIDE: [i64; 2] = [-70_000, 60_000];

impl W {
    /// The thing's boxes, `[cx, cz, hx, hz, yaw, y0, y1]` each.
    pub(super) fn boxes(&self, thing: Id) -> Option<Vec<Vec<i64>>> {
        let tree = self.live.tree();
        let n = tree.node(tree.handle(thing).unwrap()).unwrap();
        let rows = n.fields().get(&F_SOLIDS)?;
        let numbers = |r: &Value| row(r).iter().map(whole).collect();
        Some(row(rows).iter().map(numbers).collect())
    }
}

#[test]
fn a_ring_of_it_keeps_everybody_out_and_lets_them_round() {
    let mut w = W::new();
    assert!(w.way(OUTSIDE, MIDDLE).is_ok());
    // Laid 3 m wide by its tool, it is as thick as its kind says.
    let ring = w.edit(vec![w.lay(&w.hedged, &RING)]).unwrap()[&1];
    let boxes = w.boxes(ring).expect("boxes");
    assert_eq!(boxes.len(), 4);
    assert_eq!(boxes[0], [-60_000, 56_000, 4_000, 400, 0, -300, 1_200]);
    assert_eq!(boxes[1], [-56_000, 60_000, 4_000, 400, 90_000, -300, 1_200]);
    assert!(w.way(OUTSIDE, MIDDLE).is_err(), "shut");
    assert!(w.way(MIDDLE, OUTSIDE).is_err(), "shut from within");
    assert!(w.way(OUTSIDE, [-50_000, 60_000]).is_ok(), "round it");
    // A kind without the word, laid along the same line, stops nobody.
    w.undo(false);
    assert!(w.way(OUTSIDE, MIDDLE).is_ok());
    let plain = w.edit(vec![w.lay(&w.plain, &RING)]).unwrap()[&1];
    assert_eq!(w.boxes(plain), None);
    assert!(w.way(OUTSIDE, MIDDLE).is_ok());
}

#[test]
fn its_boxes_follow_the_line_the_place_and_the_ground_and_undo_takes_both_back() {
    let mut w = W::new();
    let empty = w.state();
    let ring = w.edit(vec![w.lay(&w.hedged, &RING)]).unwrap()[&1];
    let (laid, first) = (w.state(), w.boxes(ring));
    // Another line: one side left out.
    w.set(ring, F_LINE, line(&RING[..4])).unwrap();
    assert_eq!(w.boxes(ring).unwrap().len(), 3);
    assert!(w.way(OUTSIDE, MIDDLE).is_ok(), "in by the open side");
    w.undo(false);
    assert!(w.state() == laid && w.way(OUTSIDE, MIDDLE).is_err());
    w.undo(true);
    assert_eq!(w.boxes(ring).unwrap().len(), 3);
    w.undo(false);
    // The thing turned and set elsewhere: its line is the ground's, and so are its boxes.
    let at = Spot {
        slot: None,
        position: Vec3::new(3_210_000, 0, -1_230_000),
        orientation: import_eden::yaw_turn(33_000).unwrap(),
        support: Support::None,
    };
    let node = Ref::Node(ring);
    w.edit(vec![Op::Move { node, at }]).unwrap();
    assert_eq!(w.boxes(ring), first);
    assert!(w.way(OUTSIDE, MIDDLE).is_err(), "it stands where it stood");
    assert!(w.way(OUTSIDE, [-50_000, 60_000]).is_ok());
    w.undo(false);
    // The ground under one side 1.5 m higher: that side goes up with it, in the same edit.
    let up = w.earth([-57, 50, -50, 70], 1_500);
    w.edit(vec![up]).unwrap();
    let higher = w.boxes(ring).unwrap();
    assert!(higher.iter().any(|b| b[6] >= 2_700) && higher.iter().any(|b| b[6] == 1_200));
    assert!(w.way(OUTSIDE, MIDDLE).is_err());
    w.undo(false);
    assert!(w.state() == laid);
    w.undo(false);
    assert!(w.state() == empty);
    w.undo(true);
    assert!(w.state() == laid);
}

/// A wall 4 m long with a box of its own, in `on`, its middle at `x` and z = 60 m; with `more` fields.
fn wall(w: &W, on: Id, x: i64, more: &[(u64, Value)]) -> Op {
    let row = [0, 0, 2_000, 150, 0, 0, 2_500].map(int).to_vec();
    let boxes = Value::Array(vec![Value::Array(row)]);
    let mut fields = BTreeMap::from([(F_SOLIDS, boxes)]);
    fields.extend(more.iter().cloned());
    let mut op = w.place((1, on), &w.plain, fields);
    if let Op::Place { at, .. } = &mut op {
        at.position = Vec3::new(x * 1000, 0, 60_000_000);
    }
    op
}

/// Fences end at each other and at a wall: neither is refused as a solid through a solid, whichever comes first. A box
/// of a thing's own is judged as ever, also under a fence and with the mark on it.
#[test]
fn laid_boxes_stand_in_no_things_way_and_a_box_of_its_own_does() {
    let mut w = W::new();
    let refused = |w: &mut W, op: Op| {
        let no = w.edit(vec![op]).unwrap_err();
        assert_eq!(no.name, "edit.overlaps-thing", "{}", no.detail);
    };
    let ground = w.ground;
    w.edit(vec![wall(&w, ground, -60_000, &[])])
        .expect("a wall");
    let through = wall(&w, ground, -59_000, &[]);
    refused(&mut w, through);
    let to_the_wall = [[-60_000, 52_000], [-60_000, 60_000]];
    w.edit(vec![w.lay(&w.hedged, &to_the_wall)]).expect("to it");
    let corner = [[-60_000, 52_000], [-70_000, 52_000]];
    w.edit(vec![w.lay(&w.hedged, &corner)]).expect("a corner");
    // The mark given by hand to one that does not stand along its line makes its box no laid one.
    let marked = [(F_LINE, line(&to_the_wall)), (F_LAID, int(1))];
    let marked = wall(&w, ground, -61_000, &marked);
    refused(&mut w, marked);
    let long = [[-80_000, 60_000], [-70_000, 60_000]];
    w.edit(vec![w.lay(&w.hedged, &long)]).expect("a fence");
    w.edit(vec![wall(&w, ground, -75_000, &[])])
        .expect("a wall over it");
}

/// The Soul these tests stand somewhere.
pub(super) fn soul() -> Id {
    Id::new(Scope([0x5e; 16]), 3).unwrap()
}

/// It standing on the open ground at `at`, mm.
pub(super) fn stands_at(w: &W, at: [i64; 2]) -> Who {
    let frame = replica::pose::Frame {
        node: w.ground,
        slot: None,
    };
    let at = Vec3::new(at[0] * 1000, 0, at[1] * 1000);
    let body = w.town().surfaces[&w.ground].place(soul(), frame, at, Quat::IDENTITY);
    Who {
        soul: soul(),
        body: soul(),
        pose: body.expect("it stands").pose,
        has: sim::walk::water::WALKER,
        crossing: None,
        rise: None,
        held_at: None,
    }
}

/// Over a standing Soul, or round one, it is refused as anything else with a box is, and the Soul is named; also when the
/// Soul came there while the edit was looked at.
#[test]
fn one_over_a_standing_soul_or_round_it_is_refused_by_its_name() {
    let mut w = W::new();
    let [on, beside, within] =
        [[-60_000, 56_100], [-60_000, 53_000], MIDDLE].map(|at| stands_at(&w, at));
    let planned = |w: &mut W, line: &[[i64; 2]]| {
        let ops = vec![w.lay(&w.hedged, line)];
        w.planned(ops, (w.world.creator, None), true).unwrap()
    };
    let (row, ring) = (planned(&mut w, &RING[..2]), planned(&mut w, &RING));
    let commit = |edit: &sim::edit::Planned, who: &Who| {
        let (mut live, mut ids) = (w.live.frozen(), w.ids.clone());
        let done = sim::edit::commit(&mut live, &mut ids, edit, std::slice::from_ref(who), 7);
        done.map(|_| ()).map_err(|r| (r.name, r.detail))
    };
    for (edit, who, name) in [
        (&row, &on, "edit.would-bury"),
        (&ring, &on, "edit.would-bury"),
        (&ring, &within, "edit.would-cut-off"),
    ] {
        let (no, detail) = commit(edit, who).unwrap_err();
        assert_eq!(no, name, "{detail}");
        assert!(
            detail.contains(&replica::world_model::show(soul())),
            "{detail}"
        );
    }
    commit(&row, &within).expect("a row beside it");
    commit(&ring, &beside).expect("outside it");
}

/// What a start does for those laid before their kind had the word: they stand in the way from then on. One that would
/// bury a Soul or shut one in stays open until a start that finds nobody there, and the others don't wait for it.
#[test]
fn a_start_gives_the_old_ones_their_boxes_but_shuts_nobody_in() {
    let mut w = W::new();
    let before = |w: &mut W, points: &[[i64; 2]]| {
        let lay = w.lay(&w.hedged, points);
        w.edit_with(vec![lay], false).unwrap()[&1]
    };
    let ring = before(&mut w, &RING);
    let far = before(&mut w, &RING.map(|[x, z]| [x + 30_000, z]));
    let plain = w.edit(vec![w.lay(&w.plain, &RING[..2])]).unwrap()[&1];
    let start = |w: &W, bodies: &[Who]| {
        let (tree, header) = (w.live.tree(), w.live.header());
        let mut open = Vec::new();
        let bodies = (bodies, &BTreeMap::new());
        let given = given_boxes((tree, header), &w.entries, bodies, Vec::new(), &mut open).unwrap();
        let ids: Vec<Id> = given.0[0].iter().map(|g| g.0).collect();
        assert_eq!(given.1.len(), open.len());
        (ids, open)
    };
    // What a start writes, written.
    let started = |w: &mut W, bodies: &[Who]| {
        let (at, bodies) = (
            (w.live.tree(), w.live.header(), 9),
            (bodies, &BTreeMap::new()),
        );
        let mut effects = stand_up(at, &w.entries, bodies, Vec::new(), &Once::new()).0;
        for (k, e) in effects.iter_mut().enumerate() {
            e.envelope.sequence = w.live.version() + k as u64;
        }
        let n = effects.len();
        if n > 0 {
            let part = Part::of_effects(w.live.header().hash().to_bytes(), effects).unwrap();
            w.live.apply(&part).unwrap();
        }
        n
    };
    for at in [MIDDLE, [-60_000, 56_100]] {
        let (ids, open) = start(&w, &[stands_at(&w, at)]);
        assert_eq!(ids, [far], "{at:?}");
        let [said] = &open[..] else {
            panic!("{open:?}")
        };
        assert!(
            said.contains("somebody is in it")
                && !said.contains(&replica::world_model::show(soul())),
            "{said}"
        );
    }
    let (ids, open) = start(&w, &[stands_at(&w, OUTSIDE)]);
    assert_eq!((ids, open.len()), (vec![ring, far], 0));
    // With a Soul in the ring, the ring is marked for its creator and walked through; again so at the next start, which
    // has nothing to write then; also when its creator lays it another way meanwhile.
    let mark = |w: &W| {
        let n = w
            .live
            .tree()
            .handle(ring)
            .and_then(|h| w.live.tree().node(h));
        n.unwrap().fields().get(&F_LAID).cloned()
    };
    let within = [stands_at(&w, MIDDLE)];
    assert_eq!(started(&mut w, &within), 2);
    assert_eq!((mark(&w), w.boxes(ring)), (Some(int(2)), None));
    assert!(w.boxes(far).is_some() && w.way(MIDDLE, OUTSIDE).is_ok());
    assert_eq!(started(&mut w, &within), 0);
    w.set(ring, F_LINE, line(&RING)).unwrap();
    assert_eq!((mark(&w), w.boxes(ring)), (Some(int(2)), None));
    // With nobody there it is as one laid with the word, and the next start has nothing to give.
    assert_eq!(started(&mut w, &[]), 1);
    assert_eq!(mark(&w), Some(int(1)));
    assert!(w.way(OUTSIDE, MIDDLE).is_err());
    assert_eq!((w.boxes(ring).unwrap().len(), w.boxes(plain)), (4, None));
    assert_eq!(start(&w, &[]).0, []);
    w.set(ring, F_LINE, line(&RING[..4])).unwrap();
    assert_eq!(w.boxes(ring).unwrap().len(), 3);
}

/// A gate in one that was laid before its kind had the word is somebody's way in, and no opening could be said then: a
/// start leaves it open, marked for its creator. One beside it is no way through it. An opening made in it, and the next
/// start closes the rest.
#[test]
fn a_start_leaves_one_open_that_a_gate_stands_in_until_it_has_an_opening() {
    let gate = |w: &mut W, z: i64| {
        let text = br#"{"format":"souls-entry/1","kind":"way:gate","owner":"thing","state":{"open":{"n":28,"type":"bool","default":false,"audience":{"rule":"everyone"}}},"geometry":{"bounds_mm":[1460,1320,160]}}"#;
        let kind = w.define_as(text.to_vec());
        let mut op = w.place((1, w.ground), &kind, BTreeMap::new());
        if let Op::Place { at, .. } = &mut op {
            at.position = Vec3::new(-60_000_000, 0, z * 1000);
        }
        w.edit(vec![op]).expect("a gate");
    };
    let started = |w: &mut W| {
        let at = (w.live.tree(), w.live.header(), 9);
        let (nobody, sizes): (&[Who], _) = (&[], BTreeMap::new());
        let mut effects = stand_up(at, &w.entries, (nobody, &sizes), Vec::new(), &Once::new()).0;
        for (k, e) in effects.iter_mut().enumerate() {
            e.envelope.sequence = w.live.version() + k as u64;
        }
        let n = effects.len();
        if n > 0 {
            let part = Part::of_effects(w.live.header().hash().to_bytes(), effects).unwrap();
            w.live.apply(&part).unwrap();
        }
        n
    };
    let mark = |w: &W, ring: Id| {
        let n = w.live.tree().handle(ring);
        let n = n.and_then(|h| w.live.tree().node(h)).unwrap();
        n.fields().get(&F_LAID).cloned()
    };
    for (z, gated) in [(64_000, true), (64_150, true), (64_700, false)] {
        let mut w = W::new();
        let lay = w.lay(&w.hedged, &RING);
        let ring = w.edit_with(vec![lay], false).unwrap()[&1];
        gate(&mut w, z);
        assert_eq!(started(&mut w), 1, "a gate at {z}");
        assert_eq!(mark(&w, ring), Some(int(if gated { 3 } else { 1 })));
        assert_eq!(w.boxes(ring).is_none(), gated, "a gate at {z}");
        if gated {
            assert_eq!(started(&mut w), 0, "nothing new to write");
            w.set(ring, F_OPENINGS, line(&[[4_000, 2_000]])).unwrap();
            assert_eq!((started(&mut w), mark(&w, ring)), (1, Some(int(1))));
            assert_eq!(w.boxes(ring).unwrap().len(), 5);
            assert!(w.way(OUTSIDE, MIDDLE).is_ok(), "in by the opening");
        }
    }
}

/// What a start does with the things laid without boxes: which get them, and the mark of each that stays open.
fn starts(w: &W, bodies: &[Who]) -> (Vec<Id>, BTreeMap<Id, u64>, Vec<String>) {
    let (world, sizes) = ((w.live.tree(), w.live.header()), BTreeMap::new());
    let mut said = Vec::new();
    let given = given_boxes(world, &w.entries, (bodies, &sizes), Vec::new(), &mut said);
    let ([given, _], left) = given.unwrap();
    (given.into_iter().map(|g| g.0).collect(), left, said)
}

impl W {
    /// A thing laid along `points` before its kind stood up along it: without boxes.
    fn old(&mut self, points: &[[i64; 2]]) -> Id {
        let lay = self.lay(&self.hedged, points);
        self.edit_with(vec![lay], false).unwrap()[&1]
    }

    /// A bed in the middle of [`RING`].
    fn bed(&mut self) {
        let text = br#"{"format":"souls-entry/1","kind":"way:bed","owner":"thing","points":{"foot":{"role":"stand","at_mm":[0,0,850]}},"slots":{"rest":{"admits":"body","posture":"lie","most":1,"at_mm":[0,500,0],"stand":"foot"}},"geometry":{"bounds_mm":[2000,500,900]}}"#;
        let kind = self.define_as(text.to_vec());
        let mut bed = self.place((1, self.ground), &kind, BTreeMap::new());
        if let Op::Place { at, .. } = &mut bed {
            at.position = Vec3::new(MIDDLE[0] * 1000, 0, MIDDLE[1] * 1000);
        }
        self.edit(vec![bed]).expect("a bed");
    }
}

/// Who lives in a closed ring and is out when the world starts comes home: a ring with a bed in it stays open until it
/// has an opening, though nobody is in it, and one with nothing in it does not.
#[test]
fn a_start_shuts_nobodys_bed_in_while_its_soul_is_out() {
    let mut w = W::new();
    let home = w.old(&RING);
    let bare = w.old(&RING.map(|[x, z]| [x + 30_000, z]));
    w.bed();
    let outside = [stands_at(&w, OUTSIDE)];
    for bodies in [&outside[..], &[]] {
        let (given, left, said) = starts(&w, bodies);
        assert_eq!((given, left), (vec![bare], BTreeMap::from([(home, 4)])));
        assert!(said.len() == 1 && said[0].contains("the bed "), "{said:?}");
    }
    // Somebody in it besides: it stays open for the bed, which does not walk out.
    let within = [stands_at(&w, [-62_500, 62_500])];
    assert_eq!(starts(&w, &within).1, BTreeMap::from([(home, 4)]));
    w.set(home, F_OPENINGS, line(&[[4_000, 2_000]])).unwrap();
    let (given, left, _) = starts(&w, &outside);
    assert_eq!((given, left), (vec![home, bare], BTreeMap::new()));
}

thread_local! {
    /// How often a start on this thread said that it goes on.
    static SAID: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// A start that looks says that it goes on, before its ground is cut whole and after that and each look, so nobody ends it
/// for being silent; and each look cuts only what it changes. One with nothing to look at cuts nothing.
#[test]
fn a_start_says_that_it_goes_on_and_cuts_its_ground_whole_once() {
    GOES_ON.get_or_init(|| || SAID.set(SAID.get() + 1));
    let spent = |w: &W| {
        let was = (SAID.get(), safety::cuts());
        let left = starts(w, &[]).1.len();
        (left, SAID.get() - was.0, safety::cuts() - was.1)
    };
    let mut w = W::new();
    assert_eq!(spent(&w), (0, 0, 0));
    w.old(&RING);
    w.old(&RING.map(|[x, z]| [x + 30_000, z]));
    w.bed();
    // Two looks: one finds the bed shut in, and one, at what is left, that nobody is.
    assert_eq!(spent(&w), (1, 4, 2));
}

/// What shuts a bed in is what stays open, however many stand nearer to it, and one bed keeps no other thing of the world
/// open: a garden with hedges round its bed, in one ring and in two.
#[test]
fn a_start_leaves_open_what_shuts_in_and_nothing_else() {
    for rings in [1, 2] {
        let mut w = W::new();
        let [x, z] = MIDDLE;
        let bits = [
            [[-1_500, 2_200], [-500, 2_200]],
            [[500, 2_200], [1_500, 2_200]],
            [[-1_500, -2_200], [-500, -2_200]],
            [[500, -2_200], [1_500, -2_200]],
            [[2_400, -500], [2_400, 500]],
        ];
        let at = |by: &[[i64; 2]]| by.iter().map(|[a, b]| [x + a, z + b]).collect::<Vec<_>>();
        let mut given: Vec<Id> = bits.iter().map(|b| w.old(&at(b))).collect();
        given.push(
            w.old(
                &RING[..2]
                    .iter()
                    .map(|[x, z]| [x + 30_000, *z])
                    .collect::<Vec<_>>(),
            ),
        );
        // The one round [`RING`] stands 3 m outside it.
        let wide = RING.map(|[a, b]| [a + 3_000 * (a - x).signum(), b + 3_000 * (b - z).signum()]);
        let shut: Vec<Id> = [RING, wide][..rings].iter().map(|r| w.old(r)).collect();
        w.bed();
        let (got, left, said) = starts(&w, &[]);
        let marks: BTreeMap<Id, u64> = shut.iter().map(|id| (*id, 4)).collect();
        assert_eq!((got, left), (given, marks), "{rings}: {said:?}");
    }
}

/// Of two that shut a bed in together, the one without an opening stays open: the other's creator gave it one.
#[test]
fn a_start_asks_nobody_for_an_opening_twice() {
    let mut w = W::new();
    let ring = w.old(&RING);
    w.set(ring, F_OPENINGS, line(&[[4_000, 2_000]])).unwrap();
    // Close before the ring's opening, all along it.
    let before = w.old(&[[-63_000, 55_000], [-57_000, 55_000]]);
    w.bed();
    let (given, left, _) = starts(&w, &[]);
    assert_eq!((given, left), (vec![ring], BTreeMap::from([(before, 4)])));
}

/// A house's door is a way home: one laid through it stays open, and so does a ring round it, and so does a thick one
/// close along the house's front, counted from its own side and not from its line: where a body has no room between the
/// two. One with room before the door does not.
#[test]
fn a_start_shuts_no_houses_door() {
    let w = W::new();
    let town = w.town();
    // Where a body stands before a door onto the open ground, clear of the house's front, and the way out to there.
    let door = town.buildings.iter().find_map(|b| {
        let on = |l: &&sim::links::Link| {
            l.door.is_some() && l.blocked.is_none() && l.nodes.contains(&w.ground)
        };
        let l = b.links.iter().find(on)?;
        let [p, q] = [0, 1].map(|k| b.place.point(l.line[k]).unwrap());
        Some(match l.ends[1]?.floor == w.ground {
            true => (p, q),
            false => (q, p),
        })
    });
    let (within, before) = door.expect("a house with a door");
    let [dx, dz] = [before.x - within.x, before.z - within.z].map(|v| v / 1000);
    let long = (dx * dx + dz * dz).isqrt();
    let clear = Size::Standard.radius_mm() + sim::ground::MARGIN;
    // `out` before the house's front and `on` along it, mm.
    let at = |on: i64, out: i64| {
        let out = out - clear;
        let x = before.x / 1000 + (out * dx + on * dz) / long;
        let z = before.z / 1000 + (out * dz - on * dx) / long;
        [x, z]
    };
    let along = |out: i64| vec![at(-3_000, out), at(3_000, out)];
    let round = [[-15, -15], [15, -15], [15, 15], [-15, 15], [-15, -15]];
    // Half as thick as its kind says: from its line to its side.
    let half = 400;
    for (points, stays) in [
        (along(0), true),
        (along(half + 100), true),
        (along(half + 600), true),
        (along(half + 1_000), false),
        (
            round.map(|[on, out]| at(on * 1000, out * 1000)).to_vec(),
            true,
        ),
        (RING[..2].to_vec(), false),
    ] {
        let mut w = W::new();
        let id = w.old(&points);
        let (given, left, said) = starts(&w, &[]);
        let marked = BTreeMap::from_iter(stays.then_some((id, 4)));
        assert_eq!((given.is_empty(), left), (stays, marked), "{points:?}");
        assert_eq!(said.len(), usize::from(stays), "{said:?}");
    }
}

/// A start judges each body at its own size, as an edit does: beside a row, or outside a ring, a giant is in the way of
/// what one of the usual size stands clear of.
#[test]
fn a_start_judges_each_body_at_its_own_size() {
    for (points, at, usual, giant) in [
        (&RING[..2], [-60_000, 56_300], false, false),
        (&RING[..2], [-60_000, 56_900], true, false),
        (&RING[..2], [-60_000, 57_400], true, false),
        (&RING[..2], [-60_000, 58_500], true, true),
        (&RING[..], [-60_000, 54_600], true, false),
        (&RING[..], MIDDLE, false, false),
    ] {
        let mut w = W::new();
        let lay = w.lay(&w.hedged, points);
        w.edit_with(vec![lay], false).unwrap();
        let who = [stands_at(&w, at)];
        for (size, stands) in [(Size::Standard, usual), (Size::Giant, giant)] {
            let bodies = (&who[..], &BTreeMap::from([(soul(), size)]));
            let world = (w.live.tree(), w.live.header());
            let given =
                given_boxes(world, &w.entries, bodies, Vec::new(), &mut Vec::new()).unwrap();
            assert_eq!(given.0[0].len() == 1, stands, "{size:?} at {at:?}");
            assert_eq!(given.1.len() == 1, !stands, "{size:?} at {at:?}");
        }
    }
}

/// How wide each body is comes from its record and the world's catalogue of bodies.
#[test]
fn a_start_reads_how_wide_a_body_is_from_what_it_wears() {
    let mut w = W::new();
    let lay = w.lay(&w.hedged, &RING[..2]);
    let row = w.edit_with(vec![lay], false).unwrap()[&1];
    let text = br#"{"format":"souls-entry/1","kind":"way:walker","owner":"family"}"#;
    let family = defined::read(text, &|_| false).unwrap();
    let named = Name::new(&family.full).unwrap();
    w.rules.kinds.insert(family.full, family.kind);
    let there = stands_at(&w, [-60_000, 56_900]).pose;
    let mut at_root = there;
    at_root.frame.node = w.root;
    at_root.position = Vec3::ZERO;
    at_root.support = Support::Surface {
        surface: w.root,
        height: 0,
    };
    let kind = Name::new(&defined::kind().0).unwrap();
    let says = BTreeMap::from([
        (defined::NAME, Value::Text(named.clone())),
        (defined::ENTRY, Value::Bytes(family.bytes)),
    ]);
    let wears = BTreeMap::from([(skills::wear::BODY, Value::Bytes(vec![7; 32]))]);
    let definition = Id::new(Scope([0x5e; 16]), 4).unwrap();
    for (node, kind, pose, fields) in [
        (definition, kind, at_root, says),
        (soul(), named, there, wears),
    ] {
        let change = Change::Create {
            node,
            kind,
            pose,
            audience: Audience::Everyone,
            fields,
        };
        let effect = Effect {
            envelope: Envelope {
                sequence: w.live.version(),
                at: 7,
                cause: Cause::World,
                actor: Actor::World,
                audience: Audience::Everyone,
                node: pose.frame.node,
            },
            body: Body::Changes(vec![ChangeRec {
                change,
                rest: Rest::new(),
            }]),
            events: None,
            rest: Rest::new(),
        };
        let part = Part::of_effects(w.live.header().hash().to_bytes(), vec![effect]).unwrap();
        w.live.apply(&part).unwrap();
    }
    let (tree, header) = (w.live.tree(), w.live.header());
    let engine = Engine::new(header.clone(), w.rules.clone(), vec![], Scope([98; 16]))
        .with_loads(&w.entries);
    let stands = |catalogue: Option<&Catalogue>| {
        let effects = at_start(&engine, (tree, header, 0), catalogue, &Once::new()).unwrap();
        let boxed = |c: &ChangeRec| match &c.change {
            Change::Set { node, field, .. } => (*node, *field) == (row, F_SOLIDS),
            _ => false,
        };
        let gives = |e: &Effect| match &e.body {
            Body::Changes(cs) => cs.iter().any(boxed),
            _ => false,
        };
        effects.iter().any(gives)
    };
    let wearing = |size: &str| {
        let hash = "07".repeat(32);
        let text = format!(
            r#"{{"format":"souls/bodies/1","bodies":[{{"preset":"it","hash":"{hash}","size":"{size}","height":1750,"hover":0}}]}}"#
        );
        stands(Some(&Catalogue::read(&text).unwrap()))
    };
    assert!(wearing("standard"));
    assert!(!wearing("giant"));
    assert!(!stands(None), "one of no known size counts as the widest");
}

/// A gate or a way through: no box stands there, and it opens and shuts with one edit. A low edging has none at all.
#[test]
fn an_opening_lets_everybody_through_and_an_edging_is_stepped_over() {
    let mut w = W::new();
    let opening = |rows: &[[i64; 2]]| {
        let row = |r: &[i64; 2]| Value::Array(r.map(int).to_vec());
        Value::Array(rows.iter().map(row).collect())
    };
    let Op::Place { mut fields, .. } = w.lay(&w.hedged, &RING) else {
        unreachable!()
    };
    fields.insert(F_OPENINGS, opening(&[[4_000, 2_000]]));
    let lay = w.place((1, w.ground), &w.hedged, fields);
    let ring = w.edit(vec![lay]).unwrap()[&1];
    assert_eq!(w.boxes(ring).unwrap().len(), 5);
    assert!(w.way(OUTSIDE, MIDDLE).is_ok() && w.way(MIDDLE, OUTSIDE).is_ok());
    w.set(ring, F_OPENINGS, opening(&[])).unwrap();
    assert!(w.way(OUTSIDE, MIDDLE).is_err(), "shut");
    w.undo(false);
    assert!(w.way(OUTSIDE, MIDDLE).is_ok(), "open again");
    let no = w
        .set(ring, F_OPENINGS, opening(&[[4_000, 300]]))
        .unwrap_err();
    assert_eq!(
        (no.name, no.op),
        ("border.opening", Some(0)),
        "{}",
        no.detail
    );
    // The first one it ever has goes again with one undo.
    let next = RING.map(|[x, z]| [x - 60_000, z]);
    let next = w.edit(vec![w.lay(&w.hedged, &next)]).unwrap()[&1];
    w.set(next, F_OPENINGS, opening(&[[4_000, 2_000]])).unwrap();
    assert_eq!(w.boxes(next).unwrap().len(), 5);
    w.undo(false);
    assert_eq!(w.boxes(next).unwrap().len(), 4, "whole again");
    w.undo(true);
    assert_eq!(w.boxes(next).unwrap().len(), 5);
    let edging = Some(r#""border":{"thick_mm":100,"high_mm":150}"#);
    let edging = w.define("edging", edging);
    let across = w
        .edit(vec![w.lay(&edging, &RING.map(|[x, z]| [x - 30_000, z]))])
        .unwrap()[&1];
    assert_eq!(w.boxes(across), None);
}

/// Round three sides of a small place it leaves that place free: its boxes are no legs with a top on them.
#[test]
fn what_lies_between_the_sides_of_a_small_one_stays_free() {
    let mut w = W::new();
    let u = [
        [-61_200, 60_000],
        [-61_200, 57_600],
        [-58_800, 57_600],
        [-58_800, 60_000],
    ];
    let small = w.edit(vec![w.lay(&w.hedged, &u)]).unwrap()[&1];
    assert_eq!(w.boxes(small).unwrap().len(), 3);
    let (inside, open) = ([-60_000, 59_200], [-60_000, 62_000]);
    assert!(w.way(open, inside).is_ok() && w.way(inside, open).is_ok());
    assert!(w.way(open, [-61_200, 58_800]).is_err(), "but not into it");
    // Laid 1 m further on, back again, and taken away.
    let free = |w: &W| w.way(open, inside).is_ok() && w.way(inside, open).is_ok();
    w.set(small, F_LINE, line(&u.map(|[x, z]| [x + 200, z - 1_000])))
        .unwrap();
    assert!(free(&w));
    w.undo(false);
    assert!(free(&w) && w.way(open, [-61_200, 58_800]).is_err());
    w.edit(vec![Op::Remove {
        node: Ref::Node(small),
    }])
    .unwrap();
    assert!(free(&w) && w.way(open, [-61_200, 58_800]).is_ok());
}

/// Between two starts only what has the world's own boxes follows its line.
#[test]
fn one_that_stood_before_and_one_with_boxes_of_its_own_stay_as_they_are() {
    let mut w = W::new();
    let lay = w.lay(&w.hedged, &RING);
    let old = w.edit_with(vec![lay], false).unwrap()[&1];
    w.set(old, F_LINE, line(&RING[..4])).unwrap();
    assert_eq!(w.boxes(old), None);
    assert!(w.way(OUTSIDE, MIDDLE).is_ok());
    let own = Value::Array(vec![Value::Array(
        [-60_000, 50_000, 1_000, 100, 0, 0, 900].map(int).to_vec(),
    )]);
    let Op::Place { mut fields, .. } = w.lay(&w.hedged, &RING) else {
        unreachable!()
    };
    fields.insert(F_SOLIDS, own);
    let lay = w.place((1, w.ground), &w.hedged, fields);
    let given = w.edit(vec![lay]).unwrap()[&1];
    w.set(given, F_LINE, line(&RING[..3])).unwrap();
    assert_eq!(
        w.boxes(given).unwrap(),
        [[-60_000, 50_000, 1_000, 100, 0, 0, 900]]
    );
    // The world's own are not set by hand.
    let ring = w.edit(vec![w.lay(&w.hedged, &RING)]).unwrap()[&1];
    let no = w.set(ring, F_SOLIDS, Value::Array(Vec::new())).unwrap_err();
    assert_eq!((no.name, no.op), ("border.own-boxes", Some(0)));
    assert!(
        no.detail.starts_with("the boxes of the hedged "),
        "{}",
        no.detail
    );
    let no = w.set(old, F_LAID, int(1)).unwrap_err();
    assert_eq!(no.name, "border.own-boxes", "nor is one marked so");
    // One brought by a file, mark and boxes with it, gets them as its line has them here; those there stay.
    let tree = w.live.tree();
    let mut fields = tree
        .node(tree.handle(ring).unwrap())
        .unwrap()
        .fields()
        .clone();
    fields.insert(F_LINE, line(&RING.map(|[x, z]| [x + 20_000, z])));
    let brought = w.place((1, w.ground), &w.hedged, fields);
    let brought = w.edit(vec![brought]).unwrap()[&1];
    assert_eq!(w.boxes(brought).unwrap()[0][..2], [-40_000, 56_000]);
    assert!(w.boxes(ring).is_some());
}

/// An undo that would leave one off its line leaves it as it is, and says so.
#[test]
fn an_undo_never_leaves_its_boxes_off_its_line() {
    let mut w = W::new();
    let ring = w.edit(vec![w.lay(&w.hedged, &RING)]).unwrap()[&1];
    let (copy, before) = (w.live.frozen(), w.live.frozen());
    let ops = vec![Op::Set {
        node: Ref::Node(ring),
        field: F_LINE,
        to: line(&RING[..4]),
    }];
    let planned = w.planned(ops, (w.world.creator, None), false).unwrap();
    let mut after = copy;
    let mut ids = w.ids.clone();
    sim::edit::commit(&mut after, &mut ids, &planned, &[], 7).unwrap();
    let off = left_off(before.tree(), after.tree(), w.ground, &w.entries);
    assert_eq!(off, [[ring, ring]]);
    assert!(left_off(before.tree(), before.tree(), w.ground, &w.entries).is_empty());
}
