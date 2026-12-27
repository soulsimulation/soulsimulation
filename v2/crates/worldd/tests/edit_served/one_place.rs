//! #11380, served: a creator's edit leaves no more things in a place than it holds. It was let through, and two things
//! stood in each other from then on. Refused, it says which places are free; what the same edit takes out makes room.
use super::named_things::{At, room_of};
use super::room_in_a_place::{rack, thing};
use super::*;
use replica::world_model::show;
use sim::ground::scene::slot_holders;

#[tokio::test(flavor = "multi_thread")]
async fn i11380_an_edit_leaves_no_more_in_a_place_than_it_holds() {
    let (rack, crate_) = (rack(), thing("crate", [350, 350, 350]));
    let r = room_of(
        "one-place",
        &[("rack", rack.as_str()), ("crate", crate_.as_str())],
        &[
            ("rack", "test:rack", At::Ground(-30, 27)),
            ("shelf", "eden:swap_shelf", At::Ground(-32, 27)),
            ("mug", "eden:coffee_mug", At::In("rack", 0)),
        ],
    )
    .await;
    let (_, god) = creator(0xc9);
    let socket = r.w.dir.with_file_name("s");
    let sequence = std::cell::Cell::new(1_000);
    let ask = |ops: &[Op], check: bool| {
        sequence.set(sequence.get() + 1);
        let planned = served_copy(&r.w).0.version();
        let bytes = edit_batch_intent(&r.w, god, sequence.get(), planned, ops.to_vec());
        let mut i = Intent::read(&bytes).unwrap();
        i.parameters = replica::edit::wire::with_check(i.parameters, check);
        let bytes = encode(&i.to_value()).unwrap();
        let mut link = connect_socket(&socket);
        link.set_read_timeout(Some(Duration::from_secs(60)))
            .unwrap();
        let length = u32::try_from(bytes.len()).unwrap().to_be_bytes();
        link.write_all(&length).unwrap();
        link.write_all(&bytes).unwrap();
        let got = socket_end(&mut link);
        println!("#11380 {} {} {}", got.kind, got.reason, got.detail);
        got
    };
    let held = |thing: &str, slot: u64| {
        let copy = served_copy(&r.w).0;
        let t = copy.tree();
        slot_holders(t, t.handle(r.made[thing]).unwrap(), slot).len()
    };
    let mug = {
        let copy = served_copy(&r.w).0;
        let t = copy.tree();
        let n = t.node(t.handle(r.made["mug"]).unwrap()).unwrap();
        n.kind().clone()
    };
    let put = |name: u64, thing: &str, slot: u64| Op::Place {
        name,
        kind: mug.clone(),
        parent: Ref::Node(r.made[thing]),
        at: Spot {
            slot: Some(slot),
            position: Vec3::ZERO,
            orientation: Quat::IDENTITY,
            support: Support::Slot,
        },
        audience: Audience::Everyone,
        fields: BTreeMap::new(),
    };
    let refused = |ops: &[Op], says: &[&str]| {
        for check in [true, false] {
            let got = ask(ops, check);
            assert_eq!(got.reason, "slot-occupied", "{got:?}");
            for part in says {
                assert!(got.detail.contains(part), "{part:?} in {:?}", got.detail);
            }
        }
    };
    // One place, taken: the other place that takes the like is named, not the one kept for crates.
    let of = format!("slot 1 (low) of {}", show(r.made["rack"]));
    let next =
        "holds 1 thing and this edit would leave 2 in it; next: put it in a free slot (2 (high))";
    refused(&[put(1, "rack", 1)], &[&of, next]);
    // Two into a free one, by one edit: what a creator's batch did.
    refused(&[put(1, "rack", 2), put(2, "rack", 2)], &["slot 2 (high)"]);
    assert_eq!((held("rack", 1), held("rack", 2)), (1, 0));
    // One out and one in, by one edit.
    let out = Op::Remove {
        node: Ref::Node(r.made["mug"]),
    };
    let got = ask(&[put(1, "rack", 1), out], false);
    assert_eq!(got.kind, 1, "{got:?}");
    assert_eq!(held("rack", 1), 1);
    // A place of three takes three, and no fourth.
    let three: Vec<Op> = (1..=3).map(|n| put(n, "shelf", 1)).collect();
    let got = ask(&three, false);
    assert_eq!(got.kind, 1, "{got:?}");
    refused(&[put(1, "shelf", 1)], &["holds 3 things", "leave 4 in it"]);
    assert_eq!(held("shelf", 1), 3);
}
