//! Which process may write a world's backup (#9580): the one that holds the world's claim in its store.
//!
//! The backup's keys name the world's lineage and nothing else, so a second folder of the same world, started with the
//! same bucket (a practice copy, a machine that came back), would put its older words, tokens and support over the
//! living world's. A world with a store claims itself there ([`directoryd::directory::Directory`]), and each claim ends
//! the one before it for good, so the claim says who may write: before each write the world's record is read and its
//! claim in force compared with the folder's own ([`holds`]).
//!
//! - Another's claim ([`TAKEN`]): nothing is written. It never comes back without a restart, and the world ends itself
//!   at its next checkpoint's write of that record.
//! - The store does not answer, or this world has not claimed yet ([`UNREAD`]): nothing is written, and it is tried
//!   again as any failure is. The backup, the list of erased words too, waits for the directory's store then.
//! - No store: there is no claim to ask of. The world ships as it always did, and says so at its start ([`UNCLAIMED`]).
//!
//! The folder keeps its last claim's token ([`FILE`]), so `ops support-ship` asks the same of a world that does not run.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use directoryd::backup::{InForce, May, Since, Standing};
use directoryd::directory::Directory;
use directoryd::directory::store::{R, Store, refuse};
use replica::durability::Token;
use replica::encode::{Name, from_hex, to_hex};
use replica::ids::Id;

/// The refusal of a write by a world whose claim another has taken, as [`Directory::ship`] names it.
pub const TAKEN: &str = "claim-taken";
/// The refusal of a write while the claim cannot be asked for.
pub const UNREAD: &str = "claim-unread";

/// The file in a world's folder with the token of the last claim made from it, in hex. Neither shipped nor restored.
pub const FILE: &str = "claim";

/// What a world with a bucket and no store says at its start.
pub const UNCLAIMED: &str = "worldd: backup: WARNING: this world has no store (--store, WORLDD_STORE or \
                             DIRECTORY_STORE_URL), so it ships its stores without a claim: another copy of this world \
                             with the same bucket would write over its backup, and it over that copy's";
/// Added to it where the directory's store is set in the form a world does not read.
pub const ENDPOINT: &str = "worldd: backup: DIRECTORY_STORE_ENDPOINT is set, which only the directory reads: give the \
                            worlds the same store as DIRECTORY_STORE_URL";

/// How often the first asking looks for the claim, and how many times, before it is refused: a start claims within
/// about a second, and that is no failure to report.
const LOOK: Duration = Duration::from_millis(100);
const LOOKS: u32 = 100;

/// This process's own claim, once it holds it (set by the thread that claims).
#[derive(Default)]
pub struct Held {
    token: Mutex<Option<(Token, u64)>>,
    waited: AtomicBool,
}

impl Held {
    /// The claim of `epoch` is held: known here from now on, and kept in the world's folder `dir`.
    pub fn set(&self, token: Token, epoch: u64, dir: &Path) {
        let kept = directoryd::durable::replace(
            &dir.join(FILE),
            &dir.join("claim.tmp"),
            to_hex(&token.0).as_bytes(),
        );
        if let Err(e) = kept {
            eprintln!("worldd: backup: the claim is not kept in the world's folder: {e}");
        }
        *self.token.lock().unwrap_or_else(|e| e.into_inner()) = Some((token, epoch));
    }

    /// The epoch of the claim, once it is held.
    pub fn epoch(&self) -> Option<u64> {
        let held = *self.token.lock().unwrap_or_else(|e| e.into_inner());
        held.map(|(_, epoch)| epoch)
    }

    fn token(&self) -> Option<Token> {
        for _ in 0..LOOKS {
            let held = *self.token.lock().unwrap_or_else(|e| e.into_inner());
            let token = held.map(|(token, _)| token);
            if token.is_some() || self.waited.load(Ordering::Relaxed) {
                return token;
            }
            std::thread::sleep(LOOK);
        }
        self.waited.store(true, Ordering::Relaxed);
        None
    }
}

/// The last claim made from the world's folder `dir`; none in a restored folder, or one last run before it was kept.
pub fn kept(dir: &Path) -> Option<Token> {
    let text = std::fs::read_to_string(dir.join(FILE)).ok()?;
    Some(Token(from_hex(text.trim()).ok()?.try_into().ok()?))
}

/// Whether the claim in force on the world in `store` is `token`; else the refusal of a write to its backup.
pub fn holds<S: Store>(
    store: S,
    machine: Name,
    lineage: &[u8; 16],
    zone: Id,
    token: Token,
) -> R<()> {
    let record = match Directory::new(store, machine).world(lineage, zone) {
        Ok(record) => record,
        Err(e) => {
            return refuse(
                UNREAD,
                format!("the world's store: {}: {}", e.name, e.detail),
            );
        }
    };
    match record.current() {
        Some(t) if t.token == token => Ok(()),
        Some(t) => refuse(
            TAKEN,
            format!(
                "another holds this world's claim (epoch {}, machine {}): its backup is that one's to write",
                t.epoch,
                t.machine.as_str()
            ),
        ),
        None => refuse(UNREAD, "the world's record names no claim"),
    }
}

/// Asked before each write of a served world's backup: whether the claim in force in `store` is `held`.
pub fn may<S: Store + Clone + Send + 'static>(
    store: S,
    machine: Name,
    lineage: [u8; 16],
    zone: Id,
    held: Arc<Held>,
) -> May {
    Box::new(move || match held.token() {
        Some(token) => holds(store.clone(), machine.clone(), &lineage, zone, token),
        None => refuse(
            UNREAD,
            "the world has not claimed itself yet: its store has not answered",
        ),
    })
}

/// `backup` in `health.json` until the first pass over the stores has ended (#9769).
pub const STARTING: &str = "{\"state\":\"starting\"}";

/// From where in the world's log the support it ships now is in force ([`directoryd::backup::Supports`]): under the claim
/// `held`, from the `records` the log has.
pub fn since(
    generation: Option<String>,
    held: Arc<Held>,
    records: impl Fn() -> u64 + Send + 'static,
) -> InForce {
    Box::new(move || match held.epoch() {
        Some(epoch) => Ok(Since {
            generation: generation.clone(),
            epoch,
            record: records(),
        }),
        None => refuse(UNREAD, "the world has not claimed itself yet"),
    })
}

/// `backup` in `health.json`: `state`, and with any store behind how many are and for how long (the longest, in
/// seconds). `current` is said only of a world whose copies are all in the bucket under its own claim: `claim-taken`,
/// `claim-unread` and `behind` (the bucket, or a store's own files) are failures, `no-store` a world that ships with no
/// claim, `off` one with no bucket. No bucket's name, key or path.
pub fn health(standing: Option<&Standing>, claims: bool) -> String {
    let Some(Standing(behind, _)) = standing else {
        return "{\"state\":\"off\"}".to_owned();
    };
    let has = |name: &str| behind.iter().any(|(n, _)| *n == name);
    let state = match (behind.is_empty(), claims) {
        (true, true) => "current",
        (true, false) => "no-store",
        _ if has(TAKEN) => TAKEN,
        _ if has(UNREAD) => UNREAD,
        _ => "behind",
    };
    if behind.is_empty() {
        return format!("{{\"state\":\"{state}\"}}");
    }
    let longest = behind.iter().map(|(_, s)| *s).max().unwrap_or_default();
    format!(
        "{{\"state\":\"{state}\",\"stores_behind\":{},\"behind_s\":{longest}}}",
        behind.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_reason_reads_as_its_own_state_and_none_of_them_as_current() {
        let says = |behind: &[(&'static str, u64)], claims| {
            health(Some(&Standing(behind.to_vec(), None)), claims)
        };
        assert_eq!(health(None, true), r#"{"state":"off"}"#);
        assert_eq!(says(&[], true), r#"{"state":"current"}"#);
        assert_eq!(says(&[], false), r#"{"state":"no-store"}"#);
        assert_eq!(
            says(&[("store-unreachable", 5), (TAKEN, 70)], true),
            r#"{"state":"claim-taken","stores_behind":2,"behind_s":70}"#
        );
        assert_eq!(
            says(&[(UNREAD, 9)], true),
            r#"{"state":"claim-unread","stores_behind":1,"behind_s":9}"#
        );
        assert_eq!(
            says(&[("store-unreachable", 5)], false),
            r#"{"state":"behind","stores_behind":1,"behind_s":5}"#
        );
    }
}
