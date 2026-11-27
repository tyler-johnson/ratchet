//! Sets of events, by position.

/// A set of small numbers.
#[derive(Clone, Debug, Default)]
pub(crate) struct Bits(Vec<u64>);

/// Two are equal when they hold the same numbers, whatever zero words either ends with: taking a number
/// out leaves its word.
impl PartialEq for Bits {
    fn eq(&self, other: &Self) -> bool {
        let (short, long) = match self.0.len() <= other.0.len() {
            true => (&self.0, &other.0),
            false => (&other.0, &self.0),
        };
        let word = |at: usize| short.get(at).copied().unwrap_or(0);
        long.iter().enumerate().all(|(at, w)| *w == word(at))
    }
}

impl Eq for Bits {}

const WIDTH: usize = 64;

impl Bits {
    pub(crate) fn has(&self, at: usize) -> bool {
        let word = self.0.get(at / WIDTH).copied().unwrap_or(0);
        word & (1 << (at % WIDTH)) != 0
    }

    /// Adds a number. Returns whether it's new.
    pub(crate) fn add(&mut self, at: usize) -> bool {
        let index = at / WIDTH;
        if self.0.len() <= index {
            self.0.resize(index.saturating_add(1), 0);
        }
        let Some(word) = self.0.get_mut(index) else {
            return false;
        };
        let bit = 1 << (at % WIDTH);
        let new = *word & bit == 0;
        *word |= bit;
        new
    }

    pub(crate) fn remove(&mut self, at: usize) {
        if let Some(word) = self.0.get_mut(at / WIDTH) {
            *word &= !(1 << (at % WIDTH));
        }
    }

    /// Adds everything in the other.
    pub(crate) fn join(&mut self, other: &Bits) {
        if self.0.len() < other.0.len() {
            self.0.resize(other.0.len(), 0);
        }
        for (word, more) in self.0.iter_mut().zip(&other.0) {
            *word |= *more;
        }
    }

    /// Takes out whatever isn't in the other.
    pub(crate) fn keep(&mut self, other: &Bits) {
        for (at, word) in self.0.iter_mut().enumerate() {
            *word &= other.0.get(at).copied().unwrap_or(0);
        }
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.0.iter().enumerate().flat_map(|(index, word)| {
            let word = *word;
            (0..WIDTH)
                .filter(move |bit| word & (1 << bit) != 0)
                .map(move |bit| index.saturating_mul(WIDTH).saturating_add(bit))
        })
    }

    pub(crate) fn len(&self) -> usize {
        self.0.iter().map(|word| word.count_ones() as usize).sum()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.iter().all(|word| *word == 0)
    }
}

impl FromIterator<usize> for Bits {
    fn from_iter<I: IntoIterator<Item = usize>>(items: I) -> Self {
        let mut bits = Bits::default();
        for item in items {
            bits.add(item);
        }
        bits
    }
}

#[cfg(test)]
mod tests {
    use super::Bits;

    #[test]
    fn sets() {
        let mut a: Bits = [1, 64, 65, 200].into_iter().collect();
        assert!(!a.add(64) && a.add(3));
        a.remove(65);
        a.remove(9999);
        a.add(2000);
        a.remove(2000);
        assert!(!a.has(2000));
        assert_eq!(a.iter().collect::<Vec<_>>(), vec![1, 3, 64, 200]);
        let b: Bits = [3, 64, 300].into_iter().collect();
        a.keep(&b);
        assert_eq!(a.iter().collect::<Vec<_>>(), vec![3, 64]);
        assert_eq!(
            (a.len(), a.has(64), a.has(65), a.is_empty()),
            (2, true, false, false)
        );
        a.keep(&Bits::default());
        assert!(a.is_empty());
        let mut short: Bits = [1].into_iter().collect();
        short.join(&[2, 300].into_iter().collect());
        assert_eq!(short.iter().collect::<Vec<_>>(), vec![1, 2, 300]);
        let mut long: Bits = [400].into_iter().collect();
        long.join(&[5].into_iter().collect());
        assert_eq!(long.iter().collect::<Vec<_>>(), vec![5, 400]);
    }

    #[test]
    fn equal_sets_are_equal_however_made() {
        let mut taken: Bits = [1, 64].into_iter().collect();
        taken.remove(64);
        let one: Bits = [1].into_iter().collect();
        assert!(taken == one && one == taken);
        assert!(taken != Bits::default() && Bits::default() != taken);
        taken.remove(1);
        assert!(taken == Bits::default() && Bits::default() == taken);
        let two: Bits = [1, 200].into_iter().collect();
        assert!(two != one && one != two);
    }
}
