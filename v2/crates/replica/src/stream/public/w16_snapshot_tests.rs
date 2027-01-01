use super::*;
use crate::effects::{FIXTURE_HEADER, fixture_bytes};
use crate::ids::Scope;
use crate::pose::{Frame, Quat, Support, Vec3};

/// #9486: a baseline of a later format is refused by its number, whatever else it holds, and under a name of its
/// own, so a world's health tells it from a damaged baseline of a format it reads.
#[test]
fn a_baseline_of_a_format_this_build_does_not_read_is_refused_by_its_number() {
    let header = Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap();
    let state = State::start(header.zone, header.kinds[0].clone());
    let good = baseline(&header, &state, 0).unwrap();
    let mut later = read_map(&good, "public baseline").unwrap();
    later.insert(1, Value::Uint(FAR_FORMAT + 1));
    later.insert(9, Value::Uint(0)); // a field this build has never heard of
    let e = PublicPlayer::start(header.stored(), &encoded(&Value::Map(later)).unwrap())
        .err()
        .expect("a later format is refused");
    assert_eq!(e.name, UNREAD_FORMAT);
    assert_eq!(
        e.detail,
        format!(
            "baseline format {}: this build reads 1 to {FAR_FORMAT}",
            FAR_FORMAT + 1
        )
    );
    // A baseline of a format it reads, with another header's hash, is still the old refusal.
    let mut other = read_map(&good, "public baseline").unwrap();
    other.insert(2, Value::Bytes(vec![0; 34]));
    let e = PublicPlayer::start(header.stored(), &encoded(&Value::Map(other)).unwrap())
        .err()
        .expect("another header's baseline is refused");
    assert_eq!(
        (e.name, e.detail.as_str()),
        ("public-stream-record", "baseline identity")
    );
}

#[test]
fn w16_snapshot_matches_exact_node_queries_with_opaque_frames_and_ordered_self_links() {
    let header = Header::read(&fixture_bytes(FIXTURE_HEADER).unwrap()).unwrap();
    let mut state = State::start(header.zone, header.kinds[0].clone());
    state.next = 17;
    let id = |n| Id::new(Scope([94; 16]), n).unwrap();
    for (n, parent, audience) in [
        (0, header.zone, Audience::Of(id(0))),
        (1, id(0), Audience::Everyone),
        (2, header.zone, Audience::Everyone),
    ] {
        state.nodes.insert(
            id(n),
            NodeState {
                kind: header.kinds[0].clone(),
                parent: Some(parent),
                slot: None,
                audience,
                fields: BTreeMap::from([(30, Value::Uint(n))]).into(),
                place: Some({
                    let Value::Map(mut local) = (Pose {
                        frame: Frame {
                            node: parent,
                            slot: None,
                        },
                        position: Vec3::new(0, 0, 0),
                        orientation: Quat::IDENTITY,
                        support: Support::Surface {
                            surface: parent,
                            height: 0,
                        },
                    })
                    .to_value() else {
                        unreachable!()
                    };
                    local.remove(&1);
                    Value::Map(local)
                }),
                motion: None,
            },
        );
    }
    for (n, ends, audience) in [
        (6, [id(1), id(2)], Audience::Everyone),
        (4, [id(1), id(1)], Audience::Everyone),
        (5, [id(0), id(0)], Audience::Of(id(0))),
    ] {
        state.links.insert(
            id(n),
            LinkState {
                ty: header.kinds[0].clone(),
                ends,
                owner: End::First,
                audience,
            },
        );
    }
    let player =
        PublicPlayer::start(header.stored(), &baseline(&header, &state, 0).unwrap()).unwrap();
    let values = pairs(field(map(player.state()).unwrap(), 2).unwrap()).unwrap();
    assert!(!values.contains_key(&id(0)), "private node stays excluded");
    let expected = Value::Array(
        values
            .keys()
            .map(|node| {
                let query = encoded(&Value::Map(BTreeMap::from([
                    (1, Value::Uint(1)),
                    (2, node.to_value()),
                ])))
                .unwrap();
                crate::encode::decode(&player.query(&query).unwrap())
                    .unwrap()
                    .value
            })
            .collect(),
    );
    assert_eq!(player.snapshot().unwrap(), encoded(&expected).unwrap());
    // #4684: query 7 answers the asked nodes as query 1 does, in the order asked, leaving out one not here
    let asked: Vec<Id> = values.keys().rev().copied().collect();
    let many = player
        .query(
            &encoded(&Value::Map(BTreeMap::from([
                (1, Value::Uint(7)),
                (
                    2,
                    Value::Array(
                        asked
                            .iter()
                            .map(|i| i.to_value())
                            .chain([id(0).to_value()])
                            .collect(),
                    ),
                ),
            ])))
            .unwrap(),
        )
        .unwrap();
    let Value::Array(all) = &expected else {
        unreachable!()
    };
    assert_eq!(
        many,
        encoded(&Value::Array(all.iter().rev().cloned().collect())).unwrap(),
        "the asked live nodes, as query 1 answers each; the private one left out"
    );
    let Value::Array(rows) = expected else {
        panic!("snapshot")
    };
    let child = rows
        .iter()
        .find(|row| map(row).unwrap()[&1] == id(1).to_value())
        .unwrap();
    assert_eq!(
        map(child).unwrap()[&3],
        id(0).to_value(),
        "opaque parent remains exact"
    );
    let Value::Array(links) = &map(child).unwrap()[&9] else {
        panic!("links")
    };
    assert_eq!(links.len(), 2, "self link appears once");
    assert_eq!(arr(&links[0]).unwrap()[0], id(4).to_value());
    assert_eq!(arr(&links[1]).unwrap()[0], id(6).to_value());
    assert_eq!(
        player
            .query(
                &encoded(&Value::Map(BTreeMap::from([
                    (1, Value::Uint(1)),
                    (2, id(0).to_value())
                ])))
                .unwrap()
            )
            .unwrap_err()
            .name,
        "node-missing"
    );
    let mut corrupt = player;
    let Value::Map(raw) = &mut corrupt.state else {
        unreachable!()
    };
    let Value::Array(nodes) = raw.get_mut(&2).unwrap() else {
        unreachable!()
    };
    nodes.push(nodes[0].clone());
    assert!(
        corrupt.snapshot().is_err(),
        "duplicate source nodes stay refused"
    );
}
