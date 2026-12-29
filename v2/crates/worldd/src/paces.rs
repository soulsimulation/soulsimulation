//! A world's own paces for walk, jog and run (#8641), kept as `world.json`'s `arrival` is: the host's wish in the world's
//! folder, `"paces": [walk, jog, run]` in mm a second ([`run`], `worldd pace`), read at each start and written on the
//! world's root by the start that first goes by it (`Clock::put_paces`, [`replica::paces::F_PACES`]). The root says what
//! holds: a start whose `world.json` names no paces goes by it, so a fork, or a folder restored without its
//! `world.json`, goes on at the paces it had. A world that names none in either goes at the engine's own, and nothing of
//! this is written.

use std::path::Path;

use replica::effects::Refusal;
use replica::rules::json::{self, Value as Json};
use replica::tree::Tree;
use sim::gaits::Paces;

type R<T> = Result<T, String>;

/// `world.json`'s key.
const KEY: &str = "paces";

fn why(r: Refusal) -> String {
    format!("{}: {}", r.name, r.detail)
}

/// `paces` in words, m/s.
pub fn said(paces: &Paces) -> String {
    let [walk, jog, run] = paces.mm().map(|mm| mm as f64 / 1000.0);
    format!("walk {walk}, jog {jog}, run {run} m/s")
}

/// The paces `world.json` asks for: none when it names none, an error when what it names cannot be a world's paces.
pub fn wished(meta: &Json) -> R<Option<Paces>> {
    let Some(v) = meta.get(KEY) else {
        return Ok(None);
    };
    let whole = |v: &Json| match v {
        Json::Int(n) => u64::try_from(*n).ok(),
        _ => None,
    };
    let three = match v.arr() {
        Some([walk, jog, run]) => whole(walk).zip(whole(jog)).zip(whole(run)),
        _ => None,
    };
    let ((walk, jog), run) = three.ok_or("world.json: paces is [walk, jog, run], mm a second")?;
    Paces::from_mm([walk, jog, run]).map(Some).map_err(why)
}

/// The paces the root of `tree` says its world goes at, else the engine's own. One whose record this engine cannot go by
/// starts all the same, at the engine's own, and says so: a pace never keeps a world from starting.
pub fn held(tree: &Tree) -> Paces {
    let read = match tree.node(tree.root()) {
        Some(root) => replica::paces::read(root.fields()),
        None => Ok(None),
    };
    match read.and_then(|p| p.map(Paces::from_mm).transpose().map_err(why)) {
        Ok(paces) => paces.unwrap_or_default(),
        Err(e) => {
            eprintln!("worldd: paces-refused: {e}; the world goes at the engine's own");
            Paces::default()
        }
    }
}

/// `worldd pace --dir <world folder> --walk <m/s> --jog <m/s> --run <m/s>`: the world goes at these paces from its next
/// start; `--clear`, at the engine's own again. Prints what it set, or which bound a pace breaks.
pub fn run(args: &[String]) -> i32 {
    match set(args) {
        Ok(line) => {
            println!("{line}");
            0
        }
        Err(e) => {
            eprintln!("worldd pace: {e}");
            1
        }
    }
}

fn set(args: &[String]) -> R<String> {
    let usage =
        "usage: worldd pace --dir <world folder> (--walk <m/s> --jog <m/s> --run <m/s> | --clear)";
    let arg = |name: &str| {
        let at = args.iter().position(|a| a == name)?;
        args.get(at + 1)
    };
    let named = [arg("--walk"), arg("--jog"), arg("--run")];
    let clear = args.iter().any(|a| a == "--clear");
    let paces = match named {
        [None, None, None] if clear => Paces::default(),
        [Some(walk), Some(jog), Some(run)] if !clear => {
            let mm = |s: &String| mm(s).ok_or(format!("{s:?} is no speed in m/s, to 0.001"));
            Paces::from_mm([mm(walk)?, mm(jog)?, mm(run)?]).map_err(why)?
        }
        _ => return Err(usage.into()),
    };
    let three = paces.mm().map(|mm| Json::Int(i128::from(mm)));
    wish(
        Path::new(arg("--dir").ok_or(usage)?),
        KEY,
        Json::Arr(three.to_vec()),
    )?;
    let cleared = if clear {
        "the engine's own again: "
    } else {
        ""
    };
    let said = said(&paces);
    Ok(format!("paces: {cleared}{said}, from the next start"))
}

/// Writes what the host wishes for the world of `dir`, from its next start, into its `world.json`: `key`'s value, in
/// place of any it had.
pub(crate) fn wish(dir: &Path, key: &str, value: Json) -> R<()> {
    let path = dir.join("world.json");
    let io = |e: std::io::Error| format!("{}: {e}", path.display());
    let Json::Obj(mut meta) = json::parse(&std::fs::read_to_string(&path).map_err(io)?)? else {
        return Err("world.json is not souls/world/1".into());
    };
    if !(meta.iter()).any(|(k, v)| k == "format" && v.str() == Some("souls/world/1")) {
        return Err("world.json is not souls/world/1".into());
    }
    meta.retain(|(k, _)| k != key);
    meta.push((key.into(), value));
    let text = format!("{}\n", Json::Obj(meta).to_json());
    crate::view_out::write_whole(&path, text.as_bytes()).map_err(why)
}

/// A speed written in m/s, in whole mm a second: digits, and at most three after a point.
fn mm(text: &str) -> Option<u64> {
    let (whole, part) = text.split_once('.').unwrap_or((text, "0"));
    let digits = |s: &str| !s.is_empty() && s.len() <= 6 && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(whole) || !digits(part) || part.len() > 3 {
        return None;
    }
    let part = format!("{part:0<3}").parse::<u64>().ok()?;
    Some(whole.parse::<u64>().ok()? * 1000 + part)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_speed_is_read_to_the_millimetre() {
        for (text, want) in [
            ("2.8", Some(2800)),
            ("4", Some(4000)),
            ("0.7", Some(700)),
            ("1.405", Some(1405)),
            ("1.4056", None),
            ("-1", None),
            (".7", None),
            ("1.", None),
            ("fast", None),
            ("", None),
        ] {
            assert_eq!(mm(text), want, "{text:?}");
        }
    }

    #[test]
    fn a_folder_that_names_no_paces_asks_for_none() {
        let read = |text: &str| wished(&json::parse(text).unwrap());
        assert_eq!(read(r#"{"format": "souls/world/1"}"#), Ok(None));
        let fast = Paces::from_mm([2800, 3200, 4000]).unwrap();
        assert_eq!(read(r#"{"paces": [2800, 3200, 4000]}"#), Ok(Some(fast)));
        for bad in ["[600, 2500, 4000]", "[2800, 3200]", "2800", "[2.8, 3.2, 4]"] {
            assert!(read(&format!(r#"{{"paces": {bad}}}"#)).is_err(), "{bad}");
        }
    }
}
