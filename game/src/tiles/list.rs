//! What can be read tile by tile, in a list: the tiles in one piece and the
//! scrolls in the bag, and the skills anyone's learnt. Under it, the one with the
//! cursor.

use super::*;

/// A row of a list.
const ROW: i32 = 12;
/// How many rows it shows.
const VISIBLE: usize = 3;

/// Tiles in one piece or a scroll in the bag, by item; or a skill, and the tiles
/// it's out of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Entry {
    Joined(usize),
    Scroll(usize),
    Skill(usize, Board),
}

impl Entry {
    /// What it's written in.
    pub fn tiles(self) -> Board {
        match self {
            Self::Joined(item) => {
                let mut board = Board::default();
                board.lay(line_of(item).iter().copied(), 0, true);
                board
            }
            Self::Scroll(item) => Board::new(ITEMS[item].tiles),
            Self::Skill(_, tiles) => tiles,
        }
    }

    fn shown(self) -> Shown {
        match self {
            Self::Joined(item) | Self::Scroll(item) => {
                (ITEMS[item].icon, Name::Given(ITEMS[item].name))
            }
            Self::Skill(skill, _) => (
                ITEMS[skills::scroll_of(skill)].icon,
                skills::def(skill).name,
            ),
        }
    }

    /// What it's about, and in a word what its skill takes or gives.
    fn about(self) -> (&'static str, heapless::String<EFFECT>) {
        match self {
            Self::Joined(item) => (ITEMS[item].description, heapless::String::new()),
            Self::Scroll(item) => about(item),
            Self::Skill(skill, _) => about_skill(skill),
        }
    }
}

/// What anyone in `party` has learnt that's written in tiles: by a scroll, then
/// out of their own.
pub(super) fn learnt(party: &[Stats]) -> impl Iterator<Item = Entry> + Clone + '_ {
    let knows = |party: &[Stats], skill| party.iter().any(|stats| stats.times(skill) > 0);
    let by_scroll = (0..SKILLS.len()).filter(move |&skill| knows(party, skill));
    let by_scroll = by_scroll.filter_map(|skill| {
        let teaches = |&item: &usize| skills::taught(item) == Some(skill);
        let scroll = (0..ITEMS.len())
            .filter(teaches)
            .map(|item| ITEMS[item].tiles);
        let tiles = scroll.into_iter().find(|tiles| !tiles.is_empty())?;
        Some(Entry::Skill(skill, Board::new(tiles)))
    });
    // The same learnt by two of them, once.
    let own = party.iter().enumerate().flat_map(move |(m, stats)| {
        let own = stats
            .own()
            .filter_map(|laid| Some((laid.skill()?, laid.tiles)));
        own.filter(move |&(skill, _)| !knows(&party[..m], skill))
    });
    by_scroll.chain(own.map(|(skill, tiles)| Entry::Skill(skill, tiles)))
}

/// Fills `area`, a window, under its title, with `entries`, the cursor on one of
/// them for so many `ticks`; and under them what that's written in, those of its
/// tiles faint that aren't `there`, what it's about, and who of `party` knows it.
/// Each has on its right, and in its colour, what `beside` says.
pub(super) fn draw<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    area: &Rectangle,
    entries: impl Iterator<Item = Entry> + Clone,
    (cursor, ticks): (usize, u32),
    (there, party): (impl Fn(Entry) -> u8, &[Stats]),
    beside: impl Fn(Entry) -> (heapless::String<3>, Rgb565),
) -> Result<(), D::Error> {
    let (left, list) = (area.top_left.x + 5, area.top_left.y + 16);
    let right = area.top_left.x + area.size.width as i32 - 6;
    let first = (cursor + 1).saturating_sub(VISIBLE);
    for (n, entry) in entries.clone().enumerate().skip(first).take(VISIBLE) {
        let y = list + (n - first) as i32 * ROW;
        let (icon, name) = entry.shown();
        let (many, color) = beside(entry);
        skills::crisp(d, icon, Point::new(left + 7, y))?;
        let at = Point::new(left + 21, y + 1);
        ui::text_right(d, &many, Point::new(right - 1, y + 1), color)?;
        let room = right - 1 - at.x - many.len() as i32 * CHAR.width as i32;
        let ticks = if n == cursor { ticks } else { 0 };
        ui::marquee(d, &name, at, room as u32, ticks, color)?;
        if n == cursor {
            ui::cursor(d, Point::new(left + 3, y + 5), false)?;
        }
    }
    let height = (VISIBLE as i32 * ROW) as u32;
    let count = entries.clone().count();
    ui::scrollbar(d, right + 2, list, height, (first, VISIBLE, count))?;
    let under = list + height as i32 + 1;
    divider(d, area, under)?;
    let Some(entry) = entries.clone().nth(cursor) else {
        return ui::text(d, "Nothing yet.", Point::new(left + 7, list + 1), GREY);
    };

    let tiles = entry.tiles();
    let paper = Paper {
        there: there(entry),
        ..Paper::scroll()
    };
    let corner = Point::new(left - 1, under + 2);
    paper.draw(d, corner, (&tiles, rows(&tiles)))?;
    let at = Point::new(left + size(1).width as i32 + 2, under + 4);
    let line = Point::new(0, CHAR.height as i32);
    let room = (right - at.x + 1) as u32;
    let (about, word) = entry.about();
    ui::marquee(d, about, at, room, ticks, WHITE)?;
    ui::marquee(d, &word, at + line, room, ticks, GREY)?;
    // Who's learnt it.
    let knows = |stats: &&Stats| match entry {
        Entry::Joined(_) | Entry::Scroll(_) => false,
        Entry::Skill(skill, _) => stats.times(skill) > 0,
    };
    for (n, stats) in party.iter().filter(knows).enumerate() {
        ui::text(d, stats.name, at + line * (n as i32 + 2), GREY)?;
    }
    Ok(())
}
