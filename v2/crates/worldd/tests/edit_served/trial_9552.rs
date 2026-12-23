//! TRIAL, never merged (#9552): the program of 0.197 (`OLD_WORLDD`) on a log that holds the two words as this build
//! writes them, then this build again.
use super::*;

/// The program that serves a world, when not this build's.
pub(super) static PROGRAM: std::sync::Mutex<Option<std::ffi::OsString>> =
    std::sync::Mutex::new(None);

pub(super) fn back(
    d: &Path,
    w: &Seeded,
    hands: &[Hand],
    (crew, part, bay): (Id, Id, Id),
    to: Vec3,
) {
    let Some(old) = std::env::var_os("OLD_WORLDD") else {
        return;
    };
    let word = "souls:hold-kept";
    let written = heard::in_log(w, word);
    println!("TRIAL 9552: the log holds {written:?}");
    assert_eq!(written.len(), 2);
    let mut sequences: Vec<u64> = hands.iter().map(|h| h.sequence).collect();
    for (k, program) in [("0.197", Some(old)), ("this build", None)] {
        *PROGRAM.lock().unwrap() = program;
        let log = std::fs::read(w.dir.join("log")).unwrap();
        let socket = d.join(if k == "0.197" { "o" } else { "n" });
        let s = serve_env(w, &socket, None, &[]);
        let end = Instant::now() + Duration::from_secs(120);
        loop {
            let l = s
                .lines
                .recv_timeout(end - Instant::now())
                .expect("it listens");
            println!("TRIAL 9552 {k}: {l}");
            if l.starts_with("listening ") {
                break;
            }
        }
        let views = heard::Views::of(w, &socket, &[1, 2]);
        let mut hands: Vec<Hand> = w.souls.iter().map(|s| Hand::new(&socket, w, *s)).collect();
        for (h, n) in hands.iter_mut().zip(&sequences) {
            h.sequence = *n;
        }
        // What it makes of the hold: the same as this build's, read from the output.
        hands[1].walk_to(w.ground, v3(to.x + 4_000_000, 0, to.z));
        let got = socket_end(&mut hands[1].s);
        println!("TRIAL 9552 {k}: the holder's walk away: {got:?}");
        let at = heard_at(w);
        hands[2].walk_to(w.ground, v3(to.x, 0, to.z + if program_is_old() { 600_000 } else { 0 }));
        let got = socket_end(&mut hands[2].s);
        println!("TRIAL 9552 {k}: Soul 3's walk: {got:?}");
        assert_eq!(got.kind, 1, "{got:?}");
        assert_eq!(tree_members(w, crew), Some(1), "{k}: the crew");
        assert_eq!(where_is(w, part).0, Some(bay), "{k}: the part");
        // Both views and the public stream go on.
        let _ = views.heard(at, word);
        let shown = heard::in_public(w, at, word);
        println!("TRIAL 9552 {k}: the public stream since its start holds {shown:?}");
        std::thread::sleep(Duration::from_secs(3));
        for l in s.lines.try_iter() {
            println!("TRIAL 9552 {k}: {l}");
        }
        sequences = hands.iter().map(|h| h.sequence).collect();
        drop(s);
        let now = std::fs::read(w.dir.join("log")).unwrap();
        assert!(now.len() > log.len(), "{k}: it wrote on");
        let words = heard::in_log(w, word);
        assert_eq!(words.len(), 2, "{k}: the same two words");
        for (a, b) in words.iter().zip(&written) {
            assert_eq!(a.fields, b.fields, "{k}");
        }
        println!("TRIAL 9552 {k}: served, walked, wrote on; ok");
    }
}

fn program_is_old() -> bool {
    PROGRAM.lock().unwrap().is_some()
}

fn heard_at(w: &Seeded) -> i64 {
    let at = |p: &replica::effects::Part| p.effects.last().unwrap().envelope.at;
    logged(w).iter().map(at).max().unwrap()
}
