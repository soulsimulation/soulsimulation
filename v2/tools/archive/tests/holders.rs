//! #8851: the archiver keeps who a body's Soul is and what is a crew, and searches no list of links for them. What it
//! writes is what it wrote when it searched.

use archive::{changes, script};

/// The whole store of random histories, live, over a restart and made again: the sums are of the build that searched
/// every link for each change (main at f504917afa). History 5 is left out: from main's engine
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
    "5dbf282103f66c10e1132178b58e8525427adc289582ff45f2417ffbc493e335",
    "2500546adc87f2dfbe072b5c669c9e16cfb9b1f9d98f76db66e49b8d7f31caf6",
    "3d77b67d32f1d1b624102fd59e35e470d79347aa97c1394f223b7bdecfee28ea",
    "9d1aed216ea543fc4550ac73e00c2804d263172278c33ed7fcdeee966a34324d",
];

/// #8908: histories in which some things are made for one audience, so that flights whose root is not public carry
/// public nodes and links (the projection's opaque fields), archive as main did before transfers and removes were told
/// row by row. The sums are of main at cb58678d74. Seeds 2 and 6 are left out: they did not finish in 40 s on main's
/// engine either (as history 5 above, see #8907).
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
    "5c2c1654e3270b765201e2106448c5922ad1283809cd33337ae38ac860516c43",
    "49d4550f6a48ceff66956f7b73f0e24b2ddfb93ff3824bd2bcb551520c0dde1b",
    "577c3de598270ed632fe3c935dd989e32fbd065ad39436b322f49d4c74ebf6f7",
    "4b28856161d64bc2c0ea153f0cbdba57b4194ead65e7b3f18637673dea19d7d7",
];
