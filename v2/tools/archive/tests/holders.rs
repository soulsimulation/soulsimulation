//! #8851: the archiver keeps who a body's Soul is and what is a crew, and searches no list of links for them. What it
//! writes is what it wrote when it searched.

use archive::{changes, script};

/// The whole store of random histories, live, over a restart and made again: the sums are of the build that searched
/// every link for each change (main at f504917afa), moved by #8861 alone: its bundles leave out what is in the closed
/// kind, and with the bundler not keeping them the old sums came back. Moved by #8923 alone: observed bundles are format
/// 3 with bucketed digests (the old digest and format give the old sums). History 5 is left out: from main's engine
/// it did not finish in four minutes (see #8851).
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
    "4920c77c58b32d5838c36efa3ee7d7d4d603b53f8c4367eeff241d1c0d74580c",
    "438c803e48ba8c0a9b060e201405084f96e0ac0137b9300784021b5c0f658308",
    "71073877a772600c48752327afc9ff54766001481a56117eda4396e9d16fe567",
];

/// #8908: histories in which some things are made for one audience, so that flights whose root is not public carry
/// public nodes and links (the projection's opaque fields), archive as main did before transfers and removes were told
/// row by row. The sums are of main at cb58678d74, moved by #8861 and #8923 alone as those above. Seeds 2 and 6 are left out:
/// they did not finish in 40 s on main's engine either (as history 5 above, see #8907).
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
    "faf4eda1b7d3fc347f51c08293d0ae16affde7c706b3d0e7253eb4e2a6948919",
    "5aea1439d6e67d361ac2f22c1368fe144c1718216f09d7d526a427488f11d156",
    "3bc03de7129b3f43f1e6daf4b2798813a1ddf1517a5ad87f45287d319e7908b9",
];
