//! Capabilities, and what an act needs (§4).
//!
//! Actions and names are byte strings, and a range of either is half open.

/// A range of byte strings from `from` up to, not including, `to`. With no `to`, it has no end.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Range {
    from: Vec<u8>,
    to: Option<Vec<u8>>,
}

impl Range {
    /// A range with something in it, or nothing.
    pub fn new(from: Vec<u8>, to: Option<Vec<u8>>) -> Option<Self> {
        if to.as_ref().is_some_and(|to| *to <= from) {
            return None;
        }
        Some(Range { from, to })
    }

    /// The range holding everything.
    pub fn all() -> Self {
        Range {
            from: Vec::new(),
            to: None,
        }
    }

    /// The range holding exactly one byte string.
    pub fn only(one: &[u8]) -> Self {
        let mut next = one.to_vec();
        next.push(0);
        Range {
            from: one.to_vec(),
            to: Some(next),
        }
    }

    /// Where it starts.
    pub fn from(&self) -> &[u8] {
        &self.from
    }

    /// Where it ends, if it does.
    pub fn to(&self) -> Option<&[u8]> {
        self.to.as_deref()
    }

    /// Whether a byte string is in it.
    pub fn contains(&self, one: &[u8]) -> bool {
        self.from.as_slice() <= one && self.to.as_ref().is_none_or(|to| one < to.as_slice())
    }

    /// Whether it holds everything.
    pub fn is_all(&self) -> bool {
        self.from.is_empty() && self.to.is_none()
    }

    /// Whether another range lies inside this one.
    pub fn covers(&self, other: &Range) -> bool {
        let end = match (&self.to, &other.to) {
            (None, _) => true,
            (Some(_), None) => false,
            (Some(mine), Some(theirs)) => theirs <= mine,
        };
        end && self.from <= other.from
    }
}

/// A range of names on one commons.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
    /// The commons.
    pub commons: Vec<u8>,
    /// The names on it.
    pub names: Range,
}

/// A capability: a range of actions over a range of names. With no commons, it means every one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cap {
    /// The actions.
    pub actions: Range,
    /// The commons, or every one.
    pub commons: Option<Vec<u8>>,
    /// The names.
    pub names: Range,
}

/// What an act needs: one action over one region.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Need {
    /// The action.
    pub action: Vec<u8>,
    /// Where.
    pub region: Region,
}

impl Cap {
    /// Whether another capability lies inside this one.
    pub fn covers(&self, other: &Cap) -> bool {
        let commons = self.commons.is_none() || self.commons == other.commons;
        commons && self.actions.covers(&other.actions) && self.names.covers(&other.names)
    }
}

impl Cap {
    /// Whether it holds an action on a region: the same as covering that need as a capability. A range
    /// covers `[a, a\0)` exactly when it holds `a`, since `a\0` is the least string above `a`.
    pub fn holds(&self, action: &[u8], region: &Region) -> bool {
        let commons = self.commons.as_ref().is_none_or(|c| *c == region.commons);
        commons && self.actions.contains(action) && self.names.covers(&region.names)
    }
}

impl From<Need> for Cap {
    fn from(need: Need) -> Cap {
        Cap {
            actions: Range::only(&need.action),
            commons: Some(need.region.commons),
            names: need.region.names,
        }
    }
}

/// Whether each capability lies inside a single one of those held. Adjacent ones don't combine.
pub fn all_inside(wanted: &[Cap], held: &[Cap]) -> bool {
    wanted
        .iter()
        .all(|w| held.iter().any(|held| held.covers(w)))
}
