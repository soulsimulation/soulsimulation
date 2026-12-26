//! #10936: a copied world (`worldd fork`) stopped before its archive has reached the store starts again. The archive begins
//! with the copy's first checkpoint, and a start reads it from the folder until the archive's head is in the store: it
//! stays there until then, however many come after it, and goes afterwards.

use super::mended_fork::{library, world_of};
use super::*;
use directoryd::directory::s3::S3;
use directoryd::directory::stand_in::{KEY_ID, StandIn};

const SECRET: &str = "stand-in-secret";

/// The records of the checkpoints in the folder of `dir`, newest first.
fn checkpoints(dir: &Path) -> Vec<u64> {
    let mut out: Vec<u64> = (std::fs::read_dir(dir.join("checkpoints")).unwrap())
        .filter_map(|e| {
            e.ok()?
                .file_name()
                .to_str()?
                .strip_prefix("ckpt-")?
                .parse()
                .ok()
        })
        .collect();
    out.sort_unstable_by(|a, b| b.cmp(a));
    out
}

#[test]
fn a_copied_world_killed_before_its_archive_is_stored_starts_again() {
    let d = scratch("fk10936");
    let (dir, ground) = made_from_empty(&d, &library(&d.join("old"), &[]));
    let w = world_of(&dir, ground);
    let (c, by) = creator(0xab);
    let store = StandIn::start(1000).expect("a stand-in");
    let spec = format!("{}/fork", store.url("souls"));
    let keys = [
        ("AWS_ACCESS_KEY_ID", KEY_ID),
        ("AWS_SECRET_ACCESS_KEY", SECRET),
    ];
    let var = |name: &str| match name {
        "AWS_ACCESS_KEY_ID" => KEY_ID.to_owned(),
        "AWS_SECRET_ACCESS_KEY" => SECRET.to_owned(),
        _ => String::new(),
    };
    record_in(&S3::from_url(&spec, var).unwrap(), &w, c);
    let stored = || store.paths().iter().any(|p| p.ends_with("/archive/head"));
    let socket = d.join("s");
    let start = || {
        let s = serve_args(
            &w,
            &socket,
            Some(&spec),
            &["--checkpoint-every", "1"],
            &keys,
        );
        s.line("listening ", 60);
        s
    };
    // Its creator asks until the world's checkpoints are as `until` says: each ask is written to its log.
    let mut sequence = 0;
    let mut asked = |until: &dyn Fn(&[u64]) -> bool| -> Vec<u64> {
        let mut world = connect_socket(&socket);
        let end = Instant::now() + Duration::from_secs(90);
        loop {
            sequence += 1;
            let set = Op::Set {
                node: Ref::Node(w.root),
                field: replica::paces::F_PACES,
                to: replica::paces::value([1_400, 2_500, 4_000], 0),
            };
            let bytes = edit_intent(&w, by, sequence, 0, set);
            let length = u32::try_from(bytes.len()).unwrap().to_be_bytes();
            world.write_all(&length).unwrap();
            world.write_all(&bytes).unwrap();
            socket_answer(&mut world);
            let there = checkpoints(&w.dir);
            if until(&there) {
                return there;
            }
            assert!(Instant::now() < end, "its checkpoints: {there:?}");
            std::thread::sleep(Duration::from_millis(50));
        }
    };

    // The store takes all but the archive's head. Killed with two checkpoints after its first, twice.
    store.refuse_writes(usize::MAX, 403, "/archive/head");
    let mut newest = 0;
    let mut s = start();
    for again in [true, false] {
        let there = asked(&|there| there.iter().filter(|r| **r > newest).count() >= 2);
        println!("the archive not stored: checkpoints {there:?}");
        assert!(!stored(), "the archive's head is not in the store");
        newest = there[0];
        if again {
            drop(s);
            s = start();
            println!("it starts again");
        } else {
            assert_eq!(there.last(), Some(&0), "its first checkpoint stays");
        }
    }

    // The store takes the head: the first checkpoint goes, and the next start needs it no more.
    store.refuse_writes(0, 403, "");
    let there = asked(&|there| !there.contains(&0));
    println!("the archive stored: checkpoints {there:?}");
    assert!(stored(), "the head is in the store before it goes");
    drop(s);
    drop(start());
    let _ = std::fs::remove_dir_all(&d);
}
