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
//! **What the running directory answers** ([`route`]), only to a program on its own machine or, for the first, a listed
//! machine's gateway; anybody else is refused `operator.direct-only`:
//!
//! - `POST /v1/account/operator`: `{"principal", "role"}` of a signed-in operator, or `not-an-operator` (403). Asked
//!   with the person's session, with a computer's operator connection ([`crate::pairing`], `login --operator`), or, to ask
//!   again while a token lives, with `{"principal"}`. `role` is the number of the giving: a role taken and given again is
//!   another, and what was made under the first is not revived by it.
//! - `POST /v1/account/operator/find` `{"account"}`: `{"principal"}`, for the command alone.

use super::serve::{App, now};
use super::session::fault;
use super::{correlate, principal_from_text, principal_text};
use crate::directory::by_hand;
use crate::directory::store::{R, Store, When, refuse};
use crate::pairing::route::Answer;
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
        // The computer's own connection, good only for the giving it was approved under.
        (None, Some(t)) if t.starts_with("sacct_") => {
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
        (None, _) => match crate::pairing::route::signed_in(app, bearer, &b) {
            Ok(account) => {
                operators(store).map(|all| all.into_iter().find(|o| o.account == account))
            }
            Err(e) => return Some(no(fault(e).unwrap_or(401), e)),
        },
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
directoryd site-operator list [--env-file <file>]...";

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
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = || match it.next() {
            Some(v) => Ok(v.clone()),
            None => refuse("usage", USAGE),
        };
        match a.as_str() {
            "--by" => by = Some(value()?),
            "--directory" => directory = Some(value()?),
            "--env-file" => files.push(value()?),
            s if s.starts_with('-') => return refuse("usage", USAGE),
            s => words.push(s),
        }
    }
    let by = by.filter(|b| !b.trim().is_empty() && !b.chars().any(char::is_control));
    let (store, folder, called) = by_hand::store(&by_hand::settings(&files)?)?;
    let store = &*store;
    let done = match (words.as_slice(), by, directory) {
        (["list"], None, None) => {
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
        (["give", account], Some(by), Some(at)) => {
            let principal = principal_at(&at, account)?;
            give(&store, account, principal, &by, now()).map(|g| match g {
                Some(o) => format!(
                    "{account} is an operator now (role {}), in {called}",
                    o.role
                ),
                None => format!("{account} is an operator already; nothing was changed"),
            })
        }
        (["take", account], Some(by), None) => take(&store, account, &by, now()).map(|t| match t {
            Some(_) => format!("{account} is no operator any more, in {called}"),
            None => format!("{account} is no operator; nothing was changed"),
        }),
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
            head.push_str("x-forwarded-for: 203.0.113.9\r\n");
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

    /// The whole way of the role: only the command changes it, each question follows it at once, and a computer acts
    /// as an operator only by a connection approved as one.
    #[test]
    fn only_the_command_gives_the_role_and_every_answer_follows_it() {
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
        assert_eq!(refused(operator(None, ada.clone())), none);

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

        // Given: her session is an operator's at once, and her principal while a token lives.
        let give = ["give", &account, "--by", "the owner", "--directory", &at];
        assert!(run(&give).unwrap().contains("is an operator now (role 1)"));
        assert!(run(&give).unwrap().contains("already"));
        for (bearer, body) in [(None, ada.clone()), (None, json!({"principal": principal}))] {
            let (status, _, v) = operator(bearer, body);
            assert_eq!(
                (status, &v),
                (200, &json!({"principal": principal, "role": 1}))
            );
        }
        // Another account is none, and a caller from outside is told nothing.
        assert_eq!(refused(operator(None, json!({"test_person": "Bea"}))), none);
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
        assert_eq!(refused(operator(None, ada.clone())), none);
        assert_eq!(
            refused(operator(None, json!({"principal": principal}))),
            none
        );
        assert_eq!(refused(operator(Some(&conn), json!({}))), none);
        run(&give).unwrap();
        assert_eq!(operator(None, ada).2["role"], 3);
        assert_eq!(refused(operator(Some(&conn), json!({}))), none);
        let listed = run(&["list"]).unwrap();
        assert!(listed.starts_with("1 operators in the folder"), "{listed}");
        assert_eq!(listed.matches("\nlog ").count(), 3, "{listed}");
        let _ = std::fs::remove_dir_all(root);
    }
}
