//! Trial only: how often a closed log is refused `log-locked` while other threads start children.
use sim::log::{FileStore, Log};
use std::sync::atomic::{AtomicBool, Ordering};

fn count(spawners: usize) -> (u32, u32) {
    let path = std::env::temp_dir().join(format!("zz-{}-{spawners}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let stop = AtomicBool::new(false);
    std::thread::scope(|s| {
        for _ in 0..spawners {
            s.spawn(|| {
                while !stop.load(Ordering::Relaxed) {
                    let _ = std::process::Command::new("true").status();
                }
            });
        }
        let (mut opened, mut refused) = (0, 0);
        for _ in 0..20_000 {
            match FileStore::open(&path) {
                Ok(f) => {
                    let (l, _) = Log::open(f, 1).unwrap();
                    drop(l.close());
                    opened += 1;
                }
                Err(e) => {
                    assert_eq!(e.name, "log-locked");
                    refused += 1;
                }
            }
        }
        stop.store(true, Ordering::Relaxed);
        (opened, refused)
    })
}

#[test]
fn zz_spawn() {
    for n in [0, 1, 4] {
        let (opened, refused) = count(n);
        println!(
            "TALLY {n} threads starting children: {opened} opened, {refused} refused log-locked"
        );
    }
}
