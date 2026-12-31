use super::*;

/// #8385: a moved thing leaves the rooms it was filed in, under every name; other things, and rooms that still
/// hold one, stay.
#[test]
fn i8385_a_moved_thing_is_taken_out_of_the_rooms_it_left() {
    let id = |n| Id::new(replica::ids::Scope([0x85; 16]), n).unwrap();
    let (hall, yard, moved, still) = (id(1), id(2), id(3), id(4));
    let key = |room: Id, kind: &str| (room, kind.to_owned());
    let kinds = ["test:entry", "test:plain"];
    let mut rooms = Rooms::default();
    for kind in kinds {
        for (room, thing) in [(hall, moved), (hall, still), (yard, moved)] {
            rooms.put(room, kind, thing);
        }
    }
    unfile(&mut rooms, &BTreeSet::from([moved]));
    let left = kinds.map(|kind| (key(hall, kind), BTreeSet::from([still])));
    assert_eq!(rooms.of, BTreeMap::from(left));
    let at = kinds.map(|kind| key(hall, kind));
    assert_eq!(rooms.at, BTreeMap::from([(still, BTreeSet::from(at))]));
}
