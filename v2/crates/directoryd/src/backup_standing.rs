//! How the directory's own copies off the machine stand (#9853), for the watcher's look on this machine
//! (`v2/tools/ops/watch/look.mjs`): one small file beside the account store, written whole every [`EVERY`] by a thread of
//! its own, so its ages go on when the thread that copies hangs or has ended. States, a count of stores and ages: no
//! store's name, key or path, and nothing of what a store holds. The directory answers nobody with it.
//!
//! `{"at_unix_ms":…,"backup":{"state":…,"stores_behind":…,"behind_s":…,"last_pass_s":…,"other_writer":…}}`. `state`:
//! `off` (no bucket is set, and nothing else is said), `starting` (no look at the stores has ended yet), `current`,
//! `behind` (with how many stores and for how long, the longest) or `stopped` (the thread that copies has ended).
//! `last_pass_s`: how long ago its last look at them ended, or the program started. `other_writer`: whether another one
//! writes to the same bucket ([`crate::backup::Shipper::lone`]), `null` until its own copies were all found in their place.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::backup::{Standing, Told, unix_us};

/// The file's name, in the account store's folder. Not in the world list's: that folder is a store itself, and a file that
/// changes would ship it again at each look.
pub const FILE: &str = "backup.json";
/// How often it is written.
pub const EVERY: Duration = Duration::from_secs(5);

struct Stands {
    state: &'static str,
    stores_behind: usize,
    /// The longest a store had been behind when the last pass ended, in seconds.
    behind_s: u64,
    other: Option<bool>,
    /// When the last pass ended, or the program started (µs).
    pass_us: u64,
}

impl Stands {
    fn new(bucket: bool, now_us: u64) -> Stands {
        Stands {
            state: if bucket { "starting" } else { "off" },
            stores_behind: 0,
            behind_s: 0,
            other: None,
            pass_us: now_us,
        }
    }

    fn passed(&mut self, standing: &Standing, now_us: u64) {
        let Standing(behind, other) = standing;
        *self = Stands {
            state: if behind.is_empty() {
                "current"
            } else {
                "behind"
            },
            stores_behind: behind.len(),
            behind_s: behind.iter().map(|(_, s)| *s).max().unwrap_or_default(),
            other: *other,
            pass_us: now_us,
        };
    }

    fn text(&self, now_us: u64) -> String {
        let (at, state) = (now_us / 1_000, self.state);
        if state == "off" {
            return format!("{{\"at_unix_ms\":{at},\"backup\":{{\"state\":\"off\"}}}}\n");
        }
        let pass = now_us.saturating_sub(self.pass_us) / 1_000_000;
        // What was behind when the last pass ended is so still.
        let behind = match self.stores_behind {
            0 => String::new(),
            n => format!(
                "\"stores_behind\":{n},\"behind_s\":{},",
                self.behind_s + pass
            ),
        };
        format!(
            "{{\"at_unix_ms\":{at},\"backup\":{{\"state\":\"{state}\",{behind}\"last_pass_s\":{pass},\
             \"other_writer\":{}}}}}\n",
            (self.other).map_or_else(|| "null".to_owned(), |o| o.to_string())
        )
    }
}

fn held(stands: &Mutex<Stands>) -> MutexGuard<'_, Stands> {
    stands.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Told after each pass; let go when the thread that copies ends, which only a panic makes it do.
struct Teller(Arc<Mutex<Stands>>);

impl Teller {
    fn told(self) -> Told {
        Box::new(move |standing| held(&self.0).passed(standing, unix_us()))
    }
}

impl Drop for Teller {
    fn drop(&mut self) {
        held(&self.0).state = "stopped";
    }
}

/// Writes how the copies stand to `file` from now on, and gives what [`crate::backup::run`] tells after each pass: none
/// where no `bucket` is set, for then nothing copies.
pub fn start(file: PathBuf, bucket: bool) -> Option<Told> {
    let stands = Arc::new(Mutex::new(Stands::new(bucket, unix_us())));
    let written = Arc::clone(&stands);
    let writer = move || {
        let mut said = false;
        loop {
            let text = held(&written).text(unix_us());
            let done = write(&file, &text);
            if let (Err(e), false) = (&done, said) {
                eprintln!("directoryd: backup: how it stands could not be written: {e}");
            }
            said = done.is_err();
            std::thread::sleep(EVERY);
        }
    };
    let thread = std::thread::Builder::new().name("backup-standing".into());
    if let Err(e) = thread.spawn(writer) {
        eprintln!("directoryd: backup: how it stands is not written: {e}");
    }
    bucket.then(|| Teller(stands).told())
}

/// Whole: a reader finds the old text or the new one.
fn write(file: &Path, text: &str) -> std::io::Result<()> {
    let new = file.with_extension("json.new");
    std::fs::write(&new, text)?;
    std::fs::rename(&new, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: u64 = 1_000_000;

    #[test]
    fn each_state_is_told_with_its_ages_and_nothing_else() {
        let mut s = Stands::new(false, 0);
        let says = |s: &Stands, now_s: u64| s.text(now_s * S);
        assert_eq!(
            says(&s, 7),
            "{\"at_unix_ms\":7000,\"backup\":{\"state\":\"off\"}}\n"
        );
        s = Stands::new(true, 0);
        assert_eq!(
            says(&s, 7),
            "{\"at_unix_ms\":7000,\"backup\":{\"state\":\"starting\",\"last_pass_s\":7,\"other_writer\":null}}\n"
        );
        for (known, said) in [(None, "null"), (Some(false), "false")] {
            s.passed(&Standing(vec![], known), 8 * S);
            assert_eq!(
                says(&s, 8),
                format!(
                    "{{\"at_unix_ms\":8000,\"backup\":{{\"state\":\"current\",\"last_pass_s\":0,\
                     \"other_writer\":{said}}}}}\n"
                )
            );
        }
        // Both ages go on while no pass ends.
        let behind = vec![("store-unreachable", 5), ("io", 70)];
        s.passed(&Standing(behind, Some(true)), 100 * S);
        assert_eq!(
            says(&s, 130),
            "{\"at_unix_ms\":130000,\"backup\":{\"state\":\"behind\",\"stores_behind\":2,\"behind_s\":100,\
             \"last_pass_s\":30,\"other_writer\":true}}\n"
        );
        // Another writer alone leaves nothing behind.
        s.passed(&Standing(vec![], Some(true)), 131 * S);
        assert_eq!(
            says(&s, 131),
            "{\"at_unix_ms\":131000,\"backup\":{\"state\":\"current\",\"last_pass_s\":0,\"other_writer\":true}}\n"
        );
    }

    #[test]
    fn a_thread_that_panics_is_told_as_ended() {
        let stands = Arc::new(Mutex::new(Stands::new(true, 0)));
        let told = Teller(Arc::clone(&stands)).told();
        let copies = std::thread::spawn(move || {
            told(&Standing::default());
            panic!("a planted panic");
        });
        assert!(copies.join().is_err());
        let text = held(&stands).text(unix_us());
        assert!(
            text.contains(r#""state":"stopped","last_pass_s":"#),
            "{text}"
        );
    }
}
