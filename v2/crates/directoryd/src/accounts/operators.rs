//! Operators of the site: accounts that may edit every world of this directory beside each world's creator
//! ([`replica::operator`]).
//!
//! **The role** is an account's, kept in one object of the directory's store ([`KEY`]), with a line for each time it
//! was given or taken in the same object, so neither is written without the other. Each world's engine reads the
//! object itself for each edit of an operator, so a role taken away ends at the next edit, whatever else runs.
//!
//! **Only [`command`] writes it**: `directoryd site-operator give | take | list`, run on the directory's machine with
//! the store's settings. No request over HTTP changes it, and no setting or argument of the running directory names an
//! operator. An object that does not read names nobody.
//!
//! **An operator's connection** ([`crate::pairing`]) is approved by the person on a page that says what it grants, or by an
//! administrator with `directoryd site-operator approve`, one request at a time and only for an account that has the
//! role; `end` ends one. Both are the same command's, open the directory's own files, and leave a line in the same log.
//! No path over HTTP does what they do.
//!
//! **What the running directory answers** ([`route`]), only to a program on its own machine or, for the first, a listed
//! machine's gateway; anybody else is refused `operator.direct-only`:
//!
//! - `POST /v1/account/operator`: `{"principal", "role"}` of an operator, or `not-an-operator` (403). Asked with a
//!   computer's operator connection ([`crate::pairing`], `login --operator`), which was approved as one and which ends
//!   by itself, or, to ask again while a token lives, with `{"principal"}`. A web sign-in is none, whoever's it is.
//!   `role` is the number of the giving: a role taken and given again is another, and what was made under the first is
//!   not revived by it.
//! - `POST /v1/account/operator/find` `{"account"}`: `{"principal"}`, for the command alone.

use super::serve::{App, now};
use super::session::fault;
use super::{correlate, principal_from_text, principal_text};
use crate::directory::by_hand;
use crate::directory::store::{R, Store, When, refuse};
use crate::pairing::{ByHand, route::Answer};
use replica::ids::Id;
use serde_json::{Value, json};

/// The object that names the operators.
pub const KEY: &str = "site-operators";
/// The refusal of an account, or an edit, without the role.
pub const NOT_ONE: &str = "not-an-operator";

/// An account with the role.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operator {
    pub account: String,
    pub principal: Id,
    /// The number of its giving: its line in the log, from 1.
    pub role: u64,
    /// When it was given, seconds since 1970, and by whom, as the one who gave it said.
    pub since: u64,
    pub by: String,
}

/// The object read: its version (empty when there is none), the operators now and the log's lines, oldest first.
struct Kept {
    etag: String,
    operators: Vec<Operator>,
    log: Vec<Value>,
}

fn row(v: &Value) -> Option<Operator> {
    Some(Operator {
        account: v["account"].as_str()?.to_owned(),
        principal: principal_from_text(v["principal"].as_str()?)?,
        role: v["role"].as_u64()?,
        since: v["since"].as_u64()?,
        by: v["by"].as_str()?.to_owned(),
    })
}

fn read<S: Store>(store: &S) -> R<Kept> {
    let Some(o) = store.get(KEY)? else {
        return Ok(Kept {
            etag: String::new(),
            operators: Vec::new(),
            log: Vec::new(),
        });
    };
    let kept = serde_json::from_slice::<Value>(&o.bytes)
        .ok()
        .and_then(|v| {
            let operators = v["operators"].as_array()?.iter().map(row);
            Some(Kept {
                etag: o.etag,
                operators: operators.collect::<Option<_>>()?,
                log: v["log"].as_array()?.clone(),
            })
        });
    kept.map_or_else(|| refuse("operators-unreadable", KEY), Ok)
}

/// Writes the operators and the log with one line more, on condition of the version read.
fn write<S: Store>(store: &S, kept: Kept) -> R<()> {
    let rows: Vec<Value> = kept
        .operators
        .iter()
        .map(|o| {
            json!({"account": o.account, "principal": principal_text(o.principal), "role": o.role,
                "since": o.since, "by": o.by})
        })
        .collect();
    let bytes = json!({"operators": rows, "log": kept.log}).to_string();
    let when = match kept.etag.as_str() {
        "" => When::Absent,
        etag => When::Is(etag),
    };
    store.put(KEY, bytes.as_bytes(), when).map(|_| ())
}

/// The operators now.
pub fn operators<S: Store>(store: &S) -> R<Vec<Operator>> {
    Ok(read(store)?.operators)
}

/// The operator whose principal is `principal`, read from the store now; `None` when nobody with the role has it.
pub fn operator_of<S: Store>(store: &S, principal: Id) -> R<Option<Operator>> {
    let all = operators(store)?;
    Ok(all.into_iter().find(|o| o.principal == principal))
}

fn line(did: &str, o: &Operator, at: u64, by: &str) -> Value {
    json!({"at": at, "did": did, "account": o.account, "principal": principal_text(o.principal), "role": o.role,
        "by": by})
}

/// Gives `account` (its `principal`) the role; `None` when it has it already, and nothing is written.
pub fn give<S: Store>(
    store: &S,
    account: &str,
    principal: Id,
    by: &str,
    at: u64,
) -> R<Option<Operator>> {
    if replica::operator::of_principal(principal).is_none() {
        return refuse("operator.principal", principal_text(principal));
    }
    let mut kept = read(store)?;
    if kept.operators.iter().any(|o| o.account == account) {
        return Ok(None);
    }
    let given = Operator {
        account: account.to_owned(),
        principal,
        role: kept.log.len() as u64 + 1,
        since: at,
        by: by.to_owned(),
    };
    kept.log.push(line("given", &given, at, by));
    kept.operators.push(given.clone());
    write(store, kept)?;
    Ok(Some(given))
}

/// Takes the role from `account`; `None` when it has none, and nothing is written.
pub fn take<S: Store>(store: &S, account: &str, by: &str, at: u64) -> R<Option<Operator>> {
    let mut kept = read(store)?;
    let Some(i) = kept.operators.iter().position(|o| o.account == account) else {
        return Ok(None);
    };
    let taken = kept.operators.remove(i);
    kept.log.push(line("taken", &taken, at, by));
    write(store, kept)?;
    Ok(Some(taken))
}

/// The number of `account`'s giving of the role, now; the refusal when it has none or that cannot be read.
pub(crate) fn role_of(app: &App, account: &str) -> Result<u64, &'static str> {
    let worlds = app.worlds.as_ref().ok_or(NOT_ONE)?;
    let all = operators(worlds.store()).map_err(|e| e.name)?;
    let found = all.iter().find(|o| o.account == account);
    found.map(|o| o.role).ok_or(NOT_ONE)
}

fn answer(status: u16, body: Value, note: &str) -> Answer {
    (status, "application/json", body.to_string(), note.into())
}

fn no(status: u16, name: &str) -> Answer {
    answer(status, json!({"refused": name}), name)
}

/// Whom a request on [`route`]'s path is from: the program on this machine, a listed machine's gateway, or anybody.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Asker {
    Here,
    Gateway,
    Anybody,
}

/// Answers the operators' requests; `None` for any other path.
pub fn route(
    app: &App,
    method: &str,
    path: &str,
    bearer: Option<&str>,
    body: &[u8],
    from: Asker,
) -> Option<Answer> {
    let find = match path {
        "/v1/account/operator" => false,
        "/v1/account/operator/find" => true,
        _ => return None,
    };
    if from == Asker::Anybody || (find && from != Asker::Here) {
        return Some(no(403, "operator.direct-only"));
    }
    if method != "POST" {
        return Some(no(405, "method"));
    }
    let b = serde_json::from_slice::<Value>(body).unwrap_or(Value::Null);
    if find {
        let found = b["account"].as_str().map(|a| app.store.principal_of(a));
        return Some(match found {
            Some(Ok(Some(p))) => answer(200, json!({"principal": principal_text(p)}), "found"),
            Some(Err(_)) => no(500, "store"),
            _ => no(404, "account.unknown"),
        });
    }
    let Some(worlds) = &app.worlds else {
        return Some(no(403, NOT_ONE));
    };
    let store = worlds.store();
    let named = bearer.is_none().then(|| b["principal"].as_str()).flatten();
    let found = match (named, bearer) {
        (Some(p), _) => match principal_from_text(p) {
            Some(p) => operator_of(store, p),
            None => return Some(no(400, "request")),
        },
        // A computer's own connection, good only for the giving it was approved under.
        (None, t) => {
            let login = match &app.pairing {
                Some(p) => p.operator_login(t, now()),
                None => Err("account.unknown"),
            };
            match login {
                Ok((account, role)) => operators(store).map(|all| {
                    let same = |o: &Operator| o.account == account && o.role == role;
                    all.into_iter().find(same)
                }),
                Err(e) => return Some(no(fault(e).unwrap_or(401), e)),
            }
        }
    };
    Some(match found {
        Ok(Some(o)) => answer(
            200,
            json!({"principal": principal_text(o.principal), "role": o.role}),
            &format!("operator account#{}", correlate(&o.account)),
        ),
        Ok(None) => no(403, NOT_ONE),
        Err(e) => no(fault(e.name).unwrap_or(503), e.name),
    })
}

pub const USAGE: &str =
    "directoryd site-operator give <account id> --by <who says so> --directory <address:port> \
[--env-file <file>]...
directoryd site-operator take <account id> --by <who says so> [--env-file <file>]...
directoryd site-operator list [--env-file <file>]...
directoryd site-operator approve <request id> --account <account id> --computer <its name> --by <who says so> \
--pairing <the directory's pairing store> [--env-file <file>]...
directoryd site-operator end <request id> --by <who says so> --pairing <the directory's pairing store> \
[--env-file <file>]...";

/// The refusals of [`command`] after which something was changed all the same: the line without its approval, and the
/// end without its line.
pub const HALF: [&str; 2] = ["recorded-not-approved", "ended-not-recorded"];

/// Approves the operator's request `request` from the computer named `computer` for `account`, which must have the role.
/// The line is written first, on condition of the version the role was read from: a stop in between leaves a line
/// without a connection, never the other way round.
fn approve<S: Store>(
    store: &S,
    pairs: &mut ByHand,
    request: &str,
    (account, computer): (&str, &str),
    by: &str,
    at: u64,
) -> R<String> {
    let mut kept = read(store)?;
    let Some(o) = kept.operators.iter().find(|o| o.account == account) else {
        return refuse(
            NOT_ONE,
            format!("{account}: site-operator list says who is"),
        );
    };
    let role = o.role;
    let mut said = line("connection-approved", o, at, by);
    let what = pairs.waiting(request, computer, at)?;
    said["request"] = json!(request);
    kept.log.push(said);
    write(store, kept)?;
    match pairs.approve(request, account, role, at) {
        Ok(true) => Ok(format!(
            "approved for {account} (role {role}), for {} days: {what}",
            crate::pairing::OPERATOR_DAYS
        )),
        Ok(false) => refuse(HALF[0], "recorded, NOT approved: it was answered meanwhile"),
        Err(e) => refuse(
            HALF[0],
            format!("recorded, NOT approved ({e}): the same command may be run again"),
        ),
    }
}

/// Ends the operator's request `request` or the connection it became, whether its account has the role now or not. The
/// line is written after it: a stop in between leaves an ended connection without a line, never a line that says
/// ended of a living one.
fn end<S: Store>(store: &S, pairs: &mut ByHand, request: &str, by: &str, at: u64) -> R<String> {
    let (account, what) = pairs.end(request)?;
    let said = json!({"at": at, "did": "connection-ended", "account": account, "request": request, "by": by});
    let record = || {
        let mut kept = read(store)?;
        kept.log.push(said.clone());
        write(store, kept)
    };
    // Written over by another command meanwhile: read again.
    let kept = match record() {
        Err(e) if e.name == "precondition-failed" => record(),
        r => r,
    };
    match kept {
        Ok(()) => Ok(what),
        Err(e) => refuse(HALF[1], format!("ended, NOT recorded ({e}): {what}")),
    }
}

/// The principal of `account`, asked of the running directory at `at` (its own machine's address): it alone reads the
/// accounts.
fn principal_at(at: &str, account: &str) -> R<Id> {
    let at: std::net::SocketAddr = at
        .parse()
        .or_else(|_| refuse("usage", "--directory is an address and port"))?;
    if !at.ip().is_loopback() {
        return refuse("usage", "--directory is this machine's own (loopback)");
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(10)))
        .http_status_as_error(false)
        .build()
        .into();
    let asked = json!({ "account": account }).to_string();
    let mut got = agent
        .post(format!("http://{at}/v1/account/operator/find"))
        .send(asked.as_bytes())
        .or_else(|e| refuse("directory-unreachable", e.to_string()))?;
    let v: Value = got
        .body_mut()
        .read_to_string()
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null);
    match v["principal"].as_str().and_then(principal_from_text) {
        Some(p) => Ok(p),
        None if v["refused"] == "account.unknown" => refuse(
            "account.unknown",
            "no account of that id has signed in on this site",
        ),
        None => refuse("directory-refused", v["refused"].to_string()),
    }
}

/// `directoryd site-operator ...` (the module's notes; the runbook's operators.md): what it says, or its refusal, after
/// which nothing is changed.
pub fn command(args: &[String]) -> R<String> {
    let (mut words, mut files) = (Vec::new(), Vec::new());
    let (mut by, mut directory) = (None, None);
    let (mut account, mut computer, mut pairing) = (None, None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = || match it.next() {
            Some(v) => Ok(v.clone()),
            None => refuse("usage", USAGE),
        };
        match a.as_str() {
            "--by" => by = Some(value()?),
            "--directory" => directory = Some(value()?),
            "--account" => account = Some(value()?),
            "--computer" => computer = Some(value()?),
            "--pairing" => pairing = Some(value()?),
            "--env-file" => files.push(value()?),
            s if s.starts_with('-') => return refuse("usage", USAGE),
            s => words.push(s),
        }
    }
    let by = by.filter(|b| !b.trim().is_empty() && !b.chars().any(char::is_control));
    let (store, folder, called) = by_hand::store(&by_hand::settings(&files)?)?;
    let store = &*store;
    let request = (account, computer, pairing);
    let done = match (words.as_slice(), by, directory, request) {
        (["list"], None, None, (None, None, None)) => {
            let kept = read(&store)?;
            let mut said = format!("{} operators in {called}", kept.operators.len());
            for o in &kept.operators {
                said.push_str(&format!(
                    "\noperator {} (role {}, since {}, by {})",
                    o.account, o.role, o.since, o.by
                ));
            }
            for l in &kept.log {
                said.push_str(&format!("\nlog {l}"));
            }
            return Ok(said);
        }
        (["give", account], Some(by), Some(at), (None, None, None)) => {
            let principal = principal_at(&at, account)?;
            give(&store, account, principal, &by, now()).map(|g| match g {
                Some(o) => format!(
                    "{account} is an operator now (role {}), in {called}",
                    o.role
                ),
                None => format!("{account} is an operator already; nothing was changed"),
            })
        }
        (["take", account], Some(by), None, (None, None, None)) => {
            take(&store, account, &by, now()).map(|t| match t {
                Some(_) => format!("{account} is no operator any more, in {called}"),
                None => format!("{account} is no operator; nothing was changed"),
            })
        }
        (["approve", request], Some(by), None, (Some(account), Some(computer), Some(pairing))) => {
            let mut pairs = ByHand::open(&pairing)?;
            approve(
                &store,
                &mut pairs,
                request,
                (&account, &computer),
                &by,
                now(),
            )
        }
        (["end", request], Some(by), None, (None, None, Some(pairing))) => {
            end(&store, &mut ByHand::open(&pairing)?, request, &by, now())
        }
        _ => return refuse("usage", USAGE),
    };
    if let Some(root) = folder {
        by_hand::hand_over(&root, &[KEY.to_owned()])?;
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::directory::store::Memory;
    use replica::ids::Scope;

    fn id(n: u8) -> Id {
        Id::new(Scope([n; 16]), 0).unwrap()
    }

    #[test]
    fn a_role_is_given_and_taken_with_its_line_and_is_another_when_given_again() {
        let s = Memory::default();
        assert_eq!(operator_of(&s, id(1)).unwrap(), None);
        let first = give(&s, "acct_a", id(1), "the site's owner", 100)
            .unwrap()
            .unwrap();
        assert_eq!((first.role, first.since), (1, 100));
        assert_eq!(operator_of(&s, id(1)).unwrap(), Some(first));
        assert_eq!(operator_of(&s, id(2)).unwrap(), None);
        // A second giving changes nothing and writes no line.
        assert_eq!(give(&s, "acct_a", id(1), "somebody", 101).unwrap(), None);
        assert_eq!(read(&s).unwrap().log.len(), 1);
        take(&s, "acct_a", "the site's owner", 200)
            .unwrap()
            .unwrap();
        assert_eq!(operator_of(&s, id(1)).unwrap(), None);
        assert_eq!(take(&s, "acct_a", "somebody", 201).unwrap(), None);
        let again = give(&s, "acct_a", id(1), "the site's owner", 300)
            .unwrap()
            .unwrap();
        assert_eq!(again.role, 3);
        let log = read(&s).unwrap().log;
        let did: Vec<_> = log
            .iter()
            .map(|l| (&l["did"], &l["at"], &l["role"]))
            .collect();
        assert_eq!(
            json!(did),
            json!([["given", 100, 1], ["taken", 200, 1], ["given", 300, 3]])
        );
    }

    #[test]
    fn an_object_that_does_not_read_names_nobody_and_is_not_written_over() {
        for text in ["", "{}", r#"{"operators":[{"account":"acct_a"}],"log":[]}"#] {
            let s = Memory::default();
            s.put(KEY, text.as_bytes(), When::Absent).unwrap();
            for name in [
                operator_of(&s, id(1)).unwrap_err().name,
                give(&s, "acct_a", id(1), "x", 1).unwrap_err().name,
                take(&s, "acct_a", "x", 1).unwrap_err().name,
            ] {
                assert_eq!(name, "operators-unreadable");
            }
            assert_eq!(s.get(KEY).unwrap().unwrap().bytes, text.as_bytes());
        }
    }

    #[test]
    fn a_store_out_of_reach_names_nobody() {
        let s = Memory::default();
        give(&s, "acct_a", id(1), "x", 1).unwrap();
        s.set_reachable(false);
        assert_eq!(
            operator_of(&s, id(1)).unwrap_err().name,
            "store-unreachable"
        );
    }

    #[test]
    fn a_helpers_or_an_operators_own_number_is_given_nothing() {
        let s = Memory::default();
        for n in [replica::operator::HELPERS, replica::operator::OPERATORS] {
            let who = Id::new(Scope([1; 16]), n).unwrap();
            let e = give(&s, "acct_a", who, "x", 1).unwrap_err();
            assert_eq!(e.name, "operator.principal");
        }
        assert_eq!(s.get(KEY).unwrap(), None);
    }

    /// One HTTP request to a served directory: its status and JSON answer.
    fn ask(
        at: &str,
        path: &str,
        bearer: Option<&str>,
        forwarded: bool,
        body: Value,
    ) -> (u16, Value) {
        use std::io::{Read, Write};
        let mut head = bearer.map_or(String::new(), |b| format!("authorization: Bearer {b}\r\n"));
        if forwarded {
            // Each from an address of its own: the limit on requests counts by address, for all tests together.
            static FROM: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);
            let from = FROM.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            head.push_str(&format!("x-forwarded-for: 203.0.113.{from}\r\n"));
        }
        let body = body.to_string();
        let mut s = std::net::TcpStream::connect(at).unwrap();
        write!(
            s,
            "POST {path} HTTP/1.1\r\nhost: {at}\r\n{head}content-length: {}\r\n\r\n{body}",
            body.len()
        )
        .unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        let said = out.split("\r\n\r\n").nth(1).unwrap();
        (
            out[9..12].parse().unwrap(),
            serde_json::from_str(said).unwrap_or_default(),
        )
    }

    /// A directory serving on this machine, with test sign-ins, a pairing store and a folder store of its own.
    struct Served {
        root: std::path::PathBuf,
        store: &'static (dyn Store + Send + Sync),
        at: String,
        env: String,
    }

    fn served() -> Served {
        use crate::directory::{Directory, folder::Folder};
        use crate::worlds::list::Worlds;
        use std::sync::{Arc, Mutex};
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.local")
            .join(format!(
                "operators-{}",
                correlate(&format!("{:?}", super::super::random::<8>()))
            ));
        std::fs::create_dir_all(root.join("store")).unwrap();
        let root = root.canonicalize().unwrap();
        let store: &'static (dyn Store + Send + Sync) =
            Box::leak(Box::new(Folder::new(root.join("store"))));
        let app = Arc::new(App {
            store: crate::accounts::store::Store::open(std::path::Path::new(":memory:")).unwrap(),
            verifier: None,
            test_sign_in: true,
            view_key: None,
            origin: None,
            mailbox_key: None,
            pairing: Some(
                crate::pairing::Pairing::open(&root.join("pairs"), None, "https://example.invalid")
                    .unwrap(),
            ),
            log: Mutex::new(Box::new(std::io::sink())),
            worlds: Some(Worlds::new(
                Directory::new(store, replica::encode::Name::new("m1").unwrap()),
                Default::default(),
                Box::new(|_| Ok(())),
            )),
        });
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = listener.local_addr().unwrap().to_string();
        std::thread::spawn(move || super::super::serve::run(listener, app));
        let env = root.join("env").to_string_lossy().into_owned();
        std::fs::write(
            &env,
            format!("DIRECTORYD_WORLD_STORE={}\n", root.join("store").display()),
        )
        .unwrap();
        Served {
            root,
            store,
            at,
            env,
        }
    }

    /// The whole way of the role: only the command changes it, each question follows it at once, and a computer acts
    /// as an operator only by a connection approved as one.
    #[test]
    fn only_the_command_gives_the_role_and_every_answer_follows_it() {
        let Served {
            root,
            store,
            at,
            env,
        } = served();
        let run = |words: &[&str]| {
            let mut args: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
            args.extend(["--env-file".to_owned(), env.clone()]);
            command(&args)
        };
        let operator = |bearer: Option<&str>, body: Value| {
            let (status, v) = ask(&at, "/v1/account/operator", bearer, false, body);
            (status, v["refused"].as_str().unwrap_or("").to_owned(), v)
        };
        let ada = json!({"test_person": "Ada"});
        let (_, signed) = ask(
            &at,
            "/v1/account/test-sign-in",
            None,
            false,
            json!({"name": "Ada"}),
        );
        let (account, principal) = (
            signed["account"].as_str().unwrap().to_owned(),
            signed["principal"].as_str().unwrap().to_owned(),
        );
        let refused = |(status, name, _): (u16, String, Value)| (status, name);
        let none = (403, NOT_ONE.to_owned());
        let hers = json!({"principal": principal});
        assert_eq!(refused(operator(None, hers.clone())), none);

        // No request gives it, whatever it says.
        for path in ["", "/give", "/find", "/take"] {
            for forwarded in [false, true] {
                let body = json!({"account": account, "principal": principal, "did": "given", "role": 1,
                    "operators": [{"account": account}], "test_person": "Ada"});
                let path = format!("/v1/account/operator{path}");
                ask(&at, &path, None, forwarded, body);
            }
        }
        assert_eq!(store.get(KEY).unwrap(), None);
        // Nor does the command for an account that never signed in, or without a word on who says so.
        for words in [
            &[
                "give",
                "acct_nobody",
                "--by",
                "the owner",
                "--directory",
                &at,
            ][..],
            &["give", &account, "--directory", &at],
            &["give", &account, "--by", "the owner"],
            &[
                "give",
                &account,
                "--by",
                "the owner",
                "--directory",
                "192.0.2.1:80",
            ],
        ] {
            assert!(run(words).is_err(), "{words:?}");
        }
        assert_eq!(store.get(KEY).unwrap(), None);

        // An ordinary connection of this computer, and one asked for as an operator's, before the role.
        let connect = |device: &str, as_operator: bool| {
            let secret = crate::accounts::b64url(&super::super::random::<32>());
            let mut b = json!({"agentLabel": "an agent", "pollSecret": secret,
                "device": {"id": format!("dev_{device:0<32}"), "name": "a computer"},
                "idempotencyKey": crate::accounts::b64url(&super::super::random::<16>())});
            if as_operator {
                b["operator"] = json!(true);
            }
            let (status, v) = ask(&at, "/v1/agent/account/login", None, false, b);
            assert_eq!(status, 200, "{v}");
            assert_eq!(
                v["request"]["operator"].as_bool().unwrap_or(false),
                as_operator
            );
            let id = v["request"]["id"].as_str().unwrap().to_owned();
            (id, secret)
        };
        let approve = |id: &str, who: &str, told: bool| {
            let mut b = json!({"confirm": true, "test_person": who});
            if told {
                b["operator"] = json!(true);
            }
            let path = format!("/v1/account/requests/{id}/approve");
            let (_, v) = ask(&at, &path, None, false, b);
            v["refused"].as_str().unwrap_or("").to_owned()
        };
        let token = |(id, secret): &(String, String)| {
            let b = json!({"requestId": id, "pollSecret": secret});
            let (_, v) = ask(&at, "/v1/agent/account/requests/poll", None, false, b);
            v["token"].as_str().map(str::to_owned)
        };
        let plain = connect("a", false);
        assert_eq!(approve(&plain.0, "Ada", false), "");
        let plain = token(&plain).unwrap();
        let early = connect("a", true);
        assert_eq!(approve(&early.0, "Ada", true), NOT_ONE);

        // Given: her principal is an operator's at once. Her web sign-in is no way to the role, nor is a session.
        let give = ["give", &account, "--by", "the owner", "--directory", &at];
        assert!(run(&give).unwrap().contains("is an operator now (role 1)"));
        assert!(run(&give).unwrap().contains("already"));
        let (status, _, v) = operator(None, hers.clone());
        assert_eq!(
            (status, &v),
            (200, &json!({"principal": principal, "role": 1}))
        );
        for (bearer, body) in [(None, ada.clone()), (Some("a-session"), json!({}))] {
            let unknown = (401, "account.unknown".to_owned());
            assert_eq!(refused(operator(bearer, body)), unknown, "{bearer:?}");
        }
        // A caller from outside is told nothing.
        for path in ["/v1/account/operator", "/v1/account/operator/find"] {
            let (status, v) = ask(&at, path, None, true, ada.clone());
            assert_eq!(
                (status, &v["refused"]),
                (403, &json!("operator.direct-only"))
            );
        }

        // A computer: the ordinary connection never acts as an operator; the other only once a page that showed what
        // it may do approved it, for an account with the role; and it does nothing else.
        assert_eq!(
            refused(operator(Some(&plain), json!({}))),
            (401, "account.not-operator".into())
        );
        let conn = connect("a", true);
        assert_eq!(approve(&conn.0, "Bea", true), NOT_ONE);
        assert_eq!(approve(&conn.0, "Ada", false), "operator-confirm");
        assert_eq!(token(&conn), None);
        assert_eq!(approve(&conn.0, "Ada", true), "");
        let conn = token(&conn).unwrap();
        assert_eq!(operator(Some(&conn), json!({})).2["role"], 1);
        let own = |t: &str| ask(&at, "/v1/agent/account", Some(t), false, json!({}));
        assert_eq!(own(&conn).1["refused"], "account.operator-only");
        assert_eq!(
            own(&plain).0,
            200,
            "the ordinary connection was not replaced"
        );

        // Taken: nobody is one, at once. Given again it is another role: the connection approved before stays without.
        run(&["take", &account, "--by", "the owner"]).unwrap();
        assert_eq!(refused(operator(None, hers.clone())), none);
        assert_eq!(refused(operator(Some(&conn), json!({}))), none);
        run(&give).unwrap();
        assert_eq!(operator(None, hers).2["role"], 3);
        assert_eq!(refused(operator(Some(&conn), json!({}))), none);
        let listed = run(&["list"]).unwrap();
        assert!(
            listed.starts_with("1 operators in the folder"),
            "one operator is listed"
        );
        assert_eq!(
            listed.matches("\nlog ").count(),
            3,
            "three lines of the log"
        );
        let _ = std::fs::remove_dir_all(root);
    }

    /// A made-up site for the administrator's approve and end: Ada has the role, Bea has none.
    struct Site {
        served: Served,
        pairs: String,
        ada: String,
        bea: String,
    }

    impl Site {
        fn new() -> Site {
            let served = served();
            let account = |name: &str| {
                let path = "/v1/account/test-sign-in";
                let (_, v) = ask(&served.at, path, None, false, json!({ "name": name }));
                v["account"].as_str().unwrap().to_owned()
            };
            let (ada, bea) = (account("Ada"), account("Bea"));
            let pairs = served.root.join("pairs").to_string_lossy().into_owned();
            let site = Site {
                served,
                pairs,
                ada,
                bea,
            };
            site.give().unwrap();
            site
        }
        fn run(&self, words: &[&str]) -> R<String> {
            let mut args: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
            args.extend(["--env-file".to_owned(), self.served.env.clone()]);
            command(&args)
        }
        fn give(&self) -> R<String> {
            let at = &self.served.at;
            self.run(&["give", &self.ada, "--by", "the owner", "--directory", at])
        }
        fn approve(&self, request: &str, account: &str, computer: &str) -> R<String> {
            self.run(&[
                "approve",
                request,
                "--account",
                account,
                "--computer",
                computer,
                "--by",
                "the owner",
                "--pairing",
                &self.pairs,
            ])
        }
        fn end(&self, request: &str) -> R<String> {
            self.run(&[
                "end",
                request,
                "--by",
                "the owner",
                "--pairing",
                &self.pairs,
            ])
        }
        /// A computer asks to be connected; the request's id and the secret it polls with.
        fn connect(&self, device: &str, as_operator: bool) -> (String, String) {
            let secret = crate::accounts::b64url(&super::super::random::<32>());
            let b = json!({"agentLabel": "an agent", "pollSecret": secret, "operator": as_operator,
                "device": {"id": format!("dev_{device:0<32}"), "name": format!("computer {device}")},
                "idempotencyKey": crate::accounts::b64url(&super::super::random::<16>())});
            let (_, v) = ask(&self.served.at, "/v1/agent/account/login", None, true, b);
            (v["request"]["id"].as_str().unwrap().to_owned(), secret)
        }
        fn poll(&self, (id, secret): &(String, String)) -> Value {
            let b = json!({"requestId": id, "pollSecret": secret});
            let path = "/v1/agent/account/requests/poll";
            ask(&self.served.at, path, None, true, b).1
        }
        fn page_approves(&self, id: &str, as_operator: bool) {
            let b = json!({"confirm": true, "test_person": "Ada", "operator": as_operator});
            let path = format!("/v1/account/requests/{id}/approve");
            let (status, v) = ask(&self.served.at, &path, None, true, b);
            assert_eq!(status, 200, "{v}");
        }
        /// What the directory answers a program that acts as an operator with this token.
        fn acts(&self, token: &str) -> (u16, Value) {
            let path = "/v1/account/operator";
            ask(&self.served.at, path, Some(token), false, json!({}))
        }
        fn log(&self) -> Vec<Value> {
            read(&self.served.store).unwrap().log
        }
        /// Every request and connection in the pairing store, but when each was last used.
        fn rows(&self) -> Vec<String> {
            let db = rusqlite::Connection::open(&self.pairs).unwrap();
            let mut out = Vec::new();
            for q in [
                "SELECT json_array(id,state,account,grant_id,ended) FROM agent_login_requests_v1 ORDER BY id",
                "SELECT json_array(id,account,device_id,token_hash,ended) FROM agent_logins_v1 ORDER BY id",
                "SELECT json_array(login,role) FROM agent_operator_logins_v1 ORDER BY login",
            ] {
                let mut q = db.prepare(q).unwrap();
                let rows = q.query_map([], |r| r.get::<_, String>(0)).unwrap();
                out.extend(rows.map(Result::unwrap));
            }
            out
        }
    }

    impl Drop for Site {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.served.root);
        }
    }

    #[test]
    fn an_administrator_approves_one_waiting_request_and_the_connection_is_the_pages() {
        let site = Site::new();
        let own = site.connect("a", false);
        site.page_approves(&own.0, false);
        let own_token = site.poll(&own)["token"].as_str().unwrap().to_owned();
        let asked = site.connect("a", true);
        let other = site.connect("b", true);
        assert_eq!(site.poll(&asked)["token"], Value::Null);
        let said = site.approve(&asked.0, &site.ada, "computer a").unwrap();
        assert!(
            said.contains("computer a") && said.contains("an agent"),
            "the answer names the computer and the agent"
        );
        assert!(!said.contains(&asked.1), "no secret is said");
        let last = site.log().pop().unwrap();
        for (k, v) in [
            ("did", json!("connection-approved")),
            ("account", json!(site.ada)),
            ("role", json!(1)),
            ("by", json!("the owner")),
            ("request", json!(asked.0)),
        ] {
            assert_eq!(last[k], v, "{k}");
        }
        // The computer that asked, and it alone, has its token, which acts as an operator under that role.
        let token = site.poll(&asked)["token"].as_str().unwrap().to_owned();
        let (status, v) = site.acts(&token);
        assert_eq!((status, &v["role"]), (200, &json!(1)), "{v}");
        // Nobody else gained anything: the other request waits, the ordinary connection is one still and no more.
        assert_eq!(site.poll(&other)["request"]["status"], "pending");
        let path = "/v1/agent/account";
        assert_eq!(
            ask(&site.served.at, path, Some(&own_token), false, json!({})).0,
            200
        );
        assert_eq!(site.acts(&own_token).1["refused"], "account.not-operator");
        // Used up: a second time is refused, and writes nothing.
        let (log, rows) = (site.log(), site.rows());
        let again = site.approve(&asked.0, &site.ada, "computer a").unwrap_err();
        assert_eq!(again.name, "request-answered");
        assert_eq!((site.log(), site.rows()), (log, rows));
        // The role taken, the connection is nobody's; given again it stays so.
        site.run(&["take", &site.ada, "--by", "the owner"]).unwrap();
        assert_eq!(site.acts(&token).1["refused"], NOT_ONE);
        site.give().unwrap();
        assert_eq!(site.acts(&token).1["refused"], NOT_ONE);
    }

    #[test]
    fn whatever_an_administrator_may_not_approve_is_refused_and_leaves_everything_as_it_was() {
        let site = Site::new();
        let ordinary = site.connect("a", false).0;
        let replaced = site.connect("b", true).0;
        let waits = site.connect("b", true).0;
        let declined = site.connect("c", true).0;
        site.end(&declined).unwrap();
        let on_the_page = site.connect("d", true).0;
        site.page_approves(&on_the_page, true);
        let old = site.connect("e", true).0;
        rusqlite::Connection::open(&site.pairs)
            .unwrap()
            .execute(
                "UPDATE agent_login_requests_v1 SET created = created - 3700 WHERE id = ?1",
                [&old],
            )
            .unwrap();
        let (log, rows) = (site.log(), site.rows());
        let ada = site.ada.as_str();
        for (case, (request, account, computer, name)) in [
            ("aq_unknown", ada, "computer b", "request-unknown"),
            ("", ada, "computer b", "request-unknown"),
            ("%", ada, "computer b", "request-unknown"),
            (&ordinary, ada, "computer a", "request-not-operators"),
            (&replaced, ada, "computer b", "request-answered"),
            (&declined, ada, "computer c", "request-answered"),
            (&on_the_page, ada, "computer d", "request-answered"),
            (&old, ada, "computer e", "request-old"),
            (&waits, ada, "computer a", "another-computer"),
            (&waits, &site.bea, "computer b", NOT_ONE),
            (&waits, "acct_nobody", "computer b", NOT_ONE),
        ]
        .into_iter()
        .enumerate()
        {
            let e = site.approve(request, account, computer).unwrap_err();
            assert_eq!(e.name, name, "case {case}");
            assert_eq!(
                (site.log(), site.rows()),
                (log.clone(), rows.clone()),
                "{name}"
            );
        }
        // The refusal of another computer says which one it is, before anything is approved.
        let e = site.approve(&waits, ada, "computer a").unwrap_err();
        assert!(
            e.detail.contains("\"computer b\"") && e.detail.contains("code "),
            "the refusal names the other computer and its code"
        );
        // Without who says so, for which account or from which computer; more than one; a store that is not there.
        let gone = site.served.root.join("no-such-store");
        let gone = gone.to_str().unwrap();
        let pairs = site.pairs.as_str();
        let all = [
            "--account",
            ada,
            "--computer",
            "computer b",
            "--by",
            "x",
            "--pairing",
            pairs,
        ];
        for left_out in [0, 2, 4, 6] {
            let mut words = vec!["approve", waits.as_str()];
            words.extend(
                all.iter()
                    .enumerate()
                    .filter(|(i, _)| i / 2 != left_out / 2)
                    .map(|(_, w)| w),
            );
            assert_eq!(
                site.run(&words).unwrap_err().name,
                "usage",
                "left out {left_out}"
            );
        }
        let mut two = vec!["approve", waits.as_str(), old.as_str()];
        two.extend(all);
        assert_eq!(site.run(&two).unwrap_err().name, "usage");
        let mut elsewhere = vec!["approve", waits.as_str()];
        elsewhere.extend(&all[..7]);
        elsewhere.push(gone);
        assert_eq!(site.run(&elsewhere).unwrap_err().name, "pairing-store");
        assert!(!std::path::Path::new(gone).exists(), "no store is made");
        // No request over HTTP does it, from this machine or from outside.
        for path in ["/approve", "/end", "/connection", "/connection/approve"] {
            for forwarded in [false, true] {
                let body =
                    json!({"request": waits, "account": ada, "computer": "computer b", "by": "x"});
                let path = format!("/v1/account/operator{path}");
                assert_ne!(
                    ask(&site.served.at, &path, None, forwarded, body).0,
                    200,
                    "{path}"
                );
            }
        }
        assert_eq!((site.log(), site.rows()), (log, rows));
        assert!(
            site.approve(&waits, ada, "computer b").is_ok(),
            "the one that waits still can be"
        );
    }

    #[test]
    fn an_administrator_ends_an_operators_request_or_connection_and_no_other() {
        let site = Site::new();
        let waits = site.connect("a", true);
        assert!(site.end(&waits.0).unwrap().contains("request is refused"));
        assert_eq!(site.poll(&waits)["request"]["ended"], "refused");
        let last = site.log().pop().unwrap();
        assert_eq!(
            (&last["did"], &last["request"]),
            (&json!("connection-ended"), &json!(waits.0))
        );

        let conn = site.connect("a", true);
        site.approve(&conn.0, &site.ada, "computer a").unwrap();
        let token = site.poll(&conn)["token"].as_str().unwrap().to_owned();
        assert_eq!(site.acts(&token).0, 200);
        // Also once the account has no role any more.
        site.run(&["take", &site.ada, "--by", "the owner"]).unwrap();
        assert!(site.end(&conn.0).unwrap().contains("connection is ended"));
        assert_eq!(site.acts(&token).1["refused"], "account.revoked");
        assert_eq!(site.log().pop().unwrap()["account"], json!(site.ada));

        // One that is over keeps its reason, and an ordinary one is not this command's to end.
        site.give().unwrap();
        let first = site.connect("b", true).0;
        site.page_approves(&first, true);
        let second = site.connect("b", true).0;
        site.page_approves(&second, true);
        let own = site.connect("b", false);
        site.page_approves(&own.0, false);
        let (log, rows) = (site.log(), site.rows());
        for (request, name) in [
            (waits.0.as_str(), "connection-over"),
            (&conn.0, "connection-over"),
            (&first, "connection-over"),
            (&own.0, "request-not-operators"),
            ("aq_unknown", "request-unknown"),
        ] {
            assert_eq!(site.end(request).unwrap_err().name, name, "{request}");
            assert_eq!(
                (site.log(), site.rows()),
                (log.clone(), rows.clone()),
                "{name}"
            );
        }
        assert!(rows.iter().any(|r| r.contains("replaced")), "{rows:?}");
    }

    /// The two halves that can fail apart: a store that takes no line stops an approval and is said of an end, and an
    /// approval lost after its line says that the line stands alone.
    #[test]
    fn a_line_and_its_act_that_come_apart_are_said() {
        let site = Site::new();
        let s = Memory::default();
        give(&s, &site.ada, id(1), "the owner", 1).unwrap();
        let mut pairs = ByHand::open(&site.pairs).unwrap();
        let conn = site.connect("a", true).0;
        let who = (site.ada.as_str(), "computer a");
        let rows = site.rows();
        s.set_reachable(false);
        let e = approve(&s, &mut pairs, &conn, who, "x", now()).unwrap_err();
        assert_eq!((e.name, site.rows()), ("store-unreachable", rows.clone()));
        let e = end(&s, &mut pairs, &conn, "x", now()).unwrap_err();
        assert_eq!(e.name, HALF[1], "ended, its line not written");
        assert!(
            e.detail.contains("ended, NOT recorded"),
            "the refusal says which half is done"
        );
        assert_ne!(site.rows(), rows);
        s.set_reachable(true);

        // Approved on the page between the line and the approval: this call made nothing.
        struct Meanwhile<'a>(&'a Memory, &'a dyn Fn());
        impl Store for Meanwhile<'_> {
            fn get(&self, key: &str) -> R<Option<crate::directory::store::Object>> {
                self.0.get(key)
            }
            fn put(&self, key: &str, bytes: &[u8], when: When) -> R<String> {
                let put = self.0.put(key, bytes, when);
                (self.1)();
                put
            }
        }
        let conn = site.connect("a", true).0;
        let page = || site.page_approves(&conn, true);
        let e = approve(&Meanwhile(&s, &page), &mut pairs, &conn, who, "x", now()).unwrap_err();
        assert_eq!(e.name, HALF[0], "its line written, nothing approved");
        assert_eq!(read(&s).unwrap().log.len(), 2);
        let made = site
            .rows()
            .iter()
            .filter(|r| r.starts_with("[\"ag_"))
            .count();
        assert_eq!(made, 2, "the page's one connection and its role");
    }

    /// The directory goes on writing the same file: no approval of either is lost or refused.
    #[test]
    fn the_command_and_the_running_directory_write_the_same_store() {
        let site = Site::new();
        let ours: Vec<_> = (0..8)
            .map(|n| site.connect(&format!("a{n}"), true).0)
            .collect();
        std::thread::scope(|threads| {
            threads.spawn(|| {
                for n in 0..40 {
                    let theirs = site.connect(&format!("b{n}"), true).0;
                    site.page_approves(&theirs, true);
                }
            });
            for (n, request) in ours.iter().enumerate() {
                site.approve(request, &site.ada, &format!("computer a{n}"))
                    .unwrap();
            }
        });
        let made = site
            .rows()
            .iter()
            .filter(|r| r.contains("\"ready\""))
            .count();
        assert_eq!(made, 48);
    }
}
