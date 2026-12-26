//! The grounds a public generation gives as sheets (#10197, [`replica::stream::far`]): a ground so large that no page
//! could unpack it in the generation's first file. The generation's state names the sheets, and their files lie in the
//! generation's own folder, `g/<generation>/f/<hash>`: they are served as its parts are, to whoever may read those, and
//! they go when the folder goes, so a file is there as long as anything that names it. The next generation takes over
//! the files its state still names by a second name for the same file ([`Sheets`]), so an unchanged ground is on the
//! disk once.
//!
//! A ground is given so for a whole generation or not at all. One that grows past the line in the middle of a generation
//! begins the next ([`Grounds::grown`]), as a new world's does, whose log starts with it, and so does one that is large
//! already when its world, made before tiles were kept in blocks, is turned ([`Tree::tiles_in_blocks`]). A world turned
//! back begins the next too, which a build that reads no blocks goes on in.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use replica::effects::{Body, Change, Effect, Header, TransferRec};
use replica::encode::Value;
use replica::ids::{Hash, Id};
use replica::stream::far::{self, Far, File, TILES};
use replica::stream::public::{FAR_FORMAT, FORMAT};
use replica::tree::{NodeRef, Tree};
use replica::world_model::Audience;

use super::{Group, R, Taking, fault, io};
use crate::closed::{Closed, Inside};

/// Fields as the public's state holds them in place of the nodes' own.
pub(super) type Given = BTreeMap<(Id, u64), Value>;

/// Files written and synced at a time: each is open until then.
const TOGETHER: usize = 32;

/// What a generation leaves out, as `shown` takes it: what closed containers hold, and fields kept to some.
#[derive(Clone, Copy, Default)]
pub(super) struct Rules<'a> {
    pub(super) closed: Option<&'a Closed>,
    pub(super) keeps: Option<&'a Inside>,
}

impl Rules<'_> {
    /// Whether everyone may have `n`'s tiles: only then are there files of them.
    fn open(&self, tree: &Tree, n: &NodeRef<'_>) -> bool {
        let kept = |k: &Inside| {
            let mut tiles = BTreeMap::from([(TILES, Value::Uint(0))]);
            k.unkept(n.kind().as_str(), &mut tiles);
            tiles.is_empty()
        };
        n.audience() == Audience::Everyone
            && !self.closed.is_some_and(|c| c.hides(tree, n.id()))
            && !self.keeps.is_some_and(kept)
    }
}

/// The grounds the current generation gives as sheets, and their files.
#[derive(Default)]
pub(super) struct Grounds {
    of: BTreeMap<Id, Far>,
    /// The files in the generation's folder, those on their way there counted.
    there: BTreeSet<Hash>,
    /// Whether the grounds that stood when the world was known to keep its tiles in blocks were looked at, once
    /// ([`Grounds::grown`]).
    looked: Cell<bool>,
    /// Whether the world kept its tiles in blocks as the generation began, or was turned in it.
    blocks: Cell<bool>,
}

impl Grounds {
    fn from(ids: BTreeSet<Id>, blocks: bool) -> Grounds {
        Grounds {
            of: ids.into_iter().map(|id| (id, Far::default())).collect(),
            there: BTreeSet::new(),
            looked: Cell::new(false),
            blocks: Cell::new(blocks),
        }
    }

    /// The grounds of `tree` that a generation begun now gives as sheets: none in a world that keeps no blocks.
    pub(super) fn large(header: &Header, rules: Rules<'_>, tree: &Tree) -> BTreeSet<Id> {
        let mut ids = BTreeSet::new();
        if !tree.tiles_in_blocks(header) {
            return ids;
        }
        let mut todo = vec![tree.root()];
        while let Some(h) = todo.pop() {
            let Some(n) = tree.node(h) else { continue };
            if far::large(n.shared_fields()) && rules.open(tree, &n) {
                ids.insert(n.id());
            }
            todo.extend_from_slice(tree.children(h).unwrap_or_default());
        }
        ids
    }

    pub(super) fn begin(header: &Header, rules: Rules<'_>, tree: &Tree) -> RefCell<Grounds> {
        let blocks = tree.tiles_in_blocks(header);
        RefCell::new(Grounds::from(Grounds::large(header, rules, tree), blocks))
    }

    /// Those that a generation begun before gives so, as its `state` says.
    pub(super) fn named(header: &Header, state: &Value) -> RefCell<Grounds> {
        let (mut ids, mut blocks) = (BTreeSet::new(), header.tiles_in_blocks());
        if let Value::Map(m) = state
            && let Some(Value::Array(rows)) = m.get(&2)
        {
            for row in rows {
                if let Value::Array(row) = row
                    && let [id, Value::Map(node)] = row.as_slice()
                    && let Some(Value::Map(fields)) = node.get(&5)
                    && let Ok(id) = replica::effects::read_id(id)
                {
                    if let Some(Value::Map(_)) = fields.get(&TILES) {
                        ids.insert(id);
                    }
                    blocks |= id == header.zone && replica::tree::marked(fields);
                }
            }
        }
        RefCell::new(Grounds::from(ids, blocks))
    }

    /// Whether the next generation begins here: this one gives a ground whole that one begun now would not, one of
    /// `touched`, or, the first time this is asked of a world that keeps its tiles in blocks, any there is, for the entry
    /// that turned the world touched none of them; or the world was turned back in it.
    pub(super) fn grown<'a>(
        &self,
        header: &Header,
        rules: Rules<'_>,
        tree: &Tree,
        mut touched: impl Iterator<Item = &'a Id>,
    ) -> bool {
        if !tree.tiles_in_blocks(header) {
            return self.blocks.get();
        }
        self.blocks.set(true);
        if !self.looked.replace(true) {
            let now = Grounds::large(header, rules, tree);
            return now.iter().any(|id| !self.of.contains_key(id));
        }
        touched.any(|id| {
            !self.of.contains_key(id)
                && tree
                    .handle(*id)
                    .and_then(|h| tree.node(h))
                    .is_some_and(|n| far::large(n.shared_fields()) && rules.open(tree, &n))
        })
    }

    pub(super) fn are(&self, ids: &BTreeSet<Id>) -> bool {
        self.of.keys().eq(ids)
    }

    /// The format of a baseline whose state is made with these.
    pub(super) fn format(&self) -> u64 {
        if self.of.is_empty() {
            FORMAT
        } else {
            FAR_FORMAT
        }
    }

    /// What `tree`'s public state holds in place of these grounds' tiles. The files it names that are new wait for
    /// [`Grounds::files`].
    pub(super) fn given(&mut self, rules: Rules<'_>, tree: &Tree) -> R<Given> {
        // Asked at every part, also as a writer opened again goes through those it finds: the world may have been turned in
        // one of them, and turned back since.
        if tree
            .node(tree.root())
            .is_some_and(|n| replica::tree::marked(n.fields()))
        {
            self.blocks.set(true);
        }
        let mut given = Given::new();
        for (id, far) in &mut self.of {
            let Some(n) = tree.handle(*id).and_then(|h| tree.node(h)) else {
                continue;
            };
            if rules.open(tree, &n)
                && let Some(v) = far.field(*id, n.shared_fields(), true)?
            {
                given.insert((*id, TILES), v);
            }
        }
        Ok(given)
    }

    /// `e` as a part of this generation tells it: without the tiles it writes to one of these grounds, which the part's
    /// state gives as sheets. The first none: it writes none. The second none: nothing is left of it.
    pub(super) fn told(&self, e: &Effect) -> Option<Option<Effect>> {
        let ours = |node: &Id, field: u64| field == TILES && self.of.contains_key(node);
        let writes = |c: &Change| match c {
            Change::Create { node, fields, .. } => fields.contains_key(&TILES) && ours(node, TILES),
            Change::Set { node, field, .. } | Change::Rows { node, field, .. } => {
                ours(node, *field)
            }
            _ => false,
        };
        let any = !self.of.is_empty()
            && match &e.body {
                Body::Changes(cs) => cs.iter().any(|c| writes(&c.change)),
                Body::Transfer(TransferRec::Arrive { carried, .. }) => {
                    carried.iter().any(|c| writes(&c.change))
                }
                _ => false,
            };
        any.then(|| replica::unnamed::entry_unkept(e, &|node, field| ours(&node, field)))
    }

    /// The files named so far that the generation's folder does not hold: on their way there from now on.
    pub(super) fn files(&mut self) -> Vec<File> {
        let mut files: Vec<File> = self.of.values_mut().flat_map(Far::take).collect();
        files.retain(|(hash, _)| self.there.insert(*hash));
        files
    }

    /// The next generation begins with these grounds: the files it takes over from the last one's folder.
    pub(super) fn go_on(&mut self) -> Vec<Hash> {
        let named: BTreeSet<Hash> = self.of.values().flat_map(Far::named).collect();
        self.there.retain(|h| named.contains(h));
        self.there.iter().copied().collect()
    }
}

/// Where a generation's ground files are, in its folder.
pub(super) const FOLDER: &str = "f";

/// Ground files for a generation's folder: those it takes over from the generation before, and new ones. Written before
/// anything that names them.
pub(super) struct Sheets {
    pub(super) generation: PathBuf,
    pub(super) over: Option<(PathBuf, Vec<Hash>)>,
    pub(super) files: Vec<File>,
}

impl Sheets {
    pub(super) fn is_empty(&self) -> bool {
        self.files.is_empty() && self.over.as_ref().is_none_or(|(_, names)| names.is_empty())
    }

    pub(super) fn bytes(&self) -> usize {
        self.files.iter().map(|(_, b)| b.len()).sum()
    }

    pub(super) fn write(&self) -> R<()> {
        let to = self.generation.join(FOLDER);
        let at =
            |folder: &Path, hash: &Hash| folder.join(replica::encode::to_hex(&hash.to_bytes()));
        for files in self.files.chunks(TOGETHER) {
            let paths: Vec<PathBuf> = files.iter().map(|(hash, _)| at(&to, hash)).collect();
            let (mut groups, mut taking) = ([Group::default()], Taking::new());
            for (path, (_, bytes)) in paths.iter().zip(files) {
                groups[0].immutable(path, bytes, &mut taking)?;
            }
            Group::sync(&mut groups)?;
            groups[0].name()?;
        }
        let Some((from, names)) = self.over.as_ref().filter(|(_, names)| !names.is_empty()) else {
            return Ok(());
        };
        let from = from.join(FOLDER);
        fs::create_dir_all(&to).map_err(io)?;
        for hash in names {
            let (was, now) = (at(&from, hash), at(&to, hash));
            match fs::hard_link(&was, &now) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                // A disk with no second names, or too many of them: a copy.
                Err(_) => {
                    let bytes = fs::read(&was)
                        .map_err(|e| fault("stream-write", format!("a ground's file: {e}")))?;
                    super::immutable(&now, &bytes)?;
                }
            }
        }
        Ok(())
    }
}
