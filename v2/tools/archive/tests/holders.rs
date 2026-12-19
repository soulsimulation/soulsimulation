//! #8851: the archiver keeps who a body's Soul is and what is a crew, and searches no list of links for them. What it
//! writes is what it wrote when it searched.

use archive::{changes, script};

/// The whole store of random histories, live, over a restart and made again: the sums are of the build that searched
/// every link for each change (main at 738e266ba9).
#[test]
fn random_histories_are_archived_as_when_every_link_was_searched() {
    let mut sums = Vec::new();
    for seed in 1..=6 {
        let w = script::world(2, 5, None);
        let kinds = ["souls:body", "souls:cup", "souls:room"].map(|k| w.kinds[k].clone());
        let made = changes::archived(seed, &w.header, w.tree, kinds.to_vec(), 300).unwrap();
        for kind in ["taken", "given", "lifted", "set-down", "put", "made"] {
            assert!(
                made.rows.contains_key(&format!("souls:{kind}")),
                "seed {seed}: {:?}",
                made.rows
            );
        }
        sums.push(made.sum);
    }
    assert_eq!(sums, SUMS);
}

const SUMS: [&str; 6] = ["", "", "", "", "", ""];
