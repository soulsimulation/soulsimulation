//! Edits in line: whose turn it is, what is checked beside the tick, and what comes back.

use super::*;

/// The edit checker's queue (S10): each job goes with the tick whose bodies it is checked against, the newest tick
/// whose snapshot point has passed ([`EditQueue::offered`]), so the checker never checks it on older bodies, and waits
/// only when the snapshot it has is older than that. In lockstep (S10c) it is the tick running as the job is sent
/// ([`EditQueue::running`]): a job sent before that tick's snapshot point waits for it, so it reads that tick's bodies
/// in every run, never the last tick's or this one's by how far the clock has got.
///
/// Dropped as the clock thread ends, for any reason: the checker is woken and refuses what it waits on.
pub(super) struct EditQueue {
    pub(super) tx: Sender<(u64, CheckJob)>,
    /// The most ids each building kind's place mints with its parts (#5006, `buildsafe::ids_most`): reserved at intake.
    pub(super) parts: BTreeMap<String, u64>,
    pub(super) walkers: Arc<buildsafe::Moving>,
    /// The newest tick whose snapshot point (the commit's end, `offer_map`) has passed.
    pub(super) offered: std::cell::Cell<u64>,
    /// Lockstep, in a world with bodies: the tick running (or last run, between ticks). `None` otherwise.
    pub(super) running: Option<std::cell::Cell<u64>>,
    /// #8822: lockstep, the jobs sent this tick, held until its copy is out and sent then ([`Clock::sent_at_end`]):
    /// sent at once, a job's wait for a copy at its version or later could meet the copy out or this tick's, by the
    /// threads' race. `None` on the live clock, where a job goes at once, as before.
    pub(super) held: Option<std::cell::RefCell<Vec<(u64, CheckJob)>>>,
    /// Whether the checker's thread is known to be gone ([`Event::EditsGone`], or a held job it could not take): a
    /// job given after is handed back at once, as `Sender::send` hands it back, and refused by name at intake
    /// ([`EDIT_NO_CHECKER`]). Held, a job is never sent at its intake, so the channel cannot say so there (#8822).
    pub(super) gone: std::cell::Cell<bool>,
    /// The edits, undos and redos on the checker's thread, waiting or being checked (#5216): at most
    /// [`EDITS_WAITING_MOST`].
    pub(super) waiting: std::cell::Cell<usize>,
    /// The jobs that make the walkers a new map, each in its turn (#10418).
    pub(super) turns: std::cell::RefCell<Turns>,
}

/// #10418: the jobs that make the walkers a new map: edits and undos, set-downs, pick-ups and crews' parts of what
/// walkers go round. Such a map is made from the one the world has as its job begins, and is good for that one alone. Made
/// side by side, all but the first written would be lost: in a busy world no large edit ever got through, however often
/// it was sent. So they wait here, and one map is made at a time: the next once the clock has written or refused what
/// came back with the last, on the bodies and the ground as that tick leaves them ([`Clock::map_turn`]). Set-downs and
/// pick-ups that would go one after another share one ([`several`]). What makes no map (a cup set on a table) does not
/// wait here.
///
/// What ends something goes before what begins something: a Soul stands with a thing in its hands until it is set down, a
/// crew holds its part up until that is seated. Nobody waits for ever: [`PASS_MOST`] says how many go before one.
#[derive(Default)]
pub(super) struct Turns {
    pub(super) line: std::collections::VecDeque<InLine>,
    /// What is with the checker's thread, each by what it comes back as, and when it went there.
    pub(super) out: Vec<Turn>,
    pub(super) since: Micros,
    /// How many of the next share one map at most, when not all that could ([`several`]): 1, the next goes alone.
    pub(super) most: Option<usize>,
    /// Whether the last map asked for was one of these, not an owed one ([`owed_map`]): the two take turns.
    pub(super) last: bool,
    /// Each crew whose take was found beside another crew that raises a part ([`Clock::held_up_beside`]), and that other.
    pub(super) beside: BTreeMap<Id, Id>,
    /// What the one with the checker's thread puts down ([`CheckJob::lands`]), and the crew whose part it is.
    pub(super) lands: Vec<Effect>,
    pub(super) crew: Option<Id>,
}

/// A job in the line of [`Turns`].
pub(super) struct InLine {
    pub(super) job: CheckJob,
    /// Whether it ends something.
    pub(super) ends: bool,
    /// How many went before it that came after it; before an edit, once it is the first of the edits, how many went at
    /// all.
    pub(super) passed: usize,
}

/// What a job that makes the walkers a new map comes back as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Turn {
    Edit(Id),
    Undo(Id),
    SetDown(Id),
    Held(Id),
    /// By its act, or by its crew when no act asked for it.
    Part(Id),
}

impl Turn {
    /// The act it is made for.
    pub(super) fn act(self) -> Id {
        match self {
            Turn::Edit(id) | Turn::Undo(id) => id,
            Turn::SetDown(id) | Turn::Held(id) | Turn::Part(id) => id,
        }
    }

    /// A crew's part `r`.
    pub(super) fn part(r: &crate::assembly::Ready) -> Turn {
        Turn::Part(r.answer_intent().unwrap_or(r.activity))
    }
}

/// How many go before one that waits in the line, at most (#10418): before the first edit, those that stood there already
/// too, so a creator's turn comes within a second or two in any crowd; before any other, those that came after it. One
/// that waited so goes before all but such an edit.
pub(super) const PASS_MOST: usize = 10;

impl Turns {
    /// The next in the line: the first edit, or else the first other, that [`PASS_MOST`] went before; else the first
    /// that ends something; else the first. A take found beside another crew stands where it is, and is not tried, while
    /// that one is among those `raising` a part or has one in the line to be put in its place: it would only make a map
    /// for nothing.
    ///
    /// `shares`: only one that can share a map with those picked before it, when the next is one.
    pub(super) fn pick(&mut self, raising: &[Id], shares: bool) -> Option<CheckJob> {
        use crate::assembly::Step;
        let part = |w: &InLine| match &w.job {
            CheckJob::Part(job) => Some((job.0.activity, job.0.step)),
            _ => None,
        };
        let (line, beside) = (&self.line, &mut self.beside);
        let put = |crew: Id| {
            line.iter()
                .filter_map(part)
                .any(|(a, s)| a == crew && s.seating())
        };
        beside.retain(|_, other| raising.contains(other) || put(*other));
        let stands = |w: &InLine| {
            part(w).is_some_and(|(crew, step)| step == Step::Taken && beside.contains_key(&crew))
        };
        let first = |is: &dyn Fn(&InLine) -> bool| line.iter().position(|w| !stands(w) && is(w));
        let late = |w: &InLine| w.passed >= PASS_MOST;
        let edit = first(&|w| w.job.edits());
        let at = first(&|w| late(w) && w.job.edits())
            .or_else(|| first(&late))
            .or_else(|| first(&|w| w.ends))
            .or_else(|| first(&|_| true))?;
        if shares && !self.line[at].job.shares() {
            return None;
        }
        for (k, w) in self.line.iter_mut().enumerate() {
            let counts = if w.job.edits() {
                edit == Some(k)
            } else {
                k < at
            };
            w.passed += usize::from(counts);
        }
        Some(self.line.remove(at)?.job)
    }

    /// What the crews' parts in the line and with the checker's thread put down ([`CheckJob::lands`]).
    pub(super) fn lands(&self) -> impl Iterator<Item = &Effect> {
        let line = self.line.iter().filter_map(|w| w.job.lands());
        line.chain([&self.lands]).flatten()
    }

    /// Whether act `id` waits here: `None` in the line, or since when with the checker's thread.
    pub(super) fn waits(&self, id: Id) -> Option<Option<Micros>> {
        if self.out.iter().any(|t| t.act() == id) {
            return Some(Some(self.since));
        }
        let its = |w: &InLine| w.job.turn().is_some_and(|t| t.act() == id);
        self.line.iter().any(its).then_some(None)
    }
}

/// #10418: what is back with a new map of the walkers' in a tick that writes none ([`Clock::ways_first`]), by the list
/// it goes back to.
#[derive(Default)]
pub(super) struct MapsKept {
    pub(super) edited: Vec<EditBack>,
    pub(super) undone: Vec<(Id, Result<crate::undo::Checked, Refused>)>,
    pub(super) worn: Vec<(WearRequest, R<sim::mover::Body>)>,
    pub(super) set_down: Vec<(Id, Result<SetDownChecked, Told>)>,
    pub(super) held: Vec<(Id, R<Option<buildsafe::PreparedMaps>>)>,
    pub(super) several: Option<several::Several>,
    pub(super) seated: Vec<PartChecked>,
    pub(super) owed: Vec<owed_map::Back>,
}

/// What the crews' parts among `parts` write that are checked and not only probed.
pub(super) fn crews_effects(parts: &[PartChecked]) -> impl Iterator<Item = &Effect> {
    let written =
        |(r, checked, _): &&PartChecked| checked.is_ok() && r.step != crate::assembly::Step::Probe;
    parts.iter().filter(written).flat_map(|(r, ..)| &r.effects)
}

/// #10418: an open edit, undo or redo, to be asked again when the world went on while it was looked at.
pub(super) struct Again {
    /// The edit as it was sent, with its reserved ids and where they end. Shared with the checker's thread, which works on
    /// a copy of its own. None for an undo or a redo: what it was found from comes back with its check.
    pub(super) edit: Option<(Arc<Sent>, Minter, u64)>,
    /// How often it was looked at again whole, and how often only the bodies about it were placed again.
    pub(super) whole: u32,
    pub(super) placed: u32,
}

/// What a crew that asks to raise a part is told when another beside it raised one all the while (#10418).
pub(super) const HELD_UP_BESIDE: &str =
    "a crew beside it raises a part, and that is put in its place first; next: ask again";

/// How many ticks a new map of the walkers' waits, at most, for the ways asked for on the last one (#10418): a second.
/// They take two when they are found within a tick.
pub(super) const WAYS_FIRST: i64 = 20;

/// How often an edit or an undo is looked at again, whole, because the walkers' map changed meanwhile (#10418).
pub(super) const LOOKED_AGAIN: u32 = 3;

/// How often the bodies about it are placed again because they walked on, came or went: some three seconds of ticks.
pub(super) const PLACED_AGAIN: u32 = 60;

/// The most creator's edits, undos and redos among them (#10197), that may be on the edit checker's thread at once,
/// waiting or being checked (#5216). The checker is one thread, and an edit is kept open [`EDIT_ANSWERED_WITHIN`] (8 s,
/// a bulk edit [`Config::deadline`], 10 s): a longer line could not all be answered in time when one check is slow, and
/// each would end `act.timed-out` only at its deadline. An edit sent while that many wait is refused at once, by
/// [`EDIT_BUSY`], and is sent again. `edit_check` in `health.json` has the line's length, this limit and the edits
/// refused by it.
pub(super) const EDITS_WAITING_MOST: usize = 8;

/// An edit sent while [`EDITS_WAITING_MOST`] edits are on the checker's thread (#5216).
pub(super) const EDIT_BUSY: &str = "edit.checker-busy";

/// How long a creator's edit, undo or redo stays open from its arrival, world time µs (#6285): 2 s inside the 10 s
/// the creator's client waits for its answer (the soul client's `EDIT_WITHIN`, `src/daemon/ops-creator.mjs`; a bulk
/// edit, over [`INTENT_MOST`], is waited for 120 s and keeps the act's deadline). An edit whose check is still waiting
/// or running then is refused `act.timed-out` while its creator still listens, and its check, when it comes back, is
/// dropped: never committed after its creator was told it was not. At the act's own 10 s both ended together, and the
/// refusal went to nobody: the edit was lost with no reason given.
pub const EDIT_ANSWERED_WITHIN: Micros = 8_000_000;

/// #9477: how long past its deadline a crew's set-down whose load is on its way down is waited for. The way down takes
/// a second or two; one still held up then (another load below, a body where it would rest) is answered
/// `carry-setting-down`, and the world brings the load down when it can ([`engine::Engine::world_sets_down`]).
pub(super) const DOWN_LATE: Micros = 5_000_000;

/// What the Soul of such a set-down is told.
pub(super) const DOWN_LATE_NEXT: &str = "the load is still on its way down, held up past the act's deadline; the world brings it \
    down when it can, without this act; next: look what is under it, and where it lies, before you ask more of this crew";

/// How long an act stays open from its arrival when its expiry is later: a creator's edit, undo or redo (`edit`) at
/// most [`EDIT_ANSWERED_WITHIN`], any other act the world's `deadline`.
pub(super) fn open_for(edit: bool, deadline: Micros) -> Micros {
    if edit {
        deadline.min(EDIT_ANSWERED_WITHIN)
    } else {
        deadline
    }
}

impl Drop for EditQueue {
    fn drop(&mut self) {
        self.walkers.close();
    }
}

impl EditQueue {
    // The job comes back whole when the checker is gone, as `Sender::send` gives it.
    #[allow(clippy::result_large_err)]
    pub(super) fn send(&self, job: CheckJob) -> Result<(), std::sync::mpsc::SendError<CheckJob>> {
        // A job that reads the bodies: the next snapshot point builds them.
        if matches!(
            job,
            CheckJob::SetDown(_) | CheckJob::Make(_) | CheckJob::Part(_)
        ) {
            self.walkers.want();
        }
        self.sent(job)
    }

    /// `job` to the checker's thread, to be checked on the newest bodies built or, in lockstep, on this tick's.
    #[allow(clippy::result_large_err)]
    pub(super) fn sent(&self, job: CheckJob) -> Result<(), std::sync::mpsc::SendError<CheckJob>> {
        let need = self
            .running
            .as_ref()
            .map_or(self.offered.get(), std::cell::Cell::get);
        if self.gone.get() {
            return Err(std::sync::mpsc::SendError(job));
        }
        match &self.held {
            Some(held) => held.borrow_mut().push((need, job)),
            None => self.tx.send((need, job)).map_err(|e| {
                self.gone();
                std::sync::mpsc::SendError(e.0.1)
            })?,
        }
        Ok(())
    }

    /// The snapshot that a newer one took the place of, to be let go of by the checker's thread (#10541).
    pub(super) fn done_with(&self, was: Option<Arc<buildsafe::BodySnapshot>>) {
        if let Some(was) = was {
            let _ = self.sent(CheckJob::Spent(vec![Box::new(was)]));
        }
    }

    /// `job`, which makes the walkers a new map, to the line of those that do (#10418): behind them, or before them when
    /// it had its turn already and is asked `again`. Whether it `ends` something says who goes first ([`Turns`]).
    #[allow(clippy::result_large_err)]
    pub(super) fn in_turn(
        &self,
        job: CheckJob,
        again: bool,
        ends: bool,
    ) -> Result<(), std::sync::mpsc::SendError<CheckJob>> {
        if self.gone.get() {
            return Err(std::sync::mpsc::SendError(job));
        }
        let mut turns = self.turns.borrow_mut();
        let new = InLine {
            job,
            ends,
            passed: 0,
        };
        match again {
            true => turns.line.push_front(new),
            false => turns.line.push_back(new),
        }
        Ok(())
    }

    /// The checked edit or undo `job` back to the checker's thread with its maps, only its bodies to be placed again: its
    /// turn goes on (#10418).
    pub(super) fn turn_goes_on(&self, job: CheckJob) -> bool {
        let turn = job.turn();
        let sent = self.sent(job).is_ok();
        if sent {
            self.turns.borrow_mut().out = turn.into_iter().collect();
            self.waits_one_more();
        }
        sent
    }

    /// An edit or an undo was taken: it waits until it is back, an edit as one `Event::Edited`, an undo as one
    /// `Event::Undone` ([`EditQueue::back`]).
    pub(super) fn waits_one_more(&self) {
        self.waiting.set(self.waiting.get() + 1);
        measures::EDIT_CHECKS.waiting(self.waiting.get(), EDITS_WAITING_MOST);
    }

    /// A job came back as `turn`: the next one's turn, once the clock has taken what it brought.
    pub(super) fn turn_over(&self, turn: Turn) {
        let mut turns = self.turns.borrow_mut();
        if turns.out.contains(&turn) {
            turns.out.clear();
            turns.lands.clear();
            turns.crew = None;
        }
    }

    /// Whether a new map for the walkers is being made for one of the line, and whether one waits there.
    pub(super) fn maps_asked(&self) -> (bool, bool) {
        let turns = self.turns.borrow();
        (!turns.out.is_empty(), !turns.line.is_empty())
    }

    /// The checker's thread is gone: nothing waits on it, and the next edit is refused by that name
    /// ([`EDIT_NO_CHECKER`]), not by the line's.
    pub(super) fn gone(&self) {
        self.gone.set(true);
        self.waiting.set(0);
        let mut turns = self.turns.borrow_mut();
        turns.out.clear();
        turns.lands.clear();
        turns.crew = None;
        measures::EDIT_CHECKS.waiting(0, EDITS_WAITING_MOST);
    }

    /// #8822: lockstep, the jobs held this tick sent, in the order given: how many the checker's thread, gone, could
    /// not take.
    pub(super) fn send_held(&self) -> usize {
        let held = self.held.as_ref().map(|h| h.take()).unwrap_or_default();
        let mut lost = 0;
        for job in held {
            if self.tx.send(job).is_err() {
                self.gone();
                lost += 1;
            }
        }
        lost
    }

    /// An edit's or an undo's check came back from the checker's thread.
    pub(super) fn back(&self) {
        self.waiting.set(self.waiting.get().saturating_sub(1));
        measures::EDIT_CHECKS.waiting(self.waiting.get(), EDITS_WAITING_MOST);
    }

    /// Whether the checker's thread has as many edits as it may ([`EDITS_WAITING_MOST`]).
    pub(super) fn full(&self) -> bool {
        self.waiting.get() >= EDITS_WAITING_MOST
    }
}

impl CheckJob {
    /// Whether it is a creator's edit, undo or redo.
    pub(super) fn edits(&self) -> bool {
        matches!(self, CheckJob::Edit(..) | CheckJob::Undo(_))
    }

    /// What a crew's part puts down at a place that nobody looks at again as it is written.
    pub(super) fn lands(&self) -> Option<&Vec<Effect>> {
        match self {
            CheckJob::Part(job) if job.0.step.keeps_its_place() => Some(&job.0.effects),
            _ => None,
        }
    }

    /// The crew whose part it is, or the build that the world does a step for.
    pub(super) fn crew(&self) -> Option<Id> {
        match self {
            CheckJob::Part(job) => Some(job.0.activity),
            _ => None,
        }
    }

    /// What it comes back as, for one that makes the walkers a new map ([`Turns`]).
    pub(super) fn turn(&self) -> Option<Turn> {
        Some(match self {
            CheckJob::Edit(id, ..) => Turn::Edit(*id),
            CheckJob::Reprepare(job) => Turn::Edit(job.0),
            CheckJob::Undo(job) => Turn::Undo(job.0),
            CheckJob::PlaceUndo(job) => Turn::Undo(job.0),
            CheckJob::SetDown(a) => Turn::SetDown(a.id),
            CheckJob::Held(job) => Turn::Held(job.0),
            CheckJob::Part(job) => Turn::part(&job.0),
            _ => return None,
        })
    }
}

/// An edit as it was sent, what it says stands here already of the file it brings in (#11065), and what it puts through
/// other things on purpose (#11654).
pub(super) struct Sent {
    pub(super) edit: Edit,
    pub(super) stood: Option<edit::Stood>,
    pub(super) through: edit::Through,
}

impl std::ops::Deref for Sent {
    type Target = Edit;

    fn deref(&self) -> &Edit {
        &self.edit
    }
}

pub(super) enum CheckJob {
    Edit(Id, Arc<Sent>, Minter, u64),
    /// A creator's undo or redo (#3694): the asker, whether a redo, and what the clock's history previewed.
    Undo(Box<(Id, Actor, bool, sim::edit::undo::Preview)>),
    /// A Soul's set-down (#3604).
    SetDown(crate::setdown::Ask),
    /// A form's things made where its body stands (#6520), by its run's cursor.
    Make(Box<(acts::MakeKey, crate::setdown::MakeAsk)>),
    /// #7820: a form run's entries that move a thing walkers go round, by intent, with the replica's version when they
    /// were held: the walkers' maps prepared from them.
    Held(Box<(Id, Vec<Effect>, u64)>),
    /// #10418: several set-downs and pick-ups of the line, in its order, to share one map ([`several`]).
    Several(Vec<CheckJob>),
    /// A crew's take or seating (0.135 A2), with the replica's version when it was written.
    /// With when it was sent (#9568).
    Part(Box<(crate::assembly::Ready, u64, check_times::Times)>),
    /// #9369: the walkers' map of a load already let go where it lies.
    Owed(Box<owed_map::Ask>),
    Wear(Box<WearRequest>),
    /// B12b: the same checked edit back, an affected body having walked out of its prepared triangle; placed again
    /// on its kept surfaces as the bodies stand now, nothing else prepared again.
    Reprepare(Box<(Id, Checked, Vec<sim::controller::BuildBasis>)>),
    /// The same for an undo or a redo (#10418).
    PlaceUndo(Box<(Id, crate::undo::Checked, Vec<sim::controller::BuildBasis>)>),
    /// The same for an owed map (#9369): its bodies only walked on.
    PlaceOwed(Box<(owed_map::Back, Vec<sim::controller::BuildBasis>)>),
    /// B12b: kept surfaces the clock is done with, dropped here rather than on the clock.
    Release(Vec<sim::walk::town::RebindSurfaces>),
    /// #10197: edits and undos that are over, written or not, with the ground they were judged on, dropped here for the
    /// same reason: in a world 4 km a side that takes 9 to 15 ms. Nothing reads them again.
    Spent(Vec<Box<dyn Send>>),
    /// #7688: the world's places after an edit or its undo, and the things it touched: the place classes judged again.
    PlaceClasses(Box<(Vec<sim::slots::PlaceAt>, BTreeSet<Id>)>),
}

#[derive(Clone, PartialEq)]
pub(super) struct WearRecord {
    pub(super) kind: Name,
    pub(super) parent: Option<Id>,
    pub(super) slot: Option<u64>,
    pub(super) audience: Audience,
    pub(super) fields: BTreeMap<u64, Value>,
}

pub(super) fn wear_record(copy: &Replica, body: Id) -> Result<WearRecord, &'static str> {
    let n = copy
        .tree()
        .handle(body)
        .and_then(|h| copy.tree().node(h))
        .ok_or("intent.no-body")?;
    Ok(WearRecord {
        kind: n.kind().clone(),
        parent: n.parent(),
        slot: n.slot(),
        audience: n.audience(),
        fields: n.fields().clone(),
    })
}

pub struct WearRequest {
    pub(super) id: Id,
    pub(super) version: u64,
    pub(super) ground: Id,
    pub(super) map: Arc<sim::ground::Versions>,
    pub(super) surfaces: sim::walk::town::Basis,
    pub(super) basis: sim::controller::BuildBasis,
    pub(super) record: WearRecord,
    pub(super) preset: skills::wear::Preset,
}

impl WearRequest {
    pub(super) fn check(&self, copy: &Replica) -> R<sim::mover::Body> {
        let error = |name| Refusal {
            name,
            detail: String::new(),
        };
        if copy.version() < self.version
            || wear_record(copy, self.basis.moved.id).map_err(error)? != self.record
        {
            return Err(error("body-change-stale"));
        }
        let mut old = self.basis.build;
        // On the ground the town keeps cut for the class (#5540): a creator's edit waits behind this check, and
        // preparing Eden's whole open ground for it took seconds.
        let size = self.preset.build.size;
        let square = |i, j| self.surfaces.open_patch(size, (i, j));
        sim::ground::sizes::change_size_on(
            copy.tree(),
            (self.ground, &square),
            self.basis.moved.pose.frame.node,
            self.basis.moved.id,
            self.basis.moved.pose.position,
            &mut old,
            self.preset.build.size,
        )?;
        let surface = self.surfaces.surface(
            self.preset.build.size,
            self.basis.moved.pose.frame.node,
            self.ground,
        )?;
        let mut moved = surface.place_built(
            self.basis.moved.id,
            self.basis.moved.pose.frame,
            self.basis.moved.pose.position,
            self.basis.moved.pose.orientation,
            self.preset.build,
        )?;
        moved.linear = self.basis.moved.linear;
        Ok(moved)
    }
}

/// Refuses a change of body that would shut its wearer in: from where it stands the body it has walks to the open ground,
/// and the one asked for finds every way there too narrow somewhere. The fit check before asks only for a way out of the
/// room. Whoever is shut in already, or whose ground is not known, is not held to it, nor is anybody on the open ground.
pub(super) fn shut_in(town: &sim::walk::town::Town, w: &WearRequest) -> R<()> {
    let at = &w.basis.moved.pose;
    let (old, new) = (w.basis.build.size, w.preset.build.size);
    let out = |size| town.walks_out(size, at.frame.node, at.position);
    if new == old || out(new) != Some(false) || out(old) != Some(true) {
        return Ok(());
    }
    Err(Refusal {
        name: "size-no-way-out",
        detail: format!(
            "as {} ({} mm wide) you would be shut in here: every way to the open ground from this place is too narrow \
             for that body somewhere. You stay as you are. Walk out first, then wear it there",
            w.preset.build.size.name(),
            2 * w.preset.build.size.radius_mm()
        ),
    })
}

/// An edit planned off the clock, and the Souls' bodies its commit is judged against (G2's rule, G1c).
pub(super) type Checked = (
    Planned,
    Vec<Who>,
    BTreeMap<Id, replica::kinds::sizes::Size>,
    Minter,
    Option<buildsafe::PreparedMaps>,
    crate::edit_places::Projection,
    (Vec<String>, Option<engine::Physical>),
    // What its answer says beside: what became of the state values that their fields do not take
    // ([`crate::state_values`]), what the edit shuts off ([`crate::shuts`]), and what opens nothing
    // ([`crate::opens_nothing`]).
    Option<crate::undo::said::Said>,
);

/// An edit back from the checker: checked, or refused; and what can be sent instead of one refused for a thing that would
/// stand through another ([`Planned::instead`], #11587).
pub(super) type EditBack = (Id, Result<Checked, Refused>, Option<NextStep>);

/// The receipt of an edit, an undo or a redo that made `entries` and `names`: with what is `said` of it beside, when there
/// is something to say.
pub(super) fn edit_receipt(
    (actor, sequence, intent): (Actor, u64, Id),
    entries: Vec<u64>,
    names: BTreeMap<u64, Id>,
    said: Option<crate::undo::said::Said>,
) -> Answer {
    match said {
        Some(said) => Answer::ReceiptLeft {
            actor,
            sequence,
            intent,
            entries,
            names,
            left: said.left,
            words: said.words,
            stays: said.stays,
            went: said.went,
            next: said.next,
        },
        None => Answer::Receipt {
            actor,
            sequence,
            intent,
            entries,
            names,
        },
    }
}

/// `brought`, what became of an edit's state values ([`crate::state_values`]), as its receipt says it.
pub(super) fn values_brought(brought: Option<String>) -> Option<crate::undo::said::Said> {
    let brought = brought.map(|words| (crate::state_values::BROUGHT, words));
    crate::undo::said::and(None, brought)
}

/// Only creator records affect this projection. Empty activity and release pins are independent.
pub(crate) fn definition_basis(tree: &replica::tree::Tree) -> Vec<String> {
    use replica::kinds::defined;
    tree.children(tree.root())
        .unwrap_or_default()
        .iter()
        .filter_map(|h| {
            let n = tree.node(*h)?;
            if !defined::is_definition(n.kind().as_str())
                || !matches!(n.fields().get(&defined::ENTRY),Some(Value::Bytes(b)) if !b.is_empty())
            {
                return None;
            }
            defined::named(n.fields()).map(str::to_owned)
        })
        .collect()
}

/// The world node's sky in the running tick (E6, #3369): its three timers on K9's due list, each fired at its due time
/// by the tick that holds it, and each fire's entries written on the world node.
pub(super) struct Heavens {
    pub(super) daylight: Daylight,
    /// The world node's timers: `souls:light`, `souls:day`, `souls:weather`.
    pub(super) due: DueList,
    /// Each timer's id now, by name: a fire clears it and sets the next.
    pub(super) timers: BTreeMap<Name, Id>,
    pub(super) mint: Minter,
    /// A first start writes the settings and the first light, date and weather at its first tick.
    pub(super) first: bool,
}

/// The scope the sky's timer ids are minted in.
const SKY_TIMERS: Scope = Scope([0xe6; 16]);

impl Heavens {
    /// The sky of `replica`'s world node: its settings as the node holds them (a restart rebuilds the due list from
    /// the timers the tree holds), else `new`'s, written at the first tick; `None` with neither.
    pub(super) fn of(
        replica: &Replica,
        new: Option<daylight::Config>,
        replace: bool,
    ) -> Option<Heavens> {
        let tree = replica.tree();
        let root = tree.node(tree.root())?;
        let world = root.id();
        // #8250: a real-time world whose node holds another calendar than its start configures takes the configured one
        // (`daylight::settle`); its old sky timers are cleared by the first tick's writes, not fired.
        // A stand-in calendar (#8253, `replace` false) never replaces a stored one.
        let (cfg, first) = daylight::settle(daylight::Config::read(root.fields()), new, replace)?;
        let names = [sky::T_LIGHT, sky::T_DAY, sky::T_WEATHER];
        let mut due = DueList::new();
        let mut timers = BTreeMap::new();
        let mut mint = Minter::new(SKY_TIMERS);
        for (id, t) in tree.timers() {
            if t.node == world && names.contains(&t.name.as_str()) {
                if !first {
                    let _ = due.set(Timer {
                        node: world,
                        id: *id,
                        due: t.due,
                        name: t.name.clone(),
                    });
                }
                timers.insert(t.name.clone(), *id);
                if id.scope() == SKY_TIMERS {
                    mint.past(id.counter());
                }
            }
        }
        Some(Heavens {
            daylight: Daylight::new(cfg, world),
            due,
            timers,
            mint,
            first,
        })
    }
}

/// Whether `part` sets one of the creator's weather fields or E6's next weather change (`sim::edit::weather::FIELDS`,
/// `sky::F_WEATHER_NEXT`): an undo or redo of a creator's weather, after which E6 takes the weather back.
pub(super) fn sets_weather(part: &Part) -> bool {
    part.effects.iter().any(|e| match &e.body {
        Body::Changes(cs) => cs.iter().any(|c| {
            matches!(&c.change, Change::Set { field, .. } | Change::Rows { field, .. }
                if *field == sky::F_WEATHER_NEXT || sim::edit::weather::FIELDS.contains(field))
        }),
        _ => false,
    })
}

/// #8271: the first counter of a check-only edit's ids: half the counters an id may have, far past any the world
/// gives (its own count from 1, one per intent and new thing).
pub const CHECK_IDS: u64 = replica::ids::COUNTER_LIMIT / 2;

fn edit_names(edit: &Edit) -> u64 {
    edit.ops
        .iter()
        .filter(|op| {
            matches!(
                op,
                edit::Op::Place { .. } | edit::Op::Doorway { .. } | edit::Op::Link { .. }
            )
        })
        .count() as u64
}

/// A newer worker copy can have more peers than intake saw. Never plan a
/// generated link with a counter the clock could already have given away.
pub(super) fn check_reservation(edit: &Edit, start: &Minter, end: u64) -> Result<(), Refused> {
    let needed = start
        .next()
        .checked_add(edit_names(edit))
        .ok_or_else(|| Refused {
            op: None,
            name: "edit.ids-exhausted",
            detail: "the generated names exceed the counter range".into(),
        })?;
    if needed > end {
        return Err(Refused {
            op: None,
            name: "edit.stale",
            detail: "the expanded edit needs more names than reserved".into(),
        });
    }
    Ok(())
}

/// Reserves only existing creator name counters at recorded intake; the live counter never rewinds. `parts` more are
/// reserved for the parts placed buildings bring, which the edit checker adds to the edit (#5006,
/// `buildsafe::with_buildings`, at most `buildsafe::parts_ids`), so no later intent or edit is given one of them.
pub(super) fn reserve_edit(
    edit: &Edit,
    lineage: Scope,
    next: &mut u64,
    parts: u64,
) -> Result<Minter, Refused> {
    let reserved = Minter::at(lineage, *next);
    let mut end = reserved.clone();
    let own = edit_names(edit);
    for _ in 0..own.saturating_add(parts) {
        end.mint().map_err(|e| Refused {
            op: None,
            name: "edit.ids-exhausted",
            detail: e.to_string(),
        })?;
        *next = end.next();
    }
    Ok(reserved)
}

/// What an intent becomes: a form's act for the checkers, a move for the bodies, or an edit or a set-down for the
/// edit checker.
pub(super) enum Taken {
    Form(Act),
    Move(Asked),
    Edit(Sent),
    /// An undo (false) or a redo (true), and the `first` of the edit it means when it names one.
    Undo(bool, Option<u64>),
    Engine(engine::Act),
    SetDown(crate::setdown::Ask),
}

/// A set-down checked off the clock, and the walkers' maps prepared from its part when it puts down a thing walkers
/// go round (the same handoff an edit's commit takes: `buildsafe::PreparedMaps`, `Bodies::commit_map`).
pub(super) type SetDownChecked = (crate::setdown::Checked, Option<buildsafe::PreparedMaps>);

/// A crew's take or seating (0.135 A2) and the walkers' maps prepared from its part (none without walkers), or why not.
pub(super) type PartChecked = (
    crate::assembly::Ready,
    Result<Option<PartMaps>, crate::setdown::PartRefusal>,
    Option<check_times::Times>,
);
