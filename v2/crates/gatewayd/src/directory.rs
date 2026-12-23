//! An answer of the directory, read from its connection (#9787).
//!
//! The directory answers some requests without reading them (`403 not-a-listed-machine`, `503 busy`) and closes, so the
//! connection ends in a reset after the whole answer. An answer is taken as soon as it is whole by its
//! `content-length`; how the connection ends then says nothing about it. One cut short is no answer.

use tokio::io::{AsyncRead, AsyncReadExt};

/// The status and body of the answer on `s`, at most `most` bytes with its head; one longer is cut there, as it was.
/// `None`: the connection ended before the answer was whole, or it is not an answer.
pub async fn answer(mut s: impl AsyncRead + Unpin, most: usize) -> Option<(u16, String)> {
    let mut out = Vec::new();
    // Where the body starts, and how long its head says it is.
    let mut head: Option<(usize, Option<usize>)> = None;
    loop {
        if head.is_none()
            && let Some(at) = out.windows(4).position(|w| w == b"\r\n\r\n")
        {
            head = Some((at + 4, length(std::str::from_utf8(&out[..at]).ok()?)));
        }
        if let Some((from, Some(n))) = head
            && out.len() - from >= n
        {
            out.truncate(from + n);
            break;
        }
        if out.len() >= most {
            out.truncate(most);
            break;
        }
        match s.read_buf(&mut out).await {
            Ok(0) if matches!(head, Some((_, None))) => break,
            Ok(0) | Err(_) => return None,
            Ok(_) => {}
        }
    }
    let (from, _) = head?;
    let status = std::str::from_utf8(&out[..from])
        .ok()?
        .strip_prefix("HTTP/1.1 ")?
        .get(..3)?
        .parse()
        .ok()?;
    Some((status, String::from_utf8(out.split_off(from)).ok()?))
}

/// The `content-length` of a head.
fn length(head: &str) -> Option<usize> {
    head.lines()
        .filter_map(|l| l.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.trim().parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;
    use std::pin::Pin;
    use std::task::{Context, Poll};
    use tokio::io::ReadBuf;

    /// A connection that gives `parts` one at a time, then ends: in a reset, or cleanly.
    struct Ends(Vec<&'static str>, bool);
    impl AsyncRead for Ends {
        fn poll_read(
            mut self: Pin<&mut Self>,
            _: &mut Context<'_>,
            b: &mut ReadBuf<'_>,
        ) -> Poll<io::Result<()>> {
            if !self.0.is_empty() {
                b.put_slice(self.0.remove(0).as_bytes());
            } else if self.1 {
                return Poll::Ready(Err(io::ErrorKind::ConnectionReset.into()));
            }
            Poll::Ready(Ok(()))
        }
    }

    #[tokio::test]
    async fn i9787_a_whole_answer_is_kept_however_the_connection_ends() {
        let whole = || {
            vec![
                "HTTP/1.1 403 Forbidden\r\nContent-Le",
                "ngth: 7\r\n\r",
                "\n{\"a\"",
                ":1}",
            ]
        };
        let cut = || {
            let mut p = whole();
            p.pop();
            p
        };
        for reset in [true, false] {
            let got = answer(Ends(whole(), reset), 1000).await;
            assert_eq!(got, Some((403, "{\"a\":1}".into())), "reset {reset}");
            assert_eq!(answer(Ends(cut(), reset), 1000).await, None, "cut short");
            let head = vec!["HTTP/1.1 200 OK\r\ncontent-length: 7\r\n"];
            assert_eq!(answer(Ends(head, reset), 1000).await, None, "no body yet");
            assert_eq!(answer(Ends(vec![], reset), 1000).await, None, "nothing");
        }
        // With no length its end is the connection's own: a reset may have cut it.
        let open = || vec!["HTTP/1.1 200 OK\r\n\r\n", "all"];
        assert_eq!(
            answer(Ends(open(), false), 1000).await,
            Some((200, "all".into()))
        );
        assert_eq!(answer(Ends(open(), true), 1000).await, None);
        // Over the most it is cut there.
        let long = vec![
            "HTTP/1.1 200 OK\r\ncontent-length: 90\r\n\r\n",
            "0123456789",
        ];
        assert_eq!(
            answer(Ends(long, true), 45).await,
            Some((200, "01234".into()))
        );
    }
}
