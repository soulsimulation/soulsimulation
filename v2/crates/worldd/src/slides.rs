//! How a deck of slides is read, and the pictures a slide may show, for the clients of a world (#9218).
//!
//! A text field may hold a deck: its slides one after the other, parted by a line. The world keeps a text's words by
//! reference and never reads them, so a wrong count or a picture that does not exist is found by nobody until the page
//! draws it. A client that knows the rule and the list checks a deck before it sends it.
//!
//! - **One source.** `content/library/pictures.json`, which the page draws from and `tools/entry/deck.mjs` checks
//!   with: its `deck` as it stands, and each picture's id and title. Where a picture's file lies is the page's own and
//!   is left out.
//! - **Who reads it.** `worldd serve` writes it at each start beside the entries as [`FILE`] ([`FORMAT`]), and
//!   `gatewayd --entries` serves it after them, inside the one tagged answer. Nothing here runs in a tick.
//!
//! No kind is named here: which form takes a deck, and which of its counts says how many slides, its entry says.

use replica::rules::json::{self, Value as Json};

/// The record's file in a world's folder, beside `activities.json`.
pub const FILE: &str = "slides.json";
/// The record's format.
pub const FORMAT: &str = "souls-slides/1";

const LIBRARY: &str = include_str!("../../../../content/library/pictures.json");

/// The record as served: `{format, deck, pictures: [{id, title}]}`.
pub fn record() -> Result<String, String> {
    let library = json::parse(LIBRARY)?;
    let deck = library.get("deck").ok_or("slides-library: no deck")?;
    let rows = library
        .get("pictures")
        .and_then(Json::arr)
        .ok_or("slides-library: no pictures")?;
    let mut pictures = Vec::new();
    for row in rows {
        let word = |key: &str| {
            row.get(key)
                .and_then(Json::str)
                .map(|w| Json::Str(w.into()))
                .ok_or(format!("slides-library: a picture with no {key}"))
        };
        pictures.push(Json::object([
            ("id", word("id")?),
            ("title", word("title")?),
        ]));
    }
    Ok(Json::object([
        ("format", Json::Str(FORMAT.into())),
        ("deck", deck.clone()),
        ("pictures", Json::Arr(pictures)),
    ])
    .to_json())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_record_is_the_librarys_deck_and_each_pictures_id_and_title() {
        let (library, record) = (json::parse(LIBRARY).unwrap(), record().unwrap());
        let served = json::parse(&record).unwrap();
        assert_eq!(served.get("format").and_then(Json::str), Some(FORMAT));
        assert_eq!(
            served.get("deck").unwrap().to_json(),
            library.get("deck").unwrap().to_json()
        );
        let ids = |v: &Json| -> Vec<String> {
            v.get("pictures")
                .and_then(Json::arr)
                .unwrap()
                .iter()
                .map(|p| p.get("id").and_then(Json::str).unwrap().to_owned())
                .collect()
        };
        assert!(!ids(&served).is_empty());
        assert_eq!(ids(&served), ids(&library));
        assert!(
            !record.contains("\"file\""),
            "where a picture lies is the page's own"
        );
    }
}
