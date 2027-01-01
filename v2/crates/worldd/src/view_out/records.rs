//! The log's records as a [`PublicWriter`] takes them, and the state it recovers from its own files.

use super::*;

impl<S: ObjectStore> PublicWriter<S> {
    /// Replays the recovery chain from `head`: the current generation's baseline's bytes, which the open writes to
    /// its file again (#6012).
    pub(super) fn recover(&mut self, head: &[u8]) -> R<Vec<u8>> {
        let mut chain = Vec::new();
        let mut h = head.to_vec();
        let mut seen = std::collections::BTreeSet::new();
        while !h.is_empty() {
            if !seen.insert(h.clone()) {
                return Err(fault("stream-recovery", "manifest cycle"));
            }
            let m = object_map(&self.get(&h)?)?;
            self.name_live(&h, &m);
            h = obj_bytes(&m, 2)?;
            chain.push(m);
        }
        chain.reverse();
        let first = chain
            .first()
            .ok_or_else(|| fault("stream-recovery", "empty chain"))?;
        self.seed = obj_bytes(first, 1)?;
        // The seed's large fields (the baseline, the tree's records) are moved out, never copied, and the seed is gone
        // before the chain is replayed (#6010).
        let mut seed = object_map(&self.get(&self.seed)?)?;
        if obj_bytes(&seed, 1)? != self.header.stored() {
            return Err(fault("header-mismatch", "recovery seed"));
        }
        let mut baseline = take_bytes(&mut seed, 4)?;
        self.set_baseline(&baseline);
        self.baseline_text = take_bytes(&mut seed, 9)?;
        self.hides = matches!(seed.get(&17), Some(Value::Uint(1 | 2)));
        self.unnames = seed.get(&17) == Some(&Value::Uint(2));
        self.keeps = seed.get(&18) == Some(&Value::Uint(1));
        self.live.insert(self.baseline_text.clone());
        self.player = PublicPlayer::start(self.header.stored(), &baseline)?;
        let checkpoint = take_bytes(&mut seed, 2)?;
        let record = obj_uint(&seed, 3)?;
        self.canonical = if seed.contains_key(&10) {
            // A generation's seed (#3833): the copy and what the writer carried at its rollover.
            self.carry(&mut seed)?
        } else if checkpoint.is_empty() {
            if record != 0 {
                return Err(fault("stream-recovery", "empty nonzero checkpoint"));
            }
            Replica::start(self.header.stored())?
        } else {
            let r = sim::checkpoint::read_bytes(&checkpoint)?;
            if r.root.record != record
                || r.root.version.lineage != self.header.lineage
                || r.root.version.zone != self.header.zone
            {
                return Err(fault("stream-recovery", "checkpoint identity"));
            }
            Replica::restored(self.header.clone(), r.tree, r.root.version.sequence)
        };
        self.inside = Inside::new(&self.closed_kinds);
        self.inside.seed(self.canonical.tree());
        self.grounds = Grounds::named(&self.header, self.player.state());
        self.cursor = record;
        self.chunk_start = record;
        if let Some(Value::Bytes(old_header)) = seed.get(&8)
            && !old_header.is_empty()
        {
            let old = Header::read(old_header)?;
            if old.lineage != self.header.lineage
                || old.zone != self.header.zone
                || old.epoch != self.header.epoch
            {
                return Err(fault("stream-legacy-identity", "recovery legacy header"));
            }
            immutable(&self.root.join(stream::header_path(&old)), old_header)?;
        }
        if let Some(Value::Array(files)) = seed.get(&7) {
            for row in files {
                let Value::Array(row) = row else {
                    return Err(fault("stream-recovery", "legacy file shape"));
                };
                let [Value::Text(name), Value::Bytes(hash)] = row.as_slice() else {
                    return Err(fault("stream-recovery", "legacy file fields"));
                };
                let number = name.as_str().strip_suffix(".text").unwrap_or(name.as_str());
                if number.is_empty() || !number.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(fault("stream-recovery", "invalid legacy file name"));
                }
                let path = self.dir.join(name.as_str());
                if name.as_str().ends_with(".text") {
                    self.text_again(&path, &self.get(hash)?)?;
                } else {
                    immutable(&path, &self.get(hash)?)?;
                }
                self.live.insert(hash.clone());
            }
        }
        if let Some(Value::Array(legacy)) = seed.get(&6)
            && !legacy.is_empty()
        {
            let [Value::Uint(v), Value::Uint(n), Value::Bytes(hash)] = legacy.as_slice() else {
                return Err(fault("stream-recovery", "legacy cursor shape"));
            };
            self.legacy = Some((*v, *n, hash.clone()));
            self.migration_cut = Some(*v);
            if self.canonical.version() == *v {
                self.migration_state = Some(self.shown(self.canonical.tree())?);
            }
        }
        if let Some(Value::Array(bootstrap)) = seed.get(&5) {
            for raw in bootstrap {
                let Value::Bytes(raw) = raw else {
                    return Err(fault("stream-recovery", "bootstrap original bytes"));
                };
                self.apply_record(self.cursor, raw)?;
            }
        }
        drop(seed);
        let expected = self
            .migration_state
            .take()
            .unwrap_or(self.shown(self.canonical.tree())?);
        if expected != *self.player.state() {
            return Err(fault(
                "stream-recovery",
                "baseline differs from canonical prefix",
            ));
        }
        self.chunks.clear();
        self.chunk_start = self.cursor;
        self.force_remainder = self.canonical.version() > self.player.version();

        // Only the current generation's files are written again; older ones are on the disk or pruned (#3825).
        let current = chain.iter().rposition(|m| m.contains_key(&8)).unwrap_or(0);
        let mut played = false;
        let mut files = Vec::new();
        for (i, m) in chain.into_iter().enumerate() {
            if obj_bytes(&m, 1)? != self.seed {
                return Err(fault("stream-recovery", "generation source changed"));
            }
            let chunk = obj_bytes(&m, 3)?;
            if chunk.is_empty() {
                if obj_uint(&m, 7)? != self.cursor {
                    return Err(fault("stream-recovery", "initial cursor"));
                }
                if let Some(id) = m.get(&8) {
                    // A rollover (#3825): the same baseline worked out again from the same state.
                    self.player.verify()?;
                    if obj_uint(&m, 4)? != self.player.next() {
                        return Err(fault("stream-recovery", "rollover part number"));
                    }
                    let next = self.generation_baseline()?;
                    if *id != Value::Bytes(replica::ids::sha256(&next).to_vec()) {
                        return Err(fault("stream-recovery", "rollover baseline differs"));
                    }
                    self.next_generation(&next, obj_bytes(&m, 9)?, false)?;
                    baseline = next;
                }
                continue;
            }
            let write = i > current;
            let c = object_map(&self.get(&chunk)?)?;
            if obj_uint(&c, 1)? != self.cursor {
                return Err(fault("stream-recovery", "source record gap"));
            }
            let Some(Value::Array(records)) = c.get(&2) else {
                return Err(fault("stream-recovery", "source records missing"));
            };
            // The part is published: its records' entries are checked and dropped, not held to the part's end (#6010).
            self.replaying = true;
            let replayed = records.iter().try_for_each(|raw| {
                let Value::Bytes(raw) = raw else {
                    return Err(fault("stream-recovery", "source record bytes"));
                };
                self.apply_record(self.cursor, raw)
            });
            self.replaying = false;
            replayed?;
            if self.cursor != obj_uint(&m, 7)? {
                return Err(fault("stream-recovery", "manifest source cursor"));
            }
            let number = obj_uint(&m, 4)?;
            if number != self.player.next() {
                return Err(fault("stream-recovery", "part number"));
            }
            let part = obj_bytes(&m, 5)?;
            let bytes = self.get(&part)?;
            self.player.play_deferred(&bytes)?;
            played = true;
            // The part's ground, whose files are written again with the generation's (#10197).
            let rules = self.rules();
            self.grounds
                .borrow_mut()
                .given(rules, self.canonical.tree())?;
            let text = obj_bytes(&m, 6)?;
            // Each file's name and object, read again when it is written (#6010): a generation's bytes are not held.
            if write {
                files.push((number.to_string(), part));
            }
            if write && !text.is_empty() {
                // Read now as before, so a missing text is refused before any file is written.
                self.get(&text)?;
                files.push((format!("{number}.text"), text));
            }
            self.last_to = Some(StreamPart::read(&bytes)?.to);
            self.clear_pending();
        }
        // The parts' digests (#3822's deferred play) and the canonical copy's projection are checked once, for the
        // state the parts make together, before any file is written again (#3833): a whole digest and a whole
        // projection of a large world per part made a restart's time grow with the parts it reads.
        self.player.verify()?;
        if played && self.shown(self.canonical.tree())? != *self.player.state() {
            return Err(fault("stream-recovery", "canonical projection differs"));
        }
        self.sheets(self.generation_dir(), None)?;
        for (name, hash) in files {
            let path = self.generation_dir().join(&name);
            let bytes = self.get(&hash)?;
            if name.ends_with(".text") {
                self.text_again(&path, &bytes)?;
            } else {
                immutable(&path, &bytes)?;
            }
        }
        Ok(baseline)
    }

    /// Writes a text file again (rule 10, W7 #2826): `recovered` without the rows of references removed since it was
    /// published, written whole when the disk holds other bytes (a purge, or a hidden reference since restored). With
    /// no store the file is exact, as a part is.
    pub(super) fn text_again(&self, path: &Path, recovered: &[u8]) -> R<()> {
        text_again(self.text.as_deref(), path, recovered)
    }

    /// A node is a row of the public projection when it is live in `t` and public (#3667).
    pub(super) fn visible(&self, t: &replica::tree::Tree, id: Id) -> bool {
        t.handle(id)
            .and_then(|h| t.node(h))
            .is_some_and(|n| n.audience() == Audience::Everyone)
            && !self.hidden(t, id)
    }

    /// A part's entries, one at a time, on the writer's own tree, as a viewer applies them; the view steps around each.
    fn take_in_place(
        &mut self,
        part: &Part,
        (kept, told): (&std::collections::BTreeSet<u64>, &BTreeMap<u64, Effect>),
        view: &mut View,
        duplicates: &mut Vec<(u64, Id)>,
        migration_state: &mut Option<Value>,
        was: &mut BTreeMap<Id, bool>,
    ) -> R<()> {
        let header = self.header.hash().to_bytes();
        for effect in &part.effects {
            // Each node this entry changes that the part's start did not list (`may_change`) is read as it is now,
            // before the entry: nothing before it in the part changed it, or it would have been listed.
            for id in self.canonical.touches(effect) {
                if let std::collections::btree_map::Entry::Vacant(v) = was.entry(id) {
                    v.insert(self.visible(self.canonical.tree(), id));
                }
            }
            let before = Before::of(self.canonical.tree(), effect);
            if effect.envelope.audience == Audience::Everyone
                && let Body::Transfer(replica::effects::TransferRec::Arrive { transfer, .. }) =
                    &effect.body
                && self.canonical.tree().arrived().contains(transfer)
                && !kept.contains(&effect.envelope.sequence)
            {
                duplicates.push((effect.envelope.sequence, *transfer));
            }
            let one = wire(Value::Map(BTreeMap::from([
                (1, Value::Bytes(header.clone())),
                (2, Value::Array(vec![effect.to_value()])),
            ])))?;
            self.canonical.apply(&Part::read(&one)?)?;
            if self.migration_cut == Some(self.canonical.version()) {
                *migration_state = Some(self.shown(self.canonical.tree())?);
            }
            view.step(
                &before,
                told.get(&effect.envelope.sequence).unwrap_or(effect),
                self.canonical.tree(),
                &Redactions::default(),
            )?;
        }
        Ok(())
    }

    pub(super) fn apply_record(&mut self, record: u64, raw: &[u8]) -> R<()> {
        if let Some(e) = &self.poisoned {
            return Err(e.clone());
        }
        if record != self.cursor {
            return Err(fault(
                "stream-source-gap",
                "physical record does not follow",
            ));
        }
        // A record refused once it began may leave the writer's tree part changed (0.136): the writer is poisoned and
        // refuses every later record with the same refusal, so nothing is published from it.
        let taken = self.apply_part_record(record, raw);
        if let Err(e) = &taken {
            self.poisoned = Some(e.clone());
        }
        taken
    }

    fn apply_part_record(&mut self, record: u64, raw: &[u8]) -> R<()> {
        // Read only by the whole-state reference (tests).
        let _ = record;
        #[cfg(test)]
        if tests::WHOLE_STATE.get() {
            return self.apply_record_whole_state(record, raw);
        }
        if !sim::recorder::is_input(raw) {
            let part = Part::read(raw)?;
            // The entries that put a thing into a closed container or touch one in it (#3948): never published.
            let (kept, told) = self.kept_out(&part);
            let waiting = if self.incremental {
                self.note_removed(&part)
            } else {
                Vec::new()
            };
            // Whole canonical validation first. Never publish a partial producer result or private ledger. The part is
            // taken entry by entry, as a viewer applies it; the view, the duplicates and the cut's state are kept only
            // when every entry applied, and a part refused part way poisons the writer. The view reads the writer's tree
            // around each entry: no whole state is built per entry (#3667).
            // A part of motion, fields and timers only (#3799) changes no node's parent and brings no node, so each
            // entry's view reads the same parent chains before and after it: the view steps over the tree as it stands,
            // and the part is applied to the one tree, all of it or none, with no copy. Any other part is taken entry by
            // entry on the one tree too (below); only an empty part or another header's is checked on a copy.
            let simple = self.incremental
                && self.migration_cut.is_none()
                && !part.effects.is_empty()
                && part.header == self.header.hash().to_bytes()
                && part.effects.iter().all(|e| match &e.body {
                    Body::Changes(cs) => cs.iter().all(|c| match &c.change {
                        replica::effects::Change::Motion(_)
                        | replica::effects::Change::Set { .. }
                        | replica::effects::Change::Rows { .. } => true,
                        // A body set still where it is: its frame unchanged.
                        replica::effects::Change::Reparent { from, pose, .. } => {
                            *from == pose.frame
                        }
                        _ => false,
                    }),
                    Body::Timers(_) => true,
                    _ => false,
                });
            if simple {
                let before_version = self.canonical.version();
                let mut view = self.view.clone();
                for effect in &part.effects {
                    let before = Before::of(self.canonical.tree(), effect);
                    view.step(
                        &before,
                        told.get(&effect.envelope.sequence).unwrap_or(effect),
                        &before,
                        &Redactions::default(),
                    )?;
                }
                self.canonical.apply(&part)?;
                self.view = view;
                for (_, record) in self.view.take() {
                    if Carried::read(&record)?.is_none()
                        && (kept.is_empty() || !kept.contains(&seq_at(&self.header, &record)?.0))
                    {
                        self.keep(record)
                    }
                }
                let tree = self.canonical.tree();
                let changed: Vec<(Id, u64)> = self
                    .canonical
                    .changed_since(before_version)
                    .into_iter()
                    .filter(|(id, _)| {
                        tree.handle(*id)
                            .and_then(|h| tree.node(h))
                            .is_some_and(|n| n.audience() == Audience::Everyone)
                            && !self.hidden(tree, *id)
                    })
                    .collect();
                self.changes.extend(changed);
            } else if part.header == self.header.hash().to_bytes() && !copy_part() {
                // Any other part is taken entry by entry on the one tree (0.136: a copy of the whole tree per part made
                // a rebuild of Eden's 77k records take 906 s); a part with no entries is checked whole on it, as
                // `Replica::apply` takes a part whole or not at all. Who was public before it is read first, for
                // every node it can change (`may_change`). An entry refused part way leaves the tree part changed:
                // the writer is poisoned ([`PublicWriter::apply_record`]), so nothing is published from it; the
                // world's stream thread ends with it, as it did on any refusal.
                let mut was: BTreeMap<Id, bool> = self
                    .canonical
                    .may_change(&part)
                    .into_iter()
                    .map(|id| (id, self.visible(self.canonical.tree(), id)))
                    .collect();
                let before_version = self.canonical.version();
                let mut view = self.view.clone();
                let (mut duplicates, mut migration_state) = (Vec::new(), None);
                if part.effects.is_empty() {
                    self.canonical.apply(&part)?;
                }
                self.take_in_place(
                    &part,
                    (&kept, &told),
                    &mut view,
                    &mut duplicates,
                    &mut migration_state,
                    &mut was,
                )?;
                self.view = view;
                self.duplicates.extend(duplicates);
                if migration_state.is_some() {
                    self.migration_state = migration_state;
                }
                for (_, record) in self.view.take() {
                    if Carried::read(&record)?.is_none() {
                        let seq = seq_at(&self.header, &record)?.0;
                        if self.migration_cut.is_none_or(|v| seq >= v) && !kept.contains(&seq) {
                            self.keep(record)
                        }
                    }
                }
                let mut changed = Vec::new();
                for (id, v) in self.canonical.changed_since(before_version) {
                    let Some(&before) = was.get(&id) else {
                        return Err(fault(
                            "stream-poisoned",
                            format!("a node changed that the part could not change: {id:?}"),
                        ));
                    };
                    if (before || self.visible(self.canonical.tree(), id))
                        && self.migration_cut.is_none_or(|cut| v > cut)
                    {
                        changed.push((id, v));
                    }
                }
                self.changes.extend(changed);
                self.duplicates
                    .retain(|(seq, _)| self.migration_cut.is_none_or(|cut| *seq >= cut));
            } else {
                let mut checked = self.canonical.frozen();
                if part.effects.is_empty() || part.header != self.header.hash().to_bytes() {
                    checked.apply(&part)?;
                }
                let before_version = self.canonical.version();
                let mut view = self.view.clone();
                let mut duplicates = Vec::new();
                let mut migration_state = None;
                for effect in &part.effects {
                    let before = Before::of(checked.tree(), effect);
                    if effect.envelope.audience == Audience::Everyone
                        && let Body::Transfer(replica::effects::TransferRec::Arrive {
                            transfer,
                            ..
                        }) = &effect.body
                        && checked.tree().arrived().contains(transfer)
                        && !kept.contains(&effect.envelope.sequence)
                    {
                        duplicates.push((effect.envelope.sequence, *transfer));
                    }
                    let one = wire(Value::Map(BTreeMap::from([
                        (1, Value::Bytes(self.header.hash().to_bytes())),
                        (2, Value::Array(vec![effect.to_value()])),
                    ])))?;
                    checked.apply(&Part::read(&one)?)?;
                    if self.migration_cut == Some(checked.version()) {
                        migration_state = Some(self.shown(checked.tree())?);
                    }
                    view.step(
                        &before,
                        told.get(&effect.envelope.sequence).unwrap_or(effect),
                        checked.tree(),
                        &Redactions::default(),
                    )?;
                }
                self.view = view;
                self.duplicates.extend(duplicates);
                if migration_state.is_some() {
                    self.migration_state = migration_state;
                }
                for (_, record) in self.view.take() {
                    if Carried::read(&record)?.is_none() {
                        let seq = seq_at(&self.header, &record)?.0;
                        if self.migration_cut.is_none_or(|v| seq >= v) && !kept.contains(&seq) {
                            self.keep(record)
                        }
                    }
                }
                // A node is a row of the public projection when it is live here and public: read from the two trees,
                // never by projecting either whole (#3667).
                let visible = |t: &replica::tree::Tree, id: Id| {
                    t.handle(id)
                        .and_then(|h| t.node(h))
                        .is_some_and(|n| n.audience() == Audience::Everyone)
                        && !self.hidden(t, id)
                };
                let changed: Vec<(Id, u64)> = checked
                    .changed_since(before_version)
                    .into_iter()
                    .filter(|(id, v)| {
                        (visible(self.canonical.tree(), *id) || visible(checked.tree(), *id))
                            && self.migration_cut.is_none_or(|cut| *v > cut)
                    })
                    .collect();
                self.changes.extend(changed);
                self.duplicates
                    .retain(|(seq, _)| self.migration_cut.is_none_or(|cut| *seq >= cut));
                self.canonical = checked;
            }
            // What the cut can be published from (#3799): motion, fields set and nodes set in a slot touch only their
            // rows; links made or ended only theirs; a leave whose arrive is in the same cut only the rows of what it
            // moved (#4192); a remove only the rows of what it took out.
            for e in &part.effects {
                // A creator's own edit (their weather, a thing placed, moved, changed or taken away), told early.
                let edit = by_a_creator(e);
                match &e.body {
                    Body::Changes(cs) => {
                        for c in cs {
                            if edit {
                                self.note_edit(&c.change);
                            }
                            match &c.change {
                                replica::effects::Change::Motion(h) => {
                                    self.touched.insert(h.node);
                                }
                                // A node made touches only its own row (T-late: a take that makes the thing it
                                // takes, a Soul arriving), and so does the source's Create of a private node, which the
                                // rows leave out.
                                replica::effects::Change::Set { node, .. }
                                | replica::effects::Change::Rows { node, .. }
                                | replica::effects::Change::Reparent { node, .. } => {
                                    self.touched.insert(*node);
                                }
                                replica::effects::Change::Create { node, .. } => {
                                    self.touched.insert(*node);
                                    self.made.insert(*node);
                                }
                                replica::effects::Change::Link { link, .. }
                                | replica::effects::Change::Unlink { link } => {
                                    self.links.insert(*link);
                                }
                                // A node taken out with what is under it, its links and its timers: their rows, noted
                                // before the part applied (`note_removed`).
                                replica::effects::Change::Remove { .. } => {}
                            }
                        }
                    }
                    Body::Transfer(replica::effects::TransferRec::Leave {
                        transfer, node, ..
                    }) => {
                        self.left.insert(*transfer);
                        self.moved.insert(*node);
                    }
                    Body::Transfer(replica::effects::TransferRec::Arrive { transfer, carried })
                        if carried.is_empty() && self.left.contains(transfer) => {}
                    Body::Timers(recs) => {
                        for r in recs {
                            match r {
                                replica::effects::TimerRec::Set { timer, .. }
                                | replica::effects::TimerRec::Clear { timer } => {
                                    self.timers.insert(*timer);
                                }
                            }
                        }
                    }
                    b => {
                        prof::cause(match b {
                            Body::Transfer(_) => "transfer",
                            Body::Time(_) => "time",
                            _ => "other-body",
                        });
                        self.structural = true
                    }
                }
            }
            self.note_landed(waiting);
            let at = part.effects.last().map(|e| e.envelope.at);
            if let Some(at) = at {
                let win = at.div_euclid(stream::PERIOD_US);
                self.window.get_or_insert(win);
            }
        }
        self.cursor = self
            .cursor
            .checked_add(1)
            .ok_or_else(|| fault("stream-source-gap", "cursor overflow"))?;
        self.chunks.push(raw.to_vec());
        Ok(())
    }

    /// The replay as it was before #3667, a whole state and projection per entry: the reference the regression
    /// compares the tree-reading replay with, byte for byte.
    #[cfg(test)]
    fn apply_record_whole_state(&mut self, record: u64, raw: &[u8]) -> R<()> {
        if record != self.cursor {
            return Err(fault(
                "stream-source-gap",
                "physical record does not follow",
            ));
        }
        self.structural = true;
        if !sim::recorder::is_input(raw) {
            let part = Part::read(raw)?;
            let (kept, told) = self.kept_out(&part);
            let mut checked = self.canonical.frozen();
            checked.apply(&part)?;
            let before_version = self.canonical.version();
            let mut walk = self.canonical.frozen();
            for effect in &part.effects {
                let before = walk.tree().to_state();
                if effect.envelope.audience == Audience::Everyone
                    && let Body::Transfer(replica::effects::TransferRec::Arrive {
                        transfer, ..
                    }) = &effect.body
                    && before.arrived.contains(transfer)
                    && !kept.contains(&effect.envelope.sequence)
                {
                    self.duplicates.push((effect.envelope.sequence, *transfer));
                }
                let one = wire(Value::Map(BTreeMap::from([
                    (1, Value::Bytes(self.header.hash().to_bytes())),
                    (2, Value::Array(vec![effect.to_value()])),
                ])))?;
                walk.apply(&Part::read(&one)?)?;
                if self.migration_cut == Some(walk.version()) {
                    self.migration_state = Some(self.shown(walk.tree())?);
                }
                self.view.step(
                    &before,
                    told.get(&effect.envelope.sequence).unwrap_or(effect),
                    &walk.tree().to_state(),
                    &Redactions::default(),
                )?;
            }
            for (_, record) in self.view.take() {
                if Carried::read(&record)?.is_none() {
                    let seq = seq_at(&self.header, &record)?.0;
                    if self.migration_cut.is_none_or(|v| seq >= v) && !kept.contains(&seq) {
                        self.records.push(record)
                    }
                }
            }
            let old = self.shown(self.canonical.tree())?;
            let new = self.shown(checked.tree())?;
            let visible = |v: &Value, id: Id| matches!(v,Value::Map(m) if matches!(m.get(&2),Some(Value::Array(rows)) if rows.iter().any(|r|matches!(r,Value::Array(p) if p.first()==Some(&id.to_value())))));
            for (id, v) in checked.changed_since(before_version) {
                if (visible(&old, id) || visible(&new, id))
                    && self.migration_cut.is_none_or(|cut| v > cut)
                {
                    self.changes.insert(id, v);
                }
            }
            self.duplicates
                .retain(|(seq, _)| self.migration_cut.is_none_or(|cut| *seq >= cut));
            self.canonical = checked;
            let at = part.effects.last().map(|e| e.envelope.at);
            if let Some(at) = at {
                let win = at.div_euclid(stream::PERIOD_US);
                self.window.get_or_insert(win);
            }
        }
        self.cursor = self
            .cursor
            .checked_add(1)
            .ok_or_else(|| fault("stream-source-gap", "cursor overflow"))?;
        self.chunks.push(raw.to_vec());
        Ok(())
    }

    pub fn push(&mut self, record: u64, raw: &[u8]) -> R<()> {
        self.whole_on_disk()?;
        let window = self.window;
        let mut lap = prof::Lap::start();
        self.apply_record(record, raw)?;
        if trace::on() && !sim::recorder::is_input(raw) {
            let newest = Part::read(raw)?.effects.iter().map(|e| e.envelope.at).max();
            let wall = trace::now_ms();
            eprintln!(
                "stream-trace record {record} in at {wall} ms, {} ms behind its newest effect; public entries open {}",
                newest.map_or(0, |at| wall - at.div_euclid(1000)),
                self.records.len()
            );
        }
        lap.mark(0);
        prof::count(1, 0, 0);
        if let (Some(before), Some(last)) = (window, self.records.last())
            && seq_at(&self.header, last)?.1.div_euclid(stream::PERIOD_US) > before
        {
            self.flush()?;
        }
        // Cut by now, the edit is in that part and nothing of it is left to tell.
        if std::mem::take(&mut self.edit_came) && !self.edited.is_empty() {
            self.tell_early();
        }
        Ok(())
    }

    /// Keeps a public entry for the next cut; one of a part a restart replays is dropped, as the part's end clears it
    /// ([`Self::clear_pending`]), so a whole first generation's picture is never held at once (#6010).
    pub(super) fn keep(&mut self, record: Value) {
        if !self.replaying {
            self.records.push(record)
        }
    }

    pub(super) fn clear_pending(&mut self) {
        self.chunk_start = self.cursor;
        self.chunks.clear();
        self.records.clear();
        self.duplicates.clear();
        self.changes.clear();
        self.window = None;
        self.force_remainder = false;
        self.structural = false;
        self.touched.clear();
        self.made.clear();
        self.timers.clear();
        self.links.clear();
        self.left.clear();
        self.moved.clear();
        self.gone.clear();
        self.gone_hidden.clear();
        self.edited.clear();
        self.told_early = false;
    }

    /// Notes what each remove in `part` takes out, read on the writer's tree before the part applies: the node and
    /// every node under it in `gone`, the links at any of them in `links` and their timers in `timers`, so the cut can
    /// publish their rows gone rather than work out the public state whole. A node put under one of them earlier in
    /// the same part is not noted: one made in the cut was never public, and one moved there is not live at the cut,
    /// which is then worked out whole.
    ///
    /// A node made in the part takes in the links already made to its id (`Tree` rule 7), public until then: the
    /// nodes made and the links waiting for each are returned, so that those of one taken out in the same part are
    /// noted once it has applied ([`PublicWriter::note_landed`]). One that stays makes the cut whole (`bare`).
    fn note_removed(&mut self, part: &Part) -> Vec<(Id, Vec<Id>)> {
        let tree = self.canonical.tree();
        let mut gone = std::collections::BTreeSet::new();
        let mut waiting = Vec::new();
        let removes = part.effects.iter().any(|e| {
            matches!(&e.body, Body::Changes(cs)
                if cs.iter().any(|c| matches!(c.change, replica::effects::Change::Remove { .. })))
        });
        if !removes {
            return waiting;
        }
        for e in &part.effects {
            let Body::Changes(cs) = &e.body else {
                continue;
            };
            for c in cs {
                if let replica::effects::Change::Create { node, .. } = &c.change {
                    let links = tree.links_at(*node);
                    if !links.is_empty() {
                        waiting.push((*node, links.iter().map(|e| e.link).collect()));
                    }
                }
                let replica::effects::Change::Remove { node } = &c.change else {
                    continue;
                };
                let mut todo: Vec<_> = tree.handle(*node).into_iter().collect();
                while let Some(h) = todo.pop() {
                    if let Some(n) = tree.node(h) {
                        gone.insert(n.id());
                        if by_a_creator(e) {
                            self.edited.insert(n.id());
                        }
                    }
                    self.links
                        .extend(tree.links_of(h).unwrap_or(&[]).iter().map(|e| e.link));
                    todo.extend_from_slice(tree.children(h).unwrap_or(&[]));
                }
            }
        }
        self.timers.extend(
            tree.timers()
                .iter()
                .filter(|(_, t)| gone.contains(&t.node))
                .map(|(id, _)| *id),
        );
        let hidden = gone.iter().filter(|id| self.hidden(tree, **id)).copied();
        let hidden: Vec<Id> = hidden.collect();
        self.gone_hidden.extend(hidden);
        self.gone.extend(gone);
        waiting
    }

    /// Notes what a creator's edit changed ([`early`]); what it took out, with all that went with it, was noted before the
    /// part applied ([`PublicWriter::note_removed`]). A body's motion is no edit.
    fn note_edit(&mut self, change: &replica::effects::Change) {
        use replica::effects::Change;
        match change {
            Change::Create { node, .. }
            | Change::Set { node, .. }
            | Change::Rows { node, .. }
            | Change::Reparent { node, .. } => {
                self.edited.insert(*node);
            }
            Change::Remove { .. } => {}
            Change::Motion(_) | Change::Link { .. } | Change::Unlink { .. } => return,
        }
        self.edit_came = true;
    }

    /// After a part applied: the links that waited for a node it made ([`PublicWriter::note_removed`]) are noted
    /// when the part also took that node out, so the cut publishes them gone.
    fn note_landed(&mut self, waiting: Vec<(Id, Vec<Id>)>) {
        for (node, links) in waiting {
            if self.canonical.tree().handle(node).is_none() {
                self.links.extend(links);
            }
        }
    }

    /// The rows of the nodes `ids` as the public state holds them now, in the open cut: for a cut by rows, and for what is
    /// told of an edit before its part ([`early`]). One that is not public, or is hidden in a closed container (#3948), is
    /// not among them. A node a remove took out: its row gone; one the cut made and took out was never public. Any other
    /// not live here (sent away, or moved under one taken out before it went) is left to the whole cut: false beside them.
    #[allow(clippy::type_complexity)]
    pub(super) fn public_rows(
        &self,
        tree: &replica::tree::Tree,
        ids: &std::collections::BTreeSet<Id>,
    ) -> R<(Vec<(Id, Option<Value>)>, bool)> {
        let mut sure = true;
        let given = self.grounds.borrow_mut().given(self.rules(), tree)?;
        let rows =
            ids.iter()
                .filter_map(|id| match tree.node_state_of_with(*id, &given) {
                    Some(mut n) => (n.audience == Audience::Everyone && !self.hidden(tree, *id))
                        .then(|| {
                            if self.unnames {
                                unname(&mut n.fields, &|id| self.hidden(tree, id));
                            }
                            if self.keeps {
                                self.inside
                                    .unkept(n.kind.as_str(), Arc::make_mut(&mut n.fields));
                            }
                            (*id, Some(n.to_value()))
                        }),
                    None if self.gone.contains(id) || self.made.contains(id) => Some((*id, None)),
                    None => {
                        sure = false;
                        None
                    }
                })
                .collect();
        Ok((rows, sure))
    }

    /// What the creators' edits of the open cut changed, as its part will say it, written beside the pointer at once for
    /// their own open pages ([`early`]). None when the cut would not be sure of it by rows, or it is large, or anything
    /// refuses: the page then waits for the part.
    fn tell_early(&mut self) {
        if self.replaying || self.anew.is_some() || self.migration_cut.is_some() || self.fresh {
            return;
        }
        let began = trace::on().then(trace::now_ms);
        let bytes = self.early_bytes();
        if let Some(began) = began {
            eprintln!(
                "stream-trace early {:?} bytes for part {} in {} ms",
                bytes.as_ref().map(|b| b.as_ref().map(Vec::len)),
                self.player.next(),
                trace::now_ms() - began
            );
        }
        if let Ok(Some(bytes)) = bytes {
            self.early.write(bytes);
            self.told_early = true;
        }
    }

    fn early_bytes(&self) -> R<Option<Vec<u8>>> {
        let tree = self.canonical.tree();
        let mut left = early::MOST;
        let small = self.edited.iter().all(|id| {
            tree.handle(*id)
                .and_then(|h| tree.node(h))
                .is_none_or(|n| n.fields().values().all(|v| early::fits(v, &mut left)))
        });
        if !small {
            return Ok(None);
        }
        let (rows, sure) = self.public_rows(tree, &self.edited)?;
        if !sure {
            return Ok(None);
        }
        let delta = self
            .player
            .row_delta(tree.next(), rows, Vec::new(), Vec::new(), &self.made)?;
        let Some(delta @ Value::Map(_)) = delta else {
            return Ok(None);
        };
        // Nothing public in it: an edit of what nobody but its creator sees. After one that was told, that all is as the
        // last part left it again (an undo at once) is told.
        if !self.told_early && !matches!(&delta, Value::Map(m) if m.contains_key(&2)) {
            return Ok(None);
        }
        let bytes = wire(Value::Map(BTreeMap::from([
            (1, Value::Uint(1)),
            (2, Value::Bytes(self.baseline_id().0.to_vec())),
            (3, Value::Uint(self.player.next())),
            (4, delta),
        ])))?;
        Ok((bytes.len() <= early::MOST).then_some(bytes))
    }

    /// Refused (`stream-write`) once a part's write was refused after it was played ([`PublicWriter::flush`]): what
    /// it would write next would name a part, or a chain, that is not on the disk. A writer opened anew recovers from
    /// the disk: a restart's, or the same process's (`serve.rs`, the public stream's thread).
    pub(super) fn whole_on_disk(&self) -> R<()> {
        if let Some(f) = &self.files {
            f.refused()?;
        }
        if self.broken {
            return Err(fault(
                "stream-write",
                "a part's write was refused after it was played",
            ));
        }
        Ok(())
    }
}
