use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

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
#[serde(untagged)]
enum BibleJsonFormat {
    List(Vec<VerseJsonItem>),
    Nested(HashMap<String, HashMap<String, HashMap<String, String>>>),
}

#[derive(Deserialize)]
struct VerseJsonItem {
    book: String,
    chapter: u32,
    verse: u32,
    text: String,
}

impl BibleCatalog {
    pub fn canonical_nlt() -> Self {
        Self::from_specs(CANONICAL_BOOKS, None)
    }

    pub fn load_or_default(path: Option<&Path>) -> Result<Self, String> {
        let texts = match path {
            Some(p) if p.exists() => {
                let raw = std::fs::read_to_string(p).map_err(|e| e.to_string())?;
                Some(Self::parse_text_overrides(&raw)?)
            }
            _ => None,
        };
        Ok(Self::from_specs(CANONICAL_BOOKS, texts.as_ref()))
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
                book_lookup.insert(key, bi);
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

    fn from_specs(
        specs: &[(&str, &[u32])],
        overrides: Option<&HashMap<(String, u32, u32), String>>,
    ) -> Self {
        let mut books = Vec::with_capacity(specs.len());
        let mut verses = Vec::with_capacity(31102);
        let mut book_lookup = HashMap::with_capacity(specs.len() + 2);
        let mut verse_index = HashMap::with_capacity(31102);

        for (bi, &(book_name, chapters)) in specs.iter().enumerate() {
            let book = book_name.to_string();
            books.push(BookEntry {
                book: book.clone(),
                chapters: chapters.to_vec(),
            });
            let norm = normalize_book(book_name);
            book_lookup.insert(norm.clone(), bi);
            if book_name == "Song of Songs" {
                book_lookup.insert(normalize_book("Song of Solomon"), bi);
            } else if book_name == "Psalms" {
                book_lookup.insert(normalize_book("Psalm"), bi);
            }

            for (ci, &verse_count) in chapters.iter().enumerate() {
                let chapter = (ci + 1) as u32;
                for verse in 1..=verse_count {
                    let text = overrides
                        .and_then(|m| m.get(&(norm.clone(), chapter, verse)).cloned())
                        .unwrap_or_else(|| format!("{book} {chapter}:{verse} (NLT)"));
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

        Self {
            books,
            verses,
            book_lookup,
            verse_index,
        }
    }

    fn parse_text_overrides(raw: &str) -> Result<HashMap<(String, u32, u32), String>, String> {
        let parsed: BibleJsonFormat = serde_json::from_str(raw).map_err(|e| e.to_string())?;
        let mut map = HashMap::new();
        match parsed {
            BibleJsonFormat::List(items) => {
                for item in items {
                    map.insert(
                        (normalize_book(&item.book), item.chapter, item.verse),
                        item.text,
                    );
                }
            }
            BibleJsonFormat::Nested(books) => {
                for (book, chapters) in books {
                    let norm = normalize_book(&book);
                    for (ch_str, verses) in chapters {
                        let ch: u32 = ch_str.parse().map_err(|e| format!("{e}"))?;
                        for (v_str, text) in verses {
                            let v: u32 = v_str.parse().map_err(|e| format!("{e}"))?;
                            map.insert((norm.clone(), ch, v), text);
                        }
                    }
                }
            }
        }
        Ok(map)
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

const CANONICAL_BOOKS: &[(&str, &[u32])] = &[
    (
        "Genesis",
        &[
            31, 25, 24, 26, 32, 22, 24, 22, 29, 32, 32, 20, 18, 24, 21, 16, 27, 33, 38, 18, 34, 24,
            20, 67, 34, 35, 46, 22, 35, 43, 55, 32, 20, 31, 29, 43, 36, 30, 23, 23, 57, 38, 34, 34,
            28, 34, 31, 22, 33, 26,
        ],
    ),
    (
        "Exodus",
        &[
            22, 25, 22, 31, 23, 30, 25, 32, 35, 29, 10, 51, 22, 31, 27, 36, 16, 27, 25, 26, 36, 31,
            33, 18, 40, 37, 21, 43, 46, 38, 18, 35, 23, 35, 35, 38, 29, 31, 43, 38,
        ],
    ),
    (
        "Leviticus",
        &[
            17, 16, 17, 35, 19, 30, 38, 36, 24, 20, 47, 8, 59, 57, 33, 34, 16, 30, 37, 27, 24, 33,
            44, 23, 55, 46, 34,
        ],
    ),
    (
        "Numbers",
        &[
            54, 34, 51, 49, 31, 27, 89, 26, 23, 36, 35, 16, 33, 45, 41, 50, 13, 32, 22, 29, 35, 41,
            30, 25, 18, 65, 23, 31, 40, 16, 54, 42, 56, 29, 34, 13,
        ],
    ),
    (
        "Deuteronomy",
        &[
            46, 37, 29, 49, 33, 25, 26, 20, 29, 22, 32, 32, 18, 29, 23, 22, 20, 22, 21, 20, 23, 30,
            25, 22, 19, 19, 26, 68, 29, 20, 30, 52, 29, 12,
        ],
    ),
    (
        "Joshua",
        &[
            18, 24, 17, 24, 15, 27, 26, 35, 27, 43, 23, 24, 33, 15, 63, 10, 18, 28, 51, 9, 45, 34,
            16, 33,
        ],
    ),
    (
        "Judges",
        &[
            36, 23, 31, 24, 31, 40, 25, 35, 57, 18, 40, 15, 25, 20, 20, 31, 13, 31, 30, 48, 25,
        ],
    ),
    ("Ruth", &[22, 23, 18, 22]),
    (
        "1 Samuel",
        &[
            28, 36, 21, 22, 12, 21, 17, 22, 27, 27, 15, 25, 23, 52, 35, 23, 58, 30, 24, 42, 15, 23,
            29, 22, 44, 25, 12, 25, 11, 31, 13,
        ],
    ),
    (
        "2 Samuel",
        &[
            27, 32, 39, 12, 25, 23, 29, 18, 13, 19, 27, 31, 39, 33, 37, 23, 29, 33, 43, 26, 22, 51,
            39, 25,
        ],
    ),
    (
        "1 Kings",
        &[
            53, 46, 28, 34, 18, 38, 51, 66, 28, 29, 43, 33, 34, 31, 34, 34, 24, 46, 21, 43, 29, 53,
        ],
    ),
    (
        "2 Kings",
        &[
            18, 25, 27, 44, 27, 33, 20, 29, 37, 36, 21, 21, 25, 29, 38, 20, 41, 37, 37, 21, 26, 20,
            37, 20, 30,
        ],
    ),
    (
        "1 Chronicles",
        &[
            54, 55, 24, 43, 26, 81, 40, 40, 44, 14, 47, 40, 14, 17, 29, 43, 27, 17, 19, 8, 30, 19,
            32, 31, 31, 32, 34, 21, 30,
        ],
    ),
    (
        "2 Chronicles",
        &[
            17, 18, 17, 22, 14, 42, 22, 18, 31, 19, 23, 16, 22, 15, 19, 14, 19, 34, 11, 37, 20, 12,
            21, 27, 28, 23, 9, 27, 36, 27, 21, 33, 25, 33, 27, 23,
        ],
    ),
    ("Ezra", &[11, 70, 13, 24, 17, 22, 28, 36, 15, 44]),
    (
        "Nehemiah",
        &[11, 20, 32, 23, 19, 19, 73, 18, 38, 39, 36, 47, 31],
    ),
    ("Esther", &[22, 23, 15, 17, 14, 14, 10, 17, 32, 3]),
    (
        "Job",
        &[
            22, 13, 26, 21, 27, 30, 21, 22, 35, 22, 20, 25, 28, 22, 35, 22, 16, 21, 29, 29, 34, 30,
            17, 25, 6, 14, 23, 28, 25, 31, 40, 22, 33, 37, 16, 33, 24, 41, 30, 24, 34, 17,
        ],
    ),
    (
        "Psalms",
        &[
            6, 12, 8, 8, 12, 10, 17, 9, 20, 18, 7, 8, 6, 7, 5, 11, 15, 50, 14, 9, 13, 31, 6, 10,
            22, 12, 14, 9, 11, 12, 24, 11, 22, 22, 28, 12, 40, 22, 13, 17, 13, 11, 5, 26, 17, 11,
            9, 14, 20, 23, 19, 9, 6, 7, 23, 13, 11, 11, 17, 12, 8, 12, 11, 10, 13, 20, 7, 35, 36,
            5, 24, 20, 28, 23, 10, 12, 20, 72, 13, 19, 16, 8, 18, 12, 13, 17, 7, 18, 52, 17, 16,
            15, 5, 23, 11, 13, 12, 9, 9, 5, 8, 28, 22, 35, 45, 48, 43, 13, 31, 7, 10, 10, 9, 8, 18,
            19, 2, 29, 176, 7, 8, 9, 4, 8, 5, 6, 5, 6, 8, 8, 3, 18, 3, 3, 21, 26, 9, 8, 24, 13, 10,
            7, 12, 15, 21, 10, 20, 14, 9, 6,
        ],
    ),
    (
        "Proverbs",
        &[
            33, 22, 35, 27, 23, 35, 27, 36, 18, 32, 31, 28, 25, 35, 33, 33, 28, 24, 29, 30, 31, 29,
            35, 34, 28, 28, 27, 28, 27, 33, 31,
        ],
    ),
    (
        "Ecclesiastes",
        &[18, 26, 22, 16, 20, 12, 29, 17, 18, 20, 10, 14],
    ),
    ("Song of Songs", &[17, 17, 11, 16, 16, 13, 13, 14]),
    (
        "Isaiah",
        &[
            31, 22, 26, 6, 30, 13, 25, 22, 21, 34, 16, 6, 22, 32, 9, 14, 14, 7, 25, 6, 17, 25, 18,
            23, 12, 21, 13, 29, 24, 33, 9, 20, 24, 17, 10, 22, 38, 22, 8, 31, 29, 25, 28, 28, 25,
            13, 15, 22, 26, 11, 23, 15, 12, 17, 13, 12, 21, 14, 21, 22, 11, 12, 19, 12, 25, 24,
        ],
    ),
    (
        "Jeremiah",
        &[
            19, 37, 25, 31, 31, 30, 34, 22, 26, 25, 23, 17, 27, 22, 21, 21, 27, 23, 15, 18, 14, 30,
            40, 10, 38, 24, 22, 17, 32, 24, 40, 44, 26, 22, 19, 32, 21, 28, 18, 16, 18, 22, 13, 30,
            5, 28, 7, 47, 39, 46, 64, 34,
        ],
    ),
    ("Lamentations", &[22, 22, 66, 22, 22]),
    (
        "Ezekiel",
        &[
            28, 10, 27, 17, 17, 14, 27, 18, 11, 22, 25, 28, 23, 23, 8, 63, 24, 32, 14, 49, 32, 31,
            49, 27, 17, 21, 36, 26, 21, 26, 18, 32, 33, 31, 15, 38, 28, 23, 29, 49, 26, 20, 27, 31,
            25, 24, 23, 35,
        ],
    ),
    ("Daniel", &[21, 49, 30, 37, 31, 28, 28, 27, 27, 21, 45, 13]),
    (
        "Hosea",
        &[11, 23, 5, 19, 15, 11, 16, 14, 17, 15, 12, 14, 16, 9],
    ),
    ("Joel", &[20, 32, 21]),
    ("Amos", &[15, 16, 15, 13, 27, 14, 17, 14, 15]),
    ("Obadiah", &[21]),
    ("Jonah", &[17, 10, 10, 11]),
    ("Micah", &[16, 13, 12, 13, 15, 16, 20]),
    ("Nahum", &[15, 13, 19]),
    ("Habakkuk", &[17, 20, 19]),
    ("Zephaniah", &[18, 15, 20]),
    ("Haggai", &[15, 23]),
    (
        "Zechariah",
        &[21, 13, 10, 14, 11, 15, 14, 23, 17, 12, 17, 14, 9, 21],
    ),
    ("Malachi", &[14, 17, 18, 6]),
    (
        "Matthew",
        &[
            25, 23, 17, 25, 48, 34, 29, 34, 38, 42, 30, 50, 58, 36, 39, 28, 27, 35, 30, 34, 46, 46,
            39, 51, 46, 75, 66, 20,
        ],
    ),
    (
        "Mark",
        &[
            45, 28, 35, 41, 43, 56, 37, 38, 50, 52, 33, 44, 37, 72, 47, 20,
        ],
    ),
    (
        "Luke",
        &[
            80, 52, 38, 44, 39, 49, 50, 56, 62, 42, 54, 59, 35, 35, 32, 31, 37, 43, 48, 47, 38, 71,
            56, 53,
        ],
    ),
    (
        "John",
        &[
            51, 25, 36, 54, 47, 71, 53, 59, 41, 42, 57, 50, 38, 31, 27, 33, 26, 40, 42, 31, 25,
        ],
    ),
    (
        "Acts",
        &[
            26, 47, 26, 37, 42, 15, 60, 40, 43, 48, 30, 25, 52, 28, 41, 40, 34, 28, 41, 38, 40, 30,
            35, 27, 27, 32, 44, 31,
        ],
    ),
    (
        "Romans",
        &[
            32, 29, 31, 25, 21, 23, 25, 39, 33, 21, 36, 21, 14, 23, 33, 27,
        ],
    ),
    (
        "1 Corinthians",
        &[
            31, 16, 23, 21, 13, 20, 40, 13, 27, 33, 34, 31, 13, 40, 58, 24,
        ],
    ),
    (
        "2 Corinthians",
        &[24, 17, 18, 18, 21, 18, 16, 24, 15, 18, 33, 21, 14],
    ),
    ("Galatians", &[24, 21, 29, 31, 26, 18]),
    ("Ephesians", &[23, 22, 21, 32, 33, 24]),
    ("Philippians", &[30, 30, 21, 23]),
    ("Colossians", &[29, 23, 25, 18]),
    ("1 Thessalonians", &[10, 20, 13, 18, 28]),
    ("2 Thessalonians", &[12, 17, 18]),
    ("1 Timothy", &[20, 15, 16, 16, 25, 21]),
    ("2 Timothy", &[18, 26, 17, 22]),
    ("Titus", &[16, 15, 15]),
    ("Philemon", &[25]),
    (
        "Hebrews",
        &[14, 18, 19, 16, 14, 20, 28, 13, 28, 39, 40, 29, 25],
    ),
    ("James", &[27, 26, 18, 17, 20]),
    ("1 Peter", &[25, 25, 22, 19, 14]),
    ("2 Peter", &[21, 22, 18]),
    ("1 John", &[10, 29, 24, 21, 21]),
    ("2 John", &[13]),
    ("3 John", &[14]),
    ("Jude", &[25]),
    (
        "Revelation",
        &[
            20, 29, 22, 11, 14, 17, 17, 13, 21, 11, 19, 17, 18, 20, 8, 21, 18, 24, 21, 15, 27, 21,
        ],
    ),
];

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
    fn canonical_counts_match_protestant_canon() {
        let bible = catalog();
        assert_eq!(bible.books().len(), 66);
        let total_chapters: usize = bible.books().iter().map(|b| b.chapters.len()).sum();
        assert_eq!(total_chapters, 1189);
        assert_eq!(bible.total_verses(), 31102);

        let first = bible.at_index(0).unwrap();
        assert_eq!(
            (first.book.as_str(), first.chapter, first.verse),
            ("Genesis", 1, 1)
        );
        let last = bible.at_index(bible.total_verses() - 1).unwrap();
        assert_eq!(
            (last.book.as_str(), last.chapter, last.verse),
            ("Revelation", 22, 21)
        );
        assert_eq!(bible.next_index(bible.total_verses() - 1), 0);
    }

    #[test]
    fn loads_json_overrides_both_formats() {
        let dir = tempfile::tempdir().unwrap();
        let list_path = dir.path().join("list.json");
        std::fs::write(
            &list_path,
            r#"[{"book":"John","chapter":3,"verse":16,"text":"For this is how God loved the world"}]"#,
        )
        .unwrap();
        let b1 = BibleCatalog::load_or_default(Some(&list_path)).unwrap();
        assert_eq!(
            b1.get_verse("john", 3, 16).unwrap().text,
            "For this is how God loved the world"
        );

        let nested_path = dir.path().join("nested.json");
        std::fs::write(
            &nested_path,
            r#"{"Genesis":{"1":{"1":"In the beginning God created the heavens and the earth."}}}"#,
        )
        .unwrap();
        let b2 = BibleCatalog::load_or_default(Some(&nested_path)).unwrap();
        assert_eq!(
            b2.get_verse("Genesis", 1, 1).unwrap().text,
            "In the beginning God created the heavens and the earth."
        );
    }

    proptest! {
        #[test]
        fn index_bijection_and_lookup(idx in 0usize..31102) {
            let bible = catalog();
            let entry = bible.at_index(idx).unwrap();
            prop_assert_eq!(bible.index_of(&entry.book, entry.chapter, entry.verse), Some(idx));
            prop_assert_eq!(bible.get_verse(&entry.book, entry.chapter, entry.verse), Some(entry));
            prop_assert_eq!(
                bible.get_verse(&entry.book.to_uppercase(), entry.chapter, entry.verse),
                Some(entry)
            );
            let next = bible.next_index(idx);
            prop_assert_eq!(next, (idx + 1) % 31102);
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
