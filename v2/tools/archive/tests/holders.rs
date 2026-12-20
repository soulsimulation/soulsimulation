//! #8851: the archiver keeps who a body's Soul is and what is a crew, and searches no list of links for them. What it
//! writes is what it wrote when it searched.

use archive::{changes, script};

/// The whole store of random histories, live, over a restart and made again: the sums are of the build that searched
/// every link for each change (main at f504917afa), moved by #8861 alone: its bundles leave out what is in the closed
/// kind, and with the bundler not keeping them the old sums came back; and by #8938 alone, in histories 3 and 4 here
/// and 4 and 8 below: a link a node in the open owns to a thing is in the bundles again when the thing is taken out
/// of the closed kind, and with those links not made again the sums before came back. #8942: histories 2 and 4 each
/// propose once the remove of a node a flight still open had left; it is now refused (`flight-open`) and another part
/// taken, so their sums moved. #8907: history 5 is back; from main's engine it never finished, its walk up from a
/// leave to the leaving node or under it looping. Its sum is the fixed engine's; the four others did not move with the
/// fix. #8977: history 5 moved again. It proposed a lone leave to the leaving node or under it, which the tree took
/// and now refuses (`tree-cycle`), so another part is taken; the four others kept their sums. The sums without bundles, which no change to the bundler moves, are pinned to main before #8861 by
/// [`random_histories_without_bundles_are_archived_as_main_did`].
#[test]
fn random_histories_are_archived_as_when_every_link_was_searched() {
    let (mut sums, mut rows) = (Vec::new(), Vec::new());
    for seed in 1..=5 {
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

const SUMS: [&str; 5] = [
    "a3059eee1c9966572910cdf6aee946f7962e79f14b69500bb28a2dfd9d1f919a",
    "03a8624820c8c9c5d6234f8c1d733c47cc47bb0ccf46c752c5fb9d989f253234",
    "ecc6e74dbaacf96832e9e57d500f6eebe740a7823279bcee508ddcf0cbd812a8",
    "723ca66fde56a3eec59cd958a81bfe46989f84688cd9a11347c5038f03b77dfb",
    "3b22327c941a3a803e04267674f7d185e638a1ad95810c7e9a3d2596758b619c",
];

/// #8908: histories in which some things are made for one audience, so that flights whose root is not public carry
/// public nodes and links (the projection's opaque fields), archive as main did before transfers and removes were told
/// row by row. The sums are of main at cb58678d74, moved by #8861 and #8938 alone as those above. #8942: history 8
/// proposes once the remove of a node a flight still open had left; it is now refused (`flight-open`) and another part
/// taken, so its sum moved. #8907: seeds 2 and 6 are back; from main's engine they never finished, as history 5 above.
/// Their sums are the fixed engine's; the four others did not move with the fix. #8954: history 8 has one leave
/// (entry 253) aimed at a thing in flight out of the closed kind, which the public's copy lacks; the bundles no longer
/// tell that leave with the thing's id, so its sum moved. No other new rule of #8954 is met in these histories.
/// #8977: seeds 2 and 6 moved again, as history 5 above: the lone leave to the leaving node or under it that each
/// proposed is now refused. The history seed 2 now takes meets #8954's public copy, as its old one did not: with
/// `shown.rs` as before #8954 its sum is 78691ae0…, with it the one pinned.
#[test]
fn private_histories_are_archived_as_when_transfers_were_projected_whole() {
    let (mut sums, mut opaque) = (Vec::new(), 0);
    for seed in [1, 2, 4, 5, 6, 8] {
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

const PRIVATE_SUMS: [&str; 6] = [
    "c0dc0ac6325dbf1691e66f622003c54f9ad8a051886a5909d40f689b1fcd341d",
    "184df5879aade26c5b334d67b8571392259e8a4415ae2938c323dc48ae44b3ed",
    "76c68591caaf11ad825944b94b2c67972a47ae2166d3962be1b393930625f43d",
    "4d406569ac6d294cc83909c17eeaa8a208f8472d312cd682d5983f98e1fcc5e1",
    "1997ea2321a291540af8d5ed674d90ee9c5db782392d803374d9b1c1388b47b3",
    "92ca93bac9cac23638588ae4a8cf6d197d75b21c4a53815c842d5d1c32ba76ac",
];

/// The control for the sums above (#8907): the same stores without their bundles, so that a change to the bundler
/// alone (as #8861 and #8938 were) moves none of these. They are those of main at 725ee7335c, before #8861, for the
/// histories no change to the engine has moved since: public 1 and 3, private 1, 4 and 5. This test passes on that
/// commit's engine with only this file and `changes.rs`'s `plain` taken there.
#[test]
fn random_histories_without_bundles_are_archived_as_main_did() {
    let mut plain = Vec::new();
    for (seed, private) in [(1, false), (3, false), (1, true), (4, true), (5, true)] {
        let w = script::world(2, 5, None);
        let kinds = ["souls:body", "souls:cup", "souls:room"].map(|k| w.kinds[k].clone());
        let (header, tree, kinds) = (&w.header, w.tree, kinds.to_vec());
        let made = if private {
            changes::archived_private(seed, header, tree, kinds, 300)
        } else {
            changes::archived(seed, header, tree, kinds, 300)
        };
        let made = made.unwrap();
        println!(
            "seed {seed}, private {private}: without bundles {}",
            made.plain
        );
        plain.push(made.plain);
    }
    assert_eq!(plain, PLAIN_SUMS);
}

const PLAIN_SUMS: [&str; 5] = [
    "a422f845da26d8faa7ee3cb82dd7eb016a10605af864dbe921ef0dcb000645e9",
    "9c43282130c38a676da107fd63263ac8215dfd8b541bc224f6fe66d05448dac2",
    "7753327fb125ab4601994fbb71d5baded8e817e280eeaf0bb2cf1b3ddcfe8b12",
    "60b2c37973f8d215cf59ee2ac245112effa50130a255df529151f68919a45723",
    "e765350620edb473b242a025ebd6a24dedd2bb31819e3966893af10ae41f5158",
];
