//! Finding fonts on this computer. The system fonts are listed once (it takes a moment) and each face is loaded once.

use ab_glyph::FontArc;
use fontdb::{Database, Family, Query, Stretch, Style, Weight};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// A font ready to measure and draw with.
#[derive(Clone)]
pub struct Face {
    pub font: FontArc,
    /// The family has no italic face: slant the letters ourselves.
    pub slant: bool,
}

struct Library {
    db: Database,
    loaded: HashMap<(String, bool, bool), Option<Face>>,
}

fn library() -> &'static Mutex<Library> {
    static LIBRARY: OnceLock<Mutex<Library>> = OnceLock::new();
    LIBRARY.get_or_init(|| {
        let mut db = Database::new();
        db.load_system_fonts();
        Mutex::new(Library { db, loaded: HashMap::new() })
    })
}

/// The face of `family` in bold and / or italic, or a plain sans-serif font when the family is not installed.
pub fn face(family: &str, bold: bool, italic: bool) -> Option<Face> {
    let mut lib = library().lock().ok()?;
    let key = (family.to_owned(), bold, italic);
    if let Some(found) = lib.loaded.get(&key) {
        return found.clone();
    }
    let families = [Family::Name(family), Family::SansSerif];
    let query = Query {
        families: &families,
        weight: if bold { Weight::BOLD } else { Weight::NORMAL },
        stretch: Stretch::Normal,
        style: if italic { Style::Italic } else { Style::Normal },
    };
    let found = lib.db.query(&query).and_then(|id| {
        let slant = italic && lib.db.face(id).is_some_and(|f| f.style == Style::Normal);
        let data = lib.db.with_face_data(id, |data, _| data.to_vec())?;
        FontArc::try_from_vec(data).ok().map(|font| Face { font, slant })
    });
    lib.loaded.insert(key, found.clone());
    found
}

/// Is any font available at all? (Tests that draw letters need one.)
#[cfg(test)]
pub fn any_font() -> bool {
    face("Segoe UI", false, false).is_some()
}
