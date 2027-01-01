//! The mailbox (Engine v2 R13, #2753): an owner's messages to their Soul, kept in the account store's file beside
//! the accounts, never in a world's log. The page's box (W10) puts one through the gateway.
//!
//! A message is `open` until the Soul's daemon closes it with the outcome of the act that served it (`done` or
//! `failed`, and the outcome's name), through the gateway. One to a Soul waits until then, however long its agent is
//! away: at most [`WAITING_MOST`] of them and [`WAITING_BYTES`] for each Soul, and a further one is refused. What ends by
//! itself, closed `failed`, outcome `expired`, the next time the mailbox is read: a command to a world's creator,
//! [`OPEN_MOST_S`] after it was put, and a message [`OPEN_MOST_S`] after it was given to a client that knows no longer
//! wait ([`Store::mail_ends`]): that client lets it go by itself then. Given to one that knows, before that end, it waits
//! again ([`Store::mail_waits`]).

use super::random;
use super::store::{Store, StoreError};
use rusqlite::{OptionalExtension, params};

/// A message that ends by itself does so this many seconds after it was put, or given.
pub const OPEN_MOST_S: u64 = 15 * 60;
/// The most messages that wait for one Soul, and their most bytes together.
pub const WAITING_MOST: i64 = 20;
pub const WAITING_BYTES: i64 = 10_000;
/// Why a message was not put: not in the form, or as many wait for that Soul as may.
pub const FORM: &str = "mail-form";
pub const FULL: &str = "mail-full";
/// The longest message, in bytes.
pub const TEXT_MOST: usize = 2000;

/// One message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mail {
    pub id: String,
    /// The Soul's grant, as the gateway writes it.
    pub soul: String,
    pub text: String,
    pub at: u64,
    /// `open`, `done` or `failed`.
    pub state: String,
    pub outcome: Option<String>,
    /// When it closes by itself; none: it waits for its Soul.
    pub ends: Option<u64>,
}

fn name_like(s: &str, most: usize) -> bool {
    (1..=most).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.:".contains(&b))
}

impl Store {
    /// Puts a message for `soul`; its id, or why it was not put ([`FORM`], [`FULL`]).
    pub fn mail_put(
        &self,
        soul: &str,
        text: &str,
        now: u64,
    ) -> Result<Result<String, &'static str>, StoreError> {
        if !name_like(soul, 100) || text.is_empty() || text.len() > TEXT_MOST {
            return Ok(Err(FORM));
        }
        let id = format!("m_{}", replica::encode::to_hex(&random::<8>()));
        let db = self.db.lock().expect("the store");
        let ends = soul
            .starts_with("creator-")
            .then_some((now + OPEN_MOST_S) as i64);
        if ends.is_none() {
            let (n, bytes): (i64, i64) = db.query_row(
                "SELECT COUNT(*), COALESCE(SUM(LENGTH(CAST(text AS BLOB))), 0) FROM mailbox_v1
                 WHERE state = 'open' AND soul = ?1 AND (ends IS NULL OR ends > ?2)",
                params![soul, now as i64],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            if n >= WAITING_MOST || bytes + text.len() as i64 > WAITING_BYTES {
                return Ok(Err(FULL));
            }
        }
        db.execute(
            "INSERT INTO mailbox_v1(id, soul, text, at, state, ends) VALUES (?1, ?2, ?3, ?4, 'open', ?5)",
            params![id, soul, text, now as i64, ends],
        )?;
        Ok(Ok(id))
    }

    /// A client that knows no message older than [`OPEN_MOST_S`] was given `soul`'s open message `id`: it ends that long
    /// after it was first given.
    pub fn mail_ends(&self, id: &str, soul: &str, now: u64) -> Result<bool, StoreError> {
        let db = self.db.lock().expect("the store");
        let n = db.execute(
            "UPDATE mailbox_v1 SET ends = ?3 WHERE id = ?1 AND soul = ?2 AND state = 'open' AND ends IS NULL",
            params![id, soul, (now + OPEN_MOST_S) as i64],
        )?;
        Ok(n == 1)
    }

    /// A client that knows waiting is there for `soul`'s open message `id`: it has no end any more.
    pub fn mail_waits(&self, id: &str, soul: &str, now: u64) -> Result<bool, StoreError> {
        if soul.starts_with("creator-") {
            return Ok(false);
        }
        let db = self.db.lock().expect("the store");
        let n = db.execute(
            "UPDATE mailbox_v1 SET ends = NULL WHERE id = ?1 AND soul = ?2 AND state = 'open' AND ends > ?3",
            params![id, soul, now as i64],
        )?;
        Ok(n == 1)
    }

    /// Every open message, oldest first, after closing those whose end has come as `failed`.
    pub fn mail_open(&self, now: u64) -> Result<Vec<Mail>, StoreError> {
        let db = self.db.lock().expect("the store");
        db.execute(
            "UPDATE mailbox_v1 SET state = 'failed', outcome = 'expired', closed_at = ?1
             WHERE state = 'open' AND ends <= ?1",
            params![now as i64],
        )?;
        let mut q = db.prepare(
            "SELECT id, soul, text, at, state, outcome, ends FROM mailbox_v1 WHERE state = 'open' ORDER BY at, id",
        )?;
        let rows = q.query_map([], row)?.collect::<Result<_, _>>()?;
        Ok(rows)
    }

    /// Closes `soul`'s open message `id` as `state` (`done` or `failed`) with the outcome's name. False if there is
    /// no such open message of that Soul's, or the state or outcome is not in the form.
    pub fn mail_close(
        &self,
        id: &str,
        soul: &str,
        state: &str,
        outcome: &str,
        now: u64,
    ) -> Result<bool, StoreError> {
        if !matches!(state, "done" | "failed") || !name_like(outcome, 64) {
            return Ok(false);
        }
        let db = self.db.lock().expect("the store");
        let n = db.execute(
            "UPDATE mailbox_v1 SET state = ?3, outcome = ?4, closed_at = ?5
             WHERE id = ?1 AND soul = ?2 AND state = 'open'",
            params![id, soul, state, outcome, now as i64],
        )?;
        Ok(n == 1)
    }

    /// One message, by id.
    pub fn mail(&self, id: &str) -> Result<Option<Mail>, StoreError> {
        let db = self.db.lock().expect("the store");
        Ok(db
            .query_row(
                "SELECT id, soul, text, at, state, outcome, ends FROM mailbox_v1 WHERE id = ?1",
                params![id],
                row,
            )
            .optional()?)
    }
}

fn row(r: &rusqlite::Row) -> rusqlite::Result<Mail> {
    Ok(Mail {
        id: r.get(0)?,
        soul: r.get(1)?,
        text: r.get(2)?,
        at: r.get::<_, i64>(3)? as u64,
        state: r.get(4)?,
        outcome: r.get(5)?,
        ends: r.get::<_, Option<i64>>(6)?.map(|t| t as u64),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const T0: u64 = 1_800_000_000;
    const SOUL: &str = "soul-2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b-2";

    fn store() -> (Store, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "r13-mailbox-{}",
            replica::encode::to_hex(&random::<8>())
        ));
        std::fs::create_dir_all(&dir).expect("a temp dir");
        (Store::open(&dir.join("accounts.db")).expect("a store"), dir)
    }

    #[test]
    fn a_message_waits_for_its_soul_and_a_store_opened_again_still_has_it() {
        let (s, dir) = store();
        let put = |s: &Store, to: &str, at| s.mail_put(to, "come to the library", at).unwrap();
        let (a, b) = (put(&s, SOUL, T0).unwrap(), put(&s, SOUL, T0 + 60).unwrap());
        drop(s);
        let s = Store::open(&dir.join("accounts.db")).expect("the store again");
        let week = T0 + 7 * 86_400;
        let open = s.mail_open(week).unwrap();
        assert_eq!(
            open.iter().map(|m| (&m.id, m.at)).collect::<Vec<_>>(),
            [(&a, T0), (&b, T0 + 60)],
            "both, oldest first, with the time each was written"
        );
        // Only its own Soul closes it, once, with a state and an outcome in the form.
        let close =
            |soul: &str, state: &str| s.mail_close(&a, soul, state, "completed", week).unwrap();
        assert!(!close("soul-other-1", "done"));
        assert!(!close(SOUL, "maybe"));
        assert!(close(SOUL, "done"));
        assert!(!close(SOUL, "failed"));
        let m = s.mail(&a).unwrap().unwrap();
        assert_eq!(
            (m.state.as_str(), m.outcome.as_deref()),
            ("done", Some("completed"))
        );
        // Given to a client that knows waiting, before its end: it waits again. Not after its end, and no command.
        assert!(s.mail_ends(&b, SOUL, week).unwrap());
        assert!(!s.mail_waits(&b, "soul-other-1", week).unwrap());
        assert!(!s.mail_waits(&b, SOUL, week + OPEN_MOST_S).unwrap());
        assert!(s.mail_waits(&b, SOUL, week + 600).unwrap());
        assert_eq!(s.mail(&b).unwrap().unwrap().ends, None);
        // Given to one that knows no longer wait: it ends 15 minutes after the first time, and no earlier.
        assert!(!s.mail_ends(&b, "soul-other-1", week).unwrap());
        assert!(s.mail_ends(&b, SOUL, week).unwrap());
        assert!(!s.mail_ends(&b, SOUL, week + 600).unwrap());
        assert_eq!(s.mail_open(week + OPEN_MOST_S - 1).unwrap().len(), 1);
        assert!(s.mail_open(week + OPEN_MOST_S).unwrap().is_empty());
        let m = s.mail(&b).unwrap().unwrap();
        assert_eq!(
            (m.state.as_str(), m.outcome.as_deref()),
            ("failed", Some("expired"))
        );
        // A command to a world's creator ends by itself, as before.
        put(&s, "creator-2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b-1", week).unwrap();
        assert_eq!(s.mail_open(week + OPEN_MOST_S - 1).unwrap().len(), 1);
        assert!(s.mail_open(week + OPEN_MOST_S).unwrap().is_empty());
        drop(s);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_store_from_before_keeps_its_messages_and_what_is_open_in_it_keeps_its_end() {
        let dir = std::env::temp_dir().join(format!("mailbox-before-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the folder");
        let path = dir.join("accounts.db");
        let before = rusqlite::Connection::open(&path).expect("the store from before");
        before
            .execute_batch(&format!(
                "CREATE TABLE mailbox_v1(id TEXT PRIMARY KEY, soul TEXT NOT NULL, text TEXT NOT NULL,
                   at INTEGER NOT NULL, state TEXT NOT NULL, outcome TEXT, closed_at INTEGER);
                 INSERT INTO mailbox_v1 VALUES ('m_open', '{SOUL}', 'wave', {T0}, 'open', NULL, NULL),
                   ('m_done', '{SOUL}', 'sit', {T0}, 'done', 'completed', {T0});"
            ))
            .expect("its rows");
        drop(before);
        for _ in 0..2 {
            let s = Store::open(&path).expect("opened, and opened again");
            assert_eq!(
                s.mail("m_open").unwrap().unwrap().ends,
                Some(T0 + OPEN_MOST_S)
            );
            assert_eq!(s.mail("m_done").unwrap().unwrap().ends, None);
        }
        let s = Store::open(&path).expect("the store");
        let new = s.mail_put(SOUL, "come", T0 + 60).unwrap().unwrap();
        let open = s.mail_open(T0 + OPEN_MOST_S).unwrap();
        assert!(
            open.len() == 1 && open[0].id == new,
            "the old one ended, the new one waits"
        );
        drop(s);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_soul_has_so_many_messages_waiting_and_a_further_one_is_refused() {
        let (s, dir) = store();
        let ids: Vec<String> = (0..WAITING_MOST)
            .map(|n| s.mail_put(SOUL, "wave", T0 + n as u64).unwrap().unwrap())
            .collect();
        assert_eq!(s.mail_put(SOUL, "wave", T0 + 90).unwrap(), Err(FULL));
        assert!(
            s.mail_put("soul-other-1", "wave", T0 + 90).unwrap().is_ok(),
            "each Soul its own"
        );
        assert!(
            s.mail_close(&ids[0], SOUL, "failed", "taken-back", T0 + 91)
                .unwrap()
        );
        assert!(
            s.mail_put(SOUL, "wave", T0 + 92).unwrap().is_ok(),
            "one went, one fits"
        );
        let long = "x".repeat(TEXT_MOST);
        for _ in 0..WAITING_BYTES as usize / TEXT_MOST {
            assert!(s.mail_put("soul-long-1", &long, T0).unwrap().is_ok());
        }
        assert_eq!(s.mail_put("soul-long-1", "x", T0).unwrap(), Err(FULL));
        // Out of form: no Soul, no text, too long.
        for (soul, text) in [("", "x"), (SOUL, ""), (SOUL, &*"x".repeat(TEXT_MOST + 1))] {
            assert_eq!(s.mail_put(soul, text, T0).unwrap(), Err(FORM));
        }
        drop(s);
        let _ = std::fs::remove_dir_all(dir);
    }
}
