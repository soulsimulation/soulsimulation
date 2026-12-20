//! #8851: the archiver keeps who a body's Soul is and what is a crew, and searches no list of links for them. What it
//! writes is what it wrote when it searched.

use archive::{changes, script};

/// The whole store of random histories, live, over a restart and made again: the sums are of the build that searched
/// every link for each change (main at f504917afa), moved by #8861 alone: its bundles leave out what is in the closed
/// kind, and with the bundler not keeping them the old sums came back; and by #8938 alone, in histories 3 and 4 here
/// and 4 and 8 below: a link a node in the open owns to a thing is in the bundles again when the thing is taken out
/// of the closed kind, and with those links not made again the sums before came back; and by #8923 alone: observed
/// bundles are format 3 with bucketed digests (the old digest and format give the old sums). #8942: histories 2 and 4
/// each propose once the remove of a node a flight still open had left; it is now refused (`flight-open`) and another
/// part taken, so their sums moved. #8907: history 5 is back; from main's engine it never finished, its walk up from a
/// leave to the leaving node or under it looping. Its sum is the fixed engine's, with #8923's bundles; the four others
/// did not move with the fix. #8977: history 5 moved again. It proposed a lone leave to the leaving node or under it,
/// which the tree took and now refuses (`tree-cycle`), so another part is taken; the four others kept their sums.
/// The sums without bundles, which no change to the bundler moves, are pinned to main before
/// #8861 by [`random_histories_without_bundles_are_archived_as_main_did`].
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
    "00d6e112e28363dd8550c05fe828e7b1ccc2f7ae0e2eaff5ace4c01bfda23cdd",
    "2504fbf7e78c6bddb8e29b876ebfe029caaeebc7a6a59d755cacec860bebdb7c",
    "1bbba0ca2030d2ab629b5a819849ef8edc9910a49a09fc1126fcbc9779949fc1",
    "a4947891553b171811a68941cccf9a2bfaa14cab355b14869c85014038ee3338",
    "624daf8b746d4c14a3bf1887b5f162debb46d591cbd4ff5a9ceb6bf5c7ae1680",
];

/// #8908: histories in which some things are made for one audience, so that flights whose root is not public carry
/// public nodes and links (the projection's opaque fields), archive as main did before transfers and removes were told
/// row by row. The sums are of main at cb58678d74, moved by #8861, #8938 and #8923 alone as those above. #8942:
/// history 8 proposes once the remove of a node a flight still open had left; it is now refused (`flight-open`) and
/// another part taken, so its sum moved. #8907: seeds 2 and 6 are back; from main's engine they never finished, as
/// history 5 above. Their sums are the fixed engine's, with #8923's bundles; the four others did not move with the fix.
/// #8954: history 8 has one leave (entry 253) aimed at a thing in flight out of the closed kind, which the public's
/// copy lacks; the bundles no longer tell that leave with the thing's id, so its sum moved (with #8923's format-3
/// bundles). No other new rule of #8954 is met in these histories.
/// #8977: seeds 2 and 6 moved again, as history 5 above: the lone leave to the leaving node or under it that each
/// proposed is now refused. The history seed 2 now takes meets #8954's public copy, as its old one did not: seen
/// before #8923, where `shown.rs` as before #8954 gave it another sum than main's.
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
    "cd5458830238bf7c7baf5126bdc1ad20b3763c35074406817e1bc9f0311abcfb",
    "f55b737384a6fc82beca692e09a4ffbcbff7b4cd2cf9b0f1a76611c2469c60fe",
    "3b0daf6b770fa70685cc8ab917ab3161086fc95ad1009d418098f56fc029b954",
    "5aea1439d6e67d361ac2f22c1368fe144c1718216f09d7d526a427488f11d156",
    "fd661854815df5a909bb03c608292fceda2a1f7c29837f974d311bf45a4ca91d",
    "19cda61118805d5aa788caa4ebbdc74d17044205596cfc6fdf354814658e1eee",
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
