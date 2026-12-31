//! What a [`PublicWriter`] writes out: a batch, the pointer to the newest, and the word that the world is quiet.

use super::*;

impl<S: ObjectStore> PublicWriter<S> {
    pub fn flush(&mut self) -> R<()> {
        self.whole_on_disk()?;
        if self.chunks.is_empty() && !self.force_remainder {
            return Ok(());
        }
        if self.fresh && self.cursor > self.fresh_at {
            return self.fresh_generation();
        }
        if self.anew.is_some() {
            // #9486: taken, and held in the writer's copy: the first generation's baseline holds it.
            self.clear_pending();
            return Ok(());
        }
        // A ground that this cut makes too large to give whole begins the next generation, which holds the cut (#10197);
        // so does a new world's first cut, when it is large.
        if self.migration_cut.is_none()
            && !self.force_remainder
            && (self.begins_large()
                || self.grounds.borrow().grown(
                    &self.header,
                    self.rules(),
                    self.canonical.tree(),
                    self.touched.iter(),
                ))
        {
            self.fresh = true;
            return self.fresh_generation();
        }
        let began = trace::on().then(trace::now_ms);
        let mut lap = prof::Lap::start();
        // A cut of motion and fields set only (#3799): the published state with the touched nodes' rows replaced, its
        // digest worked out in place; any other cut, the public state whole. The same bytes either way.
        let delta = if self.incremental
            && !self.structural
            && !self.force_remainder
            && !self.records.is_empty()
            && self.migration_cut.is_none()
        {
            let tree = self.canonical.tree();
            // A moved node's row and those under it (#4192), each read once.
            let mut ids = self.touched.clone();
            let mut todo: Vec<Id> = self.moved.iter().copied().collect();
            while let Some(id) = todo.pop() {
                ids.insert(id);
                if let Some(h) = tree.handle(id) {
                    todo.extend(
                        tree.children(h)
                            .unwrap_or(&[])
                            .iter()
                            .filter_map(|c| tree.node(*c).map(|n| n.id())),
                    );
                }
            }
            ids.extend(&self.gone);
            ids.extend(self.name_one_turned(tree));
            let (rows, mut sure) = self.public_rows(tree, &ids)?;
            // A node taken out while a public flight is open is left to the whole cut: a flight's link to it, or a
            // flying node framed by it, is in rows (keys 4, 8 and 9) this cut does not hold. No flying node, no flight.
            sure &= self.gone.is_empty()
                || replica::stream::public::flying_ids(self.player.state())?.is_empty();
            // A link's row as the public state holds it: public, with no end a node here that is not public or is
            // hidden in a closed container (#3948); none once ended. An end that is no node, as a Soul, hides nothing:
            // the whole public state takes it so too (#9803). One with an end in flight is left to the whole cut.
            let links: Option<Vec<(Id, Option<Value>)>> = self
                .links
                .iter()
                .map(|id| match tree.link(*id) {
                    None => Some((*id, None)),
                    Some((ty, ends, owner, audience)) => {
                        let mut public = audience == Audience::Everyone;
                        for e in ends {
                            public &= match tree.node_state_of(e) {
                                Some(n) => {
                                    n.audience == Audience::Everyone && !self.hidden(tree, e)
                                }
                                None if tree.holds_node(e) => return None,
                                None => true,
                            };
                        }
                        Some((
                            *id,
                            public.then(|| {
                                replica::effects::LinkState {
                                    ty: ty.clone(),
                                    ends,
                                    owner,
                                    audience,
                                }
                                .to_value()
                            }),
                        ))
                    }
                })
                .collect();
            // Every leave of the cut arrived in it: no flight is open at the cut. A thing put into a closed container
            // leaves the public state with what is under it, its links and its timers (#3948): the whole cut. One taken
            // out is not in the published state, so its row makes the cut whole too: `row_delta` takes a row it does not
            // hold as a node made only when the cut made it (`made`).
            let landed = self.left.iter().all(|t| tree.flight(*t).is_none())
                && !self.moved.iter().any(|id| self.hidden(tree, *id));
            // A node made with links or timers already on it (a link made to its id before it was a node is attached
            // to it when it is made, `Tree` rule 7) makes the cut whole: those rows are not in this cut's, and whether
            // they are public changes with it (T-late review). Links and timers set in this cut are in its rows (an
            // activity offered: its node and the asker's member link, in one entry), so they leave it by rows.
            let bare = self.made.iter().all(|id| {
                tree.links_at(*id)
                    .iter()
                    .all(|e| self.links.contains(&e.link))
                    && tree
                        .timers()
                        .iter()
                        .all(|(timer, t)| t.node != *id || self.timers.contains(timer))
            });
            // A timer's row as the public state holds it: of a public live owner; none once cleared. One whose
            // owner is not live here (in flight) is left to the whole cut.
            let int = |n: i64| {
                u64::try_from(n).map_or_else(|_| Value::Nint(n.unsigned_abs() - 1), Value::Uint)
            };
            let timers: Option<Vec<(Id, Option<Value>)>> = self
                .timers
                .iter()
                .map(|id| match tree.timers().get(id) {
                    None => Some((*id, None)),
                    Some(t) => {
                        let owner = tree.node_state_of(t.node)?;
                        Some((
                            *id,
                            (owner.audience == Audience::Everyone && !self.hidden(tree, t.node))
                                .then(|| {
                                    Value::Map(BTreeMap::from([
                                        (1, t.node.to_value()),
                                        (2, int(t.due)),
                                        (3, Value::Text(t.name.clone())),
                                    ]))
                                }),
                        ))
                    }
                })
                .collect();
            // Why a cut is whole, for the profile (#5282): it changes nothing written.
            prof::cause(match (&timers, &links, landed, bare, sure) {
                (None, ..) => "whole:timer-owner-not-live",
                (_, None, ..) => "whole:link-end-in-flight",
                (_, _, false, ..) => "whole:not-landed",
                (_, _, _, false, _) => "whole:made-with-links-or-timers",
                (_, _, _, _, false) => "whole:row-not-live",
                _ => "rows",
            });
            match (timers, links, landed && bare && sure) {
                (Some(timers), Some(links), true) => {
                    let d = self
                        .player
                        .row_delta(tree.next(), rows, timers, links, &self.made)?;
                    if d.is_none() {
                        prof::cause("whole:rows-not-in-place");
                    }
                    d
                }
                _ => None,
            }
        } else {
            prof::cause(if self.structural {
                "whole:structural"
            } else if self.force_remainder {
                "whole:remainder"
            } else if self.records.is_empty() {
                "whole:no-records"
            } else {
                "whole:other"
            });
            None
        };
        let (after, after_digest) = match &delta {
            Some(d) => (None, self.player.digest_with(d)?),
            None => {
                let a = self.shown(self.canonical.tree())?;
                // In the generation's own digest (#8923).
                let h = replica::stream::public::digest_in(self.baseline_id().1, &a)?;
                (Some(a), h)
            }
        };
        lap.mark(1);
        prof::count(0, 0, after.is_some() as u64);
        self.whole_cuts += after.is_some() as u64;
        if self.records.is_empty()
            && let Some(after) = &after
            && same_but_version(self.player.state(), after)
            && !self.force_remainder
        {
            return Ok(());
        }
        let expected = self.player.version();
        let version = self.canonical.version();
        let mut cursor = expected;
        let mut gaps = Vec::new();
        for record in &self.records {
            let seq = seq_at(&self.header, record)?.0;
            if seq < cursor {
                return Err(fault("stream-sequence", "public entry order"));
            }
            if seq > cursor {
                gaps.push((cursor, seq - cursor));
            }
            cursor = seq
                .checked_add(1)
                .ok_or_else(|| fault("stream-sequence", "overflow"))?;
        }
        if cursor < version {
            gaps.push((cursor, version - cursor));
        }
        // The records are lent to the part's value, never copied (#5282).
        let value = Value::Map(BTreeMap::from([
            (1, Value::Bytes(self.header.hash().to_bytes())),
            (2, Value::Array(std::mem::take(&mut self.records))),
        ]));
        let part = encode(&value).map_err(|e| fault("encoding", e.to_string()));
        if let Value::Map(mut m) = value
            && let Some(Value::Array(records)) = m.remove(&2)
        {
            self.records = records;
        }
        let part = part?;
        let at = self
            .canonical
            .tree()
            .time()
            .iter()
            .rev()
            .find_map(|t| {
                if let TimeEffect::Mapping(m) = t {
                    Some(m.world_us)
                } else {
                    None
                }
            })
            .unwrap_or(0);
        let window = self.window.unwrap_or(at.div_euclid(stream::PERIOD_US));
        let mut sp = StreamPart {
            number: self.player.next(),
            from: window * stream::PERIOD_US,
            to: (window + 1) * stream::PERIOD_US,
            first: self
                .records
                .first()
                .and_then(|r| {
                    if let Value::Map(m) = r {
                        if let Some(Value::Uint(n)) = m.get(&1) {
                            Some(*n)
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                })
                .unwrap_or(version),
            entries: self.records.len() as u64,
            part,
            hash: Some(after_digest.clone()),
            gaps,
            carried: Vec::new(),
        };
        // The end covers every actual public effect in this cut, even across a still interval.
        if let Some(last) = self.records.last() {
            sp.to = sp.to.max(seq_at(&self.header, last)?.1);
        }
        // A returned public child can become live without being canonically touched by Return. Bind its
        // actual query version, including zero for an ordinary checkpoint's formerly flying child.
        // A cut by rows (#3799) lands no flight, so no flying child becomes live in it.
        let flying = replica::stream::public::flying_ids(self.player.state())?;
        if let Some(after) = after.as_ref().filter(|_| !flying.is_empty()) {
            let before = object_map(&wire(self.player.state().clone())?)?;
            let Value::Array(old_rows) = &before[&2] else {
                unreachable!("validated projection")
            };
            let Value::Map(after_map) = after else {
                unreachable!("validated projection")
            };
            let Value::Array(new_rows) = &after_map[&2] else {
                unreachable!("validated projection")
            };
            for row in new_rows {
                let Value::Array(row) = row else {
                    unreachable!("validated pair")
                };
                let id = replica::effects::read_id(&row[0])?;
                // Only a flying id is looked up among the old rows: a scan per row is quadratic in the view (#3799).
                if !flying.contains(&id) || self.changes.contains_key(&id) {
                    continue;
                }
                let existed = old_rows
                    .iter()
                    .any(|r| matches!(r,Value::Array(p) if p.first()==Some(&id.to_value())));
                if !existed {
                    let query = wire(Value::Map(BTreeMap::from([
                        (1, Value::Uint(1)),
                        (2, id.to_value()),
                    ])))?;
                    let node = object_map(&self.canonical.query(&query)?)?;
                    let version = obj_uint(&node, 10)?;
                    self.changes.insert(id, version);
                }
            }
        }
        // A whole cut names change versions only of nodes in the state before or after it: one left out (C5) is
        // in neither, and a reader refuses a version for it.
        let rows_of = |v: &Value| -> std::collections::BTreeSet<Id> {
            match v {
                Value::Map(m) => match m.get(&2) {
                    Some(Value::Array(rows)) => rows
                        .iter()
                        .filter_map(|r| match r {
                            Value::Array(p) => {
                                p.first().and_then(|i| replica::effects::read_id(i).ok())
                            }
                            _ => None,
                        })
                        .collect(),
                    _ => Default::default(),
                },
                _ => Default::default(),
            }
        };
        let shown_ids = after.as_ref().map(|a| {
            let mut ids = rows_of(a);
            ids.extend(rows_of(self.player.state()));
            ids
        });
        // A cut by rows names versions only of nodes in the published state or made with a row in its delta, as a
        // whole cut names them only of nodes in the state before or after it: one it made and took out again, or one
        // left out (C5) that a remove took out, is in neither.
        let made_rows: std::collections::BTreeSet<Id> = match &delta {
            Some(Value::Map(d)) => match d.get(&2) {
                Some(Value::Array(rows)) => rows
                    .iter()
                    .filter_map(|r| match r {
                        Value::Array(p) if p.len() == 2 => replica::effects::read_id(&p[0]).ok(),
                        _ => None,
                    })
                    .collect(),
                _ => Default::default(),
            },
            _ => Default::default(),
        };
        // A whole cut's rows that differ from the published state: its context's delta, and what the words index
        // is brought up to date from (#4192).
        let whole_delta = match &after {
            Some(after) => Some(replica::stream::public::context_delta(
                self.player.state(),
                after,
            )?),
            None => None,
        };
        // A node whose fields name a thing put into a closed container, or taken out, has another row though no entry
        // wrote it (#9226): it changed at this cut, as every row that differs is bound to a version.
        let differs = whole_delta.as_ref().or(delta.as_ref());
        if let Some(Value::Map(d)) = differs.filter(|_| self.unnames)
            && let Some(Value::Array(rows)) = d.get(&2)
        {
            for row in rows {
                let Value::Array(pair) = row else { continue };
                if let [id, _] = pair.as_slice() {
                    let id = replica::effects::read_id(id)?;
                    if !self.changes.contains_key(&id) && self.player.holds(id)? {
                        self.changes.insert(id, version);
                    }
                }
            }
        }
        let mut changed = Vec::new();
        for (i, v) in &self.changes {
            if shown_ids.as_ref().is_some_and(|s| !s.contains(i))
                || after.is_none() && !made_rows.contains(i) && !self.player.holds(*i)?
            {
                continue;
            }
            changed.push((*i, *v));
        }
        lap.mark(2);
        // The part's words first, read from the deltas the context then takes, never copied (#5282).
        let (text, held) =
            self.words_after(after.as_ref(), delta.as_ref(), whole_delta.as_ref())?;
        lap.mark(5);
        let cut_delta = match (after.is_some(), whole_delta, delta) {
            (true, whole, _) => whole.expect("a whole cut has its delta"),
            (false, _, Some(delta)) => delta,
            (false, _, None) => unreachable!("a cut is worked out whole or by rows"),
        };
        // The digests are already worked out: the player's state's, and the cut's above (#4192). Hashing either
        // state again was a sixth of the writer's core at 500 agents.
        let (baseline_hash, baseline_format) = self.baseline_id();
        // #8380: a node row changed only in some rows of one field (a land edit's terrain tiles) goes as those rows.
        let cut_delta = replica::stream::public::compacted(self.player.state(), cut_delta)?;
        let context = replica::stream::public::context_of(
            &baseline_hash,
            baseline_format,
            self.player.digest(),
            &after_digest,
            cut_delta,
            self.cursor,
            &self.duplicates,
            &changed,
        )?;
        lap.mark(2);
        let mut value = object_map(&sp.to_bytes()?)?;
        value.insert(10, Value::Bytes(context));
        let bytes = wire(Value::Map(value))?;
        // Validate exactly as the native/WASM reader before storing or publishing bytes.
        let number = self.player.next();
        let chunk = wire(Value::Map(BTreeMap::from([
            (1, Value::Uint(self.chunk_start)),
            (
                2,
                Value::Array(
                    self.chunks
                        .iter()
                        .map(|b| Value::Bytes(b.clone()))
                        .collect(),
                ),
            ),
        ])))?;
        lap.mark(3);
        let hash = |b: &[u8]| replica::ids::sha256(b).to_vec();
        let manifest = wire(Value::Map(BTreeMap::from([
            (1, Value::Bytes(self.seed.clone())),
            (2, Value::Bytes(self.head.clone().unwrap_or_default())),
            (3, Value::Bytes(hash(&chunk))),
            (4, Value::Uint(number)),
            (5, Value::Bytes(hash(&bytes))),
            (6, Value::Bytes(hash(&text))),
            (7, Value::Uint(self.cursor)),
        ])))?;
        // A part's files are written, then synced together, one wait, then named (#2803 follow-up): its recovery
        // objects (named by their hashes, to the spool, R15; a store's are put as before), the chain's head, the part
        // and text files, and the pointer. Each is synced before its name (B1-7) and named after every file it
        // names: the objects before the head, the head before the part's files (a killed publication replays the
        // same committed bytes, never a new cut at an orphan file's address), the files before the pointer. Before,
        // each of those four steps waited on its own syncs, and on a disk shared with other writers the stream fell
        // minutes behind the world. With the part writer's thread ([`PublicWriter::write_beside`]) all of that is its
        // work, in this order, while this thread cuts the next part.
        let mut files = PartFiles::default();
        self.put_all_into(&[&chunk, &bytes, &text, &manifest], &mut files)?;
        lap.mark(4);
        self.player.play(&bytes)?;
        // From here a refused write leaves the published state ahead of the disk: final for this writer.
        self.broken = true;
        lap.mark(6);
        self.commit_into(&manifest, &mut files)?;
        lap.mark(7);
        let (part_file, text_file) = (
            self.generation_dir().join(number.to_string()),
            self.generation_dir().join(format!("{number}.text")),
        );
        // A removal while the part was cut (W7, #2826): the local file is written without its rows, derived from the
        // store as rule 10 says; the recovery object keeps the bytes as cut, never served.
        let list = self.text.as_ref().map(|store| store.redactions());
        let derived = match &list {
            Some(list) => purge_text(&text, list)?,
            None => None,
        };
        files.files.push((part_file, bytes));
        let with_text = derived.is_none();
        if with_text {
            files.files.push((text_file.clone(), text.clone()));
        }
        self.last_to = Some(sp.to);
        // The pointer goes with them unless the part starts a generation (its pointer names the new baseline, written
        // after it) or a removal's text is derived (written on its own below, before the pointer).
        let generation_full =
            self.generation_parts > 0 && self.player.next() >= self.generation_parts;
        let with_pointer = !generation_full && with_text;
        if with_pointer {
            let (pointer, at) = self.pointer_bytes(None)?;
            files.pointer = Some((self.dir.join(POINTER), pointer, at));
        }
        files.text = Some(PartText {
            path: text_file,
            words: text,
            derived,
            list,
        });
        files.durable = self.cursor;
        self.sheets(self.generation_dir(), None)?;
        self.named.handed(); // #11186: it waits from here until its pointer is named
        self.send(Op::Part(Box::new(files)))?;
        // #7986: what the part's text gave a reader, held from now on (a cut that failed before here wrote none)
        self.held = Some(held);
        self.held_at = self.cut_at;
        lap.mark(8);
        if let Some(began) = began {
            let wall = trace::now_ms();
            eprintln!(
                "stream-trace part {number} [{}, {}] ms, {} entries, {}: cut began {} ms after its end, handed to its writer in {} ms",
                sp.from.div_euclid(1000),
                sp.to.div_euclid(1000),
                sp.entries,
                if after.is_some() { "whole" } else { "by rows" },
                began - sp.to.div_euclid(1000),
                wall - began
            );
        }
        self.clear_pending();
        if self.rollover_due() {
            self.rollover()?;
        }
        // The cut has just published the source's public state: the next idle need not project it again to find the
        // world still (C4; at 500 agents that projection was most of the writer's core).
        if self.migration_cut.is_none() {
            self.still_at = Some((
                self.canonical.version(),
                self.player.version(),
                self.player.next(),
            ));
        }
        lap.mark(9);
        if !with_pointer {
            let (pointer, at) = self.pointer_bytes(None)?;
            self.send(Op::Pointer(self.dir.join(POINTER), pointer, at))?;
        }
        self.quiet_from = self.last_to;
        self.broken = false;
        lap.mark(10);
        // Old generations' deletes once the part is out: they never hold it back from the page.
        self.delete_some(DELETES_PER_PART);
        lap.mark(9);
        prof::count(0, 1, 0);
        Ok(())
    }

    /// The pointer written with no new part: at an open, a fresh generation, or a still world's quiet time.
    pub(super) fn pointer(&self, quiet: Option<i64>) -> R<()> {
        if self.anew.is_some() {
            return Ok(());
        }
        let (bytes, mut shown) = self.pointer_bytes(quiet)?;
        shown.part_ended = None;
        self.send(Op::Pointer(self.dir.join(POINTER), bytes, shown))
    }

    /// The pointer's bytes now, and what it shows by its anchor, taking the newest part for a new one.
    fn pointer_bytes(&self, quiet: Option<i64>) -> R<(Vec<u8>, Shown)> {
        // The anchor pairs the world's time with the machine's wall clock, which viewers compare with their own: the
        // world's clock runs ahead of the machine's by a step (O10, `measures::CLOCK_AHEAD_MS`).
        let (wall, ahead) = super::io::wall();
        let real = wall.saturating_add(ahead.saturating_mul(1000));
        let world =
            mapped_now(self.canonical.tree().time(), self.clock_seed, real).or_else(|_| {
                if self.canonical.tree().time().is_empty() {
                    Ok(0)
                } else {
                    Err(fault("stream-clock", "no applicable mapping"))
                }
            })?;
        let pointer = Pointer {
            newest: self.player.next().checked_sub(1),
            period: stream::PERIOD_US,
            header: self.header.hash().to_bytes(),
            newest_to: self.last_to,
            anchor_world: world,
            anchor_wall_ms: u64::try_from(wall.div_euclid(1000))
                .map_err(|_| fault("stream-clock", "negative wall time"))?,
            quiet_until: quiet,
        };
        let mut value = object_map(&pointer.to_bytes()?)?;
        value.insert(8, Value::Bytes(self.baseline_id().0.to_vec()));
        if let Some((from, version, number, hash)) = &self.handoff {
            value.insert(
                9,
                Value::Array(vec![
                    Value::Uint(*version),
                    Value::Uint(*number),
                    Value::Bytes(hash.clone()),
                ]),
            );
            value.insert(10, Value::Bytes(from.clone()));
        } else if let Some((version, number, hash)) = &self.legacy {
            value.insert(
                9,
                Value::Array(vec![
                    Value::Uint(*version),
                    Value::Uint(*number),
                    Value::Bytes(hash.clone()),
                ]),
            );
        }
        // Asleep (#2731, rule 13): still until the next due change, `[]` when none is due.
        if let Some(due) = self.asleep {
            value.insert(11, Value::Array(due.map(int).into_iter().collect()));
        }
        let shown = Shown {
            wall_ms: self.last_to.max(quiet).map(|shown| {
                wall.div_euclid(1000)
                    .saturating_sub(world.saturating_sub(shown).div_euclid(1000))
            }),
            part_ended: self
                .last_to
                .map(|end| wall.saturating_sub(world.saturating_sub(end))),
        };
        Ok((wire(Value::Map(value))?, shown))
    }

    /// The wall time, ms, at which the newest world time this stream's pointer names fell; none before its first.
    pub fn shown_wall_ms(&self) -> Option<i64> {
        Some(
            self.shown_wall_ms
                .load(std::sync::atomic::Ordering::Relaxed),
        )
        .filter(|w| *w != i64::MIN)
    }

    /// Before the world exits to sleep (#2731, rule 13): what is open is written, and the pointer says the world is
    /// still up to now and until `next_due`, the world time of its next due change (none: nothing is due). Refused
    /// (`stream-sleep`) when the published state is not the world's, as then it is not still. Answered once that
    /// pointer is on the disk, the part writer's thread having written all before it.
    pub fn sleep(&mut self, real: i64, next_due: Option<Micros>) -> R<()> {
        self.flush()?;
        self.asleep = Some(next_due);
        let wrote = self.quiet_now(real);
        self.asleep = None;
        if wrote? {
            self.wait_written()
        } else {
            Err(fault("stream-sleep", "the public stream is not still"))
        }
    }

    pub fn idle(&mut self, real: i64) -> R<()> {
        self.early.let_go();
        self.quiet_now(real).map(|_| ())
    }

    /// #6893: every record before world time `to` has been pushed; idle cuts and quiet time stay at or before it.
    pub fn reached(&mut self, to: Micros) {
        self.reached = Some(self.reached.map_or(to, |r| r.max(to)));
    }

    /// #6893: after a start, before the world says how far it has handed: what the recovered stream holds (its newest
    /// part's end, else nothing). The log's catch-up records queued behind it may still belong to its open half
    /// second, so until [`PublicWriter::reached`] says more an idle cuts nothing and calls nothing still past it.
    pub fn reached_restored(&mut self) {
        self.reached(self.last_to.unwrap_or(Micros::MIN));
    }

    /// The started joint activities with two or more members in the public state (#6808), counted when
    /// [`ACTIVITIES_EVERY_US`] of world time has passed since the last count (the first, at once); none between, or
    /// before the world's clock is mapped. The rule is general: an activity node of any kind (its fields decode as
    /// `replica::activity::Node`) that is public, not kept out in a closed container, started, and whose members row
    /// holds two or more. Asked on the stream's thread, never the clock's; it reads the writer's own copy and refuses
    /// nothing, so it never stops the stream.
    pub fn activities(&mut self, real: i64) -> Option<u64> {
        let world = mapped_now(self.canonical.tree().time(), self.clock_seed, real).ok()?;
        if self
            .counted_at
            .is_some_and(|at| world < at.saturating_add(ACTIVITIES_EVERY_US))
        {
            return None;
        }
        self.counted_at = Some(world);
        Some(self.count_activities())
    }

    fn count_activities(&self) -> u64 {
        use replica::activity::{F_MEMBERS, F_STATE, Node, State};
        let tree = self.canonical.tree();
        let mut n = 0;
        let mut todo = vec![tree.root()];
        while let Some(h) = todo.pop() {
            let Some(node) = tree.node(h) else { continue };
            let f = node.fields();
            // The cheap test first: only a node whose state field says started and whose members row holds two.
            if f.get(&F_STATE) == Some(&Value::Uint(2))
                && matches!(f.get(&F_MEMBERS), Some(Value::Array(m)) if m.len() >= 2)
                && Node::from_fields(f).is_ok_and(|a| a.state == State::Started)
                && self.visible(tree, node.id())
            {
                n += 1;
            }
            todo.extend_from_slice(tree.children(h).unwrap_or_default());
        }
        n
    }

    /// [`PublicWriter::idle`]: whether it wrote the pointer quiet.
    pub(super) fn quiet_now(&mut self, real: i64) -> R<bool> {
        self.whole_on_disk()?;
        if self.anew.is_some() {
            return self.anew_still(real, self.asleep.is_some());
        }
        if self.canonical.tree().time().is_empty() && self.clock_seed.is_none() {
            return Ok(false);
        }
        let world = mapped_now(self.canonical.tree().time(), self.clock_seed, real)?;
        // #6893: never past what the world has handed (a sleeping world has handed all: the stream drained it). Told how
        // far it has handed, that is the whole wait: no record before it is still to come, so a half second is cut as soon
        // as the world has handed past its end, not SETTLE_US of clock later (cut by its next record, a part waited ~10 ms;
        // by the clock, ~110 ms more, and that swing on a page's fixed poll put parts 750 ms apart). Not told yet (a
        // writer without a world thread), the clock less SETTLE_US as before.
        let settled = match (self.reached, self.asleep) {
            (Some(r), None) => world.min(r),
            _ => world.saturating_sub(SETTLE_US),
        };
        if self
            .window
            .is_some_and(|w| settled >= (w + 1) * stream::PERIOD_US)
        {
            self.flush()?;
        }
        if !self.records.is_empty() {
            return Ok(self.held_by(Hold::Open, world));
        }
        // Every PUBLIC_QUIET_EVERY_US of world time (rule 11); a sleeping world's pointer is written when asked for.
        let quiet = settled;
        // #6893: a fresh start before the world's first word holds nothing to call still.
        if quiet == Micros::MIN {
            return Ok(false);
        }
        if self.asleep.is_none()
            && self
                .quiet_from
                .is_some_and(|q| quiet < q.saturating_add(PUBLIC_QUIET_EVERY_US))
        {
            // Due again only once the world hands past it: a world whose hand stands still holds it here.
            return Ok(self.held_by(Hold::NotHanded, world));
        }
        // #8092: none while the part writer has a step waiting or at hand. Each is synced, and on a disk whose sync takes
        // longer than PUBLIC_QUIET_EVERY_US they queued faster than they were written, every one but the newest already
        // out of date, and the next part waited behind them all (6 still seconds, a part 14 s late). The first idle
        // after the writer is done makes one, up to then; a sleeping world's, its last, is always made.
        if self.asleep.is_none() && self.files.as_ref().is_some_and(FilesThread::busy) {
            return Ok(self.held_by(Hold::Writing, world));
        }
        let mut lap = prof::Lap::start();
        let at = (
            self.canonical.version(),
            self.player.version(),
            self.player.next(),
        );
        if self.still_at != Some(at) {
            #[cfg(test)]
            tests::IDLE_PROJECTIONS.set(tests::IDLE_PROJECTIONS.get() + 1);
            let current = self.shown(self.canonical.tree())?;
            if !same_but_version(self.player.state(), &current) {
                lap.mark(11);
                // Chunks not yet in a part are a part to come, not a difference that stays.
                let why = if self.chunks.is_empty() {
                    Hold::Differs
                } else {
                    Hold::Open
                };
                return Ok(self.held_by(why, world));
            }
            self.still_at = Some(at);
        }
        lap.mark(11);
        self.pointer(Some(quiet))?;
        self.quiet_from = Some(quiet);
        self.held_back.moved();
        lap.mark(12);
        Ok(true)
    }

    /// [`PublicWriter::quiet_now`] held by `why` at world time `now`: said once it has stood still a while (#9104), so
    /// a stuck stream is seen. → false, nothing written.
    fn held_by(&mut self, why: Hold, now: Micros) -> bool {
        if let Some(words) = self.held_back.held(why, now, self.player.next()) {
            eprintln!("{words}");
        }
        false
    }
}
