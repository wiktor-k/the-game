//! How at home someone is in each element, by [`Spell`], then in leaf magic,
//! -50 to 50 each; and how strong a card makes who it calls.

use crate::{Kind, Spell};

/// How at home someone is in each, leaf magic last.
pub type Affinities = [i8; 5];

/// Where leaf magic is among them, after the elements.
pub const LEAF: usize = 4;
/// How far each goes, either way.
pub const MAX_AFFINITY: i8 = 50;
/// How much more at home a monster called is in what it casts, a point of
/// its card's strength.
const CALLED: i8 = 5;

/// Experience a card needs for each level: a game it's in, and each card
/// it turns over, a point.
pub const CARD_LEVELS: [u8; 3] = [16, 48, 96];

/// The strength of a card at `level`, its kind's being `strength`: a point
/// more a level, to 15.
pub fn card_strength(strength: u8, level: u8) -> u8 {
    (strength + level).min(15)
}

impl Kind {
    /// What casting it moves someone towards, by its place in
    /// [`Affinities`]: its element (ice for a Mirror, Sap and Mime), or for
    /// healing, boosts and Call, leaf magic.
    pub fn leans(self) -> Option<usize> {
        match self {
            Kind::Spell(spell, _) => Some(spell as usize),
            Kind::Mirror(_) | Kind::Sap(_) | Kind::Mime { .. } => Some(Spell::Ice as usize),
            Kind::Heal(_) | Kind::Boost(_) | Kind::Call => Some(LEAF),
            _ => None,
        }
    }
}

/// Moves `affinity` `by` towards what's at `home`, and as far away from the
/// opposite element; leaf magic has none.
pub fn lean(affinity: &mut Affinities, home: usize, by: i8) {
    let mut bump = |at: usize, by: i8| {
        affinity[at] = affinity[at]
            .saturating_add(by)
            .clamp(-MAX_AFFINITY, MAX_AFFINITY);
    };
    bump(home, by);
    let element = Spell::ALL.into_iter().find(|&spell| spell as usize == home);
    if let Some(element) = element {
        bump(element.opposite() as usize, -by);
    }
}

/// How at home a monster is in each, called by a card this strong, if it
/// doesn't say itself: in what its `skills` are cast in, the more the
/// stronger; and in its own `element`, if none of them moved it there.
pub fn called_affinity(
    skills: impl IntoIterator<Item = Kind>,
    element: Option<Spell>,
    strength: u8,
) -> Affinities {
    let mut affinity = [0; 5];
    let by = CALLED.saturating_mul(strength as i8);
    for home in skills.into_iter().filter_map(Kind::leans) {
        lean(&mut affinity, home, by);
    }
    if let Some(element) = element
        && affinity[element as usize] == 0
    {
        lean(&mut affinity, element as usize, by);
    }
    affinity
}
