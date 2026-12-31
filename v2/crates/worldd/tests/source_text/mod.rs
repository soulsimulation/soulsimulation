//! The engine's own source, for the tests that hold a rule against its text.

use std::path::Path;

/// The source of the module `at`, named from `v2/crates` (`worldd/src/acts`), by file: its own file and every file in
/// the folder of its name, so that a module split into that folder is still read whole. Test files are left out, by the
/// names `library_kinds` in `v2/tools/ci.sh` knows them by (`tests.rs`, `*_tests.rs`, a folder `tests`).
pub fn module(at: &str) -> Vec<(String, String)> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    let mut left = vec![crates.join(format!("{at}.rs")), crates.join(at)];
    while let Some(path) = left.pop() {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            if name != "tests" {
                left.extend(
                    std::fs::read_dir(&path)
                        .expect("a source folder")
                        .map(|e| e.expect("an entry").path()),
                );
            }
        } else if path.is_file()
            && name.ends_with(".rs")
            && name != "tests.rs"
            && !name.ends_with("_tests.rs")
        {
            let from = path.strip_prefix(&crates).expect("under crates");
            let text = std::fs::read_to_string(&path).expect("a source file");
            files.push((from.display().to_string(), text));
        }
    }
    assert!(!files.is_empty(), "no source of {at}");
    files.sort();
    files
}
