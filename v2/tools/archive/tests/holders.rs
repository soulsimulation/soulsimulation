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
    "a901a486110aaa8e550b8ca8414785a13907e8179de63a46ae2d12b02ba35e01",
    "e86abd8961a29e3d38a5595e0519f41e0fa0d38745b93152c7f265644eecff13",
    "d9f1c6adcd7d341783a6d105ba3d10f8f09d0e479565238be0375fb2cb62f3b7",
    "a6f605beb0bdd944daa00ae906cd8e9560f6e21b404c21c845cc2387b4ac8d53",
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
    "e48dac473a51b8a089147075d95e30ea40404491f296c317282f23becead4576",
    "a90c6091c0f12643ed690f9f3929ee39a91037594b221f6684a062478f5ca954",
    "6a10cadc95882b6f5ef5f0fabb7d81fdf2ff5ff65729c71d98f22dcce60a2b5d",
    "974c3a912a8fb58a63c05d9845fd41acb8d5703aa4716fb575a865b55b808c3f",
];
