//! `habits.lisp`: what gear does by itself, where its tiles say when.

use defs::{Boost, Growth, Habit, Meaning, Passive, Spell, Stat, Status, Ways};

use crate::{
    read::{Expr, Pos, ascii, form, int, read, string, symbol},
    skills::written,
};

/// Something gear does by itself, `(habit "Fire Edge" (written fire strike)
/// (element fire) "Strikes have fire in them.")`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worn {
    pub name: String,
    /// What tiles say for it.
    pub written: Meaning,
    pub does: Habit,
    pub about: String,
}

/// What it does, by the names `items.lisp` has for the same.
fn does(what: &Expr) -> Result<Habit, String> {
    let wrong = || {
        format!(
            "line {}: expected what it does: (element fire), (inflicts burn n), (drains n), \
             (critical n), (counter n), (parry n), (hp n), (mp n), (resist fire), (eats fire n), \
             (mirror n), \
             (boost haste), (scan), (steal), (attack n), defense, speed, luck, max-hp or max-mp, \
             (proof burn n), (steady n), (ap n), (casts n) or (casts n free), (first), (rise n) \
             or (light)",
            what.pos()
        )
    };
    let (head, args, _) = form(what)?;
    let percent = |n: &Expr| int(n, 1..=100).map(|n| n as u8);
    let named = |expr: &Expr| symbol(expr).map(str::to_owned);
    let gain = match head {
        "attack" => Some(Growth::Stat(Stat::Attack)),
        "defense" => Some(Growth::Stat(Stat::Defense)),
        "speed" => Some(Growth::Stat(Stat::Speed)),
        "luck" => Some(Growth::Stat(Stat::Luck)),
        "max-hp" => Some(Growth::MaxHp),
        "max-mp" => Some(Growth::MaxMp),
        _ => None,
    };
    Ok(match (head, args) {
        (_, [n]) if let Some(growth) = gain => Habit::Gain(growth, percent(n)?),
        ("element", [spell]) => Habit::Element(Spell::named(&named(spell)?).ok_or_else(wrong)?),
        ("inflicts", [status, n]) => Habit::Inflicts(
            Status::named(&named(status)?).ok_or_else(wrong)?,
            percent(n)?,
        ),
        ("drains", [n]) => Habit::Drains(percent(n)?),
        ("critical", [n]) => Habit::Critical(percent(n)?),
        ("counter", [n]) => Habit::Counter(percent(n)?),
        ("parry", [n]) => Habit::Parry(percent(n)?),
        ("hp", [n]) => Habit::Passive(Passive::Hp(percent(n)?)),
        ("mp", [n]) => Habit::Passive(Passive::Mp(percent(n)?)),
        ("resist", [spell]) => {
            let spell = Spell::named(&named(spell)?).ok_or_else(wrong)?;
            Habit::Passive(Passive::Resist(spell))
        }
        ("eats", [spell, n]) => {
            Habit::Eats(Spell::named(&named(spell)?).ok_or_else(wrong)?, percent(n)?)
        }
        ("mirror", [n]) => Habit::Passive(Passive::Mirror(percent(n)?)),
        ("boost", [boost]) => {
            let boost = Boost::named(&named(boost)?).ok_or_else(wrong)?;
            Habit::Passive(Passive::Boost(boost))
        }
        ("scan", []) => Habit::Passive(Passive::Scan),
        ("steal", []) => Habit::Passive(Passive::Steal),
        ("proof", [status, n]) => Habit::Proof(
            Status::named(&named(status)?).ok_or_else(wrong)?,
            percent(n)?,
        ),
        ("steady", [n]) => Habit::Steady(percent(n)?),
        ("ap", [n]) => Habit::Ap(percent(n)?),
        ("casts", [often, free @ ..]) if free.len() < 2 => {
            if let [free] = free
                && symbol(free)? != "free"
            {
                return Err(wrong());
            }
            Habit::Casts {
                often: percent(often)?,
                free: !free.is_empty(),
            }
        }
        ("first", []) => Habit::First,
        ("rise", [n]) => Habit::Rise(percent(n)?),
        ("light", []) => Habit::Light,
        _ => return Err(wrong()),
    })
}

/// What's in `src`, `habits.lisp`, each written in another way.
pub fn habits(src: &str) -> Result<Vec<Worn>, String> {
    let mut habits: Vec<Worn> = Vec::new();
    for expr in &read(src)? {
        let usage = |line: Pos| {
            format!(
                "line {line}: expected (habit \"Name\" (written root when way…) what \"About.\")"
            )
        };
        let ("habit", [name, said, what, about], line) = form(expr)? else {
            return Err(usage(expr.pos()));
        };
        let ("written", said, at) = form(said)? else {
            return Err(usage(line));
        };
        let written = written(said, at)?;
        if !written.ways.has(Ways::WHEN) {
            return Err(format!(
                "line {at}: a habit says when: strike, struck, once or always"
            ));
        }
        if let Some(other) = habits.iter().find(|habit| habit.written == written) {
            return Err(format!("line {at}: {} is written so", other.name));
        }
        let text = |expr: &Expr| Ok::<_, String>(ascii(string(expr)?, expr.pos())?.to_owned());
        habits.push(Worn {
            name: text(name)?,
            written,
            does: does(what)?,
            about: text(about)?,
        });
    }
    Ok(habits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use defs::Root;

    #[test]
    fn habits_from_lisp() {
        let found = habits(
            "(habit \"Fire Edge\" (written fire strike) (element fire) \"Strikes burn.\")
             (habit \"Fire Back\" (written fire struck) (casts 30) \"Casts it back.\")",
        );
        let found = found.unwrap();
        let written = Meaning {
            root: Root::Fire,
            ways: Ways::STRIKE,
        };
        assert_eq!(found[0].written, written);
        assert_eq!(found[0].does, Habit::Element(Spell::Fire));
        let casts = Habit::Casts {
            often: 30,
            free: false,
        };
        assert_eq!(found[1].does, casts);
        for wrong in [
            "(habit \"Fire\" (written fire) (element fire) \"When?\")",
            "(habit \"Fire\" (written fire strike) (element water) \"What?\")",
            "(habit \"A\" (written ice once) (first) \"\") (habit \"B\" (written ice once) (first) \"\")",
        ] {
            assert!(habits(wrong).is_err(), "{wrong}");
        }
    }
}
