//! Which of a world's uploads its recorded past needs: what a world tells its gateway, so that a creator who clears
//! unused uploads never takes a model away that a replay still asks for.
//!
//! 1. **A name** is an upload's hash, `1220` and 64 lowercase hex digits, as the gateway keeps its file. Only a kind
//!    a creator defined names one ([`model_of`]), so the past names an upload when a definition in it did, however
//!    soon that definition went again.
//! 2. **The world makes the list, the gateway reads it.** The archiver makes the public history from the log's first
//!    record again at each start and notes the names on the way (`v2/crates/archive`, `past.rs`): no stored minute is
//!    read for it. The list lies in the world's folder, beside its `uploads` ([`FILE`]).
//! 3. **It says up to when it is whole** ([`Past::to`], the machine's clock, µs from the Unix epoch, whatever the world's
//!    own clock says): every name the world was given before then is in it. A list that is missing or cut short says
//!    nothing ([`read`] gives `None`), which a reader never takes for "none".
//! 4. **Only models.** A frame, a mural or a screen may show an uploaded picture by its address, in words a Soul wrote;
//!    those are not looked through, so the gateway never calls a picture unused.

use crate::rules::json;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The list's file, in the world's folder: its `uploads` folder's name and `.past` ([`beside`]).
pub const FILE: &str = "uploads.past";
/// The first word of the list.
const FORMAT: &str = "souls-uploads-past/1";

/// What the recorded past needs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Past {
    /// Every upload named before this time, µs from the Unix epoch, is in `names`; `i64::MAX` for a world that never
    /// recorded a history.
    pub to: i64,
    pub names: BTreeSet<String>,
}

/// Whether `name` is an upload's hash as its file is named: `1220` and 64 lowercase hex digits.
pub fn is_hash(name: &str) -> bool {
    name.len() == 68
        && name.starts_with("1220")
        && name
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// What a definition's record says its model is when that is an upload: `upload:` and anything after it.
pub fn model_of(entry: &[u8]) -> Option<String> {
    let v = json::parse(std::str::from_utf8(entry).ok()?).ok()?;
    let m = v.get("looks")?.get("model")?.str()?;
    m.starts_with("upload:").then(|| m.to_owned())
}

/// The hash of the upload that a definition's record ([`crate::kinds::defined::ENTRY`]) names as its model.
pub fn named_in(entry: &[u8]) -> Option<String> {
    let model = model_of(entry)?;
    let hash = model.strip_prefix("upload:")?;
    is_hash(hash).then(|| hash.to_owned())
}

/// The list's file for the uploads kept in the folder `uploads`.
pub fn beside(uploads: &Path) -> PathBuf {
    let folder = uploads.file_name().unwrap_or_default().to_string_lossy();
    uploads.with_file_name(format!("{folder}.past"))
}

/// The list as its file holds it: a line `<format> <to> <how many>`, then a name a line.
pub fn text(to: i64, names: &BTreeSet<String>) -> String {
    let mut out = format!("{FORMAT} {to} {}\n", names.len());
    for name in names {
        out.push_str(name);
        out.push('\n');
    }
    out
}

/// The list `text` holds; `None` when it is not whole or not one.
pub fn read(text: &str) -> Option<Past> {
    let mut lines = text.strip_suffix('\n')?.split('\n');
    let mut first = lines.next()?.split(' ');
    if first.next() != Some(FORMAT) {
        return None;
    }
    let to = first.next()?.parse().ok()?;
    let many: usize = first.next()?.parse().ok()?;
    let mut names = BTreeSet::new();
    for line in lines {
        if !is_hash(line) {
            return None;
        }
        names.insert(line.to_owned());
    }
    (first.next().is_none() && names.len() == many).then_some(Past { to, names })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hash(pair: &str) -> String {
        format!("1220{}", pair.repeat(32))
    }

    #[test]
    fn a_list_reads_as_it_was_written_and_a_part_of_one_is_none() {
        for names in [vec![], vec![hash("ab")], vec![hash("ab"), hash("0c")]] {
            let names: BTreeSet<String> = names.into_iter().collect();
            let whole = text(7_000_000, &names);
            let to = 7_000_000;
            assert_eq!(read(&whole), Some(Past { to, names }));
            for cut in 0..whole.len() {
                assert_eq!(read(&whole[..cut]), None, "cut at {cut} of {whole:?}");
            }
        }
        assert_eq!(read("notes\n"), None);
        assert_eq!(read(&format!("{FORMAT} 7 1\nnot-a-hash\n")), None);
        assert_eq!(read(&format!("{FORMAT} 7 0 more\n")), None);
    }

    #[test]
    fn the_list_lies_beside_the_uploads() {
        for folder in ["w/uploads", "w/uploads/"] {
            assert_eq!(beside(Path::new(folder)), Path::new("w").join(FILE));
        }
    }

    #[test]
    fn only_a_record_whose_model_is_an_upload_names_one() {
        let entry = |model: &str| format!(r#"{{"looks":{{"model":"{model}"}}}}"#).into_bytes();
        let ab = hash("ab");
        assert_eq!(named_in(&entry(&format!("upload:{ab}"))), Some(ab));
        for other in ["upload:not-a-hash", "library/oak.glb", ""] {
            assert_eq!(named_in(&entry(other)), None, "{other}");
        }
        assert_eq!(named_in(b"{\"looks\":{}}"), None);
        assert_eq!(named_in(&[0xff, 0x00]), None);
    }
}
