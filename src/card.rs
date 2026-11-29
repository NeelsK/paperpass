//! Card generation: the key layouts, the character set and the random mapping.

use rand::{CryptoRng, Rng, seq::SliceRandom};
use std::collections::HashMap;

/// Length of the space-bar code printed on each card.
pub const SPACE_CODE_LEN: usize = 8;

/// Which keys a card covers.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, clap::ValueEnum)]
pub enum Layout {
    /// The 26 letter keys in three rows (the classic card).
    #[default]
    Letters,
    /// All 46 unshifted keys: number row, letters and punctuation.
    Full,
}

const LETTER_ROWS: &[&[char]] = &[
    &['q', 'w', 'e', 'r', 't', 'y', 'u', 'i', 'o', 'p'],
    &['a', 's', 'd', 'f', 'g', 'h', 'j', 'k', 'l'],
    &['z', 'x', 'c', 'v', 'b', 'n', 'm'],
];

const FULL_ROWS: &[&[char]] = &[
    &[
        '`', '1', '2', '3', '4', '5', '6', '7', '8', '9', '0', '-', '=',
    ],
    &['q', 'w', 'e', 'r', 't', 'y', 'u', 'i', 'o', 'p', '[', ']'],
    &['a', 's', 'd', 'f', 'g', 'h', 'j', 'k', 'l', ';', '\''],
    &['z', 'x', 'c', 'v', 'b', 'n', 'm', ',', '.', '/'],
];

impl Layout {
    /// Key rows, top to bottom.
    pub fn rows(self) -> &'static [&'static [char]] {
        match self {
            Layout::Letters => LETTER_ROWS,
            Layout::Full => FULL_ROWS,
        }
    }

    /// Horizontal offset of each row, in key widths (the keyboard's stagger).
    pub fn offsets(self) -> &'static [f32] {
        match self {
            Layout::Letters => &[0.0, 0.5, 1.5],
            Layout::Full => &[0.0, 1.5, 1.75, 2.25],
        }
    }

    /// All keys, row by row.
    pub fn keys(self) -> impl Iterator<Item = char> {
        self.rows().iter().flat_map(|row| row.iter().copied())
    }
}

/// Every character a card may print.
const ALL_CHARS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ\
                         abcdefghijklmnopqrstuvwxyz\
                         0123456789\
                         !@#$%^&*()-_=+[]{}|;:'\",.<>/?`~";

/// Characters that are easy to confuse once printed (l/1/I/|, O/0, quote marks).
const AMBIGUOUS: &str = "lI1|O0'\"`";

/// A single generated card.
#[derive(Debug, Clone)]
pub struct Card {
    pub layout: Layout,
    /// Keyboard key -> printed character. Every key in the layout has an entry
    /// and no two keys share a character.
    pub mapping: HashMap<char, char>,
    /// Random code printed on the space bar.
    pub space_code: String,
}

impl Card {
    /// The character printed for `key`.
    pub fn get(&self, key: char) -> char {
        self.mapping[&key]
    }
}

/// The character set to draw from.
pub fn charset(allow_ambiguous: bool) -> Vec<char> {
    ALL_CHARS
        .chars()
        .filter(|c| allow_ambiguous || !AMBIGUOUS.contains(*c))
        .collect()
}

/// Generate one card. `rng` must be cryptographically secure.
pub fn generate<R: Rng + CryptoRng + ?Sized>(rng: &mut R, chars: &[char], layout: Layout) -> Card {
    let key_count = layout.keys().count();
    assert!(
        chars.len() >= key_count,
        "character set has {} characters, needs at least {key_count}",
        chars.len()
    );

    // Shuffle the whole set and give each key a distinct character.
    let mut pool = chars.to_vec();
    pool.shuffle(rng);
    let mapping = layout.keys().zip(pool).collect();

    let space_code = (0..SPACE_CODE_LEN)
        .map(|_| *chars.choose(rng).expect("character set is not empty"))
        .collect();

    Card {
        layout,
        mapping,
        space_code,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::{SeedableRng, rngs::StdRng};
    use std::collections::HashSet;

    fn rng() -> StdRng {
        StdRng::seed_from_u64(42)
    }

    #[test]
    fn layouts_have_unique_keys() {
        for (layout, n) in [(Layout::Letters, 26), (Layout::Full, 46)] {
            let keys: Vec<char> = layout.keys().collect();
            assert_eq!(keys.len(), n);
            assert_eq!(keys.iter().collect::<HashSet<_>>().len(), n);
            assert_eq!(layout.offsets().len(), layout.rows().len());
        }
        assert!(Layout::Letters.keys().all(|c| c.is_ascii_lowercase()));
    }

    #[test]
    fn charset_sizes() {
        assert_eq!(charset(true).len(), 93);
        assert_eq!(charset(false).len(), 93 - AMBIGUOUS.chars().count());
        for c in AMBIGUOUS.chars() {
            assert!(!charset(false).contains(&c), "{c:?} should be excluded");
        }
        assert!(charset(true).iter().all(|c| c.is_ascii_graphic()));
    }

    #[test]
    fn mapping_covers_every_key_with_distinct_characters() {
        for layout in [Layout::Letters, Layout::Full] {
            for allow in [true, false] {
                let chars = charset(allow);
                let card = generate(&mut rng(), &chars, layout);
                let n = layout.keys().count();
                assert_eq!(card.mapping.len(), n);
                assert!(layout.keys().all(|k| card.mapping.contains_key(&k)));
                let values: HashSet<char> = card.mapping.values().copied().collect();
                assert_eq!(values.len(), n, "printed characters must be distinct");
                assert!(values.iter().all(|c| chars.contains(c)));
            }
        }
    }

    #[test]
    fn space_code_has_right_length_and_characters() {
        let chars = charset(false);
        let card = generate(&mut rng(), &chars, Layout::Letters);
        assert_eq!(card.space_code.chars().count(), SPACE_CODE_LEN);
        assert!(card.space_code.chars().all(|c| chars.contains(&c)));
    }

    #[test]
    fn cards_differ() {
        let chars = charset(false);
        let mut r = rng();
        let a = generate(&mut r, &chars, Layout::Letters);
        let b = generate(&mut r, &chars, Layout::Letters);
        assert_ne!(a.mapping, b.mapping);
    }

    #[test]
    #[should_panic(expected = "needs at least 26")]
    fn too_small_charset_panics() {
        let chars: Vec<char> = "abc".chars().collect();
        generate(&mut rng(), &chars, Layout::Letters);
    }
}
