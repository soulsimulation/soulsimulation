//! #8851: the archiver keeps who a body's Soul is and what is a crew, and searches no list of links for them. What it
//! writes is what it wrote when it searched.

use archive::{changes, script};

/// The whole store of random histories, live, over a restart and made again: the sums are of the build that searched
/// every link for each change (main at f504917afa), moved by #8861 alone: its bundles leave out what is in the closed
/// kind, and with the bundler not keeping them the old sums came back; and by #8938 alone, in histories 3 and 4 here
/// and 4 and 8 below: a link a node in the open owns to a thing is in the bundles again when the thing is taken out
/// of the closed kind, and with those links not made again the sums before came back; and by #8923 alone: observed
/// bundles are format 3 with bucketed digests (the old digest and format give the old sums). History 5 is left out: from
/// main's engine it did not finish in four minutes (see #8851). #8942: histories 2 and 4 each propose once the remove
/// of a node a flight still open had left; it is now refused (`flight-open`) and another part taken, so their sums moved.
#[test]
fn random_histories_are_archived_as_when_every_link_was_searched() {
    let (mut sums, mut rows) = (Vec::new(), Vec::new());
    for seed in 1..=4 {
        let w = script::world(2, 5, None);
        let kinds = ["souls:body", "souls:cup", "souls:room"].map(|k| w.kinds[k].clone());
        let made = changes::archived(seed, &w.header, w.tree, kinds.to_vec(), 300).unwrap();
        println!("seed {seed}: {} {:?}", made.sum, made.rows);
        rows.extend(made.rows.into_keys());
        sums.push(made.sum);
    }
    // Between them the histories write each sort of row a change of holder has.
    for kind in ["taken", "given", "lifted", "set-down", "put", "made"] {
        let kind = format!("souls:{kind}");
        assert!(rows.contains(&kind), "{kind}: {rows:?}");
    }
    assert_eq!(sums, SUMS);
}

const SUMS: [&str; 4] = [
    "a3059eee1c9966572910cdf6aee946f7962e79f14b69500bb28a2dfd9d1f919a",
    "03a8624820c8c9c5d6234f8c1d733c47cc47bb0ccf46c752c5fb9d989f253234",
    "ecc6e74dbaacf96832e9e57d500f6eebe740a7823279bcee508ddcf0cbd812a8",
    "723ca66fde56a3eec59cd958a81bfe46989f84688cd9a11347c5038f03b77dfb",
];

/// #8908: histories in which some things are made for one audience, so that flights whose root is not public carry
/// public nodes and links (the projection's opaque fields), archive as main did before transfers and removes were told
/// row by row. The sums are of main at cb58678d74, moved by #8861, #8938 and #8923 alone as those above. Seeds 2 and 6 are left out:
/// they did not finish in 40 s on main's engine either (as history 5 above, see #8907). #8942: history 8 proposes once
/// the remove of a node a flight still open had left; it is now refused (`flight-open`) and another part taken, so its
/// sum moved.
#[test]
fn private_histories_are_archived_as_when_transfers_were_projected_whole() {
    let (mut sums, mut opaque) = (Vec::new(), 0);
    for seed in [1, 4, 5, 8] {
        let w = script::world(2, 5, None);
        let kinds = ["souls:body", "souls:cup", "souls:room"].map(|k| w.kinds[k].clone());
        let made = changes::archived_private(seed, &w.header, w.tree, kinds.to_vec(), 300).unwrap();
        println!("private seed {seed}: {} opaque {}", made.sum, made.opaque);
        opaque += made.opaque;
        sums.push(made.sum);
    }
    assert!(
        opaque > 0,
        "a flight whose root is not public holds a public node"
    );
    assert_eq!(sums, PRIVATE_SUMS);
}

const PRIVATE_SUMS: [&str; 4] = [
    "c0dc0ac6325dbf1691e66f622003c54f9ad8a051886a5909d40f689b1fcd341d",
    "76c68591caaf11ad825944b94b2c67972a47ae2166d3962be1b393930625f43d",
    "4d406569ac6d294cc83909c17eeaa8a208f8472d312cd682d5983f98e1fcc5e1",
    "4e6f469b174ff431f24ee5feef3d78c1a7dcdf48b090a1944cfe7572c11e6eec",
];
