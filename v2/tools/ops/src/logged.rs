//! `deploy logged <world>` (#9704): what a stopped world's log holds, as the log's own reader finds it, so that an
//! archive can say later whether it is still the same one. Prints one line of JSON: `from`, the byte reading starts at
//! (the log's cut, or the end of its header when it was never compacted); `end`, where its last whole record ends;
//! `whole`; and `sha256`, of the header and the bytes `from..end`. What follows the last whole record is a torn end, which the next start cuts off:
//! neither hashed nor counted. A log its reader refuses (`log-corrupt`, a header or a cut that does not check) has no
//! such end: `whole` is false, `why` is the reader's name for it, and `end` is the file's length.
//!
//! The log is read a piece at a time, so a long one takes no more memory than a short one: this runs inside the
//! archive's oneshot, whose memory is bounded (`sim::log::look` holds the whole log).

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use replica::encode::to_hex;
use replica::ids::Sha256;
use sim::log::{At, HEAD_LEN, HEADER_LEN, Header, MAX_RECORD, compact::read_cut, recover_from};

/// A piece holds the longest record there may be, so each piece but the last goes on by at least one whole record. One
/// that does not is read again, twice as long, until a record after the bad one is found (a damaged log) or the file
/// ends (a torn one), as a start judges it.
const PIECE: usize = MAX_RECORD + HEAD_LEN;

#[derive(Debug, PartialEq, Eq)]
pub struct Logged {
    pub from: u64,
    pub end: u64,
    pub sha256: String,
    pub refused: Option<&'static str>,
}

impl Logged {
    pub fn json(&self) -> String {
        let why = self
            .refused
            .map_or(String::new(), |w| format!(r#","why":"{w}""#));
        format!(
            r#"{{"from":{},"end":{},"whole":{},"sha256":"{}"{why}}}"#,
            self.from,
            self.end,
            self.refused.is_none(),
            self.sha256
        )
    }
}

pub fn logged(log: &Path) -> Result<Logged, String> {
    by_pieces(log, PIECE)
}

fn by_pieces(path: &Path, mut piece: usize) -> Result<Logged, String> {
    let io = |e: std::io::Error| format!("{}: {e}", path.display());
    let mut file = File::open(path).map_err(io)?;
    let length = file.metadata().map_err(io)?.len();
    let mut header = Vec::new();
    (&mut file)
        .take(HEADER_LEN as u64)
        .read_to_end(&mut header)
        .map_err(io)?;
    let first = <[u8; HEADER_LEN]>::try_from(&header[..])
        .ok()
        .map(|b| {
            (
                Header::new(u64::from_le_bytes(b[16..24].try_into().expect("8 bytes"))),
                b,
            )
        })
        .filter(|(h, b)| h.to_bytes() == *b)
        .map(|(h, _)| At {
            record: 0,
            offset: HEADER_LEN as u64,
            crc: h.salt,
        });
    let (at, mut refused) = match (first, read_cut(path)) {
        (_, Err(e)) if e.name == "log-io" => return Err(e.to_string()),
        (_, Err(e)) => (None, Some(e.name)),
        (None, _) => (None, Some("log-header-bad")),
        (Some(_), Ok(Some(cut))) => (Some(cut.at), None),
        (at, Ok(None)) => (at, None),
    };
    let from = at.map_or(0, |a| a.offset);
    let mut sha = Sha256::new();
    sha.update(&header);
    let mut place = at;
    // Where the bytes already taken end.
    let mut taken = from.max(header.len() as u64);
    let mut bytes = Vec::new();
    while let Some(at) = place {
        file.seek(SeekFrom::Start(at.offset)).map_err(io)?;
        bytes.clear();
        (&mut file)
            .take(piece as u64)
            .read_to_end(&mut bytes)
            .map_err(io)?;
        let last = at.offset + bytes.len() as u64 >= length;
        match recover_from(&header, &bytes, at) {
            Ok(Some(found)) => {
                let end = found.end as u64;
                sha.update(&bytes[..(end - at.offset) as usize]);
                taken = end;
                if last {
                    break;
                }
                if end == at.offset {
                    piece = piece.saturating_mul(2);
                }
                place = Some(At {
                    record: found.first + found.records.len() as u64,
                    offset: end,
                    crc: found.last_crc,
                });
            }
            // The first record does not follow the cut, or the record before it.
            Ok(None) => (place, refused) = (None, Some("log-corrupt")),
            Err(e) => (place, refused) = (None, Some(e.name)),
        }
    }
    if refused.is_some() {
        file.seek(SeekFrom::Start(taken)).map_err(io)?;
        loop {
            bytes.resize(1 << 20, 0);
            let n = file.read(&mut bytes).map_err(io)?;
            if n == 0 {
                break;
            }
            sha.update(&bytes[..n]);
            taken += n as u64;
        }
    }
    Ok(Logged {
        from,
        end: taken,
        sha256: to_hex(&sha.finish()),
        refused,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::log::compact::{Cut, cut_path};
    use sim::log::{FileStore, Log, encode_record};
    use std::path::PathBuf;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("logged-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        dir
    }

    /// A log of `n` records, its bytes, and the place each record ends at.
    fn log(n: u32) -> (Vec<u8>, Vec<At>) {
        let header = Header::new(1);
        let mut b = header.to_bytes().to_vec();
        let mut ends = vec![At {
            record: 0,
            offset: b.len() as u64,
            crc: header.salt,
        }];
        for k in 0..n {
            let prev = ends.last().expect("one").crc;
            let crc = encode_record(&mut b, header.salt, prev, &[k as u8 + 1; 40]).expect("fits");
            ends.push(At {
                record: u64::from(k) + 1,
                offset: b.len() as u64,
                crc,
            });
        }
        (b, ends)
    }

    fn of(dir: &Path, bytes: &[u8]) -> Logged {
        let path = dir.join("log");
        std::fs::write(&path, bytes).expect("written");
        let (a, b) = (
            logged(&path).expect("read"),
            by_pieces(&path, 90).expect("read"),
        );
        assert_eq!(a, b, "the pieces' size changes nothing");
        a
    }

    #[test]
    fn a_torn_end_is_not_counted_and_is_what_a_start_cuts_off() {
        let dir = folder("torn");
        let (whole, ends) = log(9);
        let was = of(&dir, &whole);
        assert_eq!(
            (was.from, was.end, was.refused),
            (HEADER_LEN as u64, whole.len() as u64, None)
        );
        for cut in [1, 11, 12, 30] {
            let mut torn = whole.clone();
            let mut next = Vec::new();
            // The next record as the log would have written it: only its end is missing.
            encode_record(&mut next, ends[0].crc, ends[9].crc, &[9; 40]).expect("fits");
            torn.extend(&next[..cut]);
            assert_eq!(
                of(&dir, &torn),
                was,
                "{cut} bytes of a record that was being written"
            );
        }
        // The next start cuts it, and the log reads the same.
        let (opened, _) =
            Log::open(FileStore::open(&dir.join("log")).expect("opens"), 1).expect("whole");
        drop(opened.close());
        assert_eq!(logged(&dir.join("log")).expect("read"), was);
        let mut other = whole.clone();
        other[60] ^= 1;
        assert_ne!(of(&dir, &other).sha256, was.sha256);
        std::fs::remove_dir_all(dir).expect("removed");
    }

    #[test]
    fn a_compacted_log_is_read_from_its_cut() {
        let dir = folder("cut");
        let (mut b, ends) = log(9);
        let at = ends[4];
        // As compaction leaves it: the header, nothing where the cut-away records were, the offsets after it unchanged.
        b[HEADER_LEN..at.offset as usize].fill(0);
        let file = |c: Cut| {
            // `Cut::to_bytes`, whose layout `compact::tests` hold.
            let mut f = Vec::new();
            f.extend(c.at.record.to_le_bytes());
            f.extend(c.at.offset.to_le_bytes());
            f.extend(c.at.crc.to_le_bytes());
            f.extend(c.note.to_le_bytes());
            f.extend(sim::log::crc32c(0, &f).to_le_bytes());
            f
        };
        let cut = cut_path(&dir.join("log"));
        std::fs::write(&cut, file(Cut { at, note: 0 })).expect("written");
        let was = of(&dir, &b);
        assert_eq!(
            (was.from, was.end, was.refused),
            (at.offset, b.len() as u64, None)
        );
        // A cut that belongs to another log, and one that does not check: nothing is taken for whole.
        std::fs::write(
            &cut,
            file(Cut {
                at: At { crc: 1, ..at },
                note: 0,
            }),
        )
        .expect("written");
        assert_eq!(of(&dir, &b).refused, Some("log-corrupt"));
        std::fs::write(&cut, b"no cut").expect("written");
        assert_eq!(of(&dir, &b).refused, Some("log-cut-bad"));
        std::fs::remove_dir_all(dir).expect("removed");
    }

    #[test]
    fn a_damaged_record_with_whole_ones_after_it_is_hashed_to_the_files_end() {
        let dir = folder("bad");
        let (whole, ends) = log(9);
        let mut b = whole.clone();
        b[ends[3].offset as usize + 20] ^= 1;
        let was = of(&dir, &b);
        assert_eq!(
            (was.end, was.refused),
            (b.len() as u64, Some("log-corrupt"))
        );
        assert!(
            was.json().contains(r#""whole":false,"#)
                && was.json().contains(r#""why":"log-corrupt""#)
        );
        b[2] ^= 1;
        let was = of(&dir, &b);
        assert_eq!(
            (was.from, was.end, was.refused),
            (0, b.len() as u64, Some("log-header-bad"))
        );
        std::fs::remove_dir_all(dir).expect("removed");
    }
}
