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
    "00d6e112e28363dd8550c05fe828e7b1ccc2f7ae0e2eaff5ace4c01bfda23cdd",
    "2504fbf7e78c6bddb8e29b876ebfe029caaeebc7a6a59d755cacec860bebdb7c",
    "1bbba0ca2030d2ab629b5a819849ef8edc9910a49a09fc1126fcbc9779949fc1",
    "a4947891553b171811a68941cccf9a2bfaa14cab355b14869c85014038ee3338",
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
    "cd5458830238bf7c7baf5126bdc1ad20b3763c35074406817e1bc9f0311abcfb",
    "3b0daf6b770fa70685cc8ab917ab3161086fc95ad1009d418098f56fc029b954",
    "5aea1439d6e67d361ac2f22c1368fe144c1718216f09d7d526a427488f11d156",
    "60ae2ff22982a3751a562b7318b3a00b82662830dfe43fd2c6da89e1275555f7",
];
