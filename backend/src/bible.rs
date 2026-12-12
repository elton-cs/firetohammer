use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

const EMBEDDED_NLT_JSON: &str = include_str!("../data/en_nlt.json");

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct VerseRef {
    pub book: String,
    pub chapter: u32,
    pub verse: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookEntry {
    pub book: String,
    pub chapters: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerseEntry {
    pub book: String,
    pub chapter: u32,
    pub verse: u32,
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct BibleCatalog {
    books: Vec<BookEntry>,
    verses: Vec<VerseEntry>,
    book_lookup: HashMap<String, usize>,
    verse_index: HashMap<(String, u32, u32), usize>,
}

#[derive(Deserialize)]
struct RawBook {
    name: String,
    chapters: Vec<Vec<String>>,
}

impl BibleCatalog {
    pub fn canonical_nlt() -> Self {
        Self::from_json(EMBEDDED_NLT_JSON).expect("embedded en_nlt.json must be valid")
    }

    pub fn load_or_default(path: Option<&Path>) -> Result<Self, String> {
        match path {
            Some(p) if p.exists() => {
                let raw = std::fs::read_to_string(p).map_err(|e| e.to_string())?;
                Self::from_json(&raw)
            }
            _ => Ok(Self::canonical_nlt()),
        }
    }

    pub fn from_json(raw: &str) -> Result<Self, String> {
        let trimmed = raw.strip_prefix('\u{feff}').unwrap_or(raw);
        let raw_books: Vec<RawBook> = serde_json::from_str(trimmed).map_err(|e| e.to_string())?;

        let mut books = Vec::with_capacity(raw_books.len());
        let mut verses = Vec::with_capacity(31_100);
        let mut book_lookup = HashMap::with_capacity(raw_books.len() + 4);
        let mut verse_index = HashMap::with_capacity(31_100);

        for (bi, raw_book) in raw_books.into_iter().enumerate() {
            let book = raw_book.name;
            let chapter_counts: Vec<u32> =
                raw_book.chapters.iter().map(|c| c.len() as u32).collect();

            books.push(BookEntry {
                book: book.clone(),
                chapters: chapter_counts,
            });
            insert_book_aliases(&mut book_lookup, &book, bi);

            for (ci, chapter_verses) in raw_book.chapters.into_iter().enumerate() {
                let chapter = (ci + 1) as u32;
                for (vi, text) in chapter_verses.into_iter().enumerate() {
                    let verse = (vi + 1) as u32;
                    let idx = verses.len();
                    verse_index.insert((book.clone(), chapter, verse), idx);
                    verses.push(VerseEntry {
                        book: book.clone(),
                        chapter,
                        verse,
                        text,
                    });
                }
            }
        }

        Ok(Self {
            books,
            verses,
            book_lookup,
            verse_index,
        })
    }

    pub fn from_entries(entries: Vec<VerseEntry>) -> Self {
        let mut books: Vec<BookEntry> = Vec::new();
        let mut book_lookup = HashMap::new();
        let mut verse_index = HashMap::new();

        for (idx, v) in entries.iter().enumerate() {
            let key = normalize_book(&v.book);
            let book_idx = if let Some(&bi) = book_lookup.get(&key) {
                bi
            } else {
                let bi = books.len();
                books.push(BookEntry {
                    book: v.book.clone(),
                    chapters: Vec::new(),
                });
                insert_book_aliases(&mut book_lookup, &v.book, bi);
                bi
            };
            let ch_idx = v.chapter.saturating_sub(1) as usize;
            if books[book_idx].chapters.len() <= ch_idx {
                books[book_idx].chapters.resize(ch_idx + 1, 0);
            }
            if v.verse > books[book_idx].chapters[ch_idx] {
                books[book_idx].chapters[ch_idx] = v.verse;
            }
            verse_index.insert((v.book.clone(), v.chapter, v.verse), idx);
        }

        Self {
            books,
            verses: entries,
            book_lookup,
            verse_index,
        }
    }

    pub fn books(&self) -> &[BookEntry] {
        &self.books
    }

    pub fn total_verses(&self) -> usize {
        self.verses.len()
    }

    pub fn canonical_book_name(&self, book: &str) -> Option<&str> {
        let idx = *self.book_lookup.get(&normalize_book(book))?;
        Some(&self.books[idx].book)
    }

    pub fn get_verse(&self, book: &str, chapter: u32, verse: u32) -> Option<&VerseEntry> {
        let canonical = self.canonical_book_name(book)?.to_string();
        let &idx = self.verse_index.get(&(canonical, chapter, verse))?;
        self.verses.get(idx)
    }

    pub fn get_chapter(&self, book: &str, chapter: u32) -> Option<(&str, &[VerseEntry])> {
        let &bi = self.book_lookup.get(&normalize_book(book))?;
        let book_entry = &self.books[bi];
        if chapter == 0 || (chapter as usize) > book_entry.chapters.len() {
            return None;
        }
        let verse_count = book_entry.chapters[(chapter - 1) as usize] as usize;
        if verse_count == 0 {
            return None;
        }
        let &start = self
            .verse_index
            .get(&(book_entry.book.clone(), chapter, 1))?;
        Some((&book_entry.book, &self.verses[start..start + verse_count]))
    }

    pub fn at_index(&self, index: usize) -> Option<&VerseEntry> {
        self.verses.get(index)
    }

    pub fn index_of(&self, book: &str, chapter: u32, verse: u32) -> Option<usize> {
        let canonical = self.canonical_book_name(book)?.to_string();
        self.verse_index.get(&(canonical, chapter, verse)).copied()
    }

    pub fn next_index(&self, index: usize) -> usize {
        if self.verses.is_empty() {
            return 0;
        }
        (index + 1) % self.verses.len()
    }

    pub fn all_verses(&self) -> &[VerseEntry] {
        &self.verses
    }
}

fn normalize_book(book: &str) -> String {
    book.trim().to_ascii_lowercase()
}

fn insert_book_aliases(lookup: &mut HashMap<String, usize>, book: &str, idx: usize) {
    lookup.insert(normalize_book(book), idx);
    match book {
        "Song of Songs" => {
            lookup.insert("song of solomon".to_string(), idx);
        }
        "Psalms" => {
            lookup.insert("psalm".to_string(), idx);
        }
        "Acts of the Apostles" => {
            lookup.insert("acts".to_string(), idx);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::sync::OnceLock;

    fn catalog() -> &'static BibleCatalog {
        static CATALOG: OnceLock<BibleCatalog> = OnceLock::new();
        CATALOG.get_or_init(BibleCatalog::canonical_nlt)
    }

    #[test]
    fn canonical_nlt_matches_thiagobodruk_dataset() {
        let bible = catalog();
        assert_eq!(bible.books().len(), 66);
        let total_chapters: usize = bible.books().iter().map(|b| b.chapters.len()).sum();
        assert_eq!(total_chapters, 1189);
        assert_eq!(bible.total_verses(), 31045);

        let gen1 = bible.at_index(0).unwrap();
        assert_eq!(
            (gen1.book.as_str(), gen1.chapter, gen1.verse),
            ("Genesis", 1, 1)
        );
        assert_eq!(
            gen1.text,
            "In the beginning God created the heavens and the earth."
        );

        let john316 = bible.get_verse("John", 3, 16).unwrap();
        assert!(john316.text.contains("For this is how God loved the world"));

        let acts11 = bible.get_verse("Acts", 1, 1).unwrap();
        assert_eq!(acts11.book, "Acts of the Apostles");

        let last = bible.at_index(bible.total_verses() - 1).unwrap();
        assert_eq!(
            (last.book.as_str(), last.chapter, last.verse),
            ("Revelation", 22, 21)
        );
        assert_eq!(bible.next_index(bible.total_verses() - 1), 0);
    }

    #[test]
    fn loads_custom_json_with_bom() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("custom.json");
        std::fs::write(
            &path,
            "\u{feff}[{\"abbrev\":\"gn\",\"name\":\"Genesis\",\"chapters\":[[\"First verse\"]]}]",
        )
        .unwrap();
        let bible = BibleCatalog::load_or_default(Some(&path)).unwrap();
        assert_eq!(bible.total_verses(), 1);
        assert_eq!(
            bible.get_verse("genesis", 1, 1).unwrap().text,
            "First verse"
        );
    }

    proptest! {
        #[test]
        fn index_bijection_and_lookup(idx in 0usize..31045) {
            let bible = catalog();
            let entry = bible.at_index(idx).unwrap();
            prop_assert!(!entry.text.trim().is_empty());
            prop_assert_eq!(bible.index_of(&entry.book, entry.chapter, entry.verse), Some(idx));
            prop_assert_eq!(bible.get_verse(&entry.book, entry.chapter, entry.verse), Some(entry));
            prop_assert_eq!(
                bible.get_verse(&entry.book.to_uppercase(), entry.chapter, entry.verse),
                Some(entry)
            );
            let next = bible.next_index(idx);
            prop_assert_eq!(next, (idx + 1) % 31045);
        }

        #[test]
        fn chapter_slice_matches_book_metadata(book_idx in 0usize..66, ch_seed in 0usize..200) {
            let bible = catalog();
            let book = &bible.books()[book_idx];
            let chapter = (ch_seed % book.chapters.len()) as u32 + 1;
            let expected_len = book.chapters[(chapter - 1) as usize] as usize;
            let (canon_name, verses) = bible.get_chapter(&book.book, chapter).unwrap();
            prop_assert_eq!(canon_name, book.book.as_str());
            prop_assert_eq!(verses.len(), expected_len);
            for (i, v) in verses.iter().enumerate() {
                prop_assert_eq!(v.book.as_str(), book.book.as_str());
                prop_assert_eq!(v.chapter, chapter);
                prop_assert_eq!(v.verse, (i + 1) as u32);
                prop_assert!(!v.text.trim().is_empty());
            }
            prop_assert!(bible.get_verse(&book.book, chapter, 0).is_none());
            prop_assert!(bible.get_verse(&book.book, chapter, expected_len as u32 + 1).is_none());
        }

        #[test]
        fn out_of_bounds_chapter_returns_none(book_idx in 0usize..66, extra in 1u32..50) {
            let bible = catalog();
            let book = &bible.books()[book_idx];
            prop_assert!(bible.get_chapter(&book.book, 0).is_none());
            prop_assert!(bible.get_chapter(&book.book, book.chapters.len() as u32 + extra).is_none());
        }
    }
}
