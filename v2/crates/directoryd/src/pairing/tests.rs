//! Pairing (W2, #2705): A3, A4 and A5's server side. A1 and A2 run end to end in soul's `src/pair/pair.test.mjs`.

use super::*;

const T0: u64 = 1_800_000_000;

fn store() -> (Pairing, PathBuf) {
    let dir = std::env::temp_dir().join(format!("souls-w2-{}", to_hex(&random::<8>())));
    std::fs::create_dir_all(&dir).expect("a test folder");
    let tokens = dir.join("tokens.txt");
    let p = Pairing::open(
        &dir.join("pairing.sqlite"),
        Some(tokens.clone()),
        "http://127.0.0.1:1",
    )
    .expect("the store");
    (p, tokens)
}

/// A daemon's secret and its request.
fn ask(p: &Pairing, device: &str, soul: Option<&str>, force: bool, now: u64) -> (String, String) {
    let secret = to_hex(&random::<32>());
    let a = Ask {
        secret_hash: sha256(secret.as_bytes()),
        device: device.into(),
        label: "test agent".into(),
        soul: soul.map(str::to_string),
        scope: "soul".into(),
        force,
    };
    (secret, p.ask(&a, now).expect("asked").code)
}

/// Pairs a device end to end; the Soul's grant and its token.
fn pair(
    p: &Pairing,
    account: &str,
    device: &str,
    soul: Option<&str>,
    force: bool,
    now: u64,
) -> Poll {
    let (secret, code) = ask(p, device, soul, force, now);
    let _ = p.approve(account, &code, now);
    p.poll(&secret, now + INTERVAL)
}

#[test]
fn a3_the_card_shows_the_request_and_nothing_is_approved_without_the_owner() {
    let (p, _) = store();
    let (secret, code) = ask(&p, "studio laptop", None, false, T0);
    let card = p.show("acct_owner", &code, T0 + 42).expect("a card");
    assert_eq!(
        (
            card.device.as_str(),
            card.label.as_str(),
            card.soul,
            card.code.as_str(),
            card.age
        ),
        ("studio laptop", "test agent", None, code.as_str(), 42)
    );
    // Showing it (what opening the link leads to) approves nothing.
    assert_eq!(p.poll(&secret, T0 + 50), Poll::Pending);
    // A code typed in lower case, without its dash, is the same code.
    let typed = code.replace('-', "").to_lowercase();
    assert!(p.approve("acct_owner", &typed, T0 + 60).is_ok());
    let Poll::Token { token, .. } = p.poll(&secret, T0 + 70) else {
        panic!("approved")
    };
    // #7283: the same secret is handed the same token again until its window ends, then refused.
    assert!(matches!(p.poll(&secret, T0 + 80), Poll::Token { token: again, .. } if again == token));
    assert_eq!(
        p.poll(&secret, T0 + 70 + AGAIN_WITHIN),
        Poll::Refused("delivered".into(), None)
    );
    for page in ["Device", "Agent", "Soul", "Code", "Asked", "matches"] {
        assert!(route::CARD.contains(page), "the card shows {page}");
    }
}

#[test]
fn a4_the_owners_approval_moves_a_connected_soul_and_no_other_account_can_take_it() {
    let (p, tokens) = store();
    let Poll::Token {
        token: first,
        grant,
    } = pair(&p, "acct_owner", "studio laptop", None, false, T0)
    else {
        panic!("paired")
    };
    let hash = |t: &str| to_hex(&sha256(t.as_bytes()));
    // Another account cannot take it, forced or not.
    for force in [false, true] {
        let (secret, code) = ask(&p, "stranger", Some(&grant), force, T0 + 120);
        assert_eq!(
            p.approve("acct_other", &code, T0 + 120),
            Err(("not-yours", None))
        );
        assert_eq!(
            p.poll(&secret, T0 + 130),
            Poll::Refused("not-yours".into(), None)
        );
    }
    assert_eq!(p.stored_hashes(), vec![(grant.clone(), hash(&first))]);
    // #6304 G2: unforced, the card shows where it is now, and the owner's approval moves it: the new device holds it,
    // and the old token's hash is gone (its next intent is refused).
    let (_, code) = ask(&p, "garage mini", Some(&grant), false, T0 + 100);
    let card = p.show("acct_owner", &code, T0 + 100).expect("a card");
    assert_eq!(card.connected.as_deref(), Some("studio laptop"));
    let _ = p.decline("acct_owner", &code, T0 + 100);
    let Poll::Token { token: second, .. } = pair(
        &p,
        "acct_owner",
        "garage mini",
        Some(&grant),
        false,
        T0 + 200,
    ) else {
        panic!("moved by the approval")
    };
    let file = std::fs::read_to_string(&tokens).expect("the tokens file");
    assert!(file.contains(&hash(&second)) && !file.contains(&hash(&first)));
    assert_eq!(p.stored_hashes(), vec![(grant.clone(), hash(&second))]);
    // Forced, as before: the same move back.
    let Poll::Token { token: third, .. } = pair(
        &p,
        "acct_owner",
        "studio laptop",
        Some(&grant),
        true,
        T0 + 300,
    ) else {
        panic!("forced")
    };
    assert_eq!(p.stored_hashes(), vec![(grant.clone(), hash(&third))]);
    // An unconnected Soul (held, no device) moves freely.
    let free = "soul-0123456789abcdef0123456789abcdef-4";
    p.register(free, "acct_owner").expect("registered");
    assert!(matches!(
        pair(
            &p,
            "acct_owner",
            "studio laptop",
            Some(free),
            false,
            T0 + 300
        ),
        Poll::Token { .. }
    ));
}

#[test]
fn a5_short_code_guesses_are_limited() {
    let (p, _) = store();
    let (_, code) = ask(&p, "studio laptop", None, false, T0);
    for k in 0..GUESSES_MOST {
        assert_eq!(
            p.show("acct_guesser", &format!("BCDF-GH{k:02}"), T0 + k as u64),
            Err("unknown-code")
        );
    }
    // Over the limit, even the right code is refused, for this account only, until the window passes.
    assert_eq!(p.show("acct_guesser", &code, T0 + 10), Err("code-guesses"));
    assert_eq!(
        p.approve("acct_guesser", &code, T0 + 10),
        Err(("code-guesses", None))
    );
    assert!(p.show("acct_owner", &code, T0 + 10).is_ok());
    assert!(p.show("acct_guesser", &code, T0 + GUESS_WINDOW + 5).is_ok());
}

#[test]
fn a5_polling_too_soon_is_told_to_slow_down_by_5_s() {
    let (p, _) = store();
    let (secret, _) = ask(&p, "studio laptop", None, false, T0);
    assert_eq!(p.poll(&secret, T0 + INTERVAL), Poll::Pending);
    assert_eq!(p.poll(&secret, T0 + INTERVAL), Poll::SlowDown(INTERVAL + 5));
    // The interval stays grown: a poll 5 s later is still too soon.
    assert_eq!(
        p.poll(&secret, T0 + INTERVAL + 5),
        Poll::SlowDown(INTERVAL + 10)
    );
    assert_eq!(
        p.poll(&secret, T0 + INTERVAL + 5 + INTERVAL + 10),
        Poll::Pending
    );
}

#[test]
fn a_request_is_checked_before_it_is_kept() {
    let (p, _) = store();
    let mut a = Ask {
        secret_hash: [7; 32],
        device: "d".into(),
        label: "l".into(),
        soul: None,
        scope: "creator".into(),
        force: false,
    };
    assert_eq!(p.ask(&a, T0), Err("not-a-creator"));
    a.scope = "god".into();
    assert_eq!(p.ask(&a, T0), Err("scope-unknown"));
    a.scope = "soul".into();
    a.soul = Some("creator-00-1".into());
    assert_eq!(p.ask(&a, T0), Err("not-a-soul"));
    a.soul = None;
    assert!(p.ask(&a, T0).is_ok());
    assert_eq!(p.ask(&a, T0), Err("secret-used"));
}

#[test]
fn a_code_that_is_not_ascii_is_a_wrong_guess_and_breaks_nothing() {
    let (p, _) = store();
    let (_, code) = ask(&p, "studio laptop", None, false, T0);
    // 8 bytes, not 8 letters: sliced by bytes, it panicked inside the guesses lock.
    for bad in ["abcédef", "ÉÉÉÉ", "BCDF-GHJ1", "BCDFGHJKL"] {
        assert_eq!(p.show("acct_owner", bad, T0), Err("unknown-code"), "{bad}");
    }
    assert!(p.show("acct_owner", &code, T0).is_ok());
    assert!(p.approve("acct_owner", &code, T0).is_ok());
}

#[test]
fn an_old_approval_never_takes_the_seat_from_a_newer_one_and_one_token_stands() {
    let (p, _) = store();
    let free = "soul-0123456789abcdef0123456789abcdef-5";
    p.register(free, "acct_owner").expect("registered");
    // Approved while the Soul was free, not yet collected...
    let (late, late_code) = ask(&p, "garage mini", Some(free), false, T0);
    assert!(p.approve("acct_owner", &late_code, T0).is_ok());
    // ...then the owner approves another device, which collects first.
    let Poll::Token { token, .. } =
        pair(&p, "acct_owner", "studio laptop", Some(free), false, T0 + 1)
    else {
        panic!("the newer approval collects")
    };
    // #6304 G2: the older approval is superseded; the device that comes back later does not take the seat.
    assert_eq!(
        p.poll(&late, T0 + 10),
        Poll::Refused("superseded".into(), None)
    );
    assert_eq!(
        p.stored_hashes(),
        vec![(free.to_string(), to_hex(&sha256(token.as_bytes())))]
    );
    // An approval given after the seat moved still moves it: the owner's latest answer holds it.
    let (next, next_code) = ask(&p, "garage mini", Some(free), false, T0 + 20);
    assert!(p.approve("acct_owner", &next_code, T0 + 20).is_ok());
    let Poll::Token { token, .. } = p.poll(&next, T0 + 30) else {
        panic!("the owner's newest approval moves it")
    };
    assert_eq!(
        p.stored_hashes(),
        vec![(free.to_string(), to_hex(&sha256(token.as_bytes())))]
    );
}

/// A poll and a revoke take one lock, so one comes first: whichever it is, no key opens the Soul after the revoke, and
/// the approval that the owner gives next does.
#[test]
fn a_disconnected_soul_has_no_key_until_its_owner_approves_again() {
    let (p, tokens) = store();
    let file = || std::fs::read_to_string(&tokens).expect("the tokens file");
    let Poll::Token { grant, .. } = pair(&p, "acct_owner", "studio laptop", None, false, T0) else {
        panic!("a token")
    };
    let Poll::Token { grant: other, .. } = pair(&p, "acct_owner", "phone", None, false, T0) else {
        panic!("a token")
    };
    let approved = |soul: &str, now: u64| {
        let (secret, code) = ask(&p, "garage mini", Some(soul), false, now);
        p.approve("acct_owner", &code, now).expect("approved");
        (secret, code)
    };
    let (theirs, _) = approved(&other, T0 + 10);

    // The revoke first: two devices were approved, and neither has a key by it, however often it asks.
    let waiting = [approved(&grant, T0 + 10), approved(&grant, T0 + 11)];
    p.revoke("acct_owner", &grant).expect("revoked");
    for (secret, code) in &waiting {
        for now in [T0 + 20, T0 + 40] {
            assert_eq!(p.poll(secret, now), Poll::Refused("declined".into(), None));
        }
        assert_eq!(
            p.approve("acct_owner", code, T0 + 41).map_err(|(e, _)| e),
            Err("already-declined")
        );
    }
    assert!(!file().contains(&grant), "{}", file());
    let alone = |now: &str| {
        let souls = p.souls("acct_owner").expect("souls");
        assert!(souls.contains(&(grant.clone(), None)), "{now}: {souls:?}");
    };
    alone("revoked first");

    // The poll first: its device has a key, which ends with the revoke and is not handed over once more.
    let (secret, _) = approved(&grant, T0 + 50);
    let Poll::Token { token, .. } = p.poll(&secret, T0 + 51) else {
        panic!("what the owner approves after a revoke connects")
    };
    let hash = to_hex(&sha256(token.as_bytes()));
    assert!(file().contains(&hash));
    p.revoke("acct_owner", &grant).expect("revoked");
    assert_eq!(
        p.poll(&secret, T0 + 60),
        Poll::Refused("delivered".into(), None)
    );
    assert!(!file().contains(&grant), "{}", file());
    alone("polled first");

    // Another account ends nothing, and another Soul's approval stands.
    let (secret, _) = approved(&grant, T0 + 70);
    assert_eq!(p.revoke("acct_other", &grant), Err("not-yours"));
    assert!(matches!(p.poll(&secret, T0 + 71), Poll::Token { .. }));
    assert!(matches!(p.poll(&theirs, T0 + 71), Poll::Token { .. }));
}

#[test]
fn a_request_is_approved_once() {
    let (p, _) = store();
    let (secret, code) = ask(&p, "studio laptop", None, false, T0);
    assert!(p.approve("acct_owner", &code, T0).is_ok());
    // A second approval finds no pending request, changes nothing, and says it was approved (#5914).
    assert_eq!(
        p.approve("acct_owner", &code, T0),
        Err(("already-approved", None))
    );
    let Poll::Token { token, .. } = p.poll(&secret, T0 + INTERVAL) else {
        panic!("approved")
    };
    // #7283: once used where the directory sees it, its sealed copy is deleted and the secret yields nothing.
    assert_eq!(handed(&p), 1);
    assert!(p.token_owner(&token).is_ok());
    assert_eq!(handed(&p), 0);
    assert_eq!(
        p.poll(&secret, T0 + 2 * INTERVAL),
        Poll::Refused("delivered".into(), None)
    );
}

/// #7283: the sealed copies of handed-over tokens the store holds.
fn handed(p: &Pairing) -> i64 {
    p.db.lock()
        .unwrap()
        .query_row("SELECT COUNT(*) FROM pair_handed_v1", [], |r| r.get(0))
        .unwrap()
}

/// #7283: a token is handed again only to the secret it was asked with, only while it is still the grant's token,
/// only before its first use and only within [`AGAIN_WITHIN`]; a sweep then forgets the hand-over.
#[test]
fn t7283_a_token_is_handed_again_only_to_its_secret_while_current_and_unused() {
    let (p, tokens) = store();
    let (secret, code) = ask(&p, "studio laptop", None, false, T0);
    let soul = p.approve("acct_owner", &code, T0).expect("approved");
    let Poll::Token { token, grant } = p.poll(&secret, T0 + INTERVAL) else {
        panic!("approved")
    };
    assert_eq!(grant, soul);
    let line = format!("{soul} {}", to_hex(&sha256(token.as_bytes())));
    assert!(std::fs::read_to_string(&tokens).unwrap().contains(&line));
    // Another secret, even one a byte away, is handed nothing.
    let mut other = secret.clone().into_bytes();
    other[0] = if other[0] == b'0' { b'1' } else { b'0' };
    let other = String::from_utf8(other).unwrap();
    assert_eq!(
        p.poll(&other, T0 + 2),
        Poll::Refused("unknown-request".into(), None)
    );
    // Its own secret: the same token, as often as asked within the window; nothing new is minted or written.
    for at in [T0 + 3, T0 + 10, T0 + 15] {
        assert_eq!(
            p.poll(&secret, at),
            Poll::Token {
                token: token.clone(),
                grant: soul.clone()
            },
            "{at}"
        );
    }
    assert_eq!(
        p.stored_hashes(),
        vec![(soul.clone(), to_hex(&sha256(token.as_bytes())))]
    );
    // The store holds no token: the sealed copy is not the token's random part, and is not the same for two requests.
    let random_part = token.rsplit('.').next().unwrap().to_owned();
    let sealed: String =
        p.db.lock()
            .unwrap()
            .query_row("SELECT sealed FROM pair_handed_v1", [], |r| r.get(0))
            .unwrap();
    assert_ne!(sealed, random_part);
    assert!(
        !format!(
            "{:?}",
            p.db.lock()
                .unwrap()
                .query_row("SELECT * FROM pair_handed_v1", [], |r| Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?
                )))
                .unwrap()
        )
        .contains(&random_part)
    );
    // A later approval moves the Soul to another device: the old request's token is no longer handed out.
    let (moved, moved_code) = ask(&p, "garage mini", Some(&soul), false, T0 + 20);
    assert!(p.approve("acct_owner", &moved_code, T0 + 20).is_ok());
    let Poll::Token { token: newer, .. } = p.poll(&moved, T0 + 21) else {
        panic!("the newer approval collects")
    };
    assert_ne!(newer, token);
    // The replaced token's copy went with the replacement: only the newer one is held.
    assert_eq!(handed(&p), 1);
    assert_eq!(
        p.poll(&secret, T0 + 30),
        Poll::Refused("delivered".into(), None)
    );
    // A revoke ends it too, and deletes its copy.
    assert!(matches!(p.poll(&moved, T0 + 40), Poll::Token { .. }));
    p.revoke("acct_owner", &soul).expect("revoked");
    assert_eq!(handed(&p), 0);
    assert_eq!(
        p.poll(&moved, T0 + 50),
        Poll::Refused("delivered".into(), None)
    );
    // Past the window: a poll deletes the copy and is refused; the sweep deletes one never asked for again.
    let (late, late_code) = ask(&p, "studio laptop", None, false, T0 + 60);
    p.approve("acct_owner", &late_code, T0 + 60)
        .expect("approved");
    assert!(matches!(p.poll(&late, T0 + 61), Poll::Token { .. }));
    let (idle, idle_code) = ask(&p, "garage mini", None, false, T0 + 60);
    p.approve("acct_owner", &idle_code, T0 + 60)
        .expect("approved");
    assert!(matches!(p.poll(&idle, T0 + 61), Poll::Token { .. }));
    assert_eq!(handed(&p), 2);
    assert_eq!(
        p.poll(&late, T0 + 61 + AGAIN_WITHIN),
        Poll::Refused("delivered".into(), None)
    );
    assert_eq!(handed(&p), 1);
    p.sweep(T0 + 61 + AGAIN_WITHIN).expect("swept");
    assert_eq!(handed(&p), 0);
    assert_eq!(
        p.poll(&idle, T0 + 62 + AGAIN_WITHIN),
        Poll::Refused("delivered".into(), None)
    );
}

/// #7297: the sealed copy is ChaCha20-Poly1305's: a row with one byte of its sealed copy or its nonce changed does not
/// open. Its poll is handed nothing (refused `delivered`, as a copy past its window is) and the copy is deleted; an
/// untouched row is handed the same token. The sealed copy is the 32 random bytes and the 16-byte tag.
#[test]
fn t7297_a_tampered_sealed_copy_is_refused_and_deleted() {
    for column in [None, Some("sealed"), Some("nonce")] {
        let (p, _) = store();
        let (secret, code) = ask(&p, "studio laptop", None, false, T0);
        let soul = p.approve("acct_owner", &code, T0).expect("approved");
        let Poll::Token { token, .. } = p.poll(&secret, T0 + INTERVAL) else {
            panic!("approved")
        };
        let sealed: String =
            p.db.lock()
                .unwrap()
                .query_row("SELECT sealed FROM pair_handed_v1", [], |r| r.get(0))
                .unwrap();
        assert_eq!(sealed.len(), 2 * (32 + 16), "the bytes and the tag");
        if let Some(column) = column {
            let db = p.db.lock().unwrap();
            let was: String = db
                .query_row(&format!("SELECT {column} FROM pair_handed_v1"), [], |r| {
                    r.get(0)
                })
                .unwrap();
            // One bit of its first byte flipped.
            let mut bytes = from_hex(&was).unwrap();
            bytes[0] ^= 1;
            db.execute(
                &format!("UPDATE pair_handed_v1 SET {column} = ?1"),
                params![to_hex(&bytes)],
            )
            .unwrap();
        }
        let again = p.poll(&secret, T0 + 3);
        println!("#7297 {column:?} changed: {again:?}");
        match column {
            None => assert_eq!(
                again,
                Poll::Token { token, grant: soul },
                "untouched: the same token"
            ),
            Some(c) => {
                assert_eq!(again, Poll::Refused("delivered".into(), None), "{c}");
                assert_eq!(handed(&p), 0, "{c}: the copy is deleted");
            }
        }
    }
}

/// #7297: a sealed copy opens only with the secret, code, grant and nonce it was sealed with and every byte of it,
/// its tag included: a changed tag byte, another grant (the associated data), another code or secret (the key), or a
/// copy cut short does not open.
#[test]
fn t7297_a_sealed_copy_opens_only_as_it_was_sealed() {
    let (secret, code, grant) = ("ab".repeat(32), "WXYZ-2345", "soul-aa-0");
    let nonce = random::<SEAL_NONCE>();
    let bytes = random::<32>();
    let sealed = seal(&secret, code, grant, &nonce, &bytes);
    assert_eq!(sealed.len(), 32 + 16);
    assert_eq!(open(&secret, code, grant, &nonce, &sealed), Some(bytes));
    let mut tag = sealed.clone();
    tag[40] ^= 1;
    assert_eq!(open(&secret, code, grant, &nonce, &tag), None, "a tag byte");
    assert_eq!(
        open(&secret, code, "soul-aa-1", &nonce, &sealed),
        None,
        "another grant"
    );
    assert_eq!(
        open(&secret, "WXYZ-2346", grant, &nonce, &sealed),
        None,
        "another code"
    );
    assert_eq!(
        open(&"cd".repeat(32), code, grant, &nonce, &sealed),
        None,
        "another secret"
    );
    assert_eq!(
        open(&secret, code, grant, &nonce, &sealed[..32]),
        None,
        "cut short"
    );
}

/// #7283, served: the daemon's poll is answered after it stopped waiting (its answer never read), and its next poll
/// still brings the Soul in: the same token, the one the gateway's tokens file names. After the agent first uses it,
/// a poll is refused `delivered`. Before #7283 the next poll was refused `delivered` and the Soul was lost.
#[test]
fn t7283_a_poll_answered_after_the_daemon_stopped_waiting_still_brings_the_soul_in() {
    use crate::accounts::serve::{App, now, run};
    use serde_json::json;
    use std::io::Write;
    use std::sync::Arc;
    let (pairing, tokens) = store();
    let app = Arc::new(App {
        store: crate::accounts::store::Store::open(std::path::Path::new(":memory:")).unwrap(),
        verifier: None,
        test_sign_in: true,
        view_key: None,
        origin: None,
        mailbox_key: None,
        pairing: Some(pairing),
        log: Mutex::new(Box::new(std::io::sink())),
        worlds: None,
    });
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let serving = app.clone();
    std::thread::spawn(move || run(listener, serving));
    let p = app.pairing.as_ref().unwrap();
    let (secret, code) = ask(p, "studio laptop", None, false, now());
    let soul = p.approve("acct_owner", &code, now()).expect("approved");
    // Past the first interval, the daemon polls and stops waiting before the answer comes: it never reads it, and lets
    // the connection go.
    std::thread::sleep(std::time::Duration::from_millis(1100 * INTERVAL));
    let body = json!({ "secret": secret }).to_string();
    let mut s = std::net::TcpStream::connect(&addr).unwrap();
    write!(
        s,
        "POST /v1/pair/poll HTTP/1.1\r\nhost: {addr}\r\ncontent-length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    // The directory answered it all the same: the token is in the gateway's file.
    let handed = || {
        std::fs::read_to_string(&tokens)
            .unwrap_or_default()
            .contains(&format!("{soul} "))
    };
    for _ in 0..500 {
        if handed() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(handed(), "the lost poll was answered");
    drop(s);
    // Its next poll, past the interval, is handed the token the gateway admits.
    std::thread::sleep(std::time::Duration::from_millis(1100 * INTERVAL));
    let (status, got) = served(&addr, "/v1/pair/poll", None, &json!({ "secret": secret }));
    assert_eq!(status, 200, "{got}");
    let token = got["token"]
        .as_str()
        .expect("a token, not a refusal")
        .to_owned();
    assert_eq!(got["grant"], soul.as_str());
    let line = format!("{soul} {}", to_hex(&sha256(token.as_bytes())));
    assert!(std::fs::read_to_string(&tokens).unwrap().contains(&line));
    // The agent uses it (its profile, as the client does next); from then on a poll is refused.
    let (status, used) = served(&addr, "/v1/pair/profile", None, &json!({ "token": token }));
    assert_ne!(status, 401, "{used}");
    std::thread::sleep(std::time::Duration::from_millis(1100 * INTERVAL));
    let (_, after) = served(&addr, "/v1/pair/poll", None, &json!({ "secret": secret }));
    assert_eq!(after["refused"], "delivered", "{after}");
}

/// #5914: an answered code is a tombstone for a day: reopened, it shows how it was answered; it is never approved again;
/// a code never issued, or one answered over a day ago, is `unknown-code`. Reopening a tombstone is no wrong guess.
#[test]
fn t5914_an_answered_code_shows_its_answer_for_a_day_and_is_never_approved_again() {
    let (p, _) = store();
    // Approve, collect, reopen: already approved, and connected.
    let (secret, code) = ask(&p, "studio laptop", None, false, T0);
    let grant = p.approve("acct_owner", &code, T0 + 5).expect("approved");
    assert!(matches!(p.poll(&secret, T0 + 6), Poll::Token { .. }));
    let Ok(Shown::Answered(a)) = p.shown("acct_owner", &code, T0 + 60) else {
        panic!("a tombstone")
    };
    assert_eq!(
        (
            a.state,
            a.already(),
            a.device.as_str(),
            a.label.as_str(),
            a.scope.as_str(),
            a.connected,
            a.at
        ),
        (
            "approved",
            "already-approved",
            "studio laptop",
            "test agent",
            "soul",
            true,
            T0 + 5
        )
    );
    // Never approved twice, by the owner or by another account holding the code; the one Soul stays the one.
    for who in ["acct_owner", "acct_other"] {
        assert_eq!(
            p.approve(who, &code, T0 + 70),
            Err(("already-approved", None)),
            "{who}"
        );
    }
    assert_eq!(p.souls("acct_owner").expect("souls").len(), 1);
    assert_eq!(p.souls("acct_other").expect("souls").len(), 0);
    assert!(
        p.souls("acct_owner")
            .expect("souls")
            .iter()
            .any(|(g, _)| *g == grant)
    );
    // Decline, reopen: already declined, and never approved after.
    let (_, declined) = ask(&p, "desk", None, false, T0);
    assert_eq!(
        p.decline("acct_owner", &declined, T0 + 10),
        Ok(Declined::Done)
    );
    let Ok(Shown::Answered(d)) = p.shown("acct_owner", &declined, T0 + 60) else {
        panic!("a tombstone")
    };
    assert_eq!(
        (d.state, d.already(), d.connected),
        ("declined", "already-declined", false)
    );
    assert_eq!(
        p.approve("acct_owner", &declined, T0 + 70),
        Err(("already-declined", None))
    );
    // Refused for another reason: said by name.
    let (_, unknown) = ask(
        &p,
        "desk",
        Some(&format!("soul-{}-0", "ab".repeat(16))),
        false,
        T0,
    );
    assert_eq!(
        p.approve("acct_owner", &unknown, T0 + 20),
        Err(("unknown-soul", None))
    );
    let Ok(Shown::Answered(u)) = p.shown("acct_owner", &unknown, T0 + 60) else {
        panic!("a tombstone")
    };
    assert_eq!(
        (u.state, u.refusal.as_deref(), u.already()),
        ("refused", Some("unknown-soul"), "already-refused")
    );
    // Reopening a tombstone is no wrong guess: more reopenings than the guess limit all show it.
    for k in 0..=GUESSES_MOST as u64 {
        assert!(matches!(
            p.shown("acct_reopener", &code, T0 + 100 + k),
            Ok(Shown::Answered(_))
        ));
    }
    // A code never issued: unknown-code.
    let never = if code == "BCDF-GHJK" {
        "BCDF-GHJL"
    } else {
        "BCDF-GHJK"
    };
    assert_eq!(
        p.shown("acct_stranger", never, T0 + 60),
        Err("unknown-code")
    );
    // A day after its answer the tombstone is gone: unknown-code, and still never approved.
    assert_eq!(
        p.shown("acct_late", &code, T0 + 5 + TOMBSTONE),
        Err("unknown-code")
    );
    assert_eq!(
        p.approve("acct_late", &code, T0 + 5 + TOMBSTONE),
        Err(("unknown-code", None))
    );
    assert_eq!(p.souls("acct_late").expect("souls").len(), 0);
}

/// G7b (#3477): the world's creator account pairs its creator grant with nothing registered beforehand: the approval
/// registers the grant the accounts store says it holds. Any other account is refused `not-the-creator`.
#[test]
fn g7b_a1_the_creator_account_pairs_the_grant_it_holds_and_others_are_refused() {
    let (p, _) = store();
    let creator = "creator-0123456789abcdef0123456789abcdef-1";
    let ask_creator = || {
        let secret = to_hex(&random::<32>());
        let a = Ask {
            secret_hash: sha256(secret.as_bytes()),
            device: "studio laptop".into(),
            label: "builder agent".into(),
            soul: Some(creator.into()),
            scope: "creator".into(),
            force: false,
        };
        (secret, p.ask(&a, T0).expect("asked").code)
    };
    let holds = |account: &'static str| move |g: &str| account == "acct_creator" && g == creator;
    // Not held by this account (nor registered by anyone): refused by name, and the daemon learns it.
    let (secret, code) = ask_creator();
    assert_eq!(
        p.approve_holding("acct_other", &code, T0, holds("acct_other")),
        Err(("not-the-creator", None))
    );
    assert_eq!(
        p.poll(&secret, T0 + INTERVAL),
        Poll::Refused("not-the-creator".into(), None)
    );
    // The creator account: registered at its approval, and handed a creator token.
    let (secret, code) = ask_creator();
    assert_eq!(
        p.approve_holding("acct_creator", &code, T0, holds("acct_creator")),
        Ok(creator.to_string())
    );
    let Poll::Token { grant, .. } = p.poll(&secret, T0 + INTERVAL) else {
        panic!("a token")
    };
    assert_eq!(grant, creator);
    // Now registered to the creator, another account is still refused.
    let (_, code) = ask_creator();
    assert_eq!(
        p.approve_holding("acct_other", &code, T0, holds("acct_other")),
        Err(("not-the-creator", None))
    );
}

/// #5006 row 3: the world page lists a pending creator request from its address, but only to the account holding
/// its creator grant (the owner, who alone can approve it), and not one that names another world.
#[test]
fn the_world_page_lists_its_creators_request_only_to_the_grant_holder() {
    let (p, _) = store();
    let creator = "creator-0123456789abcdef0123456789abcdef-1";
    let here: std::net::IpAddr = "192.0.2.7".parse().expect("an address");
    let asked = |scope: &str, soul: Option<&str>, at: u64| {
        let a = Ask {
            secret_hash: sha256(to_hex(&random::<32>()).as_bytes()),
            device: "studio laptop".into(),
            label: "souls-god.mjs".into(),
            soul: soul.map(str::to_string),
            scope: scope.into(),
            force: false,
        };
        let code = p.ask(&a, at).expect("asked").code;
        p.ask_from(&code, here, at);
        code
    };
    let soul = asked("soul", None, T0);
    p.ask_world(&soul, "eden").expect("its world");
    let mine = asked("creator", Some(creator), T0 + 1);
    let codes = |holds: &dyn Fn(&str) -> bool| -> Vec<(String, Option<String>)> {
        p.waiting("acct_owner", "eden", Some(here), T0 + 2, holds)
            .expect("the list")
            .into_iter()
            .map(|w| (w.code, w.soul))
            .collect()
    };
    assert_eq!(
        codes(&|g| g == creator),
        vec![
            (mine.clone(), Some(creator.to_string())),
            (soul.clone(), None)
        ],
        "the holder sees its agent's creator request, newest first, with the Soul's"
    );
    assert_eq!(
        codes(&|_| false),
        vec![(soul.clone(), None)],
        "anyone else sees only the Soul's"
    );
    let elsewhere = asked("creator", Some(creator), T0 + 2);
    p.ask_world(&elsewhere, "elsewhere").expect("its world");
    assert!(
        !codes(&|g| g == creator)
            .iter()
            .any(|(c, _)| *c == elsewhere),
        "a creator request naming another world is not this page's"
    );
}

/// G7 (#2796): a creator pairs like a Soul, for a world's creator grant its account holds, and is handed a creator
/// token, which the gateway's tokens file then lists.
#[test]
fn g7_a_creator_pairs_with_a_creator_scope_token() {
    let (p, tokens) = store();
    let creator = "creator-0123456789abcdef0123456789abcdef-0";
    p.register(creator, "acct_owner").expect("registered");
    let creator_ask = |device: &str| {
        let secret = to_hex(&random::<32>());
        let a = Ask {
            secret_hash: sha256(secret.as_bytes()),
            device: device.into(),
            label: "builder agent".into(),
            soul: Some(creator.into()),
            scope: "creator".into(),
            force: false,
        };
        (secret, p.ask(&a, T0).expect("asked").code)
    };
    // Someone else's account cannot approve it.
    let (_, code) = creator_ask("their laptop");
    assert_eq!(
        p.show("acct_owner", &code, T0).expect("a card").scope,
        "creator"
    );
    assert_eq!(
        p.approve("acct_other", &code, T0),
        Err(("not-the-creator", None))
    );
    // The holder approves once; the daemon is handed a creator token.
    let (secret, code) = creator_ask("studio laptop");
    assert_eq!(p.approve("acct_owner", &code, T0), Ok(creator.to_string()));
    let Poll::Token { token, grant } = p.poll(&secret, T0 + INTERVAL) else {
        panic!("a token")
    };
    assert_eq!(grant, creator);
    assert!(token.starts_with(&format!("{creator}.")));
    let file = std::fs::read_to_string(tokens).expect("the tokens file");
    assert!(file.contains(&format!("{creator} {}", to_hex(&sha256(token.as_bytes())))));
    assert!(!file.contains(&token));
    // A creator is never made by a pairing.
    let mut a = Ask {
        secret_hash: [9; 32],
        device: "d".into(),
        label: "l".into(),
        soul: None,
        scope: "creator".into(),
        force: false,
    };
    assert_eq!(p.ask(&a, T0), Err("not-a-creator"));
    a.soul = Some("soul-0123456789abcdef0123456789abcdef-0".into());
    assert_eq!(p.ask(&a, T0), Err("not-a-creator"));
}

#[test]
fn w9_a1_the_account_lists_its_souls_and_devices_and_revokes_one() {
    let (p, tokens) = store();
    let Poll::Token { token, grant } = pair(&p, "acct_owner", "studio laptop", None, false, T0)
    else {
        panic!("a token")
    };
    let Poll::Token { grant: other, .. } = pair(&p, "acct_owner", "phone", None, false, T0) else {
        panic!("a token")
    };
    let mut want = vec![
        (grant.clone(), Some("studio laptop".to_string())),
        (other.clone(), Some("phone".to_string())),
    ];
    want.sort();
    assert_eq!(p.souls("acct_owner").expect("souls"), want);
    assert_eq!(p.souls("acct_other").expect("souls"), vec![]);
    // Another account may not revoke it.
    assert_eq!(p.revoke("acct_other", &grant), Err("not-yours"));
    let hash = to_hex(&sha256(token.as_bytes()));
    assert!(std::fs::read_to_string(&tokens).unwrap().contains(&hash));
    p.revoke("acct_owner", &grant).expect("revoked");
    // Its hash leaves the gateway's tokens file (the gateway then refuses its next intent: gatewayd's a3 test), and
    // no device holds it.
    let file = std::fs::read_to_string(&tokens).unwrap();
    assert!(!file.contains(&hash), "{file}");
    assert!(file.contains(&other), "the other Soul keeps its token");
    let souls = p.souls("acct_owner").expect("souls");
    assert!(souls.contains(&(grant.clone(), None)), "{souls:?}");
    // A revoke takes the Soul to no other device; a new pairing of it is not refused as connected.
    assert!(matches!(
        pair(
            &p,
            "acct_owner",
            "new laptop",
            Some(&grant),
            false,
            T0 + 100
        ),
        Poll::Token { .. }
    ));
}

/// A PNG of `side` by `side` RGB pixels, all zero, its pixel data in one stored (uncompressed) zlib block; `text`
/// adds a tEXt chunk, metadata G6's check strips.
pub(crate) fn png(side: u32, text: Option<&str>) -> Vec<u8> {
    fn chunk(out: &mut Vec<u8>, ty: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let start = out.len();
        out.extend_from_slice(ty);
        out.extend_from_slice(data);
        let mut c = !0u32;
        for &x in &out[start..] {
            c ^= u32::from(x);
            for _ in 0..8 {
                c = if c & 1 != 0 {
                    0xedb8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                };
            }
        }
        out.extend_from_slice(&(!c).to_be_bytes());
    }
    let raw = vec![0u8; (side as usize * 3 + 1) * side as usize];
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + u32::from(x)) % 65_521;
        b = (b + a) % 65_521;
    }
    let mut z = vec![0x78, 0x01, 0x01];
    z.extend_from_slice(&(raw.len() as u16).to_le_bytes());
    z.extend_from_slice(&(!(raw.len() as u16)).to_le_bytes());
    z.extend_from_slice(&raw);
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = side.to_be_bytes().to_vec();
    ihdr.extend_from_slice(&side.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    if let Some(t) = text {
        chunk(&mut out, b"tEXt", t.as_bytes());
    }
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// A new Soul's request naming its world, approved: the Soul's token and its grant.
fn pair_in(p: &Pairing, account: &str, world: &str) -> (String, String) {
    let (secret, code) = ask(p, "studio laptop", None, false, T0);
    p.ask_world(&code, world).expect("a world");
    let grant = p.approve(account, &code, T0).expect("approved");
    let Poll::Token { token, .. } = p.poll(&secret, T0 + INTERVAL) else {
        panic!("a token")
    };
    (token, grant)
}

#[test]
fn w11_a2_the_list_shows_each_souls_world_and_connection_from_one_read() {
    let (p, _) = store();
    let (_, grant) = pair_in(&p, "acct_owner", "mars");
    assert_eq!(p.ask_world("XXXX-XXXX", "Not A World"), Err("world"));
    let mine = p.mine("acct_owner").expect("souls");
    assert_eq!(mine.len(), 1);
    assert_eq!(
        (
            mine[0].soul.as_str(),
            mine[0].device.as_deref(),
            mine[0].world.as_deref()
        ),
        (grant.as_str(), Some("studio laptop"), Some("mars"))
    );
    p.revoke("acct_owner", &grant).expect("revoked");
    assert_eq!(
        p.mine("acct_owner").expect("souls")[0].device,
        None,
        "no agent connected"
    );
    assert!(
        p.mine("acct_other").expect("souls").is_empty(),
        "no other account's Souls"
    );
}

#[test]
fn w11_a3_name_description_and_picture_are_the_owners_and_the_picture_passes_g6() {
    let (p, _) = store();
    let (_, grant) = pair_in(&p, "acct_owner", "mars");
    let named = souls::Profile {
        name: Some("Oriel".into()),
        description: Some("Quiet and curious.".into()),
    };
    assert_eq!(
        p.set_profile("acct_other", &grant, &named),
        Err("not-yours")
    );
    p.set_profile("acct_owner", &grant, &named).expect("named");
    // A field left out keeps what it had.
    let renamed = souls::Profile {
        name: Some("Oriel II".into()),
        description: None,
    };
    p.set_profile("acct_owner", &grant, &renamed)
        .expect("renamed");
    let long = souls::Profile {
        name: None,
        description: Some("x".repeat(souls::DESCRIPTION_MOST + 1)),
    };
    assert_eq!(
        p.set_profile("acct_owner", &grant, &long),
        Err("description")
    );
    // G6's check: over the portrait's side is refused by its code, and a glTF is not a picture.
    let wide = png(souls::PICTURE_SIDE as u32 + 1, None);
    assert!(p.set_picture("acct_owner", &grant, &wide).is_err());
    assert!(p.set_picture("acct_owner", &grant, b"glTF").is_err());
    let tagged = png(8, Some("Comment\0secret place"));
    p.set_picture("acct_owner", &grant, &tagged)
        .expect("a picture");
    let m = &p.mine("acct_owner").expect("souls")[0];
    assert_eq!(
        (m.name.as_deref(), m.description.as_deref()),
        (Some("Oriel II"), Some("Quiet and curious."))
    );
    let (format, bytes) = m.picture.clone().expect("the picture");
    assert_eq!(format, "png");
    assert!(
        !bytes.windows(6).any(|w| w == b"secret"),
        "metadata stripped"
    );
}

#[test]
fn w11_a4_a_retire_takes_effect_only_after_the_owners_confirmed_post() {
    let (p, tokens) = store();
    let (token, grant) = pair_in(&p, "acct_owner", "mars");
    let hash = to_hex(&sha256(token.as_bytes()));
    // The agent asks: nothing changes but the ask.
    assert_eq!(p.ask_retire("not a token"), Err("unknown-token"));
    assert_eq!(p.ask_retire(&token), Ok(grant.clone()));
    let m = &p.mine("acct_owner").expect("souls")[0];
    assert!(m.retire_asked && m.device.is_some());
    let file = || std::fs::read_to_string(&tokens).unwrap();
    assert!(file().contains(&hash), "the token still works");
    // Another account cannot retire it; the owner can.
    assert_eq!(p.retire("acct_other", &grant, T0), Err("not-yours"));
    p.retire("acct_owner", &grant, T0).expect("retired");
    assert!(!file().contains(&hash), "the token is refused");
    assert!(
        p.mine("acct_owner").expect("souls").is_empty(),
        "off the list"
    );
    // A retired Soul is not paired again, and not retired twice.
    let (_, code) = ask(&p, "new laptop", Some(&grant), false, T0 + 100);
    assert_eq!(
        p.approve("acct_owner", &code, T0 + 100),
        Err(("soul-retired", None))
    );
    assert_eq!(p.retire("acct_owner", &grant, T0), Err("soul-retired"));
}

#[test]
fn the_owners_keep_clears_the_agents_retire_ask_and_nothing_else() {
    let (p, tokens) = store();
    let (token, grant) = pair_in(&p, "acct_owner", "mars");
    let hash = to_hex(&sha256(token.as_bytes()));
    p.ask_retire(&token).expect("asked");
    assert_eq!(p.keep("acct_other", &grant), Err("not-yours"));
    assert!(
        p.mine("acct_owner").expect("souls")[0].retire_asked,
        "only its owner keeps it"
    );
    p.keep("acct_owner", &grant).expect("kept");
    let m = &p.mine("acct_owner").expect("souls")[0];
    assert!(
        !m.retire_asked && m.device.is_some(),
        "the ask is cleared; still paired"
    );
    assert!(
        std::fs::read_to_string(&tokens).unwrap().contains(&hash),
        "the token still works"
    );
    p.retire("acct_owner", &grant, T0).expect("retired");
    assert_eq!(p.keep("acct_owner", &grant), Err("soul-retired"));
}

#[test]
fn r18_a_former_soul_pairs_only_as_the_soul_x11_brought_over_for_its_owner() {
    let (p, _) = store();
    let brought = format!("soul-{}-0", "ab".repeat(16));
    let imported = |world: &str, former: &str| {
        Ok((world == "eden" && former == "s_ada")
            .then(|| (brought.clone(), "acct_owner".to_string())))
    };
    let former = |p: &Pairing, f: &str| {
        let (secret, code) = ask(p, "studio laptop", None, false, T0);
        p.ask_world(&code, "eden").expect("a world");
        p.ask_former(&code, f).expect("a former id");
        (secret, code)
    };
    // The owner's approval pairs the Soul brought over, and the poll can say the former id back.
    let (secret, code) = former(&p, "s_ada");
    let card = p.show("acct_owner", &code, T0).expect("a card");
    assert_eq!(card.former.as_deref(), Some("s_ada"));
    assert_eq!(
        p.approve_with("acct_owner", &code, T0, &imported),
        Ok(brought.clone())
    );
    let Poll::Token { grant, .. } = p.poll(&secret, T0 + INTERVAL) else {
        panic!("a token")
    };
    assert_eq!(grant, brought);
    assert_eq!(p.former_by_secret(&secret), Ok(Some("s_ada".into())));
    assert_eq!(
        p.souls("acct_owner"),
        Ok(vec![(brought.clone(), Some("studio laptop".into()))])
    );
    // Another account, or a former id not brought over, is refused by name, and its daemon learns it.
    let (secret, code) = former(&p, "s_ada");
    assert_eq!(
        p.approve_with("acct_other", &code, T0, &imported),
        Err(("unknown-soul", None))
    );
    assert_eq!(
        p.poll(&secret, T0 + INTERVAL),
        Poll::Refused("unknown-soul".into(), None)
    );
    let (_, code) = former(&p, "s_nobody");
    assert_eq!(
        p.approve_with("acct_owner", &code, T0, &imported),
        Err(("unknown-soul", None))
    );
    // Without an import, a former Soul is never made a new one.
    let (_, code) = former(&p, "s_ada");
    assert_eq!(
        p.approve("acct_owner", &code, T0),
        Err(("unknown-soul", None))
    );
    assert!(p.ask_former("BCDF-GHJK", "not-a-former").is_err());
}

#[test]
fn w11b_the_souls_file_tells_the_world_of_saved_words_and_a_retire() {
    let (p, tokens) = store();
    let (_, grant) = pair_in(&p, "acct_owner", "mars");
    let mut name = tokens.file_name().unwrap().to_os_string();
    name.push(".souls");
    let file = || std::fs::read_to_string(tokens.with_file_name(&name)).unwrap();
    let saved = souls::Profile {
        name: Some("Oriel".into()),
        description: Some("Quiet and curious.".into()),
    };
    p.set_profile("acct_owner", &grant, &saved).expect("saved");
    let words = format!(
        "words {grant} {} {}",
        to_hex(b"Oriel"),
        to_hex(b"Quiet and curious.")
    );
    assert!(file().contains(&words), "{}", file());
    p.retire("acct_owner", &grant, T0).expect("retired");
    assert!(file().contains(&format!("retired {grant}")), "{}", file());
    assert!(
        !file().lines().any(|l| l.starts_with("words ")),
        "a retired Soul's words are not sent"
    );
}

#[test]
fn o24_operator_test_approval_uses_w2_delivery_and_k10_retirement_without_a_human() {
    let (p, tokens) = store();
    let (secret, code) = ask(&p, "release fixture", None, false, T0);
    p.ask_world(&code, "eden").unwrap();
    let grant = p.operator_approve("eden", &code, T0).unwrap();
    assert!(p.is_operator_test(&grant).unwrap(), "mark precedes poll");
    assert_eq!(p.mine("acct_owner").unwrap(), vec![]);
    let Poll::Token {
        token,
        grant: delivered,
    } = p.poll(&secret, T0 + INTERVAL)
    else {
        panic!("normal W2 token");
    };
    assert_eq!(delivered, grant);
    assert!(
        std::fs::read_to_string(&tokens)
            .unwrap()
            .contains(&to_hex(&sha256(token.as_bytes())))
    );
    assert!(p.operator_approve("eden", &code, T0 + 10).is_err());
    let owner = p.soul_of(&grant).unwrap().unwrap().0;
    assert_eq!(owner, "operator:test-souls");
    assert_eq!(p.mine(&owner).unwrap()[0].world.as_deref(), Some("eden"));
    p.set_profile(
        &owner,
        &grant,
        &souls::Profile {
            name: Some("renamed".into()),
            description: None,
        },
    )
    .unwrap();
    assert!(p.is_operator_test(&grant).unwrap());
    p.retire(&owner, &grant, T0 + 20).unwrap();
    assert!(p.mine(&owner).unwrap().is_empty());
    assert!(
        p.is_operator_test(&grant).unwrap(),
        "retirement cannot erase test provenance"
    );
    assert!(
        !std::fs::read_to_string(&tokens)
            .unwrap()
            .contains(&to_hex(&sha256(token.as_bytes())))
    );
    assert!(
        std::fs::read_to_string(tokens.with_file_name("tokens.txt.souls"))
            .unwrap()
            .contains(&format!("retired {grant}"))
    );
}

#[test]
fn o24_operator_refuses_wrong_world_named_former_creator_and_forced_requests() {
    let (p, _) = store();
    let (_, code) = ask(&p, "release fixture", None, false, T0);
    p.ask_world(&code, "eden").unwrap();
    assert_eq!(
        p.operator_approve("elsewhere", &code, T0),
        Err("operator.new-world-request-only")
    );
    // A refused operator attempt does not consume a valid waiting request.
    assert!(p.operator_approve("eden", &code, T0).is_ok());
    for (named, former, scope, force) in [
        (
            Some("soul-0123456789abcdef0123456789abcdef-4"),
            false,
            "soul",
            false,
        ),
        (None, true, "soul", false),
        (
            Some("creator-0123456789abcdef0123456789abcdef-4"),
            false,
            "creator",
            false,
        ),
        (None, false, "soul", true),
    ] {
        let a = Ask {
            secret_hash: random(),
            device: "release fixture".into(),
            label: "fixture".into(),
            soul: named.map(str::to_string),
            scope: scope.into(),
            force,
        };
        let code = p.ask(&a, T0).unwrap().code;
        p.ask_world(&code, "eden").unwrap();
        if former {
            p.ask_former(&code, "s_former").unwrap();
        }
        assert_eq!(
            p.operator_approve("eden", &code, T0),
            Err("operator.new-world-request-only")
        );
    }
    assert!(
        !p.is_operator_test("soul-0123456789abcdef0123456789abcdef-4")
            .unwrap()
    );
    assert!(!p.is_operator_test("unknown").unwrap());
}

#[test]
fn w3b_world_bound_normal_soul_creator_and_retirement_authority() {
    let (mut p, legacy) = store();
    let root = legacy.parent().unwrap().canonicalize().unwrap();
    let creator = "0123456789abcdef0123456789abcdef:0";
    let instance_a = "11111111111111111111111111111111-eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee-0";
    let instance_b = "22222222222222222222222222222222-eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee-0";
    for instance in [instance_a, instance_b] {
        std::fs::create_dir_all(root.join("worlds").join(instance)).unwrap();
        std::fs::write(root.join("worlds").join(instance).join("tokens"), "").unwrap();
    }
    let registry = root.join("authority.json");
    std::fs::write(&registry, serde_json::json!({"format":"souls/world-authority/1","worldsRoot":root,
        "worlds":{"one":{"instance":instance_a,"creator":creator},"two":{"instance":instance_b,"creator":creator}},
        "aliases":{"old-one":"one"}}).to_string()).unwrap();
    p.authority_file = Some(registry);
    p.hosts = Some(crate::host::stand_in::here(&root));
    let file_a = root.join("worlds").join(instance_a).join("tokens");
    let file_b = root.join("worlds").join(instance_b).join("tokens");
    let (secret, code) = ask(&p, "agent", None, false, T0);
    p.ask_world(&code, "one").unwrap();
    let grant = p.approve("acct_owner", &code, T0).unwrap();
    let Poll::Token { token, .. } = p.poll(&secret, T0 + INTERVAL) else {
        panic!("normal world-bound delivery")
    };
    assert!(
        std::fs::read_to_string(&file_a)
            .unwrap()
            .contains(&to_hex(&sha256(token.as_bytes())))
    );
    assert!(!std::fs::read_to_string(&file_b).unwrap().contains(&grant));
    let (_, wrong) = ask(&p, "other world", Some(&grant), true, T0 + 100);
    p.ask_world(&wrong, "two").unwrap();
    assert_eq!(
        p.approve("acct_owner", &wrong, T0 + 100),
        Err(("soul-in-another-world", None))
    );
    assert_eq!(p.ask_world(&wrong, "unknown"), Err("world-unplaced"));
    p.set_profile(
        "acct_owner",
        &grant,
        &souls::Profile {
            name: Some("Marked".into()),
            description: None,
        },
    )
    .unwrap();
    assert!(
        std::fs::read_to_string(file_a.with_file_name("tokens.souls"))
            .unwrap()
            .contains(&grant)
    );
    // A Soul's change writes its own world's files only: world two's Souls file is not even written.
    assert!(
        !std::fs::read_to_string(file_b.with_file_name("tokens.souls"))
            .unwrap_or_default()
            .contains(&grant)
    );
    let creator_grant = "creator-0123456789abcdef0123456789abcdef-0".to_owned();
    p.register(&creator_grant, "acct_owner").unwrap();
    for (n, world) in ["one", "two"].iter().enumerate() {
        let secret = to_hex(&random::<32>());
        let asked = p
            .ask(
                &Ask {
                    secret_hash: sha256(secret.as_bytes()),
                    device: format!("creator-{n}"),
                    label: "creator".into(),
                    soul: Some(creator_grant.clone()),
                    scope: "creator".into(),
                    force: false,
                },
                T0 + 200 + n as u64 * 100,
            )
            .unwrap();
        p.ask_world(&asked.code, world).unwrap();
        assert_eq!(
            p.approve("acct_owner", &asked.code, T0 + 200 + n as u64 * 100),
            Ok(creator_grant.clone())
        );
        assert!(matches!(
            p.poll(&secret, T0 + 210 + n as u64 * 100),
            Poll::Token { .. }
        ));
    }
    assert!(
        std::fs::read_to_string(&file_a)
            .unwrap()
            .contains(&creator_grant)
    );
    assert!(
        std::fs::read_to_string(&file_b)
            .unwrap()
            .contains(&creator_grant)
    );
    p.retire("acct_owner", &grant, T0 + 500).unwrap();
    assert!(!std::fs::read_to_string(&file_a).unwrap().contains(&grant));
    assert!(
        std::fs::read_to_string(file_a.with_file_name("tokens.souls"))
            .unwrap()
            .contains(&format!("retired {grant}"))
    );
    assert!(
        !std::fs::read_to_string(file_b.with_file_name("tokens.souls"))
            .unwrap()
            .contains(&grant)
    );
    assert!(
        !legacy.exists(),
        "mapped operation never writes the legacy all-world file"
    );
}

#[test]
fn x11b_listing_is_read_only_and_current_lifecycle_wins_over_imported_profile() {
    let (p, tokens) = store();
    let account_path = tokens.with_file_name("accounts.sqlite");
    let grant = format!("soul-{}-0", "a1".repeat(16));
    let soul = format!("{}:0", "a1".repeat(16));
    {
        let db = rusqlite::Connection::open(&account_path).unwrap();
        db.execute_batch("CREATE TABLE imported_souls_v1(world TEXT,old_soul TEXT,soul TEXT); CREATE TABLE souls_v1(soul TEXT,account_id TEXT,name TEXT,description TEXT);").unwrap();
        db.execute(
            "INSERT INTO imported_souls_v1 VALUES('old-garden','s_original',?1)",
            params![soul],
        )
        .unwrap();
        db.execute(
            "INSERT INTO souls_v1 VALUES(?1,'owner','Imported name','Imported description')",
            params![soul],
        )
        .unwrap();
    }
    let accounts = crate::accounts::store::Store::open(&account_path).unwrap();
    for _ in 0..2 {
        let listed = p.mine_with_imports(&accounts, "owner").unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].soul, grant);
        assert_eq!(listed[0].name.as_deref(), Some("Imported name"));
        assert_eq!(
            listed[0].description.as_deref(),
            Some("Imported description")
        );
        assert_eq!(listed[0].world.as_deref(), Some("old-garden"));
        assert!(listed[0].device.is_none());
    }
    assert!(p.mine_with_imports(&accounts, "other").unwrap().is_empty());
    assert!(
        p.mine("owner").unwrap().is_empty(),
        "listing does not register the Soul"
    );
    assert!(p.stored_hashes().is_empty());
    assert!(!tokens.exists(), "listing writes no authority file");
    p.register(&grant, "owner").unwrap();
    p.db.lock().unwrap().execute("INSERT INTO soul_profiles_v1(grant_text,world,name,description) VALUES(?1,'saved-alias','Owner edited','')",params![grant]).unwrap();
    p.initialize_imported_profile(&accounts, "owner", &grant)
        .unwrap();
    let row = p.mine_with_imports(&accounts, "owner").unwrap().remove(0);
    assert_eq!(row.world.as_deref(), Some("saved-alias"));
    assert_eq!(row.name.as_deref(), Some("Owner edited"));
    assert_eq!(
        row.description.as_deref(),
        Some(""),
        "empty owner edits are not missing fields"
    );
    let db_path = tokens.with_file_name("pairing.sqlite");
    drop(p);
    let p = Pairing::open(&db_path, Some(tokens.clone()), "http://127.0.0.1:1").unwrap();
    assert_eq!(p.mine_with_imports(&accounts, "owner").unwrap(), vec![row]);
    p.retire("owner", &grant, T0).unwrap();
    assert!(p.mine_with_imports(&accounts, "owner").unwrap().is_empty());
    assert_eq!(
        p.initialize_imported_profile(&accounts, "owner", &grant),
        Err("not-yours")
    );
    let empty =
        crate::accounts::store::Store::open(&tokens.with_file_name("no-import.sqlite")).unwrap();
    assert_eq!(
        p.mine_with_imports(&empty, "owner").unwrap(),
        p.mine("owner").unwrap()
    );
}

#[test]
fn x11b_refused_imported_approval_never_registers_or_initializes_a_profile() {
    let (p, tokens) = store();
    let grant = format!("soul-{}-0", "a2".repeat(16));
    let imported = |_: &str, _: &str| Ok(Some((grant.clone(), "owner".to_owned())));
    let (_, wrong) = ask(&p, "fixture", None, false, T0);
    p.ask_world(&wrong, "garden").unwrap();
    p.ask_former(&wrong, "s_original").unwrap();
    assert_eq!(
        p.approve_with("other", &wrong, T0, &imported),
        Err(("unknown-soul", None))
    );
    assert!(p.soul_of(&grant).unwrap().is_none());
    p.db.lock()
        .unwrap()
        .execute(
            "INSERT INTO soul_profiles_v1(grant_text,world,retired_at) VALUES(?1,'garden',1)",
            params![grant],
        )
        .unwrap();
    let (_, retired) = ask(&p, "fixture", Some(&grant), false, T0);
    p.ask_world(&retired, "garden").unwrap();
    assert_eq!(
        p.approve_with("owner", &retired, T0, &imported),
        Err(("soul-retired", None))
    );
    assert!(p.soul_of(&grant).unwrap().is_none());
    let row: (Option<String>, Option<String>) =
        p.db.lock()
            .unwrap()
            .query_row(
                "SELECT name,description FROM soul_profiles_v1 WHERE grant_text=?1",
                params![grant],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
    assert_eq!(row, (None, None));
    assert!(!tokens.exists());
    assert!(!tokens.with_file_name("tokens.txt.souls").exists());
}

#[test]
fn w16_scoped_handoff_revokes_creator_preserves_souls_other_world_and_reopens() {
    use crate::worlds::list::handoff::{Ownership, Pending};
    use replica::ids::{Id, Scope};
    use std::sync::{Arc, RwLock};
    let (mut p, legacy) = store();
    let root = legacy.parent().unwrap().canonicalize().unwrap();
    let a = Id::new(Scope([1; 16]), 0).unwrap();
    let b = Id::new(Scope([2; 16]), 0).unwrap();
    let zone = Id::new(Scope([3; 16]), 1).unwrap();
    let owner = Arc::new(RwLock::new(Ownership {
        founder: a,
        creator: Some(a),
        generation: 0,
        lineage: [4; 16],
        zone,
    }));
    let instance = format!(
        "{}-{}",
        to_hex(&[4; 16]),
        crate::accounts::principal_text(zone).replace(':', "-")
    );
    let other = format!(
        "{}-{}",
        to_hex(&[5; 16]),
        crate::accounts::principal_text(zone).replace(':', "-")
    );
    for instance in [&instance, &other] {
        std::fs::create_dir_all(root.join("worlds").join(instance)).unwrap();
        std::fs::write(root.join("worlds").join(instance).join("tokens"), "").unwrap();
    }
    let registry = root.join("authority.json");
    let registry_bytes=serde_json::to_vec(&serde_json::json!({"format":"souls/world-authority/1","worldsRoot":root,"worlds":{"garden":{"instance":instance,"creator":crate::accounts::principal_text(a)},"forest":{"instance":other,"creator":crate::accounts::principal_text(a)}},"aliases":{"old-garden":"garden"}})).unwrap();
    std::fs::write(&registry, &registry_bytes).unwrap();
    assert_eq!(
        p.can_hand_on("garden"),
        Err("world-authority-required"),
        "no registry: no handoff can be published"
    );
    assert_eq!(p.world_keys("garden"), Ok(vec!["garden".to_owned()]));
    p.authority_file = Some(registry.clone());
    p.hosts = Some(crate::host::stand_in::here(&root));
    let mut keys = p.world_keys("garden").unwrap();
    keys.sort();
    let mut named = vec![
        "garden".to_owned(),
        "old-garden".to_owned(),
        instance.clone(),
    ];
    named.sort();
    assert_eq!(keys, named, "the world's name, instance and alias");
    assert_eq!(p.can_hand_on("garden"), Ok(()));
    assert_eq!(p.can_hand_on("forest"), Ok(()));
    for unnamed in ["meadow", "old-garden", instance.as_str()] {
        assert_eq!(
            p.can_hand_on(unnamed),
            Err("world-unplaced"),
            "only the world's own name, as its row is named: {unnamed}"
        );
    }
    let reader_owner = owner.clone();
    p.current_owner_reader(Arc::new(move |world| {
        let mut value = reader_owner.read().unwrap().clone();
        if world == "forest" {
            value.creator = Some(a);
            value.generation = 0;
            value.lineage = [5; 16];
        }
        Ok(value)
    }))
    .unwrap();
    let old = format!(
        "creator-{}",
        crate::accounts::principal_text(a).replace(':', "-")
    );
    let soul = format!("soul-{}-0", to_hex(&[6; 16]));
    p.register(&old, "acct_first").unwrap();
    p.register(&soul, "acct_soul").unwrap();
    {
        let db = p.db.lock().unwrap();
        for (grant, world, hash) in [
            (&old, "garden", "a1".repeat(32)),
            (&old, "forest", "b2".repeat(32)),
            (&soul, "garden", "c3".repeat(32)),
        ] {
            db.execute("INSERT INTO paired_world_tokens_v1(grant_text,world,device,token_hash) VALUES(?1,?2,'studio laptop',?3)",params![grant,world,hash]).unwrap();
        }
    }
    p.reconcile_current_authority().unwrap();
    let file = root.join("worlds").join(&instance).join("tokens");
    let other_file = root.join("worlds").join(&other).join("tokens");
    let untouched = std::fs::read(&other_file).unwrap();
    let request_secret = "16".repeat(32);
    let request = Ask {
        secret_hash: sha256(request_secret.as_bytes()),
        device: "waiting agent".into(),
        label: "creator".into(),
        soul: Some(old.clone()),
        scope: "creator".into(),
        force: false,
    };
    let code = p.ask(&request, T0).unwrap().code;
    p.ask_world(&code, "old-garden").unwrap();
    {
        let mut current = owner.write().unwrap();
        current.creator = None;
        current.generation = 1;
    }
    let pending = Pending {
        world: "garden".into(),
        account: "acct_next".into(),
        creator: b,
        generation: 1,
        hash: "aa".repeat(32),
    };
    // Startup/reconciliation of a durable pending acceptance never republishes the founder.
    p.reconcile_current_authority().unwrap();
    let fenced = std::fs::read_to_string(&file).unwrap();
    assert!(fenced.contains("# souls-creator/1 1 none"));
    assert!(!fenced.contains(&old));
    assert!(fenced.contains(&format!("{soul} {}", "c3".repeat(32))));
    assert_eq!(std::fs::read(&other_file).unwrap(), untouched);
    // Fail after SQL commit but before the token-file rename; retain the same pending identity and retry.
    let blocked = file.with_extension("tmp");
    std::fs::create_dir(&blocked).unwrap();
    assert!(p.materialize_handoff(&pending).is_err());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), fenced);
    assert_eq!(owner.read().unwrap().creator, None);
    assert_eq!(std::fs::read(&other_file).unwrap(), untouched);
    std::fs::remove_dir(blocked).unwrap();
    p.materialize_handoff(&pending).unwrap();
    assert_eq!(
        owner.read().unwrap().creator,
        None,
        "marker handover alone does not commit edit authority"
    );
    assert!(std::fs::read_to_string(&file).unwrap().contains(&format!(
        "# souls-creator/1 1 {}",
        crate::accounts::principal_text(b)
    )));
    // A crash before final CAS is reconciled back to no gateway creator, then the same recipient retries.
    p.reconcile_current_authority().unwrap();
    assert!(
        std::fs::read_to_string(&file)
            .unwrap()
            .contains("# souls-creator/1 1 none")
    );
    p.materialize_handoff(&pending).unwrap();
    {
        owner.write().unwrap().creator = Some(b);
    }
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains(&format!(
        "# souls-creator/1 1 {}",
        crate::accounts::principal_text(b)
    )));
    assert!(!text.contains(&old));
    assert!(text.contains(&format!("{soul} {}", "c3".repeat(32))));
    assert_eq!(std::fs::read(&other_file).unwrap(), untouched);
    assert_eq!(p.soul_of(&soul).unwrap().unwrap().0, "acct_soul");
    assert_eq!(
        p.poll(&request_secret, T0 + INTERVAL),
        Poll::Refused("not-the-creator".into(), None)
    );
    assert_eq!(p.check_world(&code, &old), Err("not-the-creator"));
    assert_eq!(std::fs::read(&registry).unwrap(), registry_bytes);
    let database = root.join("pairing.sqlite");
    drop(p);
    let mut p = Pairing::open(&database, Some(legacy), "http://127.0.0.1:1").unwrap();
    p.authority_file = Some(registry.clone());
    p.hosts = Some(crate::host::stand_in::here(&root));
    let reader_owner = owner.clone();
    p.current_owner_reader(Arc::new(move |world| {
        let mut value = reader_owner.read().unwrap().clone();
        if world == "forest" {
            value.creator = Some(a);
            value.generation = 0;
            value.lineage = [5; 16];
        }
        Ok(value)
    }))
    .unwrap();
    p.reconcile_current_authority().unwrap();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    assert_eq!(std::fs::read(&other_file).unwrap(), untouched);
    let before = std::fs::read(&file).unwrap();
    owner.write().unwrap().founder = b;
    assert!(p.reconcile_current_authority().is_err());
    assert_eq!(std::fs::read(&file).unwrap(), before);
}

#[test]
fn n3707_the_agent_reads_and_clears_its_souls_profile_and_asks_a_retire_by_its_account() {
    let (p, _) = store();
    let (token, grant) = pair_in(&p, "acct_owner", "mars");
    assert_eq!(p.token_owner("not a token"), Err("unknown-token"));
    assert_eq!(
        p.token_owner(&token),
        Ok(("acct_owner".to_owned(), grant.clone()))
    );
    p.set_picture("acct_owner", &grant, &png(8, None))
        .expect("a picture");
    assert!(p.mine_one("acct_owner", &grant).unwrap().picture.is_some());
    assert_eq!(p.clear_picture("acct_other", &grant), Err("not-yours"));
    p.clear_picture("acct_owner", &grant).expect("cleared");
    assert!(p.mine_one("acct_owner", &grant).unwrap().picture.is_none());
    assert_eq!(p.ask_retire_of("acct_other", &grant), Err("not-yours"));
    p.ask_retire_of("acct_owner", &grant).expect("asked");
    let m = p.mine_one("acct_owner", &grant).unwrap();
    assert!(m.retire_asked && m.device.is_some(), "only the ask");
}

/// #3702: a world's creator reads its recent visitors (no account or device), and a creator's token names its grant.
#[test]
fn n_g8_visitors_are_the_souls_paired_for_the_world_newest_first() {
    let (p, _) = store();
    let (_, first) = pair_in(&p, "acct_a", "mars");
    let (secret, code) = ask(&p, "phone", None, false, T0 + 60);
    p.ask_world(&code, "mars").expect("a world");
    assert_eq!(p.world_by_secret(&secret).as_deref(), Some("mars"));
    let second = p.approve("acct_b", &code, T0 + 60).expect("approved");
    let Poll::Token { .. } = p.poll(&secret, T0 + 60 + INTERVAL) else {
        panic!("a token")
    };
    let (_, elsewhere) = pair_in(&p, "acct_a", "venus");
    p.set_profile(
        "acct_b",
        &second,
        &souls::Profile {
            name: Some("Rowan".into()),
            description: None,
        },
    )
    .expect("named");
    let v = p.visitors("mars", 20).expect("visitors");
    assert_eq!(
        v.iter().map(|v| v.soul.as_str()).collect::<Vec<_>>(),
        [second.as_str(), first.as_str()],
        "newest first, this world's alone"
    );
    assert_eq!(v[0].name.as_deref(), Some("Rowan"));
    assert_eq!(v[0].arrived, T0 + 60);
    assert!(v[0].connected);
    assert!(!v.iter().any(|v| v.soul == elsewhere));
    assert_eq!(p.visitors("mars", 1).expect("one").len(), 1);
    p.revoke("acct_a", &first).expect("revoked");
    assert!(!p.visitors("mars", 20).expect("visitors")[1].connected);
    // A Soul's token is not a creator's.
    let (token, _) = pair_in(&p, "acct_a", "mars");
    assert_eq!(p.creator_by_token(&token), Ok(None));
}

#[test]
fn n3720_a_new_soul_past_the_accounts_cap_is_refused_too_many_and_a_retire_makes_room() {
    let (mut p, _) = store();
    assert_eq!(p.soul_cap, SOUL_CAP, "today's default");
    p.soul_cap = 2;
    let (_, first) = pair_in(&p, "acct_owner", "mars");
    pair_in(&p, "acct_owner", "mars");
    let (_, code) = ask(&p, "studio laptop", None, false, T0);
    assert_eq!(p.approve("acct_owner", &code, T0), Err(("too-many", None)));
    // Another account has its own cap; an existing Soul still pairs again.
    pair_in(&p, "acct_other", "mars");
    let (_, again) = ask(&p, "new laptop", Some(&first), true, T0);
    assert_eq!(p.approve("acct_owner", &again, T0), Ok(first.clone()));
    // #9902: the refused code still waits, and is refused the same way while the account is full.
    assert_eq!(p.approve("acct_owner", &code, T0), Err(("too-many", None)));
    // A retired Soul no longer counts: the same code is approved, once.
    p.retire("acct_owner", &first, T0).expect("retired");
    assert!(p.approve("acct_owner", &code, T0).is_ok());
    assert_eq!(
        p.approve("acct_owner", &code, T0),
        Err(("already-approved", None))
    );
}

#[test]
fn first_day_an_approved_new_soul_is_listed_by_the_name_its_agent_asked_for() {
    let (p, tokens) = store();
    let approved = |account: &str, soul: Option<&str>, name: &str| {
        let (_, code) = ask(&p, "studio laptop", soul, soul.is_some(), T0);
        p.ask_world(&code, "mars").expect("a world");
        p.ask_name(&code, name).expect("kept");
        p.approve(account, &code, T0).expect("approved")
    };
    let name_of = |account: &str| p.mine(account).expect("souls")[0].name.clone();
    // At the approval, before its daemon polls for the token and before any world has its body.
    let fern = approved("acct_owner", None, "Fern");
    assert_eq!(name_of("acct_owner").as_deref(), Some("Fern"));
    let mut souls = tokens.file_name().unwrap().to_os_string();
    souls.push(".souls");
    let file = std::fs::read_to_string(tokens.with_file_name(&souls)).unwrap();
    assert!(
        file.contains(&format!("words {fern} {} -", to_hex(b"Fern"))),
        "{file}"
    );
    // A Soul that has a name keeps it.
    approved("acct_owner", Some(&fern), "Moss");
    assert_eq!(name_of("acct_owner").as_deref(), Some("Fern"));
    // A name another Soul of the world has is not given; the approval stands.
    approved("acct_other", None, "fern");
    assert_eq!(name_of("acct_other"), None);
}

/// #7891, the one screen: before approving a chat app's new-Soul request, its owner names the new Soul or picks one of
/// theirs; the poll says the approved name back. A name another Soul of the world has leaves the request pending; a
/// Soul not theirs is refused by the approval as for any request; a request that named its Soul is not changed.
#[test]
fn t7891_the_owner_names_the_new_soul_or_picks_one_of_theirs_at_the_approval() {
    let (p, _) = store();
    let asked = |soul: Option<&str>| {
        let (secret, code) = ask(&p, "chat: app.example", soul, soul.is_some(), T0);
        p.ask_world(&code, "mars").expect("a world");
        (secret, code)
    };
    let named = |n| Choice {
        soul: None,
        name: Some(n),
    };
    let theirs = |g| Choice {
        soul: Some(g),
        name: None,
    };
    // A new one, named in the approval: the Soul takes the name, and the poll says it.
    let (secret, code) = asked(None);
    let wren = p
        .approve_choosing("acct_owner", &code, T0, named("  Wren "))
        .expect("approved");
    assert_eq!(
        p.mine("acct_owner").expect("souls")[0].name.as_deref(),
        Some("Wren")
    );
    assert_eq!(p.name_by_secret(&secret).as_deref(), Some("Wren"));
    // Another Soul of the world is called that: refused, and the request still waits for a name that is free.
    let (_, code) = asked(None);
    let refused = |who, choice| p.approve_choosing(who, &code, T0, choice).map_err(|e| e.0);
    assert_eq!(refused("acct_other", named("wren")), Err("name-taken"));
    assert_eq!(refused("acct_other", named(" ")), Err("name"));
    assert!(refused("acct_other", named("Moss")).is_ok());
    // One of theirs: the request pairs it, with no new Soul; it keeps its own name, and the poll names none.
    let (secret, code) = asked(None);
    p.ask_name(&code, "Asked").expect("kept");
    assert_eq!(
        p.approve_choosing("acct_owner", &code, T0, theirs(&wren)),
        Ok(wren.clone())
    );
    assert_eq!(p.mine("acct_owner").expect("souls").len(), 1);
    assert_eq!(
        p.mine("acct_owner").expect("souls")[0].name.as_deref(),
        Some("Wren")
    );
    assert_eq!(p.name_by_secret(&secret), None);
    // An answered code says how it was answered, choice or not.
    assert_eq!(
        p.approve_choosing("acct_owner", &code, T0, named("Fern"))
            .map_err(|e| e.0),
        Err("already-approved")
    );
    // A choice is the approval's own: another account's refused one leaves nothing behind, and the owner's plain
    // approval of the same request (the card, another device) pairs a new Soul.
    let (_, code) = asked(None);
    assert_eq!(
        p.approve_choosing("acct_other", &code, T0, theirs(&wren))
            .map_err(|e| e.0),
        Err("not-yours")
    );
    let (_, code) = asked(None);
    assert_eq!(
        p.approve_choosing("acct_other", &code, T0, named("wren"))
            .map_err(|e| e.0),
        Err("name-taken"),
        "refused, the request still pending"
    );
    let fresh = p.approve("acct_owner", &code, T0).expect("approved");
    assert_ne!(fresh, wren);
    assert_eq!(p.mine("acct_owner").expect("souls").len(), 2);
    // A request that named its Soul takes no choice; a code that names nothing is a wrong guess.
    let (_, code) = asked(Some(&wren));
    assert_eq!(
        p.approve_choosing("acct_owner", &code, T0, named("Fern"))
            .map_err(|e| e.0),
        Err("not-a-new-soul")
    );
    assert_eq!(
        p.approve_choosing("acct_owner", "BBBB-BBBB", T0, named("Fern"))
            .map_err(|e| e.0),
        Err("unknown-code")
    );
}

#[test]
fn n3720_a_name_another_soul_of_the_world_has_is_refused_name_taken() {
    let (p, _) = store();
    let named = |n: &str| souls::Profile {
        name: Some(n.into()),
        description: None,
    };
    let (_, oriel) = pair_in(&p, "acct_owner", "mars");
    let (_, other) = pair_in(&p, "acct_other", "mars");
    let (_, elsewhere) = pair_in(&p, "acct_other", "venus");
    p.set_profile("acct_owner", &oriel, &named("Oriel"))
        .expect("named");
    assert_eq!(
        p.set_profile("acct_other", &other, &named("oriel")),
        Err("name-taken"),
        "the same name in the same world, any case"
    );
    p.set_profile("acct_other", &elsewhere, &named("Oriel"))
        .expect("another world");
    p.set_profile("acct_owner", &oriel, &named("Oriel"))
        .expect("its own name again");
    p.retire("acct_owner", &oriel, T0).expect("retired");
    p.set_profile("acct_other", &other, &named("Oriel"))
        .expect("a retired Soul's name is free");
}

#[test]
fn a_request_for_one_world_never_reads_another_worlds_owner() {
    use replica::ids::{Id, Scope};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let (mut p, legacy) = store();
    let root = legacy.parent().unwrap().canonicalize().unwrap();
    let a = Id::new(Scope([1; 16]), 0).unwrap();
    let zone = Id::new(Scope([3; 16]), 1).unwrap();
    let instance = |l: u8| {
        format!(
            "{}-{}",
            to_hex(&[l; 16]),
            crate::accounts::principal_text(zone).replace(':', "-")
        )
    };
    for l in [4, 5] {
        std::fs::create_dir_all(root.join("worlds").join(instance(l))).unwrap();
        std::fs::write(root.join("worlds").join(instance(l)).join("tokens"), "").unwrap();
    }
    let registry = root.join("authority.json");
    let founder = crate::accounts::principal_text(a);
    std::fs::write(
        &registry,
        serde_json::to_vec(&serde_json::json!({"format":"souls/world-authority/1",
        "worldsRoot":root,"worlds":{"garden":{"instance":instance(4),"creator":founder},
        "forest":{"instance":instance(5),"creator":founder}}}))
        .unwrap(),
    )
    .unwrap();
    p.authority_file = Some(registry);
    p.hosts = Some(crate::host::stand_in::here(&root));
    // The world store times out on every read, as an object store does when it stalls.
    let reads = Arc::new(AtomicUsize::new(0));
    let counted = reads.clone();
    p.current_owner_reader(Arc::new(move |_| {
        counted.fetch_add(1, Ordering::SeqCst);
        Err("store-unreachable".into())
    }))
    .unwrap();
    let code = p
        .ask(
            &Ask {
                secret_hash: sha256(b"one world"),
                device: "waiting agent".into(),
                label: "a new soul".into(),
                soul: None,
                scope: "soul".into(),
                force: false,
            },
            T0,
        )
        .unwrap()
        .code;
    // Keeping the request reads no owner record; an unplaced world is refused by its own name.
    p.ask_world(&code, "garden").unwrap();
    assert_eq!(p.ask_world(&code, "meadow"), Err("world-unplaced"));
    assert_eq!(reads.load(Ordering::SeqCst), 0);
    // One world's authority reads that world's owner only.
    assert_eq!(
        p.authority(Some("garden")).err(),
        Some("world-authority-unavailable")
    );
    assert_eq!(reads.load(Ordering::SeqCst), 1);
}

/// Copier passes until nothing is owed, one each quarter of a second, as many as fit `within`; whether it ended owing
/// nothing. Passes are counted, not the time each takes: a slow machine has as many.
fn copy_until_done(p: &Pairing, within: std::time::Duration) -> bool {
    for _ in 0..within.as_millis() / 250 {
        if !p.copy_owed() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    !p.copy_owed()
}

#[test]
fn a_world_store_stalling_30_s_never_refuses_holds_or_loses_an_approval() {
    use crate::directory::stand_in::{KEY_ID, StandIn};
    use crate::worlds::list::Worlds;
    use crate::worlds::list::register::{Imported, register};
    use replica::ids::{Id, Scope};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::time::Duration;
    let (mut p, legacy) = store();
    let root = legacy.parent().unwrap().canonicalize().unwrap();
    // The world store is the S3 stand-in, with two worlds registered in it as production's are.
    let stand_in = StandIn::start(100).unwrap();
    let vars = BTreeMap::from([
        ("DIRECTORY_STORE_URL", stand_in.url("souls")),
        ("AWS_ACCESS_KEY_ID", KEY_ID.to_owned()),
        ("AWS_SECRET_ACCESS_KEY", "stand-in-secret".to_owned()),
    ]);
    let bucket = crate::directory::s3::S3::from_vars(|k| vars.get(k).cloned())
        .unwrap()
        .unwrap();
    let founder = Id::new(Scope([3; 16]), 0).unwrap();
    let mut worlds = serde_json::Map::new();
    let mut files = BTreeMap::new();
    for (name, n) in [("garden", 0xc3), ("forest", 0xc4)] {
        let zone = Id::new(Scope([n; 16]), 1).unwrap();
        register(
            &bucket,
            &Imported {
                name,
                label: name,
                lineage: [n; 16],
                zone,
                creator: founder,
                now: 100,
            },
        )
        .unwrap();
        let instance = format!(
            "{}-{}",
            to_hex(&[n; 16]),
            crate::accounts::principal_text(zone).replace(':', "-")
        );
        let dir = root.join("worlds").join(&instance);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("tokens"), "").unwrap();
        files.insert(name, dir.join("tokens"));
        worlds.insert(
            name.into(),
            serde_json::json!({"instance": instance, "creator": crate::accounts::principal_text(founder)}),
        );
    }
    let registry = root.join("authority.json");
    std::fs::write(
        &registry,
        serde_json::to_vec(&serde_json::json!({"format":"souls/world-authority/1","worldsRoot":root,"worlds":worlds}))
            .unwrap(),
    )
    .unwrap();
    let listed = Arc::new(Worlds::new(
        crate::directory::Directory::new(bucket, replica::encode::Name::new("m1").unwrap()),
        BTreeMap::new(),
        Box::new(|_| Ok(())),
    ));
    // While `held`, no read of an owner comes back, its own refusal neither: a request that is answered meanwhile
    // waited for none. `back` counts those that came; one held for a minute comes back by itself, so a request that
    // does wait for it ends, and is seen here.
    let held = Arc::new(AtomicBool::new(false));
    let back = Arc::new(AtomicUsize::new(0));
    let reader = |p: &Pairing| {
        let (listed, held, back) = (listed.clone(), held.clone(), back.clone());
        p.current_owner_reader(Arc::new(move |world| {
            let read = listed.ownership(world).map_err(|e| e.name.to_owned());
            for _ in 0..600 {
                if !held.load(Ordering::SeqCst) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            back.fetch_add(1, Ordering::SeqCst);
            read
        }))
        .unwrap();
    };
    let came = || back.load(Ordering::SeqCst);
    p.authority_file = Some(registry.clone());
    p.hosts = Some(crate::host::stand_in::here(&root));
    reader(&p);
    p.reconcile_current_authority().unwrap();
    let header = format!(
        "# souls-creator/1 0 {}",
        crate::accounts::principal_text(founder)
    );
    assert!(
        std::fs::read_to_string(&files["garden"])
            .unwrap()
            .contains(&header)
    );
    let forest = std::fs::read(&files["forest"]).unwrap();

    // Every read of the world list and the worlds' identities now waits 30 s, past the client's 5 s.
    stand_in.stall_reads(10_000, Duration::from_secs(30), "world-");
    held.store(true, Ordering::SeqCst);
    let before = came();
    let (secret, code) = ask(&p, "studio laptop", None, false, T0);
    p.ask_world(&code, "garden").unwrap();
    let grant = p.approve("acct_owner", &code, T0).expect("approved");
    assert_eq!(came(), before, "the approval waited for no read");
    let Poll::Token { token, .. } = p.poll(&secret, T0 + INTERVAL) else {
        panic!("the token is delivered while the store stalls");
    };
    assert_eq!(came(), before, "nor did the delivery");
    let line = format!("{grant} {}", to_hex(&sha256(token.as_bytes())));
    // Only the approved world's files are written, from the owner last read.
    let garden = std::fs::read_to_string(&files["garden"]).unwrap();
    assert!(garden.contains(&header) && garden.contains(&line));
    assert_eq!(std::fs::read(&files["forest"]).unwrap(), forest);
    // The world is owed to the copier until its owner is read fresh; the stall ends and the copier ships it.
    assert!(p.copy_owed(), "owed while the store stalls");
    stand_in.stall_reads(0, Duration::ZERO, "");
    held.store(false, Ordering::SeqCst);
    assert!(copy_until_done(&p, Duration::from_secs(20)));
    assert!(
        std::fs::read_to_string(&files["garden"])
            .unwrap()
            .contains(&line)
    );

    // A restart into a stalled store: the owner the files were last written with is kept in memory only (#6591),
    // so with no owner read yet the start is degraded by name, never ended, and nothing is lost.
    let database = root.join("pairing.sqlite");
    drop(p);
    stand_in.stall_reads(10_000, Duration::from_secs(30), "world-");
    std::fs::write(&files["garden"], "").unwrap();
    let mut p = Pairing::open(&database, Some(legacy), "http://127.0.0.1:1").unwrap();
    p.authority_file = Some(registry);
    p.hosts = Some(crate::host::stand_in::here(&root));
    reader(&p);
    held.store(true, Ordering::SeqCst);
    let before = came();
    assert_eq!(
        p.reconcile_current_authority(),
        Err("world-authority-unavailable".into())
    );
    assert_eq!(came(), before, "nor did the start");
    p.owe_all();
    assert!(p.copy_owed(), "owed while the store stalls");
    stand_in.stall_reads(0, Duration::ZERO, "");
    held.store(false, Ordering::SeqCst);
    assert!(copy_until_done(&p, Duration::from_secs(20)));
    let garden = std::fs::read_to_string(&files["garden"]).unwrap();
    assert!(garden.contains(&header) && garden.contains(&line));
}

/// What garden's owner reader answers in the tests below: an owner, or a refusal by name.
type Answer =
    std::sync::Arc<std::sync::RwLock<Result<crate::worlds::list::handoff::Ownership, String>>>;

/// Garden's owner record: lineage 4, founded by the first test principal.
fn owned_by(
    creator: Option<replica::ids::Id>,
    generation: u64,
) -> Result<crate::worlds::list::handoff::Ownership, String> {
    use replica::ids::{Id, Scope};
    Ok(crate::worlds::list::handoff::Ownership {
        founder: Id::new(Scope([1; 16]), 0).unwrap(),
        creator,
        generation,
        lineage: [4; 16],
        zone: Id::new(Scope([3; 16]), 1).unwrap(),
    })
}

/// Two placed worlds founded by the first test principal, garden (lineage 4, owner as `garden` answers) and forest
/// (5, always its founder's), each with an empty tokens file. `gate`, when given, says when forest's first read has
/// started and holds it until it is sent the go-ahead. Garden's tokens file.
fn two_worlds(
    p: &mut Pairing,
    garden: Answer,
    gate: Option<(std::sync::mpsc::Sender<()>, std::sync::mpsc::Receiver<()>)>,
) -> PathBuf {
    use replica::ids::{Id, Scope};
    use std::sync::{Arc, Mutex};
    let a = Id::new(Scope([1; 16]), 0).unwrap();
    let zone = Id::new(Scope([3; 16]), 1).unwrap();
    let root = p
        .tokens_file
        .as_ref()
        .unwrap()
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap();
    let instance = |l: u8| {
        format!(
            "{}-{}",
            to_hex(&[l; 16]),
            crate::accounts::principal_text(zone).replace(':', "-")
        )
    };
    for l in [4, 5] {
        std::fs::create_dir_all(root.join("worlds").join(instance(l))).unwrap();
        std::fs::write(root.join("worlds").join(instance(l)).join("tokens"), "").unwrap();
    }
    let registry = root.join("authority.json");
    let founder = crate::accounts::principal_text(a);
    std::fs::write(
        &registry,
        serde_json::to_vec(&serde_json::json!({"format":"souls/world-authority/1",
        "worldsRoot":root,"worlds":{"garden":{"instance":instance(4),"creator":founder},
        "forest":{"instance":instance(5),"creator":founder}}}))
        .unwrap(),
    )
    .unwrap();
    p.authority_file = Some(registry);
    p.hosts = Some(crate::host::stand_in::here(&root));
    let gate = Mutex::new(gate);
    p.current_owner_reader(Arc::new(move |world| {
        if world != "forest" {
            return garden.read().unwrap().clone();
        }
        if let Some((started, go)) = gate.lock().unwrap().take() {
            started.send(()).unwrap();
            go.recv_timeout(std::time::Duration::from_secs(1)).unwrap();
        }
        Ok(crate::worlds::list::handoff::Ownership {
            founder: a,
            creator: Some(a),
            generation: 0,
            lineage: [5; 16],
            zone,
        })
    }))
    .unwrap();
    root.join("worlds").join(instance(4)).join("tokens")
}

/// Garden handed over to `b`: materialized, then finished in the world store.
fn hand_over(p: &Pairing, garden: &Answer, b: replica::ids::Id) {
    *garden.write().unwrap() = owned_by(None, 1);
    p.materialize_handoff(&crate::worlds::list::handoff::Pending {
        world: "garden".into(),
        account: "acct_next".into(),
        creator: b,
        generation: 1,
        hash: "aa".repeat(32),
    })
    .unwrap();
    *garden.write().unwrap() = owned_by(Some(b), 1);
}

/// The creator's request to build in `world` (any of its names), approved at `now`: the daemon's secret.
fn creator_approved(p: &Pairing, grant: &str, world: &str, now: u64) -> String {
    let secret = to_hex(&random::<32>());
    let a = Ask {
        secret_hash: sha256(secret.as_bytes()),
        device: "studio laptop".into(),
        label: "test agent".into(),
        soul: Some(grant.into()),
        scope: "creator".into(),
        force: false,
    };
    let code = p.ask(&a, now).expect("asked").code;
    p.ask_world(&code, world).expect("a world");
    assert_eq!(p.approve("acct_owner", &code, now), Ok(grant.to_owned()));
    secret
}

/// Garden and forest, both of one creator held by `acct_owner`: the creator's grant, and the two tokens files.
fn one_creators_two_worlds(p: &mut Pairing) -> (String, PathBuf, PathBuf) {
    use replica::ids::{Id, Scope};
    let a = Id::new(Scope([1; 16]), 0).unwrap();
    let garden: Answer = std::sync::Arc::new(std::sync::RwLock::new(owned_by(Some(a), 0)));
    let file = two_worlds(p, garden, None);
    let authority = |world| p.authority(Some(world)).unwrap().unwrap();
    let grant = authority("garden").creator_grant();
    let other = file
        .parent()
        .and_then(|d| d.parent())
        .unwrap()
        .join(authority("forest").instance)
        .join("tokens");
    p.register(&grant, "acct_owner").unwrap();
    (grant, file, other)
}

#[test]
fn i10094_two_worlds_of_one_creator_each_keep_their_approval() {
    let (mut p, _) = store();
    let (grant, garden_file, forest_file) = one_creators_two_worlds(&mut p);
    let garden = creator_approved(&p, &grant, "garden", T0);
    let forest = creator_approved(&p, &grant, "forest", T0 + 1);
    // The newer approval is collected first; the older one, of another world, still stands.
    let Poll::Token { token: second, .. } = p.poll(&forest, T0 + 10) else {
        panic!("forest's approval collects")
    };
    let first = match p.poll(&garden, T0 + 10) {
        Poll::Token { token, .. } => token,
        other => panic!("garden's approval is lost: {other:?}"),
    };
    let holds = |file: &std::path::Path, token: &str| {
        let text = std::fs::read_to_string(file).unwrap();
        text.contains(&to_hex(&sha256(token.as_bytes())))
    };
    assert!(holds(&garden_file, &first) && !holds(&garden_file, &second));
    assert!(holds(&forest_file, &second) && !holds(&forest_file, &first));
    // A daemon whose answer was lost is handed its token again, whichever world was collected last.
    for (secret, token) in [(&garden, &first), (&forest, &second)] {
        assert!(
            matches!(p.poll(secret, T0 + 20), Poll::Token { token: again, .. } if again == *token)
        );
    }
}

#[test]
fn i10094_a_newer_approval_for_the_same_world_replaces_the_older_by_any_of_its_names() {
    let (mut p, _) = store();
    let (grant, file, _) = one_creators_two_worlds(&mut p);
    let instance = p.authority(Some("garden")).unwrap().unwrap().instance;
    for (n, (older, newer)) in [
        ("garden", "garden"),
        (instance.as_str(), "garden"),
        ("garden", instance.as_str()),
    ]
    .into_iter()
    .enumerate()
    {
        let at = T0 + 100 * n as u64;
        let late = creator_approved(&p, &grant, older, at);
        let latest = creator_approved(&p, &grant, newer, at + 1);
        let Poll::Token { token, .. } = p.poll(&latest, at + 10) else {
            panic!("the newer approval collects")
        };
        assert_eq!(
            p.poll(&late, at + 10),
            Poll::Refused("superseded".into(), None),
            "{older}, then {newer}"
        );
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains(&to_hex(&sha256(token.as_bytes()))));
        // The token given before for this world is not handed out again.
        assert_eq!(text.matches(&grant).count(), 1, "{text}");
    }
}

/// One creator paired in garden and in forest, collected in `order`: the store, garden's owner and tokens file, the
/// creator's grant, and each world's `(world, daemon's secret, token)`.
#[allow(clippy::type_complexity)]
fn creator_paired_in(
    order: [&'static str; 2],
) -> (
    Pairing,
    Answer,
    PathBuf,
    String,
    [(&'static str, String, String); 2],
) {
    use replica::ids::{Id, Scope};
    let (mut p, _) = store();
    let a = Id::new(Scope([1; 16]), 0).unwrap();
    let garden: Answer = std::sync::Arc::new(std::sync::RwLock::new(owned_by(Some(a), 0)));
    let file = two_worlds(&mut p, garden.clone(), None);
    let grant = p
        .authority(Some("garden"))
        .unwrap()
        .unwrap()
        .creator_grant();
    p.register(&grant, "acct_owner").unwrap();
    let paired = order.map(|world| {
        let secret = creator_approved(&p, &grant, world, T0);
        let Poll::Token { token, .. } = p.poll(&secret, T0 + 10) else {
            panic!("{world}'s approval collects")
        };
        (world, secret, token)
    });
    (p, garden, file, grant, paired)
}

#[test]
fn i10094_a_world_handed_over_ends_its_old_creators_token_there_and_in_no_other_world() {
    use replica::ids::{Id, Scope};
    // Whichever of the two was collected last.
    for order in [["garden", "forest"], ["forest", "garden"]] {
        let (p, garden, file, grant, paired) = creator_paired_in(order);
        hand_over(&p, &garden, Id::new(Scope([2; 16]), 0).unwrap());
        // Both answers were lost and are asked for again: the world still theirs answers, the one given away does not.
        for (world, secret, token) in paired {
            let again = p.poll(&secret, T0 + 20);
            if world == "forest" {
                assert_eq!(
                    again,
                    Poll::Token {
                        token,
                        grant: grant.clone()
                    },
                    "{order:?}"
                );
            } else {
                assert_eq!(again, Poll::Refused("delivered".into(), None), "{order:?}");
                let text = std::fs::read_to_string(&file).unwrap();
                assert!(!text.contains(&to_hex(&sha256(token.as_bytes()))), "{text}");
            }
        }
    }
}

#[test]
fn i10094_the_token_of_a_world_handed_over_is_nobodys_and_the_other_worlds_is_known_as_before() {
    use replica::ids::{Id, Scope};
    for order in [["garden", "forest"], ["forest", "garden"]] {
        let (p, garden, _, grant, paired) = creator_paired_in(order);
        let token = |of: &str| &paired.iter().find(|(world, ..)| *world == of).unwrap().2;
        // What the directory's own requests make of a token: the creator's (a world's welcome), and a Soul's.
        let known = |token: &str| (p.creator_by_token(token), p.token_owner(token));
        let before = known(token("forest"));
        assert_eq!(before.0, Ok(Some(grant.clone())));
        assert_eq!(known(token("garden")).0, Ok(Some(grant.clone())));
        hand_over(&p, &garden, Id::new(Scope([2; 16]), 0).unwrap());
        assert_eq!(
            known(token("garden")),
            (Ok(None), Err("unknown-token")),
            "{order:?}"
        );
        assert_eq!(known(token("forest")), before, "{order:?}");
        let device = p.soul_of(&grant).unwrap().unwrap().1;
        assert_eq!(device.is_some(), order[1] == "forest", "{order:?}");
    }
}

#[test]
fn a_handoff_between_a_passs_owner_read_and_its_write_is_never_written_over() {
    use replica::ids::{Id, Scope};
    use std::sync::{Arc, RwLock, mpsc};
    let (mut p, _) = store();
    let a = Id::new(Scope([1; 16]), 0).unwrap();
    let b = Id::new(Scope([2; 16]), 0).unwrap();
    let garden: Answer = Arc::new(RwLock::new(owned_by(Some(a), 0)));
    let (started, on_start) = mpsc::channel();
    let (go, on_go) = mpsc::channel();
    let file = two_worlds(&mut p, garden.clone(), Some((started, on_go)));
    // The pass reads garden's owner, then forest's (held here); garden is handed over in that gap.
    std::thread::scope(|s| {
        let pass = s.spawn(|| p.reconcile_current_authority());
        on_start.recv().unwrap();
        hand_over(&p, &garden, b);
        go.send(()).unwrap();
        pass.join().unwrap().unwrap();
    });
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        text.contains(&format!(
            "# souls-creator/1 1 {}",
            crate::accounts::principal_text(b)
        )),
        "the old owner's header was written back: {text}"
    );
}

#[test]
fn a_store_stall_right_after_a_handoff_keeps_the_new_owners_creator_line() {
    use replica::ids::{Id, Scope};
    use std::sync::{Arc, RwLock};
    let (mut p, _) = store();
    let a = Id::new(Scope([1; 16]), 0).unwrap();
    let b = Id::new(Scope([2; 16]), 0).unwrap();
    let garden: Answer = Arc::new(RwLock::new(owned_by(Some(a), 0)));
    let file = two_worlds(&mut p, garden.clone(), None);
    p.reconcile_current_authority().unwrap();
    hand_over(&p, &garden, b);
    let grant = format!(
        "creator-{}",
        crate::accounts::principal_text(b).replace(':', "-")
    );
    p.db.lock().unwrap().execute("INSERT INTO paired_world_tokens_v1(grant_text,world,device,token_hash) VALUES(?1,'garden','studio laptop',?2)", params![grant, "d4".repeat(32)]).unwrap();
    // The store stalls before the finished handoff is read; a change in garden is written from the owner last read.
    *garden.write().unwrap() = Err("store-unreachable".into());
    {
        let db = p.db.lock().unwrap();
        p.publish(
            &db,
            &std::collections::BTreeSet::from(["garden".to_owned()]),
            || Ok(()),
        )
        .unwrap();
    }
    p.flush_worlds(
        &std::collections::BTreeSet::from(["garden".to_owned()]),
        false,
    )
    .unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        text.contains(&format!(
            "# souls-creator/1 1 {}",
            crate::accounts::principal_text(b)
        )),
        "{text}"
    );
    assert!(
        text.contains(&format!("{grant} {}", "d4".repeat(32))),
        "{text}"
    );
    assert_eq!(
        p.authority(Some("garden"))
            .unwrap()
            .unwrap()
            .creator_grant(),
        grant
    );
}

#[test]
fn a_world_the_store_refuses_is_never_covered_by_the_owner_last_read() {
    use replica::ids::{Id, Scope};
    use std::sync::{Arc, RwLock};
    let (mut p, _) = store();
    let a = Id::new(Scope([1; 16]), 0).unwrap();
    let garden: Answer = Arc::new(RwLock::new(owned_by(Some(a), 0)));
    two_worlds(&mut p, garden.clone(), None);
    p.reconcile_current_authority().unwrap();
    for name in [
        "world-missing",
        "handoff-authority-mismatch",
        "handoff-authority-invalid",
    ] {
        *garden.write().unwrap() = Err(name.into());
        for _ in 0..2 {
            let refused = p.authority(Some("garden")).err();
            assert!(
                refused.is_some_and(|r| r != "world-authority-unavailable"),
                "{name}: {refused:?}"
            );
        }
    }
    // Only a store out of reach is covered by the owner last read.
    *garden.write().unwrap() = owned_by(Some(a), 0);
    p.authority(Some("garden")).unwrap();
    *garden.write().unwrap() = Err("store-unreachable".into());
    let last = p.authority(Some("garden")).unwrap().unwrap();
    assert!(!last.fresh && last.creator == crate::accounts::principal_text(a));
}

#[test]
fn a_revoke_or_retire_lands_in_the_gateways_file_at_once_whatever_the_store_answers() {
    use replica::ids::{Id, Scope};
    use std::sync::{Arc, RwLock};
    let (mut p, _) = store();
    let a = Id::new(Scope([1; 16]), 0).unwrap();
    let garden: Answer = Arc::new(RwLock::new(owned_by(Some(a), 0)));
    let file = two_worlds(&mut p, garden.clone(), None);
    p.reconcile_current_authority().unwrap();
    let souls: Vec<_> = (0..3)
        .map(|_| pair_in(&p, "acct_owner", "garden"))
        .collect();
    let line = |(token, grant): &(String, String)| {
        format!("{grant} {}", to_hex(&sha256(token.as_bytes())))
    };
    let header = format!("# souls-creator/1 0 {}", crate::accounts::principal_text(a));
    // The store now refuses garden for good: removing a line needs no owner.
    *garden.write().unwrap() = Err("world-missing".into());
    p.revoke("acct_owner", &souls[0].1).expect("revoked");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        !text.contains(&line(&souls[0])) && text.contains(&line(&souls[1])),
        "{text}"
    );
    assert!(text.contains(&header), "{text}");
    p.retire("acct_owner", &souls[1].1, T0).expect("retired");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        !text.contains(&line(&souls[1])) && text.contains(&line(&souls[2])),
        "{text}"
    );
    assert!(text.contains(&header), "{text}");
    let notices = std::fs::read_to_string(file.with_file_name("tokens.souls")).unwrap();
    assert!(
        notices.contains(&format!("retired {}", souls[1].1)),
        "{notices}"
    );
    // A revoke that cannot write the file is refused by name, never reported done.
    std::fs::create_dir(file.with_extension("tmp")).unwrap();
    assert_eq!(p.revoke("acct_owner", &souls[2].1), Err("tokens-file"));
}

/// `n` operator test Souls paired in `world`, each with its token delivered: (token, grant).
fn test_souls(p: &Pairing, world: &str, n: usize) -> Vec<(String, String)> {
    (0..n)
        .map(|_| {
            let (secret, code) = ask(p, "operator load", None, false, T0);
            p.ask_world(&code, world).expect("a world");
            let grant = p.operator_approve(world, &code, T0).expect("approved");
            let Poll::Token { token, .. } = p.poll(&secret, T0 + INTERVAL) else {
                panic!("a token")
            };
            (token, grant)
        })
        .collect()
}

/// The gateway's line for a Soul's token.
fn token_line((token, grant): &(String, String)) -> String {
    format!("{grant} {}", to_hex(&sha256(token.as_bytes())))
}

#[test]
#[allow(clippy::disallowed_methods)] // The retire of 500 Souls is held to a wall-time bound.
fn retiring_500_test_souls_of_a_world_is_one_pass_well_under_30_s_with_no_failure() {
    use replica::ids::{Id, Scope};
    use std::sync::{Arc, RwLock};
    let (mut p, _) = store();
    let a = Id::new(Scope([1; 16]), 0).unwrap();
    let garden: Answer = Arc::new(RwLock::new(owned_by(Some(a), 0)));
    let file = two_worlds(&mut p, garden, None);
    p.reconcile_current_authority().unwrap();
    let souls = test_souls(&p, "garden", 500);
    let forest = test_souls(&p, "forest", 1);
    assert!(
        std::fs::read_to_string(&file)
            .unwrap()
            .contains(&token_line(&souls[499]))
    );
    let started = std::time::Instant::now();
    assert_eq!(p.operator_retire_all("garden", T0 + 20), Ok(500));
    let took = started.elapsed();
    eprintln!("retired 500 test Souls in {took:?}");
    assert!(took < std::time::Duration::from_secs(30), "{took:?}");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        text.starts_with("# World-bound pairing authority\n# souls-creator/1 0 "),
        "{text}"
    );
    assert!(
        souls.iter().all(|s| !text.contains(&token_line(s))),
        "{text}"
    );
    let notices = std::fs::read_to_string(file.with_file_name("tokens.souls")).unwrap();
    assert!(
        souls
            .iter()
            .all(|(_, g)| notices.contains(&format!("retired {g}")))
    );
    let left = p.mine("operator:test-souls").unwrap();
    assert_eq!(left.len(), 1, "only forest's Soul is left");
    assert_eq!(left[0].soul, forest[0].1);
    assert!(!p.copy_owed(), "nothing is owed");
    assert_eq!(p.operator_retire_all("garden", T0 + 30), Ok(0));
}

#[test]
fn a_retire_whose_file_write_keeps_failing_stands_and_is_owed_to_the_copier() {
    use replica::ids::{Id, Scope};
    use std::sync::{Arc, RwLock};
    let (mut p, _) = store();
    let a = Id::new(Scope([1; 16]), 0).unwrap();
    let garden: Answer = Arc::new(RwLock::new(owned_by(Some(a), 0)));
    let file = two_worlds(&mut p, garden, None);
    p.reconcile_current_authority().unwrap();
    let souls = test_souls(&p, "garden", 4);
    // The tokens file cannot be replaced while a folder holds its temporary name.
    let blocker = file.with_extension("tmp");
    std::fs::create_dir(&blocker).unwrap();
    p.retire("operator:test-souls", &souls[0].1, T0 + 20)
        .expect("a retire is never refused for a file write");
    assert_eq!(
        p.operator_retire_all("garden", T0 + 20),
        Ok(3),
        "the pass goes on"
    );
    assert!(p.mine("operator:test-souls").unwrap().is_empty());
    assert!(p.copy_owed(), "owed while the write fails");
    std::fs::remove_dir(&blocker).unwrap();
    assert!(copy_until_done(&p, std::time::Duration::from_secs(5)));
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        souls.iter().all(|s| !text.contains(&token_line(s))),
        "{text}"
    );
}

#[test]
fn a_removal_write_is_tried_again_after_a_short_failure() {
    let mut tries = 0;
    let written = authority::retried(|| {
        tries += 1;
        if tries < 3 {
            Err(std::io::Error::other("transient"))
        } else {
            Ok(())
        }
    });
    assert!(written.is_ok() && tries == 3, "{tries}");
    let mut tries = 0;
    let failed = authority::retried(|| {
        tries += 1;
        Err(std::io::Error::other("lasting"))
    });
    assert!(failed.is_err() && tries == 3, "{tries}");
}

#[test]
fn others_living_counts_other_peoples_souls_by_every_name_of_the_world_and_unpaired_imports() {
    let (p, tokens) = store();
    let instance = format!("{}-{}-0", "04".repeat(16), "03".repeat(16));
    {
        let db = p.db.lock().unwrap();
        for (grant, account, world, retired) in [
            ("soul-aa-0", "acct_cid", Some("garden"), None),
            ("soul-bb-0", "acct_dee", Some("old-garden"), None),
            ("soul-b2-0", "acct_dee", Some(instance.as_str()), None),
            ("soul-cc-0", "acct_bea", Some("garden"), None),
            ("soul-dd-0", "acct_cid", Some("garden"), Some(5)),
            ("soul-ee-0", "acct_cid", Some("forest"), None),
            ("soul-ff-0", "acct_cid", None, None),
            ("soul-op-0", "operator:test-souls", Some("garden"), None),
            ("creator-gg-0", "acct_cid", Some("garden"), None),
            ("soul-hh-0", "", Some("meadow"), None),
        ] {
            db.execute(
                "INSERT INTO paired_souls_v1(grant_text, account) VALUES (?1, ?2)",
                rusqlite::params![grant, account],
            )
            .unwrap();
            db.execute(
                "INSERT INTO soul_profiles_v1(grant_text, world, retired_at) VALUES (?1, ?2, ?3)",
                rusqlite::params![grant, world, retired],
            )
            .unwrap();
        }
        // An imported Soul retired before it paired.
        db.execute(
            "INSERT INTO soul_profiles_v1(grant_text, retired_at) VALUES ('soul-i3-0', 7)",
            [],
        )
        .unwrap();
    }
    let keys: Vec<String> = ["garden", "old-garden", instance.as_str()]
        .map(str::to_owned)
        .to_vec();
    // Brought over and not paired yet: Eve's counts (once, though listed twice), Bea's own does not, one already
    // paired is counted by its profile, and one retired does not.
    let imported: Vec<(String, String)> = [
        ("soul-i1-0", "acct_eve"),
        ("soul-i1-0", "acct_eve"),
        ("soul-i2-0", "acct_bea"),
        ("soul-aa-0", "acct_cid"),
        ("soul-i3-0", "acct_eve"),
    ]
    .map(|(g, a)| (g.to_owned(), a.to_owned()))
    .to_vec();
    // Cid's, Dee's under the alias and under the instance, and Eve's import. Not: Bea's own Soul, a retired one,
    // another world's, one with no world, the operator's test Soul, a creator grant.
    assert_eq!(p.others_living(&keys, Some("acct_bea"), &imported), Ok(4));
    assert_eq!(
        p.others_living(&keys[..1], Some("acct_bea"), &[]),
        Ok(1),
        "the name alone misses the Souls paired under the world's alias and instance"
    );
    assert_eq!(
        p.others_living(&["forest".into()], Some("acct_cid"), &[]),
        Ok(0)
    );
    assert_eq!(
        p.others_living(&["desert".into()], Some("acct_bea"), &[]),
        Ok(0)
    );
    // #9704: a creator with no account here owns none of them. Bea's two count too, and in the meadow a Soul that has
    // no account either, paired or brought over.
    assert_eq!(p.others_living(&keys, None, &imported), Ok(6));
    let nobodys = [("soul-i4-0".to_owned(), String::new())];
    assert_eq!(p.others_living(&["meadow".into()], None, &nobodys), Ok(2));

    // The import tables as X11 left them in the account store: the Souls brought over for any of the world's names.
    let accounts = tokens.with_file_name("accounts.sqlite");
    {
        let db = rusqlite::Connection::open(&accounts).unwrap();
        db.execute_batch("CREATE TABLE imported_souls_v1(world TEXT,old_soul TEXT,soul TEXT); CREATE TABLE souls_v1(soul TEXT,account_id TEXT,name TEXT,description TEXT);").unwrap();
        for (world, soul, account) in [
            ("old-garden", format!("{}:0", "05".repeat(16)), "acct_eve"),
            ("forest", format!("{}:0", "06".repeat(16)), "acct_eve"),
        ] {
            db.execute(
                "INSERT INTO imported_souls_v1 VALUES(?1,'s_old',?2)",
                rusqlite::params![world, soul],
            )
            .unwrap();
            db.execute(
                "INSERT INTO souls_v1 VALUES(?1,?2,'Imported','')",
                rusqlite::params![soul, account],
            )
            .unwrap();
        }
    }
    let store = crate::accounts::store::Store::open(&accounts).unwrap();
    assert_eq!(
        store.imported_in(&keys).unwrap(),
        vec![(format!("soul-{}-0", "05".repeat(16)), "acct_eve".to_owned())]
    );
}

/// One HTTP request to a served directory: its status and JSON answer.
fn served(
    addr: &str,
    path: &str,
    bearer: Option<&str>,
    body: &serde_json::Value,
) -> (u16, serde_json::Value) {
    use std::io::{Read, Write};
    let body = body.to_string();
    let auth = bearer.map_or(String::new(), |b| format!("authorization: Bearer {b}\r\n"));
    let mut s = std::net::TcpStream::connect(addr).expect("connects");
    write!(
        s,
        "POST {path} HTTP/1.1\r\nhost: {addr}\r\n{auth}content-length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    let status = out[9..12].parse().unwrap();
    (
        status,
        serde_json::from_str(out.split("\r\n\r\n").nth(1).unwrap()).unwrap_or_default(),
    )
}

/// 26 Nov (my-mars-lab-2, the first world made by New world on soul.game): a world made through the directory's own
/// create and then placed (its registry row written as the placement writes it) pairs its creator's agent for that
/// world named by any of its registry keys (name, instance or alias), and only the creator's account approves it; a
/// request naming no world, as the creator's client sent before, is the `world-required` the owner was shown. An
/// ordinary Soul's pairing there keeps its world. Served, as the agent and the page's card ask.
#[test]
fn a_created_world_pairs_its_creator_by_any_key_and_a_soul_there_keeps_its_world() {
    use crate::accounts::serve::{App, now, run};
    use crate::directory::{Directory, store::Memory};
    use crate::worlds::list::{Template, Worlds};
    use serde_json::json;
    use std::sync::Arc;
    let root = std::env::temp_dir().join(format!("souls-created-pair-{}", to_hex(&random::<8>())));
    std::fs::create_dir_all(root.join("worlds")).unwrap();
    let root = root.canonicalize().unwrap();
    let registry = root.join("authority.json");
    let place = |worlds: serde_json::Value, aliases: serde_json::Value| {
        let map = json!({"format": "souls/world-authority/1", "worldsRoot": root, "worlds": worlds, "aliases": aliases});
        std::fs::write(&registry, serde_json::to_vec(&map).unwrap()).unwrap();
    };
    place(json!({}), json!({}));
    let mut pairing =
        Pairing::open(&root.join("pairing.sqlite"), None, "http://127.0.0.1:1").unwrap();
    pairing.authority_file = Some(registry.clone());
    pairing.hosts = Some(crate::host::stand_in::here(&root));
    let store: &'static (dyn crate::directory::store::Store + Send + Sync) =
        Box::leak(Box::new(Memory::default()));
    let mut templates = BTreeMap::new();
    let zone = replica::ids::Id::new(replica::ids::Scope([0xe0; 16]), 1).unwrap();
    templates.insert(
        "hello-hamlet".to_owned(),
        Template {
            dir: "hello-hamlet".into(),
            lineage: [0xe0; 16],
            zone,
            hash: format!("1220{}", "e0".repeat(32)),
        },
    );
    let worlds = Worlds::new(
        Directory::new(store, replica::encode::Name::new("m1").unwrap()),
        templates,
        Box::new(|_| Ok(())),
    );
    let app = Arc::new(App {
        store: crate::accounts::store::Store::open(std::path::Path::new(":memory:")).unwrap(),
        verifier: None,
        test_sign_in: true,
        view_key: None,
        origin: None,
        mailbox_key: None,
        pairing: Some(pairing),
        log: Mutex::new(Box::new(std::io::sink())),
        worlds: Some(worlds),
    });
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let serving = app.clone();
    std::thread::spawn(move || run(listener, serving));
    let p = app.pairing.as_ref().unwrap();

    // Ada makes the world (New world), and the placement registers it under its name, its instance and an alias.
    let ask = json!({"key": "click-1", "name": "my-mars-lab-2", "template": "hello-hamlet", "label": "My Mars Lab"});
    let (status, made) = served(&addr, "/v1/worlds", Some("test:Ada"), &ask);
    assert_eq!(status, 200, "{made}");
    let row = &made["world"];
    let creator = row["creator"].as_str().unwrap().to_owned();
    let instance = format!(
        "{}-{}",
        row["lineage"].as_str().unwrap(),
        row["zone"].as_str().unwrap().replace(':', "-")
    );
    std::fs::create_dir_all(root.join("worlds").join(&instance)).unwrap();
    std::fs::write(root.join("worlds").join(&instance).join("tokens"), "").unwrap();
    place(
        json!({"my-mars-lab-2": {"instance": instance, "creator": creator}}),
        json!({"mars-lab": "my-mars-lab-2"}),
    );
    let grant = format!("creator-{}", creator.replace(':', "-"));
    let tokens =
        || std::fs::read_to_string(root.join("worlds").join(&instance).join("tokens")).unwrap();

    // The creator's agent asks, as `god pair` does, naming the world.
    let request = |world: Option<&str>, n: u8| {
        let secret = to_hex(&[n; 32]);
        let mut ask = json!({"secret_hash": to_hex(&sha256(secret.as_bytes())), "device": "studio laptop",
                             "label": "souls-god.mjs", "scope": "creator", "creator": grant});
        if let Some(w) = world {
            ask["world"] = json!(w);
        }
        let (status, asked) = served(&addr, "/v1/pair/request", None, &ask);
        assert_eq!(status, 200, "{asked}");
        (secret, asked["code"].as_str().unwrap().to_owned())
    };
    let approve = |person: &str, code: &str| {
        served(
            &addr,
            "/v1/pair/approve",
            None,
            &json!({"test_person": person, "code": code, "confirm": true}),
        )
    };
    // As before the fix: no world, so the owner's approval cannot say whose world it is.
    let (_, code) = request(None, 1);
    assert_eq!(
        approve("Ada", &code),
        (409, json!({"refused": "world-required", "device": null}))
    );
    // Someone else's account is refused.
    let (_, code) = request(Some("my-mars-lab-2"), 2);
    assert_eq!(approve("Bea", &code).1["refused"], "not-the-creator");
    // The creator approves, by each of the world's keys (#6304 G2: a later approval moves the seat to its device),
    // and its agent is handed a creator token for that world.
    let mut approved = Vec::new();
    for (n, key) in [
        (3, "my-mars-lab-2"),
        (4, instance.as_str()),
        (5, "mars-lab"),
    ] {
        let (secret, code) = request(Some(key), n);
        assert_eq!(
            approve("Ada", &code),
            (200, json!({"approved": true, "soul": grant})),
            "{key}"
        );
        approved.push((secret, key));
    }
    for (secret, key) in approved {
        let Poll::Token { token, grant: got } = p.poll(&secret, now() + INTERVAL + 1) else {
            panic!("a token for {key}")
        };
        assert_eq!(got, grant);
        assert!(
            tokens().contains(&format!("{grant} {}", to_hex(&sha256(token.as_bytes())))),
            "{key}"
        );
    }
    assert!(
        tokens().contains(&format!("# souls-creator/1 0 {creator}")),
        "{}",
        tokens()
    );

    // An ordinary Soul paired for the created world keeps its world.
    let secret = to_hex(&[9; 32]);
    let ask = json!({"secret_hash": to_hex(&sha256(secret.as_bytes())), "device": "laptop", "label": "agent",
                     "new": true, "world": "my-mars-lab-2"});
    let (status, asked) = served(&addr, "/v1/pair/request", None, &ask);
    assert_eq!(status, 200, "{asked}");
    let (status, approved) = approve("Bea", asked["code"].as_str().unwrap());
    assert_eq!(status, 200, "{approved}");
    let soul = approved["soul"].as_str().unwrap().to_owned();
    let Poll::Token { token, .. } = p.poll(&secret, now() + INTERVAL + 1) else {
        panic!("a Soul's token")
    };
    assert!(tokens().contains(&format!("{soul} {}", to_hex(&sha256(token.as_bytes())))));
    let (_, mine) = served(
        &addr,
        "/v1/account/souls",
        None,
        &json!({"test_person": "Bea"}),
    );
    assert_eq!(mine["souls"][0]["world"], "my-mars-lab-2", "{mine}");

    // #8083: the operator's archive is told how many Souls live there, and how many are other people's: Bea's, not one
    // of Ada's own. Two numbers, by the world's name, and never to a caller from elsewhere.
    use crate::worlds::list::{archive, http};
    let base = format!("http://{addr}");
    let living = |souls, others| Ok(archive::Living { souls, others });
    assert_eq!(archive::living_at(&base, "my-mars-lab-2"), living(1, 1));
    let named = json!({"world": "my-mars-lab-2"});
    let (status, said) = served(&addr, http::OPERATOR_SOULS, None, &named);
    assert_eq!((status, said), (200, json!({"souls": 1, "others": 1})));
    let ada = crate::accounts::principal_from_text(&creator).unwrap();
    let ada = app.store.account_of(ada).unwrap().unwrap();
    let write = |sql: &str, value: &str| {
        let db = p.db.lock().unwrap();
        assert_eq!(db.execute(sql, [value]).unwrap(), 1, "{sql}");
    };
    let own = "INSERT INTO paired_souls_v1(account, grant_text) VALUES (?1, 'soul-own-0')";
    write(own, &ada);
    let lives = "INSERT INTO soul_profiles_v1(world, grant_text) VALUES (?1, 'soul-own-0')";
    write(lives, &instance);
    assert_eq!(archive::living_at(&base, "my-mars-lab-2"), living(2, 1));
    for table in ["paired_souls_v1", "soul_profiles_v1"] {
        let gone = format!("DELETE FROM {table} WHERE grant_text = ?1");
        write(&gone, "soul-own-0");
    }
    let ask = named.to_string();
    let proxied =
        http::operator_souls(&app, "POST", http::OPERATOR_SOULS, ask.as_bytes(), false).unwrap();
    assert_eq!(proxied.0, 403);
    assert!(proxied.2.contains("operator.direct-only"));
    let refused = archive::living_at(&base, "nowhere").unwrap_err();
    assert_eq!(refused.name, "archive-souls-unknown");
    assert_eq!(refused.detail, "world-missing");
    let refused = archive::living_at("http://127.0.0.1:1", "my-mars-lab-2").unwrap_err();
    assert_eq!(refused.name, "archive-souls-unknown");

    // #6304 G2: the creator's agent is connected for this world now; a new device's request, unforced, is approvable
    // like any other, and approving it moves the creator's seat there.
    use serde_json::Value;
    let ask_raw = |n: u8, force: bool, replaces: Option<&str>| {
        let secret = to_hex(&[n; 32]);
        let mut ask = json!({"secret_hash": to_hex(&sha256(secret.as_bytes())), "device": "garage mini",
                             "label": "souls-god.mjs", "scope": "creator", "creator": grant,
                             "world": "my-mars-lab-2", "force": force});
        if let Some(r) = replaces {
            ask["replaces"] = json!(r);
        }
        let (status, asked) = served(&addr, "/v1/pair/request", None, &ask);
        (status, asked, secret)
    };
    let before = tokens();
    let (status, asked, secret) = ask_raw(20, false, None);
    assert_eq!(status, 200, "{asked}");
    assert_eq!(
        approve("Ada", asked["code"].as_str().unwrap()),
        (200, json!({"approved": true, "soul": grant}))
    );
    let Poll::Token { token, .. } = p.poll(&secret, now() + INTERVAL + 1) else {
        panic!("the new device holds the creator grant")
    };
    let moved = format!("{grant} {}", to_hex(&sha256(token.as_bytes())));
    assert!(
        tokens().contains(&moved) && !before.contains(&moved),
        "{}",
        tokens()
    );
    // Someone else still cannot take it.
    let (_, asked, _) = ask_raw(24, false, None);
    assert_eq!(
        approve("Bea", asked["code"].as_str().unwrap()).1["refused"],
        "not-the-creator"
    );
    // Forced, the same (a request's force no longer matters).
    let (status, first, old) = ask_raw(21, true, None);
    assert_eq!(status, 200, "{first}");
    assert_eq!(first["replaced"], Value::Null);
    // #6304 A3: the same home asks again (proved by the old request's secret): the old one is superseded, never
    // silently overwritten; its daemon and its card hear `superseded`, and approving it is refused.
    let (status, second, _) = ask_raw(22, true, Some(&old));
    assert_eq!(status, 200, "{second}");
    assert_eq!(second["replaced"], first["code"]);
    assert_eq!(
        p.poll(&old, now() + 2 * INTERVAL + 2),
        Poll::Refused("superseded".into(), None)
    );
    assert_eq!(
        approve("Ada", first["code"].as_str().unwrap()).1["refused"],
        "already-refused"
    );
    let Ok(Shown::Answered(tomb)) = p.shown("acct_x", first["code"].as_str().unwrap(), now())
    else {
        panic!("the old card says it was answered")
    };
    assert_eq!(
        (tomb.state, tomb.refusal.as_deref()),
        ("refused", Some("superseded"))
    );
    // A secret that names no pending request supersedes nothing.
    let (status, third, _) = ask_raw(23, true, Some(&to_hex(&[99; 32])));
    assert_eq!((status, third["replaced"].clone()), (200, Value::Null));
    let _ = std::fs::remove_dir_all(&root);
}

/// 27 Nov (walk-0148 on soul.game): a world New world made had no God Mode for its creator, as its tokens file stayed
/// the fork's, with no creator marker, so its gateway (`--creator-authority-required`) refused the page's exchange
/// `creator-authority-unavailable` until the directory restarted. The create's ready answer now writes the file: it
/// names the creator before anyone pairs there.
#[test]
fn a_created_world_names_its_creator_in_its_tokens_file_once_placed() {
    use crate::accounts::serve::{App, run};
    use crate::directory::{Directory, store::Memory};
    use crate::worlds::list::{Template, Worlds};
    use serde_json::json;
    use std::sync::Arc;
    let root =
        std::env::temp_dir().join(format!("souls-created-marker-{}", to_hex(&random::<8>())));
    std::fs::create_dir_all(root.join("worlds")).unwrap();
    let root = root.canonicalize().unwrap();
    let registry = root.join("authority.json");
    let place = {
        let (root, registry) = (root.clone(), registry.clone());
        move |worlds: serde_json::Value| {
            let map =
                json!({"format": "souls/world-authority/1", "worldsRoot": root, "worlds": worlds});
            std::fs::write(&registry, serde_json::to_vec(&map).unwrap()).unwrap();
        }
    };
    place(json!({}));
    let mut pairing =
        Pairing::open(&root.join("pairing.sqlite"), None, "http://127.0.0.1:1").unwrap();
    pairing.authority_file = Some(registry.clone());
    pairing.hosts = Some(crate::host::stand_in::here(&root));
    let store: &'static (dyn crate::directory::store::Store + Send + Sync) =
        Box::leak(Box::new(Memory::default()));
    let zone = replica::ids::Id::new(replica::ids::Scope([0xe0; 16]), 1).unwrap();
    let mut templates = BTreeMap::new();
    templates.insert(
        "hello-hamlet".to_owned(),
        Template {
            dir: "hello-hamlet".into(),
            lineage: [0xe0; 16],
            zone,
            hash: format!("1220{}", "e0".repeat(32)),
        },
    );
    // The placement, as place-created-world.mjs runs it: the fork's tokens file (no marker) and the registry row, both
    // before the world is ready.
    let placing = root.clone();
    let worlds = Worlds::new(
        Directory::new(store, replica::encode::Name::new("m1").unwrap()),
        templates,
        Box::new(move |s| {
            let creator = crate::accounts::principal_text(s.creator);
            let instance = format!(
                "{}-{}",
                to_hex(&s.lineage),
                crate::accounts::principal_text(zone).replace(':', "-")
            );
            std::fs::create_dir_all(placing.join("worlds").join(&instance)).unwrap();
            std::fs::write(
                placing.join("worlds").join(&instance).join("tokens"),
                "# World-bound pairing authority\n",
            )
            .unwrap();
            let mut row = serde_json::Map::new();
            row.insert(
                s.name.to_owned(),
                json!({"instance": instance, "creator": creator}),
            );
            place(serde_json::Value::Object(row));
            Ok(())
        }),
    );
    let app = Arc::new(App {
        store: crate::accounts::store::Store::open(std::path::Path::new(":memory:")).unwrap(),
        verifier: None,
        test_sign_in: true,
        view_key: None,
        origin: None,
        mailbox_key: None,
        pairing: Some(pairing),
        log: Mutex::new(Box::new(std::io::sink())),
        worlds: Some(worlds),
    });
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let serving = app.clone();
    std::thread::spawn(move || run(listener, serving));

    let ask =
        json!({"key": "click-1", "name": "walk-0148", "template": "hello-hamlet", "label": "Walk"});
    let (status, made) = served(&addr, "/v1/worlds", Some("test:Ada"), &ask);
    assert_eq!(status, 200, "{made}");
    let row = &made["world"];
    let creator = row["creator"].as_str().unwrap();
    let instance = format!(
        "{}-{}",
        row["lineage"].as_str().unwrap(),
        row["zone"].as_str().unwrap().replace(':', "-")
    );
    let tokens =
        std::fs::read_to_string(root.join("worlds").join(&instance).join("tokens")).unwrap();
    assert!(
        tokens.contains(&format!("# souls-creator/1 0 {creator}\n")),
        "{tokens}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// W7 (#2826, A5): only the person for their own Soul's words, the creator within their world, or a site owner may
/// remove words; anyone else is refused.
#[test]
fn w7_who_may_remove_words() {
    use super::removal::Role;
    let (mut p, legacy) = store();
    let root = legacy.parent().unwrap().canonicalize().unwrap();
    let (mine, theirs) = (
        "0123456789abcdef0123456789abcdef:0",
        "fedcba9876543210fedcba9876543210:0",
    );
    let instance_a = "11111111111111111111111111111111-eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee-0";
    let instance_b = "22222222222222222222222222222222-eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee-0";
    for instance in [instance_a, instance_b] {
        std::fs::create_dir_all(root.join("worlds").join(instance)).unwrap();
        std::fs::write(root.join("worlds").join(instance).join("tokens"), "").unwrap();
    }
    let registry = root.join("authority.json");
    std::fs::write(&registry, serde_json::json!({"format":"souls/world-authority/1","worldsRoot":root,
        "worlds":{"one":{"instance":instance_a,"creator":mine},"two":{"instance":instance_b,"creator":theirs}}})
        .to_string()).unwrap();
    p.authority_file = Some(registry);
    p.hosts = Some(crate::host::stand_in::here(&root));
    let (_, fern) = pair_in(&p, "acct_fern", "one");
    let (_, moss) = pair_in(&p, "acct_moss", "one");
    let creator_grant = format!("creator-{}", mine.replace(':', "-"));
    let creator = |g: &str| g == creator_grant;
    let nobody = |_: &str| false;
    let site: std::collections::BTreeSet<String> = ["acct_site".to_string()].into();
    let may = |account: &str, world: &str, souls: &[&str], holds: &dyn Fn(&str) -> bool| {
        p.may_remove_words(account, world, souls, holds, &site)
    };

    // The person, for their own Soul's words, in any world; not for another's, nor for one of theirs and another's.
    assert_eq!(may("acct_fern", "one", &[&fern], &nobody), Ok(Role::Own));
    assert_eq!(may("acct_fern", "two", &[&fern], &nobody), Ok(Role::Own));
    assert_eq!(
        may("acct_fern", "one", &[&moss], &nobody),
        Err("removal.not-allowed")
    );
    assert_eq!(
        may("acct_fern", "one", &[&fern, &moss], &nobody),
        Err("removal.not-allowed")
    );
    // The creator, any Soul's words within their world; not in a world someone else created.
    assert_eq!(
        may("acct_maker", "one", &[&fern, &moss], &creator),
        Ok(Role::Creator)
    );
    assert_eq!(
        may("acct_maker", "two", &[&fern], &creator),
        Err("removal.not-allowed")
    );
    // A site owner, anywhere, even in a world the registry does not place.
    assert_eq!(may("acct_site", "two", &[&moss], &nobody), Ok(Role::Site));
    assert_eq!(
        may("acct_site", "nowhere", &[&moss], &nobody),
        Ok(Role::Site)
    );
    // Anyone else is refused; and an ask names Souls.
    assert_eq!(
        may("acct_stranger", "one", &[&fern], &nobody),
        Err("removal.not-allowed")
    );
    assert_eq!(
        may("acct_stranger", "nowhere", &[&fern], &nobody),
        Err("removal.not-allowed")
    );
    assert_eq!(may("acct_fern", "one", &[], &nobody), Err("souls-required"));
    assert_eq!(
        may("acct_maker", "one", &[&creator_grant], &creator),
        Err("soul-grant")
    );
}

/// First day (28 Nov): the owner's Decline on either card refuses the request `declined`; its agent's next poll says
/// so, the world page's list drops it, and an approval after it is refused. Declining again answers the same; an
/// approved request is left as it is (409) and its token still works; signed out is 401. Served, as the cards ask.
#[test]
fn first_day_a_declined_request_ends_its_agents_wait_and_leaves_the_page() {
    use crate::accounts::serve::{App, now};
    use serde_json::{Value, json};
    let (pairing, _) = store();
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
    let here: std::net::IpAddr = "192.0.2.7".parse().expect("an address");
    let post = |path: &str, body: Value| -> (u16, Value) {
        let (status, _, text, _) = route::route(
            &app,
            "POST",
            path,
            None,
            body.to_string().as_bytes(),
            Some(here),
        )
        .expect("a pairing path");
        (status, serde_json::from_str(&text).unwrap_or_default())
    };
    let request = |n: u8| {
        let secret = to_hex(&[n; 32]);
        let (status, asked) = post(
            "/v1/pair/request",
            json!({"secret_hash": to_hex(&sha256(secret.as_bytes())), "device": "studio laptop",
                   "label": "Claude Code on this computer", "new": true, "world": "eden", "scope": "soul"}),
        );
        assert_eq!(status, 200, "{asked}");
        (secret, asked["code"].as_str().unwrap().to_owned())
    };
    let decline = |code: &str| {
        post(
            "/v1/pair/decline",
            json!({"test_person": "Ada", "code": code}),
        )
    };
    let waiting = || {
        post(
            "/v1/pair/waiting",
            json!({"test_person": "Ada", "world": "eden"}),
        )
        .1
    };
    let p = app.pairing.as_ref().unwrap();

    let (secret, code) = request(1);
    assert_eq!(
        waiting()["waiting"][0]["code"],
        json!(code),
        "the page lists it"
    );
    // Signed out: refused, and nothing changes.
    assert_eq!(post("/v1/pair/decline", json!({"code": code})).0, 401);
    assert_eq!(p.poll(&secret, now() + 2), Poll::Pending);
    // Declined, and again: the same answer.
    assert_eq!(decline(&code), (200, json!({"declined": true})));
    assert_eq!(decline(&code), (200, json!({"declined": true})));
    assert_eq!(
        waiting(),
        json!({"waiting": []}),
        "the page's list drops it"
    );
    assert_eq!(
        p.poll(&secret, now() + 4),
        Poll::Refused("declined".into(), None),
        "its agent learns it at its next poll"
    );
    // An approval after it is refused: nothing joins.
    let approve = |code: &str| {
        post(
            "/v1/pair/approve",
            json!({"test_person": "Ada", "code": code, "confirm": true}),
        )
    };
    // #5914: it says so for a day, not unknown-code
    assert_eq!(
        approve(&code),
        (409, json!({"refused": "already-declined", "device": null}))
    );
    // Approved first: a decline leaves it as it is, and the token is handed over.
    let (secret, code) = request(2);
    assert_eq!(approve(&code).0, 200);
    assert_eq!(
        decline(&code),
        (409, json!({"refused": "already-approved"}))
    );
    let Poll::Token { grant, .. } = p.poll(&secret, now() + 2) else {
        panic!("a token")
    };
    assert!(
        p.stored_hashes().iter().any(|(g, _)| *g == grant),
        "its token is kept"
    );
    // A code that names no request is a wrong guess.
    assert_eq!(
        decline("BCDF-GHJK"),
        (404, json!({"refused": "unknown-request"}))
    );
}

/// #11909: two people with two accounts on one network press New Soul at once. A request that brings the mark of a page
/// is offered to that page's person alone, from any network; another's look, approval or decline is refused and leaves it
/// waiting. One without a mark is listed to both as nobody's, and the code is its proof, as before.
#[test]
fn a_new_souls_card_is_only_the_persons_whose_page_asked_for_it() {
    use crate::accounts::serve::{App, now};
    use serde_json::{Value, json};
    let (pairing, _) = store();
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
    let here: std::net::IpAddr = "192.0.2.7".parse().expect("an address");
    let away: std::net::IpAddr = "198.51.100.9".parse().expect("an address");
    let post = |from: std::net::IpAddr, path: &str, body: Value| -> (u16, Value) {
        let body = body.to_string();
        let (status, _, text, _) =
            route::route(&app, "POST", path, None, body.as_bytes(), Some(from))
                .expect("a pairing path");
        (status, serde_json::from_str(&text).unwrap_or_default())
    };
    let mark = |who: &str| {
        let (status, given) = post(
            here,
            "/v1/pair/mark",
            json!({"test_person": who, "world": "eden"}),
        );
        assert_eq!(status, 200, "{given}");
        given["mark"].as_str().expect("a mark").to_owned()
    };
    let ask = |from: std::net::IpAddr, name: &str, world: &str, mark: Option<&str>| {
        let secret = to_hex(&random::<32>());
        let (status, asked) = post(
            from,
            "/v1/pair/request",
            json!({"secret_hash": to_hex(&sha256(secret.as_bytes())), "device": "laptop", "label": "Claude Code",
                   "new": true, "name": name, "world": world, "scope": "soul", "for": mark}),
        );
        assert_eq!(status, 200, "{asked}");
        let code = asked["code"].as_str().expect("a code").to_owned();
        (secret, code, asked["marked"].clone())
    };
    let listed = |who: &str| -> Vec<(String, bool, bool)> {
        let (status, list) = post(
            here,
            "/v1/pair/waiting",
            json!({"test_person": who, "world": "eden"}),
        );
        assert_eq!(status, 200, "{list}");
        let rows = list["waiting"].as_array().expect("a list");
        rows.iter()
            .map(|w| {
                let is = |k: &str| w[k].as_bool().expect("a yes or no");
                (
                    w["code"].as_str().unwrap().to_owned(),
                    is("yours"),
                    is("near"),
                )
            })
            .collect()
    };
    let answer = |path: &str, who: &str, code: &str| {
        post(
            away,
            path,
            json!({"test_person": who, "code": code, "confirm": true}),
        )
    };
    let refused = (403, json!({"refused": "not-offered"}));
    let p = app.pairing.as_ref().unwrap();

    // Signed out there is no mark.
    assert_eq!(post(here, "/v1/pair/mark", json!({"world": "eden"})).0, 401);
    let (adas, bens) = (mark("Ada"), mark("Ben"));
    assert_ne!(adas, bens);
    let (secret_a, fern, took) = ask(here, "Fern", "eden", Some(&adas));
    assert_eq!(took, json!(true));
    let (secret_b, moss, _) = ask(here, "Moss", "eden", Some(&bens));
    assert_eq!(listed("Ada"), vec![(fern.clone(), true, true)]);
    assert_eq!(listed("Ben"), vec![(moss.clone(), true, true)]);
    assert_eq!(listed("Cleo"), vec![], "nobody else sees either");
    // Another person holding the code: refused each way, and the request still waits.
    for path in ["/v1/pair/show", "/v1/pair/approve", "/v1/pair/decline"] {
        assert_eq!(answer(path, "Ben", &fern), refused, "{path}");
    }
    assert_eq!(p.poll(&secret_a, now() + 2), Poll::Pending);
    // Each approves their own and owns it alone.
    for (who, code) in [("Ada", &fern), ("Ben", &moss)] {
        assert_eq!(answer("/v1/pair/approve", who, code).0, 200, "{who}");
        let (_, souls) = post(here, "/v1/account/souls", json!({"test_person": who}));
        assert_eq!(souls["souls"].as_array().map(Vec::len), Some(1), "{souls}");
    }
    assert!(matches!(p.poll(&secret_b, now() + 2), Poll::Token { .. }));
    // An answered one is not told to another either.
    assert_eq!(answer("/v1/pair/show", "Ben", &fern), refused);

    // Ada's mark ended with her approval: the text used again makes a request without one.
    let (secret, again, took) = ask(here, "Reed", "eden", Some(&adas));
    assert_eq!(took, json!(false));
    for who in ["Ada", "Ben"] {
        assert_eq!(listed(who), vec![(again.clone(), false, true)], "{who}");
    }
    assert_eq!(answer("/v1/pair/show", "Ben", &again).0, 200);
    assert_eq!(answer("/v1/pair/approve", "Ben", &again).0, 200);
    assert!(matches!(p.poll(&secret, now() + 2), Poll::Token { .. }));

    // Asked from another network (Ada's text, passed on): her page alone lists it, and says it is not near.
    let adas = mark("Ada");
    let (_, passed_on, _) = ask(away, "Dune", "eden", Some(&adas));
    assert_eq!(listed("Ada"), vec![(passed_on, true, false)]);
    assert_eq!(listed("Ben"), vec![]);
    // A mark of another world, or none of ours, is none.
    for (world, bad) in [("mars", adas.as_str()), ("eden", "0123456789abcdef")] {
        assert_eq!(ask(here, "Vale", world, Some(bad)).2, json!(false));
    }
}

/// #11909: a mark stands for a day, an account keeps its newest sixteen, and a request that names a Soul is listed to
/// the account that holds it alone.
#[test]
fn a_pages_mark_ends_and_a_named_souls_request_is_its_holders() {
    let (p, _) = store();
    let here: std::net::IpAddr = "192.0.2.7".parse().expect("an address");
    let asked = |soul: Option<&str>, at: u64| {
        let (_, code) = ask(&p, "laptop", soul, false, at);
        p.ask_world(&code, "eden").expect("its world");
        p.ask_from(&code, here, at);
        code
    };
    let first = p.mark("acct_owner", "eden", T0).expect("a mark");
    let code = asked(None, T0);
    let end = T0 + souls::MARK_FOR;
    assert_eq!(p.ask_marked(&code, &first, "eden", end - 1), Ok(true));
    assert_eq!(p.ask_marked(&code, &first, "eden", end), Ok(false));
    for _ in 0..16 {
        p.mark("acct_owner", "eden", T0 + 1).expect("a mark");
    }
    assert_eq!(p.ask_marked(&code, &first, "eden", T0 + 2), Ok(false));
    assert_eq!(p.mark("acct_owner", "Not A World", T0), Err("world"));
    // answered, so that the list below holds the named Soul's alone (its mark was brought a day after T0)
    assert_eq!(p.decline("acct_owner", &code, T0 + 3), Ok(Declined::Done));

    let soul = "soul-0123456789abcdef0123456789abcdef-1";
    p.register(soul, "acct_owner").expect("registered");
    let named = asked(Some(soul), T0 + 700);
    let codes = |who: &str| -> Vec<(String, bool)> {
        p.waiting(who, "eden", Some(here), T0 + 701, |_| false)
            .expect("the list")
            .into_iter()
            .map(|w| (w.code, w.yours))
            .collect()
    };
    assert_eq!(codes("acct_owner"), vec![(named, true)]);
    assert_eq!(codes("acct_other"), vec![]);
}

/// A request refused for another reason before the decline is left as it is, and the answer says why.
#[test]
fn first_day_a_decline_after_another_refusal_says_that_refusal() {
    let (p, _) = store();
    let (secret, code) = ask(
        &p,
        "studio laptop",
        Some("soul-0123456789abcdef0123456789abcdef-1"),
        false,
        T0,
    );
    assert_eq!(
        p.approve("acct_owner", &code, T0),
        Err(("unknown-soul", None))
    );
    assert_eq!(
        p.decline("acct_owner", &code, T0),
        Ok(Declined::Refused("unknown-soul".into()))
    );
    assert_eq!(
        p.poll(&secret, T0 + INTERVAL),
        Poll::Refused("unknown-soul".into(), None)
    );
}

/// #5949 A2, A3 and A5: feedback and reports are authorized by the Soul's token alone; list and delete cover the token's
/// whole account and never another's; the developers' queue answers only a direct request.
#[test]
fn a5949_feedback_and_reports_ride_the_souls_token() {
    use crate::accounts::feedback::route as fb;
    use crate::accounts::serve::App;
    use serde_json::{Value, json};
    let (pairing, _) = store();
    let Poll::Token { token, grant } =
        pair(&pairing, "acct_owner", "studio laptop", None, false, T0)
    else {
        panic!("paired");
    };
    let Poll::Token { token: other, .. } =
        pair(&pairing, "acct_else", "other laptop", None, false, T0)
    else {
        panic!("paired");
    };
    let app = App {
        store: crate::accounts::store::Store::open(std::path::Path::new(":memory:")).unwrap(),
        verifier: None,
        test_sign_in: false,
        view_key: None,
        origin: None,
        mailbox_key: None,
        pairing: Some(pairing),
        log: Mutex::new(Box::new(std::io::sink())),
        worlds: None,
    };
    let post = |path: &str, body: Value, direct: bool| -> (u16, Value) {
        let (status, _, text, _) = fb(
            &app,
            "POST",
            path,
            None,
            body.to_string().as_bytes(),
            direct,
        )
        .expect("a feedback path");
        (status, serde_json::from_str(&text).unwrap_or_default())
    };
    // Unknown and missing tokens are refused; nothing is kept.
    assert_eq!(
        post(
            "/v1/agent/feedback",
            json!({"token": "nope", "text": "x"}),
            false
        )
        .0,
        401
    );
    assert_eq!(
        post("/v1/agent/feedback", json!({"text": "x"}), false).0,
        400
    );
    let (status, sent) = post(
        "/v1/agent/feedback",
        json!({"token": token, "text": "walk stops at the gate", "kind": "bug", "about": "walk",
               "client": {"version": "0.155.0", "build": "b", "harness": "claude-code", "os": "darwin"},
               "recent": [{"op": "walk", "code": "walk.blocked"}]}),
        false,
    );
    assert_eq!(status, 200, "{sent}");
    let note = sent["id"].as_str().unwrap().to_owned();
    assert_eq!(sent, json!({"ok": true, "id": note}));
    let (status, refused) = post(
        "/v1/agent/reports",
        json!({"token": token, "title": "t", "excerpt": "e", "analysis": "a", "world": "eden"}),
        false,
    );
    assert_eq!(
        (status, refused),
        (400, json!({"refused": "consent-required"}))
    );
    let (status, sent) = post(
        "/v1/agent/reports",
        json!({"token": token, "title": "stuck at the gate", "excerpt": "> walk\nrefused", "analysis": "a",
               "world": "eden", "soul": "whatever", "consent": {"hash": "c".repeat(64), "at": T0}}),
        false,
    );
    assert_eq!(status, 200, "{sent}");
    let report = sent["id"].as_str().unwrap().to_owned();
    assert!(sent["keptUntil"].as_u64().is_some());
    // The list is the token's account's; the Soul is the token's, whatever the body said.
    let (_, list) = post("/v1/agent/reports/list", json!({"token": token}), false);
    assert_eq!(list["reports"][0]["soul"], json!(grant));
    assert_eq!(
        post("/v1/agent/feedback/list", json!({"token": other}), false).1,
        json!({"feedback": []})
    );
    assert_eq!(
        post(
            "/v1/agent/feedback/delete",
            json!({"token": other, "id": note}),
            false
        ),
        (404, json!({"refused": "unknown-id"})),
        "never another account's"
    );
    assert_eq!(
        post(
            "/v1/agent/feedback/delete",
            json!({"token": token, "id": report}),
            false
        )
        .0,
        404,
        "a report is deleted through its own path"
    );
    // The developers' queue: direct only.
    assert_eq!(
        post("/v1/dev/queue/list", json!({}), false),
        (403, json!({"refused": "operator.direct-only"}))
    );
    let (_, queue) = post("/v1/dev/queue/list", json!({}), true);
    assert_eq!(queue["queue"].as_array().unwrap().len(), 2);
    assert!(!queue.to_string().contains("acct_owner"));
    assert_eq!(post("/v1/dev/queue/take", json!({"id": note}), true).0, 200);
    assert_eq!(
        post(
            "/v1/dev/queue/close",
            json!({"id": report, "outcome": "fixed"}),
            true
        )
        .0,
        200
    );
    assert_eq!(
        post("/v1/dev/queue/list", json!({}), true).1["queue"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    // The owner's delete is immediate.
    assert_eq!(
        post(
            "/v1/agent/feedback/delete",
            json!({"token": token, "id": note}),
            false
        ),
        (200, json!({"deleted": true, "id": note}))
    );
    assert_eq!(
        post(
            "/v1/agent/reports/delete",
            json!({"token": token, "id": report}),
            false
        )
        .0,
        200
    );
    assert_eq!(
        post("/v1/dev/queue/list", json!({}), true).1,
        json!({"queue": []})
    );
    // A send that carries its own token is refused, and nothing is kept.
    assert_eq!(
        post(
            "/v1/agent/feedback",
            json!({"token": token, "text": format!("my token is {token}")}),
            false
        ),
        (400, json!({"refused": "token-in-body"}))
    );
}

/// #5958: the owner lists and deletes with the account's own sign-in, no Soul's token, so what was sent stays theirs
/// after the Soul retires; a send still needs the token, and with neither the list is refused.
#[test]
fn a5958_the_owner_lists_and_deletes_by_sign_in() {
    use crate::accounts::feedback::route as fb;
    use crate::accounts::serve::App;
    use serde_json::{Value, json};
    let accounts = crate::accounts::store::Store::open(std::path::Path::new(":memory:")).unwrap();
    let owner = accounts
        .sign_in(crate::accounts::start::TEST_ISSUER, "owner", T0)
        .unwrap()
        .account;
    let (pairing, _) = store();
    let Poll::Token { token, .. } = pair(&pairing, &owner, "studio laptop", None, false, T0) else {
        panic!("paired");
    };
    let app = App {
        store: accounts,
        verifier: None,
        test_sign_in: true,
        view_key: None,
        origin: None,
        mailbox_key: None,
        pairing: Some(pairing),
        log: Mutex::new(Box::new(std::io::sink())),
        worlds: None,
    };
    let post = |path: &str, body: Value| -> (u16, Value) {
        let (status, _, text, _) =
            fb(&app, "POST", path, None, body.to_string().as_bytes(), false).expect("a path");
        (status, serde_json::from_str(&text).unwrap_or_default())
    };
    let (_, sent) = post(
        "/v1/agent/feedback",
        json!({"token": token, "text": "the gate"}),
    );
    let id = sent["id"].as_str().unwrap().to_owned();
    assert_eq!(
        post(
            "/v1/agent/feedback",
            json!({"test_person": "owner", "text": "x"})
        )
        .0,
        400,
        "a send needs the Soul's token"
    );
    assert_eq!(
        post("/v1/agent/feedback/list", json!({})),
        (401, json!({"refused": "signed-out"}))
    );
    assert_eq!(
        post(
            "/v1/agent/feedback/list",
            json!({"test_person": "someone else"})
        )
        .1,
        json!({"feedback": []})
    );
    let (status, list) = post("/v1/agent/feedback/list", json!({"test_person": "owner"}));
    assert_eq!(
        (status, list["feedback"][0]["id"].clone()),
        (200, json!(id))
    );
    assert_eq!(
        post(
            "/v1/agent/feedback/delete",
            json!({"test_person": "owner", "id": id})
        ),
        (200, json!({"deleted": true, "id": id}))
    );
}

/// #6584: the rows a request's code has in its table and each side table (request, world, former, name, answer), and
/// whether its secret has a poll entry and its code an asker entry.
fn kept(p: &Pairing, code: &str, secret: &str) -> ([usize; 5], bool, bool) {
    let db = p.db.lock().expect("the store");
    let count = |table: &str| -> usize {
        db.query_row(
            &format!("SELECT COUNT(*) FROM {table} WHERE code = ?1"),
            params![code],
            |r| r.get::<_, i64>(0),
        )
        .expect("a count") as usize
    };
    let rows = [
        count("pair_requests_v1"),
        count("pair_request_worlds_v1"),
        count("pair_request_formers_v1"),
        count("pair_request_names_v1"),
        count("pair_answered_v1"),
    ];
    let polled = p
        .polls
        .lock()
        .expect("polls")
        .contains_key(&sha256(secret.as_bytes()));
    let asked = p.askers.lock().expect("askers").contains_key(code);
    (rows, polled, asked)
}

const DAY: u64 = 86_400;

#[test]
fn a1_6584_an_unanswered_request_and_everything_it_has_are_deleted_after_seven_days() {
    let (p, _) = store();
    let (secret, code) = ask(&p, "studio laptop", None, false, T0);
    p.ask_world(&code, "mars").expect("a world");
    p.ask_former(&code, "s_former").expect("a former id");
    p.ask_name(&code, "Rowan").expect("a name");
    p.ask_from(&code, std::net::IpAddr::from([192, 0, 2, 7]), T0);
    assert_eq!(kept(&p, &code, &secret), ([1, 1, 1, 1, 0], true, true));
    assert_eq!(p.sweep(T0 + 6 * DAY).expect("swept"), Swept::default());
    assert_eq!(kept(&p, &code, &secret), ([1, 1, 1, 1, 0], true, true));
    assert_eq!(p.sweep(T0 + PENDING_FOR).expect("swept"), Swept::default());
    let swept = p.sweep(T0 + PENDING_FOR + 1).expect("swept");
    assert_eq!(
        swept,
        Swept {
            unanswered: 1,
            ..Swept::default()
        }
    );
    assert_eq!(kept(&p, &code, &secret), ([0; 5], false, false));
    // Its daemon's next poll is answered as for a code never issued; it asks again.
    assert_eq!(
        p.poll(&secret, T0 + PENDING_FOR + 2),
        Poll::Refused("unknown-request".into(), None)
    );
    assert!(p.polls.lock().expect("polls").is_empty());
}

#[test]
fn a2_6584_a_refused_request_goes_a_day_after_its_answer_and_approved_ones_stay() {
    let (p, _) = store();
    let (declined_secret, declined) = ask(&p, "phone", None, false, T0);
    p.ask_world(&declined, "mars").expect("a world");
    let answered = T0 + 100;
    assert_eq!(
        p.decline("acct_owner", &declined, answered),
        Ok(Declined::Done)
    );
    // A request its home replaced is refused `superseded`, and goes the same way.
    let (old_secret, old) = ask(&p, "phone", None, false, T0);
    assert_eq!(
        p.supersede(&old_secret, answered).expect("superseded"),
        Some(old.clone())
    );
    // An approved Soul's token handed over (delivered), and one approved and not yet collected.
    let (_, delivered) = pair_in(&p, "acct_a", "mars");
    let (approved_secret, approved_code) = ask(&p, "tablet", None, false, T0);
    p.ask_world(&approved_code, "mars").expect("a world");
    let approved = p.approve("acct_b", &approved_code, T0).expect("approved");
    assert_eq!(kept(&p, &declined, &declined_secret).0, [1, 1, 0, 0, 1]);
    assert_eq!(
        p.sweep(answered + 23 * 3600).expect("swept"),
        Swept::default()
    );
    assert_eq!(kept(&p, &declined, &declined_secret).0, [1, 1, 0, 0, 1]);
    assert!(matches!(
        p.shown("acct_owner", &declined, answered + 23 * 3600),
        Ok(Shown::Answered(_))
    ));
    let swept = p.sweep(answered + 25 * 3600).expect("swept");
    assert_eq!(
        swept,
        Swept {
            refused: 2,
            ..Swept::default()
        }
    );
    assert_eq!(
        kept(&p, &declined, &declined_secret),
        ([0; 5], false, false)
    );
    assert_eq!(kept(&p, &old, &old_secret), ([0; 5], false, false));
    // Thirty days on, the approved and the delivered request are still there, and the world still lists both Souls.
    assert_eq!(p.sweep(T0 + 30 * DAY).expect("swept"), Swept::default());
    assert_eq!(
        kept(&p, &approved_code, &approved_secret).0,
        [1, 1, 0, 0, 1]
    );
    let mut visitors: Vec<String> = p
        .visitors("mars", 20)
        .expect("visitors")
        .into_iter()
        .map(|v| v.soul)
        .collect();
    visitors.sort();
    let mut both = vec![delivered, approved.clone()];
    both.sort();
    assert_eq!(visitors, both);
    // The approved one is still collected by its daemon.
    assert!(matches!(
        p.poll(&approved_secret, T0 + 30 * DAY),
        Poll::Token { grant, .. } if grant == approved
    ));
}

#[test]
fn a3_6584_past_the_most_kept_the_oldest_unanswered_requests_go_first() {
    let (mut p, _) = store();
    p.pending_most = 5;
    // An approved request is not counted and never trimmed.
    let (_, approved) = pair_in(&p, "acct_a", "mars");
    let asked: Vec<(String, String)> = (0..p.pending_most as u64 + 10)
        .map(|n| ask(&p, "flood", None, false, T0 + n))
        .collect();
    for (n, (secret, code)) in asked.iter().enumerate() {
        let there = kept(&p, code, secret);
        if n < 10 {
            assert_eq!(
                there,
                ([0; 5], false, false),
                "request {n} is among the ten oldest"
            );
        } else {
            assert_eq!(there.0[0], 1, "request {n} is kept");
            assert!(there.1);
        }
    }
    let requests: i64 =
        p.db.lock()
            .expect("the store")
            .query_row("SELECT COUNT(*) FROM pair_requests_v1", [], |r| r.get(0))
            .expect("a count");
    assert_eq!(requests, 6, "five pending and the approved one");
    assert!(p.polls.lock().expect("polls").len() as i64 <= requests);
    assert!(
        p.visitors("mars", 20)
            .expect("visitors")
            .iter()
            .any(|v| v.soul == approved)
    );
    // Asked in the same second, the newest is still the one kept; and the sweep trims to a lowered limit as well.
    let (newest_secret, newest) = (0..8)
        .map(|_| ask(&p, "flood", None, false, T0 + 100))
        .last()
        .expect("asked");
    p.pending_most = 1;
    assert_eq!(
        p.sweep(T0 + 101).expect("swept"),
        Swept {
            over: 4,
            ..Swept::default()
        }
    );
    assert_eq!(kept(&p, &newest, &newest_secret).0[0], 1);
    assert_eq!(p.poll(&newest_secret, T0 + 102), Poll::Pending);
}

#[test]
fn a1_6584_agent_login_requests_pending_or_cancelled_go_after_seven_days_and_ready_ones_stay() {
    let (p, _) = store();
    {
        let db = p.db.lock().expect("the store");
        for (id, state, created) in [
            ("aq_pending", "pending", T0),
            ("aq_cancelled", "cancelled", T0),
            ("aq_ready", "ready", T0),
            ("aq_young", "pending", T0 + 6 * DAY),
        ] {
            db.execute(
                "INSERT INTO agent_login_requests_v1(id,device_id,device_name,label,secret_hash,idem_hash,input_hash,
                   nonce,created,state) VALUES(?1,'dv','laptop','agent','h',?1,'i','n',?2,?3)",
                params![id, created as i64, state],
            )
            .expect("a login request");
        }
    }
    let swept = p.sweep(T0 + PENDING_FOR + 1).expect("swept");
    assert_eq!(
        swept,
        Swept {
            logins: 2,
            ..Swept::default()
        }
    );
    let db = p.db.lock().expect("the store");
    let mut q = db
        .prepare("SELECT id FROM agent_login_requests_v1 ORDER BY id")
        .expect("a query");
    let left: Vec<String> = q
        .query_map([], |r| r.get(0))
        .expect("rows")
        .collect::<Result<_, _>>()
        .expect("ids");
    assert_eq!(left, ["aq_ready", "aq_young"]);
}

/// The list of ten Souls with the largest pictures, as it is and asked without them: the same rows but for the two
/// pictures, and what they weigh.
#[test]
fn an_accounts_souls_are_listed_without_their_pictures_when_asked() {
    use crate::accounts::serve::{App, now};
    use serde_json::{Value, json};
    let (pairing, _) = store();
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
    let ada = app
        .store
        .sign_in(crate::accounts::start::TEST_ISSUER, "Ada", now())
        .expect("signed in")
        .account;
    let p = app.pairing.as_ref().unwrap();
    for _ in 0..10 {
        let (_, grant) = pair_in(p, &ada, "eden");
        p.set_picture(&ada, &grant, &png(8, None))
            .expect("a picture");
        p.set_portrait(&app.store, &ada, &grant, &png(8, None))
            .expect("a portrait");
    }
    // As large as a kept one may be.
    let full = [souls::PICTURE_BYTES as i64];
    for table in ["soul_pictures_v1", "soul_portraits_v1"] {
        let grown = format!("UPDATE {table} SET bytes = zeroblob(?1)");
        assert_eq!(p.db.lock().unwrap().execute(&grown, full), Ok(10));
    }
    let list = |ask: Value| {
        let ask = ask.to_string();
        let (status, _, text, _) = route::route(
            &app,
            "POST",
            "/v1/account/souls",
            None,
            ask.as_bytes(),
            None,
        )
        .expect("a pairing path");
        assert_eq!(status, 200);
        (text.len(), serde_json::from_str::<Value>(&text).unwrap())
    };
    let (whole, mut all) = list(json!({"test_person": "Ada"}));
    let (bare, without) = list(json!({"test_person": "Ada", "pictures": false}));
    println!("ten Souls, two pictures each: {whole} bytes, without them {bare}");
    for row in all["souls"].as_array_mut().unwrap() {
        for picture in ["picture", "portrait"] {
            let url = row.as_object_mut().unwrap().remove(picture);
            assert!(url.unwrap().as_str().unwrap().len() > 349_000);
        }
    }
    assert_eq!(all, without);
    assert!(whole > 6_990_000 && bare < 4_000, "{whole}, {bare}");
}

/// #9850: while the directory's own store fails, no pairing or account request is refused as the asker's fault.
#[test]
fn a_failed_store_is_never_the_askers_fault() {
    use crate::accounts::serve::App;
    use serde_json::{Value, json};
    let (pairing, _) = store();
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
    let p = app.pairing.as_ref().unwrap();
    let (_, code) = ask(p, "phone", None, false, crate::accounts::serve::now());
    p.db.lock().unwrap().execute_batch(BROKEN).unwrap();
    let soul = format!("soul-{}-0", "a".repeat(32));
    let ada = |more: Value| {
        let mut b = json!({"test_person": "Ada", "confirm": true});
        b.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        b
    };
    let asked =
        json!({"secret_hash": "ab".repeat(32), "device": "phone", "label": "agent", "new": true});
    let mut wrong = Vec::new();
    for (path, bearer, body) in [
        ("/v1/pair/request", None, asked),
        ("/v1/pair/show", None, ada(json!({"code": code}))),
        ("/v1/pair/approve", None, ada(json!({"code": code}))),
        ("/v1/pair/decline", None, ada(json!({"code": code}))),
        ("/v1/account/agents", None, ada(json!({}))),
        ("/v1/account/agents/g/revoke", None, ada(json!({}))),
        ("/v1/account/requests/r", None, ada(json!({}))),
        ("/v1/account/requests/r/approve", None, ada(json!({}))),
        ("/v1/account/requests/r/cancel", None, ada(json!({}))),
        ("/v1/agent/account", Some("sacct_a"), json!({})),
        (
            "/v1/pair/operator/approve",
            None,
            json!({"world": "eden", "code": code}),
        ),
        ("/v1/pair/operator/retire", None, json!({"soul": soul})),
        (
            "/v1/pair/operator/retire-all",
            None,
            json!({"world": "eden"}),
        ),
    ] {
        let body = body.to_string();
        let (status, _, text, _) = operator::route(&app, "POST", path, body.as_bytes(), true)
            .or_else(|| route::route(&app, "POST", path, bearer, body.as_bytes(), None))
            .expect("a pairing path");
        if status != 500 || !text.contains(r#""refused":"store""#) {
            wrong.push(format!("{path}: {status} {text}"));
        }
        // The agent's account requests say what to do, too.
        if path.contains("account") && !text.contains("Try again in a few seconds") {
            wrong.push(format!("{path} says nothing to do: {text}"));
        }
    }
    assert_eq!(wrong, Vec::<String>::new());
    assert_eq!(p.creator_by_token("token"), Err("store"));
}

/// #9892: a fault of the directory's store while a client waits ends no wait. It is answered as pending, with its name,
/// at whatever point it comes, and once it is over the client has its token.
#[test]
fn a_waiting_client_outlasts_a_fault_of_the_store() {
    use crate::accounts::serve::App;
    use serde_json::{Value, json};
    let (pairing, _) = store();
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
    let p = app.pairing.as_ref().unwrap();
    let post = |path: &str, body: Value| -> Value {
        let body = body.to_string();
        let got = route::route(&app, "POST", path, None, body.as_bytes(), None);
        let (status, _, text, _) = got.expect("a pairing path");
        json!([status, serde_json::from_str::<Value>(&text).unwrap()])
    };
    let without = |table: &str, then: &dyn Fn() -> Value| {
        let rename = |a: &str, b: &str| {
            let sql = format!("ALTER TABLE {a} RENAME TO {b}");
            p.db.lock().unwrap().execute_batch(&sql).unwrap();
        };
        rename(table, "away");
        let got = then();
        rename("away", table);
        got
    };
    let start = crate::accounts::serve::now();
    let (secret, code) = ask(p, "phone", None, false, start);
    let asked = std::cell::Cell::new(start);
    let poll = || {
        // Each question comes after its interval, as a client's does.
        asked.set(asked.get() + 10 * INTERVAL);
        match p.poll(&secret, asked.get()) {
            Poll::Token { token, .. } => json!({"token": token}),
            other => json!(format!("{other:?}")),
        }
    };
    // What a client is told while each table it needs is away, by how far its request is.
    let mut told = vec![("waiting", without("pair_requests_v1", &poll))];
    assert_eq!(poll(), json!("Pending"));
    p.approve("acct_owner", &code, asked.get())
        .expect("approved");
    told.push(("approved", without("pair_requests_v1", &poll)));
    told.push(("its world", without("pair_request_worlds_v1", &poll)));
    told.push(("its token", without("pair_handed_v1", &poll)));
    let first = poll();
    let token = first["token"].as_str().expect("a token after the faults");
    told.push(("handed over", without("pair_handed_v1", &poll)));
    assert_eq!(poll(), first, "handed again after the fault");
    assert_eq!(p.token_owner(token).expect("it holds").0, "acct_owner");

    // As a client hears it, and the account's sign-in (`login --wait`).
    let pending = json!([200, {"pending": "authorization_pending", "fault": "store"}]);
    let again = || post("/v1/pair/poll", json!({"secret": secret}));
    let heard = without("pair_requests_v1", &again);
    let key = || crate::accounts::b64url(&random::<32>());
    let poll_secret = key();
    let login = post(
        "/v1/agent/account/login",
        json!({"agentLabel": "test agent", "pollSecret": poll_secret, "idempotencyKey": key(),
               "device": {"id": format!("dev_{}", "a".repeat(32)), "name": "phone"}}),
    );
    let id = login[1]["request"]["id"].as_str().expect("a request");
    let wait = || {
        post(
            "/v1/agent/account/requests/poll",
            json!({"requestId": id, "pollSecret": poll_secret}),
        )
    };
    let waits = json!([200, {"request": {"id": id, "status": "pending"}, "fault": "store"}]);
    let asked_early = without("agent_login_requests_v1", &wait);
    assert_eq!(wait()[1]["request"]["status"], "pending");
    let approved = post(
        &format!("/v1/account/requests/{id}/approve"),
        json!({"test_person": "Ada", "confirm": true}),
    );
    assert_eq!(approved[0], 200, "{approved}");
    let asked_late = without("agent_logins_v1", &wait);
    assert!(wait()[1]["token"].is_string(), "signed in after the faults");

    let fault = json!(r#"Fault("store")"#);
    told.retain(|(_, got)| *got != fault);
    assert_eq!(
        (told, heard, asked_early, asked_late),
        (vec![], pending, waits.clone(), waits)
    );
}

/// #9919: nor does a world store that fails while the world's owner is read. The fault keeps its name, and the owner
/// last read never stands in for it.
#[test]
fn a_waiting_client_outlasts_a_failed_read_of_its_worlds_owner() {
    use replica::ids::{Id, Scope};
    use std::sync::{Arc, RwLock};
    let (mut p, _) = store();
    let a = Id::new(Scope([1; 16]), 0).unwrap();
    let garden: Answer = Arc::new(RwLock::new(owned_by(Some(a), 0)));
    two_worlds(&mut p, garden.clone(), None);
    let (secret, code) = ask(&p, "phone", None, false, T0);
    p.ask_world(&code, "garden").expect("a placed world");
    p.approve("acct_owner", &code, T0).expect("approved");
    *garden.write().unwrap() = Err("store-error".into());
    for n in 1..3 {
        let told = p.poll(&secret, T0 + n * 10);
        assert_eq!(told, Poll::Fault("store-error"));
    }
    *garden.write().unwrap() = owned_by(Some(a), 0);
    let told = p.poll(&secret, T0 + 30);
    assert!(matches!(told, Poll::Token { .. }), "{told:?}");
}

/// #9919: an upgrade's answer is never without the Soul's former id because the store failed: the client would take
/// the Soul for another and end. It waits, and is handed the same token with the id.
#[test]
fn an_upgrades_answer_waits_for_the_former_id() {
    use crate::accounts::serve::{App, now};
    use serde_json::{Value, json};
    let (p, _) = store();
    let brought = format!("soul-{}-0", "ab".repeat(16));
    let (secret, code) = ask(&p, "phone", None, false, now());
    p.ask_world(&code, "eden").expect("a world");
    p.ask_former(&code, "s_ada").expect("a former id");
    let imported = |_: &str, _: &str| Ok(Some((brought.clone(), "acct_owner".to_string())));
    p.approve_with("acct_owner", &code, now(), &imported)
        .expect("approved");
    let app = App {
        store: crate::accounts::store::Store::open(std::path::Path::new(":memory:")).unwrap(),
        verifier: None,
        test_sign_in: true,
        view_key: None,
        origin: None,
        mailbox_key: None,
        pairing: Some(p),
        log: Mutex::new(Box::new(std::io::sink())),
        worlds: None,
    };
    let p = app.pairing.as_ref().unwrap();
    let poll = || -> Value {
        // Asked at once: its interval is not what is tested.
        p.polls.lock().unwrap().clear();
        let body = json!({"secret": secret}).to_string();
        let got = route::route(&app, "POST", "/v1/pair/poll", None, body.as_bytes(), None);
        serde_json::from_str(&got.expect("a pairing path").2).unwrap()
    };
    let rename = |a: &str, b: &str| {
        let sql = format!("ALTER TABLE {a} RENAME TO {b}");
        p.db.lock().unwrap().execute_batch(&sql).unwrap();
    };
    rename("pair_request_formers_v1", "away");
    assert_eq!(
        poll(),
        json!({"pending": "authorization_pending", "fault": "store"})
    );
    rename("away", "pair_request_formers_v1");
    let got = poll();
    assert_eq!(
        (&got["grant"], &got["former"]),
        (&json!(brought), &json!("s_ada"))
    );
    let token = got["token"].as_str().expect("the token");
    assert_eq!(p.token_owner(token).expect("it holds").0, "acct_owner");
}

/// Makes a delivery fail at its commit and nowhere before: a row that points at nothing, which SQLite refuses only there.
const FAILS: &str = "PRAGMA foreign_keys = ON; CREATE TABLE absent(id INTEGER PRIMARY KEY);
    CREATE TABLE points(id INTEGER REFERENCES absent(id) DEFERRABLE INITIALLY DEFERRED);
    CREATE TRIGGER at_the_commit AFTER INSERT ON pair_handed_v1 BEGIN INSERT INTO points VALUES (1); END;";
const MENDED: &str = "DROP TRIGGER at_the_commit";

/// #9919: a placed world's text is built before the commit and sent after it. When the commit fails and the new device
/// never asks again, the copier writes the file from the store, so the Soul's earlier device still gets in.
#[test]
fn a_commit_that_fails_leaves_the_earlier_device_its_seat() {
    use replica::ids::{Id, Scope};
    use std::sync::{Arc, RwLock};
    let (mut p, _) = store();
    let a = Id::new(Scope([1; 16]), 0).unwrap();
    let garden: Answer = Arc::new(RwLock::new(owned_by(Some(a), 0)));
    let file = two_worlds(&mut p, garden, None);
    p.reconcile_current_authority().unwrap();
    let held = pair_in(&p, "acct_owner", "garden");
    let lines = || -> Vec<String> {
        let text = std::fs::read_to_string(&file).unwrap();
        let its = text.lines().filter(|l| l.starts_with(&held.1));
        its.map(str::to_owned).collect()
    };
    assert_eq!(lines(), [token_line(&held)]);
    let (secret, code) = ask(&p, "new laptop", Some(&held.1), true, T0);
    p.ask_world(&code, "garden").expect("a placed world");
    p.approve("acct_owner", &code, T0).expect("approved");
    p.db.lock().unwrap().execute_batch(FAILS).unwrap();
    assert_eq!(p.poll(&secret, T0 + 10), Poll::Fault("store"));
    p.db.lock().unwrap().execute_batch(MENDED).unwrap();
    assert!(copy_until_done(&p, std::time::Duration::from_secs(5)));
    assert_eq!(lines(), [token_line(&held)]);
}

/// #9919: when the store fails at the commit itself, the gateway's file already names a token. It was given to nobody,
/// and the client's next question replaces it.
#[test]
fn a_commit_that_fails_leaves_no_token_that_works() {
    let (p, tokens) = store();
    let (secret, code) = ask(&p, "phone", None, false, T0);
    let grant = p.approve("acct_owner", &code, T0).expect("approved");
    p.db.lock().unwrap().execute_batch(FAILS).unwrap();
    let named = || -> Vec<String> {
        let text = std::fs::read_to_string(&tokens).unwrap_or_default();
        let of = |l: &str| Some(l.strip_prefix(&grant)?.trim().to_owned());
        text.lines().filter_map(of).collect()
    };
    assert_eq!(named(), Vec::<String>::new());
    assert_eq!(p.poll(&secret, T0 + 10), Poll::Fault("store"));
    let early = named();
    assert_eq!(
        early.len(),
        1,
        "the file was written before the commit failed"
    );
    let held: i64 =
        p.db.lock()
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM paired_souls_v1 WHERE token_hash IS NOT NULL",
                [],
                |r| r.get(0),
            )
            .unwrap();
    assert_eq!(held, 0, "the store holds no token");

    p.db.lock().unwrap().execute_batch(MENDED).unwrap();
    let Poll::Token { token, .. } = p.poll(&secret, T0 + 20) else {
        panic!("a token after the fault")
    };
    assert_eq!(named(), [to_hex(&sha256(token.as_bytes()))]);
    assert_ne!(named(), early);
}

/// Takes the tables the pairing requests read out of the store.
const BROKEN: &str = "PRAGMA foreign_keys = OFF; DROP TABLE pair_requests_v1; DROP TABLE paired_souls_v1;
    DROP TABLE agent_logins_v1; DROP TABLE agent_login_requests_v1; DROP TABLE operator_test_souls_v1;";

/// #7074: the portrait the owner's world page drew of its Soul is kept, signed in, through a picture's check and hold
/// point, in its own place: the list carries it beside the owner's own picture, which clearing leaves it. Only the
/// owner keeps one; a file that is not a picture is refused by name. Served, as the page asks.
#[test]
fn n7074_the_owners_page_keeps_its_souls_portrait_and_the_list_carries_it() {
    use crate::accounts::b64url;
    use crate::accounts::serve::{App, now};
    use serde_json::{Value, json};
    let (pairing, _) = store();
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
    let post = |path: &str, body: Value| -> (u16, Value) {
        let (status, _, text, _) =
            route::route(&app, "POST", path, None, body.to_string().as_bytes(), None)
                .expect("a pairing path");
        (status, serde_json::from_str(&text).unwrap_or_default())
    };
    let ada = app
        .store
        .sign_in(crate::accounts::start::TEST_ISSUER, "Ada", now())
        .expect("signed in")
        .account;
    let p = app.pairing.as_ref().unwrap();
    let (_, grant) = pair_in(p, &ada, "eden");
    let listed = || post("/v1/account/souls", json!({"test_person": "Ada"})).1["souls"][0].clone();
    assert_eq!(
        (&listed()["picture"], &listed()["portrait"]),
        (&Value::Null, &Value::Null),
        "a new Soul has neither"
    );

    let face = png(96, Some("Comment\0secret place"));
    let keep = |who: &str, portrait: String| {
        post(
            "/v1/account/souls/portrait",
            json!({"test_person": who, "soul": grant, "portrait": portrait}),
        )
    };
    assert_eq!(keep("Ada", b64url(&face)).0, 200);
    let row = listed();
    let url = row["portrait"]
        .as_str()
        .expect("the portrait, as a data: URL");
    assert!(url.starts_with("data:image/png;base64,"), "{url}");
    assert_eq!(
        row["picture"],
        Value::Null,
        "a portrait is not the owner's picture"
    );
    let (format, bytes) = p.mine_one(&ada, &grant).unwrap().portrait.expect("kept");
    assert_eq!(format, "png");
    assert!(
        !bytes.windows(6).any(|w| w == b"secret"),
        "metadata stripped"
    );

    // someone else's page, a model and an oversized picture are refused, and the kept portrait stands
    assert_eq!(keep("Bea", b64url(&png(8, None))).0, 404);
    assert_eq!(keep("Ada", b64url(b"glTF")).0, 400);
    let (status, refused) = keep("Ada", b64url(&png(souls::PICTURE_SIDE as u32 + 1, None)));
    assert_eq!(status, 400, "{refused}");
    assert_eq!(
        post(
            "/v1/account/souls/portrait",
            json!({"test_person": "Ada", "soul": grant}),
        ),
        (400, json!({"refused": "portrait"}))
    );
    assert_eq!(listed()["portrait"], url);

    // the owner's own picture is listed beside it; clearing the picture leaves the portrait
    p.set_picture(&ada, &grant, &png(8, None))
        .expect("a picture");
    assert!(listed()["picture"].is_string());
    assert_eq!(listed()["portrait"], url);
    p.clear_picture(&ada, &grant).expect("cleared");
    assert_eq!(
        (&listed()["picture"], &listed()["portrait"]),
        (&Value::Null, &json!(url))
    );
}

#[test]
fn n7598_a_soul_brought_over_and_not_yet_paired_keeps_its_portrait_too() {
    // soul.game's My Souls showed letters: its Souls came over from today's engine (X11) and are listed by
    // `mine_with_imports`, but the portrait route only knew paired Souls (`unknown-soul`), and the list never read one
    use crate::accounts::b64url;
    use crate::accounts::serve::{App, now};
    use serde_json::{Value, json};
    let (pairing, tokens) = store();
    let accounts = tokens.with_file_name("accounts.sqlite");
    // Ada's account first, then X11's tables beside it (the store holds its file exclusively while open)
    let ada = crate::accounts::store::Store::open(&accounts)
        .unwrap()
        .sign_in(crate::accounts::start::TEST_ISSUER, "Ada", now())
        .expect("signed in")
        .account;
    let grant = format!("soul-{}-0", "b7".repeat(16));
    {
        let db = rusqlite::Connection::open(&accounts).unwrap();
        db.execute_batch("CREATE TABLE imported_souls_v1(world TEXT,old_soul TEXT,soul TEXT); CREATE TABLE souls_v1(soul TEXT,account_id TEXT,name TEXT,description TEXT);").unwrap();
        let soul = format!("{}:0", "b7".repeat(16));
        db.execute(
            "INSERT INTO imported_souls_v1 VALUES('eden','s_old',?1)",
            params![soul],
        )
        .unwrap();
        db.execute(
            "INSERT INTO souls_v1 VALUES(?1,?2,'Imported','')",
            params![soul, ada],
        )
        .unwrap();
        let gone = format!("{}:0", "c8".repeat(16));
        db.execute(
            "INSERT INTO imported_souls_v1 VALUES('eden','s_gone',?1)",
            params![gone],
        )
        .unwrap();
        db.execute(
            "INSERT INTO souls_v1 VALUES(?1,?2,'Gone','')",
            params![gone, ada],
        )
        .unwrap();
    }
    let app = App {
        store: crate::accounts::store::Store::open(&accounts).unwrap(),
        verifier: None,
        test_sign_in: true,
        view_key: None,
        origin: None,
        mailbox_key: None,
        pairing: Some(pairing),
        log: Mutex::new(Box::new(std::io::sink())),
        worlds: None,
    };
    let post = |path: &str, body: Value| -> (u16, Value) {
        let (status, _, text, _) =
            route::route(&app, "POST", path, None, body.to_string().as_bytes(), None)
                .expect("a pairing path");
        (status, serde_json::from_str(&text).unwrap_or_default())
    };
    let listed = || post("/v1/account/souls", json!({"test_person": "Ada"})).1["souls"][0].clone();
    assert_eq!(listed()["soul"], json!(grant), "listed though never paired");
    assert_eq!(listed()["portrait"], Value::Null);
    let keep = |who: &str| {
        post(
            "/v1/account/souls/portrait",
            json!({"test_person": who, "soul": grant, "portrait": b64url(&png(96, None))}),
        )
    };
    assert_eq!(keep("Bea").0, 404, "only its owner's page keeps it");
    assert_eq!(keep("Ada"), (200, json!({"ok": true, "soul": grant})));
    let url = listed()["portrait"].clone();
    assert!(
        url.as_str()
            .is_some_and(|u| u.starts_with("data:image/png;base64,")),
        "{url}"
    );
    let p = app.pairing.as_ref().unwrap();
    assert!(
        p.mine(&ada).unwrap().is_empty(),
        "keeping a portrait registers nothing"
    );
    assert!(!tokens.exists(), "nor writes an authority file");

    // an imported Soul that was retired before it was ever paired is not listed and keeps none
    let gone = format!("soul-{}-0", "c8".repeat(16));
    p.db.lock()
        .unwrap()
        .execute(
            "INSERT INTO soul_profiles_v1(grant_text, retired_at) VALUES (?1, ?2)",
            params![gone, T0],
        )
        .unwrap();
    let keep_gone = post(
        "/v1/account/souls/portrait",
        json!({"test_person": "Ada", "soul": gone, "portrait": b64url(&png(96, None))}),
    );
    assert_eq!(keep_gone.0, 404, "{keep_gone:?}");
    assert!(
        p.mine_with_imports(&app.store, &ada)
            .unwrap()
            .iter()
            .all(|m| m.soul != gone),
        "a retired Soul is not listed"
    );

    // once paired, the same portrait is its list's
    p.register(&grant, &ada).unwrap();
    assert_eq!(listed()["portrait"], url);
    p.retire(&ada, &grant, T0).unwrap();
    assert_eq!(keep("Ada").0, 400, "a retired Soul keeps none");
}

#[test]
fn t7620_an_imported_soul_is_listed_with_the_look_it_was_brought_over_with() {
    // The owner's Souls came over from today's engine; their looks are kept by the import, not by any world until
    // their agent joins, so My Souls showed their initials
    use crate::accounts::serve::{App, now};
    use serde_json::{Value, json};
    let (pairing, tokens) = store();
    let accounts = tokens.with_file_name("accounts.sqlite");
    let ada = crate::accounts::store::Store::open(&accounts)
        .unwrap()
        .sign_in(crate::accounts::start::TEST_ISSUER, "Ada", now())
        .expect("signed in")
        .account;
    let look = json!({"hair": "mohawk", "hair1": "#2f6fd0"});
    {
        let db = rusqlite::Connection::open(&accounts).unwrap();
        db.execute_batch("CREATE TABLE imported_souls_v1(world TEXT,old_soul TEXT,soul TEXT); CREATE TABLE souls_v1(soul TEXT,account_id TEXT,name TEXT,description TEXT); CREATE TABLE legacy_looks_v1(soul TEXT PRIMARY KEY, reason TEXT NOT NULL, body TEXT NOT NULL);").unwrap();
        for (n, body) in [
            (
                "d1",
                Some(
                    json!({"family": "humanoid", "model": "humanoid2-0123456789abcdef", "params": look}),
                ),
            ),
            (
                "d2",
                Some(json!({"family": "floater", "model": "verdelis"})),
            ),
            ("d3", None),
        ] {
            let soul = format!("{}:0", n.repeat(16));
            db.execute(
                "INSERT INTO imported_souls_v1 VALUES('eden','s_old',?1)",
                params![soul],
            )
            .unwrap();
            db.execute(
                "INSERT INTO souls_v1 VALUES(?1,?2,'Imported','')",
                params![soul, ada],
            )
            .unwrap();
            if let Some(body) = body {
                db.execute(
                    "INSERT INTO legacy_looks_v1 VALUES(?1,'custom-humanoid',?2)",
                    params![soul, body.to_string()],
                )
                .unwrap();
            }
        }
    }
    let app = App {
        store: crate::accounts::store::Store::open(&accounts).unwrap(),
        verifier: None,
        test_sign_in: true,
        view_key: None,
        origin: None,
        mailbox_key: None,
        pairing: Some(pairing),
        log: Mutex::new(Box::new(std::io::sink())),
        worlds: None,
    };
    let (status, _, text, _) = route::route(
        &app,
        "POST",
        "/v1/account/souls",
        None,
        json!({"test_person": "Ada"}).to_string().as_bytes(),
        None,
    )
    .expect("a pairing path");
    assert_eq!(status, 200);
    let listed: Value = serde_json::from_str(&text).unwrap();
    let look_of = |n: &str| {
        listed["souls"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["soul"] == json!(format!("soul-{}-0", n.repeat(16))))
            .expect("listed")["look"]
            .clone()
    };
    assert_eq!(look_of("d1"), look, "a humanoid look, its params");
    assert_eq!(look_of("d2"), Value::Null, "not a humanoid look: none");
    assert_eq!(
        look_of("d3"),
        Value::Null,
        "brought over with no body: none"
    );
    // once paired, the look it was brought over with still shows
    let grant = format!("soul-{}-0", "d1".repeat(16));
    let p = app.pairing.as_ref().unwrap();
    p.register(&grant, &ada).unwrap();
    let row = p.mine_with_imports(&app.store, &ada).unwrap();
    let row = row.iter().find(|m| m.soul == grant).unwrap();
    assert_eq!(
        row.look
            .as_deref()
            .map(|t| serde_json::from_str::<Value>(t).unwrap()),
        Some(look)
    );
}

#[test]
fn t7620_an_unreadable_imported_look_leaves_the_list_whole() {
    // A looks row the store cannot read (a body that is not text) costs the looks, never the owner's list
    use crate::accounts::serve::{App, now};
    use serde_json::{Value, json};
    let (pairing, tokens) = store();
    let accounts = tokens.with_file_name("accounts.sqlite");
    let ada = crate::accounts::store::Store::open(&accounts)
        .unwrap()
        .sign_in(crate::accounts::start::TEST_ISSUER, "Ada", now())
        .expect("signed in")
        .account;
    let soul = format!("{}:0", "e1".repeat(16));
    {
        let db = rusqlite::Connection::open(&accounts).unwrap();
        db.execute_batch("CREATE TABLE imported_souls_v1(world TEXT,old_soul TEXT,soul TEXT); CREATE TABLE souls_v1(soul TEXT,account_id TEXT,name TEXT,description TEXT); CREATE TABLE legacy_looks_v1(soul TEXT, reason TEXT, body);").unwrap();
        db.execute(
            "INSERT INTO imported_souls_v1 VALUES('eden','s_old',?1)",
            params![soul],
        )
        .unwrap();
        db.execute(
            "INSERT INTO souls_v1 VALUES(?1,?2,'Imported','')",
            params![soul, ada],
        )
        .unwrap();
        db.execute(
            "INSERT INTO legacy_looks_v1 VALUES(?1,'custom-humanoid',NULL)",
            params![soul],
        )
        .unwrap();
    }
    let store = crate::accounts::store::Store::open(&accounts).unwrap();
    assert!(
        store.imported_looks(&ada).is_err(),
        "the looks themselves are unreadable"
    );
    let app = App {
        store,
        verifier: None,
        test_sign_in: true,
        view_key: None,
        origin: None,
        mailbox_key: None,
        pairing: Some(pairing),
        log: Mutex::new(Box::new(std::io::sink())),
        worlds: None,
    };
    let (status, _, text, _) = route::route(
        &app,
        "POST",
        "/v1/account/souls",
        None,
        json!({"test_person": "Ada"}).to_string().as_bytes(),
        None,
    )
    .expect("a pairing path");
    assert_eq!(status, 200, "the list is answered");
    let listed: Value = serde_json::from_str(&text).unwrap();
    let row = listed["souls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["soul"] == json!(format!("soul-{}-0", "e1".repeat(16))))
        .expect("still listed")
        .clone();
    assert_eq!(row["look"], Value::Null);
}

/// #6591: garden on this machine (`m1`, from the placement's map) and forest on `m2` (from the directory's own copy of
/// the map, as the starter records it), each machine a stand-in host agent over its own folder. The two worlds' tokens
/// files, and the stand-in.
fn two_machines(
    p: &mut Pairing,
) -> (
    PathBuf,
    PathBuf,
    std::sync::Arc<crate::host::stand_in::StandIn>,
) {
    use replica::ids::{Id, Scope};
    use std::sync::Arc;
    let a = Id::new(Scope([1; 16]), 0).unwrap();
    let zone = Id::new(Scope([3; 16]), 1).unwrap();
    let root = p
        .tokens_file
        .as_ref()
        .unwrap()
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap();
    let (m1, m2) = (root.join("m1"), root.join("m2"));
    let instance = |l: u8| {
        format!(
            "{}-{}",
            to_hex(&[l; 16]),
            crate::accounts::principal_text(zone).replace(':', "-")
        )
    };
    let founder = crate::accounts::principal_text(a);
    let file = |machine: &Path, l: u8| {
        let folder = machine.join("worlds").join(instance(l));
        std::fs::create_dir_all(&folder).unwrap();
        folder.join("tokens")
    };
    let (garden, forest) = (file(&m1, 4), file(&m2, 5));
    let registry = root.join("authority.json");
    std::fs::write(
        &registry,
        serde_json::json!({"format": "souls/world-authority/1",
            "worlds": {"garden": {"instance": instance(4), "creator": founder}}})
        .to_string(),
    )
    .unwrap();
    let placed = root.join("placed.json");
    authority::record_placed(&placed, "forest", &instance(5), &founder, Some("m2")).unwrap();
    p.authority_file = Some(registry);
    p.placed_file = Some(placed);
    let (hosts, stand_in) = crate::host::stand_in::hosts(&[("m1", &m1, false), ("m2", &m2, true)]);
    p.hosts = Some(hosts);
    p.current_owner_reader(Arc::new(move |world| {
        Ok(crate::worlds::list::handoff::Ownership {
            founder: a,
            creator: Some(a),
            generation: 0,
            lineage: if world == "forest" { [5; 16] } else { [4; 16] },
            zone,
        })
    }))
    .unwrap();
    (garden, forest, stand_in)
}

#[test]
fn t6591_worlds_on_two_machines_pair_and_revoke_through_their_own_host_agents_and_a_stopped_one_holds_no_other()
 {
    let (mut p, _) = store();
    let (garden, forest, stand_in) = two_machines(&mut p);
    p.reconcile_current_authority().unwrap();
    let here = pair_in(&p, "acct_owner", "garden");
    let there = pair_in(&p, "acct_owner", "forest");
    let read = |f: &PathBuf| std::fs::read_to_string(f).unwrap();
    assert!(
        read(&garden).contains(&token_line(&here)) && !read(&garden).contains(&token_line(&there))
    );
    assert!(
        read(&forest).contains(&token_line(&there)) && !read(&forest).contains(&token_line(&here))
    );
    // A revoke takes the token out of the second machine's file.
    p.revoke("acct_owner", &there.1).expect("revoked");
    assert!(
        !read(&forest).contains(&token_line(&there)),
        "{}",
        read(&forest)
    );
    // The second machine's agent stopped: a pairing there is refused `world-starting` (and stays pending), one on
    // the first still pairs.
    stand_in.stopped.lock().unwrap().insert("m2".into());
    let (_, code) = ask(&p, "studio laptop", None, false, T0);
    p.ask_world(&code, "forest").unwrap();
    assert_eq!(
        p.approve("acct_owner", &code, T0),
        Err(("world-starting", None))
    );
    let again = pair_in(&p, "acct_owner", "garden");
    assert!(read(&garden).contains(&token_line(&again)));
    stand_in.stopped.lock().unwrap().clear();
    let mut approved = None;
    for _ in 0..40 {
        approved = p.approve("acct_owner", &code, T0).ok();
        if approved.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    assert!(
        approved.is_some(),
        "the same request is approved once the machine answers again"
    );
}

#[test]
#[allow(clippy::disallowed_methods)] // It waits for a pairing on another thread, within a bound.
fn t6591_a_machine_slow_to_take_its_files_holds_no_pairing_on_another_machine() {
    let (mut p, _) = store();
    let (garden, forest, stand_in) = two_machines(&mut p);
    p.reconcile_current_authority().unwrap();
    let there = pair_in(&p, "acct_owner", "forest");
    let read = |f: &PathBuf| std::fs::read_to_string(f).unwrap();
    // The second machine's agent takes its time with `tokens`; a revoke there waits for it, outside the store.
    stand_in.held.lock().unwrap().insert("m2".into());
    std::thread::scope(|s| {
        let revoke = s.spawn(|| p.revoke("acct_owner", &there.1));
        std::thread::sleep(std::time::Duration::from_millis(200));
        let pair = s.spawn(|| pair_in(&p, "acct_owner", "garden"));
        // However long the disk takes, a pairing on the first machine ends while the second still holds the revoke.
        for _ in 0..3_000 {
            if pair.is_finished() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let (paired, waits) = (pair.is_finished(), !revoke.is_finished());
        // The machine is let go before anything is judged: the revoke it holds would never end, nor this test.
        stand_in.held.lock().unwrap().clear();
        assert!(waits, "the revoke waits on its machine");
        assert!(
            paired,
            "a pairing on the first machine waits for the second"
        );
        assert!(read(&garden).contains(&token_line(&pair.join().unwrap())));
        assert_eq!(revoke.join().unwrap(), Ok(()));
    });
    assert!(!read(&forest).contains(&token_line(&there)));
}

/// A poll whose world's machine is slow to take the key's file, and refuses it in the end, gives the Soul back to the
/// approval, unless the owner disconnected the Soul in the meantime.
#[test]
#[allow(clippy::disallowed_methods)] // It waits for a poll on another thread to have reached the machine.
fn an_approval_whose_key_did_not_reach_its_world_stands_until_the_soul_is_disconnected() {
    for revoked in [false, true] {
        let (mut p, _) = store();
        let (_, forest, stand_in) = two_machines(&mut p);
        p.reconcile_current_authority().unwrap();
        let (_, grant) = pair_in(&p, "acct_owner", "forest");
        let (secret, code) = ask(&p, "garage mini", Some(&grant), false, T0 + 10);
        p.ask_world(&code, "forest").unwrap();
        p.approve("acct_owner", &code, T0 + 10).expect("approved");
        let is = |state: &str| {
            let sql = "SELECT state = ?2 FROM pair_requests_v1 WHERE code = ?1";
            let db = p.db.lock().unwrap();
            db.query_row(sql, params![code, state], |r| r.get::<_, bool>(0))
                .expect("the request")
        };
        // Within a bound; the machine answers before a wait fails, or the poll it holds would never end.
        let wait = |what: &str, done: &dyn Fn() -> bool| {
            for _ in 0..1_000 {
                if done() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            stand_in.held.lock().unwrap().clear();
            panic!("{what}");
        };
        stand_in.held.lock().unwrap().insert("m2".into());
        std::thread::scope(|s| {
            let poll = s.spawn(|| p.poll(&secret, T0 + 20));
            wait("the poll never came to its machine", &|| is("delivered"));
            let revoke = revoked.then(|| s.spawn(|| p.revoke("acct_owner", &grant)));
            wait("the revoke never came to the store", &|| {
                !revoked || p.stored_hashes().is_empty()
            });
            stand_in.failing.lock().unwrap().insert("m2".into());
            stand_in.held.lock().unwrap().clear();
            assert_eq!(poll.join().unwrap(), Poll::Pending);
            if let Some(revoke) = revoke {
                assert_eq!(revoke.join().unwrap(), Err("tokens-file"));
            }
        });
        stand_in.failing.lock().unwrap().clear();
        assert!(copy_until_done(&p, std::time::Duration::from_secs(10)));
        let got = p.poll(&secret, T0 + 40);
        let text = std::fs::read_to_string(&forest).unwrap();
        if revoked {
            assert_eq!(got, Poll::Refused("delivered".into(), None));
            assert_eq!(p.stored_hashes(), vec![]);
            assert!(!text.contains(&grant), "{text}");
        } else {
            let Poll::Token { token, .. } = got else {
                panic!("the same approval, once its machine answers: {got:?}")
            };
            assert!(text.contains(&token_line(&(token, grant.clone()))));
        }
    }
}

#[test]
#[allow(clippy::disallowed_methods)] // The revoke is held to a wall-time bound.
fn t6591_a2_a_revoke_whose_host_agent_refuses_or_does_not_answer_is_refused_by_name_and_owed_until_it_answers()
 {
    let (mut p, _) = store();
    let (_, forest, stand_in) = two_machines(&mut p);
    p.reconcile_current_authority().unwrap();
    let souls: Vec<_> = (0..3)
        .map(|_| pair_in(&p, "acct_owner", "forest"))
        .collect();
    let read = || std::fs::read_to_string(&forest).unwrap();
    // The agent refuses `tokens` (it could not write the file).
    stand_in.failing.lock().unwrap().insert("m2".into());
    assert_eq!(p.revoke("acct_owner", &souls[0].1), Err("tokens-file"));
    assert!(
        read().contains(&token_line(&souls[0])),
        "not yet out of the file"
    );
    assert!(p.copy_owed(), "owed while the agent refuses");
    stand_in.failing.lock().unwrap().clear();
    assert!(copy_until_done(&p, std::time::Duration::from_secs(10)));
    assert!(
        !read().contains(&token_line(&souls[0])),
        "written when the agent takes it"
    );
    assert!(read().contains(&token_line(&souls[1])));
    // The agent does not answer (its 10 s run out).
    stand_in.stopped.lock().unwrap().insert("m2".into());
    let started = std::time::Instant::now();
    assert_eq!(p.revoke("acct_owner", &souls[1].1), Err("tokens-file"));
    assert!(
        started.elapsed() < std::time::Duration::from_secs(12),
        "one timeout, then at once"
    );
    assert!(read().contains(&token_line(&souls[1])));
    assert!(p.copy_owed(), "owed while the agent does not answer");
    stand_in.stopped.lock().unwrap().clear();
    assert!(copy_until_done(&p, std::time::Duration::from_secs(20)));
    assert!(
        !read().contains(&token_line(&souls[1])),
        "written when the agent answers again"
    );
    assert!(read().contains(&token_line(&souls[2])));
}

/// #7561: a new Soul's request may carry a look. Kept, it is the Soul's at the approval and the Souls file tells the
/// world (`look <grant> <params hex>`), before the daemon is handed its token. A look that is not one (not an object,
/// or past `souls::LOOK_MOST` bytes) is named in the request's answer, and the pairing goes on to its token with no
/// look. A request for a Soul already made cannot carry one.
#[test]
fn t7561_a_pairing_carries_a_look_and_a_refused_look_never_fails_it() {
    use crate::accounts::serve::{App, now, run};
    use serde_json::json;
    use std::sync::Arc;
    let (pairing, tokens) = store();
    let app = Arc::new(App {
        store: crate::accounts::store::Store::open(std::path::Path::new(":memory:")).unwrap(),
        verifier: None,
        test_sign_in: true,
        view_key: None,
        origin: None,
        mailbox_key: None,
        pairing: Some(pairing),
        log: Mutex::new(Box::new(std::io::sink())),
        worlds: None,
    });
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    let serving = app.clone();
    std::thread::spawn(move || run(listener, serving));
    let p = app.pairing.as_ref().unwrap();
    let souls_file =
        || std::fs::read_to_string(tokens.with_file_name("tokens.txt.souls")).unwrap_or_default();
    // Asks for a new Soul with `look`, approves it and polls its token: the answer to the ask, and the Soul.
    let pair = |n: u8, look: serde_json::Value| {
        let secret = to_hex(&[n; 32]);
        let ask = json!({"secret_hash": to_hex(&sha256(secret.as_bytes())), "device": "laptop", "label": "agent",
                         "new": true, "look": look});
        let (status, asked) = served(&addr, "/v1/pair/request", None, &ask);
        assert_eq!(status, 200, "{asked}");
        let soul = p
            .approve("acct_owner", asked["code"].as_str().unwrap(), now())
            .expect("approved");
        let Poll::Token { grant, .. } = p.poll(&secret, now() + INTERVAL + 1) else {
            panic!("a token for {n}")
        };
        assert_eq!(grant, soul);
        (asked, soul)
    };
    let params = r##"{"height":1.82,"hair":{"style":"bob","color":"#3a2a1a"},"top":{"style":"tee","color":"teal"}}"##;
    // as the params' text, and as an object
    let (asked, fern) = pair(1, json!(params));
    assert_eq!(asked["look"], "kept", "{asked}");
    assert!(
        souls_file().contains(&format!("look {fern} {}", to_hex(params.as_bytes()))),
        "{}",
        souls_file()
    );
    let (asked, moss) = pair(2, serde_json::from_str(params).unwrap());
    assert_eq!(asked["look"], "kept", "{asked}");
    assert!(
        souls_file().contains(&format!("look {moss} ")),
        "{}",
        souls_file()
    );
    // refused by name; the Soul is still paired, and has no look
    let long = json!({ "hair": "x".repeat(souls::LOOK_MOST) });
    for (n, look, why) in [
        (3, json!(["not", "an", "object"]), "look-malformed"),
        (4, json!("{not json"), "look-malformed"),
        (5, long, "look-too-long"),
    ] {
        let (asked, soul) = pair(n, look);
        assert_eq!(asked["look_refused"], why, "{asked}");
        assert!(asked.get("look").is_none(), "{asked}");
        assert!(
            !souls_file().contains(&format!("look {soul} ")),
            "{}",
            souls_file()
        );
    }
    // a request for a Soul already made carries none
    let secret = to_hex(&[6; 32]);
    let ask = json!({"secret_hash": to_hex(&sha256(secret.as_bytes())), "device": "laptop", "label": "agent",
                     "soul": fern, "look": params});
    let (status, asked) = served(&addr, "/v1/pair/request", None, &ask);
    assert_eq!(status, 200, "{asked}");
    assert_eq!(asked["look_refused"], "look-new-souls-only", "{asked}");
    // #7598: the owner's list carries each Soul's look, so the home can draw its portrait; one without a look has null
    let mine = p.mine("acct_owner").unwrap();
    let look_of = |g: &str| mine.iter().find(|m| m.soul == g).unwrap().look.clone();
    assert_eq!(look_of(&fern).as_deref(), Some(params));
    assert!(look_of(&moss).is_some());
    assert!(
        mine.iter().filter(|m| m.look.is_none()).count() >= 3,
        "the refused looks are not kept"
    );
    // a retired Soul's look leaves the file
    p.retire("acct_owner", &moss, now()).expect("retired");
    assert!(
        !souls_file().contains(&format!("look {moss} ")),
        "{}",
        souls_file()
    );
}

/// #9071: an account's grants are never deleted, so a view token that named every Soul it ever had grew with each one
/// paired and retired (the first day's test person pairs and retires two a run) until its sign-in frame passed the
/// gateway's largest message: the gateway closed the owner's box socket 1009 and the new Soul's card said World
/// unavailable. A retired Soul's grant leaves the token; the account's live Souls stay, and the token fits the frame.
#[test]
fn i9071_a_view_token_leaves_out_retired_souls_and_fits_the_gateways_frame() {
    use crate::accounts::serve::{App, now, run};
    use crate::accounts::start::TEST_ISSUER;
    use crate::accounts::view::ViewKey;
    use serde_json::json;
    use std::sync::Arc;
    let (pairing, _) = store();
    let accounts = crate::accounts::store::Store::open(std::path::Path::new(":memory:")).unwrap();
    let a = accounts.sign_in(TEST_ISSUER, "first", now()).unwrap();
    // More Souls paired and retired than a sign-in frame can name, then the new one, as the first day leaves them.
    let mut retired = Vec::new();
    for _ in 0..110 {
        let (_, grant) = pair_in(&pairing, &a.account, "eden");
        accounts.own(&a.account, &grant, None).unwrap();
        retired.push(grant);
        // as many held at once as an account may
        if retired.len() % 10 == 0 {
            pairing
                .retire_many(&a.account, &retired[retired.len() - 10..], T0)
                .expect("retired");
        }
    }
    let (_, live) = pair_in(&pairing, &a.account, "eden");
    accounts.own(&a.account, &live, None).unwrap();
    let app = Arc::new(App {
        store: accounts,
        verifier: None,
        test_sign_in: true,
        view_key: Some(ViewKey::new(&[1; 32])),
        origin: None,
        mailbox_key: None,
        pairing: Some(pairing),
        log: Mutex::new(Box::new(std::io::sink())),
        worlds: None,
    });
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    std::thread::spawn(move || run(listener, app));
    let (status, got) = served(
        &addr,
        "/v1/account/view-token",
        None,
        &json!({ "name": "first" }),
    );
    assert_eq!(status, 200, "{got}");
    let owned: Vec<&str> = got["owned"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["grant"].as_str().unwrap())
        .collect();
    assert_eq!(owned, [live.as_str()], "the live Soul alone");
    let token = got["token"].as_str().expect("a token");
    assert!(
        retired.iter().all(|g| !token.contains(g.as_str())),
        "no retired grant in the token"
    );
    // The page signs in with `{1: token}`, a few bytes of CBOR around it; the gateway's largest message is frame_bytes.
    let frame = token.len() + 8;
    assert!(
        frame < replica::intent_decode::LIMITS.frame_bytes as usize,
        "{frame} bytes"
    );
    // What it was before: every grant the account ever had, past the frame.
    let all = 111 * (live.len() + 1) + 8;
    assert!(
        all > replica::intent_decode::LIMITS.frame_bytes as usize,
        "the case is one the gateway refused"
    );
}

/// #9081: a page's view token holds its own world's grants, so an account of any size signs in. An account with 1,002
/// live grants spread over 25 worlds (40 Souls in each, a Soul whose world was never said, and its creator grant for
/// two worlds it made), and a retired Soul: the token each world's page asks for names that world's Souls, the Soul of
/// no known world, and the creator grant only where the account made the world; never a Soul of another world or a
/// retired one, and its sign-in fits the gateway's 4 KiB frame. Before, every page got all 1,002 (about 46 KB), and the
/// gateway closed the sign-in 1009. A request naming no world (an older page, a tool) still gets the whole account's.
#[test]
fn i9081_a_view_token_holds_its_worlds_grants_and_fits_the_frame_at_any_account_size() {
    use crate::accounts::serve::{App, now, run};
    use crate::accounts::start::TEST_ISSUER;
    use crate::accounts::view::{ViewKey, grant_text};
    use crate::directory::store::{Memory, Store as ObjectStore, When};
    use crate::worlds::{create::NameRecord, list::Worlds};
    use replica::encode::Name;
    use replica::ids::{Id, Scope};
    use serde_json::json;
    use std::collections::BTreeSet;
    use std::sync::Arc;
    const WORLDS: usize = 25;
    const SOULS_EACH: usize = 40;
    let world = |n: usize| format!("world-{n:02}");
    let (pairing, _) = store();
    let accounts = crate::accounts::store::Store::open(std::path::Path::new(":memory:")).unwrap();
    let a = accounts.sign_in(TEST_ISSUER, "first", now()).unwrap();
    // Each world's Souls, kept as an approval keeps a Soul's world (`note_world`).
    let mut theirs: Vec<BTreeSet<String>> = vec![BTreeSet::new(); WORLDS];
    {
        let db = pairing.db.lock().unwrap();
        let tx = db.unchecked_transaction().unwrap();
        for (n, souls) in theirs.iter_mut().enumerate() {
            for _ in 0..SOULS_EACH {
                let grant = grant_text("soul", Id::new(Scope(random::<16>()), 1).unwrap());
                tx.execute(
                    "INSERT INTO soul_profiles_v1(grant_text, world) VALUES (?1, ?2)",
                    params![grant, world(n)],
                )
                .unwrap();
                accounts.own(&a.account, &grant, None).unwrap();
                souls.insert(grant);
            }
        }
        tx.commit().unwrap();
    }
    // A Soul paired for world-00 and retired, as the first day leaves them; and one whose request named no world.
    let (_, retired) = pair_in(&pairing, &a.account, &world(0));
    accounts.own(&a.account, &retired, None).unwrap();
    pairing
        .retire_many(&a.account, std::slice::from_ref(&retired), T0)
        .expect("retired");
    let nowhere = grant_text("soul", Id::new(Scope(random::<16>()), 1).unwrap());
    accounts.own(&a.account, &nowhere, None).unwrap();
    // The account made world-00 and world-01; another creator the rest.
    let creator = grant_text("creator", a.principal);
    accounts.own(&a.account, &creator, None).unwrap();
    let bucket: &'static Memory = Box::leak(Box::default());
    let mut rows = Vec::new();
    for n in 0..WORLDS {
        let record = NameRecord {
            name: world(n),
            lineage: [n as u8; 16],
            zone: Id::new(Scope([n as u8; 16]), 1).unwrap(),
            creator: if n < 2 {
                a.principal
            } else {
                Id::new(Scope([0xee; 16]), 0).unwrap()
            },
            source: [8; 16],
        };
        bucket
            .put(
                &NameRecord::key(&record.name),
                &record.to_bytes().unwrap(),
                When::Absent,
            )
            .unwrap();
        rows.push(
            json!({"name": record.name, "lineage": to_hex(&record.lineage),
            "zone": crate::accounts::principal_text(record.zone),
            "creator": crate::accounts::principal_text(record.creator)}),
        );
    }
    bucket
        .put(
            crate::worlds::list::KEY,
            &serde_json::to_vec(&json!({ "worlds": rows })).unwrap(),
            When::Absent,
        )
        .unwrap();
    let objects: &'static (dyn ObjectStore + Send + Sync) = bucket;
    let live = WORLDS * SOULS_EACH + 2;
    assert!(live >= 1000, "{live} live grants");
    let app = Arc::new(App {
        store: accounts,
        verifier: None,
        test_sign_in: true,
        view_key: Some(ViewKey::new(&[1; 32])),
        origin: None,
        mailbox_key: None,
        pairing: Some(pairing),
        log: Mutex::new(Box::new(std::io::sink())),
        worlds: Some(Worlds::new(
            crate::directory::Directory::new(objects, Name::new("fixture").unwrap()),
            std::collections::BTreeMap::new(),
            Box::new(|_| Ok(())),
        )),
    });
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    std::thread::spawn(move || run(listener, app));
    let ask = |body: serde_json::Value| {
        let (status, got) = served(&addr, "/v1/account/view-token", None, &body);
        assert_eq!(status, 200, "{got}");
        let owned: BTreeSet<String> = got["owned"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o["grant"].as_str().unwrap().to_owned())
            .collect();
        let token = got["token"].as_str().expect("a token").to_owned();
        (owned, token)
    };
    // The page signs in with `{1: token}`: a CBOR map of one, its key, and a text of the token's length.
    let frame = |token: &str| {
        replica::encode::encode(&replica::encode::Value::Map(
            [(1, replica::encode::Value::Text(Name::new(token).unwrap()))].into(),
        ))
        .unwrap()
        .len()
    };
    let most = replica::intent_decode::LIMITS.frame_bytes as usize;
    for (n, souls) in theirs.iter().enumerate() {
        let (owned, token) = ask(json!({"name": "first", "world": world(n)}));
        let mut want = souls.clone();
        want.insert(nowhere.clone());
        if n < 2 {
            want.insert(creator.clone());
        }
        assert_eq!(owned, want, "{}: its own grants, every one", world(n));
        let named: BTreeSet<&str> = token
            .rsplit_once('.')
            .unwrap()
            .0
            .splitn(3, '.')
            .nth(2)
            .unwrap()
            .split('/')
            .collect();
        assert_eq!(
            named,
            want.iter().map(String::as_str).collect(),
            "{}: the token names them",
            world(n)
        );
        assert!(
            frame(&token) <= most,
            "{}: {} bytes",
            world(n),
            frame(&token)
        );
    }
    // An older page names no world: the whole account's live grants, past the frame, as every page's were before.
    let (owned, token) = ask(json!({"name": "first"}));
    assert_eq!(
        owned.len(),
        live,
        "every live grant, the retired one left out"
    );
    assert!(!owned.contains(&retired));
    assert!(frame(&token) > most, "the case is one the gateway refused");
    // A world that is not a world's name is refused by name.
    let (status, got) = served(
        &addr,
        "/v1/account/view-token",
        None,
        &json!({"name": "first", "world": "Not A World"}),
    );
    assert_eq!((status, got["refused"].as_str()), (400, Some("world")));
}

/// #9081 (its read): a resident the cutover brought over has its world only in the accounts store
/// (`imported_souls_v1`), no pairing row: its grant is in that world's view token, and no other world's.
#[test]
fn i9081_an_imported_resident_is_in_its_worlds_view_token_alone() {
    use crate::accounts::serve::{App, now, run};
    use crate::accounts::start::TEST_ISSUER;
    use crate::accounts::view::ViewKey;
    use serde_json::json;
    use std::sync::Arc;
    let (pairing, tokens) = store();
    let path = tokens.with_file_name("accounts.sqlite");
    let accounts = crate::accounts::store::Store::open(&path).unwrap();
    let a = accounts.sign_in(TEST_ISSUER, "first", now()).unwrap();
    let (resident, grant) = (
        format!("{}:0", "04".repeat(16)),
        format!("soul-{}-0", "04".repeat(16)),
    );
    accounts.own(&a.account, &grant, None).unwrap();
    let (_, paired) = pair_in(&pairing, &a.account, "world-b");
    accounts.own(&a.account, &paired, None).unwrap();
    // The store holds its file alone (`locking_mode = EXCLUSIVE`): the cutover's tables are written between two opens.
    drop(accounts);
    {
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute_batch("CREATE TABLE imported_souls_v1(world TEXT,old_soul TEXT,soul TEXT); CREATE TABLE souls_v1(soul TEXT,account_id TEXT,name TEXT,description TEXT);").unwrap();
        db.execute(
            "INSERT INTO imported_souls_v1 VALUES('world-a','s_old',?1)",
            params![resident],
        )
        .unwrap();
        db.execute(
            "INSERT INTO souls_v1 VALUES(?1,?2,'Resident','')",
            params![resident, a.account],
        )
        .unwrap();
    }
    let accounts = crate::accounts::store::Store::open(&path).unwrap();
    let app = Arc::new(App {
        store: accounts,
        verifier: None,
        test_sign_in: true,
        view_key: Some(ViewKey::new(&[1; 32])),
        origin: None,
        mailbox_key: None,
        pairing: Some(pairing),
        log: Mutex::new(Box::new(std::io::sink())),
        worlds: None,
    });
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    std::thread::spawn(move || run(listener, app));
    let owned = |world: &str| -> Vec<String> {
        let (status, got) = served(
            &addr,
            "/v1/account/view-token",
            None,
            &json!({"name": "first", "world": world}),
        );
        assert_eq!(status, 200, "{got}");
        got["owned"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o["grant"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(
        owned("world-a"),
        std::slice::from_ref(&grant),
        "the resident, in its world"
    );
    assert_eq!(
        owned("world-b"),
        std::slice::from_ref(&paired),
        "the paired Soul alone, in its world"
    );
}

/// #9081 (its read): an account may hold more Souls than one world's view token holds within the gateway's frame only
/// with `DIRECTORYD_SOULS_PER_ACCOUNT` raised; the directory then warns at its start, naming both numbers, and limits
/// nothing. The count is the token's own: that many Souls and a creator grant sign in within the frame, one more does not.
#[test]
fn i9081_a_soul_limit_past_one_worlds_token_is_warned_of_and_limits_nothing() {
    use crate::accounts::view::{ViewKey, grant_text, souls_in_a_frame};
    use replica::encode::{Name, Value, encode};
    use replica::ids::{Id, Scope};
    let frame = replica::intent_decode::LIMITS.frame_bytes as usize;
    let fits = souls_in_a_frame(frame);
    let key = ViewKey::new(&[1; 32]);
    let sign_in = |n: usize| {
        let mut grants: Vec<String> = (0..n)
            .map(|_| grant_text("soul", Id::new(Scope(random::<16>()), 0).unwrap()))
            .collect();
        grants.push(grant_text(
            "creator",
            Id::new(Scope(random::<16>()), 0).unwrap(),
        ));
        let token = key.mint(&grants, 1_900_000_000);
        encode(&Value::Map(
            [(1, Value::Text(Name::new(&token).unwrap()))].into(),
        ))
        .unwrap()
        .len()
    };
    assert!(
        sign_in(fits) <= frame,
        "{fits} Souls: {} bytes",
        sign_in(fits)
    );
    assert!(
        sign_in(fits + 1) > frame,
        "{} Souls: {} bytes",
        fits + 1,
        sign_in(fits + 1)
    );
    let (mut p, _) = store();
    assert_eq!(p.view_token_warning(), None, "the default, {}", p.soul_cap);
    p.soul_cap = fits + 1;
    let warned = p.view_token_warning().expect("a warning");
    assert!(
        warned.contains(&format!("is {}", fits + 1))
            && warned.contains(&format!("holds {fits} Souls")),
        "{warned}"
    );
}
