//! Served: a creator asks the world for a kind its release knows, by that kind's name alone, and places a thing of it in
//! the same edit (#11113). A name that the release's list does not have is refused and nothing is defined, whether it is
//! sent as a creator asks or as the world keeps such a definition.
use super::*;
use replica::kinds::defined::{self, ENTRY, NAME};

/// What the world defines, by full name, each with its record.
fn definitions(y: &Yard) -> Vec<(String, Vec<u8>)> {
    let all = defined::nodes(served_copy(&y.w).0.tree());
    all.into_iter()
        .map(|(_, full, bytes)| (full, bytes))
        .collect()
}

fn places(y: &Yard, name: u64, kind: &str, at: Option<i64>, fields: &[(u64, Value)]) -> Op {
    Op::Place {
        name,
        kind: Name::new(kind).unwrap(),
        parent: Ref::Node(at.map_or(y.w.root, |_| y.w.ground)),
        at: Spot {
            slot: None,
            position: v3(at.unwrap_or(0) * 1_000, 0, at.map_or(0, |_| -80_000_000)),
            orientation: Quat::IDENTITY,
            support: at.map_or(Support::None, |_| Support::Surface {
                surface: y.w.ground,
                height: 0,
            }),
        },
        audience: Audience::Everyone,
        fields: fields.iter().cloned().collect(),
    }
}

#[test]
fn i11113_a_kind_the_release_knows_is_defined_by_its_name_alone_and_no_other() {
    let y = seeded("i11113-known");
    let server = y.serve();
    let text = std::fs::read_to_string(y.w.dir.join("world.kinds")).unwrap();
    let list = replica::world_model::known_kinds(&text).expect("the list a client reads");
    let pin = list.keys().next().expect("a kind").clone();
    let of = &defined::kind().0;
    let bytes = |s: &str| Value::Bytes(s.as_bytes().to_vec());
    let edits = |seq: u64, ops: &[Op]| {
        let got = member_bay::try_edit_from(&y.w, &y.socket, y.author, seq, ops, true);
        println!("KNOWN {seq}: {} {} {}", got.kind, got.reason, got.detail);
        got
    };
    let before = definitions(&y);

    let (base, hash) = pin.split_once('@').unwrap();
    let turned: String = hash[4..].chars().rev().collect();
    let made_up = format!("eden:no_such_thing@{hash}");
    let other = format!("{base}@1220{turned}");
    let empty = Value::Bytes(Vec::new());
    let named = |full: &str| (NAME, Value::Text(Name::new(full).unwrap()));
    let refused = [
        (vec![(ENTRY, bytes(&made_up))], "edit.kind-unknown"),
        (vec![(ENTRY, bytes(&other))], "edit.kind-unknown"),
        (
            vec![named(&made_up), (ENTRY, empty.clone())],
            "edit.kind-unknown",
        ),
        (
            vec![named(&other), (ENTRY, empty.clone())],
            "edit.kind-unknown",
        ),
        (vec![(ENTRY, empty)], "kind.invalid"),
    ];
    for (n, (fields, why)) in refused.into_iter().enumerate() {
        let got = edits(1 + 30 * n as u64, &[places(&y, 1, of, None, &fields)]);
        assert_eq!((got.kind, got.reason.as_str()), (2, why), "{n}: {got:?}");
        assert!(!got.detail.is_empty(), "{n}: it says why");
    }
    assert_eq!(definitions(&y), before, "nothing is defined");

    let ask = places(&y, 1, of, None, &[(ENTRY, bytes(&pin))]);
    let got = edits(200, &[ask.clone(), places(&y, 2, &pin, Some(45_000), &[])]);
    assert_eq!(got.kind, 1, "{got:?}");
    let first = got.names[&2];
    let mut has = before.clone();
    has.push((pin.clone(), Vec::new()));
    assert_eq!(definitions(&y), has, "by the release's name alone");
    let got = edits(230, &[ask]);
    assert_eq!((got.kind, got.reason.as_str()), (2, "kind.collision"));

    // The world started again knows it, and defines it no second time.
    drop(server);
    let _server = y.serve();
    let text = std::fs::read_to_string(y.w.dir.join("world.kinds")).unwrap();
    let list = replica::world_model::known_kinds(&text).expect("the list");
    assert!(
        list.contains_key(&pin),
        "its rules are still the release's, by its line"
    );
    let got = edits(260, &[places(&y, 1, &pin, Some(55_000), &[])]);
    assert_eq!(got.kind, 1, "{got:?}");
    let copy = served_copy(&y.w).0;
    let kinds = [first, got.names[&1]].map(|id| {
        let n = copy.tree().handle(id).and_then(|h| copy.tree().node(h));
        n.expect("it stands").kind().as_str().to_owned()
    });
    assert_eq!(kinds, [pin.clone(), pin]);
    assert_eq!(definitions(&y), has, "defined once");
}
