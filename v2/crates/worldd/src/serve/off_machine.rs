//! What goes off the machine: the records shipped, the archive's parts, the feeds that carry them.

use super::*;

/// The shipper's records (#10474): those in its channel, then those left in the log past [`SHIP_WINDOW`], in order.
pub(super) struct ShipFeed {
    pub(super) rx: Receiver<Numbered>,
    pub(super) handover: Arc<Handover>,
    pub(super) log: LogReader,
    /// Read from the log and not given yet: a batch at most.
    pub(super) read: std::collections::VecDeque<Numbered>,
    /// The first record its claim ships: none left in the log before it is read, as the compactor may drop those.
    pub(super) from: u64,
    /// Set once the world has ended and dropped the channel.
    pub(super) over: Arc<std::sync::atomic::AtomicBool>,
    /// Why the log was not read, said once until it is.
    pub(super) fault: Option<String>,
}

impl ShipFeed {
    /// Reads on in the log, when records were left there; whether any were.
    fn read_on(&mut self) -> Result<bool, Refusal> {
        if let Some((at, _, end)) = self.handover.left()
            && at < self.from
        {
            let to = self.from.min(end);
            self.handover.read_to(to, to)?;
        }
        let read = &mut self.read;
        stream_from_log(&self.handover, &mut self.log, &mut |record, bytes| {
            read.push_back((record, bytes.to_vec()));
            Ok(())
        })
    }
}

impl shipping::Records for ShipFeed {
    fn next(&mut self, mut wait: std::time::Duration) -> shipping::Next {
        loop {
            if let Some((record, bytes)) = self.read.pop_front() {
                return shipping::Next::Record(shipped(record, bytes));
            }
            // The channel first: what was left in the log came after it.
            let ended = match self.rx.recv_timeout(wait) {
                Ok((record, bytes)) => {
                    self.handover.took(bytes.len());
                    return shipping::Next::Record(shipped(record, bytes));
                }
                Err(RecvTimeoutError::Timeout) => false,
                Err(RecvTimeoutError::Disconnected) => {
                    self.over.store(true, std::sync::atomic::Ordering::SeqCst);
                    true
                }
            };
            match self.read_on() {
                Ok(true) => self.fault = None,
                Ok(false) if ended => return shipping::Next::Ended,
                Ok(false) => return shipping::Next::Nothing,
                // Kept and tried again, as an upload is: the records are in the log, and the world goes on.
                Err(e) => {
                    let fault = refusal(e);
                    if self.fault.as_ref() != Some(&fault) {
                        let _ = writeln!(
                            std::io::stderr(),
                            "worldd: the shipper could not read the log, tried again: {fault}"
                        );
                        self.fault = Some(fault);
                    }
                    std::thread::sleep(shipping::POLL);
                    return shipping::Next::Nothing;
                }
            }
            wait = std::time::Duration::ZERO;
        }
    }
}

/// Record `record` for the shipper, with its acts.
pub(super) fn shipped(record: u64, bytes: Vec<u8>) -> Item {
    let acts = if recorder::is_input(&bytes) {
        0
    } else {
        replica::effects::Part::read(&bytes).map_or(0, |p| p.effects.len() as u64)
    };
    Item {
        record,
        bytes,
        acts,
        stakes: false,
    }
}

pub(super) struct Off {
    pub(super) ship: Sender<Numbered>,
    pub(super) to_ship: Arc<Handover>,
    pub(super) archive: Option<Sender<(u64, Vec<u8>)>>,
    pub(super) handover: Arc<Handover>,
    pub(super) parts: u64,
    pub(super) based: bool,
    pub(super) archive_base: u64,
    /// The log compactor's floors from here (#3837): the shipper's marks, and how far the archive has closed.
    pub(super) mark: shipping::Mark,
    pub(super) floor: Option<crate::compactor::Archive>,
    /// A fork's first checkpoint, kept in its folder until its archive's head is in the store (#10936).
    pub(super) origin: Option<sim::checkpoint::First>,
}

impl Off {
    /// A part for an archive that numbers parts (not a fork's): numbered, and its record kept for the compactor.
    pub(super) fn part(&mut self, record: u64, bytes: &[u8]) {
        if let Some(a) = &self.archive {
            if let Some(crate::compactor::Archive::Parts(p)) = &self.floor {
                p.sent(record, self.parts);
            }
            self.handover.hand(a, record, self.parts, bytes);
            self.parts += 1;
        }
    }
}

impl Off {
    pub(super) fn take(&mut self, record: u64, bytes: &[u8], input: bool) {
        self.mark.hand(record);
        self.to_ship.hand(&self.ship, record, record, bytes);
        if let Some(a) = &self.archive {
            if self.based {
                if record >= self.archive_base {
                    self.handover.hand(a, record, record, bytes);
                }
            } else if !input {
                self.part(record, bytes);
            }
        }
    }
}

/// Reports a helper thread that stopped; the world goes on. `broke` is called when it panicked, for `health.json` (#9769),
/// which would keep its last word else, mostly `current`.
pub(super) fn report<T: Send + 'static>(
    what: &'static str,
    broke: impl FnOnce() + Send + 'static,
    h: std::thread::JoinHandle<Result<T, Refusal>>,
) -> R<()> {
    sim::threads::at_start("reports", move || match h.join() {
        Ok(Err(e)) => eprintln!("worldd: {what} stopped, the world goes on: {}", refusal(e)),
        Err(_) => {
            eprintln!("worldd: {what} panicked, the world goes on");
            broke();
        }
        Ok(Ok(_)) => {}
    })
    .map(|_| ())
}

/// V3's archiver on a thread of its own: each part as it comes, and the day's bundle index written again each time a
/// bundle closes, so a running world's bundles are found before its day ends. The open day's event index and counts
/// (V4) are written as they stand at most each [`VIEWS_EVERY`] while new parts come, so R16's `history` reads a
/// running world's day (R16b, #3480). `open` runs first, on the same thread: a fork's archive re-derives its public
/// history from its base, which takes a full-Eden world tens of seconds, and the world serves meanwhile; parts wait
/// in `feed` in order (#3746): at most [`ARCHIVE_WINDOW`] of them in memory, the rest read from the log ([`Handover`]). An open the store does not answer is tried again until it does (R17, `archive` in
/// `health.json`); once open, each call the store refuses is tried again after each of `waits` ms until it is taken
/// ([`persistently`]), so a store out of reach never stops the archiver (`archive` says `behind` meanwhile).
///
/// #9833: an archiver that ends otherwise, by a panic too, begins anew after each of `pauses` ms (of `waits`, when the
/// store refused its open) when [`begins_anew`] says so: what it held in memory is let go, `open` runs again as at a
/// start, and the parts its closed objects do not hold are read from the log ([`Feed::read_again`]). So what it writes
/// then is what a restart of the world would have it write, and the world never waits for it. The pauses grow until it
/// has passed the place where it ended.
pub(super) fn archiving(
    mut open: impl FnMut() -> Result<Archiver<Again>, Refusal> + Send + 'static,
    mut feed: Feed,
    text: Arc<sim::text::Store>,
    closed: impl Fn(u64) + Send + 'static,
    waits: &'static [u64],
    pauses: &'static [u64],
) -> R<std::thread::JoinHandle<Result<(), Refusal>>> {
    measures::ARCHIVE.recovering();
    // #5731: at a stop (SIGTERM, SIGINT) the archiver is asked first, before the stream's drain, and publishes its open
    // window as it stands beside that drain; after the drain the stop waits for it in what time the stop has left, never
    // more than [`LAST_WINDOW_WITHIN`]. A store that does not answer loses the last seconds, and the line says so.
    let last = Arc::new(LastWindow::default());
    // The order matters: this ask is set on the serve thread before the world listens, so before the stream's hook (set
    // on its own thread once it serves); asked after the drain instead, the archiver would have no time left.
    {
        let last = Arc::clone(&last);
        crate::stopped::on_stop(move |_| {
            last.asked.store(true, std::sync::atomic::Ordering::Release)
        });
    }
    {
        let last = Arc::clone(&last);
        crate::stopped::on_stop_after(move |by| {
            let until = by.min(std::time::Instant::now() + LAST_WINDOW_WITHIN);
            while !last.done.load(std::sync::atomic::Ordering::Acquire)
                && std::time::Instant::now() < until
            {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            eprintln!(
                "worldd: the history's last window {} before the stop",
                if last.done.load(std::sync::atomic::Ordering::Acquire) {
                    "is written"
                } else {
                    "is not written"
                }
            );
        });
    }
    sim::threads::at_start("archive", move || {
        loop {
            let life = std::panic::AssertUnwindSafe(|| {
                let a = if feed.place.ended == 0 {
                    // The open is the world's start too: its reads are patient (#1960), and tried again until answered
                    // (R17).
                    until_answered("the archive", &measures::ARCHIVE, || patiently(&mut open))?
                } else {
                    let a = patiently(&mut open)?;
                    feed.read_again(&a)?;
                    a
                };
                // Once open, each of its calls is tried until the store takes it, and parts wait in `rx` meanwhile, in
                // order.
                persistently(waits, || archive_parts(a, &mut feed, &text, &closed, &last))
            });
            // Nothing the panic left half done is used again: the archiver is gone with it, and `feed` is set anew.
            let ended = std::panic::catch_unwind(life).unwrap_or_else(|panic| {
                Err(Refusal {
                    name: ARCHIVER_PANICKED,
                    detail: panic_said(panic.as_ref()),
                })
            });
            // Its open object went with it, however it ended; the next one counts its own.
            measures::ARCHIVE_OPEN.set((0, 0));
            let Err(e) = ended else { return Ok(()) };
            let fault = refusal(e.clone());
            measures::ARCHIVE_FAULTS.count(&fault);
            // An open the store refused is tried again as soon as a call is: it costs little, and the store may answer.
            let ladder = if store_refused(&e) { waits } else { pauses };
            // A refused open is named in health.json too: the archiver is stopped, not still starting.
            let Some(&pause) = ladder
                .get(feed.place.ended as usize)
                .or(ladder.last())
                .filter(|_| begins_anew(&e))
            else {
                measures::ARCHIVE.stopped(&fault);
                return Err(e);
            };
            feed.place.ended += 1;
            let ended = feed.place.ended;
            measures::ARCHIVE.behind(&fault, ended, pause);
            let _ = writeln!(
                std::io::stderr(),
                "worldd: the archiver ended, the world goes on: {fault}; time {ended} at this place, it begins anew in {pause} ms"
            );
            std::thread::sleep(std::time::Duration::from_millis(pause));
            measures::ARCHIVE.behind(&fault, ended, 0);
        }
    })
}

/// #9833: `open` for [`archiving`], asked each time but the first whether the world still holds its claim
/// ([`Again::still_ours`]): the first comes right after the claim.
pub(super) fn asking<T>(
    again: Again,
    mut open: impl FnMut() -> Result<T, Refusal>,
) -> impl FnMut() -> Result<T, Refusal> {
    let mut tried = false;
    move || {
        if std::mem::replace(&mut tried, true) {
            again.still_ours()?;
        }
        open()
    }
}

/// #9833: the pauses before an archiver that ended begins anew ([`archiving`]), ms; the last repeats. Longer than those
/// between tries of one store call: a world that is no fork makes its public history again from its first part each time.
const ARCHIVE_ANEW_MS: [u64; 6] = [1_000, 5_000, 15_000, 60_000, 300_000, 900_000];

/// #9833: how far an archiver has come, over every time it began ([`archiving`]).
#[derive(Default)]
pub(super) struct Place {
    /// How many times in a row it ended without passing the place where it ended first.
    pub(super) ended: u64,
    /// The number after the last part it took since it began, and the furthest it ever took one.
    pub(super) at: u64,
    furthest: u64,
    /// #12168: one of them had taken all that the world had saved when it started: one that begins anew has made that
    /// again once it passes `furthest`. Ended before, it has not, however far it comes.
    caught: bool,
}

impl Place {
    /// It takes part `number` now: a part that ends it counts as taken, so the next time has to pass it.
    pub(super) fn takes(&mut self, number: u64) {
        self.at = number + 1;
        self.furthest = self.furthest.max(self.at);
    }

    /// The open window is published with every part so far. One that began anew has caught up once that is every part it
    /// ever took: `health.json` says `current` again, and the next pause is the first one.
    pub(super) fn published(&mut self) {
        if self.ended == 0 || self.at < self.furthest {
            return;
        }
        measures::ARCHIVE.current();
        let _ = writeln!(
            std::io::stderr(),
            "worldd: the archive caught up: the archiver passed the place where it ended {} times",
            self.ended
        );
        self.ended = 0;
    }
}

/// #9732: a stop (SIGTERM, SIGINT) ships what waits of the log, up to ten seconds of it otherwise. The shipper is asked
/// first, before the stream's drain, and ships at each of its polls from then on. After the drain, and before the wait for
/// the archiver, the stop waits for the records the log had then, in what time the stop has left and never more than
/// [`LAST_RECORDS_WITHIN`]: until they have landed and the directory's mark names them (#10474), so the next start sends
/// none of them again. The line counts what is not away by then: it is in the world's folder alone until the world
/// starts again. The log is written as ever meanwhile, so what the world writes after that wait began may stay behind too.
fn last_records(mark: &shipping::Mark, claimed: &Arc<std::sync::atomic::AtomicBool>) {
    {
        let mark = mark.clone();
        crate::stopped::on_stop(move |_| mark.ask());
    }
    let (mark, claimed) = (mark.clone(), Arc::clone(claimed));
    crate::stopped::on_stop_after(move |by| {
        let until = by.min(std::time::Instant::now() + LAST_RECORDS_WITHIN);
        // A record on the disk by now is handed over within the `synced` thread's look, 10 ms.
        std::thread::sleep(std::time::Duration::from_millis(20));
        let to = mark.handed();
        let holds = || claimed.load(std::sync::atomic::Ordering::SeqCst);
        while holds() && mark.recorded() < to && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let landed = mark.landed();
        let how = if !holds() {
            "are not in the store before the stop: this start never held the world's claim"
                .to_owned()
        } else if landed < to {
            format!(
                "are not in the store before the stop: {} wait, from record {landed}",
                to - landed
            )
        } else {
            "are in the store before the stop".to_owned()
        };
        eprintln!("worldd: the log's last records {how}");
    });
}

/// The longest a stop waits for the log's last records after the stream's drain (#9732).
const LAST_RECORDS_WITHIN: std::time::Duration = std::time::Duration::from_secs(3);

/// The longest a stop waits for the archiver's last window after the stream's drain (#5731).
const LAST_WINDOW_WITHIN: std::time::Duration = std::time::Duration::from_secs(2);

/// A stop's ask of the archiver (#5731): `asked` once the stop has come, `done` once its open window as it stood then is
/// written.
#[derive(Default)]
struct LastWindow {
    pub(super) asked: std::sync::atomic::AtomicBool,
    pub(super) done: std::sync::atomic::AtomicBool,
}

/// The archiver's loop once open ([`archiving`]).
fn archive_parts(
    mut a: Archiver<Again>,
    feed: &mut Feed,
    text: &sim::text::Store,
    closed: &impl Fn(u64),
    last: &LastWindow,
) -> Result<(), Refusal> {
    // #12168: until all that the world had saved is taken, what the past tells is still being made again.
    a.catching_up()?;
    a.shelf.store.known()?;
    let mut catching = true;
    // The latest minutes come from a checkpoint meanwhile (`latest.rs`).
    if let (Some(latest), Some(found)) = (&feed.latest, a.found()?)
        && let Some(said) = latest.starts(found)
    {
        a.follow(said);
    }
    // A log cut past part 0 feeds parts from the cut's note (#6761): the public history is first brought there from
    // the archive's closed objects, each store call tried until answered, as the parts after it are.
    if !a.is_based() && feed.cut > 0 {
        a.resume_public(feed.cut)?;
        if feed.place.ended == 0 {
            a.shelf.flush()?;
        }
        // Written so that a closed stdout cannot panic the archiver's thread (R18).
        let _ = writeln!(
            std::io::stdout(),
            "archive: the public history resumes at part {}, from the archive's closed objects",
            feed.cut
        );
    }
    // Said also when none was found: a store whose list gives no MD5 is seen by it (#10008).
    if a.shelf.found + a.shelf.writes.bundles > 0 {
        let _ = writeln!(
            std::io::stdout(),
            "archive: {} minutes of the public history made again are in the store as made, {} were sent",
            a.shelf.found,
            a.shelf.writes.bundles
        );
    }
    // How far its closed objects reach, for the log's compactor (#3837), and no farther than the parts taken since it
    // began: each of those was found to be the one that is archived ([`Archiver::push`]). And what the open one holds
    // (#9795).
    let publish = |a: &Archiver<Again>, place: &Place| {
        measures::ARCHIVE_OPEN.set(a.packer.open_records());
        closed(a.durable_cursor().min(place.at))
    };
    publish(&a, &feed.place);
    let mut indexed = a.shelf.writes.bundles;
    // One that began anew publishes nothing of the day it is in until it has taken every part it had taken before, so what
    // viewers have stays as long as it was; then at once, also when no part comes, and has caught up
    // ([`Place::published`]).
    let (mut fresh, mut viewed) = (feed.place.ended > 0, std::time::Instant::now());
    // Whether the last batch read from the log moved on: the next is read at once, and so is the first of one that began
    // anew.
    let mut reading = feed.place.ended > 0;
    // Whether older copies stayed when they were due, and when that was last looked at ([`older_go`]).
    let (mut kept, mut looked) = (false, None);
    // The history's limit, when it was last weighed, and whether the last step was refused ([`thinned`]).
    let (most, mut weighed, mut refused) = (history_most(), None, false);
    // Which uploads the recorded past needs, for the gateway (`past_uploads`).
    let mut uploads = past_uploads::Told::beside(&feed.log.path);
    loop {
        // A stop (#5731): what waits in the channel and the log is taken, the open window published as it stands
        // (not closed: a start after the stop goes on in it), and no part is taken after; the process ends by the
        // signal. Looked at each pass, at least every `POLL * 20`.
        if last.asked.load(std::sync::atomic::Ordering::Acquire) {
            while let Ok((n, bytes)) = feed.rx.try_recv() {
                feed.handover.took(bytes.len());
                feed.place.takes(n);
                if a.is_based() {
                    a.refresh_redactions(text.redactions())?;
                }
                a.push(n, bytes)?;
            }
            while from_log(&mut a, feed, text)? {}
            if a.is_based() {
                a.refresh_redactions(text.redactions())?;
            }
            a.caught_up()?;
            a.publish_open()?;
            a.shelf.flush()?;
            say_left_out(&mut a);
            publish(&a, &feed.place);
            last.done.store(true, std::sync::atomic::Ordering::Release);
            loop {
                std::thread::park();
            }
        }
        if a.is_based() && a.refresh_redactions(text.redactions())? {
            fresh = true;
        }
        let wait = if reading {
            std::time::Duration::ZERO
        } else {
            shipping::POLL * 20
        };
        match feed.rx.recv_timeout(wait) {
            Ok((n, bytes)) => {
                feed.handover.took(bytes.len());
                feed.place.takes(n);
                if a.is_based() {
                    a.refresh_redactions(text.redactions())?;
                }
                a.push(n, bytes)?;
                fresh = true;
            }
            // The channel is empty: what was sent before parts were left in the log is taken, so they come next.
            Err(RecvTimeoutError::Timeout) => {
                reading = from_log(&mut a, feed, text)?;
                fresh |= reading;
            }
            Err(RecvTimeoutError::Disconnected) => {
                while from_log(&mut a, feed, text)? {}
                if a.is_based() {
                    a.refresh_redactions(text.redactions())?;
                }
                a.flush()?;
                say_left_out(&mut a);
                feed.place.published();
                return Ok(());
            }
        }
        // A bundle was written, so its day's index names it at once. One made again at a start that the store has is not
        // written: the index there names it already, or the next one published does (#10008).
        if feed.place.ended == 0 && a.shelf.writes.bundles != indexed {
            a.shelf.flush()?;
            indexed = a.shelf.writes.bundles;
        }
        say_left_out(&mut a);
        publish(&a, &feed.place);
        let due = match feed.place.ended {
            0 => viewed.elapsed() >= VIEWS_EVERY,
            _ => feed.place.at >= feed.place.furthest,
        };
        // One that began anew has caught up where the last one ended, if that one had.
        let again = feed.place.ended > 0 && due && feed.place.caught;
        if catching && (again || feed.handover.taken_to().is_some()) {
            (catching, feed.place.caught) = (false, true);
            fresh |= a.caught_up()?;
        }
        if fresh && due {
            a.publish_open()?;
            feed.place.published();
            (fresh, viewed) = (false, std::time::Instant::now());
        }
        // None while a record waits to be taken, so what is written holds every name the world had until then.
        if let Some(to) = feed.handover.taken_to()
            && let (Some(real), Some(names)) = (a.real_at(to), a.past_uploads())
        {
            let ahead = measures::CLOCK_AHEAD_MS.load(std::sync::atomic::Ordering::Relaxed);
            uploads.tell(past_uploads::on_machine(real, ahead), names);
        }
        if looked.is_none_or(|at: std::time::Instant| at.elapsed() >= OLDER_EVERY) {
            older_go(&mut a, std::time::Instant::now(), &mut kept);
            looked = Some(std::time::Instant::now());
        }
        if weighed.is_none_or(|at: std::time::Instant| at.elapsed() >= WEIGHED_EVERY) {
            thinned(&mut a, most, &mut refused);
            weighed = Some(std::time::Instant::now());
        }
    }
}

/// The world's saved history weighed, for `health.json`, and one step of its thinning where it weighs more than `most`
/// ([`archive::Shelf::thin`], #10378). Its writes are tried until the store takes them, as every write of an index is: one
/// whose answer is lost may have been done. Any other refusal is said once, the step is taken again the next time, and
/// the saving goes on.
pub(super) fn thinned(a: &mut Archiver<Again>, most: Option<u64>, refused: &mut bool) {
    match a.shelf.thin(most, Again::still_ours) {
        Ok(is) => {
            *refused = false;
            let or_null = |n: Option<String>| n.unwrap_or_else(|| "null".into());
            measures::HISTORY_KEPT.set_json(format!(
                "{{\"minutes\":{},\"files\":{},\"bytes\":{},\"most_bytes\":{},\"thinned_to_us\":{},\"over\":{}}}",
                is.minutes,
                is.files,
                is.bytes,
                or_null(most.map(|n| n.to_string())),
                or_null(is.thinned.map(|at| at.to_string())),
                is.over
            ));
        }
        Err(e) => {
            if !std::mem::replace(refused, true) {
                let _ = writeln!(
                    std::io::stderr(),
                    "worldd: the public history is not thinned for now, the saving goes on: {}",
                    refusal(e)
                );
            }
        }
    }
}

/// What no reader of the public history needs any more removed, at `now`, while this world still holds its claim: the
/// older copies of the open minute (#10267), and what is thinned (#10378). Each call is tried once: when the store refuses
/// one they stay, `kept` and told once, and they are due again a minute later. It runs on the thread that saves, so it
/// removes a few at a time ([`archive::LET_GO_MOST`]), once in [`OLDER_EVERY`]. What the folder's own index still names
/// stays ([`Again::named_behind`]), and that index is copied again ([`Again::indexes_again`]).
pub(super) fn older_go(a: &mut Archiver<Again>, now: std::time::Instant, kept: &mut bool) {
    let named = |s: &Again| {
        let named = s.named_behind();
        s.indexes_again();
        named
    };
    let gone = persistently(&[], || {
        a.shelf.let_go(now, OLDER_KEPT, named, Again::still_ours)
    });
    match gone {
        Ok(0) => {}
        Ok(_) => *kept = false,
        Err(e) => {
            if !std::mem::replace(kept, true) {
                let _ = writeln!(
                    std::io::stderr(),
                    "worldd: what the public history no longer names stays in the store for now, the saving goes on: {}",
                    refusal(e)
                );
            }
        }
    }
}

/// Where the archiver's parts come from: the channel, and the log for those left there ([`Handover`]). A fork's
/// archive (`based`) is handed records from `base` on, inputs too, by record; any other is handed parts (records that
/// are not inputs), numbered among the parts.
pub(super) struct Feed {
    pub(super) rx: Receiver<(u64, Vec<u8>)>,
    pub(super) handover: Arc<Handover>,
    pub(super) log: LogReader,
    pub(super) based: bool,
    pub(super) base: u64,
    /// A placed world's first part in its log: the cut's note, 0 for a log never cut (#6761).
    pub(super) cut: u64,
    pub(super) place: Place,
    /// What makes the latest minutes while the rest is made again (#12168).
    pub(super) latest: Option<Latest>,
}

impl Feed {
    /// #9833: for an archiver that began anew as `a`: every part it needs is read from the log again, before any the
    /// world hands on from here. A fork's needs those its closed objects do not hold, and of those they hold the ones
    /// not compared with them yet since the world's start, the last one taken too: it may be the one that ended it. Any
    /// other makes its public history again, so it needs every part from the log's cut as that is now, and takes those
    /// before it from its closed objects ([`Archiver::resume_public`], which refuses a log that starts after they end).
    /// The channel's parts are let go: each is in the log.
    fn read_again(&mut self, a: &Archiver<Again>) -> Result<(), Refusal> {
        let cut =
            sim::log::compact::read_cut(&self.log.path)?.map_or((0, 0), |c| (c.at.record, c.note));
        let (record, number) = if self.based {
            let at = a.source_cursor();
            if cut.0 > at {
                return Err(Refusal {
                    name: "archive-gap",
                    detail: format!(
                        "the log starts at record {}; the closed objects reach record {at}",
                        cut.0
                    ),
                });
            }
            let compared = self.place.at.saturating_sub(1).max(self.base);
            let from = at.min(compared).max(cut.0);
            (from, from)
        } else {
            self.cut = cut.1;
            cut
        };
        self.log.at = None;
        self.place.at = number;
        if self.handover.again_from(record, number) {
            while self.rx.try_recv().is_ok() {}
        }
        Ok(())
    }
}

/// One batch of the parts left in the log, pushed in order; whether the read moved on.
fn from_log(
    a: &mut Archiver<Again>,
    feed: &mut Feed,
    text: &sim::text::Store,
) -> Result<bool, Refusal> {
    let Some((from, number, end)) = feed.handover.left() else {
        return Ok(false);
    };
    let before = feed.log.at.map(|at| at.record);
    let (records, reached) = feed.log.batch(from, end)?;
    let mut next = number;
    for (record, bytes) in records {
        if feed.based {
            if record < feed.base {
                continue;
            }
            feed.place.takes(record);
            a.refresh_redactions(text.redactions())?;
            a.push(record, bytes)?;
            next = record + 1;
        } else if !recorder::is_input(&bytes) {
            feed.place.takes(next);
            a.push(next, bytes)?;
            next += 1;
        }
    }
    feed.handover.read_to(reached.max(from), next)?;
    Ok(feed.log.at.map(|at| at.record) != before)
}

fn archive_bridge(
    store: &Bucket,
    archive: &mut Archiver<Again>,
    header: &Header,
    target: u64,
) -> Result<(), Refusal> {
    if archive.source_cursor() >= target {
        return Ok(());
    }
    let missing = || Refusal {
        name: "archive-source-missing",
        detail: "canonical source range is incomplete".into(),
    };
    let key = replica::directory::WorldRecord::key(&header.lineage.0, header.zone);
    let object = store.get(&key)?.ok_or_else(missing)?;
    let authority = replica::directory::WorldRecord::read(&object.bytes)?;
    let keys = store.list(&format!("part/{}/", key.trim_start_matches("world/")))?;
    while archive.source_cursor() < target {
        let cursor = archive.source_cursor();
        let mut found = None;
        for key in &keys {
            let object = store.get(key)?.ok_or_else(missing)?;
            let piece = shipping::Piece::read(&object.bytes)?;
            let Some(mut end) = piece.first.checked_add(piece.records.len() as u64) else {
                return Err(missing());
            };
            if piece.first <= cursor
                && cursor < end
                && let Some((_, actual, _)) = shipping::piece_at(store, &authority, piece.first)?
            {
                if piece != actual {
                    continue;
                }
                let mut superseded = false;
                for takeover in authority.takeovers.iter().filter(|t| t.from > piece.first) {
                    let key = replica::durability::part_key(
                        &authority.lineage,
                        authority.zone,
                        takeover,
                        takeover.from,
                    );
                    if store.get(&key)?.is_some() {
                        if takeover.from <= cursor {
                            superseded = true;
                            break;
                        }
                        end = end.min(takeover.from);
                    }
                }
                if !superseded {
                    found = Some((piece, end));
                    break;
                }
            }
        }
        let (piece, end) = found.ok_or_else(missing)?;
        if piece.header != header.stored() {
            return Err(Refusal {
                name: "archive-source-mismatch",
                detail: "canonical source header differs".into(),
            });
        }
        let start = usize::try_from(cursor - piece.first).map_err(|_| missing())?;
        for raw in &piece.records[start..] {
            if archive.source_cursor() >= end.min(target) {
                break;
            }
            archive.push(archive.source_cursor(), raw.clone())?;
        }
    }
    Ok(())
}

/// Existing immutable archive state wins; a first fork publication captures its original sealed source before
/// answers can start checkpoint pruning. Open-file identity checks refuse a symlink/replacement before reading it.
pub(super) fn fork_archive_base<S: Store>(
    store: &S,
    prefix: &str,
    dir: &Path,
    header: &Header,
    newest: &[u8],
    log: &OnDisk,
) -> Result<ArchiveBase, Refusal> {
    let scoped = Under {
        store,
        prefix: prefix.to_owned(),
    };
    if scoped.get("archive/head")?.is_some() {
        let base = archive::fetch(&scoped, "")?.base.ok_or_else(|| Refusal {
            name: "archive-unbased-head",
            detail: "fork requires its durable based archive".into(),
        })?;
        if base.header != header.stored() {
            return Err(Refusal {
                name: "archive-base-mismatch",
                detail: "stored fork header differs".into(),
            });
        }
        return Ok(base);
    }
    use std::io::Read;
    use std::os::unix::fs::MetadataExt;
    let path = dir.join("checkpoints/ckpt-00000000000000000000");
    let io = |e: std::io::Error| Refusal {
        name: if e.kind() == std::io::ErrorKind::NotFound {
            "archive-source-missing"
        } else {
            "archive-source-io"
        },
        detail: format!("original fork checkpoint: {:?}", e.kind()),
    };
    let before = std::fs::symlink_metadata(&path).map_err(io)?;
    if !before.is_file() || before.file_type().is_symlink() {
        return Err(Refusal {
            name: "archive-source-invalid",
            detail: "original fork checkpoint must be regular".into(),
        });
    }
    let mut file = std::fs::File::open(&path).map_err(io)?;
    let opened = file.metadata().map_err(io)?;
    let after = std::fs::symlink_metadata(&path).map_err(io)?;
    if !opened.is_file()
        || !after.is_file()
        || after.file_type().is_symlink()
        || (before.dev(), before.ino()) != (opened.dev(), opened.ino())
        || (before.dev(), before.ino()) != (after.dev(), after.ino())
    {
        return Err(Refusal {
            name: "archive-source-changed",
            detail: "original fork checkpoint changed before capture".into(),
        });
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).map_err(io)?;
    // A fork's first publication only: its whole log from record 0, read from the disk (#2803). A log kept from a
    // later record is refused by the base, as it was when the start held the log.
    let found = if log.first == 0 {
        sim::log::recover(&std::fs::read(&log.path).map_err(|e| Refusal {
            name: "archive-source-io",
            detail: format!("the fork's log: {:?}", e.kind()),
        })?)?
    } else {
        sim::log::Recovered {
            header: None,
            first: log.first,
            start: 0,
            records: Vec::new(),
            end: 0,
            last_crc: 0,
            torn: None,
        }
    };
    ArchiveBase::initial_fork(header.stored(), &bytes, newest, &found)
}

/// Already captured recovery source and the same authoritative text Store, kept together at startup.
pub(super) struct SourceContext<'a> {
    /// The log on the disk, from its first kept record (#2803).
    pub(super) log: &'a OnDisk,
    /// The archive's first part number after the log's cut (the cut file's note; 0 for a log never compacted).
    pub(super) parts_from: u64,
    pub(super) checkpoint: Option<&'a [u8]>,
    pub(super) text: Arc<sim::text::Store>,
    /// The kinds whose contents the public history's event index says nothing of (#8801).
    pub(super) closed: replica::history::events::ClosedKinds,
    /// The fields the public history's bundles say nothing of, by the rule the public stream's generations begin
    /// with (`view_out::keeps_new`).
    pub(super) kept: Option<replica::history::events::KeptFields>,
}

/// Claims the world in the store `spec` names ([`supervisor::bucket::Bucket`]) and starts its shipper and archiver,
/// handed the log's records read at the start (numbered from `first`) from the claim's start on.
pub(super) fn off_machine(
    spec: &str,
    machine: &str,
    built: &Built,
    name: &str,
    dir: &Path,
    source: SourceContext<'_>,
) -> R<(Off, directoryd::backup::With)> {
    let SourceContext {
        log,
        parts_from,
        checkpoint,
        text,
        closed: closed_kinds,
        kept,
    } = source;
    let (first, end) = (log.first, log.end);
    let (world, generation) = placed(name, dir)?;
    let store: Bucket = Shared(Arc::new(Patient::new(Generation::new(
        supervisor::bucket::Bucket::from_spec(spec)
            .map_err(refusal)?
            .for_world(),
        world,
        generation.as_deref(),
    ))));
    println!(
        "store: {}{}",
        store.0.store.store.what(),
        generation
            .as_deref()
            .map_or_else(String::new, |g| format!(", its own objects under g/{g}/"))
    );
    let prefix = format!("h/{name}/{}/", to_hex(&built.header.lineage.0));
    // A fork's archive base decides how its records go to the archive, so it is read before the world listens: tried
    // until the store answers, never an exit on a slow one (R17). An unforked world reads nothing here.
    let fork_base = checkpoint
        .map(|newest| {
            until_answered("the fork's archive base", &measures::ARCHIVE, || {
                fork_archive_base(&store, &prefix, dir, &built.header, newest, log)
            })
        })
        .transpose()
        .map_err(refusal)?;
    let machine = Name::new(machine).ok_or_else(|| format!("--machine {machine}: not a name"))?;
    let (lineage, zone) = (built.header.lineage.0, built.header.zone);
    // R17: the claim and the shipper's open read the store, so they are made on the shipper's own thread, tried until
    // the store answers, while the world listens and serves. Records wait in `ship` and past its window in the log
    // meanwhile, every one from the log's first; the shipper passes over those its claim already holds. Until it opens,
    // its marks hold the whole log from the compactor.
    let (ship, rx) = channel();
    let to_ship = Handover::gauged(SHIP_WINDOW, &measures::SHIP_QUEUE);
    let ending = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let mut records = ShipFeed {
        rx,
        handover: Arc::clone(&to_ship),
        log: LogReader {
            path: log.path.clone(),
            at: log.at,
        },
        read: std::collections::VecDeque::new(),
        from: 0,
        over: Arc::clone(&ending),
        fault: None,
    };
    let mark = shipping::Mark::default();
    let shared = mark.clone();
    let (claim_store, header, checkpoints) = (
        store.clone(),
        built.header.stored().to_vec(),
        dir.join("checkpoints"),
    );
    let own = Arc::new(worldd::backup_claim::Held::default());
    let may = worldd::backup_claim::may(
        store.clone(),
        machine.clone(),
        lineage,
        zone,
        Arc::clone(&own),
    );
    let still_ours = worldd::backup_claim::may(
        store.clone(),
        machine.clone(),
        lineage,
        zone,
        Arc::clone(&own),
    );
    // The support it starts with is in force from the log's end as it was then; one that changes while it runs, from what
    // has been shipped by the time it is.
    let shipped = mark.clone();
    let since = worldd::backup_claim::since(generation, Arc::clone(&own), move || {
        end.max(shipped.landed())
    });
    let claim =
        move || -> Result<(Shipper<Bucket, Wall>, replica::durability::Takeover), Refusal> {
            let mut d = Directory::new(claim_store.clone(), machine.clone());
            match d.world(&lineage, zone) {
                Err(e) if e.name == "record-missing" => {
                    // The build pinned on a first claim: the launcher's hash (`$WORLDD_BUILD`), as a SHA-256 multihash.
                    let pin =
                        std::env::var("WORLDD_BUILD").unwrap_or_else(|_| "unpinned".to_owned());
                    let mut build = vec![0x12, 0x20];
                    build.extend_from_slice(&sha256(pin.as_bytes()));
                    d.set_build(&lineage, zone, &build)?;
                }
                Err(e) => return Err(e),
                Ok(_) => {}
            }
            let claim = shipping::take_over(&mut d, &lineage, zone, first..end)?;
            let from = claim.takeover.from;
            let _ = writeln!(
                std::io::stdout(),
                "shipping: epoch {} from record {from} of {end}",
                claim.takeover.epoch
            );
            let takeover = claim.takeover.clone();
            let shipper = Shipper::open(d, claim, lineage, zone, &header, from, Wall::start())?
                .checkpoints(&checkpoints, shipping::CHECKPOINT_GAP_US)
                .sharing(&shared);
            Ok((shipper, takeover))
        };
    measures::SHIPPING.recovering();
    measures::ships_log(mark.clone());
    // Set once the claim is held; the archive writes nothing before it.
    let claimed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    last_records(&mark, &claimed);
    let claiming = Arc::clone(&claimed);
    let folder = dir.to_path_buf();
    let opening = std::thread::Builder::new()
        .name("shipping".into())
        .spawn(move || -> Result<(), Refusal> {
            // R18: a test's forced panic on this thread, before the claim (`tests/serve.rs`); a debug build's only.
            #[cfg(debug_assertions)]
            if std::env::var_os("WORLDD_TEST_PANIC_SHIPPING").is_some() {
                panic!("WORLDD_TEST_PANIC_SHIPPING");
            }
            // Only a store that does not answer is waited for. Any other refusal (`restart-gap`, another machine's
            // claim, a record that does not decode) ends the process by name, as before R17: serving on with no claim
            // would number new records over ones already off the machine.
            let (shipper, held) =
                until_answered("shipping", &measures::SHIPPING, || patiently(&claim))
                    .unwrap_or_else(|e| refused_at_start(e));
            // The claim is held: the archive may write, and the backup of the world's stores.
            own.set(held.token, held.epoch, &folder);
            claiming.store(true, std::sync::atomic::Ordering::SeqCst);
            records.from = held.from;
            // R18: the shipper stopping while the world runs (a panic, or a refused push such as `ship-gap`) would
            // freeze its marks, so it ends the process by name. Only its last flush, once the records' sender is
            // dropped as the world ends, is said and passed over.
            match shipper
                .run(records)
                .unwrap_or_else(|e| refused_at_start(e))
                .join()
            {
                Err(panic) => shipping_panicked(panic.as_ref()),
                Ok(Err(e)) if !ending.load(std::sync::atomic::Ordering::SeqCst) => {
                    refused_at_start(e)
                }
                Ok(Err(e)) => {
                    let _ = writeln!(
                        std::io::stderr(),
                        "worldd: the shipper's last flush: {}",
                        refusal(e)
                    );
                }
                Ok(Ok(_)) => {}
            }
            Ok(())
        })
        .map_err(|e| e.to_string())?;
    // R18: a panic on the shipping thread ends the process by name; its refusals already do (`refused_at_start`).
    sim::threads::at_start("shipping-end", move || {
        if let Err(panic) = opening.join() {
            shipping_panicked(panic.as_ref());
        }
    })?;
    let mut based = false;
    let mut archive_base = 0;
    let again = Again::new(
        Under {
            store: store.clone(),
            prefix,
        },
        dir.join("history"),
        built.header.stored().to_vec(),
    )
    .claimed(still_ours)
    .copying();
    let mut archive_floor = None;
    let mut origin = None;
    let handover = Handover::new(ARCHIVE_WINDOW);
    let feed = |rx, based, base, cut| Feed {
        rx,
        handover: Arc::clone(&handover),
        log: LogReader {
            path: dir.join("log"),
            at: None,
        },
        based,
        base,
        cut,
        place: Place::default(),
        latest: None,
    };
    // What makes the latest minutes while an archiver makes the rest again (`latest.rs`).
    let latest = {
        let (closed, kept) = (closed_kinds.clone(), kept.clone());
        |text| Latest {
            log: dir.join("log"),
            handover: Arc::clone(&handover),
            checkpoints: dir.join("checkpoints"),
            end,
            header: built.header.clone(),
            closed,
            kept,
            text,
        }
    };
    let archive = if let Some(base) = fork_base {
        // The opened archive's base is this one: `fork_archive_base` read the stored head's base, as the open does.
        based = true;
        archive_base = base.record;
        let (store, header, words) = (store.clone(), built.header.clone(), Arc::clone(&text));
        let claimed = Arc::clone(&claimed);
        // Until the archive's head is in the store, a start reads this base from the folder's first checkpoint, so that
        // one stays (#10936).
        let from = sim::checkpoint::First::default();
        origin = Some(from.clone());
        let latest = latest(Some(Arc::clone(&text)));
        let mut opens = asking(again.clone(), move || {
            // Its open makes the history again: the lists say first what they may not tell of, in the folder too.
            let edge = |store: &Again, found| {
                store.known()?;
                Ok(latest.starts(found))
            };
            let mut a = Archiver::open_based_keeping(
                again.clone(),
                "",
                &base,
                words.redactions(),
                closed_kinds.clone(),
                kept.clone(),
                Some(&edge),
            )?;
            from.let_go();
            archive_bridge(&store, &mut a, &header, first)?;
            if a.source_base() != base.record {
                return Err(Refusal {
                    name: "archive-base-mismatch",
                    detail: "opened archive base differs".into(),
                });
            }
            again.put("header", header.stored(), When::Absent)?;
            again.restore_public()?;
            Ok(a)
        });
        let open = move || {
            held(&claimed);
            opens()
        };
        let (tx, rx) = channel();
        let closed = Arc::new(std::sync::atomic::AtomicU64::new(archive_base));
        archive_floor = Some(crate::compactor::Archive::Records(Arc::clone(&closed)));
        let publish = move |n| closed.store(n, std::sync::atomic::Ordering::Relaxed);
        report(
            "the archiver",
            || measures::ARCHIVE.stopped("panicked"),
            archiving(
                open,
                feed(rx, true, archive_base, 0),
                Arc::clone(&text),
                publish,
                &STREAM_RETRY_MS,
                &ARCHIVE_ANEW_MS,
            )?,
        )?;
        Some(tx)
    } else if let Some(kind) = built
        .header
        .kinds
        .iter()
        .find(|k| k.as_str().starts_with("souls:place@"))
        .cloned()
    {
        // R17: its open reads the store (the header, the bundle index, the public history), so it runs on the
        // archiver's thread as a fork's does; parts wait in `rx` meanwhile, in order.
        // It writes nothing before the world's claim is held. At the world's start a history that does not fit together
        // ends the process by name, as before R17; what may pass is tried again ([`begins_anew`]), and once the archive
        // has been open no refusal of it ends the world (#9833).
        let (header, claimed) = (built.header.clone(), Arc::clone(&claimed));
        let latest = latest(None);
        let mut opens = asking(again.clone(), move || {
            again.put("header", header.stored(), When::Absent)?;
            let a = Archiver::open(again.clone(), "", &header, zone, kind.clone())?
                .keeping_fields(closed_kinds.clone(), kept.clone());
            again.restore_public()?;
            Ok(a)
        });
        let mut opened = false;
        let open = move || {
            held(&claimed);
            match opens() {
                Err(e) if !opened && !begins_anew(&e) => refused_at_start(e),
                a => {
                    opened |= a.is_ok();
                    a
                }
            }
        };
        let (tx, rx) = channel();
        let mut feed = feed(rx, false, 0, parts_from);
        feed.latest = Some(latest);
        let parts = Arc::new(crate::compactor::Parts::new(parts_from));
        let reach = Arc::clone(&parts);
        let publish = move |n| reach.durable.store(n, std::sync::atomic::Ordering::Relaxed);
        archive_floor = Some(crate::compactor::Archive::Parts(parts));
        report(
            "the archiver",
            || measures::ARCHIVE.stopped("panicked"),
            archiving(
                open,
                feed,
                Arc::clone(&text),
                publish,
                &STREAM_RETRY_MS,
                &ARCHIVE_ANEW_MS,
            )?,
        )?;
        Some(tx)
    } else {
        None
    };
    let mut off = Off {
        ship,
        to_ship,
        archive,
        handover,
        parts: parts_from,
        based,
        archive_base,
        mark,
        floor: archive_floor,
        origin,
    };
    // Every record to both: the shipper passes over those under its claim's start, which it learns on its own thread.
    log.each_from(first, &mut |record, bytes| {
        off.take(record, bytes, recorder::is_input(bytes));
        Ok(true)
    })
    .map_err(refusal)?;
    let with = directoryd::backup::With {
        may: Some(may),
        since: Some(since),
        ..Default::default()
    };
    Ok((off, with))
}
