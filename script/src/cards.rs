//! `cards.lisp`: the cards, in rows; and `(each-row …)`, scripts written out
//! for each row.

use crate::read::{Expr, ascii, form, int, read, string, symbol};

/// A card for the card game, from `cards.lisp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    /// Name used in scripts, e.g. `(give slime-card)`.
    pub id: String,
    /// Name shown in the game.
    pub name: String,
    /// A character's or monster's sprite folder, for its picture; or an
    /// icon in Items, a file.
    pub sprite: String,
    /// 1 to 9: who wins when two cards point at each other.
    pub strength: u8,
    /// Which ways it points, a bit each, clockwise from up: see `ARROWS`.
    pub arrows: u8,
    pub about: String,
    /// One of a kind: opponents don't play it once the player has one.
    pub unique: bool,
    /// The two items it's redeemed for (Card★), by id.
    pub becomes: [String; 2],
    /// What Call brings with it, if it can, or Call★ with a unique one:
    /// the monster, then those who come along, in the others' places.
    pub calls: Vec<String>,
    /// Or what it does once, called: one of these at random, items' ids or
    /// skills', a skill so much in a hundred as strong.
    pub does: Vec<(String, Option<u16>)>,
    /// The row of the Cards it's in, by id, and what the snake gives for
    /// all of that, in Scales.
    pub row: String,
    pub scales: u8,
}

/// Cards in a row of `cards.lisp`, and side by side in the Cards.
pub const CARD_ROW: usize = 5;

/// Arrow names, clockwise from up, the bit of each its place.
pub const ARROWS: [&str; 8] = ["n", "ne", "e", "se", "s", "sw", "w", "nw"];

/// Parses `cards.lisp`: `(row id (scales n) (card …) …)`s of [`CARD_ROW`]
/// cards each, the last maybe fewer.
pub fn cards(src: &str) -> Result<Vec<Card>, String> {
    let mut cards: Vec<Card> = Vec::new();
    let rows = read(src)?;
    for (i, row) in rows.iter().enumerate() {
        let (head, args, line) = form(row)?;
        let usage = || format!("line {line}: expected (row id (scales n) (card …) …)");
        let ("row", [id, scales, row @ ..]) = (head, args) else {
            return Err(usage());
        };
        let ("scales", [n], _) = form(scales)? else {
            return Err(usage());
        };
        let (id, scales) = (symbol(id)?, int(n, 1..=99)? as u8);
        if cards.iter().any(|card| card.row == id) {
            return Err(format!("line {line}: row {id} twice"));
        }
        let last = i + 1 == rows.len();
        if row.len() != CARD_ROW && !(last && (1..CARD_ROW).contains(&row.len())) {
            return Err(format!(
                "line {line}: row {id} has {} cards, not {CARD_ROW}; only the last may have fewer",
                row.len()
            ));
        }
        for expr in row {
            let card = card(expr, id, scales)?;
            if cards.iter().any(|other| other.id == card.id) {
                return Err(format!(
                    "line {}: card {} defined twice",
                    expr.pos(),
                    card.id
                ));
            }
            cards.push(card);
        }
    }
    Ok(cards)
}

/// `forms` with each `(each-row …)` in them written out, once for each row
/// of `cards`: in it `{row}` in a name is the row's id, `{cards}` its
/// cards, one after another, and `{scales}` what the snake gives for it,
/// in text too.
pub(crate) fn each_row(forms: &[Expr], cards: &[Card]) -> Result<Vec<Expr>, String> {
    let mut out = Vec::new();
    for expr in forms {
        match expr {
            Expr::List(..) if let Ok(("each-row", body, line)) = form(expr) => {
                // Not quietly nothing: a test of it would pass.
                if cards.is_empty() {
                    return Err(format!("line {line}: (each-row …) without cards"));
                }
                for row in cards.chunk_by(|a, b| a.row == b.row) {
                    out.extend(each_row(&in_row(body, row), cards)?);
                }
            }
            Expr::List(list, at) => out.push(Expr::List(each_row(list, cards)?, *at)),
            other => out.push(other.clone()),
        }
    }
    Ok(out)
}

/// `forms` of an `(each-row …)` for the `row` of these cards.
fn in_row(forms: &[Expr], row: &[Card]) -> Vec<Expr> {
    let scales = row[0].scales;
    let mut out = Vec::new();
    for expr in forms {
        match expr {
            Expr::Symbol(word, at) if word == "{cards}" => {
                out.extend(row.iter().map(|card| Expr::Symbol(card.id.clone(), *at)));
            }
            Expr::Symbol(word, at) if word == "{scales}" => {
                out.push(Expr::Int(scales.into(), *at));
            }
            Expr::Symbol(word, at) => {
                out.push(Expr::Symbol(word.replace("{row}", &row[0].row), *at));
            }
            Expr::Str(text, at) => {
                out.push(Expr::Str(
                    text.replace("{scales}", &scales.to_string()),
                    *at,
                ));
            }
            Expr::List(list, at) => out.push(Expr::List(in_row(list, row), *at)),
            Expr::Int(..) => out.push(expr.clone()),
        }
    }
    out
}

/// One `(card id "Name" "Sprite" (strength n) (arrows dir …) "About it."
/// (becomes item item) [(calls monster …)])` of the `row`
/// worth `scales`.
pub(crate) fn card(expr: &Expr, row: &str, scales: u8) -> Result<Card, String> {
    let (head, args, line) = form(expr)?;
    let usage = || {
        format!(
            "line {line}: expected (card id \"Name\" \"Sprite\" (strength 1-15) \
                 (arrows n ne e se s sw w nw) \"About it.\" (becomes item item)), maybe unique \
                 after it, or (calls monster …) or (does skill-or-item …); or (strength 0) (arrows) for a blocker"
        )
    };
    let ("card", [id, name, sprite, strength, arrows, about, rest @ ..]) = (head, args) else {
        return Err(usage());
    };
    let (mut unique, mut becomes, mut calls) = (false, None, Vec::new());
    let mut does = Vec::new();
    for expr in rest {
        match expr {
            Expr::Symbol(word, _) if word == "unique" && !unique => unique = true,
            _ => match form(expr) {
                Ok(("becomes", [a, b], _)) if becomes.is_none() => {
                    becomes = Some([symbol(a)?.to_owned(), symbol(b)?.to_owned()]);
                }
                Ok(("does", what, _))
                    if does.is_empty() && calls.is_empty() && !what.is_empty() =>
                {
                    for one in what {
                        does.push(match form(one) {
                            Ok((skill, [n], _)) => {
                                (skill.to_owned(), Some(int(n, 1..=999)? as u16))
                            }
                            _ => (symbol(one)?.to_owned(), None),
                        });
                    }
                }
                // Two more at most: a party's three.
                Ok(("calls", who @ [_, along @ ..], _))
                    if calls.is_empty() && does.is_empty() && along.len() < 3 =>
                {
                    for monster in who {
                        calls.push(symbol(monster)?.to_owned());
                    }
                }
                _ => return Err(usage()),
            },
        }
    }
    let Some(becomes) = becomes else {
        return Err(usage());
    };
    let id = symbol(id)?;
    let ("strength", [n], _) = form(strength)? else {
        return Err(usage());
    };
    let ("arrows", dirs, _) = form(arrows)? else {
        return Err(usage());
    };
    let mut bits = 0u8;
    for dir in dirs {
        let name = symbol(dir)?;
        let Some(bit) = ARROWS.iter().position(|&a| a == name) else {
            return Err(format!(
                "line {}: {name} isn't an arrow: {}",
                dir.pos(),
                ARROWS.join(" ")
            ));
        };
        if bits & 1 << bit > 0 {
            return Err(format!("line {}: the arrow {name} twice", dir.pos()));
        }
        bits |= 1 << bit;
    }
    // Strength 0 and no arrows: a blocker, nothing else.
    let strength = int(n, 0..=15)? as u8;
    if (bits == 0) != (strength == 0) {
        return Err(format!(
            "line {line}: card {id} needs an arrow, or strength 0 and none"
        ));
    }
    Ok(Card {
        id: id.to_owned(),
        name: ascii(string(name)?, name.pos())?.to_owned(),
        sprite: string(sprite)?.to_owned(),
        strength,
        arrows: bits,
        about: ascii(string(about)?, about.pos())?.to_owned(),
        unique,
        becomes,
        calls,
        does,
        row: row.to_owned(),
        scales,
    })
}
