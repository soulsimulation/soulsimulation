//! An operator of the site at this world's gateway ([`replica::operator`]; the role is the directory's,
//! `directoryd::accounts::operators`): somebody who may edit the site's worlds beside each world's creator.
//!
//! - **The token** is asked for where a creator's page asks for its own (`POST /v2/creator-token`), with `Authorization:
//!   Bearer operator:<a computer's operator connection>`: one that a page approved as an operator's, and that ends by
//!   itself. A web sign-in gets none. The directory says whether that account has the role, and only then is
//!   there a token: for this world, for [`crate::creator::LIFETIME`], in memory only. The answer is a creator token's,
//!   with `"as": "operator"`. Its grant is the operator's own id, never the creator's, so the two sign in beside each
//!   other and share no sequence, no answer and no message. A gateway that knows no operators refuses such a request
//!   `session-refused`: it reads the whole as a session.
//! - **It ends with the role.** While a token lives the directory is asked again each [`AGAIN`], and before each
//!   upload and removal. One that says no ends the operator's tokens and sign-ins here, and so does one that cannot be
//!   asked twice running; the next request says why. (The world reads the role itself for each edit.) A line of the tokens file never makes one
//!   ([`crate::token::Tokens::read`]).
//! - **It only edits.** An operator sends edits, undos, redos and the question which edits are kept, and uploads,
//!   lists and removes the world's files. Anything else is refused [`EDITS_ONLY`]: it drives no body, asks for no helper,
//!   and reads no message or prayer.
//! - **It reads what a stranger reads.** Its copy of the world is a visiting Soul's that is in nobody's audience
//!   ([`asks_as`]): not what a closed container holds, nor a field kept to some.

use std::sync::Arc;
use std::time::Duration;

use axum::http::StatusCode;
use axum::response::Response;
use replica::effects::Actor;
use replica::encode::{Value, decode};
use replica::ids::Id;
use replica::intents::{Intent, Kind};
use replica::operator;

use crate::Gateway;
use crate::creator::{Exchange, LIFETIME, answer, answered, read_principal};
use crate::token::{CreatorMark, Grant, Token, actor_key};

/// What a request for an operator's token has before the connection.
pub const PREFIX: &str = "operator:";
/// How often the directory is asked again while a token lives.
pub const AGAIN: Duration = Duration::from_secs(15);
/// How long after an answer that never came it is asked once more, before the sign-in ends.
const ONCE_MORE: Duration = Duration::from_secs(3);
/// The refusal of an account without the role.
pub const NOT_ONE: &str = "not-an-operator";
/// The refusal of anything of an operator's but an edit.
pub const EDITS_ONLY: &str = "operator.edits-only";

/// A signed-in operator here: the giving of the role it signed in under, its live tokens, and when the last lapses.
pub struct Live {
    role: u64,
    tokens: Vec<[u8; 32]>,
    until: tokio::time::Instant,
    /// The token whose task asks the directory again ([`still`]): one task a sign-in.
    asks: [u8; 32],
}

/// What the directory is asked by.
enum Ask<'a> {
    /// A computer's operator connection.
    Connection(&'a str),
    /// The principal it named before.
    Principal(Id),
}

type Refused = (StatusCode, &'static str);

/// The principal with the role, and the number of its giving, by the directory now.
async fn asked(directory: &str, ask: Ask<'_>) -> Result<(Id, u64), Refused> {
    let refused = (StatusCode::UNAUTHORIZED, "session-refused");
    let (auth, body) = match ask {
        Ask::Principal(p) => (
            String::new(),
            format!(
                "{{\"principal\":\"{}\"}}",
                crate::creator::principal_text(p)
            ),
        ),
        Ask::Connection(c)
            if c.starts_with("sacct_") && c.bytes().all(|b| b.is_ascii_graphic()) =>
        {
            (format!("authorization: Bearer {c}\r\n"), "{}".to_owned())
        }
        Ask::Connection(_) => return Err(refused),
    };
    let unavailable = |name| (StatusCode::SERVICE_UNAVAILABLE, name);
    let (status, body) = answered(directory, "/v1/account/operator", &auth, &body)
        .await
        .map_err(unavailable)?;
    match status {
        200 => read(&body).ok_or(unavailable("directory-refused")),
        401 => Err(refused),
        403 if body.contains("\"not-an-operator\"") => Err((StatusCode::FORBIDDEN, NOT_ONE)),
        _ => Err(unavailable("directory-refused")),
    }
}

/// `{"principal": .., "role": n}`, read as [`read_principal`] reads its own.
fn read(body: &str) -> Option<(Id, u64)> {
    let principal = read_principal(body)?.replace(':', "-");
    let Grant::Actor(Actor::Creator(id)) = Grant::parse(&format!("creator-{principal}"))? else {
        return None;
    };
    let role = body.split_once("\"role\":")?.1;
    let end = role.find(|c: char| !c.is_ascii_digit());
    let role = role.get(..end.unwrap_or(role.len()))?.parse().ok()?;
    Some((id, role))
}

/// A refusal with its words.
fn no((status, name): Refused) -> Response {
    let detail = match name {
        NOT_ONE => "this account is no operator of this site",
        "session-refused" => {
            "this is no operator's connection of this site, or it has ended: connect this computer as an operator again"
        }
        EDITS_ONLY => "an operator edits the world and nothing else",
        _ => {
            "whether this account is an operator could not be asked just now, so nothing was allowed: try again in a \
             few seconds"
        }
    };
    answer(
        status,
        format!("{{\"refused\":\"{name}\",\"detail\":\"{detail}\"}}"),
    )
}

/// The answer to a request for an operator's token, `connection` what followed [`PREFIX`].
pub async fn exchange(gw: &Arc<Gateway>, ex: &Exchange, connection: &str) -> Response {
    let (principal, role) = match asked(&ex.directory, Ask::Connection(connection)).await {
        Ok(found) => found,
        Err(refused) => {
            (gw.log)(&format!("an operator's token was refused: {}", refused.1));
            return no(refused);
        }
    };
    let Some(id) = operator::of_principal(principal) else {
        return no((StatusCode::FORBIDDEN, NOT_ONE));
    };
    let grant = Grant::Actor(Actor::Creator(id));
    let Ok(token) = Token::issue(grant) else {
        return no((StatusCode::SERVICE_UNAVAILABLE, "random-unavailable"));
    };
    let hash = token.hash();
    let first = {
        let mut live = gw.operators.lock().unwrap_or_else(|e| e.into_inner());
        // One given again since is another role: what was signed in under the one before is not carried on.
        let (mut tokens, asks) = match live.remove(&id) {
            Some(l) if l.role == role => (l.tokens, l.asks),
            Some(l) => {
                forget(gw, &l.tokens);
                (Vec::new(), hash)
            }
            None => (Vec::new(), hash),
        };
        tokens.push(hash);
        let until = tokio::time::Instant::now() + LIFETIME;
        live.insert(
            id,
            Live {
                role,
                tokens,
                until,
                asks,
            },
        );
        gw.tokens
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .add_helper(grant, hash);
        asks == hash
    };
    if first {
        let gw = gw.clone();
        tokio::spawn(async move { while still(&gw, id, hash).await {} });
    }
    let lapse = gw.clone();
    tokio::spawn(async move {
        tokio::time::sleep(LIFETIME).await;
        forget(&lapse, &[hash]);
        let mut live = lapse.operators.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(l) = live.get_mut(&id) {
            l.tokens.retain(|t| *t != hash);
        }
    });
    (gw.log)("an operator's token was issued for a connected computer");
    answer(
        StatusCode::OK,
        format!(
            "{{\"token\":\"{}\",\"grant\":\"{}\",\"expires_in\":{},\"as\":\"operator\"}}",
            token.reveal(),
            grant.to_text(),
            LIFETIME.as_secs()
        ),
    )
}

/// Waits [`AGAIN`] and asks the directory again; whether `id` is still signed in as an operator after it, by the
/// sign-in that started with the token `first`.
async fn still(gw: &Gateway, id: Id, first: [u8; 32]) -> bool {
    tokio::time::sleep(AGAIN).await;
    let until = {
        let live = gw.operators.lock().unwrap_or_else(|e| e.into_inner());
        live.get(&id).filter(|l| l.asks == first).map(|l| l.until)
    };
    match until {
        None => false,
        Some(until) if tokio::time::Instant::now() < until => {
            let mut now = confirmed(gw, id).await;
            if matches!(now, Err((StatusCode::SERVICE_UNAVAILABLE, _))) {
                // A directory that is just starting again answers the second time.
                tokio::time::sleep(ONCE_MORE).await;
                now = confirmed(gw, id).await;
            }
            if let Err((_, name)) = now
                && end(gw, id)
            {
                (gw.log)(&format!("an operator's sign-in ended: {name}"));
            }
            now.is_ok()
        }
        Some(_) => {
            end(gw, id);
            false
        }
    }
}

/// Asks the directory whether `id` has its role now; when it does not, its tokens and sign-ins here end.
async fn confirmed(gw: &Gateway, id: Id) -> Result<(), Refused> {
    let role = {
        let live = gw.operators.lock().unwrap_or_else(|e| e.into_inner());
        live.get(&id).map(|l| l.role)
    };
    let found = match (role, operator::principal_of(id), gw.exchange.get()) {
        (Some(role), Some(p), Some(ex)) => match asked(&ex.directory, Ask::Principal(p)).await {
            Ok(now) if now == (p, role) => Ok(()),
            Ok(_) => Err((StatusCode::FORBIDDEN, NOT_ONE)),
            Err(refused) => Err(refused),
        },
        _ => Err((StatusCode::FORBIDDEN, NOT_ONE)),
    };
    if let Err((status, name)) = found
        && status != StatusCode::SERVICE_UNAVAILABLE
        && end(gw, id)
    {
        (gw.log)(&format!("an operator's sign-in ended: {name}"));
    }
    found
}

/// Before an upload, a list or a removal by `actor`: an operator's role is asked for now. Everybody else passes.
pub async fn admits(gw: &Gateway, actor: Actor) -> Result<(), Response> {
    match actor {
        Actor::Creator(id) if operator::is(id) => confirmed(gw, id).await.map_err(no),
        _ => Ok(()),
    }
}

/// Whose doing something was, for the log, with the id.
pub fn whose(actor: Actor) -> String {
    let who = match actor {
        _ if operator::acts(actor) => "an operator of the site",
        Actor::Creator(id) if id.counter() >= operator::HELPERS => "a creator's helper",
        _ => "the creator",
    };
    format!("{who} ({})", Grant::Actor(actor).to_text())
}

fn forget(gw: &Gateway, tokens: &[[u8; 32]]) {
    let mut all = gw.tokens.write().unwrap_or_else(|e| e.into_inner());
    for t in tokens {
        all.revoke(t);
    }
}

/// Ends `id`'s sign-in here; whether there was one.
fn end(gw: &Gateway, id: Id) -> bool {
    let mut live = gw.operators.lock().unwrap_or_else(|e| e.into_inner());
    let Some(l) = live.remove(&id) else {
        return false;
    };
    forget(gw, &l.tokens);
    true
}

/// The authority an operator's socket holds: its role's number under its own id, so one given again is another.
pub fn mark(gw: &Gateway, id: Id) -> Option<CreatorMark> {
    let live = gw.operators.lock().unwrap_or_else(|e| e.into_inner());
    live.get(&id).map(|l| CreatorMark {
        generation: l.role,
        owner: Some(id),
    })
}

/// Whether `actor` may send `intent`: an operator only edits.
pub fn may_send(actor: Actor, intent: &Intent) -> bool {
    !operator::acts(actor) || (matches!(intent.kind(), Ok(Kind::Edit)) && intent.body.is_none())
}

/// Whom the world answers a sync request of the grant `key` as ([`crate::token::actor_key`]): itself; an operator as a
/// Soul of its id, which nobody's audience holds, so its copy has what any visitor's has.
pub fn asks_as(key: &[u8]) -> Vec<u8> {
    let id = match decode(key).map(|d| d.value) {
        Ok(Value::Map(m)) if m.get(&1) == Some(&Value::Uint(2)) => {
            m.get(&2).and_then(|v| replica::effects::read_id(v).ok())
        }
        _ => None,
    };
    match id.filter(|id| operator::is(*id)) {
        Some(id) => actor_key(Actor::Soul(id)),
        None => key.to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use replica::ids::Scope;

    #[test]
    fn an_operator_asks_the_world_as_a_stranger_and_a_creator_as_itself() {
        let creator = Id::new(Scope([3; 16]), 0).unwrap();
        let op = operator::of_principal(creator).unwrap();
        let helper = Id::new(Scope([3; 16]), operator::HELPERS + 5).unwrap();
        for a in [
            Actor::Creator(creator),
            Actor::Creator(helper),
            Actor::Soul(creator),
        ] {
            assert_eq!(asks_as(&actor_key(a)), actor_key(a));
        }
        assert_eq!(
            asks_as(&actor_key(Actor::Creator(op))),
            actor_key(Actor::Soul(op))
        );
        assert_eq!(asks_as(b"no key"), b"no key");
    }

    #[test]
    fn the_directorys_answer_reads_whole_or_not_at_all() {
        let p = format!("{}:0", "ab".repeat(16));
        let id = Id::new(Scope([0xab; 16]), 0).unwrap();
        for text in [
            format!(r#"{{"principal":"{p}","role":12}}"#),
            format!(r#"{{"principal":"{p}","role":12,"more":1}}"#),
        ] {
            assert_eq!(read(&text), Some((id, 12)));
        }
        for text in [
            format!(r#"{{"principal":"{p}"}}"#),
            format!(r#"{{"principal":"{p}","role":""}}"#),
            r#"{"role":1}"#.to_owned(),
        ] {
            assert_eq!(read(&text), None, "{text}");
        }
    }
}
