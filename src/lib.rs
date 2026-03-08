//! High-Performance Texas Hold'em Card Engine
//!
//! Bitmask-based card representation optimized for cache efficiency and
//! branch-free operations. Cards are encoded as integers 0..51, and sets
//! of cards are represented as 52-bit masks inside a `u64`.
//!
//! ## Encoding
//!
//! ```text
//! card = rank * 4 + suit
//! rank: 0=Deuce, 1=Three, ..., 12=Ace
//! suit: 0=Clubs, 1=Diamonds, 2=Hearts, 3=Spades
//! ```

// ---------------------------------------------------------------------------
// Constants
// ---------------------------------------------------------------------------

/// Total cards in a standard deck.
pub const DECK_SIZE: usize = 52;

/// Total possible two-card combinations: C(52,2) = 1326.
pub const NUM_HOLE_COMBOS: usize = 1326;

// ---------------------------------------------------------------------------
// Rank / Suit enums
// ---------------------------------------------------------------------------

/// Card rank encoded as `u8` (0..=12).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Rank {
    Two = 0,
    Three = 1,
    Four = 2,
    Five = 3,
    Six = 4,
    Seven = 5,
    Eight = 6,
    Nine = 7,
    Ten = 8,
    Jack = 9,
    Queen = 10,
    King = 11,
    Ace = 12,
}

impl Rank {
    pub const ALL: [Rank; 13] = [
        Rank::Two,
        Rank::Three,
        Rank::Four,
        Rank::Five,
        Rank::Six,
        Rank::Seven,
        Rank::Eight,
        Rank::Nine,
        Rank::Ten,
        Rank::Jack,
        Rank::Queen,
        Rank::King,
        Rank::Ace,
    ];

    #[inline(always)]
    pub const fn from_u8(v: u8) -> Option<Rank> {
        if v <= 12 {
            // SAFETY: Rank is repr(u8) with variants 0..=12.
            Some(unsafe { std::mem::transmute(v) })
        } else {
            None
        }
    }

    #[inline]
    pub const fn as_char(self) -> char {
        match self {
            Rank::Two => '2',
            Rank::Three => '3',
            Rank::Four => '4',
            Rank::Five => '5',
            Rank::Six => '6',
            Rank::Seven => '7',
            Rank::Eight => '8',
            Rank::Nine => '9',
            Rank::Ten => 'T',
            Rank::Jack => 'J',
            Rank::Queen => 'Q',
            Rank::King => 'K',
            Rank::Ace => 'A',
        }
    }

    #[inline]
    pub const fn from_char(c: char) -> Option<Rank> {
        match c {
            '2' => Some(Rank::Two),
            '3' => Some(Rank::Three),
            '4' => Some(Rank::Four),
            '5' => Some(Rank::Five),
            '6' => Some(Rank::Six),
            '7' => Some(Rank::Seven),
            '8' => Some(Rank::Eight),
            '9' => Some(Rank::Nine),
            'T' | 't' => Some(Rank::Ten),
            'J' | 'j' => Some(Rank::Jack),
            'Q' | 'q' => Some(Rank::Queen),
            'K' | 'k' => Some(Rank::King),
            'A' | 'a' => Some(Rank::Ace),
            _ => None,
        }
    }
}

impl std::fmt::Display for Rank {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_char())
    }
}

/// Card suit encoded as `u8` (0..=3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Suit {
    Clubs = 0,
    Diamonds = 1,
    Hearts = 2,
    Spades = 3,
}

impl Suit {
    pub const ALL: [Suit; 4] = [Suit::Clubs, Suit::Diamonds, Suit::Hearts, Suit::Spades];

    #[inline(always)]
    pub const fn from_u8(v: u8) -> Option<Suit> {
        if v <= 3 {
            Some(unsafe { std::mem::transmute(v) })
        } else {
            None
        }
    }

    #[inline]
    pub const fn as_char(self) -> char {
        match self {
            Suit::Clubs => 'c',
            Suit::Diamonds => 'd',
            Suit::Hearts => 'h',
            Suit::Spades => 's',
        }
    }

    #[inline]
    pub const fn from_char(c: char) -> Option<Suit> {
        match c {
            'c' | 'C' => Some(Suit::Clubs),
            'd' | 'D' => Some(Suit::Diamonds),
            'h' | 'H' => Some(Suit::Hearts),
            's' | 'S' => Some(Suit::Spades),
            _ => None,
        }
    }
}

impl std::fmt::Display for Suit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_char())
    }
}

// ---------------------------------------------------------------------------
// Card
// ---------------------------------------------------------------------------

/// A single playing card stored as a `u8` in `0..52`.
/// Encoding: `rank * 4 + suit` where rank is 0..=12 and suit is 0..=3.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(transparent)]
pub struct Card(pub u8);

impl Card {
    #[inline(always)]
    pub const fn new(rank: Rank, suit: Suit) -> Self {
        Card(rank as u8 * 4 + suit as u8)
    }

    #[inline(always)]
    pub const fn from_raw(v: u8) -> Option<Self> {
        if v < 52 {
            Some(Card(v))
        } else {
            None
        }
    }

    #[inline(always)]
    pub const fn rank(self) -> Rank {
        // SAFETY: 0..51 / 4 = 0..12 which is valid for Rank.
        unsafe { std::mem::transmute(self.0 >> 2) }
    }

    #[inline(always)]
    pub const fn suit(self) -> Suit {
        // SAFETY: 0..51 % 4 = 0..3 which is valid for Suit.
        unsafe { std::mem::transmute(self.0 & 3) }
    }

    #[inline(always)]
    pub const fn mask(self) -> u64 {
        1u64 << self.0
    }

    #[inline(always)]
    pub const fn raw(self) -> u8 {
        self.0
    }

    pub fn parse(s: &str) -> Option<Self> {
        let mut chars = s.chars();
        let rank = Rank::from_char(chars.next()?)?;
        let suit = Suit::from_char(chars.next()?)?;
        if chars.next().is_some() {
            return None;
        }
        Some(Card::new(rank, suit))
    }
}

impl std::fmt::Debug for Card {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{}", self.rank().as_char(), self.suit().as_char())
    }
}

impl std::fmt::Display for Card {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{}", self.rank().as_char(), self.suit().as_char())
    }
}

// ---------------------------------------------------------------------------
// CardSet (bitmask representation)
// ---------------------------------------------------------------------------

/// A set of cards represented as a 52-bit bitmask inside a `u64`.
/// Bit `i` is set iff card `i` is present. All set operations compile to
/// single x86-64 instructions.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(transparent)]
pub struct CardSet(pub u64);

impl CardSet {
    pub const EMPTY: CardSet = CardSet(0);
    pub const FULL_DECK: CardSet = CardSet((1u64 << 52) - 1);

    #[inline(always)]
    pub const fn from_raw(mask: u64) -> Self {
        CardSet(mask & ((1u64 << 52) - 1))
    }

    #[inline(always)]
    pub const fn singleton(card: Card) -> Self {
        CardSet(card.mask())
    }

    #[inline(always)]
    pub const fn len(self) -> u32 {
        self.0.count_ones()
    }

    #[inline(always)]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    #[inline(always)]
    pub const fn contains(self, card: Card) -> bool {
        self.0 & card.mask() != 0
    }

    #[inline(always)]
    pub const fn intersects(self, other: CardSet) -> bool {
        self.0 & other.0 != 0
    }

    #[inline(always)]
    pub const fn intersection(self, other: CardSet) -> CardSet {
        CardSet(self.0 & other.0)
    }

    #[inline(always)]
    pub const fn union(self, other: CardSet) -> CardSet {
        CardSet(self.0 | other.0)
    }

    #[inline(always)]
    pub const fn difference(self, other: CardSet) -> CardSet {
        CardSet(self.0 & !other.0)
    }

    #[inline(always)]
    pub const fn symmetric_difference(self, other: CardSet) -> CardSet {
        CardSet(self.0 ^ other.0)
    }

    #[inline(always)]
    pub const fn is_subset_of(self, other: CardSet) -> bool {
        self.0 & !other.0 == 0
    }

    #[inline(always)]
    pub const fn raw(self) -> u64 {
        self.0
    }

    #[inline(always)]
    pub fn insert(&mut self, card: Card) -> bool {
        let was_absent = !self.contains(card);
        self.0 |= card.mask();
        was_absent
    }

    #[inline(always)]
    pub fn remove(&mut self, card: Card) -> bool {
        let was_present = self.contains(card);
        self.0 &= !card.mask();
        was_present
    }

    #[inline(always)]
    pub fn remove_all(&mut self, other: CardSet) {
        self.0 &= !other.0;
    }

    #[inline(always)]
    pub fn insert_all(&mut self, other: CardSet) {
        self.0 |= other.0;
    }

    /// Iterate over cards in ascending order using BLSR pattern.
    #[inline]
    pub const fn iter(self) -> CardSetIter {
        CardSetIter(self.0)
    }

    pub fn to_vec(self) -> Vec<Card> {
        self.iter().collect()
    }

    /// 13-bit mask of ranks present in this set.
    #[inline]
    pub const fn rank_mask(self) -> u16 {
        let m = self.0;
        let any = m | (m >> 1) | (m >> 2) | (m >> 3);
        let mut result: u16 = 0;
        let mut r = 0u8;
        while r < 13 {
            if any & (1u64 << (r * 4)) != 0 {
                result |= 1u16 << r;
            }
            r += 1;
        }
        result
    }

    #[inline]
    pub const fn suit_count(self, suit: Suit) -> u32 {
        (self.0 & Self::suit_mask_bits(suit as u8)).count_ones()
    }

    #[inline(always)]
    const fn suit_mask_bits(suit: u8) -> u64 {
        let mut mask: u64 = 0;
        let mut r = 0u8;
        while r < 13 {
            mask |= 1u64 << (r * 4 + suit);
            r += 1;
        }
        mask
    }

    #[inline]
    pub const fn cards_of_suit(self, suit: Suit) -> CardSet {
        CardSet(self.0 & Self::suit_mask_bits(suit as u8))
    }

    /// Return the nth set card (0-indexed). Useful for random sampling.
    #[inline]
    pub fn nth(self, n: u32) -> Option<Card> {
        if n >= self.len() {
            return None;
        }
        let mut bits = self.0;
        for _ in 0..n {
            bits &= bits - 1;
        }
        Some(Card(bits.trailing_zeros() as u8))
    }
}

impl std::fmt::Debug for CardSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "CardSet(")?;
        let mut first = true;
        for card in self.iter() {
            if !first {
                write!(f, " ")?;
            }
            write!(f, "{}", card)?;
            first = false;
        }
        write!(f, ")")
    }
}

impl std::fmt::Display for CardSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut first = true;
        for card in self.iter() {
            if !first {
                write!(f, " ")?;
            }
            write!(f, "{}", card)?;
            first = false;
        }
        Ok(())
    }
}

impl FromIterator<Card> for CardSet {
    fn from_iter<I: IntoIterator<Item = Card>>(iter: I) -> Self {
        let mut set = CardSet::EMPTY;
        for card in iter {
            set.insert(card);
        }
        set
    }
}

impl IntoIterator for CardSet {
    type Item = Card;
    type IntoIter = CardSetIter;
    #[inline]
    fn into_iter(self) -> CardSetIter {
        self.iter()
    }
}

/// Iterator over cards in a [`CardSet`], yielding in ascending order.
/// Uses the BLSR (reset-lowest-set-bit) pattern.
#[derive(Clone)]
pub struct CardSetIter(u64);

impl Iterator for CardSetIter {
    type Item = Card;

    #[inline(always)]
    fn next(&mut self) -> Option<Card> {
        if self.0 == 0 {
            return None;
        }
        let lsb = self.0.trailing_zeros() as u8;
        self.0 &= self.0 - 1; // BLSR
        Some(Card(lsb))
    }

    #[inline(always)]
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = self.0.count_ones() as usize;
        (n, Some(n))
    }
}

impl ExactSizeIterator for CardSetIter {}

// ---------------------------------------------------------------------------
// Board representation
// ---------------------------------------------------------------------------

/// Community cards on the board. Fixed-size array (no heap allocation).
#[derive(Clone, Debug)]
pub struct Board {
    cards: [Card; 5],
    count: u8,
    mask: CardSet,
}

impl Board {
    #[inline]
    pub fn new() -> Self {
        Board {
            cards: [Card(0); 5],
            count: 0,
            mask: CardSet::EMPTY,
        }
    }

    pub fn from_cards(cards: &[Card]) -> Self {
        assert!(
            matches!(cards.len(), 0 | 3 | 4 | 5),
            "Board must have 0, 3, 4, or 5 cards, got {}",
            cards.len()
        );
        let mut mask = CardSet::EMPTY;
        let mut arr = [Card(0); 5];
        for (i, &c) in cards.iter().enumerate() {
            assert!(!mask.contains(c), "Duplicate card {} on board", c);
            mask.insert(c);
            arr[i] = c;
        }
        Board {
            cards: arr,
            count: cards.len() as u8,
            mask,
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        if s.is_empty() {
            return Some(Board::new());
        }
        let chars: Vec<char> = s.chars().collect();
        if chars.len() % 2 != 0 {
            return None;
        }
        let num_cards = chars.len() / 2;
        if !matches!(num_cards, 0 | 3 | 4 | 5) {
            return None;
        }
        let mut arr = [Card(0); 5];
        let mut mask = CardSet::EMPTY;
        for (i, chunk) in chars.chunks(2).enumerate() {
            let rank = Rank::from_char(chunk[0])?;
            let suit = Suit::from_char(chunk[1])?;
            let card = Card::new(rank, suit);
            if mask.contains(card) {
                return None;
            }
            mask.insert(card);
            arr[i] = card;
        }
        Some(Board {
            cards: arr,
            count: num_cards as u8,
            mask,
        })
    }

    #[inline]
    pub fn cards(&self) -> &[Card] {
        &self.cards[..self.count as usize]
    }

    #[inline]
    pub fn mask(&self) -> CardSet {
        self.mask
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.count as usize
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    #[inline]
    pub fn street(&self) -> Street {
        match self.count {
            0 => Street::Preflop,
            3 => Street::Flop,
            4 => Street::Turn,
            5 => Street::River,
            _ => unreachable!(),
        }
    }

    pub fn deal(&mut self, card: Card) -> Result<(), CardEngineError> {
        if self.count >= 5 {
            return Err(CardEngineError::BoardFull);
        }
        if self.mask.contains(card) {
            return Err(CardEngineError::DuplicateCard(card));
        }
        self.cards[self.count as usize] = card;
        self.count += 1;
        self.mask.insert(card);
        Ok(())
    }
}

impl Default for Board {
    fn default() -> Self {
        Board::new()
    }
}

impl std::fmt::Display for Board {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (i, card) in self.cards().iter().enumerate() {
            if i > 0 {
                write!(f, " ")?;
            }
            write!(f, "{}", card)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Street {
    Preflop,
    Flop,
    Turn,
    River,
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CardEngineError {
    DuplicateCard(Card),
    BoardFull,
    InsufficientCards { needed: usize, available: usize },
}

impl std::fmt::Display for CardEngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CardEngineError::DuplicateCard(c) => write!(f, "duplicate card: {}", c),
            CardEngineError::BoardFull => write!(f, "board already has 5 cards"),
            CardEngineError::InsufficientCards { needed, available } => {
                write!(
                    f,
                    "need {} cards but only {} available",
                    needed, available
                )
            }
        }
    }
}

impl std::error::Error for CardEngineError {}

// ---------------------------------------------------------------------------
// Deck
// ---------------------------------------------------------------------------

/// Deck with Fisher-Yates array and position table for O(1) removal.
pub struct Deck {
    cards: [Card; DECK_SIZE],
    positions: [u8; DECK_SIZE],
    cursor: u8,
    remaining: CardSet,
}

impl Deck {
    #[inline]
    pub fn new() -> Self {
        let mut cards = [Card(0); DECK_SIZE];
        let mut positions = [0u8; DECK_SIZE];
        for i in 0..DECK_SIZE {
            cards[i] = Card(i as u8);
            positions[i] = i as u8;
        }
        Deck {
            cards,
            positions,
            cursor: 0,
            remaining: CardSet::FULL_DECK,
        }
    }

    /// Fisher-Yates (Knuth) shuffle of remaining cards. O(n) and unbiased.
    pub fn shuffle(&mut self, rng: &mut impl Rng) {
        let n = DECK_SIZE - self.cursor as usize;
        let start = self.cursor as usize;
        for i in (1..n).rev() {
            let j = rng.next_u32_bounded((i + 1) as u32) as usize;
            self.swap_positions(start + i, start + j);
        }
    }

    #[inline(always)]
    pub fn remaining_count(&self) -> usize {
        DECK_SIZE - self.cursor as usize
    }

    #[inline(always)]
    pub fn remaining(&self) -> CardSet {
        self.remaining
    }

    #[inline(always)]
    pub fn contains(&self, card: Card) -> bool {
        self.remaining.contains(card)
    }

    #[inline]
    pub fn deal_one(&mut self) -> Option<Card> {
        if self.cursor as usize >= DECK_SIZE {
            return None;
        }
        let card = self.cards[self.cursor as usize];
        self.cursor += 1;
        self.remaining.remove(card);
        Some(card)
    }

    /// O(1) removal of a specific card via position-table swap.
    #[inline]
    pub fn remove_card(&mut self, card: Card) -> bool {
        if !self.remaining.contains(card) {
            return false;
        }
        let target_pos = self.positions[card.0 as usize] as usize;
        let cursor_pos = self.cursor as usize;
        self.swap_positions(target_pos, cursor_pos);
        self.cursor += 1;
        self.remaining.remove(card);
        true
    }

    #[inline]
    pub fn remove_cards(&mut self, cards: &[Card]) -> usize {
        let mut count = 0;
        for &card in cards {
            if self.remove_card(card) {
                count += 1;
            }
        }
        count
    }

    pub fn remove_set(&mut self, set: CardSet) -> usize {
        let mut count = 0;
        for card in set.iter() {
            if self.remove_card(card) {
                count += 1;
            }
        }
        count
    }

    pub fn generate_flop(&mut self, rng: &mut impl Rng) -> Result<[Card; 3], CardEngineError> {
        if self.remaining_count() < 3 {
            return Err(CardEngineError::InsufficientCards {
                needed: 3,
                available: self.remaining_count(),
            });
        }
        self.shuffle(rng);
        Ok([
            self.deal_one().unwrap(),
            self.deal_one().unwrap(),
            self.deal_one().unwrap(),
        ])
    }

    pub fn generate_turn(&mut self, rng: &mut impl Rng) -> Result<Card, CardEngineError> {
        if self.remaining_count() < 1 {
            return Err(CardEngineError::InsufficientCards {
                needed: 1,
                available: 0,
            });
        }
        self.shuffle(rng);
        Ok(self.deal_one().unwrap())
    }

    pub fn generate_river(&mut self, rng: &mut impl Rng) -> Result<Card, CardEngineError> {
        if self.remaining_count() < 1 {
            return Err(CardEngineError::InsufficientCards {
                needed: 1,
                available: 0,
            });
        }
        self.shuffle(rng);
        Ok(self.deal_one().unwrap())
    }

    pub fn remaining_cards(&self) -> &[Card] {
        &self.cards[self.cursor as usize..]
    }

    pub fn reset(&mut self) {
        for i in 0..DECK_SIZE {
            self.cards[i] = Card(i as u8);
            self.positions[i] = i as u8;
        }
        self.cursor = 0;
        self.remaining = CardSet::FULL_DECK;
    }

    #[inline(always)]
    fn swap_positions(&mut self, a: usize, b: usize) {
        if a == b {
            return;
        }
        let card_a = self.cards[a];
        let card_b = self.cards[b];
        self.cards.swap(a, b);
        self.positions[card_a.0 as usize] = b as u8;
        self.positions[card_b.0 as usize] = a as u8;
    }
}

impl Default for Deck {
    fn default() -> Self {
        Deck::new()
    }
}

impl std::fmt::Debug for Deck {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Deck({} remaining: {})",
            self.remaining_count(),
            self.remaining
        )
    }
}

// ---------------------------------------------------------------------------
// RNG
// ---------------------------------------------------------------------------

/// Minimal RNG trait for deck shuffling.
pub trait Rng {
    fn next_u64(&mut self) -> u64;

    /// Unbiased bounded random using Lemire's nearly-divisionless method.
    #[inline]
    fn next_u32_bounded(&mut self, bound: u32) -> u32 {
        let mut x = self.next_u64() as u32;
        let mut m = (x as u64) * (bound as u64);
        let mut l = m as u32;
        if l < bound {
            let threshold = bound.wrapping_neg() % bound;
            while l < threshold {
                x = self.next_u64() as u32;
                m = (x as u64) * (bound as u64);
                l = m as u32;
            }
        }
        (m >> 32) as u32
    }
}

/// SplitMix64 PRNG. Period 2^64, passes BigCrush.
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    #[inline]
    pub const fn new(seed: u64) -> Self {
        SplitMix64 { state: seed }
    }

    pub fn from_time() -> Self {
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0xdeadbeef);
        SplitMix64::new(seed)
    }
}

impl Rng for SplitMix64 {
    #[inline(always)]
    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
}

// ---------------------------------------------------------------------------
// Public API free functions
// ---------------------------------------------------------------------------

/// Create a new full 52-card deck.
///
/// # Example
/// ```
/// let deck = holdem_card_engine::create_deck();
/// assert_eq!(deck.remaining_count(), 52);
/// ```
#[inline]
pub fn create_deck() -> Deck {
    Deck::new()
}

/// Remove specific cards from a deck. Returns count removed.
///
/// # Example
/// ```
/// use holdem_card_engine::*;
/// let mut deck = create_deck();
/// let ah = Card::new(Rank::Ace, Suit::Hearts);
/// let ks = Card::new(Rank::King, Suit::Spades);
/// let removed = remove_cards(&mut deck, &[ah, ks]);
/// assert_eq!(removed, 2);
/// assert_eq!(deck.remaining_count(), 50);
/// ```
#[inline]
pub fn remove_cards(deck: &mut Deck, cards: &[Card]) -> usize {
    deck.remove_cards(cards)
}

/// Generate a random flop (3 cards) from the deck.
///
/// # Example
/// ```
/// use holdem_card_engine::*;
/// let mut deck = create_deck();
/// let mut rng = SplitMix64::new(42);
/// let flop = generate_flop(&mut deck, &mut rng).unwrap();
/// assert_eq!(deck.remaining_count(), 49);
/// ```
#[inline]
pub fn generate_flop(deck: &mut Deck, rng: &mut impl Rng) -> Result<[Card; 3], CardEngineError> {
    deck.generate_flop(rng)
}

/// Generate a random turn card from the deck.
///
/// # Example
/// ```
/// use holdem_card_engine::*;
/// let mut deck = create_deck();
/// let mut rng = SplitMix64::new(42);
/// let _flop = generate_flop(&mut deck, &mut rng).unwrap();
/// let turn = generate_turn(&mut deck, &mut rng).unwrap();
/// assert_eq!(deck.remaining_count(), 48);
/// ```
#[inline]
pub fn generate_turn(deck: &mut Deck, rng: &mut impl Rng) -> Result<Card, CardEngineError> {
    deck.generate_turn(rng)
}

/// Generate a random river card from the deck.
///
/// # Example
/// ```
/// use holdem_card_engine::*;
/// let mut deck = create_deck();
/// let mut rng = SplitMix64::new(42);
/// let _flop = generate_flop(&mut deck, &mut rng).unwrap();
/// let _turn = generate_turn(&mut deck, &mut rng).unwrap();
/// let river = generate_river(&mut deck, &mut rng).unwrap();
/// assert_eq!(deck.remaining_count(), 47);
/// ```
#[inline]
pub fn generate_river(deck: &mut Deck, rng: &mut impl Rng) -> Result<Card, CardEngineError> {
    deck.generate_river(rng)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_encoding_roundtrip() {
        for r in Rank::ALL {
            for s in Suit::ALL {
                let c = Card::new(r, s);
                assert_eq!(c.rank(), r);
                assert_eq!(c.suit(), s);
                assert!(c.raw() < 52);
            }
        }
    }

    #[test]
    fn card_unique_values() {
        let mut seen = [false; 52];
        for r in Rank::ALL {
            for s in Suit::ALL {
                let c = Card::new(r, s);
                assert!(!seen[c.raw() as usize], "duplicate card value");
                seen[c.raw() as usize] = true;
            }
        }
        assert!(seen.iter().all(|&v| v), "not all 52 values covered");
    }

    #[test]
    fn card_parse() {
        assert_eq!(Card::parse("Ah"), Some(Card::new(Rank::Ace, Suit::Hearts)));
        assert_eq!(Card::parse("2c"), Some(Card::new(Rank::Two, Suit::Clubs)));
        assert_eq!(
            Card::parse("Td"),
            Some(Card::new(Rank::Ten, Suit::Diamonds))
        );
        assert_eq!(
            Card::parse("Ks"),
            Some(Card::new(Rank::King, Suit::Spades))
        );
        assert_eq!(Card::parse("Zz"), None);
        assert_eq!(Card::parse("A"), None);
        assert_eq!(Card::parse("Ahx"), None);
    }

    #[test]
    fn card_display() {
        assert_eq!(format!("{}", Card::new(Rank::Ace, Suit::Hearts)), "Ah");
        assert_eq!(format!("{}", Card::new(Rank::Ten, Suit::Diamonds)), "Td");
    }

    #[test]
    fn cardset_full_deck_count() {
        assert_eq!(CardSet::FULL_DECK.len(), 52);
        assert_eq!(CardSet::EMPTY.len(), 0);
    }

    #[test]
    fn cardset_insert_remove() {
        let mut set = CardSet::EMPTY;
        let ah = Card::new(Rank::Ace, Suit::Hearts);
        let ks = Card::new(Rank::King, Suit::Spades);
        assert!(set.insert(ah));
        assert!(!set.insert(ah));
        assert!(set.contains(ah));
        assert_eq!(set.len(), 1);
        set.insert(ks);
        assert_eq!(set.len(), 2);
        assert!(set.remove(ah));
        assert!(!set.remove(ah));
        assert!(!set.contains(ah));
        assert_eq!(set.len(), 1);
    }

    #[test]
    fn cardset_set_operations() {
        let a: CardSet = [
            Card::new(Rank::Ace, Suit::Hearts),
            Card::new(Rank::King, Suit::Spades),
        ]
        .iter()
        .copied()
        .collect();
        let b: CardSet = [
            Card::new(Rank::King, Suit::Spades),
            Card::new(Rank::Queen, Suit::Diamonds),
        ]
        .iter()
        .copied()
        .collect();
        assert_eq!(a.union(b).len(), 3);
        assert_eq!(a.intersection(b).len(), 1);
        assert!(a.intersects(b));
        assert_eq!(a.difference(b).len(), 1);
        assert_eq!(b.difference(a).len(), 1);
    }

    #[test]
    fn cardset_iter_order() {
        let cards: Vec<Card> = CardSet::FULL_DECK.iter().collect();
        assert_eq!(cards.len(), 52);
        for i in 1..cards.len() {
            assert!(cards[i].raw() > cards[i - 1].raw());
        }
    }

    #[test]
    fn cardset_iter_exact_size() {
        assert_eq!(CardSet::FULL_DECK.iter().len(), 52);
    }

    #[test]
    fn cardset_from_iterator() {
        let cards = vec![
            Card::new(Rank::Ace, Suit::Hearts),
            Card::new(Rank::King, Suit::Spades),
        ];
        let set: CardSet = cards.into_iter().collect();
        assert_eq!(set.len(), 2);
    }

    #[test]
    fn cardset_rank_mask() {
        let mut set = CardSet::EMPTY;
        for s in Suit::ALL {
            set.insert(Card::new(Rank::Ace, s));
        }
        assert_eq!(set.rank_mask(), 1u16 << 12);
        assert_eq!(CardSet::FULL_DECK.rank_mask(), (1u16 << 13) - 1);
    }

    #[test]
    fn cardset_suit_count() {
        for s in Suit::ALL {
            assert_eq!(CardSet::FULL_DECK.suit_count(s), 13);
        }
        assert_eq!(CardSet::EMPTY.suit_count(Suit::Hearts), 0);
    }

    #[test]
    fn cardset_nth() {
        assert_eq!(CardSet::FULL_DECK.nth(0), Some(Card(0)));
        assert_eq!(CardSet::FULL_DECK.nth(51), Some(Card(51)));
        assert_eq!(CardSet::FULL_DECK.nth(52), None);
        let mut small = CardSet::EMPTY;
        small.insert(Card(10));
        small.insert(Card(30));
        small.insert(Card(50));
        assert_eq!(small.nth(0), Some(Card(10)));
        assert_eq!(small.nth(1), Some(Card(30)));
        assert_eq!(small.nth(2), Some(Card(50)));
        assert_eq!(small.nth(3), None);
    }

    #[test]
    fn cardset_subset() {
        let a: CardSet = [Card(0), Card(1)].iter().copied().collect();
        let b: CardSet = [Card(0), Card(1), Card(2)].iter().copied().collect();
        assert!(a.is_subset_of(b));
        assert!(!b.is_subset_of(a));
        assert!(CardSet::EMPTY.is_subset_of(a));
    }

    #[test]
    fn cardset_remove_all() {
        let mut deck = CardSet::FULL_DECK;
        let hole: CardSet = [
            Card::new(Rank::Ace, Suit::Hearts),
            Card::new(Rank::King, Suit::Spades),
        ]
        .iter()
        .copied()
        .collect();
        deck.remove_all(hole);
        assert_eq!(deck.len(), 50);
        assert!(!deck.contains(Card::new(Rank::Ace, Suit::Hearts)));
    }

    #[test]
    fn cardset_cards_of_suit() {
        for s in Suit::ALL {
            let suited = CardSet::FULL_DECK.cards_of_suit(s);
            assert_eq!(suited.len(), 13);
            for card in suited.iter() {
                assert_eq!(card.suit(), s);
            }
        }
    }

    #[test]
    fn cardset_symmetric_difference() {
        let a: CardSet = [Card(0), Card(1), Card(2)].iter().copied().collect();
        let b: CardSet = [Card(1), Card(2), Card(3)].iter().copied().collect();
        let sym = a.symmetric_difference(b);
        assert_eq!(sym.len(), 2);
        assert!(sym.contains(Card(0)));
        assert!(sym.contains(Card(3)));
    }

    #[test]
    fn board_parse_flop() {
        let b = Board::parse("AhKd3c").unwrap();
        assert_eq!(b.len(), 3);
        assert_eq!(b.street(), Street::Flop);
        assert_eq!(b.cards()[0], Card::new(Rank::Ace, Suit::Hearts));
    }

    #[test]
    fn board_parse_turn() {
        let b = Board::parse("AhKd3c7s").unwrap();
        assert_eq!(b.len(), 4);
        assert_eq!(b.street(), Street::Turn);
    }

    #[test]
    fn board_parse_river() {
        let b = Board::parse("AhKd3c7s2h").unwrap();
        assert_eq!(b.len(), 5);
        assert_eq!(b.street(), Street::River);
    }

    #[test]
    fn board_empty() {
        let b = Board::parse("").unwrap();
        assert_eq!(b.len(), 0);
        assert_eq!(b.street(), Street::Preflop);
    }

    #[test]
    fn board_duplicate_rejected() {
        assert!(Board::parse("AhAh3c").is_none());
    }

    #[test]
    fn board_invalid_length() {
        assert!(Board::parse("AhKd").is_none());
    }

    #[test]
    fn board_deal() {
        let mut b = Board::new();
        b.deal(Card::new(Rank::Ace, Suit::Hearts)).unwrap();
        b.deal(Card::new(Rank::King, Suit::Diamonds)).unwrap();
        b.deal(Card::new(Rank::Three, Suit::Clubs)).unwrap();
        assert_eq!(b.street(), Street::Flop);
        b.deal(Card::new(Rank::Seven, Suit::Spades)).unwrap();
        assert_eq!(b.street(), Street::Turn);
        b.deal(Card::new(Rank::Two, Suit::Hearts)).unwrap();
        assert_eq!(b.street(), Street::River);
        assert!(b.deal(Card::new(Rank::Nine, Suit::Clubs)).is_err());
    }

    #[test]
    fn board_deal_duplicate_rejected() {
        let mut b = Board::new();
        let ah = Card::new(Rank::Ace, Suit::Hearts);
        b.deal(ah).unwrap();
        assert!(b.deal(ah).is_err());
    }

    #[test]
    fn board_display() {
        let b = Board::from_cards(&[
            Card::new(Rank::Ace, Suit::Hearts),
            Card::new(Rank::King, Suit::Diamonds),
            Card::new(Rank::Three, Suit::Clubs),
        ]);
        assert_eq!(format!("{}", b), "Ah Kd 3c");
    }

    #[test]
    fn deck_new_has_52_cards() {
        let deck = create_deck();
        assert_eq!(deck.remaining_count(), 52);
        assert_eq!(deck.remaining(), CardSet::FULL_DECK);
    }

    #[test]
    fn deck_deal_one() {
        let mut deck = create_deck();
        let card = deck.deal_one().unwrap();
        assert_eq!(deck.remaining_count(), 51);
        assert!(!deck.contains(card));
    }

    #[test]
    fn deck_deal_all_52() {
        let mut deck = create_deck();
        let mut dealt = CardSet::EMPTY;
        for _ in 0..52 {
            let c = deck.deal_one().unwrap();
            assert!(!dealt.contains(c), "dealt duplicate card");
            dealt.insert(c);
        }
        assert_eq!(dealt, CardSet::FULL_DECK);
        assert!(deck.deal_one().is_none());
    }

    #[test]
    fn deck_remove_specific_card() {
        let mut deck = create_deck();
        let ah = Card::new(Rank::Ace, Suit::Hearts);
        assert!(deck.remove_card(ah));
        assert!(!deck.contains(ah));
        assert_eq!(deck.remaining_count(), 51);
        assert!(!deck.remove_card(ah));
    }

    #[test]
    fn deck_remove_cards_batch() {
        let mut deck = create_deck();
        let cards = [
            Card::new(Rank::Ace, Suit::Hearts),
            Card::new(Rank::King, Suit::Spades),
            Card::new(Rank::Queen, Suit::Diamonds),
        ];
        let removed = remove_cards(&mut deck, &cards);
        assert_eq!(removed, 3);
        assert_eq!(deck.remaining_count(), 49);
        for c in &cards {
            assert!(!deck.contains(*c));
        }
    }

    #[test]
    fn deck_remove_set() {
        let mut deck = create_deck();
        let set: CardSet = [
            Card::new(Rank::Two, Suit::Clubs),
            Card::new(Rank::Three, Suit::Diamonds),
        ]
        .iter()
        .copied()
        .collect();
        assert_eq!(deck.remove_set(set), 2);
        assert_eq!(deck.remaining_count(), 50);
    }

    #[test]
    fn deck_generate_flop() {
        let mut deck = create_deck();
        let mut rng = SplitMix64::new(12345);
        let flop = generate_flop(&mut deck, &mut rng).unwrap();
        assert_eq!(deck.remaining_count(), 49);
        let set: CardSet = flop.iter().copied().collect();
        assert_eq!(set.len(), 3);
    }

    #[test]
    fn deck_generate_full_board() {
        let mut deck = create_deck();
        let mut rng = SplitMix64::new(42);
        let flop = generate_flop(&mut deck, &mut rng).unwrap();
        let turn = generate_turn(&mut deck, &mut rng).unwrap();
        let river = generate_river(&mut deck, &mut rng).unwrap();
        assert_eq!(deck.remaining_count(), 47);
        let mut set = CardSet::EMPTY;
        for c in &flop {
            assert!(set.insert(*c));
        }
        assert!(set.insert(turn));
        assert!(set.insert(river));
        assert_eq!(set.len(), 5);
    }

    #[test]
    fn deck_remove_then_generate() {
        let mut deck = create_deck();
        let mut rng = SplitMix64::new(99);
        let hole = [
            Card::new(Rank::Ace, Suit::Hearts),
            Card::new(Rank::King, Suit::Spades),
        ];
        remove_cards(&mut deck, &hole);
        assert_eq!(deck.remaining_count(), 50);
        let flop = generate_flop(&mut deck, &mut rng).unwrap();
        let turn = generate_turn(&mut deck, &mut rng).unwrap();
        let river = generate_river(&mut deck, &mut rng).unwrap();
        for c in flop
            .iter()
            .chain(std::iter::once(&turn))
            .chain(std::iter::once(&river))
        {
            assert_ne!(*c, hole[0]);
            assert_ne!(*c, hole[1]);
        }
        assert_eq!(deck.remaining_count(), 45);
    }

    #[test]
    fn deck_shuffle_different_orders() {
        let mut d1 = create_deck();
        let mut d2 = create_deck();
        d1.shuffle(&mut SplitMix64::new(1));
        d2.shuffle(&mut SplitMix64::new(2));
        let c1: Vec<Card> = (0..52).map(|_| d1.deal_one().unwrap()).collect();
        let c2: Vec<Card> = (0..52).map(|_| d2.deal_one().unwrap()).collect();
        assert_ne!(c1, c2);
    }

    #[test]
    fn deck_reset() {
        let mut deck = create_deck();
        let mut rng = SplitMix64::new(42);
        let _ = generate_flop(&mut deck, &mut rng).unwrap();
        assert_eq!(deck.remaining_count(), 49);
        deck.reset();
        assert_eq!(deck.remaining_count(), 52);
        assert_eq!(deck.remaining(), CardSet::FULL_DECK);
    }

    #[test]
    fn deck_insufficient_cards_error() {
        let mut deck = create_deck();
        let mut rng = SplitMix64::new(42);
        for _ in 0..51 {
            deck.deal_one().unwrap();
        }
        assert!(generate_flop(&mut deck, &mut rng).is_err());
    }

    #[test]
    fn splitmix64_deterministic() {
        let mut r1 = SplitMix64::new(42);
        let mut r2 = SplitMix64::new(42);
        for _ in 0..100 {
            assert_eq!(r1.next_u64(), r2.next_u64());
        }
    }

    #[test]
    fn splitmix64_bounded_in_range() {
        let mut rng = SplitMix64::new(123);
        for bound in [1u32, 2, 3, 5, 10, 52, 100, 1000] {
            for _ in 0..1000 {
                let v = rng.next_u32_bounded(bound);
                assert!(v < bound, "got {} for bound {}", v, bound);
            }
        }
    }

    #[test]
    fn rank_from_u8_roundtrip() {
        for i in 0..=12u8 {
            assert_eq!(Rank::from_u8(i).unwrap() as u8, i);
        }
        assert!(Rank::from_u8(13).is_none());
    }

    #[test]
    fn suit_from_u8_roundtrip() {
        for i in 0..=3u8 {
            assert_eq!(Suit::from_u8(i).unwrap() as u8, i);
        }
        assert!(Suit::from_u8(4).is_none());
    }

    #[test]
    fn rank_char_roundtrip() {
        for r in Rank::ALL {
            assert_eq!(Rank::from_char(r.as_char()), Some(r));
        }
    }

    #[test]
    fn suit_char_roundtrip() {
        for s in Suit::ALL {
            assert_eq!(Suit::from_char(s.as_char()), Some(s));
        }
    }

    #[test]
    fn full_scenario_two_players() {
        let mut deck = create_deck();
        let mut rng = SplitMix64::new(777);
        deck.shuffle(&mut rng);
        let p1 = [deck.deal_one().unwrap(), deck.deal_one().unwrap()];
        let p2 = [deck.deal_one().unwrap(), deck.deal_one().unwrap()];
        assert_eq!(deck.remaining_count(), 48);

        let mut board = Board::new();
        let flop = generate_flop(&mut deck, &mut rng).unwrap();
        for c in &flop {
            board.deal(*c).unwrap();
        }
        assert_eq!(board.street(), Street::Flop);

        let turn = generate_turn(&mut deck, &mut rng).unwrap();
        board.deal(turn).unwrap();
        assert_eq!(board.street(), Street::Turn);

        let river = generate_river(&mut deck, &mut rng).unwrap();
        board.deal(river).unwrap();
        assert_eq!(board.street(), Street::River);

        let mut all = CardSet::EMPTY;
        for c in p1.iter().chain(p2.iter()).chain(board.cards().iter()) {
            assert!(all.insert(*c), "duplicate card: {}", c);
        }
        assert_eq!(all.len(), 9);
        assert_eq!(deck.remaining_count(), 43);
    }

    #[test]
    fn stress_deal_1000_boards() {
        let mut rng = SplitMix64::new(0xCAFEBABE);
        for _ in 0..1000 {
            let mut deck = create_deck();
            deck.shuffle(&mut rng);
            let mut dead = CardSet::EMPTY;
            for _ in 0..4 {
                let c = deck.deal_one().unwrap();
                assert!(!dead.contains(c));
                dead.insert(c);
            }
            let flop = generate_flop(&mut deck, &mut rng).unwrap();
            for c in &flop {
                assert!(!dead.contains(*c));
                dead.insert(*c);
            }
            let turn = generate_turn(&mut deck, &mut rng).unwrap();
            assert!(!dead.contains(turn));
            dead.insert(turn);
            let river = generate_river(&mut deck, &mut rng).unwrap();
            assert!(!dead.contains(river));
            dead.insert(river);
            assert_eq!(dead.len(), 9);
            assert_eq!(deck.remaining_count(), 43);
        }
    }
}
