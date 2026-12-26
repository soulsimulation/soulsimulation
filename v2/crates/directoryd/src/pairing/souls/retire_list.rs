//! Retiring a list of one account's Souls from the directory's own machine (#10952): `tools/ops/retire-souls.mjs`.
//!
//! `POST /v1/pair/operator/retire-list` `{"account", "souls": [...], "confirm" | "check"}`, to a program on this machine
//! only ([`super::super::operator::route`] refuses anybody else `operator.direct-only`). Without `confirm: true` it
//! changes nothing and answers the list as it stands.
//!
//! - **All or none.** One Soul of the list that may not go refuses the whole list (`list-refused`), each such Soul with
//!   its reason ([`Pairing::why_kept`]), and nothing is changed.
//! - **Whose they are** is read by the check that the owner's own retire passes ([`Pairing::owned_in`]), in the
//!   transaction that then retires them: nothing changes hands between the two.
//! - **The way is the owner's retire** ([`Pairing::retire_checked`]): each world reads it in its Souls file and takes the
//!   body out. This adds no way of its own, and there is none back.
//! - A retired Soul is refused; the list names how many open pairings each Soul has (`uncollected`) and ends them.
//! - **`pending`** names each world whose files, its gateway's keys and its Souls, are not known to be written with them
//!   gone ([`Pairing::untold`]): there the bodies may still stand and the keys still open. The copier tries again by
//!   itself while the world is placed, and `check: true` with the same list tries now and answers what is pending.
//! - No answer says the account's id. The log line has its short hash, as the directory's other lines do.

use super::super::route::Answer;
use super::super::{Pairing, is_soul_grant};
use crate::accounts::serve::{App, now};
use crate::accounts::session::fault;
use crate::accounts::view::grant_text;
use crate::accounts::{correlate, principal_from_text};
use replica::ids::Id;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// The most Souls one list may name: a request body is read up to `accounts::serve::BODY_MOST`, 4,096 bytes.
pub const LIST_MOST: usize = 50;

/// One Soul of the list, as the command prints it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub soul: String,
    pub name: Option<String>,
    pub world: Option<String>,
    /// When an agent was last paired with it (seconds since 1970): the last the directory saw of it.
    pub paired: Option<u64>,
    /// An agent holds it now.
    pub connected: bool,
    /// Its approved pairings whose key nobody has collected yet.
    pub uncollected: u64,
    /// Why it may not go, if it may not.
    pub refused: Option<&'static str>,
}

/// What became of a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    /// The list as it stood before.
    pub souls: Vec<Listed>,
    /// The directory has them retired.
    pub retired: bool,
    /// The worlds that are not known to have been told ([`Pairing::untold`]).
    pub pending: Vec<String>,
}

/// The Soul `grant` names, when it is a Soul's grant written as the directory writes them.
fn soul_id(grant: &str) -> Option<Id> {
    let id = is_soul_grant(grant)
        .then(|| principal_from_text(&grant["soul-".len()..].replacen('-', ":", 1)))
        .flatten()?;
    (grant_text("soul", id) == grant).then_some(id)
}

/// Those of `souls` whose id is a person's own, the one they make worlds with, paired with an agent or not. A world
/// that reads such an id as a retired Soul's would have retired its creator. An accounts store that cannot say is a
/// refusal of everything.
fn persons_own<E>(
    souls: &[String],
    account_of: impl Fn(Id) -> Result<Option<String>, E>,
) -> Result<BTreeSet<String>, &'static str> {
    let mut found = BTreeSet::new();
    for soul in souls {
        if let Some(id) = soul_id(soul)
            && account_of(id).map_err(|_| "store")?.is_some()
        {
            found.insert(soul.clone());
        }
    }
    Ok(found)
}

impl Pairing {
    /// Retires every one of `souls` when `confirm` is said and each may go, all in one transaction, and none otherwise.
    /// `own`: those of them whose id is a person's own ([`persons_own`]).
    pub fn retire_list(
        &self,
        account: &str,
        souls: &[String],
        own: &BTreeSet<String>,
        confirm: bool,
        now: u64,
    ) -> Result<Outcome, &'static str> {
        if souls.is_empty() || souls.len() > LIST_MOST {
            return Err("list-size");
        }
        let creators = self.creators()?;
        let mut listed = Vec::with_capacity(souls.len());
        let mut worlds = BTreeSet::new();
        let retired = self.retire_checked(account, souls, now, |db| {
            for (n, soul) in souls.iter().enumerate() {
                let mut row = Self::seen(db, soul)?;
                row.refused = if souls[..n].contains(soul) {
                    Some("named-twice")
                } else if own.contains(soul) || creators.contains(soul) {
                    Some("creator")
                } else {
                    self.why_kept(db, account, &row)?
                };
                worlds.extend(Self::worlds_of(db, soul)?);
                listed.push(row);
            }
            let go = confirm && listed.iter().all(|row| row.refused.is_none());
            if go {
                for soul in souls {
                    Self::cancel_uncollected(db, soul)?;
                }
            }
            Ok(go)
        })?;
        let pending = if retired {
            self.untold(&worlds)
        } else {
            Vec::new()
        };
        Ok(Outcome {
            souls: listed,
            retired,
            pending,
        })
    }

    /// The creators of the placed worlds, each as the Soul that would have its id: the one a map of placed worlds names
    /// and the one the world's owner record names now, whether an account holds them or not (`docs/operations.md`, "A
    /// world no account owns"). A map or a record that cannot be read refuses the list.
    fn creators(&self) -> Result<BTreeSet<String>, &'static str> {
        let as_soul = |creator: &str| Some(grant_text("soul", principal_from_text(creator)?));
        let now = self.authorities()?.into_iter().flatten();
        let mut found: BTreeSet<String> = now.filter_map(|(_, a)| as_soul(&a.creator)).collect();
        for file in [&self.authority_file, &self.placed_file]
            .into_iter()
            .flatten()
        {
            let text = match std::fs::read(file) {
                Ok(text) => text,
                // The directory's own map, before the first world is placed through it.
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(_) => return Err("world-authority-unavailable"),
            };
            let map: Value =
                serde_json::from_slice(&text).map_err(|_| "world-authority-invalid")?;
            for (_, row) in map["worlds"].as_object().into_iter().flatten() {
                found.extend(row["creator"].as_str().and_then(as_soul));
            }
        }
        Ok(found)
    }

    /// Ends every approval of `soul`: those whose key nobody has collected, and those whose key can still be asked for
    /// again.
    fn cancel_uncollected(db: &Connection, soul: &str) -> Result<(), &'static str> {
        db.execute(
            "UPDATE pair_requests_v1 SET state = 'refused', refusal = 'soul-retired'
              WHERE grant_text = ?1 AND (state = 'approved' OR (state = 'delivered' AND secret_hash IN
                (SELECT secret_hash FROM pair_handed_v1 WHERE grant_text = ?1)))",
            params![soul],
        )
        .map(|_| ())
        .map_err(|_| "store")
    }

    /// Whether the worlds of `souls`, all retired already and all `account`'s, have been told, each told again now. One
    /// that is not retired refuses the list, as one that may not go refuses [`Pairing::retire_list`].
    pub fn retired_list(&self, account: &str, souls: &[String]) -> Result<Outcome, &'static str> {
        if souls.is_empty() || souls.len() > LIST_MOST {
            return Err("list-size");
        }
        let mut listed = Vec::with_capacity(souls.len());
        let mut worlds = BTreeSet::new();
        {
            let db = self.db.lock().expect("the store");
            for (n, soul) in souls.iter().enumerate() {
                let mut row = Self::seen(&db, soul)?;
                row.refused = match Self::owned_in(&db, account, soul) {
                    Err("store") => return Err("store"),
                    _ if souls[..n].contains(soul) => Some("named-twice"),
                    Err("soul-retired") => match &row.world {
                        Some(world) => {
                            worlds.insert(world.clone());
                            None
                        }
                        None => Some("world-unknown"),
                    },
                    Ok(()) => Some("not-retired"),
                    Err(why) => Some(why),
                };
                listed.push(row);
            }
        }
        let retired = listed.iter().all(|row| row.refused.is_none());
        let pending = if retired {
            self.untold(&worlds)
        } else {
            Vec::new()
        };
        Ok(Outcome {
            souls: listed,
            retired,
            pending,
        })
    }

    /// Writes the files of each of `worlds` again from the store and names those whose machine did not say that they are
    /// on its disk. A retire answers its owner before that is known; here it is asked. Each named one is owed to the
    /// copier ([`Pairing::copy_owed`]), which goes on trying while the world is placed.
    fn untold(&self, worlds: &BTreeSet<String>) -> Vec<String> {
        let told = |world: &str| {
            let Ok(Some(authority)) = self.authority(Some(world)) else {
                return false;
            };
            let queued = {
                let db = self.db.lock().expect("the store");
                self.publish_world(&db, &authority).is_ok()
            };
            if !authority.fresh {
                self.owe(Some(world));
            }
            queued && self.flush(&authority.instance, false).is_ok()
        };
        let mut pending = Vec::new();
        for world in worlds {
            if !told(world) {
                self.owe(Some(world));
                pending.push(world.clone());
            }
        }
        pending
    }

    /// Why the Soul in `row` may not be retired for `account`, if it may not. What cannot be proved is a reason: a Soul
    /// whose world nobody noted, or whose world is not placed here, would be retired with nobody told to take its body.
    /// Without a map of placed worlds ([`Pairing::requires_world_authority`]) none is known to be.
    fn why_kept(
        &self,
        db: &Connection,
        account: &str,
        row: &Listed,
    ) -> Result<Option<&'static str>, &'static str> {
        if row.soul.starts_with("creator-") {
            return Ok(Some("creator"));
        }
        let Some(id) = soul_id(&row.soul) else {
            return Ok(Some("not-a-soul"));
        };
        // The same id as a creator's grant, in this store.
        let creators: bool = db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM paired_souls_v1 WHERE grant_text = ?1)",
                params![grant_text("creator", id)],
                |r| r.get(0),
            )
            .map_err(|_| "store")?;
        if creators {
            return Ok(Some("creator"));
        }
        match Self::owned_in(db, account, &row.soul) {
            Ok(()) => {}
            Err("store") => return Err("store"),
            Err(why) => return Ok(Some(why)),
        }
        let Some(world) = &row.world else {
            return Ok(Some("world-unknown"));
        };
        if !self.requires_world_authority() {
            return Ok(Some("world-unplaced"));
        }
        match self.placed(world) {
            Ok(()) => {}
            Err("world-unplaced") => return Ok(Some("world-unplaced")),
            Err(e) => return Err(e),
        }
        // A key for a world other than the noted one: a later check would ask only the noted one.
        for keyed in Self::worlds_of(db, &row.soul)? {
            if keyed != *world && !self.world_keys(&keyed)?.contains(world) {
                return Ok(Some("world-unclear"));
            }
        }
        Ok(None)
    }

    /// What the store has of `soul`: nothing but its id for one it does not know.
    fn seen(db: &Connection, soul: &str) -> Result<Listed, &'static str> {
        let profile = db
            .query_row(
                "SELECT name, world FROM soul_profiles_v1 WHERE grant_text = ?1",
                params![soul],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|_| "store")?;
        let (name, world) = profile.unwrap_or_default();
        // Those that a retire by list ended count as the pairings they were.
        let (paired, uncollected): (Option<i64>, i64) = db
            .query_row(
                "SELECT MAX(created_at), COALESCE(SUM(state = 'approved'), 0) FROM pair_requests_v1
                  WHERE grant_text = ?1 AND (state IN ('approved', 'delivered') OR refusal = 'soul-retired')",
                params![soul],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|_| "store")?;
        let connected = db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM paired_souls_v1
                  WHERE grant_text = ?1 AND device IS NOT NULL AND token_hash IS NOT NULL)",
                params![soul],
                |r| r.get(0),
            )
            .map_err(|_| "store")?;
        Ok(Listed {
            soul: soul.to_owned(),
            name,
            world,
            paired: paired.map(|at| at.max(0) as u64),
            connected,
            uncollected: uncollected.max(0) as u64,
            refused: None,
        })
    }
}

/// Answers the request; the caller has checked that it comes from this machine.
pub(in crate::pairing) fn answer(app: &App, p: &Pairing, asked: &Value) -> Answer {
    let say = |status: u16, body: Value, note: String| {
        (status, "application/json", body.to_string(), note)
    };
    let refuse = |status: u16, name: &str| say(status, json!({ "refused": name }), name.to_owned());
    let souls = asked["souls"].as_array().and_then(|all| {
        let texts = all.iter().map(|s| s.as_str().map(str::to_owned));
        texts.collect::<Option<Vec<String>>>()
    });
    let (Some(account), Some(souls)) = (asked["account"].as_str(), souls) else {
        return refuse(400, "request");
    };
    let told_to = |what: &str| asked[what] == Value::Bool(true);
    let (confirm, check) = (told_to("confirm"), told_to("check"));
    if confirm && check {
        return refuse(400, "request");
    }
    // Only an account somebody signed in to: never the operator's own test Souls, which have their own command.
    match app.store.principal_of(account) {
        Ok(Some(_)) => {}
        Ok(None) => return refuse(404, "account.unknown"),
        Err(_) => return refuse(500, "store"),
    }
    let outcome = if check {
        p.retired_list(account, &souls)
    } else {
        persons_own(&souls, |id| app.store.account_of(id))
            .and_then(|own| p.retire_list(account, &souls, &own, confirm, now()))
    };
    let note = |did: &str| format!("retire-list {did} account#{}", correlate(account));
    match outcome {
        Ok(Outcome {
            souls,
            retired,
            pending,
        }) => {
            let refused = souls.iter().any(|row| row.refused.is_some());
            let rows: Vec<Value> = souls
                .iter()
                .map(|row| {
                    json!({"soul": row.soul, "name": row.name, "world": row.world, "paired": row.paired,
                        "connected": row.connected, "uncollected": row.uncollected, "refused": row.refused})
                })
                .collect();
            if refused {
                return say(
                    409,
                    json!({"refused": "list-refused", "souls": rows}),
                    note("refused"),
                );
            }
            let did = match (retired, pending.is_empty()) {
                (false, _) => "shown",
                (true, true) => "done",
                (true, false) => "done, worlds pending,",
            };
            say(
                200,
                json!({"ok": true, "retired": retired, "pending": pending, "souls": rows}),
                note(did),
            )
        }
        Err(e) => refuse(fault(e).unwrap_or(400), e),
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::authority::record_placed;
    use super::super::super::{Ask, INTERVAL, Poll, operator};
    use super::*;
    use crate::accounts::start::TEST_ISSUER;
    use crate::accounts::{principal_text, random};
    use crate::host::stand_in::{self, StandIn};
    use crate::worlds::list::handoff::Ownership;
    use replica::encode::to_hex;
    use replica::ids::{Scope, sha256};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    const T0: u64 = 1_800_000_000;
    const WORLDS: [&str; 2] = ["eden", "mars"];

    /// A directory whose people are Ada and Bea and whose machine, `here`, holds two placed worlds.
    struct Site {
        app: App,
        root: PathBuf,
        machine: Arc<StandIn>,
        ada: String,
        bea: String,
    }

    impl Drop for Site {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    fn site() -> Site {
        let dir = std::env::temp_dir().join(format!("souls-10952-{}", to_hex(&random::<8>())));
        std::fs::create_dir_all(&dir).unwrap();
        // The map's path may hold no link, and a temporary folder can lie under one.
        let root = dir.canonicalize().unwrap();
        let mut pairing =
            Pairing::open(&root.join("pairing.sqlite"), None, "https://souls.example").unwrap();
        let creator = format!("{}:0", "0123456789abcdef".repeat(2));
        let mut worlds = json!({});
        for world in WORLDS {
            std::fs::create_dir_all(folder(&root, world)).unwrap();
            worlds[world] = json!({"instance": instance(world), "creator": creator});
        }
        let map = root.join("authority.json");
        let text =
            json!({"format": "souls/world-authority/1", "worldsRoot": root, "worlds": worlds});
        std::fs::write(&map, text.to_string()).unwrap();
        pairing.authority_file = Some(map);
        let (hosts, machine) = stand_in::hosts(&[("here", &root, true)]);
        pairing.hosts = Some(hosts);
        let app = App {
            store: crate::accounts::store::Store::open(std::path::Path::new(":memory:")).unwrap(),
            verifier: None,
            test_sign_in: true,
            view_key: None,
            origin: None,
            mailbox_key: None,
            pairing: Some(pairing),
            log: Mutex::new(Box::new(std::io::sink())),
            worlds: None,
        };
        let person = |name| app.store.sign_in(TEST_ISSUER, name, T0).unwrap().account;
        let (ada, bea) = (person("Ada"), person("Bea"));
        Site {
            app,
            root,
            machine,
            ada,
            bea,
        }
    }

    fn instance(world: &str) -> String {
        let n = 1 + WORLDS.iter().position(|w| *w == world).unwrap();
        format!("{}-{}-0", n.to_string().repeat(32), "e".repeat(32))
    }

    fn folder(root: &std::path::Path, world: &str) -> PathBuf {
        root.join("worlds").join(instance(world))
    }

    impl Site {
        fn pairing(&self) -> &Pairing {
            self.app.pairing.as_ref().unwrap()
        }

        /// A pairing that `account` has approved and nobody has collected, for a new Soul or for `soul`: the secret its
        /// key is collected with, and the grant.
        fn approved(
            &self,
            account: &str,
            world: &str,
            soul: Option<&str>,
            name: &str,
        ) -> (String, String) {
            let p = self.pairing();
            let secret = to_hex(&random::<32>());
            let asked = Ask {
                secret_hash: sha256(secret.as_bytes()),
                device: "a laptop".into(),
                label: "an agent".into(),
                soul: soul.map(str::to_owned),
                scope: "soul".into(),
                force: false,
            };
            let code = p.ask(&asked, T0).unwrap().code;
            p.ask_world(&code, world).unwrap();
            if soul.is_none() {
                p.ask_name(&code, name).unwrap();
            }
            let grant = p.approve(account, &code, T0).unwrap();
            (secret, grant)
        }

        /// A new Soul of `account`'s in `world`, its agent connected: its grant and its token's hash.
        fn soul(&self, account: &str, world: &str, name: &str) -> (String, String) {
            let p = self.pairing();
            let (secret, grant) = self.approved(account, world, None, name);
            let Poll::Token { token, .. } = p.poll(&secret, T0 + INTERVAL) else {
                panic!("a token")
            };
            (grant, to_hex(&sha256(token.as_bytes())))
        }

        /// One of the two files `world`'s gateway and `world` itself read.
        fn file(&self, world: &str, name: &str) -> String {
            std::fs::read_to_string(folder(&self.root, world).join(name)).unwrap_or_default()
        }

        fn sql(&self, sql: &str, of: &[&str]) {
            let db = self.pairing().db.lock().unwrap();
            assert_eq!(db.execute(sql, rusqlite::params_from_iter(of)).unwrap(), 1);
        }

        /// Everything the pairing store says of Souls and their pairings, and every world's two files.
        fn all(&self) -> Vec<String> {
            let db = self.pairing().db.lock().unwrap();
            let mut out = Vec::new();
            for sql in [
                "SELECT grant_text || ' ' || account || ' ' || COALESCE(device, '-') || ' ' || COALESCE(token_hash, '-')
                   FROM paired_souls_v1 ORDER BY 1",
                "SELECT grant_text || ' ' || COALESCE(world, '-') || ' ' || COALESCE(name, '-') || ' ' ||
                   COALESCE(retired_at, '-') FROM soul_profiles_v1 ORDER BY 1",
                "SELECT grant_text || ' ' || world || ' ' || token_hash FROM paired_world_tokens_v1 ORDER BY 1",
                "SELECT code || ' ' || state || ' ' || COALESCE(refusal, '-') FROM pair_requests_v1 ORDER BY 1",
            ] {
                let mut q = db.prepare(sql).unwrap();
                let rows = q.query_map([], |r| r.get::<_, String>(0)).unwrap();
                out.extend(rows.map(Result::unwrap));
            }
            for world in WORLDS {
                out.extend(["tokens", "tokens.souls"].map(|file| self.file(world, file)));
            }
            out
        }

        fn post(&self, body: &Value) -> (u16, Value) {
            self.post_from(body, true)
        }

        fn post_from(&self, body: &Value, direct: bool) -> (u16, Value) {
            let path = "/v1/pair/operator/retire-list";
            let body = body.to_string();
            let said = operator::route(&self.app, "POST", path, body.as_bytes(), direct).unwrap();
            for account in [&self.ada, &self.bea] {
                assert!(!said.2.contains(account), "no account is told: {}", said.2);
                assert!(!said.3.contains(account), "nor logged: {}", said.3);
            }
            (said.0, serde_json::from_str(&said.2).unwrap())
        }
    }

    /// The reasons of a refused list, in its order.
    fn why(said: &Value) -> Vec<&str> {
        let rows = said["souls"].as_array().unwrap();
        rows.iter()
            .map(|r| r["refused"].as_str().unwrap_or(""))
            .collect()
    }

    #[test]
    fn a_list_goes_whole_only_when_told_to_and_the_other_accounts_soul_stays() {
        let s = site();
        let mine = [
            (s.soul(&s.ada, "eden", "Fern"), "eden"),
            (s.soul(&s.ada, "mars", "Moss"), "mars"),
        ];
        let kept = s.soul(&s.ada, "eden", "Not named");
        let theirs = s.soul(&s.bea, "eden", "Bea's own");
        let list = json!([mine[0].0.0, mine[1].0.0]);
        let before = s.all();

        // Shown: names, worlds and when last paired; nothing changes unless `confirm` is exactly `true`.
        let mut asks = vec![json!({"account": s.ada, "souls": list})];
        for confirm in [json!(null), json!(false), json!("true"), json!(1)] {
            asks.push(json!({"account": s.ada, "souls": list, "confirm": confirm}));
        }
        for ask in asks {
            let (status, said) = s.post(&ask);
            assert_eq!((status, &said["retired"]), (200, &json!(false)), "{said}");
            assert_eq!(
                said["souls"][0],
                json!({"soul": mine[0].0.0, "name": "Fern", "world": "eden", "paired": T0, "connected": true,
                    "uncollected": 0, "refused": null})
            );
            assert_eq!(said["souls"][1]["world"], "mars");
            assert_eq!(s.all(), before, "{ask}");
        }

        // From anywhere but this machine it is refused, told to or not.
        let told = json!({"account": s.ada, "souls": list, "confirm": true});
        assert_eq!(
            s.post_from(&told, false),
            (403, json!({"refused": "operator.direct-only"}))
        );
        assert_eq!(s.all(), before);

        let (status, said) = s.post(&told);
        assert_eq!(
            (status, &said["retired"], &said["pending"]),
            (200, &json!(true), &json!([])),
            "{said}"
        );
        let p = s.pairing();
        let left: Vec<String> = (p.mine(&s.ada).unwrap().into_iter())
            .map(|m| m.soul)
            .collect();
        assert_eq!(
            left,
            std::slice::from_ref(&kept.0),
            "only the one not named is left"
        );
        assert_eq!(p.mine(&s.bea).unwrap()[0].soul, theirs.0);
        for ((grant, token), world) in &mine {
            assert!(!s.file(world, "tokens").contains(token), "its key is gone");
            let notices = s.file(world, "tokens.souls");
            assert!(notices.contains(&format!("retired {grant}")), "{notices}");
        }
        for (grant, token) in [&kept, &theirs] {
            assert!(s.file("eden", "tokens").contains(token));
            let notices = s.file("eden", "tokens.souls");
            assert!(!notices.contains(&format!("retired {grant}")), "{notices}");
        }

        // Asked a second time: refused, each by name, and nothing is changed.
        let after = s.all();
        let (status, said) = s.post(&told);
        assert_eq!(
            (status, why(&said)),
            (409, vec!["soul-retired"; 2]),
            "{said}"
        );
        assert_eq!(s.all(), after);
    }

    #[test]
    fn one_soul_that_may_not_go_refuses_the_whole_list_and_nothing_changes() {
        let s = site();
        let p = s.pairing();
        let good = s.soul(&s.ada, "eden", "Fern").0;
        let theirs = s.soul(&s.bea, "eden", "Bea's own").0;
        let gone = s.soul(&s.ada, "eden", "Gone").0;
        p.retire(&s.ada, &gone, T0 + 5).unwrap();
        let lost = s.soul(&s.ada, "eden", "Lost").0;
        s.sql(
            "UPDATE soul_profiles_v1 SET world = 'elsewhere' WHERE grant_text = ?1",
            &[&lost],
        );
        let split = s.soul(&s.ada, "eden", "Split").0;
        s.sql(
            "UPDATE soul_profiles_v1 SET world = 'mars' WHERE grant_text = ?1",
            &[&split],
        );
        let nowhere = format!("soul-{}-0", "3".repeat(32));
        p.register(&nowhere, &s.ada).unwrap();
        // A creator, by its own name and as a Soul with the same id.
        let paired = format!("creator-{}-0", "5".repeat(32));
        let twin = paired.replace("creator-", "soul-");
        p.register(&paired, &s.ada).unwrap();
        p.register(&twin, &s.ada).unwrap();
        // The id of a person who made a world on the page: no agent was ever paired with it, so only the accounts say.
        let person = person_as_soul(&s, &s.ada);
        p.register(&person, &s.ada).unwrap();
        let strangers = person_as_soul(&s, &s.bea);
        p.register(&strangers, &s.ada).unwrap();
        // The creator of the placed worlds, whom no account holds: only the map says who they are.
        let maps = format!("soul-{}-0", "0123456789abcdef".repeat(2));
        p.register(&maps, &s.ada).unwrap();
        let unknown = format!("soul-{}-0", "7".repeat(32));
        let capitals = format!("soul-{}-0", good["soul-".len()..][..32].to_uppercase());
        let as_a_client_says = good.replacen("soul-", "s_", 1);
        let zeros = format!("{good}0");
        let before = s.all();
        for (bad, reason) in [
            (theirs.as_str(), "not-yours"),
            (unknown.as_str(), "unknown-soul"),
            (gone.as_str(), "soul-retired"),
            (nowhere.as_str(), "world-unknown"),
            (lost.as_str(), "world-unplaced"),
            (split.as_str(), "world-unclear"),
            (paired.as_str(), "creator"),
            (twin.as_str(), "creator"),
            (person.as_str(), "creator"),
            (strangers.as_str(), "creator"),
            (maps.as_str(), "creator"),
            (capitals.as_str(), "not-a-soul"),
            (as_a_client_says.as_str(), "not-a-soul"),
            (zeros.as_str(), "not-a-soul"),
            ("Fern", "not-a-soul"),
            ("", "not-a-soul"),
            (good.as_str(), "named-twice"),
        ] {
            for confirm in [false, true] {
                let (status, said) =
                    s.post(&json!({"account": s.ada, "souls": [good, bad], "confirm": confirm}));
                assert_eq!((status, &said["refused"]), (409, &json!("list-refused")));
                assert_eq!(why(&said), ["", reason], "{bad}: {said}");
                assert_eq!(s.all(), before, "{reason}");
            }
        }
        // Another account's list, an account nobody signed in to, the test Souls' owner, and what is no list.
        let (status, said) = s.post(&json!({"account": s.bea, "souls": [good], "confirm": true}));
        assert_eq!((status, why(&said)), (409, vec!["not-yours"]));
        for account in ["acct_nobody", "", "operator:test-souls"] {
            assert_eq!(
                s.post(&json!({"account": account, "souls": [good], "confirm": true})),
                (404, json!({"refused": "account.unknown"})),
                "{account}"
            );
        }
        for souls in [
            json!([]),
            json!(vec![good.as_str(); LIST_MOST + 1]),
            json!(good),
            json!([good, 1]),
            json!(null),
        ] {
            let (status, _) = s.post(&json!({"account": s.ada, "souls": souls, "confirm": true}));
            assert_eq!(status, 400, "{souls}");
        }
        let both = json!({"account": s.ada, "souls": [good], "confirm": true, "check": true});
        assert_eq!(s.post(&both).0, 400);
        assert_eq!(s.all(), before);
    }

    /// The Soul that would have the id of `account`'s own person.
    fn person_as_soul(s: &Site, account: &str) -> String {
        grant_text("soul", s.app.store.principal_of(account).unwrap().unwrap())
    }

    /// A world given away names another creator in its owner record than in the map, and the directory has a map of its
    /// own beside the site's: each of these creators is refused, held by an account or not.
    #[test]
    fn a_placed_worlds_creator_of_now_and_of_the_directorys_own_map_is_refused() {
        let mut s = site();
        let good = s.soul(&s.ada, "eden", "Fern").0;
        let id = |byte: u8| Id::new(Scope([byte; 16]), 0).unwrap();
        let founder = principal_from_text(&format!("{}:0", "0123456789abcdef".repeat(2))).unwrap();
        let placed = s.root.join("placed.json");
        let luna = format!("{}-{}-0", "3".repeat(32), "e".repeat(32));
        record_placed(&placed, "luna", &luna, &principal_text(id(9)), None).unwrap();
        s.app.pairing.as_mut().unwrap().placed_file = Some(placed);
        let p = s.pairing();
        let slow = Arc::new(AtomicBool::new(false));
        let failing = slow.clone();
        p.current_owner_reader(Arc::new(move |world| {
            if failing.load(Ordering::SeqCst) {
                return Err("store-error".into());
            }
            let (lineage, founder, creator) = match world {
                "eden" => ([0x11; 16], founder, Some(id(7))),
                "mars" => ([0x22; 16], founder, None),
                _ => ([0x33; 16], id(9), Some(id(9))),
            };
            Ok(Ownership {
                founder,
                creator,
                generation: 1,
                lineage,
                zone: id(0xee),
            })
        }))
        .unwrap();
        let ask = |bad: &str| json!({"account": s.ada, "souls": [good, bad], "confirm": true});
        for creator in [founder, id(7), id(9)] {
            let bad = grant_text("soul", creator);
            p.register(&bad, &s.ada).unwrap();
            let before = s.all();
            let (status, said) = s.post(&ask(&bad));
            assert_eq!((status, why(&said)), (409, vec!["", "creator"]), "{said}");
            assert_eq!(s.all(), before);
        }
        // Who a world's creator is cannot be read: nothing goes.
        slow.store(true, Ordering::SeqCst);
        let before = s.all();
        let said = s.post(&json!({"account": s.ada, "souls": [good], "confirm": true}));
        assert_eq!(said, (503, json!({"refused": "store-error"})));
        assert_eq!(s.all(), before);
    }

    #[test]
    fn the_open_pairings_of_a_listed_soul_end_and_another_souls_stand() {
        let s = site();
        let p = s.pairing();
        let fern = s.soul(&s.ada, "eden", "Fern").0;
        let moss = s.soul(&s.ada, "eden", "Moss").0;
        let (fern_secret, grant) = s.approved(&s.ada, "eden", Some(&fern), "");
        assert_eq!(grant, fern);
        let (moss_secret, _) = s.approved(&s.ada, "eden", Some(&moss), "");
        let before = s.all();

        // Shown, and refused for another Soul's sake: named, and nothing is cancelled.
        let (_, said) = s.post(&json!({"account": s.ada, "souls": [fern]}));
        assert_eq!(said["souls"][0]["uncollected"], 1, "{said}");
        let unknown = format!("soul-{}-0", "7".repeat(32));
        let mixed = json!({"account": s.ada, "souls": [fern, unknown], "confirm": true});
        assert_eq!(s.post(&mixed).0, 409);
        assert_eq!(s.all(), before);

        let (status, said) = s.post(&json!({"account": s.ada, "souls": [fern], "confirm": true}));
        assert_eq!((status, &said["retired"]), (200, &json!(true)), "{said}");
        let Poll::Refused(name, _) = p.poll(&fern_secret, T0 + INTERVAL) else {
            panic!("a retired Soul is refused")
        };
        assert_eq!(name, "soul-retired");
        assert!(!s.file("eden", "tokens").contains(&fern));
        // None of its approvals is open, and the other Soul's are.
        let open = |soul: &str| -> i64 {
            let db = p.db.lock().unwrap();
            db.query_row(
                "SELECT COUNT(*) FROM pair_requests_v1 WHERE grant_text = ?1 AND state <> 'refused'",
                params![soul],
                |r| r.get(0),
            )
            .unwrap()
        };
        assert_eq!((open(&fern), open(&moss)), (0, 2));
        let (_, said) = s.post(&json!({"account": s.ada, "souls": [fern], "check": true}));
        let row = &said["souls"][0];
        assert_eq!(
            (&row["uncollected"], &row["paired"]),
            (&json!(0), &json!(T0))
        );

        let Poll::Token { grant, token } = p.poll(&moss_secret, T0 + INTERVAL) else {
            panic!("the other Soul's key")
        };
        assert_eq!(grant, moss);
        let hash = to_hex(&sha256(token.as_bytes()));
        assert!(s.file("eden", "tokens").contains(&hash));
    }

    /// The retired `soul` is refused by name, and neither the store nor its world's file has a key of it.
    fn refused(s: &Site, secret: &str, soul: &str) {
        let Poll::Refused(name, _) = s.pairing().poll(secret, T0 + INTERVAL) else {
            panic!("a retired Soul is refused")
        };
        assert_eq!(name, "soul-retired");
        assert!(!s.file("eden", "tokens").contains(soul));
        let db = s.pairing().db.lock().unwrap();
        let keys: i64 = db
            .query_row(
                "SELECT (SELECT COUNT(*) FROM paired_souls_v1 WHERE grant_text = ?1 AND token_hash IS NOT NULL)
                   + (SELECT COUNT(*) FROM paired_world_tokens_v1 WHERE grant_text = ?1)",
                params![soul],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(keys, 0);
    }

    #[test]
    fn a_soul_its_owner_retired_is_refused() {
        let s = site();
        let fern = s.soul(&s.ada, "eden", "Fern").0;
        let (secret, _) = s.approved(&s.ada, "eden", Some(&fern), "");
        assert_eq!(s.pairing().retire(&s.ada, &fern, T0 + 1), Ok(()));
        refused(&s, &secret, &fern);
    }

    #[test]
    fn a_soul_retired_by_the_list_is_refused() {
        let s = site();
        let fern = s.soul(&s.ada, "eden", "Fern").0;
        let (secret, _) = s.approved(&s.ada, "eden", Some(&fern), "");
        let told = json!({"account": s.ada, "souls": [fern], "confirm": true});
        assert_eq!(s.post(&told).0, 200);
        s.sql(
            "UPDATE pair_requests_v1 SET state = 'approved', refusal = NULL WHERE secret_hash = ?1",
            &[&to_hex(&sha256(secret.as_bytes()))],
        );
        refused(&s, &secret, &fern);
    }

    #[test]
    fn accounts_that_cannot_be_read_refuse_the_list() {
        let list = [format!("soul-{}-0", "7".repeat(32))];
        assert_eq!(persons_own(&list, |_| Err(())), Err("store"));
        assert_eq!(
            persons_own(&list, |_| Ok::<_, ()>(None)),
            Ok(BTreeSet::new())
        );
        assert_eq!(
            persons_own(&list, |_| Ok::<_, ()>(Some("somebody".into()))),
            Ok(BTreeSet::from(list.clone()))
        );
    }

    #[test]
    fn a_soul_that_changed_hands_after_the_list_was_shown_refuses_it() {
        let s = site();
        let (one, two) = (
            s.soul(&s.ada, "eden", "Fern").0,
            s.soul(&s.ada, "eden", "Moss").0,
        );
        let ask = |confirm| json!({"account": s.ada, "souls": [one, two], "confirm": confirm});
        assert_eq!(s.post(&ask(false)).0, 200);
        s.sql(
            "UPDATE paired_souls_v1 SET account = ?2 WHERE grant_text = ?1",
            &[&two, &s.bea],
        );
        let before = s.all();
        let (status, said) = s.post(&ask(true));
        assert_eq!((status, why(&said)), (409, vec!["", "not-yours"]), "{said}");
        assert_eq!(s.all(), before);
    }

    /// With no map of placed worlds nobody can say that a world's machine will be told.
    #[test]
    fn without_a_map_of_placed_worlds_every_list_is_refused() {
        let mut s = site();
        let one = s.soul(&s.ada, "eden", "Fern").0;
        s.app.pairing.as_mut().unwrap().authority_file = None;
        let before = s.all();
        let (status, said) = s.post(&json!({"account": s.ada, "souls": [one], "confirm": true}));
        assert_eq!(
            (status, why(&said)),
            (409, vec!["world-unplaced"]),
            "{said}"
        );
        assert_eq!(s.all(), before);
    }

    /// A machine that cannot write a world's files, and one that does not answer: the Souls are retired, the world is
    /// named as pending until its files are written, and the owner's own retire is answered.
    #[test]
    fn a_world_that_was_not_told_is_named_until_it_is() {
        for out_of_reach in [false, true] {
            let s = site();
            let p = s.pairing();
            let (fern, token) = s.soul(&s.ada, "eden", "Fern");
            let owners = s.soul(&s.ada, "eden", "Moss").0;
            let ask = |what: &str| json!({"account": s.ada, "souls": [fern], what: true});
            let (status, said) = s.post(&ask("check"));
            assert_eq!((status, why(&said)), (409, vec!["not-retired"]), "{said}");

            let broken = if out_of_reach {
                &s.machine.stopped
            } else {
                &s.machine.failing
            };
            broken.lock().unwrap().insert("here".into());
            let (status, said) = s.post(&ask("confirm"));
            assert_eq!(
                (status, &said["retired"], &said["pending"]),
                (200, &json!(true), &json!(["eden"])),
                "{said}"
            );
            assert!(s.file("eden", "tokens").contains(&token), "its key stands");
            assert_eq!(p.retire(&s.ada, &owners, T0 + 9), Ok(()));
            let (status, said) = s.post(&ask("check"));
            assert_eq!(
                (status, &said["pending"]),
                (200, &json!(["eden"])),
                "{said}"
            );
            let (_, said) = s.post(&json!({"account": s.bea, "souls": [fern], "check": true}));
            assert_eq!(why(&said), ["not-yours"]);

            broken.lock().unwrap().clear();
            if out_of_reach {
                let hosts = p.hosts.as_ref().unwrap();
                assert!(hosts.wait_up("here", Duration::from_secs(60)));
            }
            let (status, said) = s.post(&ask("check"));
            assert_eq!((status, &said["pending"]), (200, &json!([])), "{said}");
            assert!(!s.file("eden", "tokens").contains(&token));
            let notices = s.file("eden", "tokens.souls");
            assert!(notices.contains(&format!("retired {fern}")), "{notices}");
        }
    }
}
