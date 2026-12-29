//! `supervisor stopped <world>` (#10010), the built program with a stand-in for the alarm daemon that takes every stop: a
//! world asleep gets the stop in its restart record; one whose record cannot be written is stopped all the same.
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;

#[test]
fn a_stop_holds_though_the_restart_record_cannot_be_written() {
    // Short: a socket's path has little room.
    let root = std::env::temp_dir().join(format!("sv-stopped-{}", std::process::id()));
    let health = root.join("health");
    std::fs::create_dir_all(&health).unwrap();
    let world = |n: u8| format!("{:032x}-{:032x}-0", n, 1);
    for n in [1, 2] {
        std::fs::write(
            health.join(format!("{}.log", world(n))),
            "1 start\n2 ready\n3 asleep\n",
        )
        .unwrap();
    }
    // The second's record is written through this name: taken by a folder, so it cannot be, not by root either.
    std::fs::create_dir(health.join(format!("{}.new", world(2)))).unwrap();
    let daemon = UnixListener::bind(root.join("alarms.sock")).unwrap();
    std::thread::spawn(move || {
        for s in daemon.incoming() {
            let mut s = s.unwrap();
            let mut line = String::new();
            BufReader::new(&s).read_line(&mut line).unwrap();
            assert!(line.starts_with("stopped "), "{line}");
            s.write_all(b"ok\n").unwrap();
        }
    });
    for (n, last, said) in [(1, "stop", false), (2, "asleep", true)] {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_supervisor"))
            .args(["stopped", &world(n)])
            .env("WORLDS_ROOT", &root)
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(0), "{err}");
        assert_eq!(
            err.contains("its restart record was not written"),
            said,
            "{err}"
        );
        let log = std::fs::read_to_string(health.join(format!("{}.log", world(n)))).unwrap();
        assert_eq!(log.lines().last().unwrap().split(' ').nth(1), Some(last));
    }
    std::fs::remove_dir_all(&root).unwrap();
}
