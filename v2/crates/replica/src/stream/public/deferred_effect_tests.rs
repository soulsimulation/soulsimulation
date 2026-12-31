use super::*;
use crate::effects::{
    Actor, Cause, ChangeRec, Effect, Envelope, Event, FIXTURE_HEADER, fixture_bytes,
};
use crate::ids::Scope;
use crate::pose::{Frame, Owner, Quat, Support, Vec3};

fn id(n: u64) -> Id {
    Id::new(Scope([97; 16]), n).unwrap()
}
fn pose(root: Id, n: u64, step: u64) -> Pose {
    let q = Quat::from_yaw_mdeg(13_000 * step as i64).unwrap().parts();
    Pose {
        frame: Frame {
            node: root,
            slot: None,
        },
        position: Vec3::new(n as i64 * 2_000_000, 0, step as i64 * 20_000),
        orientation: Quat::new(q[0], q[2], 0, 0).unwrap(),
        support: Support::Surface {
            surface: root,
            height: 0,
        },
    }
}
fn effect(
    sequence: u64,
    node: Id,
    at: i64,
    changes: Vec<Change>,
    events: Option<Vec<Event>>,
) -> Effect {
    Effect {
        envelope: Envelope {
            sequence,
            at,
            cause: Cause::World,
            actor: Actor::World,
            audience: Audience::Everyone,
            node,
        },
        body: Body::Changes(
            changes
                .into_iter()
                .map(|change| ChangeRec {
                    change,
                    rest: BTreeMap::new(),
                })
                .collect(),
        ),
        events,
        rest: BTreeMap::new(),
    }
}
// Construct ordinary canonical effects, apply each complete Part before making its authorized projection/context.
fn fixture(bodies: u64, moving: u64, count: u64) -> (Header, Vec<u8>, Vec<Vec<u8>>) {
    fixture_in(FORMAT, bodies, moving, count)
}
// The same stream from a baseline of `format`: its contexts packed (FORMAT) or plain (PLAIN_FORMAT).
fn fixture_in(
    format: u64,
    bodies: u64,
    moving: u64,
    count: u64,
) -> (Header, Vec<u8>, Vec<Vec<u8>>) {
    fixture_edited(format, bodies, moving, count, &|_| {})
}
// The same stream from a baseline whose state `edit` changed (#9027: its rows out of id order), its first part's
// prior digest that state's.
fn fixture_edited(
    format: u64,
    bodies: u64,
    moving: u64,
    count: u64,
    edit: &dyn Fn(&mut Value),
) -> (Header, Vec<u8>, Vec<Vec<u8>>) {
    let header = Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap();
    let mut state = State::start(header.zone, header.kinds[0].clone());
    let creates = (1..=bodies)
        .map(|n| Change::Create {
            node: id(n),
            kind: header.kinds[2].clone(),
            pose: pose(header.zone, n, 0),
            audience: Audience::Everyone,
            fields: BTreeMap::new(),
        })
        .collect();
    let initial = Part::of_effects(
        header.hash().to_bytes(),
        vec![effect(0, header.zone, 0, creates, None)],
    )
    .unwrap();
    state.apply(&header, &initial).unwrap();
    let mut base = read_map(&baseline(&header, &state, state.next).unwrap(), "base").unwrap();
    base.insert(1, Value::Uint(format));
    edit(base.get_mut(&3).unwrap());
    let base = encoded(&Value::Map(base)).unwrap();
    let mut parts = Vec::new();
    for step in 1..=count {
        let mut before = project(&header, &state).unwrap();
        if step == 1 {
            edit(&mut before);
        }
        let start = state.next;
        let at = step as i64 * 500_000;
        let effects = (1..=moving)
            .map(|n| {
                let motion = HandOff {
                    node: id(n),
                    at,
                    from: Owner::Mover,
                    to: Owner::Mover,
                    pose: pose(header.zone, n, step),
                    linear: Vec3::new(0, 0, 40_000),
                    angular: Vec3::new(1000, 0, 0),
                };
                let record = Value::Map(BTreeMap::from([
                    (1, id(n).to_value()),
                    (2, Value::Bytes(b"souls:hold_hand".to_vec())),
                    (7, Value::Uint(500_000)),
                    (8, Value::Array(vec![Value::Uint(700_000)])),
                    (
                        9,
                        Value::Map(BTreeMap::from([
                            (1, Value::Uint(at as u64)),
                            (2, Value::Bytes(b"released".to_vec())),
                        ])),
                    ),
                ]));
                let event = Event {
                    name: Name::new("souls:form-move").unwrap(),
                    fields: BTreeMap::from([
                        (1, id(bodies + 1).to_value()),
                        (2, id(n).to_value()),
                        (3, record),
                    ]),
                    changes: vec![0],
                    rest: BTreeMap::new(),
                };
                effect(
                    start + n - 1,
                    id(n),
                    at,
                    vec![Change::Motion(motion)],
                    Some(vec![event]),
                )
            })
            .collect();
        let part = Part::of_effects(header.hash().to_bytes(), effects).unwrap();
        state.apply(&header, &part).unwrap();
        let after = project(&header, &state).unwrap();
        let changed: Vec<_> = (1..=moving).map(|n| (id(n), start + n)).collect();
        let ctx = context(&base, &before, &after, state.next, &[], &changed).unwrap();
        let sp = StreamPart {
            number: step - 1,
            from: at - 500_000,
            to: at,
            first: start,
            entries: moving,
            part: part.stored().to_vec(),
            hash: Some(digest_in(Some(format), &after).unwrap()),
            gaps: Vec::new(),
            carried: Vec::new(),
        };
        let mut wire = read_map(&sp.to_bytes().unwrap(), "fixture").unwrap();
        wire.insert(10, Value::Bytes(ctx));
        parts.push(encoded(&Value::Map(wire)).unwrap());
    }
    (header, base, parts)
}

/// #9027: a baseline whose node rows are out of id order, which no writer makes but `validate` takes, is played
/// whole, as the projection reader plays it, never updated in place by a binary search over rows out of order: its
/// parts play to the same state and digest as from the same rows in order, and once a part played whole has put
/// the rows back in id order, the next one plays in place. The last two rows are swapped, so the search still
/// finds each moving body's row and an in-place plan is made, which the digest then refuses (#8967).
#[test]
fn i9027_a_baseline_out_of_id_order_is_played_whole_then_in_place() {
    let swapped = |v: &mut Value| {
        let Value::Map(m) = v else { panic!("a state") };
        let Some(Value::Array(rows)) = m.get_mut(&2) else {
            panic!("node rows")
        };
        let n = rows.len();
        rows.swap(n - 2, n - 1);
    };
    let (header, base, parts) = fixture(5, 3, 3);
    let (_, out_of_order, unordered_parts) = fixture_edited(FORMAT, 5, 3, 3, &swapped);
    let mut ordered = PublicPlayer::start(header.stored(), &base).unwrap();
    let mut player = PublicPlayer::start(header.stored(), &out_of_order).unwrap();
    assert!(!player.ordered && ordered.ordered);
    assert_ne!(
        player.digest(),
        ordered.digest(),
        "rows out of order: a digest of their own"
    );
    let mut next = PublicPlayer::start(header.stored(), &base).unwrap();
    next.play(&parts[0]).unwrap();
    let moved = arr(field(map(next.state()).unwrap(), 2).unwrap())
        .unwrap()
        .iter()
        .find(|r| read_id(&arr(r).unwrap()[0]).unwrap() == id(1))
        .unwrap()
        .clone();
    let delta = Value::Map(BTreeMap::from([
        (1, Value::Uint(next.version())),
        (2, Value::Array(vec![moved])),
    ]));
    assert!(
        ordered.digest_with(&delta).is_ok(),
        "in order, a moved row plays in place"
    );
    assert_eq!(
        player.digest_with(&delta).unwrap_err().detail,
        "not an in-place delta"
    );
    for (i, (a, b)) in parts.iter().zip(&unordered_parts).enumerate() {
        ordered.play(a).unwrap();
        player.play(b).unwrap_or_else(|e| panic!("part {i}: {e:?}"));
        assert!(player.ordered, "part {i}: back in id order");
        assert_eq!(player.state(), ordered.state(), "part {i}");
        assert_eq!(player.digest(), ordered.digest(), "part {i}");
        assert_eq!(player.samples(), ordered.samples(), "part {i}");
    }
}

#[test]
fn deferred_parts_keep_checked_samples_and_events_across_verify_and_generation() {
    let (header, base, parts) = fixture(3, 3, 4);
    let mut checked = PublicPlayer::start(header.stored(), &base).unwrap();
    let mut deferred = PublicPlayer::start(header.stored(), &base).unwrap();
    let mut handoff = PublicPlayer::start(header.stored(), &base).unwrap();
    for (i, part) in parts.iter().enumerate() {
        handoff.play_deferred(part).unwrap();
        checked.play(part).unwrap();
        if i == 3 {
            deferred.play(part).unwrap();
        } else {
            deferred.play_deferred(part).unwrap();
        }
        assert_eq!(
            deferred.samples(),
            checked.samples(),
            "all full HandOff fields in original order, part {i}"
        );
        assert_eq!(
            deferred.events(),
            checked.events(),
            "move records and release fields, part {i}"
        );
        assert_eq!(deferred.samples().len(), 3);
        assert_eq!(deferred.events().len(), 3);
        assert_eq!(deferred.state(), checked.state());
        assert_eq!(deferred.digest(), checked.digest());
        assert_eq!(deferred.record(), checked.record());
        assert_eq!(deferred.next(), checked.next());
        if i == 1 {
            assert!(deferred.unverified);
            deferred.verify().unwrap();
            assert!(!deferred.unverified);
        }
    }
    assert!(!deferred.unverified);
    assert_eq!(deferred.hash().unwrap(), checked.hash().unwrap());
    let generation = [19; 32];
    let digest = deferred.digest().to_vec();
    assert!(handoff.unverified);
    assert_eq!(
        handoff.cross(&generation, &[0; 32]).unwrap_err().name,
        "stream-handoff-state"
    );
    assert_eq!(
        handoff.next(),
        4,
        "a refused handoff does not advance the generation"
    );
    handoff.cross(&generation, &digest).unwrap();
    assert!(!handoff.unverified, "cross verifies all deferred state");
    assert_eq!(handoff.next(), 0);
    deferred.cross(&generation, &digest).unwrap();
    assert_eq!(deferred.next(), 0);
    assert_eq!(
        deferred.samples(),
        checked.samples(),
        "handoff invents no samples"
    );
    assert_eq!(deferred.events(), checked.events());
}

fn corrupt_part(bytes_: &[u8], which: u64) -> Vec<u8> {
    let mut wire = read_map(bytes_, "fixture").unwrap();
    let mut sp = StreamPart::read(bytes_).unwrap();
    let mut raw = read_map(&sp.part, "effects").unwrap();
    let Value::Array(effects) = raw.get_mut(&2).unwrap() else {
        unreachable!()
    };
    let Value::Map(e) = &mut effects[0] else {
        unreachable!()
    };
    match which {
        0 => {
            e.insert(
                5,
                Value::Map(BTreeMap::from([(1, Value::Uint(2)), (2, id(1).to_value())])),
            );
        }
        1 => {
            e.insert(
                8,
                Value::Array(vec![Value::Map(BTreeMap::from([(1, Value::Uint(42))]))]),
            );
        }
        2 => {
            e.insert(1, Value::Uint(999_999));
        }
        3 => {
            sp.entries += 1;
            wire.insert(5, Value::Uint(sp.entries));
        }
        _ => unreachable!(),
    }
    sp.part = encoded(&Value::Map(raw)).unwrap();
    wire.insert(6, Value::Bytes(super::super::lz::pack(&sp.part)));
    encoded(&Value::Map(wire)).unwrap()
}

#[test]
fn deferred_refusal_rolls_back_state_cursors_and_previous_outputs() {
    let (header, base, parts) = fixture(2, 2, 3);
    for whole in [false, true] {
        for which in 0..4 {
            let mut p = PublicPlayer::start(header.stored(), &base).unwrap();
            p.play_deferred(&parts[0]).unwrap();
            let saved = (
                p.state.clone(),
                p.digest.clone(),
                p.next,
                p.record,
                p.samples.clone(),
                p.events.clone(),
                p.changed.clone(),
                p.unverified,
            );
            let mut bad = corrupt_part(&parts[1], which);
            if whole {
                // A whole-state-only delta with unchanged time exercises the non-in-place transaction too.
                let mut wire = read_map(&bad, "fixture").unwrap();
                let mut c = read_context(bytes(&wire[&10]).unwrap()).unwrap();
                let Value::Map(delta) = c.get_mut(&5).unwrap() else {
                    unreachable!()
                };
                delta.insert(7, Value::Array(Vec::new()));
                wire.insert(10, Value::Bytes(encoded(&Value::Map(c)).unwrap()));
                bad = encoded(&Value::Map(wire)).unwrap();
            }
            let refused = p.play_deferred(&bad).unwrap_err();
            if which == 0 {
                assert_eq!(refused.detail, "private effect");
            }
            assert_eq!(
                (
                    p.state.clone(),
                    p.digest.clone(),
                    p.next,
                    p.record,
                    p.samples.clone(),
                    p.events.clone(),
                    p.changed.clone(),
                    p.unverified
                ),
                saved
            );
            p.play_deferred(&parts[1]).unwrap();
            p.play(&parts[2]).unwrap();
            p.verify().unwrap();
        }
    }
}

#[test]
fn deferred_digest_claim_is_still_refused_by_verify_and_handoff() {
    let (header, base, parts) = fixture(2, 2, 1);
    let mut wire = read_map(&parts[0], "fixture").unwrap();
    let mut c = read_context(bytes(&wire[&10]).unwrap()).unwrap();
    c.insert(4, Value::Bytes(vec![11; 32]));
    wire.insert(7, Value::Bytes(vec![11; 32]));
    wire.insert(10, Value::Bytes(encoded(&Value::Map(c)).unwrap()));
    let mut p = PublicPlayer::start(header.stored(), &base).unwrap();
    p.play_deferred(&encoded(&Value::Map(wire)).unwrap())
        .unwrap();
    assert!(p.unverified, "state hashing remains deferred");
    assert_eq!(
        p.samples().len(),
        2,
        "structurally validated effects remain available"
    );
    assert_eq!(p.verify().unwrap_err().name, "stream-digest");
    assert_eq!(
        p.cross(&[19; 32], &[11; 32]).unwrap_err().name,
        "stream-digest"
    );
    assert_eq!(
        p.next(),
        1,
        "a failed digest never installs another generation"
    );
    assert!(p.unverified);
}

#[test]
fn validated_500_body_stream_keeps_all_samples_and_can_export_cost_fixture() {
    for (name, moving) in [("even", 500), ("uneven", 10)] {
        let (header, base, parts) = fixture(500, moving, 20);
        let mut checked = PublicPlayer::start(header.stored(), &base).unwrap();
        let mut deferred = PublicPlayer::start(header.stored(), &base).unwrap();
        for part in &parts {
            checked.play(part).unwrap();
            deferred.play_deferred(part).unwrap();
            assert_eq!(deferred.samples(), checked.samples());
            assert_eq!(deferred.events(), checked.events());
            assert_eq!(deferred.samples().len() as u64, moving);
        }
        deferred.verify().unwrap();
        assert_eq!(deferred.state(), checked.state());
        assert_eq!(deferred.digest(), checked.digest());
        if let Some(dir) = std::env::var_os("DEFERRED_FIXTURE_OUT") {
            let dir = std::path::PathBuf::from(dir).join(name);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("header"), header.stored()).unwrap();
            std::fs::write(dir.join("baseline"), base).unwrap();
            for (i, part) in parts.iter().enumerate() {
                std::fs::write(dir.join(format!("{i}")), part).unwrap();
            }
        }
    }
}

#[test]
fn packed_contexts_play_exactly_as_plain_ones_and_only_in_a_packed_generation() {
    // Packed against plain in the same digest (#8923: FORMAT's digest is another; it packs as PACKED_FORMAT does).
    let (header, packed_base, packed) = fixture_in(PACKED_FORMAT, 200, 120, 12);
    let (_, plain_base, plain) = fixture_in(PLAIN_FORMAT, 200, 120, 12);
    let (_, new_base, new) = fixture_in(FORMAT, 200, 120, 12);
    let ctx = |p: &[u8]| bytes(&read_map(p, "part").unwrap()[&10]).unwrap().to_vec();
    // Each generation's form: packed under FORMAT, plain (as a page of format 1 reads it) under PLAIN_FORMAT.
    for p in &plain {
        let c = read_map(&ctx(p), "plain").unwrap();
        assert_eq!((c.len(), &c[&1]), (8, &Value::Uint(CONTEXT)));
    }
    let (mut packed_bytes, mut plain_bytes) = (0, 0);
    for (a, b) in packed.iter().zip(&plain) {
        let c = read_map(&ctx(a), "packed").unwrap();
        assert_eq!((c.len(), &c[&1]), (2, &Value::Uint(PACKED)));
        // The same record inside, but for the baseline it names.
        let mut inner = read_context(&ctx(a)).unwrap();
        let mut outer = read_context(&ctx(b)).unwrap();
        assert_ne!(inner.remove(&2), outer.remove(&2));
        assert_eq!(inner, outer);
        packed_bytes += a.len();
        plain_bytes += b.len();
    }
    assert!(
        packed_bytes < plain_bytes,
        "{packed_bytes} against {plain_bytes}"
    );
    // A reader plays both to the same samples, events, state and digest, part by part.
    let mut x = PublicPlayer::start(header.stored(), &packed_base).unwrap();
    let mut y = PublicPlayer::start(header.stored(), &plain_base).unwrap();
    for (a, b) in packed.iter().zip(&plain) {
        x.play(a).unwrap();
        y.play(b).unwrap();
        assert_eq!(x.samples(), y.samples());
        assert_eq!(x.events(), y.events());
        assert_eq!((x.state(), x.digest()), (y.state(), y.digest()));
    }
    // FORMAT's generation packs too, and plays to the same state under its own digest.
    let mut w = PublicPlayer::start(header.stored(), &new_base).unwrap();
    for a in &new {
        let c = read_map(&ctx(a), "packed").unwrap();
        assert_eq!((c.len(), &c[&1]), (2, &Value::Uint(PACKED)));
        w.play(a).unwrap();
    }
    assert_eq!(w.state(), x.state());
    assert_eq!(w.digest(), digest(x.state()).unwrap());
    assert_ne!(w.digest(), x.digest(), "the generations' digests differ");
    assert_eq!(baseline_format(&new_base), Some(FORMAT));
    assert_eq!(baseline_format(&packed_base), Some(PACKED_FORMAT));
    assert_eq!(baseline_format(&plain_base), Some(PLAIN_FORMAT));
    // A packed context that does not unpack is refused, as a damaged plain one is.
    let mut wire = read_map(&packed[0], "part").unwrap();
    wire.insert(
        10,
        Value::Bytes(
            encoded(&Value::Map(BTreeMap::from([
                (1, Value::Uint(PACKED)),
                (2, Value::Bytes(vec![9, 1, 2])),
            ])))
            .unwrap(),
        ),
    );
    let mut z = PublicPlayer::start(header.stored(), &packed_base).unwrap();
    assert_eq!(
        z.play(&encoded(&Value::Map(wire)).unwrap())
            .unwrap_err()
            .name,
        "stream-packing"
    );
}

fn motion(n: u64, step: u64) -> Change {
    Change::Motion(HandOff {
        node: id(n),
        at: step as i64 * 500_000,
        from: Owner::Mover,
        to: Owner::Mover,
        pose: pose(
            Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap())
                .unwrap()
                .zone,
            n,
            step,
        ),
        linear: Vec3::new(0, 0, 40_000),
        angular: Vec3::new(1000, 0, 0),
    })
}
fn made(header: &Header, n: u64) -> Change {
    Change::Create {
        node: id(n),
        kind: header.kinds[2].clone(),
        pose: pose(header.zone, n, 0),
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    }
}
fn node_of(c: &Change) -> Id {
    match c {
        Change::Create { node, .. } | Change::Remove { node } => *node,
        Change::Motion(h) => h.node,
        _ => unreachable!(),
    }
}
/// The parts of `steps` (step `s` at `(s + 1)` half-seconds), recorded from four bodies: one effect per change, each
/// context made from the projections before and after. Steps in `whole` carry the time list too (unchanged by
/// them), which leaves them to the whole path. From step `roll` on, the parts are a new generation's, its baseline
/// the state then. The header, the first baseline, the generation's, and the parts.
fn recorded(
    steps: &[Vec<Change>],
    whole: &[usize],
    roll: usize,
) -> (Header, Vec<u8>, Vec<u8>, Vec<Vec<u8>>) {
    let header = Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap();
    let mut state = State::start(header.zone, header.kinds[0].clone());
    let creates = (1..=4).map(|n| made(&header, n)).collect();
    let initial = Part::of_effects(
        header.hash().to_bytes(),
        vec![effect(0, header.zone, 0, creates, None)],
    )
    .unwrap();
    state.apply(&header, &initial).unwrap();
    let base = baseline(&header, &state, state.next).unwrap();
    let (mut now, mut generation, mut number) = (base.clone(), Vec::new(), 0);
    let mut parts = Vec::new();
    for (s, changes) in steps.iter().enumerate() {
        if s == roll {
            generation = baseline(&header, &state, state.next).unwrap();
            now = generation.clone();
            number = 0;
        }
        let before = project(&header, &state).unwrap();
        let start = state.next;
        let at = (s as i64 + 1) * 500_000;
        let effects = changes
            .iter()
            .enumerate()
            .map(|(i, c)| {
                // A node is made by the zone's effect; any other change is its node's.
                let node = match c {
                    Change::Create { .. } => header.zone,
                    _ => node_of(c),
                };
                effect(start + i as u64, node, at, vec![c.clone()], None)
            })
            .collect();
        let part = Part::of_effects(header.hash().to_bytes(), effects).unwrap();
        state.apply(&header, &part).unwrap();
        let after = project(&header, &state).unwrap();
        let changed: Vec<_> = changes
            .iter()
            .enumerate()
            .map(|(i, c)| (node_of(c), start + i as u64 + 1))
            .collect();
        let mut delta = context_delta(&before, &after).unwrap();
        if whole.contains(&s) {
            let Value::Map(d) = &mut delta else {
                unreachable!()
            };
            d.insert(7, map(&after).unwrap()[&7].clone());
        }
        let ctx = context_with(
            &now,
            &digest(&before).unwrap(),
            &digest(&after).unwrap(),
            delta,
            state.next,
            &[],
            &changed,
        )
        .unwrap();
        let sp = StreamPart {
            number,
            from: at - 500_000,
            to: at,
            first: start,
            entries: changes.len() as u64,
            part: part.stored().to_vec(),
            hash: Some(digest(&after).unwrap()),
            gaps: Vec::new(),
            carried: Vec::new(),
        };
        let mut wire = read_map(&sp.to_bytes().unwrap(), "fixture").unwrap();
        wire.insert(10, Value::Bytes(ctx));
        parts.push(encoded(&Value::Map(wire)).unwrap());
        number += 1;
    }
    (header, base, generation, parts)
}
/// A part's context, and the part with its context replaced.
fn context_of(part: &[u8]) -> BTreeMap<u64, Value> {
    read_context(bytes(&read_map(part, "part").unwrap()[&10]).unwrap()).unwrap()
}
fn with_context(part: &[u8], c: BTreeMap<u64, Value>) -> Vec<u8> {
    let mut wire = read_map(part, "part").unwrap();
    wire.insert(10, Value::Bytes(encoded(&Value::Map(c)).unwrap()));
    encoded(&Value::Map(wire)).unwrap()
}
type Seen = (Value, Vec<u8>, BTreeMap<Id, u64>, u64, u64, bool);
fn seen(p: &PublicPlayer) -> Seen {
    (
        p.state.clone(),
        p.digest.clone(),
        p.changed.clone(),
        p.next,
        p.record,
        p.unverified,
    )
}

/// #6011 (M24.2): the same recorded parts, in place, whole (a node made, a node gone), deferred then `verify`, and
/// a rollover's `cross`, played through the paths before #6011 (`legacy`) and the new ones: the same state, digest,
/// change versions and `Played` after each part.
#[test]
fn whole_parts_play_as_the_old_paths_played_them() {
    let header = Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap();
    let steps = vec![
        vec![motion(1, 1), motion(2, 1)],
        vec![motion(1, 2), made(&header, 9)],
        vec![motion(2, 3)],
        vec![Change::Remove { node: id(3) }, motion(1, 4)],
        vec![motion(2, 5), made(&header, 10)],
        vec![Change::Remove { node: id(9) }, motion(1, 6)],
        vec![motion(4, 7)],
    ];
    let whole = [1, 3, 4, 5];
    let (header, base, generation, parts) = recorded(&steps, &whole, 4);
    let deferred = [2, 3];
    let mut players = [true, false].map(|old| {
        legacy::set(old);
        (old, PublicPlayer::start(header.stored(), &base).unwrap())
    });
    for (i, part) in parts.iter().enumerate() {
        let state = players[1].1.state().clone();
        assert!(in_id_order(
            arr(field(map(&state).unwrap(), 2).unwrap()).unwrap()
        ));
        let plan = in_place(
            &header,
            &state,
            map(&context_of(part)[&5]).unwrap(),
            &std::cell::RefCell::new(None),
        )
        .unwrap();
        assert_eq!(
            plan.is_none(),
            whole.contains(&i),
            "part {i}: whole or in place"
        );
        if i == 4 {
            for (old, p) in players.iter_mut() {
                legacy::set(*old);
                p.verify().unwrap();
                let d = p.digest().to_vec();
                p.cross(&sha256(&generation), &d).unwrap();
            }
        }
        let played = players.each_mut().map(|(old, p)| {
            legacy::set(*old);
            if deferred.contains(&i) {
                p.play_deferred(part).unwrap()
            } else {
                p.play(part).unwrap()
            }
        });
        assert_eq!(played[0], played[1], "part {i}: Played");
        assert_eq!(seen(&players[0].1), seen(&players[1].1), "part {i}");
        assert_eq!(players[1].1.unverified, deferred.contains(&i));
    }
    legacy::set(false);
    assert_eq!(players[1].1.hash().unwrap(), players[1].1.digest());
}

/// #6011 (M24.3): each refusal of the whole path, through the old paths and the new: the same refusal, and the
/// player's state as it was before the part.
#[test]
fn whole_path_refusals_are_the_old_paths_and_leave_the_state() {
    let header = Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap();
    let steps = vec![
        vec![motion(1, 1), motion(2, 1)],
        vec![
            motion(1, 2),
            made(&header, 9),
            Change::Remove { node: id(3) },
        ],
    ];
    let (header, base, _, parts) = recorded(&steps, &[1], usize::MAX);
    let c = context_of(&parts[1]);
    fn delta_rows(c: &mut BTreeMap<u64, Value>) -> &mut Vec<Value> {
        let Value::Map(d) = c.get_mut(&5).unwrap() else {
            unreachable!()
        };
        let Value::Array(rows) = d.get_mut(&2).unwrap() else {
            unreachable!()
        };
        rows
    }
    fn changes(c: &mut BTreeMap<u64, Value>) -> &mut Vec<Value> {
        let Value::Array(rows) = c.get_mut(&8).unwrap() else {
            unreachable!()
        };
        rows
    }
    let mut absent = c.clone();
    delta_rows(&mut absent).push(Value::Array(vec![id(77).to_value()]));
    let mut duplicate = c.clone();
    let row = delta_rows(&mut duplicate)[0].clone();
    delta_rows(&mut duplicate).push(row);
    let mut missing = c.clone();
    changes(&mut missing).retain(|r| arr(r).unwrap()[0] != id(9).to_value());
    let mut unauthorized = c.clone();
    changes(&mut unauthorized).push(Value::Array(vec![id(77).to_value(), Value::Uint(5)]));
    for (c, detail) in [
        (absent, "delta removes absent id"),
        (duplicate, "duplicate delta id"),
        (missing, "missing changed node version"),
        (unauthorized, "unauthorized change version"),
    ] {
        let bad = with_context(&parts[1], c);
        for old in [true, false] {
            legacy::set(old);
            let mut p = PublicPlayer::start(header.stored(), &base).unwrap();
            p.play(&parts[0]).unwrap();
            let before = seen(&p);
            let refused = p.play(&bad).unwrap_err();
            assert_eq!(
                (refused.name, refused.detail.as_str()),
                ("public-stream-record", detail),
                "legacy {old}"
            );
            assert_eq!(
                seen(&p),
                before,
                "{detail}, legacy {old}: the state as it was"
            );
            p.play(&parts[1]).unwrap();
        }
    }
    legacy::set(false);
}
