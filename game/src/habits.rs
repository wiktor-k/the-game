//! What gear does by itself while it's worn, where the runes on its board say
//! when: `habits.lisp`. In a weapon's slots too; what has no when is a skill, for
//! a weapon to teach.

use defs::{Habit, Meaning, Passive, Reading, Spell, Status, Ways};

use crate::{
    assets::HABITS,
    items::{Growth, SLOTS, Slot, Stat, Stats},
    skills::{self, Laid},
};

/// A habit, from `habits.lisp`.
pub struct HabitDef {
    pub name: &'static str,
    /// What runes say for it.
    pub written: Meaning,
    pub does: Habit,
    pub about: &'static str,
}

/// What runes that say when come to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Worn {
    /// An index into `HABITS`.
    habit: u8,
    /// How strong, in a hundred of what the plainest runes do.
    strength: u16,
}

/// How much stronger it is in the gear it belongs in, in a hundred: as one
/// strikes in a weapon, as one's struck in armor, the rest in an accessory.
const AT_HOME: u16 = 30;

impl Worn {
    /// What's `said`, if it's with a when, and there's something for it.
    pub fn of(said: &Reading) -> Option<Self> {
        let Meaning { root, ways } = said.meaning;
        // What's said for a status may have no habit of its own: then it's only
        // that what it casts leaves it more often.
        let plain = ways.without(Ways::STING);
        let habit = [ways, plain].into_iter().find_map(|ways| {
            let written = Meaning { root, ways };
            HABITS.iter().position(|habit| habit.written == written)
        })?;
        Some(Self {
            habit: habit as u8,
            strength: skills::strong(said),
        })
    }

    pub fn def(self) -> &'static HabitDef {
        &HABITS[usize::from(self.habit)]
    }

    /// The gear it belongs in.
    fn belongs(self) -> Slot {
        let ways = self.def().written.ways;
        match () {
            _ if ways.has(Ways::STRIKE) => Slot::Weapon,
            _ if ways.has(Ways::STRUCK) => Slot::Armor,
            _ => Slot::Accessory,
        }
    }
}

/// The skill that's `said` besides when.
pub fn cast(said: &Reading) -> Option<usize> {
    let Meaning { root, ways } = said.meaning;
    let ways = ways.without(Ways::WHEN.with(Ways::CURE).with(Ways::FADE));
    // Only leaf's sting is a skill by itself.
    [ways, ways.without(Ways::STING)]
        .into_iter()
        .find_map(|ways| {
            skills::meant(&Reading {
                meaning: Meaning { root, ways },
                quick: false,
                held: false,
                ..*said
            })
        })
}

/// A habit of something someone wears.
#[derive(Clone, Copy)]
pub struct Active<'a> {
    pub def: &'static HabitDef,
    strength: u16,
    /// The runes that say it.
    pub laid: &'a Laid,
}

impl Active<'_> {
    /// `n`, for how strong it is: at least 1, and no more than `most`.
    fn many(self, n: u8, most: u16) -> u16 {
        let n = (u32::from(n) * u32::from(self.strength) + 50) / 100;
        (n as u16).clamp(1, most)
    }

    /// The same of something that happens so many times in a hundred: never
    /// always, unless it does.
    pub fn often(self, n: u8) -> u16 {
        match n {
            100 => 100,
            _ => self.many(n, 90),
        }
    }
}

impl Stats {
    /// What their gear does by itself.
    pub fn habits(&self) -> impl Iterator<Item = Active<'_>> + '_ {
        let weapon = (0..skills::MAX_SLOTS).filter_map(|n| self.laid(n));
        // One that's a skill, more of a stat for good, is learnt there.
        let weapon = weapon.filter(|laid| laid.skill().is_none());
        let weapon = weapon.map(|laid| (Slot::Weapon, laid));
        let pieces = SLOTS
            .into_iter()
            .filter_map(|slot| Some((slot, self.piece(slot)?)));
        weapon.chain(pieces).filter_map(|(slot, laid)| {
            let worn = Laid::worn(laid)?;
            let more = if worn.belongs() == slot { AT_HOME } else { 0 };
            Some(Active {
                def: worn.def(),
                strength: worn.strength + more,
                laid,
            })
        })
    }

    /// The sum of what `each` habit gives of something, if it does.
    fn gives(&self, each: impl Fn(Active, Habit) -> Option<u16>) -> u16 {
        let all = self
            .habits()
            .filter_map(|habit| each(habit, habit.def.does));
        all.fold(0, u16::saturating_add)
    }

    /// More of `growth`.
    pub fn grown(&self, growth: Growth) -> u16 {
        self.gives(|habit, does| match does {
            Habit::Gain(of, n) if of == growth => Some(habit.many(n, u16::MAX)),
            _ => None,
        })
    }

    /// The same, of a stat.
    pub fn raised(&self, stat: Stat) -> u16 {
        self.grown(Growth::Stat(stat))
    }

    /// What a scroll burned into an accessory would do.
    pub fn given(&self) -> impl Iterator<Item = Passive> + '_ {
        self.habits().filter_map(|habit| match habit.def.does {
            Habit::Passive(Passive::Hp(n)) => Some(Passive::Hp(habit.many(n, 50) as u8)),
            Habit::Passive(Passive::Mp(n)) => Some(Passive::Mp(habit.many(n, 50) as u8)),
            Habit::Passive(passive) => Some(passive),
            _ => None,
        })
    }

    /// The element their Attacks are of, by runes.
    pub fn edge(&self) -> Option<Spell> {
        self.habits().find_map(|habit| match habit.def.does {
            Habit::Element(spell) => Some(spell),
            _ => None,
        })
    }

    /// The statuses their Attacks may leave, by runes, each so many times in a
    /// hundred.
    pub fn leaves(&self) -> impl Iterator<Item = (Status, u16)> + '_ {
        self.habits().filter_map(|habit| match habit.def.does {
            Habit::Inflicts(status, n) => Some((status, habit.often(n))),
            _ => None,
        })
    }

    /// How much of their Attacks' damage is back as HP, in a hundred, by runes.
    pub fn drains(&self) -> u16 {
        self.gives(|habit, does| match does {
            Habit::Drains(n) => Some(habit.many(n, 100)),
            _ => None,
        })
    }

    /// How many more of their Attacks in a hundred are critical hits.
    pub fn keen(&self) -> u16 {
        self.gives(|habit, does| match does {
            Habit::Critical(n) => Some(habit.often(n)),
            _ => None,
        })
    }

    /// How many more blows in a hundred they strike back at.
    pub fn counters(&self) -> u16 {
        self.gives(|habit, does| match does {
            Habit::Counter(n) => Some(habit.often(n)),
            _ => None,
        })
    }

    /// How much more MP for each blow they parry.
    pub fn parries(&self) -> u16 {
        self.gives(|habit, does| match does {
            Habit::Parry(n) => Some(habit.many(n, 99)),
            _ => None,
        })
    }

    /// How often `spell` heals them instead, in a hundred.
    pub fn eats(&self, spell: Spell) -> u16 {
        self.gives(|habit, does| match does {
            Habit::Eats(of, n) if of == spell => Some(habit.often(n)),
            _ => None,
        })
    }

    /// How often `status` doesn't stick, in a hundred.
    pub fn proof(&self, status: Status) -> u16 {
        self.gives(|habit, does| match does {
            Habit::Proof(of, n) if of == status => Some(habit.many(n, 100)),
            Habit::Steady(n) => Some(habit.often(n)),
            _ => None,
        })
    }

    /// Whether the wind doesn't move them: something that always keeps them
    /// steady.
    pub fn heavy(&self) -> bool {
        self.habits().any(|habit| {
            matches!(habit.def.does, Habit::Steady(_)) && habit.def.written.ways.has(Ways::ALWAYS)
        })
    }

    /// How many in a hundred more AP they get.
    pub fn practice(&self) -> u16 {
        self.gives(|habit, does| match does {
            Habit::Ap(n) => Some(habit.many(n, 200)),
            _ => None,
        })
    }

    /// How much of their HP they'd get up with again, once, in a hundred.
    pub fn rises(&self) -> Option<u16> {
        self.habits().find_map(|habit| match habit.def.does {
            Habit::Rise(n) => Some(habit.many(n, 100)),
            _ => None,
        })
    }

    /// Whether what they wear does `what`.
    pub fn does(&self, what: Habit) -> bool {
        self.habits().any(|habit| habit.def.does == what)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use defs::Board;

    fn board(rows: &[&str]) -> Board {
        let rows: std::vec::Vec<defs::Row> = rows.iter().map(|r| defs::row(r).unwrap()).collect();
        Board::new(&rows)
    }

    /// Someone with an accessory, and armor if `armor`, with these runes on it.
    fn wearing(rows: &[&str], armor: bool) -> Stats {
        let mut stats = Stats::new(0);
        (stats.scrolls, stats.laid) = ([None; _], [None; _]);
        stats.pieces = [None; 2];
        stats.pieces[usize::from(!armor)] = Some(Laid::at_home(board(rows), 0));
        stats
    }

    /// A habit that casts something has something to cast, and the others nothing
    /// that would be.
    #[test]
    fn there_is_something_to_cast() {
        let fire = defs::read_runes(&board(&["rt ..", "rw ..", "rx .."]), 0).unwrap();
        for habit in HABITS {
            if let Habit::Casts { .. } = habit.does {
                let said = Reading {
                    meaning: habit.written,
                    ..fire
                };
                assert!(cast(&said).is_some(), "{}", habit.name);
            }
        }
    }

    /// More where it belongs: a guard as one's struck in armor.
    #[test]
    fn more_where_it_belongs() {
        // Steel struck fade: of the same colour, no further.
        let ward = ["yw yt", "yt yp", "yx yx", ".. yo"];
        let said = defs::read_runes(&board(&ward), 0).unwrap();
        let does = Worn::of(&said).unwrap().def().does;
        assert!(matches!(does, Habit::Gain(Growth::Stat(Stat::Defense), _)));
        let [armor, other] = [true, false].map(|armor| {
            let stats = wearing(&ward, armor);
            let without = Stats {
                pieces: [None; 2],
                ..stats
            };
            stats.get(Stat::Defense) - without.get(Stat::Defense)
        });
        assert!(armor > other && other > 0, "{armor} {other}");
    }

    /// Fire, always: light round who leads, whoever has it on.
    #[test]
    fn light_in_the_dark() {
        let mut game = crate::fixtures::room();
        assert!(!game.lantern());
        let _ = game
            .party
            .push(wearing(&["rt ..", "rw ..", "rx rd"], false));
        assert!(game.lantern());
    }

    /// With no when they do nothing, on gear that teaches nothing.
    #[test]
    fn a_plain_spell_does_nothing() {
        for rows in [&["rt ..", "rw ..", "rx .."][..], &["rt ro"]] {
            assert_eq!(wearing(rows, false).habits().count(), 0);
        }
    }
}
