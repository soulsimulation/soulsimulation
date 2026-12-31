//! The log as another reader is handed it, record by record.

use super::*;

/// What a reader that follows the log is handed in memory and what is left for it in the log, shared by the hander
/// and the reader: [`Off`] with the archiver and with the shipper, the `synced` thread and the public stream.
pub(super) struct Handover {
    pub(super) window: u64,
    /// Where its counts are said (`health.json`).
    pub(super) gauge: &'static measures::Backlog,
    pub(super) state: std::sync::Mutex<Handing>,
}

#[derive(Default)]
pub(super) struct Handing {
    /// Records in the channel, and their bytes: counted before each send, under the lock, so never off by a race.
    pub(super) queued: u64,
    pub(super) queued_bytes: u64,
    /// While records are not sent: the first record left in the log, and the reader's number for it.
    pub(super) left: Option<(u64, u64)>,
    /// The record after the last one handed or left, and the archive's number after it.
    pub(super) end: u64,
    pub(super) next: u64,
    /// #6893: the world time every record before which has been handed (or left), when the hander knows it.
    pub(super) to: Option<replica::time::Micros>,
}

impl Handover {
    /// The archiver's.
    pub(super) fn new(window: u64) -> Arc<Handover> {
        Handover::gauged(window, &measures::ARCHIVE_QUEUE)
    }

    /// One whose counts are said by `gauge`.
    pub(super) fn gauged(window: u64, gauge: &'static measures::Backlog) -> Arc<Handover> {
        Arc::new(Handover {
            window,
            gauge,
            state: std::sync::Mutex::default(),
        })
    }

    pub(super) fn lock(&self) -> std::sync::MutexGuard<'_, Handing> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(super) fn gauge(&self, h: &Handing) {
        let in_log = h.left.map_or(0, |(from, _)| h.end.saturating_sub(from));
        self.gauge.set(h.queued, h.queued_bytes, in_log);
    }

    /// Record `record`, the reader's `number` for it: sent on `tx`, unless the channel holds the window already or
    /// records are left in the log, when it is left there too. Bytes handed owned are sent as they are, not copied.
    pub(super) fn hand<B: AsRef<[u8]> + Into<Vec<u8>>>(
        &self,
        tx: &Sender<(u64, Vec<u8>)>,
        record: u64,
        number: u64,
        bytes: B,
    ) {
        let mut h = self.lock();
        let len = bytes.as_ref().len() as u64;
        if h.left.is_none() && h.queued > 0 && h.queued_bytes + len > self.window {
            h.left = Some((record, number));
        }
        if h.left.is_none() {
            h.queued += 1;
            h.queued_bytes += len;
            if tx.send((number, bytes.into())).is_err() {
                h.queued -= 1;
                h.queued_bytes -= len;
            }
        }
        (h.end, h.next) = (record + 1, number + 1);
        self.gauge(&h);
    }

    /// #6893: every record before world time `to` has been handed (or left in the log).
    pub(super) fn handed_to(&self, to: replica::time::Micros) {
        let mut h = self.lock();
        h.to = Some(h.to.map_or(to, |t| t.max(to)));
    }

    /// #6893: how far the world got, once the reader has taken every record handed: none while one is in the channel
    /// or left in the log, or when the hander never said.
    pub(super) fn taken_to(&self) -> Option<replica::time::Micros> {
        let h = self.lock();
        h.to.filter(|_| h.queued == 0 && h.left.is_none())
    }

    /// The record after the last one handed or left; 0 before any.
    pub(super) fn end(&self) -> u64 {
        self.lock().end
    }

    /// The reader took a record of `len` bytes from the channel.
    pub(super) fn took(&self, len: usize) {
        let mut h = self.lock();
        h.queued = h.queued.saturating_sub(1);
        h.queued_bytes = h.queued_bytes.saturating_sub(len as u64);
        self.gauge(&h);
    }

    /// What is left in the log for the reader, once it has taken everything sent: its first record and number, and
    /// the record after the last. None while a record sent is not yet taken, since those come before what was left: a
    /// reader that found its channel empty a moment before a record was sent and the next was left would otherwise
    /// read the later one first.
    pub(super) fn left(&self) -> Option<(u64, u64, u64)> {
        let h = self.lock();
        h.left
            .filter(|_| h.queued == 0)
            .map(|(from, number)| (from, number, h.end))
    }

    /// #9833: the reader begins again at `record`, its number `number`: every record from there is left in the log, those
    /// in the channel too, which the caller then empties (none is sent while any is left). False when nothing handed yet
    /// is at or after `record`: then the channel stands as it is. Held for no longer than a hand of one record.
    pub(super) fn again_from(&self, record: u64, number: u64) -> bool {
        let mut h = self.lock();
        if record >= h.end {
            return false;
        }
        h.left = Some((record, number));
        (h.queued, h.queued_bytes) = (0, 0);
        self.gauge(&h);
        true
    }

    /// The reader read the log up to `reached` (its next number `number`): the rest is left, or, once it reached
    /// the last record taken, records are sent again from the next. A number that is not the one handed to is refused
    /// (`archive-handover`); the public stream's number is its record, so it never is.
    pub(super) fn read_to(&self, reached: u64, number: u64) -> Result<(), Refusal> {
        let mut h = self.lock();
        if reached >= h.end {
            if number != h.next {
                return Err(Refusal {
                    name: "archive-handover",
                    detail: format!(
                        "read from the log to {number}, the world handed to {}",
                        h.next
                    ),
                });
            }
            h.left = None;
        } else {
            h.left = Some((reached, number));
        }
        self.gauge(&h);
        Ok(())
    }
}

/// A record of the log and its number.
pub(super) type Numbered = (u64, Vec<u8>);

/// The world's log read forward from the disk a batch at a time, for the records left there ([`Handover`]). Its place
/// is kept between batches; a read with no place, or with one the log has since been compacted past, starts at the
/// log's cut, or its first record. Offsets and record numbers never change when the log is compacted
/// (`sim::log::compact`), and the compactor keeps every record the archive has not closed and the public stream has
/// not published, so what they read is there.
pub(super) struct LogReader {
    pub(super) path: PathBuf,
    pub(super) at: Option<sim::log::At>,
}

/// What takes a record and its number: the public stream's writer.
pub(super) type Push<'a> = dyn FnMut(u64, &[u8]) -> Result<(), Refusal> + 'a;

/// One batch of the records left in the log for the public stream ([`Handover`], [`STREAM_WINDOW`]) or the shipper
/// ([`ShipFeed`]), handed to `push` in order; whether any were left. They call it when their channel is empty. A batch
/// that reads nothing and does not move on, with records still left, is refused by name (`log-read`): every record left
/// is on the disk.
pub(super) fn stream_from_log(
    handover: &Handover,
    log: &mut LogReader,
    push: &mut Push<'_>,
) -> Result<bool, Refusal> {
    let Some((from, _, end)) = handover.left() else {
        return Ok(false);
    };
    let was = log.at;
    let (records, reached) = log.batch(from, end)?;
    if records.is_empty() && log.at == was {
        return Err(Refusal {
            name: "log-read",
            detail: format!(
                "{}: the log ends at record {reached}, before record {end}",
                log.path.display()
            ),
        });
    }
    for (record, bytes) in &records {
        push(*record, bytes)?;
    }
    let reached = reached.max(from);
    handover.read_to(reached, reached)?;
    Ok(true)
}

/// The world's log on the disk as a [`view_out::History`] (#2803): the records from the first one kept (the log's
/// cut, or 0) up to `end`, those there when the world started, read a batch at a time ([`LogReader`]), from the
/// checkpoint's place the start read from when the reader starts at or after it. Nothing holds the whole log.
#[derive(Clone, Debug)]
pub(super) struct OnDisk {
    pub(super) path: PathBuf,
    pub(super) first: u64,
    pub(super) end: u64,
    pub(super) at: Option<sim::log::At>,
    /// Where the records there at the start end, when the log has any: the records the world appends follow it, so a
    /// reader of those ([`stream_from_log`]) starts here and never reads what is before.
    pub(super) tail: Option<sim::log::At>,
}

impl view_out::History for OnDisk {
    fn first(&self) -> u64 {
        self.first
    }

    fn each_from(
        &self,
        from: u64,
        each: &mut dyn FnMut(u64, &[u8]) -> Result<bool, Refusal>,
    ) -> Result<(), Refusal> {
        let mut reader = LogReader {
            path: self.path.clone(),
            at: self.at.filter(|a| a.record <= from),
        };
        let mut n = from.max(self.first);
        while n < self.end {
            let was = reader.at;
            let (records, reached) = reader.batch(n, self.end)?;
            for (record, bytes) in records {
                if !each(record, &bytes)? {
                    return Ok(());
                }
            }
            n = n.max(reached);
            if n < self.end && reader.at == was {
                return Err(Refusal {
                    name: "log-read",
                    detail: format!(
                        "{}: the log ends at record {reached}, before record {}",
                        self.path.display(),
                        self.end
                    ),
                });
            }
        }
        Ok(())
    }
}

/// The world at `dir` as its disk has it now: its newest checkpoint and the log after it. Only read, so the world may be
/// running; a record it is still writing is not there yet.
pub(crate) fn on_disk(dir: &Path) -> Result<Replica, String> {
    let header =
        Header::read(&std::fs::read(dir.join("header")).map_err(io(dir))?).map_err(refusal)?;
    let checkpoints = dir.join("checkpoints");
    let newest = match checkpoints.is_dir() {
        true => answers::restore(&checkpoints).map_err(refusal)?,
        false => None,
    };
    let (mut world, mut from, at) = match newest {
        Some(r) => (
            Replica::restored(header, r.tree, r.root.version.sequence),
            r.root.record,
            r.root.log,
        ),
        None => (Replica::start(header.stored()).map_err(refusal)?, 0, None),
    };
    let mut log = LogReader {
        path: dir.join("log"),
        at,
    };
    loop {
        let was = log.at;
        let (records, reached) = log.batch(from, u64::MAX).map_err(refusal)?;
        for (_, bytes) in records.iter().filter(|(_, b)| !recorder::is_input(b)) {
            let part = replica::effects::Part::read(bytes).map_err(refusal)?;
            world.apply(&part).map_err(refusal)?;
        }
        if records.is_empty() && log.at == was {
            worldd::seed_parts::all_there(world.header(), from).map_err(refusal)?;
            return Ok(world);
        }
        from = from.max(reached);
    }
}

#[cfg(test)]
thread_local! {
    /// The bytes one batch reads on this thread, so that a test's small log is read in several.
    pub(super) static BATCH_BYTES: std::cell::Cell<usize> = const { std::cell::Cell::new(LogReader::BATCH) };
}

impl LogReader {
    /// The bytes one batch reads; a record longer than that is read whole.
    pub(super) const BATCH: usize = 8 << 20;

    /// The records from `from` (at most up to `end`) in the next batch, each with its number, and the record after the
    /// last one read.
    pub(super) fn batch(&mut self, from: u64, end: u64) -> Result<(Vec<Numbered>, u64), Refusal> {
        use sim::log::{At, HEAD_LEN, HEADER_LEN, MAX_RECORD};
        use std::io::{Read, Seek, SeekFrom};
        let fault = |detail: String| Refusal {
            name: "log-read",
            detail,
        };
        let io = |e: std::io::Error| fault(format!("{}: {e}", self.path.display()));
        let mut file = std::fs::File::open(&self.path).map_err(io)?;
        let mut header = [0u8; HEADER_LEN];
        file.read_exact(&mut header).map_err(io)?;
        // The cut is read after the file is opened: a compaction writes its cut file before it puts the compacted log
        // in place, so the cut read here is never older than the file's hole. A place kept from an earlier batch that
        // the log has since been compacted past lies in that hole (zeros): the cut is read from instead.
        let cut = sim::log::compact::read_cut(&self.path)?.map(|c| c.at);
        let at = match self.at {
            Some(at) if at.record <= from && cut.is_none_or(|c| c.record <= at.record) => at,
            _ => cut.unwrap_or(At {
                record: 0,
                offset: HEADER_LEN as u64,
                crc: sim::log::Header::new(u64::from_le_bytes(
                    header[16..24].try_into().expect("8 bytes"),
                ))
                .salt,
            }),
        };
        if at.record > from {
            return Err(fault(format!(
                "record {from} is before the log's cut at {}",
                at.record
            )));
        }
        #[cfg(not(test))]
        let mut chunk = Self::BATCH;
        #[cfg(test)]
        let mut chunk = BATCH_BYTES.get();
        loop {
            file.seek(SeekFrom::Start(at.offset)).map_err(io)?;
            let mut tail = Vec::new();
            (&mut file)
                .take(chunk as u64)
                .read_to_end(&mut tail)
                .map_err(io)?;
            // Only whole records go to the check (#2803). A chunk that ends inside a record (a long one, or one the
            // writer is still appending) would be judged a torn tail, and the search for a valid record after one
            // checks every byte to the chunk's end: an import record longer than a chunk held a fresh world's public
            // stream for 20 minutes. The rest is the next batch's; a first record longer than the chunk is read whole.
            let mut whole = 0usize;
            while let Some(head) = tail.get(whole..whole + HEAD_LEN) {
                let len = u32::from_le_bytes(head[..4].try_into().expect("4 bytes")) as usize;
                match whole.checked_add(HEAD_LEN + len) {
                    Some(e) if len <= MAX_RECORD && e <= tail.len() => whole = e,
                    _ => break,
                }
            }
            if whole == 0
                && let Some(head) = tail.get(..HEAD_LEN)
            {
                let len = u32::from_le_bytes(head[..4].try_into().expect("4 bytes")) as usize;
                if len <= MAX_RECORD && HEAD_LEN + len > chunk && tail.len() == chunk {
                    chunk = HEAD_LEN + len;
                    continue;
                }
            }
            let recover = |bytes: &[u8]| {
                sim::log::recover_from(&header, bytes, at)?.ok_or_else(|| {
                    fault(format!("the log does not continue at record {}", at.record))
                })
            };
            let mut found = recover(&tail[..if whole > 0 { whole } else { tail.len() }])?;
            // A first record that does not check is judged on every byte read, as before: damage is refused by name
            // (`log-corrupt`) when a valid record follows it, never read as the log's end. A clean log never comes here.
            if found.records.is_empty() && whole > 0 {
                found = recover(&tail)?;
            }
            if found.records.is_empty() {
                if tail.len() < chunk || chunk > MAX_RECORD {
                    self.at = Some(at);
                    return Ok((Vec::new(), at.record));
                }
                chunk *= 2;
                continue;
            }
            let (mut out, mut next, mut offset) = (Vec::new(), at, 0usize);
            for (k, bytes) in found.records.into_iter().enumerate() {
                let record = at.record + k as u64;
                if record >= end {
                    break;
                }
                let crc =
                    u32::from_le_bytes(tail[offset + 8..offset + 12].try_into().expect("4 bytes"));
                offset += HEAD_LEN + bytes.len();
                next = At {
                    record: record + 1,
                    offset: at.offset + offset as u64,
                    crc,
                };
                if record >= from {
                    out.push((record, bytes));
                }
            }
            self.at = Some(next);
            return Ok((out, next.record));
        }
    }
}
