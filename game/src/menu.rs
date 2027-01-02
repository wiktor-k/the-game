//! The menu with the items and the status screen, and the shop with Buy,
//! Sell and the same status screen. It pauses the game, like in Chrono
//! Trigger: X opens the menu (a script opens a shop), left and right switch
//! tabs, B or X closes it. Gold sits on top of the item lists. In a shop, A
//! buys or sells one of the item with the cursor. A on an item opens a
//! window over it listing the party: A again uses the item on (or puts the
//! gear on) the character with the cursor, B goes back. Up and down page through the party on the status screen; A there
//! moves to their gear, where A opens a list of what fits that slot from
//! the bag, with Remove on top: A puts the piece on (or takes it off), B
//! goes back. The Journal tab is `journal.rs`'s. Where there are no
//! monsters, a Save tab lists the save slots.

mod casting;
mod draw;
mod equip;
mod forge;
mod shop;
#[cfg(test)]
mod tests;

use casting::*;
pub use casting::{Need, casts};
pub(crate) use draw::draw_listed;
use equip::*;
use forge::Smithing;

use core::{cell::Cell, fmt::Write};

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    Buttons,
    actor::Actor,
    assets::{
        CARD_CASE, CARD_COUNT, CARDS, CHARACTERS, COOKBOOK, FIRST_RUNE, FISHING_LOG, GOLD,
        ITEM_COUNT, ITEMS, PAN_FLUTE, RUNES, SCALE, SKILL_COUNT, Sfx, Sheet,
    },
    cards::{self, Card, Collection},
    case::Case,
    dialogue,
    fishing::log,
    items::{
        self, Dish, Effect, Gain, Lack, MAX_PARTY, Message, Recipe, SLOTS, Slot, Stat, Stats,
        boost_icon,
    },
    journal,
    npc::{Dishes, Shop},
    runes::{Bag, Boards},
    save::{self, Save, SlotAction, Slots},
    scaled::Dim,
    skills::{self, Kind, Progress, YELLOW},
    ui::{self, After, CHAR, GREY, WHITE},
    unseen::Unseen,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Items,
    Buy,
    Sell,
    Status,
    Journal,
    /// Gear and the scrolls in it.
    Equip,
    Skills,
    /// Casting a spell a script asks for.
    Cast,
    /// Picking an item a script asks for.
    Use,
    Save,
}

impl Tab {
    fn name(self) -> &'static str {
        match self {
            Tab::Items => "Items",
            Tab::Buy => "Buy",
            Tab::Sell => "Sell",
            Tab::Status => "Status",
            Tab::Journal => "Journal",
            Tab::Equip => "Equip",
            Tab::Skills => "Skills",
            Tab::Cast => "Cast what?",
            Tab::Use => "Use what?",
            Tab::Save => "Save",
        }
    }
}

const MENU_TABS: [Tab; 5] = [
    Tab::Items,
    Tab::Equip,
    Tab::Skills,
    Tab::Status,
    Tab::Journal,
];
const SAVE_TABS: [Tab; 6] = [
    Tab::Items,
    Tab::Equip,
    Tab::Skills,
    Tab::Status,
    Tab::Journal,
    Tab::Save,
];
const SHOP_TABS: [Tab; 4] = [Tab::Buy, Tab::Sell, Tab::Equip, Tab::Status];
/// The snake's and the forge: they don't buy.
const SCALE_TABS: [Tab; 3] = [Tab::Buy, Tab::Equip, Tab::Status];
/// The cookbook: only what's in it, its title in place of "Buy".
const BOOK_TABS: [Tab; 1] = [Tab::Buy];
const USE_TABS: [Tab; 1] = [Tab::Use];
/// Casting, or a scroll for it: without anyone knowing a spell, only
/// the Items, "Use what?".
const CAST_TABS: [Tab; 2] = [Tab::Cast, Tab::Use];

/// Height of an item row in pixels.
pub(crate) const ROW: i32 = 12;
/// The most an item icon takes, wide or high.
pub(crate) const ICON: u32 = 12;
/// Room for the line with what taking off a piece of gear does.
const EXTRA: i32 = 11;
/// How long a message like "+30 HP" stays, in ticks, or longer if it has
/// to scroll in this many pixels, the narrowest it's shown in.
const MESSAGE_TICKS: u16 = 90;
const MESSAGE_ROOM: u32 = 84;

/// How far down something longer than its window is scrolled: its first line
/// shown, and the furthest down it goes, as last drawn.
#[derive(Default)]
pub(crate) struct Scrolled {
    first: usize,
    most: Cell<usize>,
}

impl Scrolled {
    /// Up and down, a line at a time; the sound of it.
    pub fn update(&mut self, pressed: Buttons) -> Option<Sfx> {
        let before = self.first;
        self.first = match () {
            _ if pressed.down => (before + 1).min(self.most.get()),
            _ if pressed.up => before.saturating_sub(1),
            _ => before,
        };
        (self.first != before).then_some(Sfx::Cursor)
    }
}

/// What a yes-or-no question is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asking {
    /// Changing the scroll in a slot, losing what it taught so far.
    Reset,
    /// Changing the piece in a slot, losing what its scrolls taught, or
    /// a charm's purified, so far.
    Gear(Slot),
    /// Taking the scroll whose details are up apart, into its runes.
    Apart,
    /// Forgetting this skill, its details up.
    Forget(usize),
}

/// What the party window is choosing someone for.
#[derive(Clone, Copy)]
enum Using {
    /// An item, and how many there are.
    Item(usize, u8),
    /// Healing with a skill, so much, the healer having so much MP.
    Heal { skill: usize, power: u16, mp: u16 },
}

/// What the menu wants after handling input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Play(Sfx),
    /// Close the menu.
    Close,
    /// Have this weapon forged, with this card.
    Forge(usize, Card),
    /// Close the item picker, with the item picked if one was.
    Picked(Option<usize>),
    /// Close the cast picker: party member `.0` casts spell `.1`.
    Cast(usize, usize),
    /// The same from the Skills tab, at what's ahead, see [`Ahead`].
    CastAhead(usize, usize),
    /// Use up a smoke bomb, this item, to get out of the dungeon.
    Escape(usize),
    /// Play the Pan Flute.
    Flute,
    /// Open the cookbook over the bag, to read.
    Read,
    /// Close the menu, and choose who walks along.
    Party,
    /// Close the menu, and run this item's script, see [`Effect::Script`].
    Use(usize),
    /// Party member `.0` redeems cards with Card★, skill `.1`.
    Redeem(usize, usize),
    /// Save in a slot, or empty it.
    Save(usize),
    Delete(usize),
}

/// What can be cast from the Skills tab right here, as from Y.
#[derive(Default)]
pub struct Ahead {
    /// The skills there's a use for.
    pub skills: heapless::Vec<u16, SKILL_COUNT>,
    /// What casting them needs.
    pub need: Need,
    /// Whoever or whatever it'd be cast at, to show, and their name.
    pub who: Option<(Actor, &'static str)>,
}

pub struct Menu {
    /// A shop's wares, or `None` for the menu.
    wares: Option<Shop>,
    /// How many of each card there are, for a forge.
    cards: [u8; CARD_COUNT],
    /// Choosing the card that goes into the weapon at the cursor, there.
    smithing: Option<Smithing>,
    /// The items a script asks the player to pick from, see [`Menu::pick`],
    /// and what it asks instead of "Use what?".
    wanted: Option<&'static [u16]>,
    /// Usable too, at the top: the Pan Flute where it'd do something.
    pub(crate) also: Option<usize>,
    /// What the Skills tab can cast here.
    pub(crate) ahead: Ahead,
    /// Wanted items that only go with another, see [`Menu::pick`].
    pairs: &'static [(u16, u16)],
    /// The spells a script asks for, see [`Menu::cast`], and what casting
    /// one needs.
    spells: Option<heapless::Vec<u16, SKILL_COUNT>>,
    need: Need,
    /// Skills to strike first with at a monster sneaked up on, see
    /// [`Menu::sneak`]: why Card won't do on it, if it won't.
    sneak: Option<Option<&'static str>>,
    title: Option<&'static str>,
    tab: Tab,
    /// Position in the tab's list, see [`Menu::row`].
    cursor: usize,
    /// While choosing who gets the selected item: index into the party.
    target: Option<usize>,
    /// In a dungeon, where a smoke bomb gets the party out.
    pub escape: bool,
    /// Party member on the status screen.
    member: usize,
    /// While choosing gear in the Equip tab: its slot in [`SLOTS`].
    slot: Option<usize>,
    /// While choosing what to wear in that slot: 0 for Remove, then the
    /// pieces in the bag that fit, see [`fitting`].
    pick: Option<usize>,
    message: Message,
    message_ticks: u16,
    /// How long the same item has been under the cursor, for lines that
    /// scroll.
    shown_ticks: u32,
    /// Y on an item, in the bag or a shop: a window with all about it, over
    /// the list, following the cursor.
    details: bool,
    /// How far down a skill's details are scrolled.
    scrolled: Scrolled,
    /// The save slots, where saving is allowed.
    slots: Option<Slots>,
    /// The Cards, open over the menu.
    pub(crate) case: Option<Case>,
    /// The Journal tab.
    pub journal: journal::Page,
    /// The Fishing Log, as the menu opened, up or not.
    pub log: log::Page,
    /// The Runes, up or not; whether they have it, as of the last tick; and
    /// the boards of the weapon of whoever's shown, open over the Equip tab.
    runes: Bag,
    has_runes: bool,
    boards: Option<Boards>,
    /// Whether anyone's along who isn't walking: who does can be chosen.
    pub others: bool,
    /// What's marked as new, see [`Menu::looking`].
    pub unseen: Unseen,
    /// Whether the player's at the Items, not only going by: the cursor
    /// moved there or something was pressed, or they opened on what came.
    pub browsed: bool,
    /// The game's dice, for what's said at random.
    pub dice: u32,
    /// In a shop: how many to buy or sell, while asking.
    amount: Option<u8>,
    /// Asking something, and whether the answer is yes so far.
    confirm: Option<(Asking, bool)>,
    /// In the Skills tab, the row with the cursor.
    skill_row: Option<usize>,
    /// In the Equip tab, the row with the cursor, see [`equip_rows`], and
    /// the first shown, as last drawn.
    equip_row: Option<usize>,
    equip_first: Cell<usize>,
    /// What the details in the Skills and Equip tabs show.
    about: About,
    /// While choosing a scroll for that slot: 0 for Remove, then the
    /// scrolls in the bag, see [`scrolls`].
    scroll_pick: Option<usize>,
}

impl Menu {
    /// The menu; `slots` add the Save tab.
    pub fn new(slots: Option<Slots>) -> Self {
        Self {
            slots,
            wares: None,
            cards: [0; CARD_COUNT],
            smithing: None,
            wanted: None,
            also: None,
            ahead: Ahead::default(),
            pairs: &[],
            spells: None,
            need: Need::Mp,
            sneak: None,
            title: None,
            tab: Tab::Items,
            cursor: 0,
            target: None,
            escape: false,
            member: 0,
            slot: None,
            pick: None,
            message: Message::new(),
            message_ticks: 0,
            shown_ticks: 0,
            details: false,
            scrolled: Scrolled::default(),
            case: None,
            journal: journal::Page::default(),
            log: log::Page::default(),
            runes: Bag::default(),
            has_runes: false,
            boards: None,
            others: false,
            unseen: Unseen::default(),
            browsed: false,
            dice: 0,
            amount: None,
            confirm: None,
            skill_row: None,
            equip_row: None,
            equip_first: Cell::new(0),
            about: About::Spell(0),
            scroll_pick: None,
        }
    }

    /// A shop selling `wares`, for gold or for Scales: the purse the menu
    /// gets is in that money.
    pub fn shop(wares: Shop) -> Self {
        Self {
            wares: Some(wares),
            tab: Tab::Buy,
            ..Self::new(None)
        }
    }

    /// A forge: one of these weapons, at these prices, and a card for it is
    /// [`Action::Forge`]. There are so many of each of the `cards`.
    pub fn forge(wares: &'static [(u16, u16)], cards: [u8; CARD_COUNT]) -> Self {
        Self {
            title: Some("Forge"),
            cards,
            ..Self::shop(Shop::Forge(wares))
        }
    }

    /// The cookbook, with these dishes: to cook them if there's a `fire`,
    /// else to read.
    pub fn book(dishes: Dishes, fire: bool) -> Self {
        Self {
            title: Some("Cookbook"),
            ..Self::shop(Shop::Book(dishes, fire))
        }
    }

    #[cfg(test)]
    pub(crate) fn is_book(&self) -> bool {
        matches!(self.wares, Some(Shop::Book(..)))
    }

    /// Whether it's the cookbook, opened from the bag.
    pub fn reading(&self) -> bool {
        matches!(self.wares, Some(Shop::Book(_, false)))
    }

    /// Picking one of `wanted`, like a key for a locked door: they come
    /// first in the bag's list, and everything else is greyed out, like
    /// one of `pairs` without the other.
    pub fn pick(
        wanted: &'static [u16],
        title: Option<&'static str>,
        pairs: &'static [(u16, u16)],
    ) -> Self {
        Self {
            wanted: Some(wanted),
            pairs,
            title,
            tab: Tab::Use,
            ..Self::new(None)
        }
    }

    /// The tabs: Skills only once there's someone for it, see [`skilled`].
    /// Casting one of `spells`, or using one of `scrolls` for one: on the
    /// first spell that can be cast, else on the scrolls.
    pub fn cast(spells: &[u16], scrolls: &'static [u16], party: &[Stats], need: Need) -> Self {
        // On the first that can be cast, if any.
        let first = casts(party, false)
            .iter()
            .position(|&(m, skill)| can_cast(spells, &party[m], skill, need));
        Self {
            spells: heapless::Vec::from_slice(spells).ok(),
            need,
            tab: if first.is_some() { Tab::Cast } else { Tab::Use },
            cursor: first.unwrap_or(0),
            ..Self::pick(scrolls, None, &[])
        }
    }

    /// The skills to strike first with at a monster sneaked up on, as
    /// casting is chosen: everyone's learnt ones that go at a monster,
    /// grey without the MP; Card grey too, saying `no_card` if it won't
    /// do on it.
    pub fn sneak(no_card: Option<&'static str>) -> Self {
        Self {
            spells: Some(heapless::Vec::new()),
            sneak: Some(no_card),
            tab: Tab::Cast,
            ..Self::pick(&[], None, &[])
        }
    }

    /// What it says at the bottom now.
    #[cfg(test)]
    pub fn message(&self) -> &str {
        &self.message
    }

    fn tabs(&self, party: &[Stats]) -> heapless::Vec<Tab, { SAVE_TABS.len() }> {
        if self.sneak.is_some() {
            return [Tab::Cast].into_iter().collect();
        }
        if self.spells.is_some() {
            let known = !casts(party, false).is_empty();
            return CAST_TABS
                .into_iter()
                .filter(|&t| t != Tab::Cast || known)
                .collect();
        }
        let tabs: &[Tab] = if self.wanted.is_some() {
            &USE_TABS
        } else if let Some(Shop::Scales(..) | Shop::Forge(_)) = self.wares {
            &SCALE_TABS
        } else if let Some(Shop::Book(..)) = self.wares {
            &BOOK_TABS
        } else if self.wares.is_some() {
            &SHOP_TABS
        } else if self.slots.is_some() {
            &SAVE_TABS
        } else {
            &MENU_TABS
        };
        let skills = skilled(party).next().is_some();
        tabs.iter()
            .copied()
            .filter(|&tab| tab != Tab::Skills || skills)
            .collect()
    }

    /// The wanted items the player has, see [`Menu::pick`].
    pub(crate) fn usable(&self, inventory: &[u8]) -> usize {
        self.usable_items(inventory).count()
    }

    /// Those, `also` first.
    fn usable_items<'a>(&'a self, inventory: &'a [u8]) -> impl Iterator<Item = usize> + Clone + 'a {
        let wanted = self
            .wanted
            .unwrap_or_default()
            .iter()
            .map(|&w| usize::from(w));
        let also = self.also.filter(|&item| inventory[item] > 0);
        (also.into_iter())
            .chain(wanted.filter(move |&item| Some(item) != also && self.fits(item, inventory)))
    }

    /// Whether wanted `item` can be picked: it's in the bag, and so is
    /// something to go with it if it comes in pairs.
    fn fits(&self, item: usize, inventory: &[u8]) -> bool {
        let has = |item: u16| inventory[usize::from(item)] > 0;
        let mut with = self.pairs.iter().filter_map(|&(a, b)| match item {
            _ if usize::from(a) == item => Some(b),
            _ if usize::from(b) == item => Some(a),
            _ => None,
        });
        let alone = with.clone().next().is_none();
        inventory[item] > 0 && (alone || with.any(has))
    }

    /// Item `n` of the current tab's list: what the player has, the shop's
    /// wares, or what the shop would buy.
    fn row(&self, inventory: &[u8], n: usize) -> Option<usize> {
        match self.tab {
            Tab::Items => owned(inventory).nth(n),
            Tab::Buy => self.wares.as_ref()?.row(n),
            Tab::Sell => sellable(inventory).nth(n),
            Tab::Status | Tab::Journal | Tab::Equip | Tab::Skills | Tab::Cast | Tab::Save => None,
            Tab::Use => {
                let usable = self.usable_items(inventory);
                let rest = owned(inventory).filter(move |&i| !usable.clone().any(|u| u == i));
                self.usable_items(inventory).chain(rest).nth(n)
            }
        }
    }

    fn rows(&self, inventory: &[u8]) -> usize {
        match self.tab {
            Tab::Items => owned(inventory).count(),
            Tab::Buy => self.wares.as_ref().map_or(0, Shop::rows),
            Tab::Sell => sellable(inventory).count(),
            Tab::Status | Tab::Journal | Tab::Equip | Tab::Skills | Tab::Cast | Tab::Save => 0,
            Tab::Use => owned(inventory).count(),
        }
    }

    /// Opens on the Journal tab, on this entry of `ERRANDS`.
    pub fn show_errand(&mut self, n: u8) {
        self.tab = Tab::Journal;
        self.journal.show(n);
    }

    /// The cursor on `spell`, if someone can cast it here, see
    /// [`Menu::cast`].
    pub fn point_at_spell(&mut self, spell: usize, party: &[Stats]) {
        let one = |&(m, s): &(usize, usize)| s == spell && self.castable(&party[m], s);
        if let Some(at) = casts(party, false).iter().position(one) {
            (self.tab, self.cursor) = (Tab::Cast, at);
        }
    }

    /// The bag's cursor on `item`, if it's still in the bag: in the list
    /// to pick from, if one's up.
    pub fn point_at(&mut self, item: usize, inventory: &[u8]) {
        let was = self.tab;
        if !matches!(was, Tab::Use | Tab::Buy) {
            self.tab = Tab::Items;
        }
        match (0..self.rows(inventory)).position(|n| self.row(inventory, n) == Some(item)) {
            Some(at) => self.cursor = at,
            None => self.tab = was,
        }
    }

    #[cfg(test)]
    pub(crate) fn cursor(&self) -> usize {
        self.cursor
    }

    /// Shows `text` for a moment, like "+30 HP".
    fn say(&mut self, text: core::fmt::Arguments) {
        self.message.clear();
        let _ = self.message.write_fmt(text);
        self.message_ticks = self.message_lasts();
    }

    /// How long the message stays, to be read all.
    fn message_lasts(&self) -> u16 {
        let len = self.message.len() as u32 * CHAR.width;
        match len > MESSAGE_ROOM {
            true => ui::marquee_ticks(len, MESSAGE_ROOM) as u16,
            false => MESSAGE_TICKS,
        }
    }

    /// Whether the Cards are open on the copies of a kind, or a forge is.
    pub fn browsing_cards(&self) -> bool {
        self.case.as_ref().is_some_and(Case::browsing) || self.smithing.is_some()
    }

    /// Whether the Items are open, the Cards among them.
    pub fn in_items(&self) -> bool {
        self.tab == Tab::Items
    }

    /// What has the cursor of what may be new: a card in the Cards, or an
    /// item in the bag.
    pub fn looking(&self, inventory: &[u8]) -> Option<Gain> {
        match &self.case {
            Some(case) => Some(Gain::Card(case.card())),
            None if self.in_items() => self.row(inventory, self.cursor).map(Gain::Item),
            None => None,
        }
    }

    /// A tick of the Cards, if they're open: B closes them, unless a kind
    /// is being browsed; the player's `cards`. None if they're not open.
    pub fn case_update(&mut self, pressed: Buttons, cards: &Collection) -> Option<Action> {
        let case = self.case.as_mut()?;
        if pressed.b && !case.browsing() {
            self.case = None;
            return Some(Action::Play(Sfx::Close));
        }
        Some(
            case.update(pressed, cards)
                .map_or(Action::None, Action::Play),
        )
    }

    /// Handles a tick with the buttons newly `pressed`.
    pub fn update(
        &mut self,
        pressed: Buttons,
        inventory: &mut [u8],
        party: &mut [Stats],
        gold: &mut u32,
        saves: &[Option<Save>; save::SLOTS],
    ) -> Action {
        // Marquees start over on another line, in pickers too.
        let shown = (
            self.tab,
            self.row(inventory, self.cursor),
            self.pick,
            self.scroll_pick,
        );
        let action = self.step(pressed, inventory, party, gold, saves);
        let now = (
            self.tab,
            self.row(inventory, self.cursor),
            self.pick,
            self.scroll_pick,
        );
        self.shown_ticks = if now == shown {
            self.shown_ticks.wrapping_add(1)
        } else {
            0
        };
        action
    }

    fn step(
        &mut self,
        pressed: Buttons,
        inventory: &mut [u8],
        party: &mut [Stats],
        gold: &mut u32,
        saves: &[Option<Save>; save::SLOTS],
    ) -> Action {
        self.message_ticks = self.message_ticks.saturating_sub(1);
        self.has_runes = inventory[RUNES] > 0;
        // Casting or a scroll: left and right between them.
        let tabs = self.tabs(party);
        if self.spells.is_some() && (pressed.left || pressed.right) && tabs.len() > 1 {
            self.tab = if self.tab == Tab::Cast {
                Tab::Use
            } else {
                Tab::Cast
            };
            self.cursor = 0;
            return Action::Play(Sfx::Cursor);
        }
        if self.tab == Tab::Cast {
            return self.choose_cast(pressed, party);
        }
        if self.tab == Tab::Use {
            return self.choose_use(pressed, inventory);
        }
        // The slots, unless switching tabs or closing.
        if self.tab == Tab::Save
            && let Some(slots) = &mut self.slots
            && (slots.asking() || !(pressed.left || pressed.right || pressed.b || pressed.x))
        {
            return match slots.update(pressed, saves) {
                SlotAction::Play(sfx) => Action::Play(sfx),
                SlotAction::Save(slot) => Action::Save(slot),
                SlotAction::Delete(slot) => Action::Delete(slot),
                _ => Action::None,
            };
        }
        // X does something there.
        if let Some(boards) = &mut self.boards {
            let (open, sound) = boards.update(pressed, inventory, party, self.member);
            if !open {
                self.boards = None;
            }
            return sound.map_or(Action::None, Action::Play);
        }
        if pressed.x {
            return Action::Close;
        }
        if self.log.open {
            return self.log.update(pressed).map_or(Action::None, Action::Play);
        }
        if self.runes.open {
            let sound = self.runes.update(pressed, inventory);
            return sound.map_or(Action::None, Action::Play);
        }
        // The Cards: see [`Menu::case_update`].
        if self.case.is_some() {
            return Action::None;
        }
        if let Some((asking, yes)) = &mut self.confirm {
            let asking = *asking;
            return match ui::answer(pressed, yes) {
                ui::Answer::Moved => Action::Play(Sfx::Cursor),
                ui::Answer::No => {
                    self.confirm = None;
                    Action::Play(Sfx::Close)
                }
                ui::Answer::Yes => {
                    self.confirm = None;
                    self.confirmed(asking, inventory, party)
                }
                ui::Answer::Waiting => Action::None,
            };
        }
        if let Some(target) = self.target {
            if self.tab == Tab::Skills {
                return self.choose_healed(pressed, party, target);
            }
            return self.choose_target(pressed, inventory, party, target);
        }
        if let Some(amount) = self.amount {
            return self.choose_amount(pressed, inventory, gold, amount);
        }
        // All about a skill or a scroll: up and down scroll it, B or Y
        // closes it, but for Y on a skill they can forget: then it asks.
        if self.details && matches!(self.tab, Tab::Skills | Tab::Equip) {
            if pressed.y
                && let Some(skill) = self.forgettable(party)
            {
                self.confirm = Some((Asking::Forget(skill), false));
                return Action::Play(Sfx::Open);
            }
            if pressed.b || pressed.y {
                self.details = false;
                return Action::Play(Sfx::Close);
            }
            let sound = self.scrolled.update(pressed);
            return sound.map_or(Action::None, Action::Play);
        }
        if self.details {
            return self.browse_details(pressed, inventory);
        }
        if let (Some(slot), Some(pick)) = (self.slot, self.pick) {
            return self.choose_gear(pressed, inventory, party, SLOTS[slot], pick);
        }
        if let (Some(slot), Some(pick)) = (self.equip_slot(party), self.scroll_pick) {
            return self.choose_scroll(pressed, inventory, party, slot, pick);
        }
        if let (Tab::Equip, Some(row)) = (self.tab, self.equip_row) {
            return self.choose_equip(pressed, inventory, party, row);
        }
        if let Some(row) = self.skill_row {
            return self.choose_skill(pressed, party, row);
        }
        if self.tab == Tab::Journal
            && (self.journal.details() || !(pressed.left || pressed.right || pressed.b))
        {
            let sound = self.journal.update(pressed);
            return sound.map_or(Action::None, Action::Play);
        }
        if pressed.b {
            return Action::Close;
        }
        let mut sound = None;
        if pressed.left || pressed.right {
            let tabs = self.tabs(party);
            let n = tabs.len();
            let at = tabs.iter().position(|&tab| tab == self.tab).unwrap_or(0);
            self.tab = tabs[(at + if pressed.right { 1 } else { n - 1 }) % n];
            (self.cursor, self.message_ticks) = (0, 0);
            sound = Some(Sfx::Cursor);
        }
        if self.tab == Tab::Skills {
            let members: heapless::Vec<usize, MAX_PARTY> = skilled(party).collect();
            let at = members.iter().position(|&m| m == self.member).unwrap_or(0);
            if (pressed.up || pressed.down) && members.len() > 1 {
                let n = members.len();
                self.member = members[(at + if pressed.down { 1 } else { n - 1 }) % n];
                sound = Some(Sfx::Cursor);
            } else {
                self.member = members.get(at).copied().unwrap_or(0);
            }
            if pressed.a && !members.is_empty() {
                self.skill_row = Some(0);
                sound = Some(Sfx::Open);
            }
            return sound.map_or(Action::None, Action::Play);
        }
        if pressed.y && self.tab == Tab::Status && self.others {
            return Action::Party;
        }
        if matches!(self.tab, Tab::Status | Tab::Equip) {
            if (pressed.up || pressed.down) && party.len() > 1 {
                let n = party.len();
                self.member = (self.member + if pressed.down { 1 } else { n - 1 }) % n;
                sound = Some(Sfx::Cursor);
            }
            if self.tab == Tab::Equip && pressed.a && self.member < party.len() {
                self.equip_row = Some(0);
                sound = Some(Sfx::Open);
            }
            return sound.map_or(Action::None, Action::Play);
        }
        let before = self.cursor;
        self.cursor = ui::step(self.cursor, pressed, self.rows(inventory));
        if self.cursor != before {
            sound = Some(Sfx::Cursor);
        }
        // Y: all about the item, in the bag or a shop.
        if pressed.y
            && matches!(self.tab, Tab::Items | Tab::Buy | Tab::Sell)
            && self.row(inventory, self.cursor).is_some()
        {
            self.details = true;
            sound = Some(Sfx::Open);
        }
        if pressed.a
            && let Some(item) = self.row(inventory, self.cursor)
        {
            // The Pan Flute: up to play, the menu closed.
            if self.tab == Tab::Items && item == PAN_FLUTE {
                return Action::Flute;
            }
            if self.tab == Tab::Items && item == COOKBOOK {
                return Action::Read;
            }
            // What it does is its script's to ask.
            if self.tab == Tab::Items && ITEMS[item].effect == Effect::Script {
                return Action::Use(item);
            }
            let escape = self.escape && ITEMS[item].effect == Effect::Flee;
            sound = Some(match self.tab {
                Tab::Buy if self.forges().is_some() => self.choose_card(item, inventory, *gold),
                Tab::Buy | Tab::Sell => self.ask_amount(item, inventory, *gold),
                Tab::Items if item == CARD_CASE => {
                    self.case = Some(Case::default());
                    Sfx::Open
                }
                Tab::Items if item == FISHING_LOG => {
                    self.log.open();
                    Sfx::Open
                }
                Tab::Items if item == RUNES => {
                    self.runes.open();
                    Sfx::Open
                }
                // Something to use or put on: choose who, or see everyone
                // it's for, to confirm.
                _ if (ITEMS[item].usable() || escape) && !party.is_empty() => {
                    self.target = Some(0);
                    self.message_ticks = 0;
                    Sfx::Open
                }
                _ => {
                    self.say(format_args!("Keep it for later."));
                    Sfx::Denied
                }
            });
        }
        sound.map_or(Action::None, Action::Play)
    }

    /// The item picker: up and down move among the wanted items the player
    /// has, A picks one, B (or X) gives up.
    fn choose_use(&mut self, pressed: Buttons, inventory: &[u8]) -> Action {
        if pressed.b || pressed.x {
            return Action::Picked(None);
        }
        // The cursor goes over the greyed out ones too, but they can't be
        // picked.
        if pressed.a {
            return match self.row(inventory, self.cursor) {
                Some(item) if self.cursor < self.usable(inventory) => Action::Picked(Some(item)),
                _ => Action::None,
            };
        }
        let before = self.cursor;
        self.cursor = ui::step(self.cursor, pressed, self.rows(inventory));
        if self.cursor != before {
            return Action::Play(Sfx::Cursor);
        }
        Action::None
    }

    /// The party window: up and down choose, A uses the item, B goes back.
    fn choose_target(
        &mut self,
        pressed: Buttons,
        inventory: &mut [u8],
        party: &mut [Stats],
        target: usize,
    ) -> Action {
        let Some(item) = self.row(inventory, self.cursor) else {
            self.target = None;
            return Action::None;
        };
        if pressed.b {
            self.target = None;
            self.message_ticks = 0;
            return Action::Play(Sfx::Close);
        }
        let mut chosen = target;
        let all = ITEMS[item].for_all();
        if !all {
            chosen = ui::step(chosen, pressed, party.len());
        }
        self.target = Some(chosen);
        let sound = (chosen != target).then_some(Sfx::Cursor);
        if pressed.a && ITEMS[item].effect == Effect::Flee {
            self.target = None;
            return Action::Escape(item);
        }
        // A piece in place of one with scrolls learning, or purifying:
        // asked first.
        if pressed.a
            && let Effect::Equip(slot, ..) = ITEMS[item].effect
            && party[chosen].at_stake(slot).next().is_some()
            && !party[chosen].refuses(item)
        {
            self.confirm = Some((Asking::Gear(slot), false));
            return Action::Play(Sfx::Open);
        }
        if pressed.a {
            return self.use_on_target(inventory, party, chosen);
        }
        sound.map_or(Action::None, Action::Play)
    }

    /// Uses the item at the cursor on party member `target`.
    fn use_on_target(
        &mut self,
        inventory: &mut [u8],
        party: &mut [Stats],
        target: usize,
    ) -> Action {
        let Some(item) = self.row(inventory, self.cursor) else {
            return Action::None;
        };
        let left = inventory[item];
        self.message = match party[target].refuses(item) {
            true => party[target].refusal(self.dice),
            false => items::use_on(party, target, inventory, item),
        };
        self.message_ticks = self.message_lasts();
        let sound = match ITEMS[item].effect {
            Effect::Equip(..) if inventory[item] == left => Sfx::Denied,
            Effect::Equip(..) if items::cursed(items::known(item)) => Sfx::Curse,
            Effect::Equip(..) => Sfx::Equip,
            _ if inventory[item] < left => Sfx::Heal,
            _ => Sfx::Denied,
        };
        // Back to the list when the last one is gone.
        if inventory[item] == 0 {
            self.target = None;
            self.cursor = self.cursor.min(self.rows(inventory).saturating_sub(1));
        }
        Action::Play(sound)
    }

    /// What a yes to `asking` does.
    fn confirmed(&mut self, asking: Asking, inventory: &mut [u8], party: &mut [Stats]) -> Action {
        match asking {
            Asking::Reset => {
                let slot = self.equip_slot(party).unwrap_or(0);
                self.scroll_pick = Some(usize::from(scrolls(inventory, slot).next().is_some()));
                Action::Play(Sfx::Open)
            }
            Asking::Apart => {
                if let Some(scroll) = self.comes_apart(inventory) {
                    crate::runes::take_apart(inventory, scroll);
                    // The last one: the cursor's on another by now.
                    self.details = inventory[scroll] > 0;
                    self.cursor = self.cursor.min(self.rows(inventory).saturating_sub(1));
                }
                Action::Play(Sfx::Page)
            }
            Asking::Forget(skill) => {
                if let Some(stats) = party.get_mut(self.member) {
                    stats.forget(inventory, skill);
                }
                self.details = false;
                // On the next one; nobody knows any: no such tab.
                let left = (party.get(self.member)).map_or(0, |stats| stats.spells().len());
                self.skill_row = (self.skill_row.filter(|_| left > 0)).map(|row| row.min(left - 1));
                if skilled(party).next().is_none() {
                    self.tab = Tab::Equip;
                }
                Action::Play(Sfx::Page)
            }
            // Putting one on from the bag, or choosing one on the status
            // screen.
            Asking::Gear(slot) => match self.target {
                Some(target) => self.use_on_target(inventory, party, target),
                None => {
                    let any = (party.get(self.member))
                        .is_some_and(|who| fitting(inventory, slot, who).next().is_some());
                    self.pick = Some(usize::from(any));
                    Action::Play(Sfx::Open)
                }
            },
        }
    }

    /// With an item's details open: up and down go on to the next ones, B
    /// or Y close them; A takes a scroll apart, once it's asked.
    fn browse_details(&mut self, pressed: Buttons, inventory: &[u8]) -> Action {
        if pressed.b || pressed.y || self.row(inventory, self.cursor).is_none() {
            self.details = false;
            return Action::Play(Sfx::Close);
        }
        if pressed.a && self.comes_apart(inventory).is_some() {
            self.confirm = Some((Asking::Apart, false));
            return Action::Play(Sfx::Open);
        }
        let before = self.cursor;
        self.cursor = ui::step(self.cursor, pressed, self.rows(inventory));
        if self.cursor == before {
            return Action::None;
        }
        self.shown_ticks = 0;
        Action::Play(Sfx::Cursor)
    }

    /// The skill whose details are up in the Skills tab, if it can be forgotten.
    fn forgettable(&self, party: &[Stats]) -> Option<usize> {
        let About::Spell(n) = self.about else {
            return None;
        };
        let stats = party.get(self.member)?;
        let &(skill, _) = stats.spells().get(n)?;
        let up = self.details && self.tab == Tab::Skills;
        (up && stats.forgets(skill)).then_some(skill)
    }

    /// The scroll in the bag whose details are up, if it can be taken apart:
    /// what it's written in shows, to who has the Runes.
    fn comes_apart(&self, inventory: &[u8]) -> Option<usize> {
        let bag = self.has_runes && self.details && self.tab == Tab::Items;
        self.row(inventory, self.cursor)
            .filter(|&item| bag && !ITEMS[item].runes.is_empty())
    }
}

/// Room for what an item does, in letters: an accessory with two scrolls
/// says the most.
pub(crate) const EFFECT: usize = 48;

/// How far down the Status, Equip and Skills tabs start under
/// [`draw_header`].
const HEADER: i32 = 21;

/// The window of a picker over the `menu`: from the top of its tabs' text
/// down a little past its bottom border, as tall as it gets, so it's plain
/// when there's more to pick from.
pub(crate) fn picker(menu: &Rectangle) -> Rectangle {
    let bottom = menu.bottom_right().map_or(menu.top_left.y, |p| p.y);
    Rectangle::with_corners(
        menu.top_left + Point::new(3, 5),
        Point::new(menu.top_left.x + menu.size.width as i32 - 4, bottom + 2),
    )
}

/// Item `item`'s icon centred in the 12 pixels after `at.x + 6`, on a row
/// `row` pixels high at `at.y`; shrunk to fit in `side` × `side`, but for
/// a scroll's.
pub(crate) fn draw_icon<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    item: usize,
    at: Point,
    row: i32,
    side: u32,
) -> Result<(), D::Error> {
    let icon = ITEMS[item].icon;
    // A scroll's middle in its own pixels, as in the Skills tab: its rods
    // are only a frame.
    if ITEMS[item].teaches.is_some() && side == ICON {
        return skills::crisp(d, icon, at + Point::new(6, (row - ICON as i32) / 2 - 1));
    }
    let max = Size::new(side, side);
    let size = icon.fit_size(max);
    let icon_at = at
        + Point::new(
            6 + (12 - size.width as i32) / 2,
            (row - size.height as i32) / 2 - 1,
        );
    icon.draw_fit(d, icon_at, max)
}

pub(crate) fn divider<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    area: &Rectangle,
    y: i32,
) -> Result<(), D::Error> {
    let line = Rectangle::new(
        Point::new(area.top_left.x + 3, y),
        Size::new(area.size.width.saturating_sub(6), 1),
    );
    d.fill_solid(&line, GREY)
}

/// The charm's slot, in the scroll picker, after the weapon's; or a rod's, for
/// bait.
const CHARM: usize = skills::MAX_SLOTS;
const BAIT: usize = CHARM + 1;

/// Items the player has that a shop buys.
fn sellable(inventory: &[u8]) -> impl Iterator<Item = usize> + '_ {
    owned(inventory).filter(|&item| ITEMS[item].price.is_some())
}

/// Items the player has at least one of, key items last; not runes, they're in
/// the Runes.
pub(crate) fn owned(inventory: &[u8]) -> impl Iterator<Item = usize> + Clone + '_ {
    let there = move |key| {
        let kind = move |&item: &usize| matches!(ITEMS[item].effect, Effect::Key) == key;
        (0..FIRST_RUNE)
            .filter(move |&item| inventory[item] > 0)
            .filter(kind)
    };
    there(false).chain(there(true))
}

/// What the details in the Skills and Equip tabs are about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum About {
    /// The scroll in weapon slot n.
    Slot(usize),
    /// The nth of their spells.
    Spell(usize),
    /// A double they'd do, and with whom.
    Double(usize, usize),
    /// What this scroll, burned into a piece that isn't a weapon, gives
    /// while it's worn: lent, never learnt.
    Lent(usize),
    /// A piece they wear.
    Gear(usize),
    /// A scroll burned into what they wear, for what it does to them, not
    /// a skill: dark, bad, or an accessory's; or in their charm's slot.
    Worn(usize),
    /// What runes on the nth board of the piece in this slot do by themselves.
    Does(Slot, usize),
}
