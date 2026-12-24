//! `songs.lisp`: songs for the Pan Flute; notes, tunes and codes of buttons.

use crate::{
    items::Boost,
    read::{Expr, Pos, ascii, form, int, read, string, symbol},
};

/// A song for the Pan Flute, from `songs.lisp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Song {
    /// Name used in scripts, e.g. `(teach-song lullaby)`.
    pub id: String,
    pub name: String,
    /// Its notes, by [`NOTES`].
    pub notes: Vec<u8>,
    /// How long each note lasts, in tenths of a second.
    pub beats: Vec<u8>,
    pub about: String,
    /// What it does played in battle, if anything.
    pub battle: Option<SongEffect>,
    /// What it does played on the map, if anything, besides what NPCs
    /// make of it.
    pub map: Option<OnMap>,
}

/// What a song does played on the map: `(map sleep)`, `(map dance)`,
/// `(map clear)` or `(map rain)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnMap {
    /// Monsters nearby fall asleep: no fight unless struck first.
    Sleep,
    /// Monsters nearby dance, seeing nothing, till the map's left.
    Dance,
    /// The day's rain clears.
    Clear,
    /// It rains for the day, where it can.
    Rain,
}

/// What a song does played in battle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SongEffect {
    /// A dish's boost on everyone standing, half as strong.
    Boost(Boost),
    /// The monsters lose their next turn, but not a boss.
    Sleep,
    /// The monsters' turns come half as often for three of them, but not
    /// a boss's.
    Slow,
}

/// The Pan Flute's notes, low to high, by the button that plays each.
pub const NOTES: [&str; 7] = ["down", "left", "right", "up", "a", "x", "y"];

/// The most notes a song has, and the fewest.
pub const SONG_NOTES: std::ops::RangeInclusive<usize> = 3..=13;

/// The flag a song learnt sets, this before its id; and the event an
/// `(on song …)` runs on, this before the song's id, or a tune's notes.
pub const SONG_FLAG: &str = "song:";

/// Ticks each note of a `(hum (notes …))` lasts.
pub(crate) const HUM_TICKS: u16 = 30;

/// The event `(on song (notes …) …)` runs on, a tune of the player's own
/// heard: [`SONG_FLAG`], then a digit each note, see [`NOTES`].
pub fn tune_event(notes: &[u8]) -> String {
    let digits: String = notes.iter().map(|&n| char::from(b'0' + n)).collect();
    format!("{SONG_FLAG}{digits}")
}

/// The most buttons a code has, `(code …)`; must match `MAX_CODE` in the
/// game's `dialogue.rs`.
pub const MAX_CODE: usize = 8;

/// The buttons `list` names, see [`NOTES`].
pub(crate) fn buttons(list: &[Expr], what: &str) -> Result<Vec<u8>, String> {
    (list.iter())
        .map(|button| {
            let name = symbol(button)?;
            let n = NOTES.iter().position(|&n| n == name);
            n.map(|n| n as u8).ok_or_else(|| {
                let at = button.pos();
                format!("line {at}: no {what} {name} ({})", NOTES.join(", "))
            })
        })
        .collect()
}

/// A code's buttons, 1 to [`MAX_CODE`] of them.
pub(crate) fn code(list: &[Expr], at: Pos) -> Result<Vec<u8>, String> {
    let code = buttons(list, "button")?;
    match (1..=MAX_CODE).contains(&code.len()) {
        true => Ok(code),
        false => Err(format!("line {at}: a code has 1 to {MAX_CODE} buttons")),
    }
}

/// The notes `list` names, each a button, see [`NOTES`]: from 3 to 13 of
/// them, as a song's.
pub(crate) fn notes(list: &[Expr], at: Pos) -> Result<Vec<u8>, String> {
    let notes = buttons(list, "note")?;
    if !SONG_NOTES.contains(&notes.len()) {
        return Err(format!(
            "line {at}: a song has {} to {} notes",
            SONG_NOTES.start(),
            SONG_NOTES.end()
        ));
    }
    Ok(notes)
}

/// The songs in `src`: `(song id "Name" (notes …) (beats …) "About
/// it.")`, each note a button, see [`NOTES`], and how long it lasts, in
/// tenths of a second; then, if it does something on the map, `(map …)`,
/// see [`OnMap`], and in battle, `(battle sleep)`, `(battle slow)` or a
/// boost, see [`SongEffect`]. No song may end the way a shorter one goes,
/// or it would never be played.
pub fn songs(src: &str) -> Result<Vec<Song>, String> {
    let mut songs: Vec<Song> = Vec::new();
    for expr in read(src)? {
        let (head, args, line) = form(&expr)?;
        let usage = || {
            format!(
                "line {line}: expected (song id \"Name\" (notes …) (beats …) \"About it.\" \
                 [(map sleep|dance|clear)] [(battle sleep|slow|haste|guard|power|regen|focus)])"
            )
        };
        let ("song", [id, name, notes, beats, about, extra @ ..]) = (head, args) else {
            return Err(usage());
        };
        let (mut map, mut battle) = (None, None);
        for expr in extra {
            match form(expr)? {
                ("map", [effect], _) if map.is_none() => {
                    map = Some(match symbol(effect)? {
                        "sleep" => OnMap::Sleep,
                        "dance" => OnMap::Dance,
                        "clear" => OnMap::Clear,
                        "rain" => OnMap::Rain,
                        _ => return Err(usage()),
                    });
                }
                ("battle", [effect], _) if battle.is_none() => {
                    battle = Some(match symbol(effect)? {
                        "sleep" => SongEffect::Sleep,
                        "slow" => SongEffect::Slow,
                        name => SongEffect::Boost(Boost::named(name).ok_or_else(usage)?),
                    });
                }
                _ => return Err(usage()),
            }
        }
        let id = symbol(id)?;
        if songs.iter().any(|song| song.id == id) {
            return Err(format!("line {line}: song {id} defined twice"));
        }
        let ("notes", notes, at) = form(notes)? else {
            return Err(format!("line {line}: expected (notes …)"));
        };
        let notes = self::notes(notes, at)?;
        if let Some(other) =
            (songs.iter()).find(|o| o.notes.ends_with(&notes) || notes.ends_with(&o.notes))
        {
            return Err(format!("line {line}: {id} ends as {} goes", other.id));
        }
        let ("beats", beats, at) = form(beats)? else {
            return Err(format!("line {line}: expected (beats …)"));
        };
        let beats = (beats.iter())
            .map(|b| int(b, 1..=20).map(|b| b as u8))
            .collect::<Result<Vec<u8>, String>>()?;
        if beats.len() != notes.len() {
            return Err(format!(
                "line {at}: a beat for each of the {} notes",
                notes.len()
            ));
        }
        songs.push(Song {
            id: id.to_owned(),
            name: ascii(string(name)?, line)?.to_owned(),
            notes,
            beats,
            about: ascii(string(about)?, line)?.to_owned(),
            battle,
            map,
        });
    }
    Ok(songs)
}
