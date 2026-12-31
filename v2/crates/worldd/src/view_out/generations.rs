//! A [`PublicWriter`]'s generations: when a new one begins, what it takes over, and which old ones go.

use super::*;

impl<S: ObjectStore> PublicWriter<S> {
    /// Closes the current generation and starts the next one from the public state now (#3825). The rollover is
    /// committed to the recovery store first, then the new generation's baseline files are written; the pointer that
    /// names it is written after them by the caller. World time and the source cursor are untouched.
    ///
    /// The new generation's recovery chain starts afresh (#3833): its seed holds the canonical copy and what the
    /// writer carries at this place, so a restart reads only the newest generation. A record of the closed chain's
    /// objects is kept beside it, for [`PublicWriter::prune_store`].
    pub(super) fn rollover(&mut self) -> R<()> {
        let number = self.player.next();
        // A generation begun before #3948 keeps closed contents out from the next one on, and one begun before #9226
        // the fields that name them: its baseline is the state with them left out, and, when that differs from the
        // last state, it has no hand-off.
        // R15: a fresh generation (after a recovery from the store alone) starts from the source's state too, with the
        // records it took since in its baseline, and no hand-off.
        // The rule the next generation begins with ([`UNNAMES_NEW`], [`KEEPS_NEW`]): one that goes by another has no
        // hand-off either.
        let (unnames, keeps) = (unnames_new(), keeps_new());
        // Nor has one that gives other grounds as sheets (#10197): its state is another.
        let large = Grounds::large(
            &self.header,
            Rules {
                closed: Some(&self.closed_kinds),
                keeps: keeps.then_some(&self.inside),
            },
            self.canonical.tree(),
        );
        let switch = !self.hides
            || self.unnames != unnames
            || self.keeps != keeps
            || self.fresh
            || !self.grounds.borrow().are(&large);
        let was = (self.hides, self.unnames, self.keeps);
        let before = self.generation_dir();
        let mut grounds = None;
        // A new generation's baseline text holds every public name, as the first baseline's does (#3574).
        let at = self.text.as_ref().map(|s| s.list_entries());
        let begun;
        let state = if switch {
            let (g, state) = begun_from(
                &self.header,
                &self.closed_kinds,
                &self.inside,
                self.canonical.tree(),
            )?;
            begun = state;
            grounds = Some(g);
            &begun
        } else {
            self.player.state()
        };
        let format = grounds.as_ref().unwrap_or(&self.grounds).borrow().format();
        let Made {
            baseline,
            words,
            digest,
            tree,
        } = self.make(state, format)?;
        let (words, held) = words;
        let text = self.put(&words)?;
        let closed_at = crate::answers::now();
        let record = self.put(&wire(Value::Map(BTreeMap::from([
            (
                1,
                Value::Bytes(self.closed.first().map(|c| c.0.clone()).unwrap_or_default()),
            ),
            (2, int(closed_at)),
            (
                3,
                Value::Array(self.live.iter().map(|h| Value::Bytes(h.clone())).collect()),
            ),
        ])))?)?;
        let handoff = self.handoff(digest);
        // The next generation's player. The writer's own goes on when the baseline is made of its very state, in its
        // generation's format, and the state's digest, worked out here, is the one its last part claimed (#8092):
        // decoding, checking and hashing the baseline just encoded took a third of the time no part is cut. Else one
        // is started from the baseline, once, and says whether a viewer crosses (#6012).
        let same = self.baseline_id().1 == replica::stream::public::baseline_format(&baseline);
        // #9486: nor does the writer's own go on into the first generation of a stream begun anew.
        let goes_on = self.anew.is_none() && !switch && same && self.player.digest() == handoff.3;
        #[cfg(test)]
        let goes_on = goes_on && !tests::START_ANEW.get();
        let player = if goes_on {
            None
        } else {
            #[cfg(test)]
            tests::BASELINE_STARTS.set(tests::BASELINE_STARTS.get() + 1);
            Some(PublicPlayer::start(self.header.stored(), &baseline)?)
        };
        // #9486: a stream begun anew has no generation before its first to cross from.
        let crosses = self.anew.is_none()
            && match &player {
                None => true,
                Some(p) => same && p.hash_in(self.baseline_id().1)? == handoff.3,
            };
        (self.hides, self.unnames, self.keeps) = (true, unnames, keeps);
        let seed_hash = {
            let handoff = crosses.then_some(&handoff);
            self.put(self.generation_seed(&baseline, &text, handoff, &record, tree)?)?
        };
        let manifest = wire(Value::Map(BTreeMap::from([
            (1, Value::Bytes(seed_hash.clone())),
            (2, Value::Bytes(Vec::new())),
            (3, Value::Bytes(Vec::new())),
            (4, Value::Uint(number)),
            (5, Value::Bytes(Vec::new())),
            (6, Value::Bytes(Vec::new())),
            (7, Value::Uint(self.cursor)),
        ])))?;
        let live = std::mem::take(&mut self.live);
        self.live = [seed_hash.clone(), text.clone()].into();
        if let Err(e) = self.commit(&manifest) {
            self.live = live;
            (self.hides, self.unnames, self.keeps) = was;
            return Err(e);
        }
        self.seed = seed_hash;
        self.closed.insert(0, (record, closed_at));
        self.next_generation_with(&baseline, player, handoff, text, switch)?;
        // #7986: the new baseline's text holds every reference of its state a reader can read. A viewer that crosses
        // over at a hand-off reads no new baseline: it holds what it held of the old generation, and only what the new
        // state still names is kept as held (unknown stays unknown).
        if crosses {
            self.held = self
                .held
                .take()
                .filter(|_| self.held_at == at)
                .map(|old| old.intersection(&held).copied().collect());
        } else {
            self.held = Some(held);
        }
        self.held_at = at;
        // Grounds worked out anew have every file to write; those that go on have most of theirs in the last folder.
        let over = grounds.is_none().then_some(before);
        if let Some(grounds) = grounds {
            self.grounds = grounds;
        }
        self.sheets(self.generation_dir(), over)?;
        self.send(Op::Immutable(
            self.generation_dir().join("baseline"),
            baseline,
        ))?;
        self.send(Op::TextAgain(
            self.generation_dir().join("baseline.text"),
            words,
        ))?;
        self.prune()?;
        self.prune_store()?;
        // Its seed holds the records up to the cursor: from here a reopen needs the log only from it.
        self.send(Op::Durable(self.cursor))
    }

    /// R15: the fresh generation of a writer recovered from the store alone, once the source has moved past the
    /// recovered cursor: its baseline holds the records taken since, at a later cursor than any the store names, so
    /// it is not the id of a generation an earlier writer may have published from its own spool. Those records are in
    /// the baseline, not in a part.
    pub(super) fn fresh_generation(&mut self) -> R<()> {
        self.rollover()?;
        self.fresh = false;
        self.clear_pending();
        self.still_at = None;
        // #9486: the first generation of a stream begun anew: its head is in the spool; then its record says so, and
        // the pointer names it.
        // The record follows the head: a kill between them leaves a head and `pending`, which the next start recovers
        // from; never `begun` with no head, which would read the chain set aside again.
        if let Some(a) = self.anew.take()
            && let Some(mut record) = Anew::read(&a.spool)
        {
            self.wait_written()?;
            record.state = ANEW_BEGUN.to_owned();
            record.write(&a.spool)?;
            crate::measures::STREAM_ANEW.set_json(record.json(&a.spool));
            eprintln!(
                "worldd: the public stream begun anew has its first generation, {}, from record {}",
                replica::encode::to_hex(&self.baseline_id().0),
                self.cursor
            );
        }
        self.pointer(None)
    }

    /// #9486: the log as this start found it is read. A stream begun anew begins its first generation past here: at
    /// the world's next record, which no stream before it held, or, where the world stays still, here
    /// ([`PublicWriter::anew_still`]).
    pub fn caught_up(&mut self) {
        if self.anew.is_some() && self.fresh_at == u64::MAX {
            self.fresh_at = self.cursor;
        }
    }

    /// #9486: an idle of a stream begun anew that has no generation yet (`now`: the world asks to sleep). What waits
    /// is taken, which begins the generation once the log has passed its end. A world still for [`ANEW_STILL_US`], or
    /// asking to sleep, begins it at the log's end, where a generation before it can hold no part (a part holds
    /// records after its baseline, and the log has none): looked for on the disk all the same, and with one there the
    /// world's next record is waited for. → false: nothing is called still by this idle.
    pub(super) fn anew_still(&mut self, real: Micros, now: bool) -> R<bool> {
        self.flush()?;
        let at = self.fresh_at;
        let Some(a) = &mut self.anew else {
            return Ok(false);
        };
        if at == u64::MAX {
            return Ok(false);
        }
        let since = *a.still_from.get_or_insert(real);
        if (!now && real.saturating_sub(since) < ANEW_STILL_US) || a.taken_at == Some(self.cursor) {
            return Ok(false);
        }
        // As the rollover makes it, by the rules a new generation begins with: the same bytes, so the same address.
        let (grounds, state) = begun_from(
            &self.header,
            &self.closed_kinds,
            &self.inside,
            self.canonical.tree(),
        )?;
        let baseline = replica::stream::public::baseline_in(
            grounds.borrow().format(),
            &self.header,
            &state,
            self.cursor,
        )?;
        let g = self
            .dir
            .join("g")
            .join(replica::encode::to_hex(&replica::ids::sha256(&baseline)));
        let taken = fs::read_dir(&g).is_ok_and(|d| {
            d.flatten().any(|e| {
                let name = e.file_name();
                let name = name.to_string_lossy();
                !name.starts_with("baseline") && name != grounds::FOLDER
            })
        });
        if taken {
            if let Some(a) = &mut self.anew {
                a.taken_at = Some(self.cursor);
                eprintln!(
                    "worldd: the public stream begun anew waits for the world's next record: a part stands under the address the log's end gives"
                );
            }
            return Ok(false);
        }
        self.fresh_generation()?;
        Ok(false)
    }

    /// How a live viewer crosses from the current generation (#3825): its id, the public version and part count it
    /// ends at, and its state's `digest`, worked out from the state itself.
    pub(super) fn handoff(&self, digest: Vec<u8>) -> (Vec<u8>, u64, u64, Vec<u8>) {
        (
            self.baseline_id().0.to_vec(),
            self.player.version(),
            self.player.next(),
            digest,
        )
    }

    /// A generation's recovery seed (#3833): the fields of the first seed (`1` header, `3` source cursor, `4`
    /// baseline, `9` its words; no checkpoint, bootstrap or legacy), and what the writer carries at the rollover: `10`
    /// the canonical tree as a checkpoint's records `{1: [[audience, state hash], ...], 2: [[hash, record], ...]}`,
    /// `11` its version, `12` each node's last change `[[id, version], ...]`, `13` the public view's carried state,
    /// `14` the hand-off `[old generation, public version, its next part, digest]`, `15` the last part's end, `16`
    /// the record of the chain it closed.
    fn generation_seed(
        &self,
        baseline: &[u8],
        text: &[u8],
        handoff: Option<&(Vec<u8>, u64, u64, Vec<u8>)>,
        record: &[u8],
        tree: Value,
    ) -> R<Vec<u8>> {
        let mut m = BTreeMap::from([
            (1, Value::Bytes(self.header.stored().to_vec())),
            (2, Value::Bytes(Vec::new())),
            (3, Value::Uint(self.cursor)),
            (4, Value::Bytes(baseline.to_vec())),
            (5, Value::Array(Vec::new())),
            (6, Value::Array(Vec::new())),
            (7, Value::Array(Vec::new())),
            (8, Value::Bytes(Vec::new())),
            (9, Value::Bytes(text.to_vec())),
            (10, tree),
            (11, Value::Uint(self.canonical.version())),
            (
                12,
                Value::Array(
                    self.canonical
                        .changed_at()
                        .iter()
                        .map(|(id, v)| Value::Array(vec![id.to_value(), Value::Uint(*v)]))
                        .collect(),
                ),
            ),
            (13, self.view.carried()),
            (
                14,
                Value::Array(handoff.map_or_else(Vec::new, |h| {
                    vec![
                        Value::Bytes(h.0.clone()),
                        Value::Uint(h.1),
                        Value::Uint(h.2),
                        Value::Bytes(h.3.clone()),
                    ]
                })),
            ),
            (16, Value::Bytes(record.to_vec())),
        ]);
        if self.hides {
            m.insert(17, Value::Uint(1 + u64::from(self.unnames)));
        }
        if self.keeps {
            m.insert(18, Value::Uint(1));
        }
        if let Some(to) = self.last_to {
            m.insert(15, int(to));
        }
        // Its size first: 21 MB on Eden, else copied each time the buffer grows.
        let seed = Value::Map(m);
        let mut out = Vec::with_capacity(replica::encode::encoded_len(&seed));
        replica::encode::encode_into(&mut out, &seed, 0)
            .map_err(|e| fault("encoding", e.to_string()))?;
        Ok(out)
    }

    /// Takes back what a generation's seed carries (#3833; [`PublicWriter::generation_seed`]).
    /// The tree's records are moved out of `seed`, not copied (#6010).
    pub(super) fn carry(&mut self, seed: &mut BTreeMap<u64, Value>) -> R<Replica> {
        let bad = |what: &str| fault("stream-recovery", format!("generation seed: {what}"));
        let Some(Value::Map(mut tree)) = seed.remove(&10) else {
            return Err(bad("tree"));
        };
        let (Some(Value::Array(tops)), Some(Value::Array(records))) =
            (tree.remove(&1), tree.remove(&2))
        else {
            return Err(bad("tree fields"));
        };
        let mut audiences = Vec::new();
        for top in tops {
            let Value::Array(p) = top else {
                return Err(bad("audience"));
            };
            let [Value::Map(a), Value::Bytes(h)] = p.as_slice() else {
                return Err(bad("audience"));
            };
            let a = match (a.get(&1), a.get(&2)) {
                (Some(Value::Uint(1)), None) => Audience::Everyone,
                (Some(Value::Uint(2)), Some(id)) => Audience::Of(replica::effects::read_id(id)?),
                _ => return Err(bad("audience")),
            };
            audiences.push((a, h.clone()));
        }
        let mut stored = BTreeMap::new();
        for r in records {
            let Value::Array(p) = r else {
                return Err(bad("record"));
            };
            let Ok::<[Value; 2], _>([Value::Bytes(h), Value::Bytes(b)]) = p.try_into() else {
                return Err(bad("record"));
            };
            stored.insert(h, b);
        }
        let tree = replica::tree::Tree::unseal(&audiences, &mut |h| {
            stored
                .get(h)
                .cloned()
                .ok_or_else(|| fault("stream-recovery", "generation seed: a record is missing"))
        })?;
        drop(stored);
        let Some(Value::Array(changed)) = seed.get(&12) else {
            return Err(bad("versions"));
        };
        let mut changed_at = BTreeMap::new();
        for c in changed {
            let Value::Array(p) = c else {
                return Err(bad("version"));
            };
            let [id, Value::Uint(v)] = p.as_slice() else {
                return Err(bad("version"));
            };
            changed_at.insert(replica::effects::read_id(id)?, *v);
        }
        let canonical =
            Replica::restored_at(self.header.clone(), tree, obj_uint(seed, 11)?, changed_at);
        self.view.carry(seed.get(&13).ok_or_else(|| bad("view"))?)?;
        let Some(Value::Array(h)) = seed.get(&14) else {
            return Err(bad("hand-off"));
        };
        // None when the generation began to keep closed contents out (#3948).
        self.handoff = match h.as_slice() {
            [] => None,
            [
                Value::Bytes(from),
                Value::Uint(version),
                Value::Uint(next),
                Value::Bytes(hash),
            ] => Some((from.clone(), *version, *next, hash.clone())),
            _ => return Err(bad("hand-off")),
        };
        self.last_to = match seed.get(&15) {
            None => None,
            Some(Value::Uint(u)) => Some(i64::try_from(*u).map_err(|_| bad("last end"))?),
            Some(Value::Nint(n)) => Some(-1 - i64::try_from(*n).map_err(|_| bad("last end"))?),
            Some(_) => return Err(bad("last end")),
        };
        Ok(canonical)
    }

    /// The records of the closed generations still in the recovery store, from the current seed back (#3833).
    /// Best effort: a record that cannot be read ends the list, and its generation's objects are left where they are.
    pub(super) fn closed_generations(&mut self) {
        self.closed.clear();
        let Ok(seed) = self.get(&self.seed).and_then(|b| object_map(&b)) else {
            return;
        };
        let mut at = match seed.get(&16) {
            Some(Value::Bytes(h)) => h.clone(),
            _ => return,
        };
        while !at.is_empty() && self.closed.iter().all(|c| c.0 != at) {
            let Ok(r) = self.get(&at).and_then(|b| object_map(&b)) else {
                break;
            };
            let closed = match r.get(&2) {
                Some(Value::Uint(u)) => i64::try_from(*u).unwrap_or(i64::MAX),
                _ => break,
            };
            self.closed.push((at, closed));
            at = match r.get(&1) {
                Some(Value::Bytes(h)) => h.clone(),
                _ => break,
            };
        }
    }

    /// Queues for deletion the recovery chains of the generations before the previous one that closed longer than
    /// the grace ago (#3833), as [`PublicWriter::prune`] removes their files: each chain's objects the current chain
    /// does not name, then the record that lists them, oldest generation first. A restart reads only the current
    /// chain; the grace leaves time to look into a recent one.
    pub(super) fn prune_store(&mut self) -> R<()> {
        if !self.deleting || !self.deletes.is_empty() {
            return Ok(());
        }
        if self.spool.is_some() {
            // R15: read and deleted by the backup's thread, never on the stream's; handed over after the new chain's
            // head is in the spool, in the order of the stream's writes ([`Op::Chain`]).
            let gone = {
                let now = crate::answers::now();
                let grace = i64::try_from(self.prune_grace.as_micros()).unwrap_or(i64::MAX);
                let keep = self
                    .closed
                    .iter()
                    .enumerate()
                    .position(|(i, c)| i > 0 && now.saturating_sub(c.1) >= grace)
                    .unwrap_or(self.closed.len());
                self.closed.split_off(keep)
            };
            // The current chain, which the backup's clean-up never deletes (#4954).
            let live = self.live.iter().map(|h| self.object_key(h)).collect();
            let records = gone
                .iter()
                .rev()
                .map(|(record, _)| (self.object_key(record), self.live.clone()))
                .collect();
            return self.send(Op::Chain(live, records));
        }
        let now = crate::answers::now();
        let grace = i64::try_from(self.prune_grace.as_micros()).unwrap_or(i64::MAX);
        let keep = self
            .closed
            .iter()
            .enumerate()
            .position(|(i, c)| i > 0 && now.saturating_sub(c.1) >= grace)
            .unwrap_or(self.closed.len());
        let gone = self.closed.split_off(keep);
        for (record, _) in gone.iter().rev() {
            let Ok(r) = self.get(record).and_then(|b| object_map(&b)) else {
                continue;
            };
            if let Some(Value::Array(objects)) = r.get(&3) {
                for o in objects {
                    if let Value::Bytes(h) = o
                        && !self.live.contains(h)
                    {
                        self.deletes.push_back(self.object_key(h));
                    }
                }
            }
            self.deletes.push_back(self.object_key(record));
        }
        Ok(())
    }

    fn object_key(&self, hash: &[u8]) -> String {
        format!("{}objects/{}", self.prefix, replica::encode::to_hex(hash))
    }

    /// Deletes up to `n` queued recovery objects (#3833). A store that cannot delete is left as it is.
    pub(super) fn delete_some(&mut self, n: usize) {
        for _ in 0..n {
            let Some(key) = self.deletes.pop_front() else {
                return;
            };
            if self.store.delete(&key).is_err() {
                self.deletes.clear();
                self.deleting = false;
                return;
            }
        }
    }

    /// Removes the generations before the previous one whose last write is older than the grace (#3825). The
    /// current and the previous generation are always kept, so a live viewer can drain the one it is on. Best effort:
    /// a generation that cannot be read or removed now is tried again at the next rollover or start. In the order of
    /// the stream's writes, after the new generation's baseline, and removed on the stream's clean-up thread once its
    /// backup runs ([`remove_old_generations`]), never on the stream's.
    pub(super) fn prune(&self) -> R<()> {
        let keep: Vec<String> = std::iter::once(self.baseline_id().0.to_vec())
            .chain(self.handoff.as_ref().map(|h| h.0.clone()))
            .map(|h| replica::encode::to_hex(&h))
            .collect();
        self.send(Op::Prune(OldGenerations {
            g: self.dir.join("g"),
            keep,
            grace: self.prune_grace,
        }))
    }

    /// A newest-only O3 restore may begin after the observer's last publication. Recover the intervening actual
    /// immutable pieces through the existing takeover-aware reader; never jump to a newer checkpoint's state.
    pub fn bridge_to(&mut self, target: u64) -> R<()> {
        if self.cursor >= target {
            return Ok(());
        }
        let key = replica::directory::WorldRecord::key(&self.header.lineage.0, self.header.zone);
        let object = self.store.get(&key)?.ok_or_else(|| {
            fault(
                "stream-recovery-source-missing",
                "world source directory record",
            )
        })?;
        let authority = replica::directory::WorldRecord::read(&object.bytes)?;
        let prefix = format!("part/{}/", key.trim_start_matches("world/"));
        let keys = self.store.list(&prefix)?;
        while self.cursor < target {
            let mut found = None;
            for key in &keys {
                let bytes = self
                    .store
                    .get(key)?
                    .ok_or_else(|| {
                        fault("stream-recovery-source-missing", "source piece disappeared")
                    })?
                    .bytes;
                let piece = crate::shipping::Piece::read(&bytes)?;
                if piece.first <= self.cursor
                    && self.cursor < piece.first + piece.records.len() as u64
                    && let Some((_, actual, _)) =
                        crate::shipping::piece_at(&self.store, &authority, piece.first)?
                {
                    if actual != piece {
                        continue;
                    }
                    // An older piece may physically extend past a later claim's actual first upload. The
                    // existing no-first-upload fallback still applies; never replay that superseded suffix.
                    let mut end = piece.first + piece.records.len() as u64;
                    let mut superseded = false;
                    for takeover in authority.takeovers.iter().filter(|t| t.from > piece.first) {
                        let key = replica::durability::part_key(
                            &authority.lineage,
                            authority.zone,
                            takeover,
                            takeover.from,
                        );
                        if self.store.get(&key)?.is_some() {
                            if takeover.from <= self.cursor {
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
            let (piece, end) = found.ok_or_else(|| {
                fault(
                    "stream-recovery-source-missing",
                    "canonical source range is incomplete",
                )
            })?;
            if piece.header != self.header.stored() {
                return Err(fault("header-mismatch", "canonical source bridge"));
            }
            let start = usize::try_from(self.cursor - piece.first)
                .map_err(|_| fault("stream-recovery", "source range overflow"))?;
            for raw in &piece.records[start..] {
                if self.cursor >= target || self.cursor >= end || self.migration_state.is_some() {
                    break;
                }
                if self.migration_cut.is_some() {
                    self.apply_record(self.cursor, raw)?;
                } else {
                    self.push(self.cursor, raw)?;
                }
            }
            if self.migration_state.is_some() {
                break;
            }
        }
        Ok(())
    }

    /// R15: backs this writer's spooled recovery chain up to `store` on its own thread ([`backup`]), telling `report`
    /// how it stands, and deletes old generations from it through `cleanup`, another client, on a thread of their own
    /// (#4954). A writer opened without a spool has nothing to back up.
    pub fn back_up<T: ObjectStore + Send + 'static, C: ObjectStore + Send + 'static>(
        &mut self,
        store: T,
        cleanup: C,
        report: Box<dyn Fn(BackupState) + Send>,
    ) -> R<()> {
        let prefix = self.prefix.clone();
        match &mut self.spool {
            Some(spool) => backup::start(spool, store, cleanup, prefix, report),
            None => Ok(()),
        }
    }

    /// R15: what a stop waits on, bounded, for the backup to hold the spool's head; none before [`Self::back_up`].
    pub fn drainer(&self) -> Option<BackupDrain> {
        self.spool.as_ref()?.drainer()
    }

    /// The spool with its threads, for the writer that takes this one's place ([`PublicWriter::open_on`]).
    pub fn spool(&self) -> Option<BackupSpool> {
        self.spool.clone()
    }

    pub fn public_player(&self) -> &PublicPlayer {
        &self.player
    }

    pub(super) fn commit(&mut self, manifest: &[u8]) -> R<()> {
        let hash = self.put(manifest)?;
        self.name_live(&hash, &object_map(manifest)?);
        let bytes = wire(Value::Map(BTreeMap::from([(
            1,
            Value::Bytes(hash.clone()),
        )])))?;
        if self.spool.is_some() {
            self.send(Op::Head(format!("{}head", self.prefix), bytes))?;
            self.head = Some(hash);
            return Ok(());
        }
        let etag = self.store.put(
            &format!("{}head", self.prefix),
            &bytes,
            match self.etag.as_deref() {
                Some(e) => When::Is(e),
                None => When::Absent,
            },
        )?;
        self.etag = Some(etag);
        self.head = Some(hash);
        Ok(())
    }

    /// Notes a manifest of the current chain and the objects it names (#3833).
    pub(super) fn name_live(&mut self, hash: &[u8], m: &BTreeMap<u64, Value>) {
        self.live.insert(hash.to_vec());
        for k in [1, 3, 5, 6, 9] {
            if let Some(Value::Bytes(h)) = m.get(&k)
                && !h.is_empty()
            {
                self.live.insert(h.clone());
            }
        }
    }
}
