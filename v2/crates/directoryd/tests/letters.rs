//! A creator's list of its Souls' letters (prayers), as the gateway asks for it over HTTP (#9895): the newest first,
//! how many wait, reading on, a letter put aside, the answered ones, and a list that is fair to every Soul.

use directoryd::accounts::serve::{App, key_digest, run};
use directoryd::accounts::store::Store;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

const T0: u64 = 1_800_000_000;
const PAGE: usize = 100;

fn soul(n: u64) -> String {
    format!("soul-{n:032x}-0")
}

fn creator() -> String {
    format!("creator-{}-1", "4d".repeat(16))
}

/// A directory over a store that already holds `letters`: (the Soul's number, its words, when).
struct Directory(String);

impl Directory {
    fn new(name: &str, letters: &[(u64, String, u64)]) -> (Directory, Vec<String>) {
        let dir =
            std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("letters-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let store = Store::open(&dir.join("accounts.sqlite")).unwrap();
        let ids = letters
            .iter()
            .map(|(n, text, at)| {
                store
                    .pray(&soul(*n), text, *at, Some(&creator()))
                    .unwrap()
                    .unwrap()
            })
            .collect();
        let app = App {
            store,
            verifier: None,
            test_sign_in: false,
            view_key: None,
            origin: None,
            mailbox_key: Some(key_digest("gateway-key")),
            pairing: None,
            log: Mutex::new(Box::new(std::io::sink())),
            worlds: None,
        };
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap().to_string();
        std::thread::spawn(move || run(listener, Arc::new(app)));
        (Directory(addr), ids)
    }

    /// One frame from `grant`'s socket, as its gateway passes it on; the reply.
    fn ask(&self, grant: &str, kind: &str, body: Value) -> Value {
        let body = json!({ kind: body }).to_string();
        let mut s = TcpStream::connect(&self.0).unwrap();
        write!(
            s,
            "POST /v1/mailbox/{kind} HTTP/1.1\r\nhost: x\r\nauthorization: Bearer gateway-key\r\n\
             souls-soul: {grant}\r\nsouls-creator: {}\r\ncontent-length: {}\r\n\r\n{body}",
            creator(),
            body.len()
        )
        .unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        let (head, body) = out.split_once("\r\n\r\n").unwrap();
        assert_eq!(&head[9..12], "200");
        serde_json::from_str::<Value>(body).unwrap()["reply"].clone()
    }

    fn list(&self, body: Value) -> Value {
        self.ask(&creator(), "prayers", body)
    }

    /// Every letter `body` lists, read on by `more` to the end, a page at a time.
    fn pages(&self, mut body: Value, more: &str) -> Vec<Vec<String>> {
        let mut out = Vec::new();
        loop {
            let r = self.list(body.clone());
            assert_eq!(r["ok"], true, "{r}");
            out.push(ids(&r));
            match r[more].as_str() {
                Some(place) => body["after"] = json!(place),
                None => return out,
            }
            assert!(out.len() < 20, "the list has an end");
        }
    }
}

fn ids(r: &Value) -> Vec<String> {
    let id = |p: &Value| p["id"].as_str().unwrap().to_string();
    r["prayers"].as_array().unwrap().iter().map(id).collect()
}

/// `n` letters, each from a Soul of its own, a second apart.
fn one_each(n: u64) -> Vec<(u64, String, u64)> {
    (0..n).map(|i| (i, format!("letter {i}"), T0 + i)).collect()
}

#[test]
fn i9895_after_a_hundred_waiting_letters_the_newest_is_first_and_the_rest_is_read_on() {
    let (d, sent) = Directory::new("newest", &one_each(101));
    let first = d.list(json!({"n": 7}));
    assert_eq!(first["n"], 7);
    assert_eq!(ids(&first)[0], sent[100], "the newest letter is first");
    assert_eq!(ids(&first).len(), PAGE);
    assert_eq!(first["waiting"], 101, "how many wait in all");
    let pages = d.pages(json!({}), "more");
    assert_eq!(pages.len(), 2);
    let newest_first: Vec<String> = sent.iter().rev().cloned().collect();
    assert_eq!(pages.concat(), newest_first, "each letter once, in order");
    let bad = d.list(json!({"after": "somewhere"}));
    assert_eq!(
        (&bad["ok"], &bad["refused"]),
        (&json!(false), &json!("prayer.no-such-place"))
    );
}

#[test]
fn i9895_a_list_that_is_fair_to_every_soul() {
    let mut letters: Vec<_> = (0..5).map(|n| (n, format!("from {n}"), T0 + n)).collect();
    letters.extend((0..250).map(|i| (9, format!("more {i}"), T0 + 100 + i)));
    let (d, sent) = Directory::new("fair", &letters);
    let first = ids(&d.list(json!({})));
    for (n, id) in sent[..5].iter().enumerate() {
        assert!(first[..8].contains(id), "Soul {n}'s letter is near the top");
    }
    assert_eq!(first[0], sent[254], "the newest of all is still first");
    let all = d.pages(json!({}), "more").concat();
    assert_eq!(all.len(), sent.len());
    assert_eq!(
        all.into_iter().collect::<BTreeSet<_>>(),
        sent.into_iter().collect(),
        "every letter is read in the end"
    );
}

#[test]
fn i9895_reading_on_misses_no_letter_while_others_are_answered_put_aside_and_sent() {
    // ten Souls with 25 letters each
    let letters: Vec<_> = (0..250)
        .map(|i| (i % 10, format!("letter {i}"), T0 + i))
        .collect();
    let (d, sent) = Directory::new("steady", &letters);
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let (mut body, mut turn) = (json!({}), 0);
    loop {
        let r = d.list(body.clone());
        let page = ids(&r);
        seen.extend(page.iter().cloned());
        // between two pages, letters of the page just read are answered and put aside, and new ones come
        for id in &page[..page.len().min(20)] {
            assert_eq!(
                d.ask(&creator(), "answer", json!({"id": id, "text": "yes"}))["ok"],
                true
            );
        }
        for id in page.iter().skip(20).take(20) {
            assert_eq!(
                d.ask(&creator(), "answer", json!({"id": id, "aside": true}))["ok"],
                true
            );
        }
        for n in 0..10 {
            assert_eq!(
                d.ask(&soul(n), "pray", json!({"text": format!("new {turn}")}))["ok"],
                true
            );
        }
        turn += 1;
        match r["more"].as_str() {
            Some(place) => body = json!({"after": place}),
            None => break,
        }
        assert!(turn < 20, "the list has an end");
    }
    for id in &sent {
        assert!(seen.contains(id), "{id} was never listed");
    }
}

#[test]
fn i9895_a_letter_is_put_aside_without_an_answer_and_its_soul_is_told_nothing_false() {
    let (d, sent) = Directory::new("aside", &one_each(3));
    let id = &sent[1];
    let r = d.ask(
        &creator(),
        "answer",
        json!({"n": 3, "id": id, "aside": true}),
    );
    assert_eq!((&r["ok"], &r["n"]), (&json!(true), &json!(3)), "{r}");
    assert_eq!(r["prayer"]["state"], "set-aside");
    assert_eq!(r["prayer"]["answer"], Value::Null);
    let waiting = d.list(json!({}));
    assert_eq!(ids(&waiting), [sent[2].as_str(), sent[0].as_str()]);
    assert_eq!(waiting["waiting"], 2);
    assert_eq!(waiting.get("handled"), None);
    // read back with `all`, after the waiting ones
    let all = d.list(json!({"all": true}));
    assert_eq!(ids(&all), [&sent[2], &sent[0], id].map(String::as_str));
    assert_eq!((&all["waiting"], &all["handled"]), (&json!(2), &json!(1)));
    // the Soul: nothing is given to its agent, and its own list says neither waiting nor answered
    let open = {
        let mut s = TcpStream::connect(&d.0).unwrap();
        write!(
            s,
            "GET /v1/mailbox/open HTTP/1.1\r\nhost: x\r\nauthorization: Bearer gateway-key\r\n\r\n"
        )
        .unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        out
    };
    assert!(!open.contains(id.as_str()), "{open}");
    let own = d.ask(&soul(1), "prayers", json!({}));
    assert_eq!(own["prayers"][0]["state"], "set-aside");
    assert_eq!(own["prayers"][0]["answered_at"], Value::Null);
    // again changes nothing; back among the waiting ones, in its place
    let again = d.ask(&creator(), "answer", json!({"id": id, "aside": true}));
    assert_eq!(again["prayer"]["state"], "set-aside");
    let back = d.ask(&creator(), "answer", json!({"id": id, "aside": false}));
    assert_eq!(back["prayer"]["state"], "waiting");
    assert_eq!(
        ids(&d.list(json!({}))),
        [&sent[2], id, &sent[0]].map(String::as_str)
    );
    // one put aside may still be answered, and is then answered; one answered is not put aside
    d.ask(&creator(), "answer", json!({"id": id, "aside": true}));
    let r = d.ask(&creator(), "answer", json!({"id": id, "text": "it will"}));
    assert_eq!(r["prayer"]["state"], "answered");
    let r = d.ask(&creator(), "answer", json!({"id": id, "aside": true}));
    assert_eq!(r["refused"], "prayer.answered");
    let all = d.list(json!({"all": true}));
    assert_eq!((&all["waiting"], &all["handled"]), (&json!(2), &json!(1)));
    // words beside `aside` are an answer, never lost
    let r = d.ask(
        &creator(),
        "answer",
        json!({"id": sent[0], "text": "yes", "aside": true}),
    );
    assert_eq!(r["prayer"]["answer"], "yes");
    // nobody else's to put aside
    let other = format!("creator-{}-1", "3c".repeat(16));
    let r = d.ask(&other, "answer", json!({"id": sent[2], "aside": true}));
    assert_eq!(r["refused"], "prayer.not-found");
}

#[test]
fn i9895_answered_letters_are_still_read_back_when_more_than_a_hundred_wait() {
    let (d, sent) = Directory::new("answered", &one_each(330));
    for id in &sent[..60] {
        d.ask(&creator(), "answer", json!({"id": id, "text": "yes"}));
    }
    let r = d.list(json!({"all": true}));
    let states = |r: &Value, s: &str| {
        let p = r["prayers"].as_array().unwrap();
        p.iter().filter(|p| p["state"] == s).count()
    };
    assert_eq!(ids(&r)[0], sent[329]);
    assert_eq!((states(&r, "waiting"), states(&r, "answered")), (50, 50));
    assert_eq!((&r["waiting"], &r["handled"]), (&json!(270), &json!(60)));
    // each of the two is read on to its own end
    let waiting = d.pages(json!({"all": true}), "more").concat();
    let handled = d.pages(json!({"all": true}), "more_handled").concat();
    let both: BTreeSet<_> = waiting.into_iter().chain(handled).collect();
    assert_eq!(both, sent.into_iter().collect());
}

#[test]
fn i9895_reading_on_in_the_answered_letters_needs_no_all_beside_the_place() {
    let (d, sent) = Directory::new("handled-on", &one_each(330));
    for id in &sent {
        d.ask(&creator(), "answer", json!({"id": id, "text": "yes"}));
    }
    let mut page = d.list(json!({"all": true}));
    let mut seen = ids(&page);
    while let Some(place) = page["more_handled"].as_str() {
        page = d.list(json!({"after": place}));
        assert_eq!(page["handled"], 330, "a page read on says how many, too");
        seen.extend(ids(&page));
    }
    assert_eq!(seen.len(), 330);
    let seen: BTreeSet<_> = seen.into_iter().collect();
    assert_eq!(seen, sent.into_iter().collect());
}
