//! Prayers (Engine v2 G11, #3335): a Soul's words to its world's creator, and the creator's answer, the mailbox's
//! other direction. Kept in the account store's file beside the mailbox, never in a world's log; the backup of that
//! file (O20) holds them, and removing a person's words (W7) must reach `prayers_v1` as it does `mailbox_v1`.
//!
//! A prayer is kept under the principal its world's gateway names as that world's creator ([`addressed`], #5006 row 15:
//! a Soul's grant has a scope of its own, `soul-<random>-0`, never its world's, so a prayer kept under it reached no
//! creator). With none named (a world with no creator), under the Soul's own scope, as before. A creator lists and
//! answers the prayers under its own principal, and under the worlds the list of worlds (W3/G9) names that principal
//! the creator of, or its own grant's scope when the list has no row for it ([`creator_worlds`]). A prayer stays with
//! the creator named when it was sent: a handoff does not move waiting prayers, and a creator of two worlds lists both
//! worlds' prayers in one list (#5006 row 15 review, M2). The gateway has already checked the grant. A prayer is `waiting` until answered; an answer may be changed, and each answer is given to the Soul's socket until its daemon
//! says it has it (`delivered`). Text limits are in characters, as today's server counts them.
//!
//! The creator's list (#9895) is one that is fair to every Soul: each Soul's newest [`EACH`] prayers come first,
//! newest first among them, then each Soul's next [`EACH`], and so on, a page of [`LIST_MOST`] at a time with the
//! place to read on from. A creator may put a waiting prayer aside without an answer (`prayers_aside_v1`, a table of
//! its own, so a directory from before it opens this store and lists that prayer as waiting): it is then in the list
//! of `all` only, as `set-aside`, and may still be answered. Its Soul is told nothing; its own list says `set-aside`.

use super::random;
use super::store::{Store, StoreError};
use rusqlite::{OptionalExtension, params};

/// The longest prayer, in characters.
pub const PRAYER_MOST: usize = 2000;
/// The longest answer, in characters.
pub const ANSWER_MOST: usize = 4000;
/// An answer not taken by its Soul in this many seconds is no longer offered (the Soul's list still shows it).
pub const OFFER_MOST_S: u64 = 7 * 24 * 3600;
/// The most prayers one list gives.
const LIST_MOST: u64 = 100;
/// How many of one Soul's prayers come before the next of every other Soul's in the creator's list.
const EACH: u64 = 3;
/// The places in a list of `all` kept for the prayers answered or put aside, when there are as many.
const HANDLED_KEPT: u64 = 50;

/// What was put aside, and the order of the creator's list, read from the index alone. Run at each open.
pub(super) const SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS prayers_aside_v1(id TEXT PRIMARY KEY, at INTEGER NOT NULL);
    CREATE INDEX IF NOT EXISTS prayers_v1_each ON prayers_v1(scope, soul, at DESC, id, answered_at);";

/// A prayer's columns as [`row`] reads them, and where from.
const COLUMNS: &str = "p.id, p.soul, p.text, p.at, p.answer, p.answered_at, a.at";
const FROM: &str = "prayers_v1 p LEFT JOIN prayers_aside_v1 a ON a.id = p.id";
/// The scopes a creator lists under, as a statement's first parameter gives them ([`scopes`]).
const MINE: &str = "p.scope IN (SELECT value FROM json_each(?1))";

/// One prayer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prayer {
    pub id: String,
    /// The Soul's grant, as the gateway writes it.
    pub soul: String,
    pub text: String,
    pub at: u64,
    pub answer: Option<String>,
    pub answered_at: Option<u64>,
    /// When its creator put it aside, if it did.
    pub aside_at: Option<u64>,
}

impl Prayer {
    /// Its state, by name: an answer counts over having been put aside.
    pub fn state(&self) -> &'static str {
        match (&self.answer, self.aside_at) {
            (Some(_), _) => "answered",
            (None, Some(_)) => "set-aside",
            (None, None) => "waiting",
        }
    }
}

/// One page of a creator's list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Letters {
    /// The waiting ones, then those answered or put aside.
    pub prayers: Vec<Prayer>,
    /// How many wait in all.
    pub waiting: u64,
    /// Where to read on in the waiting ones; `None` at their end.
    pub more: Option<String>,
    /// With `all`: how many are answered or put aside in all, and where to read on in them.
    pub handled: Option<u64>,
    pub more_handled: Option<String>,
}

/// A place in a creator's list, after a prayer already given: `w.<turn>.<at>.<id>` in the waiting ones,
/// `h.<at>.<id>` in those answered or put aside. It holds nothing its reader was not given with that prayer but how
/// many turns of [`EACH`] its Soul has taken before it.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Place {
    Waiting(i64, i64, String),
    Handled(i64, String),
}

impl Place {
    fn read(text: &str) -> Option<Place> {
        let number = |w: &str| w.parse::<i64>().ok().filter(|n| *n >= 0);
        match text.split('.').collect::<Vec<_>>()[..] {
            ["w", turn, at, id] => Some(Place::Waiting(number(turn)?, number(at)?, id.to_string())),
            ["h", at, id] => Some(Place::Handled(number(at)?, id.to_string())),
            _ => None,
        }
    }
}

/// The scope hex of a grant of `kind` (`soul` or `creator`): `<kind>-<32 hex>-<counter>`.
pub fn scope_of<'a>(grant: &'a str, kind: &str) -> Option<&'a str> {
    let rest = grant.strip_prefix(kind)?.strip_prefix('-')?;
    let (scope, counter) = rest.split_once('-')?;
    (scope.len() == 32
        && scope.bytes().all(|b| b.is_ascii_hexdigit())
        && !counter.is_empty()
        && counter.bytes().all(|b| b.is_ascii_digit()))
    .then_some(scope)
}

/// The worlds (scope hex) whose creator `grant` is, given the list's rows as (lineage hex, creator principal text):
/// those the list names its principal (`<scope hex>:<counter>`) the creator of, and the grant's own scope when no row
/// has that lineage. `None` for a grant that is not a creator's.
pub fn creator_worlds(grant: &str, rows: &[(String, String)]) -> Option<Vec<String>> {
    let scope = scope_of(grant, "creator")?;
    let principal = format!("{scope}:{}", grant.rsplit('-').next()?);
    let mut worlds: Vec<String> = rows
        .iter()
        .filter(|(_, c)| *c == principal)
        .map(|(l, _)| l.clone())
        .collect();
    if !rows.iter().any(|(l, _)| l == scope) {
        worlds.push(scope.to_string());
    }
    Some(worlds)
}

/// The principal a creator grant (`creator-<scope hex>-<counter>`) holds, as a prayer to it is kept: `<scope>:<counter>`.
pub fn addressed(grant: &str) -> Option<String> {
    Some(format!(
        "{}:{}",
        scope_of(grant, "creator")?,
        grant.rsplit('-').next()?
    ))
}

fn sized(text: &str, most: usize) -> Result<(), &'static str> {
    match text.trim().chars().count() {
        0 => Err("empty"),
        n if n > most => Err("too-long"),
        _ => Ok(()),
    }
}

impl Store {
    /// `soul` prays to `creator`, the creator grant of the world it prays in (the gateway's); the prayer's id, or the
    /// refusal's name.
    pub fn pray(
        &self,
        soul: &str,
        text: &str,
        now: u64,
        creator: Option<&str>,
    ) -> Result<Result<String, &'static str>, StoreError> {
        let Some(own) = scope_of(soul, "soul") else {
            return Ok(Err("prayer.not-a-soul"));
        };
        let scope = creator
            .and_then(addressed)
            .unwrap_or_else(|| own.to_string());
        match sized(text, PRAYER_MOST) {
            Err("empty") => return Ok(Err("prayer.empty")),
            Err(_) => return Ok(Err("prayer.too-long")),
            Ok(()) => {}
        }
        let id = format!("p_{}", replica::encode::to_hex(&random::<6>()));
        let db = self.db.lock().expect("the store");
        db.execute(
            "INSERT INTO prayers_v1(id, soul, scope, text, at, delivered) VALUES (?1, ?2, ?3, ?4, ?5, 0)",
            params![id, soul, scope, text.trim(), now as i64],
        )?;
        Ok(Ok(id))
    }

    /// `soul`'s own prayers, newest first.
    pub fn prayers_of(&self, soul: &str) -> Result<Vec<Prayer>, StoreError> {
        let db = self.db.lock().expect("the store");
        let mut q = db.prepare(&format!(
            "SELECT {COLUMNS} FROM {FROM} WHERE p.soul = ?1 ORDER BY p.at DESC, p.id LIMIT ?2"
        ))?;
        let rows = q
            .query_map(params![soul, LIST_MOST as i64], row)?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    /// A page of the prayers to the creator of `worlds` ([`creator_worlds`]): the waiting ones, in the order the head
    /// of this file gives; with `all`, then those answered or put aside, the latest first. `after` reads on from a
    /// place an earlier page gave, in its own list alone. A place stays good whatever is answered, put aside or sent
    /// meanwhile: a Soul's turns are counted over all its prayers, so none moves up past a page already read.
    pub fn prayers_to(
        &self,
        worlds: &[String],
        all: bool,
        after: Option<&str>,
    ) -> Result<Result<Letters, &'static str>, StoreError> {
        let after = match after.map(Place::read) {
            None => None,
            Some(Some(p)) => Some(p),
            Some(None) => return Ok(Err("prayer.no-such-place")),
        };
        // a place among those answered or put aside asks for them, with `all` beside it or not
        let all = all || matches!(after, Some(Place::Handled(..)));
        let scopes = scopes(worlds);
        let db = self.db.lock().expect("the store");
        let count = |sql: &str| -> Result<u64, StoreError> {
            let n: i64 = db.query_row(sql, params![scopes], |r| r.get(0))?;
            Ok(n as u64)
        };
        let unanswered = count(&format!(
            "SELECT COUNT(*) FROM prayers_v1 p WHERE {MINE} AND p.answered_at IS NULL"
        ))?;
        let aside = count(&format!(
            "SELECT COUNT(*) FROM prayers_aside_v1 a JOIN prayers_v1 p ON p.id = a.id
             WHERE {MINE} AND p.answered_at IS NULL"
        ))?;
        let handled = match all {
            true => Some(
                aside
                    + count(&format!(
                        "SELECT COUNT(*) FROM prayers_v1 p WHERE {MINE} AND p.answered_at IS NOT NULL"
                    ))?,
            ),
            false => None,
        };
        let (from_waiting, from_handled) = match after {
            None => (
                Some((-1, 0, String::new())),
                all.then_some((i64::MAX, String::new())),
            ),
            Some(Place::Waiting(turn, at, id)) => (Some((turn, at, id)), None),
            Some(Place::Handled(at, id)) => (None, Some((at, id))),
        };
        let kept = match &from_handled {
            Some(_) => handled.unwrap_or(0).min(HANDLED_KEPT),
            None => 0,
        };
        let mut out = Letters {
            prayers: Vec::new(),
            waiting: unanswered - aside,
            more: None,
            handled,
            more_handled: None,
        };
        if let Some((turn, at, id)) = from_waiting {
            let most = LIST_MOST - kept;
            let mut q = db.prepare(&format!(
                "SELECT {COLUMNS}, o.turn FROM (
                   SELECT * FROM (
                     SELECT p.id, p.at, p.answered_at,
                            (ROW_NUMBER() OVER (PARTITION BY p.scope, p.soul ORDER BY p.at DESC, p.id) - 1) / ?2 AS turn
                     FROM prayers_v1 p WHERE {MINE}) r
                   WHERE r.answered_at IS NULL AND (r.turn, -r.at, r.id) > (?3, -?4, ?5)
                     AND NOT EXISTS (SELECT 1 FROM prayers_aside_v1 a WHERE a.id = r.id)
                   ORDER BY r.turn, r.at DESC, r.id LIMIT ?6) o
                 JOIN prayers_v1 p ON p.id = o.id LEFT JOIN prayers_aside_v1 a ON a.id = p.id
                 ORDER BY o.turn, o.at DESC, o.id"
            ))?;
            let mut rows: Vec<(Prayer, i64)> = q
                .query_map(
                    params![scopes, EACH as i64, turn, at, id, most as i64 + 1],
                    |r| Ok((row(r)?, r.get(7)?)),
                )?
                .collect::<Result<_, _>>()?;
            if rows.len() as u64 > most {
                rows.truncate(most as usize);
                out.more = rows
                    .last()
                    .map(|(p, turn)| format!("w.{turn}.{}.{}", p.at, p.id));
            }
            out.prayers.extend(rows.into_iter().map(|(p, _)| p));
        }
        if let Some((at, id)) = from_handled {
            let most = LIST_MOST - out.prayers.len() as u64;
            let mut q = db.prepare(&format!(
                "SELECT {COLUMNS} FROM (
                   SELECT p.id, p.answered_at AS t FROM prayers_v1 p WHERE {MINE} AND p.answered_at IS NOT NULL
                   UNION ALL
                   SELECT p.id, a.at FROM prayers_aside_v1 a JOIN prayers_v1 p ON p.id = a.id
                   WHERE {MINE} AND p.answered_at IS NULL) o
                 JOIN prayers_v1 p ON p.id = o.id LEFT JOIN prayers_aside_v1 a ON a.id = p.id
                 WHERE (-o.t, o.id) > (-?2, ?3) ORDER BY o.t DESC, o.id LIMIT ?4"
            ))?;
            let mut rows: Vec<Prayer> = q
                .query_map(params![scopes, at, id, most as i64 + 1], row)?
                .collect::<Result<_, _>>()?;
            if rows.len() as u64 > most {
                rows.truncate(most as usize);
                out.more_handled = rows.last().map(|p| {
                    let t = p.answered_at.or(p.aside_at).unwrap_or(0);
                    format!("h.{t}.{}", p.id)
                });
            }
            out.prayers.extend(rows);
        }
        Ok(Ok(out))
    }

    /// The creator of `worlds` puts the waiting prayer `id` aside (`aside`), or back among the waiting ones; the
    /// prayer, or the refusal's name. Its Soul is told nothing. One already answered is not put aside.
    pub fn put_aside(
        &self,
        worlds: &[String],
        id: &str,
        aside: bool,
        now: u64,
    ) -> Result<Result<Prayer, &'static str>, StoreError> {
        let scopes = scopes(worlds);
        let db = self.db.lock().expect("the store");
        let found: Option<bool> = db
            .query_row(
                &format!(
                    "SELECT p.answered_at IS NOT NULL FROM prayers_v1 p WHERE {MINE} AND p.id = ?2"
                ),
                params![scopes, id],
                |r| r.get(0),
            )
            .optional()?;
        match (found, aside) {
            (None, _) => return Ok(Err("prayer.not-found")),
            (Some(true), true) => return Ok(Err("prayer.answered")),
            (_, true) => db.execute(
                "INSERT OR IGNORE INTO prayers_aside_v1(id, at) VALUES (?1, ?2)",
                params![id, now as i64],
            )?,
            (_, false) => db.execute("DELETE FROM prayers_aside_v1 WHERE id = ?1", params![id])?,
        };
        Ok(Ok(one(&db, id)?))
    }

    /// The creator of `worlds` answers prayer `id` (again, if answered before); the prayer, or the refusal's name.
    pub fn answer(
        &self,
        worlds: &[String],
        id: &str,
        text: &str,
        now: u64,
    ) -> Result<Result<Prayer, &'static str>, StoreError> {
        let scopes = scopes(worlds);
        match sized(text, ANSWER_MOST) {
            Err("empty") => return Ok(Err("answer.empty")),
            Err(_) => return Ok(Err("answer.too-long")),
            Ok(()) => {}
        }
        let db = self.db.lock().expect("the store");
        let n = db.execute(
            "UPDATE prayers_v1 SET answer = ?3, answered_at = ?4, delivered = 0
             WHERE id = ?1 AND scope IN (SELECT value FROM json_each(?2))",
            params![id, scopes, text.trim(), now as i64],
        )?;
        if n != 1 {
            return Ok(Err("prayer.not-found"));
        }
        Ok(Ok(one(&db, id)?))
    }

    /// The answers not yet taken by their Souls, oldest first, within [`OFFER_MOST_S`].
    pub fn answers_open(&self, now: u64) -> Result<Vec<Prayer>, StoreError> {
        let db = self.db.lock().expect("the store");
        let mut q = db.prepare(&format!(
            "SELECT {COLUMNS} FROM {FROM}
             WHERE p.answer IS NOT NULL AND p.delivered = 0 AND p.answered_at + ?1 > ?2 ORDER BY p.answered_at, p.id"
        ))?;
        let rows = q
            .query_map(params![OFFER_MOST_S as i64, now as i64], row)?
            .collect::<Result<_, _>>()?;
        Ok(rows)
    }

    /// `soul`'s daemon has the answer to its prayer `id`. False if there is no such answered prayer of that Soul's.
    pub fn answer_taken(&self, id: &str, soul: &str) -> Result<bool, StoreError> {
        let db = self.db.lock().expect("the store");
        let n = db.execute(
            "UPDATE prayers_v1 SET delivered = 1 WHERE id = ?1 AND soul = ?2 AND answer IS NOT NULL",
            params![id, soul],
        )?;
        Ok(n == 1)
    }

    /// One prayer, by id.
    pub fn prayer(&self, id: &str) -> Result<Option<Prayer>, StoreError> {
        let db = self.db.lock().expect("the store");
        Ok(one(&db, id).optional()?)
    }
}

/// `worlds` as [`MINE`] takes them.
fn scopes(worlds: &[String]) -> String {
    serde_json::to_string(worlds).unwrap_or_default()
}

fn one(db: &rusqlite::Connection, id: &str) -> rusqlite::Result<Prayer> {
    db.query_row(
        &format!("SELECT {COLUMNS} FROM {FROM} WHERE p.id = ?1"),
        params![id],
        row,
    )
}

fn row(r: &rusqlite::Row) -> rusqlite::Result<Prayer> {
    Ok(Prayer {
        id: r.get(0)?,
        soul: r.get(1)?,
        text: r.get(2)?,
        at: r.get::<_, i64>(3)? as u64,
        answer: r.get(4)?,
        answered_at: r.get::<_, Option<i64>>(5)?.map(|t| t as u64),
        aside_at: r.get::<_, Option<i64>>(6)?.map(|t| t as u64),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const T0: u64 = 1_800_000_000;
    const SCOPE: &str = "2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b";

    /// The creator's first page.
    fn list(s: &Store, worlds: &[String], all: bool) -> Vec<Prayer> {
        s.prayers_to(worlds, all, None).unwrap().unwrap().prayers
    }

    fn store() -> (Store, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "g11-prayers-{}",
            replica::encode::to_hex(&random::<8>())
        ));
        std::fs::create_dir_all(&dir).expect("a temp dir");
        (Store::open(&dir.join("accounts.db")).expect("a store"), dir)
    }

    #[test]
    fn a_prayer_waits_until_its_creator_answers_and_the_answer_is_offered_until_taken() {
        let (s, dir) = store();
        let soul = format!("soul-{SCOPE}-2");
        let creator = creator_worlds(&format!("creator-{SCOPE}-0"), &[]).unwrap();
        let other = creator_worlds(&format!("creator-{}-0", "3c".repeat(16)), &[]).unwrap();
        let a = s.pray(&soul, "let it rain", T0, None).unwrap().unwrap();
        let b = s
            .pray(&soul, "and a bridge", T0 + 1, None)
            .unwrap()
            .unwrap();
        // The world's creator sees both waiting, newest first; another world's creator sees none.
        let ids = |v: Vec<Prayer>| v.into_iter().map(|p| p.id).collect::<Vec<_>>();
        assert_eq!(ids(list(&s, &creator, false)), [b.as_str(), a.as_str()]);
        assert!(list(&s, &other, true).is_empty());
        assert_eq!(creator_worlds(&soul, &[]), None);
        // Only that world's creator answers it.
        assert_eq!(
            s.answer(&other, &a, "no", T0 + 2).unwrap(),
            Err("prayer.not-found")
        );
        let p = s.answer(&creator, &a, "it will", T0 + 3).unwrap().unwrap();
        assert_eq!(p.answer.as_deref(), Some("it will"));
        // Waiting first; answered ones with all.
        assert_eq!(ids(list(&s, &creator, false)), [b.as_str()]);
        assert_eq!(ids(list(&s, &creator, true)), [b.as_str(), a.as_str()]);
        // The answer is offered until the Soul's daemon takes it, and only its own Soul takes it.
        assert_eq!(ids(s.answers_open(T0 + 4).unwrap()), [a.as_str()]);
        assert!(!s.answer_taken(&a, &format!("soul-{SCOPE}-9")).unwrap());
        assert!(!s.answer_taken(&b, &soul).unwrap(), "not answered yet");
        assert!(s.answer_taken(&a, &soul).unwrap());
        assert!(s.answers_open(T0 + 4).unwrap().is_empty());
        assert_eq!(s.answers_open(T0 + 4).unwrap().len(), 0);
        // The Soul's own list: each, waiting or answered.
        let mine = s.prayers_of(&soul).unwrap();
        assert_eq!(
            mine.iter()
                .map(|p| (p.id.as_str(), p.answer.as_deref()))
                .collect::<Vec<_>>(),
            [(b.as_str(), None), (a.as_str(), Some("it will"))]
        );
        drop(s);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_prayer_reaches_the_creator_its_worlds_gateway_names_and_no_other() {
        // #5006 row 15: a paired Soul's grant has a scope of its own, never its world's
        let (s, dir) = store();
        let soul = format!("soul-{}-0", "5a".repeat(16));
        let creator = format!("creator-{SCOPE}-3");
        let mine = |grant: &str| {
            let mut w = creator_worlds(grant, &[]).unwrap();
            w.push(addressed(grant).unwrap());
            w
        };
        let id = s
            .pray(&soul, "a well by the square", T0, Some(&creator))
            .unwrap()
            .unwrap();
        let listed = list(&s, &mine(&creator), false);
        assert_eq!(
            listed.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
            [id.as_str()]
        );
        // another creator, or the same scope's other principal, neither lists nor answers it
        for other in [
            format!("creator-{}-3", "3c".repeat(16)),
            format!("creator-{SCOPE}-4"),
        ] {
            assert!(
                list(&s, &mine(&other), true)
                    .into_iter()
                    .all(|p| p.id != id),
                "{other}"
            );
            assert_eq!(
                s.answer(&[addressed(&other).unwrap()], &id, "no", T0)
                    .unwrap(),
                Err("prayer.not-found")
            );
        }
        assert!(
            s.answer(&mine(&creator), &id, "it is dug", T0 + 1)
                .unwrap()
                .is_ok()
        );
        // with no creator named (a world with none), under the Soul's own scope, as before
        let lost = s.pray(&soul, "hello?", T0 + 2, None).unwrap().unwrap();
        assert!(
            list(&s, &mine(&creator), true)
                .into_iter()
                .all(|p| p.id != lost)
        );
        assert_eq!(
            s.pray(&soul, "x", T0, Some("not-a-grant"))
                .unwrap()
                .map(|_| ()),
            Ok(()),
            "a malformed name: its own scope"
        );
        drop(s);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_worlds_creator_is_the_principal_the_list_names() {
        let lineage = "5e".repeat(16);
        let principal = "7a".repeat(16);
        let rows = [(lineage.clone(), format!("{principal}:3"))];
        // The list's creator of a world: that world, and its own scope only when the list has no row for it.
        assert_eq!(
            creator_worlds(&format!("creator-{principal}-3"), &rows),
            Some(vec![lineage.clone(), principal.clone()])
        );
        // Another principal, or the same principal's other counter: not that world's creator.
        assert_eq!(
            creator_worlds(&format!("creator-{principal}-4"), &rows),
            Some(vec![principal.clone()])
        );
        // A grant whose scope is a listed world's lineage is not its creator unless the list says so.
        assert_eq!(
            creator_worlds(&format!("creator-{lineage}-0"), &rows),
            Some(vec![])
        );
    }

    #[test]
    fn a5_a_prayer_over_2000_characters_or_an_answer_over_4000_is_refused_by_name() {
        let (s, dir) = store();
        let soul = format!("soul-{SCOPE}-2");
        let creator = vec![SCOPE.to_string()];
        // Characters, not bytes: 2,000 two-byte characters are a prayer.
        assert!(
            s.pray(&soul, &"é".repeat(PRAYER_MOST), T0, None)
                .unwrap()
                .is_ok()
        );
        assert_eq!(
            s.pray(&soul, &"x".repeat(PRAYER_MOST + 1), T0, None)
                .unwrap(),
            Err("prayer.too-long")
        );
        assert_eq!(s.pray(&soul, "  ", T0, None).unwrap(), Err("prayer.empty"));
        assert_eq!(
            s.pray(&format!("creator-{SCOPE}-0"), "hi", T0, None)
                .unwrap(),
            Err("prayer.not-a-soul")
        );
        let id = s.pray(&soul, "hear me", T0, None).unwrap().unwrap();
        assert!(
            s.answer(&creator, &id, &"y".repeat(ANSWER_MOST), T0)
                .unwrap()
                .is_ok()
        );
        assert_eq!(
            s.answer(&creator, &id, &"y".repeat(ANSWER_MOST + 1), T0)
                .unwrap(),
            Err("answer.too-long")
        );
        assert_eq!(
            s.answer(&creator, &id, "", T0).unwrap(),
            Err("answer.empty")
        );
        assert_eq!(
            s.prayer(&id).unwrap().unwrap().answer.map(|a| a.len()),
            Some(ANSWER_MOST)
        );
        drop(s);
        let _ = std::fs::remove_dir_all(dir);
    }
}
