//! `party.lisp`: who can be in the party.

use defs::{FilledBy, Input, MESSAGE, Spell};

use crate::read::{Expr, Pos, ascii, form, int, once_each, read, string, symbol};

/// A character who can be in the party.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Character {
    /// Name used in scripts.
    pub id: String,
    pub name: String,
    /// Folder in the characters' assets.
    pub sprite: String,
    pub hp: u16,
    pub max_hp: u16,
    pub mp: u16,
    pub max_mp: u16,
    pub attack: u16,
    pub defense: u16,
    /// Turns come around faster for higher speed.
    pub speed: u16,
    /// Against a foe's, how likely their strikes land: [`LUCK`] if not
    /// given.
    pub luck: u16,
    /// Ids of the items they start with on.
    pub gear: Vec<String>,
    /// Scrolls they start with in their weapon's free slots, by id, and
    /// the AP each has towards its skill.
    pub scrolls: Vec<(String, u16)>,
    /// The id of a food that heals them half as much again.
    pub favorite: Option<String>,
    /// Whether gear for girls fits them, `(girl)`, or for boys, `(boy)`;
    /// neither if not given.
    pub girl: Option<bool>,
    /// What they say, one or another, to a cursed weapon when most at home
    /// in leaf magic.
    pub refuses: Vec<String>,
    /// How at home with each element they are, -50 to 50, in the order of
    /// [`Spell`], then leaf magic (healing): faster to learn, stronger to
    /// cast.
    pub affinity: [i8; 5],
    /// Their limit break, once a script has them learn it.
    pub limit: Option<Limit>,
}

/// A limit break: `(limit "Name" input (hit n) what)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limit {
    pub name: String,
    pub input: Input,
    /// What each part of it that's done right does: so many in a hundred of a
    /// plain attack's damage, or of everyone's most HP and MP.
    pub power: u16,
    pub by: FilledBy,
}

/// Reads the character list; a character's number is its position in it.
///
/// ```text
/// (character hiro "Hiro" "NinjaBlue" (hp 64 100) (mp 10 10) (attack 12) (defense 8) (speed 10) (gear ninjaku))
/// ```
pub fn characters(src: &str) -> Result<Vec<Character>, String> {
    let mut characters: Vec<Character> = Vec::new();
    for expr in read(src)? {
        let (head, args, line) = form(&expr)?;
        let ("character", [id, name, sprite, stats @ ..]) = (head, args) else {
            return Err(format!(
                "line {line}: expected (character id \"Name\" \"Sprite\" (hp now max) (mp now max) (attack n) (defense n) (speed n))"
            ));
        };
        let id = symbol(id)?;
        if characters.iter().any(|c| c.id == id) {
            return Err(format!("line {line}: character {id} defined twice"));
        }
        let mut c = Character {
            id: id.to_owned(),
            name: ascii(string(name)?, name.pos())?.to_owned(),
            sprite: string(sprite)?.to_owned(),
            hp: 0,
            max_hp: 0,
            mp: 0,
            max_mp: 0,
            attack: 0,
            defense: 0,
            speed: 0,
            luck: LUCK,
            gear: Vec::new(),
            scrolls: Vec::new(),
            favorite: None,
            girl: None,
            refuses: Vec::new(),
            affinity: [0; 5],
            limit: None,
        };
        once_each(stats, &[])?;
        let stat = |e: &Expr| int(e, 0..=9999).map(|n| n as u16);
        for expr in stats {
            match form(expr)? {
                ("hp", [now, max], _) => (c.hp, c.max_hp) = (stat(now)?, stat(max)?),
                ("mp", [now, max], _) => (c.mp, c.max_mp) = (stat(now)?, stat(max)?),
                ("attack", [n], _) => c.attack = stat(n)?,
                ("defense", [n], _) => c.defense = stat(n)?,
                ("speed", [n], _) => c.speed = stat(n)?,
                ("luck", [n], _) => c.luck = stat(n)?,
                ("gear", items, _) => {
                    for item in items {
                        c.gear.push(symbol(item)?.to_owned());
                    }
                }
                ("favorite", [item], _) => c.favorite = Some(symbol(item)?.to_owned()),
                ("girl", [], _) => c.girl = Some(true),
                ("boy", [], _) => c.girl = Some(false),
                ("refuses", lines @ [_, ..], _) => {
                    for said in lines {
                        let (said, at) = (string(said)?, said.pos());
                        // "Hana: " before it.
                        let long = c.name.len() + 2 + ascii(said, at)?.len();
                        if long > MESSAGE {
                            return Err(format!(
                                "line {at}: {long} letters with their name, {MESSAGE} at most"
                            ));
                        }
                        c.refuses.push(said.to_owned());
                    }
                }
                ("scrolls", scrolls, _) => {
                    for scroll in scrolls {
                        let (id, [ap], _) = form(scroll)? else {
                            return Err(format!("line {line}: expected (scrolls (item ap) …)"));
                        };
                        c.scrolls.push((id.to_owned(), stat(ap)?));
                    }
                }
                ("affinity", elements, _) => c.affinity = affinity(elements)?,
                ("limit", args, line) => c.limit = Some(limit(args, line)?),
                (other, _, line) => return Err(format!("line {line}: unknown stat {other}")),
            }
        }
        if c.max_hp == 0 || c.hp > c.max_hp || c.mp > c.max_mp {
            return Err(format!(
                "line {line}: {id} needs (hp now max) with now <= max, max > 0"
            ));
        }
        if c.speed == 0 {
            return Err(format!("line {line}: {id} needs (speed n) above 0"));
        }
        characters.push(c);
    }
    if characters.is_empty() {
        return Err("no characters; the first one starts in the party".into());
    }
    Ok(characters)
}

/// Someone's limit break, from what's in `(limit …)`.
fn limit(args: &[Expr], line: Pos) -> Result<Limit, String> {
    let expected = || {
        format!(
            "line {line}: expected (limit \"Name\" mash (hit n) what), or steps, or bells with \
             (heal n); what fills it: hurt, others or magic"
        )
    };
    let [name, input, power, by] = args else {
        return Err(expected());
    };
    let at = name.pos();
    let name = ascii(string(name)?, at)?;
    if name.len() > LIMIT_NAME {
        return Err(format!(
            "line {at}: \"{name}\" is over {LIMIT_NAME} letters"
        ));
    }
    let (input, does) = match symbol(input)? {
        "mash" => (Input::Mash, "hit"),
        "steps" => (Input::Steps, "hit"),
        "bells" => (Input::Bells, "heal"),
        _ => return Err(expected()),
    };
    let (head, [power], _) = form(power)? else {
        return Err(expected());
    };
    let by = match symbol(by)? {
        "hurt" => FilledBy::Hurt,
        "others" => FilledBy::Others,
        "magic" => FilledBy::Magic,
        _ => return Err(expected()),
    };
    if head != does {
        return Err(expected());
    }
    Ok(Limit {
        name: name.to_owned(),
        input,
        power: int(power, 1..=999)? as u16,
        by,
    })
}

/// How at home someone is in each element, by [`Spell`], then in leaf magic,
/// from what's in `(affinity (fire n) (leaf n) …)`: 0 in those not there.
pub(crate) fn affinity(elements: &[Expr]) -> Result<[i8; 5], String> {
    let mut affinity = [0; 5];
    for element in elements {
        let (name, [n], line) = form(element)? else {
            return Err(format!("line {}: expected (fire n)", element.pos()));
        };
        // Leaf magic after the elements, with no opposite.
        let at = match (Spell::named(name), name) {
            (Some(spell), _) => spell as usize,
            (None, "leaf") => 4,
            _ => return Err(format!("line {line}: no element {name}")),
        };
        affinity[at] = int(n, -50..=50)? as i8;
    }
    Ok(affinity)
}

/// The most letters of a limit break's name: what fits on the Status tab.
const LIMIT_NAME: usize = 12;

/// Luck, of characters and monsters, unless given.
pub const LUCK: u16 = 10;
