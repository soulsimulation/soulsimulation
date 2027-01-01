//! What became of an owner's messages, kept for a page that was away (#9885). The view sockets that watch a grant are
//! told that a message was read, noted on or closed as it happens ([`Gateway::tell_watchers`]); a page whose
//! connection was down then never heard of it. So the gateway keeps, in memory alone, the last state of each message:
//! when it was read, the agent's last note, and the close as the agent sent it. The owner's own words are not kept.
//!
//! A view socket is told them as it starts watching ([`Gateway::watch`]) and for a grant new to it at a renewal
//! ([`Gateway::rewatch`]), in the frames it would have been told then, `read` with how long ago (`"ago"`, seconds)
//! and `picked` with how long until the message ends (`"ends"`, seconds, under 0 once it has), if it was given one,
//! or that it waits again;
//! last, `{"kept": ["<id>", …]}` names the messages known here since they were put, so nothing about them was missed.
//! A message this gateway did not see put (it restarted since) is never named there.
//!
//! Who hears it is asked when it is told: the grants the socket's token holds then, and only while the grant's agent
//! still has a token here. What is kept for a grant whose agent has none (disconnected, retired) goes
//! ([`Gateway::tidy_mail`]).
//!
//! **Bounds.** A message is kept [`KEPT_FOR`] after the last thing that happened to it. A grant has at most
//! [`GRANT_MESSAGES`] messages and [`GRANT_BYTES`], the one longest unchanged going first; the whole gateway at most
//! [`GATEWAY_BYTES`], which is 512 grants each full to its own bound. A message that would go over that is not kept,
//! and its page is told nothing of it, as before.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;

use crate::mailbox::{WAITS, id_like};
use crate::token::Grant;
use crate::{Gateway, times};

/// How long a message is kept after it was put, read, noted on or closed, µs: a day. One left at night may be answered
/// hours later, with its page closed or reloaded since.
pub const KEPT_FOR: u64 = 86_400_000_000;
/// The most messages kept for one grant.
pub const GRANT_MESSAGES: usize = 16;
/// The most bytes kept for one grant. One message fits always: its close takes its note's place, and either is at most
/// what the gateway passes on (40,000 bytes).
pub const GRANT_BYTES: usize = 64 << 10;
/// The most bytes kept by one gateway.
pub const GATEWAY_BYTES: usize = 32 << 20;
/// What a message is counted as beside its texts: its record, its id and its share of its grant's.
const RECORD: usize = 256;

/// One message's last state.
struct Message {
    id: String,
    /// When the last thing happened to it, by the steady clock.
    at: u64,
    /// When it ends, by the steady clock: it was given to a client that does not know waiting.
    ends: Option<u64>,
    /// It had an end, and has none any more: a page that heard of the end is told so.
    lifted: bool,
    read: Option<u64>,
    note: Option<String>,
    close: Option<String>,
    /// Whether it was put through this gateway, so everything told about it was kept here.
    whole: bool,
}

impl Message {
    fn size(&self) -> usize {
        let text = |t: &Option<String>| t.as_ref().map_or(0, String::len);
        RECORD + text(&self.note) + text(&self.close)
    }
}

/// What a frame told to the watchers says of a message.
enum Told<'a> {
    /// Given, and it ends in so many seconds.
    Ends(u64),
    /// Given to a client that knows waiting: it has no end.
    Waits,
    Read,
    Note(&'a str),
    Close(&'a str),
}

/// The message a frame is about and what it says of it; none for any other frame.
fn told(frame: &str) -> Option<(&str, Told<'_>)> {
    let named = |first: &str| {
        let (id, rest) = frame.strip_prefix(first)?.split_once('"')?;
        id_like(id).then_some((id, rest))
    };
    if let Some((id, rest)) = named(r#"{"mail":{"id":""#) {
        if let Some(given) = rest.strip_prefix(r#","state":"picked","#) {
            let ends = given.strip_prefix(r#""ends":"#);
            let ends = ends.and_then(|s| s.strip_suffix("}}")?.parse().ok());
            return match ends {
                Some(s) => Some((id, Told::Ends(s))),
                None => given.starts_with(WAITS).then_some((id, Told::Waits)),
            };
        }
        return (rest == r#","state":"read"}}"#).then_some((id, Told::Read));
    }
    if let Some((id, _)) = named(r#"{"note":{"id":""#) {
        return Some((id, Told::Note(frame)));
    }
    named(r#"{"close":{"id":""#).map(|(id, _)| (id, Told::Close(frame)))
}

/// Whether a close frame has the agent's reply in it. Inside a JSON text a quote is escaped, so this is its key.
fn replies(close: &str) -> bool {
    close.contains(r#","reply":""#) && !close.contains(r#","reply":"""#)
}

/// Each grant's messages by its key, the one longest unchanged first, and the bytes of them all.
#[derive(Default)]
struct Kept {
    grants: BTreeMap<Vec<u8>, VecDeque<Message>>,
    bytes: usize,
}

impl Kept {
    /// Lets the messages of the grant `key` go that nothing happened to for [`KEPT_FOR`].
    fn expire(&mut self, key: &[u8], now: u64) {
        let Some(of) = self.grants.get_mut(key) else {
            return;
        };
        while of
            .front()
            .is_some_and(|m| now.saturating_sub(m.at) >= KEPT_FOR)
        {
            self.bytes -= of.pop_front().map_or(0, |m| m.size());
        }
        if of.is_empty() {
            self.grants.remove(key);
        }
    }

    /// Something happened to message `id` of the grant `key`: `change` notes it, and the message is the newest again.
    fn change(&mut self, key: &[u8], id: &str, now: u64, change: impl FnOnce(&mut Message)) {
        self.expire(key, now);
        let of = self.grants.entry(key.to_vec()).or_default();
        let mut m = match of.iter().position(|m| m.id == id) {
            Some(k) => {
                let m = of.remove(k).expect("just found");
                self.bytes -= m.size();
                m
            }
            None => Message {
                id: id.to_owned(),
                at: now,
                ends: None,
                lifted: false,
                read: None,
                note: None,
                close: None,
                whole: false,
            },
        };
        change(&mut m);
        m.at = now;
        let size = m.size();
        let mut mine: usize = of.iter().map(Message::size).sum();
        while of.len() >= GRANT_MESSAGES || mine + size > GRANT_BYTES {
            let Some(old) = of.pop_front() else { break };
            mine -= old.size();
            self.bytes -= old.size();
        }
        // Over a bound it is not kept at all: a state that is no longer its last would mislead its page.
        if size <= GRANT_BYTES && self.bytes + size <= GATEWAY_BYTES {
            self.bytes += size;
            of.push_back(m);
        }
        if of.is_empty() {
            self.grants.remove(key);
        }
    }
}

/// The gateway's kept messages.
#[derive(Default)]
pub struct KeptMail(Mutex<Kept>);

impl KeptMail {
    fn held(&self) -> std::sync::MutexGuard<'_, Kept> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The directory took message `id` for the grant `key`, put through this gateway. What the agent did with it may
    /// have been told already: the open messages are read all the while.
    pub fn put(&self, key: &[u8], id: &str, now: u64) {
        if id_like(id) {
            self.held().change(key, id, now, |m| m.whole = true);
        }
    }

    /// A frame told to the view sockets that watch the grant `key`: kept, if it says what became of a message.
    pub fn told(&self, key: &[u8], frame: &str, now: u64) {
        let Some((id, said)) = told(frame) else {
            // A close that does not name its id first is taken by the directory too, and tells no message here: one of
            // the grant's was closed, and none can be called wholly known any more.
            if frame.starts_with(r#"{"close""#) {
                let mut kept = self.held();
                for m in kept.grants.get_mut(key).into_iter().flatten() {
                    m.whole = false;
                }
            }
            return;
        };
        let mut kept = self.held();
        if matches!(said, Told::Waits) {
            // the message as it was, only without an end
            let of = kept.grants.get_mut(key).into_iter().flatten();
            for m in of.filter(|m| m.id == id) {
                m.lifted |= m.ends.take().is_some();
            }
            return;
        }
        kept.change(key, id, now, |m| match said {
            Told::Ends(s) => {
                m.ends = Some(now + s * 1_000_000);
                m.lifted = false;
            }
            Told::Waits => {}
            Told::Read => m.read = m.read.or(Some(now)),
            // a note that comes after the close tells nothing any more
            Told::Note(note) if m.close.is_none() => m.note = Some(note.to_owned()),
            Told::Note(_) => {}
            // #10276: a repeat of a close without its reply does not take the place of the one that has it
            Told::Close(close) if replies(close) || !m.close.as_deref().is_some_and(replies) => {
                m.note = None;
                m.close = Some(close.to_owned());
            }
            Told::Close(_) => {}
        });
    }

    /// The frames that tell a view socket what became of the grant `key`'s messages.
    pub fn frames(&self, key: &[u8], now: u64) -> Vec<String> {
        let mut kept = self.held();
        kept.expire(key, now);
        let Some(of) = kept.grants.get(key) else {
            return Vec::new();
        };
        let mut frames = Vec::new();
        for m in of {
            if let Some(ends) = m.ends.filter(|_| m.close.is_none()) {
                let left = (ends as i64 - now as i64) / 1_000_000;
                frames.push(format!(
                    r#"{{"mail":{{"id":"{}","state":"picked","ends":{left}}}}}"#,
                    m.id
                ));
            }
            if m.lifted && m.close.is_none() {
                frames.push(format!(
                    r#"{{"mail":{{"id":"{}","state":"picked",{WAITS}}}}}"#,
                    m.id
                ));
            }
            if let Some(read) = m.read {
                let ago = now.saturating_sub(read) / 1_000_000;
                frames.push(format!(
                    r#"{{"mail":{{"id":"{}","state":"read","ago":{ago}}}}}"#,
                    m.id
                ));
            }
            frames.extend(m.note.iter().chain(&m.close).cloned());
        }
        let whole: Vec<String> = of
            .iter()
            .filter(|m| m.whole)
            .map(|m| format!("\"{}\"", m.id))
            .collect();
        if !whole.is_empty() {
            frames.push(format!(r#"{{"kept":[{}]}}"#, whole.join(",")));
        }
        frames
    }

    /// Lets go of every grant's messages that `stays` does not name, and of those past their time.
    pub fn tidy(&self, stays: impl Fn(&[u8]) -> bool, now: u64) {
        let mut kept = self.held();
        let keys: Vec<Vec<u8>> = kept.grants.keys().cloned().collect();
        for key in keys {
            if stays(&key) {
                kept.expire(&key, now);
            } else if let Some(of) = kept.grants.remove(&key) {
                kept.bytes -= of.iter().map(Message::size).sum::<usize>();
            }
        }
    }

    /// The grants, messages and bytes kept.
    pub fn size(&self) -> (usize, usize, usize) {
        let kept = self.held();
        let messages = kept.grants.values().map(VecDeque::len).sum();
        (kept.grants.len(), messages, kept.bytes)
    }
}

impl Gateway {
    /// What a view socket whose token holds `grant` is told of its messages now, each with the grant's key: nothing
    /// for a grant whose agent has no token here.
    pub(crate) fn kept_for(&self, grant: Grant) -> Vec<(Vec<u8>, String)> {
        let tokens = self.tokens.read().unwrap_or_else(|e| e.into_inner());
        if !tokens.has_agent(grant) {
            return Vec::new();
        }
        let key = grant.key();
        let frames = self.kept_mail.frames(&key, times::stamp());
        frames.into_iter().map(|f| (key.clone(), f)).collect()
    }

    /// Lets go of what is kept for a grant whose agent has no token any more, and of what is past its time. Asked each
    /// time the tokens file is looked at.
    pub fn tidy_mail(&self) {
        if self.kept_mail.size().0 == 0 {
            return;
        }
        let agents = {
            let tokens = self.tokens.read().unwrap_or_else(|e| e.into_inner());
            tokens.agents()
        };
        self.kept_mail
            .tidy(|key| agents.contains(key), times::stamp());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &[u8] = b"a soul";
    const SECOND: u64 = 1_000_000;

    fn read(id: &str) -> String {
        format!(r#"{{"mail":{{"id":"{id}","state":"read"}}}}"#)
    }
    fn note(id: &str, words: &str) -> String {
        format!(r#"{{"note":{{"id":"{id}","reply":"{words}"}}}}"#)
    }
    fn close(id: &str, words: &str) -> String {
        format!(r#"{{"close":{{"id":"{id}","state":"done","outcome":"done","reply":"{words}"}}}}"#)
    }

    #[test]
    fn a_page_that_was_away_is_told_when_a_message_ends_until_it_waits_again() {
        let k = KeptMail::default();
        let picked = |rest: &str| format!(r#"{{"mail":{{"id":"m_1","state":"picked",{rest}}}}}"#);
        k.told(KEY, &picked(WAITS), SECOND);
        assert!(k.frames(KEY, SECOND).is_empty(), "nothing to keep");
        k.told(KEY, &picked(r#""ends":900"#), SECOND);
        for (now, left) in [(101, 800), (961, -60)] {
            let told = k.frames(KEY, now * SECOND);
            assert_eq!(told, [picked(&format!(r#""ends":{left}"#))]);
        }
        k.told(KEY, &picked(WAITS), 2 * SECOND);
        let told = k.frames(KEY, 3 * SECOND);
        assert_eq!(
            told,
            [picked(WAITS)],
            "a page that heard of the end is told that it has none now"
        );
    }

    #[test]
    fn a_page_that_was_away_is_told_the_read_the_last_note_and_the_close() {
        let k = KeptMail::default();
        k.put(KEY, "m_1", 0);
        assert_eq!(k.frames(KEY, SECOND), [r#"{"kept":["m_1"]}"#], "unread");
        k.told(KEY, r#"{"mail":{"id":"m_1","state":"picked"}}"#, 2 * SECOND);
        k.told(
            KEY,
            r#"{"doing":{"seq":1,"verb":"walk","phase":"sent"}}"#,
            2 * SECOND,
        );
        assert_eq!(k.frames(KEY, 2 * SECOND), [r#"{"kept":["m_1"]}"#]);
        k.told(KEY, &read("m_1"), 3 * SECOND);
        k.told(KEY, &note("m_1", "one"), 4 * SECOND);
        k.told(KEY, &note("m_1", "two"), 5 * SECOND);
        k.told(KEY, &read("m_1"), 6 * SECOND);
        let seen = r#"{"mail":{"id":"m_1","state":"read","ago":7}}"#.to_owned();
        let whole = r#"{"kept":["m_1"]}"#.to_owned();
        assert_eq!(
            k.frames(KEY, 10 * SECOND),
            [seen.clone(), note("m_1", "two"), whole.clone()],
            "read when it was first read; the last note alone"
        );
        k.told(KEY, &close("m_1", "here"), 8 * SECOND);
        k.told(KEY, &note("m_1", "late"), 9 * SECOND);
        assert_eq!(
            k.frames(KEY, 10 * SECOND),
            [seen, close("m_1", "here"), whole]
        );
        assert!(k.frames(b"another", 10 * SECOND).is_empty());
    }

    #[test]
    fn a10276_a_close_without_a_reply_never_takes_the_place_of_one_that_has_it() {
        let k = KeptMail::default();
        let plain = r#"{"close":{"id":"m_1","state":"done","outcome":"done"}}"#;
        k.told(KEY, plain, 0);
        assert_eq!(k.frames(KEY, 0), [plain]);
        for (said, kept) in [
            (close("m_1", "here"), close("m_1", "here")),
            (plain.to_owned(), close("m_1", "here")),
            (close("m_1", ""), close("m_1", "here")),
            (close("m_1", "there"), close("m_1", "there")),
        ] {
            k.told(KEY, &said, SECOND);
            assert_eq!(k.frames(KEY, SECOND), [kept], "after {said}");
        }
    }

    #[test]
    fn a_message_this_gateway_did_not_see_put_is_never_named_as_wholly_known() {
        let k = KeptMail::default();
        k.told(KEY, &note("m_9", "still at it"), 0);
        assert_eq!(k.frames(KEY, 0), [note("m_9", "still at it")]);
        // read before the put's answer came: nothing about it was missed
        k.told(KEY, &read("m_1"), 0);
        k.put(KEY, "m_1", 0);
        let frames = k.frames(KEY, 0);
        assert_eq!(frames.last().unwrap(), r#"{"kept":["m_1"]}"#);
        assert!(frames.contains(&r#"{"mail":{"id":"m_1","state":"read","ago":0}}"#.to_owned()));
    }

    #[test]
    fn after_a_close_whose_id_is_not_read_no_message_of_the_grant_is_called_wholly_known() {
        let k = KeptMail::default();
        k.put(KEY, "m_1", 0);
        k.put(b"another", "m_2", 0);
        k.told(KEY, &read("m_1"), 0);
        k.told(KEY, r#"{"close":{"state":"done","id":"m_1"}}"#, 0);
        let seen = r#"{"mail":{"id":"m_1","state":"read","ago":0}}"#;
        assert_eq!(k.frames(KEY, 0), [seen], "no word that nothing was missed");
        assert_eq!(k.frames(b"another", 0), [r#"{"kept":["m_2"]}"#]);
        k.put(KEY, "m_3", 0);
        assert_eq!(
            k.frames(KEY, 0),
            [seen, r#"{"kept":["m_3"]}"#],
            "a later one is"
        );
    }

    #[test]
    fn a_message_goes_a_day_after_the_last_thing_that_happened_to_it() {
        let k = KeptMail::default();
        k.put(KEY, "m_1", 0);
        k.put(KEY, "m_2", 0);
        k.told(KEY, &close("m_1", "here"), 60 * SECOND);
        assert_eq!(
            k.frames(KEY, KEPT_FOR),
            [close("m_1", "here"), r#"{"kept":["m_1"]}"#.to_owned()],
            "m_2 is gone, the answer of the first minute is still here"
        );
        k.tidy(|_| true, KEPT_FOR + 60 * SECOND);
        assert_eq!(k.size(), (0, 0, 0));
    }

    #[test]
    fn a_grant_and_the_gateway_keep_no_more_than_their_bounds() {
        let k = KeptMail::default();
        for n in 0..GRANT_MESSAGES + 3 {
            k.put(KEY, &format!("m_{n}"), 0);
        }
        assert_eq!(k.size().1, GRANT_MESSAGES);
        assert!(
            !k.frames(KEY, 0).last().unwrap().contains("\"m_2\""),
            "the oldest went"
        );
        // the longest close the gateway passes on is kept, and two of them never
        let long = "x".repeat(39_900);
        k.told(KEY, &note("m_18", &long), 0);
        k.told(KEY, &close("m_18", &long), 0);
        k.told(KEY, &close("m_17", &long), 0);
        let (_, messages, bytes) = k.size();
        assert!(messages >= 1 && bytes <= GRANT_BYTES, "{bytes}");
        assert!(k.frames(KEY, 0).contains(&close("m_17", &long)));
        // every grant full, and more of them than the gateway holds
        for g in 0..2_000u32 {
            for n in 0..2 {
                k.told(&g.to_be_bytes(), &close(&format!("m_{n}"), &long), 0);
            }
        }
        let (grants, _, bytes) = k.size();
        assert!(bytes <= GATEWAY_BYTES, "{bytes}");
        assert!(bytes > GATEWAY_BYTES - GRANT_BYTES && grants > 500);
        // one that would go over is not kept, and what is there stays
        k.put(b"late", "m_1", 0);
        k.told(b"late", &close("m_1", &long), 0);
        assert!(k.frames(b"late", 0).is_empty());
        assert!(k.size().2 <= GATEWAY_BYTES);
        k.tidy(|_| false, 0);
        assert_eq!(k.size(), (0, 0, 0), "nothing counted that is not kept");
    }
}
