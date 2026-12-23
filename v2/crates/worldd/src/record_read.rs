//! What a sync answer asks of a stored record, read from its bytes once (#8109).
//!
//! Every record a client asks for was decoded three times on the one sync thread, for each client again: whom it is
//! withheld from ([`crate::closed::Withhold::withholds_record`]), the public name and the public words that go beside
//! it ([`crate::views::names`]). With 50 clients that was 88 % of the thread's work. A record is named by the hash of
//! its bytes, so what is read of it never changes: it is kept by that hash. Nothing here says who may see what, which
//! depends on the asker and the tree and is asked anew each time.

use crate::closed::ends_of;
use replica::effects::read_id;
use replica::encode::{Value, decode};
use replica::ids::Id;
use std::collections::BTreeMap;
use std::sync::Arc;

/// What is asked of one record.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct RecordRead {
    /// The node it is of (its field 1): none for a chunk of a node's children, and for one that does not read.
    pub(crate) id: Option<Id>,
    /// A chunk of a node's children (#6675): no node, and its children's hashes.
    pub(crate) chunk: bool,
    /// What its links end at, and what its fields name.
    pub(crate) ties: Vec<Id>,
    /// For a record everyone sees: the hash its name goes by.
    pub(crate) name: Option<[u8; 32]>,
    /// For a record everyone sees: the text references its fields hold.
    pub(crate) words: Vec<Id>,
}

impl RecordRead {
    pub fn of(record: &[u8]) -> RecordRead {
        let Ok(Value::Map(m)) = decode(record).map(|d| d.value) else {
            return RecordRead::default();
        };
        let mut out = RecordRead {
            id: m.get(&1).and_then(|v| read_id(v).ok()),
            chunk: !m.contains_key(&1) && m.contains_key(&10),
            ties: m.get(&9).map(ends_of).unwrap_or_default(),
            ..RecordRead::default()
        };
        let fields = m.get(&6);
        if let Some(fields) = fields {
            replica::unnamed::ids(fields, &mut |id| out.ties.push(id));
        }
        let everyone =
            matches!(m.get(&5), Some(Value::Map(a)) if a.get(&1) == Some(&Value::Uint(1)));
        if everyone && let Some(Value::Map(fields)) = fields {
            if let Some(Value::Bytes(name)) = fields.get(&4) {
                out.name = name.as_slice().try_into().ok();
            }
            out.words = (fields.values())
                .filter_map(replica::audience::reference)
                .collect();
        }
        out
    }

    /// About how many bytes keeping this takes, under a hash of `hash` bytes.
    fn bytes(&self, hash: usize) -> u64 {
        let ids = (self.ties.capacity() + self.words.capacity()) * size_of::<Id>();
        let key = size_of::<Vec<u8>>() + hash;
        (key + size_of::<Arc<RecordRead>>()
            + 2 * size_of::<usize>()
            + size_of::<RecordRead>()
            + ids) as u64
    }
}

/// One half of [`Reads`], and about how many bytes it takes.
#[derive(Default)]
struct Half {
    by: BTreeMap<Vec<u8>, Arc<RecordRead>>,
    bytes: u64,
}

/// How many records' reads one of the two halves of [`Reads`] holds.
const HALF: usize = 1 << 15;

/// The reads of the records lately asked for, by their hash: at most two halves of [`HALF`]. A full half becomes the
/// old one, and an old half's reads that nobody asked for since are let go with it.
#[derive(Default)]
pub struct Reads {
    new: Half,
    old: Half,
    /// How many records were read from their bytes.
    #[cfg(test)]
    pub(crate) read: usize,
}

impl Reads {
    /// What is read of the record `bytes`, whose hash is `hash`.
    pub fn of(&mut self, hash: &[u8], bytes: &[u8]) -> Arc<RecordRead> {
        if let Some(r) = self.new.by.get(hash) {
            return r.clone();
        }
        let was = self.old.by.remove(hash);
        if let Some(r) = &was {
            self.old.bytes -= r.bytes(hash.len());
        }
        let read = was.unwrap_or_else(|| {
            #[cfg(test)]
            {
                self.read += 1;
            }
            Arc::new(RecordRead::of(bytes))
        });
        if self.new.by.len() >= HALF {
            self.old = std::mem::take(&mut self.new);
        }
        self.new.bytes += read.bytes(hash.len());
        self.new.by.insert(hash.to_vec(), read.clone());
        read
    }

    /// How many reads are kept, and about how many bytes they take.
    pub fn held(&self) -> (u64, u64) {
        let records = self.new.by.len() + self.old.by.len();
        (records as u64, self.new.bytes + self.old.bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A read in use stays while others come and go, and no more than two halves are held.
    #[test]
    fn the_reads_in_use_stay_and_the_rest_are_let_go() {
        let mut reads = Reads::default();
        let hash = |n: usize| n.to_be_bytes().to_vec();
        for n in 0..3 * HALF {
            reads.of(&hash(n), &[]);
            reads.of(b"in use", &[]);
            assert!(reads.held().0 <= 2 * HALF as u64);
        }
        assert_eq!(reads.read, 3 * HALF + 1);
        // The gauge is what the halves hold, after all that came and went.
        let halves = [&reads.new, &reads.old].map(|h| {
            let bytes = h.by.iter().map(|(k, r)| r.bytes(k.len())).sum::<u64>();
            assert_eq!(h.bytes, bytes);
            bytes
        });
        assert_eq!(reads.held().1, halves[0] + halves[1]);
        reads.of(&hash(0), &[]);
        assert_eq!(
            reads.read,
            3 * HALF + 2,
            "one long out of use is read again"
        );
    }
}
