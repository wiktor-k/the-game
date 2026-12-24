//! The menu with the items and the status screen, and the shop with Buy,
//! Sell and the same status screen. It pauses the game, like in Chrono
//! Trigger: X opens the menu (a script opens a shop), left and right switch
//! tabs, B or X closes it. Gold sits on top of the item lists. In a shop, A
//! buys or sells one of the item with the cursor. A on an item opens a window over it listing the party: A again uses
//! the item on (or puts the gear on) the character with the cursor, B goes
//! back. Up and down page through the party on the status screen; A there
//! moves to their gear, where A opens a list of what fits that slot from
//! the bag, with Remove on top: A puts the piece on (or takes it off), B
//! goes back. The Journal tab is `journal.rs`'s. Where there are no
//! monsters, a Save tab lists the save slots.

use core::{cell::Cell, fmt::Write};

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    Buttons,
    assets::{
        CARD_CASE, CHARACTERS, GOLD, ITEM_COUNT, ITEMS, PAN_FLUTE, SCALE, SKILL_COUNT, SKILLS, Sfx,
        Sheet,
    },
    case::Case,
    dialogue,
    items::{self, Effect, MAX_PARTY, Message, SLOTS, Slot, Stat, Stats, boost_icon, cursed},
    journal,
    npc::Shop,
    save::{self, Save, SlotAction, Slots},
    scaled::Dim,
    skills::{self, Kind, Progress, YELLOW},
    ui::{self, CHAR, GREY, WHITE},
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
/// The snake's: it doesn't buy.
const SCALE_TABS: [Tab; 3] = [Tab::Buy, Tab::Equip, Tab::Status];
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

/// What a yes-or-no question is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asking {
    /// Opening the item at the cursor.
    Open,
    /// Changing the scroll in a slot, losing what it taught so far.
    Reset,
    /// Changing the piece in a slot, losing what its scrolls taught, or
    /// a charm's purified, so far.
    Gear(Slot),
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
    /// Close the item picker, with the item picked if one was.
    Picked(Option<usize>),
    /// Close the cast picker: party member `.0` casts spell `.1`.
    Cast(usize, usize),
    /// Use up a smoke bomb, this item, to get out of the dungeon.
    Escape(usize),
    /// Play the Pan Flute.
    Flute,
    /// Open this item, one that turns into something, see
    /// [`Effect::Random`].
    Open(usize),
    /// Party member `.0` redeems cards with Card★, skill `.1`.
    Redeem(usize, usize),
    /// Save in a slot, or empty it.
    Save(usize),
    Delete(usize),
}

pub struct Menu {
    /// A shop's wares, or `None` for the menu.
    wares: Option<Shop>,
    /// The items a script asks the player to pick from, see [`Menu::pick`],
    /// and what it asks instead of "Use what?".
    wanted: Option<&'static [u16]>,
    /// Usable too, at the top: the Pan Flute where it'd do something.
    pub(crate) also: Option<usize>,
    /// Wanted items that only go with another, see [`Menu::pick`].
    pairs: &'static [(u16, u16)],
    /// The spells a script asks for, see [`Menu::cast`], and what casting
    /// one needs.
    spells: Option<&'static [u16]>,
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
    /// The first line shown under a skill's name in its details, and the
    /// furthest down it goes, as last drawn.
    details_first: usize,
    details_most: Cell<usize>,
    /// The save slots, where saving is allowed.
    slots: Option<Slots>,
    /// The Cards, open over the menu.
    pub(crate) case: Option<Case>,
    /// The Journal tab.
    pub journal: journal::Page,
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
            wanted: None,
            also: None,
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
            details_first: 0,
            details_most: Cell::new(0),
            case: None,
            journal: journal::Page::default(),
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
    pub fn cast(
        spells: &'static [u16],
        scrolls: &'static [u16],
        party: &[Stats],
        need: Need,
    ) -> Self {
        // On the first that can be cast, if any.
        let first = casts(party, false)
            .iter()
            .position(|&(m, skill)| can_cast(spells, &party[m], skill, need));
        Self {
            spells: Some(spells),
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
            spells: Some(&[]),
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

    /// Whether party member `stats` can cast `skill` here, learnt.
    fn castable(&self, stats: &Stats, skill: usize) -> bool {
        match self.sneak {
            Some(no_card) => {
                let card = SKILLS[skill].kind == Kind::Card;
                stats.hp > 0
                    && stats.affords(stats.price(skill, None))
                    && !(card && no_card.is_some())
            }
            None => can_cast(self.spells.unwrap_or_default(), stats, skill, self.need),
        }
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
        } else if let Some(Shop::Scales(_)) = self.wares {
            &SCALE_TABS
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
            Tab::Buy => self
                .wares?
                .wares()
                .get(n)
                .map(|&(item, _)| usize::from(item)),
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
            Tab::Buy => self.wares.map_or(0, |shop| shop.wares().len()),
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

    /// The bag's cursor on `item`, if it's still in the bag: in the list
    /// to pick from, if one's up.
    pub fn point_at(&mut self, item: usize, inventory: &[u8]) {
        let was = self.tab;
        if was != Tab::Use {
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

    /// Keeps the cursor on the list, after something in it ran out.
    pub(crate) fn fit_cursor(&mut self, inventory: &[u8]) {
        self.cursor = self.cursor.min(self.rows(inventory).saturating_sub(1));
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

    /// Whether the Cards are open on the copies of a kind.
    pub fn browsing_cards(&self) -> bool {
        self.case.as_ref().is_some_and(Case::browsing)
    }

    /// A tick of the Cards, if they're open: B closes them, unless a kind
    /// is being browsed; the player's `cards`. None if they're not open.
    pub fn case_update(
        &mut self,
        pressed: Buttons,
        cards: &crate::cards::Collection,
    ) -> Option<Action> {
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
        if pressed.x {
            return Action::Close;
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
        // closes it.
        if self.details && matches!(self.tab, Tab::Skills | Tab::Equip) {
            if pressed.b || pressed.y {
                self.details = false;
                return Action::Play(Sfx::Close);
            }
            let most = self.details_most.get();
            let first = match () {
                _ if pressed.down => (self.details_first + 1).min(most),
                _ if pressed.up => self.details_first.saturating_sub(1),
                _ => self.details_first,
            };
            let moved = first != self.details_first;
            self.details_first = first;
            return if moved {
                Action::Play(Sfx::Cursor)
            } else {
                Action::None
            };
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
            // Something to open: asked first, like everything used.
            // The Pan Flute: up to play, the menu closed.
            if self.tab == Tab::Items && item == PAN_FLUTE {
                return Action::Flute;
            }
            if self.tab == Tab::Items && matches!(ITEMS[item].effect, Effect::Random(_)) {
                self.confirm = Some((Asking::Open, false));
                return Action::Play(Sfx::Open);
            }
            let escape = self.escape && ITEMS[item].effect == Effect::Flee;
            sound = Some(match self.tab {
                Tab::Buy | Tab::Sell => self.ask_amount(item, inventory, *gold),
                Tab::Items if item == CARD_CASE => {
                    self.case = Some(Case::default());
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

    /// The spells to cast, of everyone: up and down choose, A casts one that
    /// does something here and that its caster has the MP for; B (or X)
    /// gives up.
    fn choose_cast(&mut self, pressed: Buttons, party: &[Stats]) -> Action {
        if pressed.b || pressed.x {
            return Action::Picked(None);
        }
        let casts = casts(party, self.sneak.is_some());
        if pressed.a {
            return match casts.get(self.cursor) {
                Some(&(m, skill)) if self.castable(&party[m], skill) => Action::Cast(m, skill),
                // Card at a monster it won't do on: why.
                Some(&(_, skill)) if SKILLS[skill].kind == Kind::Card => {
                    if let Some(Some(why)) = self.sneak {
                        self.say(format_args!("{why}"));
                    }
                    Action::Play(Sfx::Denied)
                }
                _ => Action::Play(Sfx::Denied),
            };
        }
        let before = self.cursor;
        self.cursor = ui::step(self.cursor, pressed, casts.len());
        match self.cursor != before {
            true => Action::Play(Sfx::Cursor),
            false => Action::None,
        }
    }

    /// What one of `item` costs in the shop's tab: the shop's price on
    /// Buy, half its own on Sell.
    fn each(&self, item: usize) -> Option<u16> {
        match (self.tab, self.wares) {
            (Tab::Buy, Some(shop)) => {
                let ware = shop
                    .wares()
                    .iter()
                    .find(|&&(ware, _)| usize::from(ware) == item);
                ware.map(|&(_, price)| price)
            }
            (Tab::Buy, None) => ITEMS[item].price,
            _ => ITEMS[item].sell_price(),
        }
    }

    /// What the shop takes: a coin, or the snake's Scales.
    fn money(&self) -> (&'static Sheet, &'static str) {
        match self.wares {
            Some(Shop::Scales(_)) => (ITEMS[SCALE].icon, "Scales"),
            _ => (&GOLD, "gold"),
        }
    }

    /// The most of `item` that can be bought, for the gold and the room in
    /// the bag, or sold.
    fn most(&self, item: usize, inventory: &[u8], gold: u32) -> u8 {
        match (self.tab, self.each(item)) {
            (_, None) => 0,
            (Tab::Buy, Some(price)) => {
                let room = ITEMS[item].most.saturating_sub(inventory[item]);
                (gold / u32::from(price)).min(u32::from(room)) as u8
            }
            _ => inventory[item],
        }
    }

    /// Asks how many of `item` to buy or sell, if any can be.
    fn ask_amount(&mut self, item: usize, inventory: &[u8], gold: u32) -> Sfx {
        if self.most(item, inventory, gold) == 0 {
            if self.tab == Tab::Buy && inventory[item] >= ITEMS[item].most {
                self.say(format_args!("Can't carry more."));
            } else if self.tab == Tab::Buy {
                self.say(format_args!("Not enough {}.", self.money().1));
            }
            return Sfx::Denied;
        }
        (self.amount, self.message_ticks) = (Some(1), 0);
        Sfx::Open
    }

    /// How many: left and right change it by one, up and down by ten; A
    /// buys or sells that many, B backs out.
    fn choose_amount(
        &mut self,
        pressed: Buttons,
        inventory: &mut [u8],
        gold: &mut u32,
        n: u8,
    ) -> Action {
        let Some(item) = self.row(inventory, self.cursor) else {
            self.amount = None;
            return Action::None;
        };
        if pressed.b {
            self.amount = None;
            return Action::Play(Sfx::Close);
        }
        if pressed.a {
            self.amount = None;
            let total = u32::from(self.each(item).unwrap_or(0)) * u32::from(n);
            let done = if self.tab == Tab::Buy {
                *gold -= total;
                inventory[item] += n;
                "Bought"
            } else {
                inventory[item] -= n;
                *gold += total;
                self.cursor = self.cursor.min(self.rows(inventory).saturating_sub(1));
                "Sold"
            };
            let name = ITEMS[item].name;
            match n {
                1 => self.say(format_args!("{done} {name}.")),
                _ => self.say(format_args!("{done} {name} x{n}.")),
            }
            return Action::Play(Sfx::Coin);
        }
        let step = match () {
            _ if pressed.right => 1,
            _ if pressed.left => -1,
            _ if pressed.up => 10,
            _ if pressed.down => -10,
            _ => 0,
        };
        let most = self.most(item, inventory, *gold).max(1);
        let next = (i16::from(n) + step).clamp(1, i16::from(most)) as u8;
        self.amount = Some(next);
        match next != n {
            true => Action::Play(Sfx::Cursor),
            false => Action::None,
        }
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
            Effect::Equip(..) if items::cursed(item) => Sfx::Curse,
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
            Asking::Open => self
                .row(inventory, self.cursor)
                .map_or(Action::None, Action::Open),
            Asking::Reset => {
                let slot = self.equip_slot(party).unwrap_or(0);
                self.scroll_pick = Some(usize::from(scrolls(inventory, slot).next().is_some()));
                Action::Play(Sfx::Open)
            }
            // Putting one on from the bag, or choosing one on the status
            // screen.
            Asking::Gear(slot) => match self.target {
                Some(target) => self.use_on_target(inventory, party, target),
                None => {
                    let who = party.get(self.member).map_or(0, |s| s.character);
                    let any = fitting(inventory, slot, who).next().is_some();
                    self.pick = Some(usize::from(any));
                    Action::Play(Sfx::Open)
                }
            },
        }
    }

    /// The Skills tab with the cursor on `row`: up and down move it over
    /// the skills, left and right go to the others with skills, A on a
    /// skill that can be used here uses it, Y shows all about it; B goes
    /// back.
    fn choose_skill(&mut self, pressed: Buttons, party: &[Stats], row: usize) -> Action {
        if pressed.b {
            self.skill_row = None;
            return Action::Play(Sfx::Close);
        }
        let members: heapless::Vec<usize, MAX_PARTY> = skilled(party).collect();
        let at = members.iter().position(|&m| m == self.member).unwrap_or(0);
        let rows = |member: usize| {
            skill_lines(party, member)
                .iter()
                .filter(|l| l.row())
                .count()
        };
        if (pressed.left || pressed.right) && members.len() > 1 {
            let n = members.len();
            self.member = members[(at + if pressed.right { 1 } else { n - 1 }) % n];
            self.skill_row = Some(row.min(rows(self.member).saturating_sub(1)));
            return Action::Play(Sfx::Cursor);
        }
        let Some(stats) = party.get(self.member) else {
            self.skill_row = None;
            return Action::None;
        };
        let chosen = ui::step(row, pressed, rows(self.member));
        self.skill_row = Some(chosen);
        // Y: all about a spell, or a double.
        let lines = skill_lines(party, self.member);
        let about = match lines.iter().filter(|l| l.row()).nth(chosen) {
            Some(SkillLine::Double(double, with)) => About::Double(*double, *with),
            _ => About::Spell(chosen),
        };
        if pressed.y {
            (self.details, self.details_first, self.about) = (true, 0, about);
            return Action::Play(Sfx::Open);
        }
        if pressed.a {
            return match self.skill_at(stats) {
                Some((skill, _)) if is_redeem(skill) && usable_here(stats, skill, None) => {
                    Action::Redeem(self.member, skill)
                }
                Some((skill, progress)) if usable_here(stats, skill, progress) => {
                    self.target = Some(self.member);
                    Action::Play(Sfx::Open)
                }
                _ => Action::Play(Sfx::Denied),
            };
        }
        match chosen != row {
            true => Action::Play(Sfx::Cursor),
            false => Action::None,
        }
    }

    /// The skill with the cursor in the Skills tab, if it's on one.
    fn skill_at(&self, stats: &Stats) -> Option<(usize, Option<Progress>)> {
        stats.spells().get(self.skill_row?).copied()
    }

    /// The weapon slot with the cursor in the Equip tab, if it's on one,
    /// or [`CHARM`].
    fn equip_slot(&self, party: &[Stats]) -> Option<usize> {
        let stats = party.get(self.member)?;
        match equip_rows(stats).get(self.equip_row?) {
            Some(&EquipRow::Scroll(n)) => Some(n),
            Some(EquipRow::Charm) => Some(charm_slot(stats)),
            _ => None,
        }
    }

    /// The Equip tab with the cursor on `row`: up and down move it over
    /// the gear and the slots in it, left and right go to the others in the
    /// party. A on a piece opens what fits it, on a slot the scrolls for it
    /// (asking first if what's there is being learnt, or a weapon's scrolls
    /// are); Y on a scroll shows all about it; B goes back.
    fn choose_equip(
        &mut self,
        pressed: Buttons,
        inventory: &[u8],
        party: &[Stats],
        row: usize,
    ) -> Action {
        self.slot = None;
        if pressed.b {
            self.equip_row = None;
            return Action::Play(Sfx::Close);
        }
        let members = party.len();
        let last = |member: usize| equip_rows(&party[member]).len().saturating_sub(1);
        if (pressed.left || pressed.right) && members > 1 {
            let step = if pressed.right { 1 } else { members - 1 };
            self.member = (self.member + step) % members;
            self.equip_row = Some(row.min(last(self.member)));
            return Action::Play(Sfx::Cursor);
        }
        let Some(stats) = party.get(self.member) else {
            self.equip_row = None;
            return Action::None;
        };
        let rows = equip_rows(stats);
        let row = row.min(rows.len().saturating_sub(1));
        let chosen = ui::step(row, pressed, rows.len());
        self.equip_row = Some(chosen);
        match rows[chosen] {
            // Burned in: A says so, Y what it does.
            row if let Some(scroll) = burned_on(stats, row)
                && (pressed.a || pressed.y) =>
            {
                if pressed.a {
                    self.say(format_args!("It won't come out."));
                    return Action::Play(Sfx::Denied);
                }
                // What it does to them: a dark one, or one worn in an
                // accessory; a weapon's or a stat's lends its skill.
                let worn = matches!(row, EquipRow::Burned(..)) && ITEMS[scroll].gives();
                let about = match skills::taught(scroll) {
                    Some(_) if !worn => About::Lent(scroll),
                    _ => About::Worn(scroll),
                };
                (self.details, self.details_first, self.about) = (true, 0, about);
                Action::Play(Sfx::Open)
            }
            EquipRow::Gear(slot) if pressed.y => match stats.worn(SLOTS[slot]) {
                Some(item) => {
                    (self.details, self.about) = (true, About::Gear(item));
                    Action::Play(Sfx::Open)
                }
                None => Action::None,
            },
            EquipRow::Gear(slot) if pressed.a && stats.worn(SLOTS[slot]).is_some_and(cursed) => {
                self.say(format_args!("It won't come off!"));
                Action::Play(Sfx::Denied)
            }
            EquipRow::Scroll(n) if pressed.y && stats.scrolls[n].is_some() => {
                (self.details, self.details_first, self.about) = (true, 0, About::Slot(n));
                Action::Play(Sfx::Open)
            }
            EquipRow::Scroll(n) if pressed.a => {
                if stats.begun(n) {
                    self.confirm = Some((Asking::Reset, false));
                } else {
                    let any = scrolls(inventory, n).next().is_some();
                    self.scroll_pick = Some(usize::from(any));
                }
                Action::Play(Sfx::Open)
            }
            // The charm's: Y all about what's purifying, A what to purify.
            EquipRow::Charm if pressed.y && stats.charm.is_some() => {
                (self.details, self.details_first, self.about) = (true, 0, About::Charm);
                Action::Play(Sfx::Open)
            }
            EquipRow::Charm if pressed.a => {
                if stats.at_stake(Slot::Accessory).next().is_some() {
                    self.confirm = Some((Asking::Reset, false));
                } else {
                    let any = scrolls(inventory, charm_slot(stats)).next().is_some();
                    self.scroll_pick = Some(usize::from(any));
                }
                Action::Play(Sfx::Open)
            }
            EquipRow::Gear(slot) if pressed.a => {
                self.slot = Some(slot);
                if stats.at_stake(SLOTS[slot]).next().is_some() {
                    self.confirm = Some((Asking::Gear(SLOTS[slot]), false));
                } else {
                    // On the first piece that fits, if any, not on Remove.
                    let any = fitting(inventory, SLOTS[slot], stats.character)
                        .next()
                        .is_some();
                    self.pick = Some(usize::from(any));
                }
                Action::Play(Sfx::Open)
            }
            _ if chosen != row => Action::Play(Sfx::Cursor),
            _ => Action::None,
        }
    }

    /// What to put in slot `slot`: up and down choose, A puts it in or, on
    /// Remove, takes out what's there; B goes back.
    fn choose_scroll(
        &mut self,
        pressed: Buttons,
        inventory: &mut [u8],
        party: &mut [Stats],
        slot: usize,
        pick: usize,
    ) -> Action {
        if pressed.b {
            self.scroll_pick = None;
            return Action::Play(Sfx::Close);
        }
        let Some(stats) = party.get(self.member) else {
            self.scroll_pick = None;
            return Action::None;
        };
        let chosen = ui::step(pick, pressed, 1 + scrolls(inventory, slot).count());
        self.scroll_pick = Some(chosen);
        if pressed.a {
            let scroll = chosen
                .checked_sub(1)
                .and_then(|n| scrolls(inventory, slot).nth(n));
            if slot < CHARM && scroll.is_some_and(|scroll| !stats.takes(scroll)) {
                return Action::Play(Sfx::Denied);
            }
            match party.get_mut(self.member) {
                Some(stats) if slot >= CHARM => stats.purify(inventory, scroll),
                Some(stats) => stats.socket(inventory, slot, scroll),
                None => {}
            }
            self.scroll_pick = None;
            return Action::Play(if scroll.is_some() {
                Sfx::Equip
            } else {
                Sfx::Close
            });
        }
        match chosen != pick {
            true => Action::Play(Sfx::Cursor),
            false => Action::None,
        }
    }

    /// Who the skill with the cursor heals: up and down choose, A heals,
    /// B goes back; one that heals everyone, A heals those standing.
    fn choose_healed(&mut self, pressed: Buttons, party: &mut [Stats], target: usize) -> Action {
        let skill = party
            .get(self.member)
            .and_then(|stats| self.skill_at(stats));
        let Some((skill, None)) = skill else {
            self.target = None;
            return Action::None;
        };
        if pressed.b {
            self.target = None;
            self.message_ticks = 0;
            return Action::Play(Sfx::Close);
        }
        let all = skills::heals_all(skill);
        let chosen = if all {
            target
        } else {
            ui::step(target, pressed, party.len())
        };
        self.target = Some(chosen);
        if !pressed.a {
            return match chosen != target {
                true => Action::Play(Sfx::Cursor),
                false => Action::None,
            };
        }
        let healer = &party[self.member];
        let (cost, power) = (healer.cost(skill, None), healer.power(skill, None));
        if all {
            let gives = |s: &Stats| match s.hp {
                0 => 0,
                hp => hp.saturating_add(power).min(s.most_hp()) - hp,
            };
            let total: u16 = party.iter().map(gives).sum();
            let why = match () {
                _ if healer.mp < cost => "Not enough MP.",
                _ if total == 0 => "HP is full.",
                _ => "",
            };
            if !why.is_empty() {
                self.say(format_args!("{why}"));
                return Action::Play(Sfx::Denied);
            }
            for stats in party.iter_mut() {
                stats.hp += gives(stats);
            }
            party[self.member].mp -= cost;
            party[self.member].lean_with(skill, skills::CAST_STEP);
            self.say(format_args!("+{total} HP"));
            return Action::Play(Sfx::Heal);
        }
        let healed = &party[chosen];
        let after = healed.hp.saturating_add(power).min(healed.most_hp());
        let why = match () {
            _ if healer.mp < cost => "Not enough MP.",
            _ if healed.hp == 0 => "Needs reviving first.",
            _ if after == healed.hp => "HP is full.",
            _ => "",
        };
        if !why.is_empty() {
            self.say(format_args!("{why}"));
            return Action::Play(Sfx::Denied);
        }
        self.say(format_args!("+{} HP", after - healed.hp));
        party[chosen].hp = after;
        party[self.member].mp -= cost;
        party[self.member].lean_with(skill, skills::CAST_STEP);
        Action::Play(Sfx::Heal)
    }

    /// What to wear in `slot`: up and down choose, A puts it on or, on
    /// Remove, takes off what's there; B goes back.
    fn choose_gear(
        &mut self,
        pressed: Buttons,
        inventory: &mut [u8],
        party: &mut [Stats],
        slot: Slot,
        pick: usize,
    ) -> Action {
        let Some(stats) = party.get_mut(self.member) else {
            (self.slot, self.pick) = (None, None);
            return Action::None;
        };
        if pressed.b {
            (self.slot, self.pick) = (None, None);
            return Action::Play(Sfx::Close);
        }
        let who = stats.character;
        let chosen = ui::step(pick, pressed, 1 + fitting(inventory, slot, who).count());
        self.pick = Some(chosen);
        if pressed.a {
            let sound = match chosen.checked_sub(1) {
                None if stats.unequip(inventory, slot) => Sfx::Close,
                None => return Action::Play(Sfx::Denied),
                Some(n) => {
                    let item = fitting(inventory, slot, who).nth(n);
                    match item {
                        Some(item) if stats.refuses(item) => {
                            self.message = stats.refusal(self.dice);
                            self.message_ticks = self.message_lasts();
                            Sfx::Denied
                        }
                        // A cursed one says so.
                        Some(item) if items::cursed(item) => {
                            self.message = stats.use_item(inventory, item);
                            self.message_ticks = self.message_lasts();
                            Sfx::Curse
                        }
                        Some(item) => {
                            stats.use_item(inventory, item);
                            Sfx::Equip
                        }
                        None => Sfx::Equip,
                    }
                }
            };
            (self.slot, self.pick) = (None, None);
            return Action::Play(sound);
        }
        if chosen != pick {
            return Action::Play(Sfx::Cursor);
        }
        Action::None
    }

    /// With an item's details open: up and down go on to the next ones, B
    /// or Y close them; nothing else.
    fn browse_details(&mut self, pressed: Buttons, inventory: &[u8]) -> Action {
        if pressed.b || pressed.y || self.row(inventory, self.cursor).is_none() {
            self.details = false;
            return Action::Play(Sfx::Close);
        }
        let before = self.cursor;
        self.cursor = ui::step(self.cursor, pressed, self.rows(inventory));
        if self.cursor == before {
            return Action::None;
        }
        self.shown_ticks = 0;
        Action::Play(Sfx::Cursor)
    }

    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        inventory: &[u8],
        cards: &crate::cards::Collection,
        party: &[Stats],
        gold: u32,
        saves: &[Option<Save>; save::SLOTS],
    ) -> Result<(), D::Error> {
        if let Some(case) = &self.case {
            return case.draw(d, &window(d), cards);
        }
        // What's under a popup window is dimmed.
        let asking = self.tab == Tab::Save && self.slots.as_ref().is_some_and(Slots::asking);
        let popup = self.target.is_some()
            || (self.slot.is_some() && self.pick.is_some())
            || self.scroll_pick.is_some()
            || matches!(self.confirm, Some((Asking::Reset | Asking::Gear(_), _)))
            || self.amount.is_some()
            || self.details
            || (self.tab == Tab::Journal && self.journal.details())
            || asking;
        let (area, body) = if popup {
            let mut dim = Dim {
                inner: &mut *d,
                light: ui::POPUP_LIGHT,
            };
            self.draw_under(&mut dim, inventory, party, gold, saves)?
        } else {
            self.draw_under(d, inventory, party, gold, saves)?
        };
        if let Some(slots) = self.slots.as_ref().filter(|_| asking) {
            slots.draw_question(d, &body)?;
        }
        if self.tab == Tab::Journal && self.journal.details() {
            self.journal.draw_details(d, &area)?;
        }
        if let Some(target) = self.target {
            let healer = party.get(self.member);
            let using = match self.row(inventory, self.cursor) {
                Some(item) => Some(Using::Item(item, inventory[item])),
                None => healer.and_then(|stats| {
                    let (skill, progress) = self.skill_at(stats)?;
                    let power = stats.power(skill, progress);
                    Some(Using::Heal {
                        skill,
                        power,
                        mp: stats.mp,
                    })
                }),
            };
            if let Some(using) = using {
                self.draw_targets(d, &area, using, party, target)?;
            }
        }
        if let (Some(slot), Some(pick), Some(stats)) = (
            self.equip_slot(party),
            self.scroll_pick,
            party.get(self.member),
        ) {
            draw_scrolls(d, &area, (inventory, stats), (slot, pick), self.shown_ticks)?;
        }
        if let (Some(slot), Some(pick), Some(stats)) =
            (self.slot, self.pick, party.get(self.member))
        {
            draw_gear(
                d,
                &area,
                (inventory, stats),
                (SLOTS[slot], pick),
                self.shown_ticks,
            )?;
        }
        if let Some(n) = self.amount
            && let Some(item) = self.row(inventory, self.cursor)
        {
            self.draw_amount(d, &area, item, n, self.most(item, inventory, gold))?;
        }
        if self.details
            && let Some(item) = self.row(inventory, self.cursor)
        {
            draw_details(d, &area, item, inventory[item], party, |_| false)?;
        }
        if self.details && matches!(self.tab, Tab::Skills | Tab::Equip) {
            let scroll = (self.details_first, &self.details_most);
            match self.about {
                // Worn: its rings filled where scrolls are.
                About::Gear(item) => {
                    let filled = |n: usize| {
                        party.get(self.member).is_some_and(|s| {
                            let charm = s.worn(Slot::Accessory) == Some(item) && s.charm.is_some();
                            charm || s.worn(Slot::Weapon) == Some(item) && s.scrolls[n].is_some()
                        })
                    };
                    draw_details(d, &area, item, 0, &[], filled)?
                }
                about => draw_skill_details(d, &area, party, (self.member, about), scroll)?,
            }
        }
        match self.confirm {
            Some((Asking::Open, yes)) => ui::question(d, "Open it?", area.center(), yes)?,
            Some((Asking::Reset, yes)) => {
                let lines = [
                    "Changing the",
                    "scroll resets its",
                    "progress. Are you",
                    "sure?",
                ];
                ui::ask(d, &lines, 0, ["Yes", "No"], area.center(), yes)?;
            }
            Some((Asking::Gear(slot), yes)) => {
                let who = self.target.unwrap_or(self.member);
                if let Some(stats) = party.get(who) {
                    draw_gear_warning(d, &area, stats, slot, yes)?;
                }
            }
            None => {}
        }
        Ok(())
    }

    /// "Buy how many?", the number between arrows that nudge outwards,
    /// each gone at its end, and what that many come to.
    fn draw_amount<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        menu: &Rectangle,
        item: usize,
        n: u8,
        most: u8,
    ) -> Result<(), D::Error> {
        let (line, char) = (CHAR.height as i32, CHAR.width as i32);
        let title = match self.tab {
            Tab::Buy => "Buy how many?",
            _ => "Sell how many?",
        };
        let size = Size::new(title.len() as u32 * CHAR.width + 16, 3 * line as u32 + 10);
        let area = Rectangle::with_center(menu.center(), size);
        ui::window(d, &area)?;
        let top = area.top_left.y + 5;
        ui::text(d, title, Point::new(area.top_left.x + 8, top), WHITE)?;
        let middle = area.center().x;
        let centred = |s: &str| middle - s.len() as i32 * char / 2;
        let mut s = heapless::String::<8>::new();
        let _ = write!(s, "{n}");
        let y = top + line;
        ui::text(d, &s, Point::new(centred(&s), y), WHITE)?;
        let nudge = (self.shown_ticks / 16 % 2) as i32;
        let reach = 2 * char + 2 + nudge;
        if n > 1 {
            ui::left_arrow(d, Point::new(middle - reach, y + 4))?;
        }
        if n < most {
            ui::arrow(d, Point::new(middle + reach - 1, y + 4), false)?;
        }
        // The total, with a coin.
        s.clear();
        let _ = write!(
            s,
            "{}",
            u32::from(self.each(item).unwrap_or(0)) * u32::from(n)
        );
        let money = self.money().0;
        let coin = money.size().width as i32 + 2;
        let x = middle - (s.len() as i32 * char + coin) / 2;
        money.draw_all(d, Point::new(x, y + line + 2))?;
        ui::text(d, &s, Point::new(x + coin, y + line), WHITE)
    }

    /// The window and the tab in it, without popups; the window and the
    /// tab's part of it.
    fn draw_under<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        inventory: &[u8],
        party: &[Stats],
        gold: u32,
        saves: &[Option<Save>; save::SLOTS],
    ) -> Result<(Rectangle, Rectangle), D::Error> {
        let area = window(d);
        ui::window(d, &area)?;
        let left = area.top_left.x + 6;
        let right = area.top_left.x + area.size.width as i32 - 6;
        let top = area.top_left.y + 5;

        self.draw_tabs(d, (left, right, top), party)?;
        divider(d, &area, top + 12)?;

        let body = Rectangle::with_corners(
            Point::new(left, top + 16),
            Point::new(right, area.bottom_right().unwrap().y - 4),
        );
        match self.tab {
            Tab::Save => {
                if let Some(slots) = &self.slots {
                    slots.draw_rows(d, &body, saves)?;
                }
            }
            Tab::Status => {
                if let Some(stats) = party.get(self.member) {
                    let mut page = heapless::String::<8>::new();
                    if party.len() > 1 {
                        let _ = write!(page, "{}/{}", self.member + 1, party.len());
                    }
                    draw_status(d, &body, stats, &page)?;
                }
            }
            Tab::Journal => self.journal.draw(d, &area, &body)?,
            Tab::Equip => {
                if let Some(stats) = party.get(self.member) {
                    let mut page = heapless::String::<8>::new();
                    if party.len() > 1 {
                        let _ = write!(page, "{}/{}", self.member + 1, party.len());
                    }
                    let rows = (self.equip_row, &self.equip_first);
                    draw_equip(d, &body, stats, rows, &page)?;
                    // What a piece or a scroll says, over the bottom.
                    if self.message_ticks > 0 {
                        self.draw_note(d, &area, &body)?;
                    }
                }
            }
            Tab::Skills => {
                let members: heapless::Vec<usize, MAX_PARTY> = skilled(party).collect();
                let at = members.iter().position(|&m| m == self.member);
                let mut page = heapless::String::<8>::new();
                if members.len() > 1 {
                    let _ = write!(page, "{}/{}", at.unwrap_or(0) + 1, members.len());
                }
                let member = at.map_or(members.first().copied(), |_| Some(self.member));
                if let Some(m) = member {
                    draw_skills(d, &body, party, m, self.skill_row, &page)?;
                }
            }
            Tab::Cast => {
                let castable = |stats: &Stats, skill| self.castable(stats, skill);
                let (sneak, free) = (self.sneak.is_some(), self.need == Need::Free);
                draw_casts(d, &body, party, (castable, sneak, free), self.cursor)?;
                if self.message_ticks > 0 {
                    self.draw_note(d, &area, &body)?;
                }
            }
            _ => self.draw_list(d, &area, &body, inventory, gold)?,
        }
        Ok((area, body))
    }

    /// The message, in a window over the bottom of `body` in the menu's
    /// `area`, scrolling if it doesn't fit.
    fn draw_note<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        body: &Rectangle,
    ) -> Result<(), D::Error> {
        let height = CHAR.height + 8;
        let at = Point::new(
            area.top_left.x,
            body.bottom_right().map_or(0, |p| p.y) - height as i32 + 3,
        );
        let note = Rectangle::new(at, Size::new(area.size.width, height));
        ui::window(d, &note)?;
        let ticks = u32::from(self.message_lasts().saturating_sub(self.message_ticks));
        let width = note.size.width - 10;
        ui::marquee(d, &self.message, at + Point::new(5, 4), width, ticks, WHITE)
    }

    /// The tabs from `left` to `right` at `top`, scrolled so the open one
    /// fits: a small arrow where some are cut off on the left, and what fits
    /// of the next one, faded.
    fn draw_tabs<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        (left, right, top): (i32, i32, i32),
        party: &[Stats],
    ) -> Result<(), D::Error> {
        let tabs = self.tabs(party);
        let char = CHAR.width as i32;
        let name = |tab: Tab| match tab {
            // Beside casting, the items.
            Tab::Use if tabs.len() > 1 => "Items",
            Tab::Use => self.title.unwrap_or(tab.name()),
            _ => tab.name(),
        };
        let open = tabs.iter().position(|&tab| tab == self.tab).unwrap_or(0);
        let width = |tabs: &[Tab]| {
            tabs.iter()
                .map(|&t| (name(t).len() as i32 + 1) * char)
                .sum::<i32>()
                - char
        };
        let arrow = 6;
        let mut first = 0;
        while first < open && left + arrow + width(&tabs[first..=open]) > right {
            first += 1;
        }
        let mut x = left;
        if first > 0 {
            ui::left_arrow(d, Point::new(left, top + 4))?;
            x += arrow;
        }
        for &tab in &tabs[first..] {
            let (name, color) = (name(tab), if tab == self.tab { WHITE } else { GREY });
            let end = x + name.len() as i32 * char;
            if end > right + 1 {
                let room =
                    Rectangle::with_corners(Point::new(x, top), Point::new(right + 2, top + 10));
                let mut faded = Dim {
                    inner: &mut d.clipped(&room),
                    light: 4,
                };
                return ui::text(&mut faded, name, Point::new(x, top), color);
            }
            ui::text(d, name, Point::new(x, top), color)?;
            x = end + char;
        }
        Ok(())
    }

    /// The party window, stacked over the items: a row per character with
    /// their sprite, name and what `using` would change, e.g. "HP: 85 ->
    /// 95".
    fn draw_targets<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        menu: &Rectangle,
        using: Using,
        party: &[Stats],
        target: usize,
    ) -> Result<(), D::Error> {
        let line = CHAR.height as i32;
        let row = 2 * line + 1;
        let header = line + 5;
        // The one with the cursor gets a line more for each other stat the
        // gear changes, marked with the piece's icon it comes from.
        let others = match (party.get(target), using) {
            (Some(stats), Using::Item(item, _)) => others(stats, item),
            _ => heapless::Vec::new(),
        };
        let all = match using {
            Using::Item(item, _) => ITEMS[item].for_all(),
            Using::Heal { skill, .. } => skills::heals_all(skill),
        };
        let effect = |stats: &Stats| match using {
            Using::Item(item, _) if ITEMS[item].fits(stats.character) => stats.effect_of(item),
            Using::Item(..) => None,
            Using::Heal { power, .. } => {
                let after = match stats.hp {
                    0 => 0,
                    hp => hp.saturating_add(power).min(stats.most_hp()),
                };
                Some(("HP", stats.hp, after))
            }
        };
        let extra = others.len() as i32 * EXTRA;
        let room = menu.size.height as i32 - 18 - 3 - header - 6 - extra;
        let visible = ((room / row).max(1) as usize).min(party.len().max(1));
        let area = Rectangle::new(
            menu.top_left + Point::new(3, 18),
            Size::new(
                menu.size.width.saturating_sub(6),
                (header + visible as i32 * row + extra + 6) as u32,
            ),
        );
        ui::window(d, &area)?;
        let left = area.top_left.x + 8;
        let right = area.top_left.x + area.size.width as i32 - 5;
        let top = area.top_left.y + 4;

        // The name, or for a moment what using it did; how many are left
        // on the right.
        let mut s = heapless::String::<8>::new();
        let name = match using {
            Using::Item(item, count) => {
                let _ = write!(s, "x{count}");
                ITEMS[item].name
            }
            Using::Heal { skill, mp, .. } => {
                let _ = write!(s, "MP {mp}");
                SKILLS[skill].name
            }
        };
        ui::text_right(d, &s, Point::new(right, top), WHITE)?;
        if self.message_ticks > 0 {
            let width = (right - left) as u32 - (s.len() as u32 + 1) * CHAR.width;
            let ticks = u32::from(self.message_lasts().saturating_sub(self.message_ticks));
            ui::marquee(d, &self.message, Point::new(left, top), width, ticks, WHITE)?;
        } else {
            ui::text(d, name, Point::new(left, top), WHITE)?;
            // Mastered beside its plain one, starred.
            if let Using::Heal { skill, .. } = using
                && matches!(SKILLS[skill].kind, Kind::Star { .. } | Kind::Redeem { .. })
            {
                let after = Point::new(
                    left + (name.len() * CHAR.width as usize) as i32 + 1,
                    top + 2,
                );
                skills::star(d, after, skills::YELLOW)?;
            }
        }
        divider(d, &area, top + line + 1)?;

        let first = (target + 1).saturating_sub(visible);
        let mut y = top + header;
        for (i, stats) in party.iter().enumerate().skip(first).take(visible) {
            let sprite = CHARACTERS[usize::from(stats.character)].sprite;
            sprite.draw_tile(d, (0, 0), Point::new(left, y + 2))?;
            let text_at = Point::new(left + 20, y);
            ui::text(d, stats.name, text_at, WHITE)?;
            // Only the one with the cursor shows what it would become, or
            // everyone, for what's for everyone: they all get arrows,
            // blinking, those standing.
            if let Some((label, now, after)) = effect(stats) {
                let after = (i == target || all).then_some(after);
                ui::change(d, text_at + Point::new(0, line), label, now, after)?;
            }
            let blink = (self.shown_ticks / u32::from(ui::BLINK_ARROWS)).is_multiple_of(2);
            if all && stats.hp > 0 && blink {
                ui::cursor(d, Point::new(left - 2, y + line - 1), false)?;
            }
            if i == target && !all {
                ui::cursor(d, Point::new(left - 2, y + line - 1), false)?;
                for (n, &(piece, label, now, after)) in others.iter().enumerate() {
                    let at = Point::new(left + 20, y + row + n as i32 * EXTRA);
                    draw_icon(d, piece, Point::new(left - 4, at.y), line, ICON)?;
                    ui::change(d, at, label, now, Some(after))?;
                }
                y += extra;
            }
            y += row;
        }
        let middle = (left + right) / 2;
        if first > 0 {
            ui::more(d, Point::new(middle, top + line + 1), true)?;
        }
        if first + visible < party.len() {
            let edge = area.bottom_right().map_or(y, |p| p.y - 2);
            ui::more(d, Point::new(middle, edge), false)?;
        }
        Ok(())
    }

    /// Gold, the tab's list of items, and below it a message or what the
    /// item with the cursor is: its description, or in the shop what it
    /// sells for, or what it would do for each of the party.
    /// Row `n` of the list, its top left at `at`: icon, name, count or
    /// price, the cursor. Grey if it can't be used or bought.
    #[allow(clippy::too_many_arguments)]
    fn draw_row<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        n: usize,
        at: Point,
        right: i32,
        inventory: &[u8],
        gold: u32,
        usable: usize,
    ) -> Result<(), D::Error> {
        let Some(item) = self.row(inventory, n) else {
            return Ok(());
        };
        let def = &ITEMS[item];
        let picking = self.tab == Tab::Use;
        let unusable = match self.tab {
            Tab::Use => n >= usable,
            Tab::Items => {
                let opens = item == CARD_CASE
                    || item == PAN_FLUTE
                    || (self.escape && def.effect == Effect::Flee)
                    || matches!(def.effect, Effect::Random(_));
                !def.usable() && !opens
            }
            Tab::Buy => gold < u32::from(self.each(item).unwrap_or(0)),
            _ => false,
        };
        let color = if unusable { GREY } else { WHITE };
        draw_icon(d, item, at, ROW, ICON)?;
        let mut s = heapless::String::<12>::new();
        match self.tab {
            // In a shop, the price; how many there are is under the list.
            Tab::Buy => {
                let _ = write!(s, "{}", self.each(item).unwrap_or(0));
                draw_name(d, item, at + Point::new(20, 0), WHITE, |_| false)?;
            }
            Tab::Sell => {
                let _ = write!(s, "{}", def.sell_price().unwrap_or(0));
                draw_name(d, item, at + Point::new(20, 0), color, |_| false)?;
            }
            _ => {
                let _ = write!(s, "x{}", inventory[item]);
                draw_name(d, item, at + Point::new(20, 0), color, |_| false)?;
            }
        }
        ui::text_right(d, &s, Point::new(right, at.y), color)?;
        if n == self.cursor && (!picking || usable > 0) {
            ui::cursor(d, at + Point::new(3, 4), false)?;
        }
        Ok(())
    }

    fn draw_list<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        body: &Rectangle,
        inventory: &[u8],
        gold: u32,
    ) -> Result<(), D::Error> {
        let (left, right) = (body.top_left.x, body.bottom_right().unwrap().x);
        let line = CHAR.height as i32;
        let shop = matches!(self.tab, Tab::Buy | Tab::Sell);
        // Below the list: the description, what the item does and, unless
        // picking an item to use, how many there are in a shop and the gold.
        let picking = self.tab == Tab::Use;
        let lines = if picking { 2 } else { 3 };
        let bottom = body.bottom_right().unwrap().y - lines * line;
        divider(d, area, bottom - 4)?;
        let at = |i: i32| Point::new(left, bottom + i * line);
        let usable = self.usable(inventory);

        let list_top = body.top_left.y;
        let visible = ((bottom - 6 - list_top) / ROW).max(1) as usize;
        let first = (self.cursor + 1).saturating_sub(visible);
        for n in first..first + visible {
            let y = list_top + (n - first) as i32 * ROW;
            self.draw_row(d, n, Point::new(left, y), right, inventory, gold, usable)?;
        }

        // A triangle when there's more of the list above; below, what fits
        // of the next row, faded.
        let middle = (left + right) / 2;
        if first > 0 {
            // On the divider under the tabs.
            ui::more(d, Point::new(middle, list_top - 4), true)?;
        }
        let y = list_top + visible as i32 * ROW;
        let room = Rectangle::with_corners(Point::new(left, y), Point::new(right, bottom - 6));
        let mut faded = Dim {
            inner: &mut d.clipped(&room),
            light: 4,
        };
        let next = first + visible;
        self.draw_row(
            &mut faded,
            next,
            Point::new(left, y),
            right,
            inventory,
            gold,
            usable,
        )?;
        // And a triangle on the divider below.
        let total = self.rows(inventory);
        if next < total {
            ui::more(d, Point::new(middle, bottom - 4), false)?;
        }
        let height = (bottom - 6 - list_top) as u32;
        ui::scrollbar(d, right + 3, list_top, height, (first, visible, total))?;

        let width = (right - left) as u32;
        // With nothing that fits there's no cursor, so no item to describe.
        let selected = self
            .row(inventory, self.cursor)
            .filter(|_| !picking || usable > 0);
        let first_line = if self.message_ticks > 0 {
            self.message.as_str()
        } else if picking && usable == 0 {
            "Nothing here fits."
        } else if let Some(item) = selected {
            ITEMS[item].description
        } else if shop {
            "Nothing to sell."
        } else {
            "No items."
        };
        ui::marquee(d, first_line, at(0), width, self.shown_ticks, WHITE)?;
        let mut s = heapless::String::<EFFECT>::new();
        if let Some(item) = selected {
            ITEMS[item].write_effect(&mut s);
            // A dish's boost in battle: its icon after the effect.
            let boost = ITEMS[item].boost.map(boost_icon);
            let room = width.saturating_sub(boost.map_or(0, |_| ICON + 2));
            ui::marquee(d, &s, at(1), room, self.shown_ticks, WHITE)?;
            if let Some(icon) = boost {
                let end = (s.len() as u32 * CHAR.width).min(room) as i32;
                icon.draw_fit(d, at(1) + Point::new(end + 2, -1), Size::new(ICON, ICON))?;
            }
        }
        if picking {
            return Ok(());
        }
        let y = at(2).y;
        if let (true, Some(item)) = (shop, selected) {
            s.clear();
            let _ = write!(s, "Have {}", inventory[item]);
            ui::text(d, &s, at(2), GREY)?;
        }
        // The gold, or Scales: a coin and the amount, on the right.
        s.clear();
        let _ = write!(s, "{gold}");
        ui::text_right(d, &s, Point::new(right, y), WHITE)?;
        let money = self.money().0;
        let coin_x = right - (s.len() as u32 * CHAR.width + 2 + money.size().width) as i32;
        money.draw_all(d, Point::new(coin_x, y + 2))
    }
}

/// Room for what an item does, in letters: an accessory with two scrolls
/// says the most.
const EFFECT: usize = 48;

/// Where the menu's window goes on `d`.
fn window<D: DrawTarget<Color = Rgb565>>(d: &D) -> Rectangle {
    let size = d.bounding_box().size;
    Rectangle::new(Point::new(2, 2), size.saturating_sub(Size::new(4, 4)))
}

/// All about an item, `have` of it, in a window over `area`: its icon,
/// name and how many, its rings `filled` where a weapon's are; the whole
/// description; what it does; then what it would do for each of the
/// party, gear or food, a line for each stat.
fn draw_details<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    area: &Rectangle,
    item: usize,
    have: u8,
    party: &[Stats],
    filled: impl Fn(usize) -> bool,
) -> Result<(), D::Error> {
    let def = &ITEMS[item];
    let line = CHAR.height as i32 + 1;
    let width = area.size.width - 6;
    let columns = ((width - 12) / CHAR.width) as usize;
    let description = || dialogue::lines(def.description, columns);
    let mut effect = heapless::String::<EFFECT>::new();
    def.write_effect(&mut effect);
    let does = || dialogue::lines(&effect, columns);
    let effects = || {
        party
            .iter()
            .filter(|stats| def.fits(stats.character))
            .filter_map(|stats| Some((stats, stats.effect_of(item)?, others(stats, item))))
    };
    // As tall as what's in it, in the middle of the menu.
    let rows = (description().count() + does().count()) as i32;
    let changes = effects()
        .map(|(.., others)| 1 + others.len() as i32)
        .sum::<i32>();
    let height = 5 + ROW + 4 + rows * line + if changes > 0 { 4 + changes * line } else { 0 } + 3;
    let top = area.top_left.y + (area.size.height as i32 - height).max(0) / 2;
    let window = Rectangle::new(
        Point::new(area.top_left.x + 3, top),
        Size::new(width, height as u32),
    );
    ui::window(d, &window)?;
    let (left, right) = (window.top_left.x + 6, window.top_left.x + width as i32 - 6);
    let mut y = top + 5;
    draw_icon(d, item, Point::new(left - 6, y), ROW, ICON)?;
    draw_name(d, item, Point::new(left + 14, y), WHITE, filled)?;
    if have > 0 {
        let mut s = heapless::String::<4>::new();
        let _ = write!(s, "x{have}");
        ui::text_right(d, &s, Point::new(right, y), GREY)?;
    }
    y += ROW;
    divider(d, &window, y + 1)?;
    y += 4;
    for text in description() {
        ui::text(d, text, Point::new(left, y), WHITE)?;
        y += line;
    }
    let mut end = left;
    for text in does() {
        ui::text(d, text, Point::new(left, y), GREY)?;
        end = left + text.len() as i32 * CHAR.width as i32 + 2;
        y += line;
    }
    // A dish's boost in battle: its icon after the effect.
    if let Some(boost) = def.boost {
        let at = Point::new(end, y - line - 1);
        boost_icon(boost).draw_fit(d, at, Size::new(ICON, ICON))?;
    }
    if changes > 0 {
        divider(d, &window, y + 1)?;
        y += 4;
        for (stats, (label, now, after), others) in effects() {
            let name: heapless::String<4> = stats.name.chars().take(4).collect();
            ui::text(d, &name, Point::new(left, y), WHITE)?;
            let at = |y| Point::new(left + 5 * CHAR.width as i32, y);
            ui::change(d, at(y), label, now, Some(after))?;
            y += line;
            for (_, label, now, after) in others {
                ui::change(d, at(y), label, now, Some(after))?;
                y += line;
            }
        }
    }
    Ok(())
}

/// The Equip tab for a character: name, `page` (like "1/3"), sprite, then
/// each piece of gear and the scrolls in the weapon on lines under it, as
/// in the Skills tab; scrolling from the row first shown, kept in
/// `rows.1`, so the cursor on `rows.0` shows.
fn draw_equip<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    body: &Rectangle,
    stats: &Stats,
    (cursor, first): (Option<usize>, &Cell<usize>),
    page: &str,
) -> Result<(), D::Error> {
    let (left, top) = (body.top_left.x, body.top_left.y);
    let (right, bottom) = body.bottom_right().map_or((left, top), |p| (p.x, p.y));
    draw_header(d, body, stats, page, Paging::Sideways(cursor.is_some()))?;
    let rows = equip_rows(stats);
    let list_top = top + HEADER;
    let visible = ((bottom + 1 - list_top) / (ROW + 1)).max(1) as usize;
    // As before, moved only as far as the cursor needs.
    let mut shown = first.get().min(rows.len().saturating_sub(visible));
    if let Some(cursor) = cursor {
        shown = shown.min(cursor).max((cursor + 1).saturating_sub(visible));
    }
    first.set(shown);
    let line = left + 5;
    for (n, &row) in rows.iter().enumerate().skip(shown).take(visible) {
        let y = list_top + (n - shown) as i32 * (ROW + 1);
        let x = match row {
            EquipRow::Gear(slot) => {
                let kind = SLOTS[slot];
                match stats.worn(kind) {
                    // Its slots' dots, filled as they are; grey, cursed,
                    // as it won't come off.
                    Some(item) => {
                        skills::crisp(d, ITEMS[item].icon, Point::new(left, y))?;
                        let color = if items::cursed(item) { GREY } else { WHITE };
                        let filled = |n: usize| match kind {
                            Slot::Weapon => stats.scrolls[n].is_some(),
                            _ => stats.charm.is_some(),
                        };
                        draw_name(d, item, Point::new(left + 14, y + 1), color, filled)?;
                    }
                    None => ui::text(d, kind.name(), Point::new(left + 14, y + 1), GREY)?,
                }
                left
            }
            // Burned into an accessory: grey, as in a weapon.
            EquipRow::Burned(slot, n) => {
                let burned = stats.worn(SLOTS[slot]).map_or(&[][..], |i| ITEMS[i].burned);
                let x = branch(d, line, y, n + 1 == burned.len())?;
                if let Some(&scroll) = burned.get(n) {
                    let scroll = &ITEMS[usize::from(scroll)];
                    skills::crisp(d, scroll.icon, Point::new(x, y))?;
                    ui::text(d, scroll.name, Point::new(x + 14, y + 1), GREY)?;
                }
                x
            }
            // The charm's, purifying: a bar draining as it goes.
            EquipRow::Charm => {
                let x = branch(d, line, y, true)?;
                match (stats.purifying(), stats.charm) {
                    (Some((scroll, left)), _) => {
                        skills::crisp(d, ITEMS[scroll].icon, Point::new(x, y))?;
                        let at = Point::new(x + 14, y + 1);
                        ui::text(d, ITEMS[scroll].name, at, WHITE)?;
                        let width = ITEMS[scroll].name.len() as u32 * CHAR.width;
                        let under = at + Point::new(0, CHAR.height as i32);
                        skills::bar(d, under, width, left)?;
                    }
                    // The Empty Scroll, waiting.
                    (None, Some(charm)) => {
                        let scroll = &ITEMS[usize::from(charm.scroll)];
                        skills::crisp(d, scroll.icon, Point::new(x, y))?;
                        ui::text(d, scroll.name, Point::new(x + 14, y + 1), WHITE)?;
                    }
                    (None, None) => {
                        skills::ring(d, Point::new(x, y))?;
                        ui::text(d, "Empty", Point::new(x + 14, y + 1), GREY)?;
                    }
                }
                x
            }
            EquipRow::Scroll(slot) => {
                let x = branch(d, line, y, slot + 1 == stats.slots())?;
                match stats.scrolls[slot] {
                    Some(socketed) => {
                        let scroll = usize::from(socketed.scroll);
                        skills::crisp(d, ITEMS[scroll].icon, Point::new(x, y))?;
                        // A spell they know already: mastering it, or
                        // doing nothing.
                        let learning = stats.learning(slot).or(stats.mastering(slot));
                        let color = if learning.is_some() { WHITE } else { GREY };
                        let at = Point::new(x + 14, y + 1);
                        ui::text(d, ITEMS[scroll].name, at, color)?;
                        if let Some((_, progress)) = learning {
                            let width = ITEMS[scroll].name.len() as u32 * CHAR.width;
                            let under = at + Point::new(0, CHAR.height as i32);
                            skills::bar(d, under, width, progress)?;
                        }
                    }
                    None => {
                        skills::ring(d, Point::new(x, y))?;
                        ui::text(d, "Empty", Point::new(x + 14, y + 1), GREY)?;
                    }
                }
                x
            }
        };
        if cursor == Some(n) {
            ui::cursor(d, Point::new(x - 2, y + 6), false)?;
        }
    }
    let height = visible as u32 * (ROW as u32 + 1);
    ui::scrollbar(d, right + 3, list_top, height, (shown, visible, rows.len()))?;
    Ok(())
}

/// On a line from the icon of the piece above, at `line`, for a row at
/// `y`: ├ to the next one, └ for the `last`. Where the row's icon goes.
fn branch<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    line: i32,
    y: i32,
    last: bool,
) -> Result<i32, D::Error> {
    let middle = y + 6;
    let end = if last { middle } else { y + ROW + 1 };
    let down = Rectangle::with_corners(Point::new(line, y - 1), Point::new(line, end));
    d.fill_solid(&down, GREY)?;
    let across = Rectangle::with_corners(Point::new(line, middle), Point::new(line + 5, middle));
    d.fill_solid(&across, GREY)?;
    Ok(line + 8)
}

/// A character: sprite, name and stats; `page` like "1/3" for which one
/// of the party it is.
/// How a tab goes through the party: down at its top, or left and right
/// in its list (`true` while the cursor is in it).
#[derive(Clone, Copy)]
enum Paging {
    Down,
    Sideways(bool),
}

/// The top of the Status, Equip and Skills tabs: a character's sprite,
/// name and the elements they're at home in, and on the right `page`
/// (like "1/3"), always in the same place: an arrow under it, or either
/// side of it, says how to go to the others. Under the name there's room
/// for a line; the rest starts [`HEADER`] lower.
fn draw_header<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    body: &Rectangle,
    stats: &Stats,
    page: &str,
    paging: Paging,
) -> Result<(), D::Error> {
    let (left, top) = (body.top_left.x, body.top_left.y);
    let right = body.bottom_right().map_or(left, |p| p.x);
    let char = CHAR.width as i32;
    let sprite = CHARACTERS[usize::from(stats.character)].sprite;
    sprite.draw_tile(d, (0, 0), Point::new(left, top + 1))?;
    let side = Point::new(left + 20, top);
    ui::text(d, stats.name, side, WHITE)?;
    let mut x = side.x + (stats.name.len() as i32 + 1) * char;
    for home in skills::leaning(stats) {
        skills::crisp(d, skills::home_icon(home), Point::new(x, top - 1))?;
        x += 13;
    }
    if page.is_empty() {
        return Ok(());
    }
    // Room for an arrow on the right.
    let end = right - 5;
    ui::text_right(d, page, Point::new(end, top), GREY)?;
    let start = end - page.len() as i32 * char;
    match paging {
        Paging::Down => ui::arrow(d, Point::new((start + end) / 2, top + 13), true),
        Paging::Sideways(true) => {
            ui::left_arrow(d, Point::new(start - 5, top + 4))?;
            ui::arrow(d, Point::new(right, top + 4), false)
        }
        Paging::Sideways(false) => Ok(()),
    }
}

/// How far down the Status, Equip and Skills tabs start under
/// [`draw_header`].
const HEADER: i32 = 21;

fn draw_status<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    body: &Rectangle,
    stats: &Stats,
    page: &str,
) -> Result<(), D::Error> {
    let (left, top) = (body.top_left.x, body.top_left.y);
    let line = CHAR.height as i32 + 1;
    let mut s = heapless::String::<24>::new();
    let mut text = |d: &mut D, at: Point, color, args: core::fmt::Arguments| {
        s.clear();
        let _ = s.write_fmt(args);
        ui::text(d, &s, at, color)
    };
    let right = body.bottom_right().map_or(left, |p| p.x);
    draw_header(d, body, stats, page, Paging::Down)?;
    // Two columns: HP, MP; attack, defence, speed with gear.
    let rows = [
        (
            format_args!("HP {}/{}", stats.hp, stats.most_hp()),
            Stat::Attack,
        ),
        (
            format_args!("MP {}/{}", stats.mp, stats.most_mp()),
            Stat::Defense,
        ),
        (format_args!(""), Stat::Speed),
        (format_args!(""), Stat::Luck),
    ];
    for (n, (left_column, stat)) in rows.into_iter().enumerate() {
        let y = top + (n as i32 + 2) * line;
        text(d, Point::new(left, y), WHITE, left_column)?;
        // "HP 999/999" fits on the left; two digits after the label.
        let label = Point::new(right - 6 * CHAR.width as i32, y);
        ui::text(d, stat.label(), label, WHITE)?;
        let mut value = heapless::String::<6>::new();
        let _ = write!(value, "{}", stats.get(stat));
        ui::text_right(d, &value, Point::new(right, y), WHITE)?;
    }
    Ok(())
}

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

/// The window over the status screen listing what can go in `slot`:
/// Remove, then the pieces in the bag that fit, the cursor on `pick`, and
/// at the bottom, as in the item list, the piece's description and under
/// it what it would do, e.g. "ATK: 12 → 17".
fn draw_gear<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    menu: &Rectangle,
    (inventory, stats): (&[u8], &Stats),
    (slot, pick): (Slot, usize),
    ticks: u32,
) -> Result<(), D::Error> {
    let line = CHAR.height as i32;
    let header = line + 6;
    // What the choice would do: the piece's stat, or the worn one's; and
    // if what comes off raised another stat, that too, with its icon.
    let picked = pick
        .checked_sub(1)
        .and_then(|n| fitting(inventory, slot, stats.character).nth(n));
    let change = match picked {
        Some(item) => stats.effect_of(item),
        None => stats.worn(slot).and_then(|item| {
            let Effect::Equip(_, stat, _) = ITEMS[item].effect else {
                return None;
            };
            let mut bare = *stats;
            bare.gear[slot as usize] = None;
            Some((stat.label(), stats.get(stat), bare.get(stat)))
        }),
    };
    // Then each other stat it changes, with the piece's icon it comes from.
    let others = stats.side_effects(slot, picked);
    // Under them, the piece's description.
    let footer = line + 6 + others.len() as i32 * EXTRA + if others.is_empty() { 0 } else { 2 };
    let footer = footer + line + 3;
    let entries = 1 + fitting(inventory, slot, stats.character).count();
    let area = picker(menu);
    let room = area.size.height as i32 - header - footer - 4;
    let visible = (room / ROW).max(1) as usize;
    ui::window(d, &area)?;
    let left = area.top_left.x + 9;
    let right = area.top_left.x + area.size.width as i32 - 5;
    let top = area.top_left.y + 4;
    ui::text(d, slot.name(), Point::new(left - 1, top), WHITE)?;
    divider(d, &area, top + line + 1)?;

    let first = (pick + 1).saturating_sub(visible);
    let rows = core::iter::once(None).chain(fitting(inventory, slot, stats.character).map(Some));
    for (i, item) in rows.enumerate().skip(first).take(visible) {
        let y = top + header + (i - first) as i32 * ROW;
        match item {
            None => ui::text(d, "Remove", Point::new(left + 13, y), GREY)?,
            Some(item) => {
                draw_icon(d, item, Point::new(left - 7, y), ROW, ICON)?;
                draw_name(d, item, Point::new(left + 13, y), WHITE, |_| false)?;
            }
        }
        if i == pick {
            ui::cursor(d, Point::new(left - 5, y + 4), false)?;
        }
    }

    let bottom = top + header + visible as i32 * ROW + 2;
    divider(d, &area, bottom)?;
    let middle = (left + right) / 2;
    if first > 0 {
        ui::more(d, Point::new(middle, top + line + 1), true)?;
    }
    if first + visible < entries {
        ui::more(d, Point::new(middle, bottom), false)?;
    }
    let list_top = top + header;
    let height = (bottom - 2 - list_top) as u32;
    ui::scrollbar(d, right + 2, list_top, height, (first, visible, entries))?;
    let at = Point::new(left - 1, bottom + 3);
    if let Some(item) = picked {
        let width = (right - left + 2) as u32;
        let text = ITEMS[item].description;
        ui::marquee(d, text, at, width, ticks, WHITE)?;
    }
    let at = at + Point::new(0, line + 1);
    if let Some((label, now, after)) = change {
        ui::change(d, at, label, now, Some(after))?;
    }
    // Each with the icon of the piece it comes from.
    for (n, &(piece, label, now, after)) in others.iter().enumerate() {
        let y = at.y + line + 1 + n as i32 * EXTRA;
        draw_icon(d, piece, Point::new(left - 7, y), line, ICON)?;
        ui::change(d, Point::new(left + 13, y), label, now, Some(after))?;
    }
    Ok(())
}

/// What else gear `item` would change for `stats`, see
/// [`Stats::side_effects`]; nothing for what isn't gear.
fn others(stats: &Stats, item: usize) -> heapless::Vec<(usize, &'static str, u16, u16), 2> {
    match ITEMS[item].effect {
        Effect::Equip(slot, ..) => stats.side_effects(slot, Some(item)),
        _ => heapless::Vec::new(),
    }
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

/// A row of the Equip tab: a piece of gear (its slot in [`SLOTS`]), or one
/// of the weapon's slots for scrolls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EquipRow {
    Gear(usize),
    Scroll(usize),
    /// The nth scroll burned into the piece in slot `.0`, not a weapon.
    Burned(usize, usize),
    /// The accessory's slot to purify a bad scroll in, the Lotus Charm's.
    Charm,
}

/// The charm's slot, in the scroll picker, after the weapon's; or one for
/// the Empty Scroll; or a rod's, for bait.
const CHARM: usize = skills::MAX_SLOTS;
const CATCHER: usize = CHARM + 1;
const BAIT: usize = CATCHER + 1;

/// Their accessory's slot, in the scroll picker: [`CHARM`], [`CATCHER`]
/// or [`BAIT`].
fn charm_slot(stats: &Stats) -> usize {
    match stats.worn(Slot::Accessory).map(|item| &ITEMS[item]) {
        Some(def) if def.catches => CATCHER,
        Some(def) if def.rod => BAIT,
        _ => CHARM,
    }
}

/// The rows of the Equip tab for one of the party: each piece of gear,
/// the weapon's slots under it, and an accessory's burned scrolls, or its
/// slot to purify in.
fn equip_rows(stats: &Stats) -> heapless::Vec<EquipRow, { SLOTS.len() + 2 * skills::MAX_SLOTS }> {
    let mut rows = heapless::Vec::new();
    for (slot, &kind) in SLOTS.iter().enumerate() {
        let _ = rows.push(EquipRow::Gear(slot));
        let burned = stats.worn(kind).map_or(0, |item| ITEMS[item].burned.len());
        match kind {
            Slot::Weapon => rows.extend((0..stats.slots()).map(EquipRow::Scroll)),
            _ => rows.extend((0..burned).map(|n| EquipRow::Burned(slot, n))),
        }
        if kind == Slot::Accessory && stats.purifies() {
            let _ = rows.push(EquipRow::Charm);
        }
    }
    rows
}

/// The scroll burned in on `row` of the Equip tab, if it's one.
fn burned_on(stats: &Stats, row: EquipRow) -> Option<usize> {
    match row {
        EquipRow::Scroll(n) if stats.burned(n) => stats.scrolls[n].map(|s| usize::from(s.scroll)),
        EquipRow::Burned(slot, n) => {
            let item = stats.worn(SLOTS[slot])?;
            ITEMS[item].burned.get(n).map(|&scroll| usize::from(scroll))
        }
        _ => None,
    }
}

/// Who of the party the Skills tab is for: those who know a spell, or are
/// learning one.
fn skilled(party: &[Stats]) -> impl Iterator<Item = usize> + '_ {
    (0..party.len()).filter(move |&i| !party[i].spells().is_empty())
}

/// The scrolls in the bag for weapon slot `slot`, those that teach a
/// skill (some may not go in, see [`Stats::takes`]); or for [`CHARM`],
/// the bad ones; [`CATCHER`], the Empty Scroll; [`BAIT`], bait.
fn scrolls(inventory: &[u8], slot: usize) -> impl Iterator<Item = usize> + '_ {
    owned(inventory).filter(move |&item| match slot {
        CHARM => ITEMS[item].bad.is_some(),
        CATCHER => ITEMS[item].empty,
        BAIT => ITEMS[item].bait.is_some(),
        _ => skills::taught(item).is_some(),
    })
}

/// The spells the party knows, all learnt: whose and which, in order.
pub fn casts(
    party: &[Stats],
    sneak: bool,
) -> heapless::Vec<(usize, usize), { MAX_PARTY * SKILL_COUNT }> {
    let mut casts = heapless::Vec::new();
    for (m, stats) in party.iter().enumerate() {
        for (skill, progress) in stats.spells() {
            let kind = SKILLS[skill].kind;
            let listed = match sneak {
                // At a monster: what hurts it, takes from it or catches it,
                // one person's (no doubles).
                true => {
                    matches!(
                        kind,
                        Kind::Spell(..) | Kind::Sap(_) | Kind::Tech(..) | Kind::Steal | Kind::Card
                    ) || matches!(kind, Kind::Star { .. }) && !skills::heals(skill)
                }
                // Techniques, Card and mastered skills beside their plain
                // ones are for battles (Card★ from the Skills tab).
                false => !matches!(
                    kind,
                    Kind::Tech(..) | Kind::Star { .. } | Kind::Card | Kind::Redeem { .. }
                ),
            };
            if progress.is_none() && listed {
                let _ = casts.push((m, skill));
            }
        }
    }
    casts
}

/// Whether `stats` can cast `skill`, learnt, here where `spells` do
/// something: one of them, with the MP for it.
/// What casting from [`Menu::cast`] needs of the caster.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Need {
    /// The spell's MP.
    #[default]
    Mp,
    /// Nothing: Scan★ letting go what it revealed.
    Free,
}

/// Whether `stats`, who know `skill`, can cast it here, one of `spells`,
/// as `need` asks.
fn can_cast(spells: &[u16], stats: &Stats, skill: usize, need: Need) -> bool {
    spells.contains(&(skill as u16)) && (need == Need::Free || stats.mp >= stats.cost(skill, None))
}

/// The spells to cast, in `body`: for each one in the party who knows any,
/// a line with their name, dots, and their MP; their spells under it as in
/// battle (at 0 MP if `free`), grey where they do nothing or there isn't
/// the MP. The cursor on spell `cursor`, scrolled to show it; what fits of
/// the next row, faded.
fn draw_casts<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    body: &Rectangle,
    party: &[Stats],
    (castable, sneak, free): (impl Fn(&Stats, usize) -> bool, bool, bool),
    cursor: usize,
) -> Result<(), D::Error> {
    let (left, top) = (body.top_left.x, body.top_left.y);
    let (right, bottom) = body.bottom_right().map_or((left, top), |p| (p.x, p.y));
    let line = CHAR.height as i32 + 2;
    let casts = casts(party, sneak);
    // Each row's top from the list's, a character's line before their
    // first spell, a gap before the next character's.
    let mut ys: heapless::Vec<(i32, Option<usize>), { MAX_PARTY * (SKILL_COUNT + 1) }> =
        heapless::Vec::new();
    let mut y = 0;
    for (i, &(m, _)) in casts.iter().enumerate() {
        if i == 0 || casts[i - 1].0 != m {
            if i > 0 {
                y += 3;
            }
            let _ = ys.push((y, None));
            y += line;
        }
        let _ = ys.push((y, Some(i)));
        y += ROW + 1;
    }
    let height = y;
    // Scrolled so the cursor's row shows, and its character's line if it
    // can.
    let room = bottom + 1 - top;
    let at = ys.iter().position(|&(_, n)| n == Some(cursor)).unwrap_or(0);
    let row_bottom = ys.get(at).map_or(0, |&(y, _)| y + ROW);
    let mut scroll = (row_bottom - room).max(0);
    if let Some(&(y, None)) = at.checked_sub(1).and_then(|h| ys.get(h)) {
        scroll = scroll.min(y);
    }
    let clip = Rectangle::with_corners(Point::new(left - 4, top), Point::new(right + 4, bottom));
    let mut s = heapless::String::<8>::new();
    let mut header = None;
    for &(y, row) in &ys {
        let y = top + y - scroll;
        let faded = y + ROW > bottom + 1;
        let mut d = Dim {
            inner: &mut d.clipped(&clip),
            light: if faded { 4 } else { 8 },
        };
        match row {
            None => header = Some(y),
            Some(n) => {
                let (m, skill) = casts[n];
                let stats = &party[m];
                // Their line, once.
                if let Some(y) = header.take() {
                    draw_caster(&mut d, stats, (left, right, y))?;
                }
                let price = stats.price(skill, None);
                s.clear();
                let _ = write!(s, "{}", if free { 0 } else { price.amount() });
                let color = if castable(stats, skill) { WHITE } else { GREY };
                let after = [(s.as_str(), color), (price.unit(), GREY)];
                let row = (skill, None, stats.starred(skill));
                skills::draw_row(&mut d, row, color, (left + 6, right, y), after)?;
                if n == cursor {
                    ui::cursor(&mut d, Point::new(left + 4, y + 6), false)?;
                }
            }
        }
    }
    let shown = (room.max(0) as usize).min(height.max(1) as usize);
    let total = height.max(1) as usize;
    ui::scrollbar(
        d,
        right + 3,
        top,
        room.max(0) as u32,
        (scroll.max(0) as usize, shown, total),
    )
}

/// A caster's line: their name, a dotted line, and the MP they have.
fn draw_caster<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    stats: &Stats,
    (left, right, y): (i32, i32, i32),
) -> Result<(), D::Error> {
    let char = CHAR.width as i32;
    ui::text(d, stats.name, Point::new(left, y), WHITE)?;
    let label = right - 2 * char;
    ui::text(d, "MP", Point::new(label, y), GREY)?;
    let mut s = heapless::String::<8>::new();
    let _ = write!(s, "{}", stats.mp);
    ui::text_right(d, &s, Point::new(label - 3, y), WHITE)?;
    let from = left + (stats.name.len() as i32 + 1) * char;
    let to = label - 3 - (s.len() as i32 + 1) * char;
    for x in (from..=to).step_by(2) {
        d.fill_solid(&Rectangle::new(Point::new(x, y + 4), Size::new(1, 1)), GREY)?;
    }
    Ok(())
}

/// Whether `skill` does something in the menu, healing, and `stats` know
/// it and have the MP.
fn usable_here(stats: &Stats, skill: usize, progress: Option<Progress>) -> bool {
    let here = skills::heals(skill) || is_redeem(skill);
    here && progress.is_none() && stats.mp >= stats.cost(skill, None)
}

fn is_redeem(skill: usize) -> bool {
    matches!(SKILLS[skill].kind, Kind::Redeem { .. })
}

/// Item `item`'s name at `at`, `color`, and if it's a weapon with slots,
/// them after it, filled where `filled` says.
fn draw_name<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    item: usize,
    at: Point,
    color: Rgb565,
    filled: impl Fn(usize) -> bool,
) -> Result<(), D::Error> {
    let def = &ITEMS[item];
    ui::text(d, def.name, at, color)?;
    let after = at + Point::new(def.name.len() as i32 * CHAR.width as i32 + 3, 0);
    // A burned-in scroll's always filled.
    let burned = def.burned.len();
    skills::dots(d, after, usize::from(def.slots), |n| {
        n < burned || filled(n)
    })
}

/// A line of the Skills tab: a spell they know or are learning, then for
/// each of the others who'd do doubles with them a section, "with Rin",
/// and those doubles.
#[derive(Clone, Copy, Debug)]
enum SkillLine {
    Spell(usize, Option<Progress>),
    With(usize),
    /// A double, and who does it with them.
    Double(usize, usize),
}

impl SkillLine {
    /// Whether the cursor goes on it: not on a section.
    fn row(self) -> bool {
        !matches!(self, SkillLine::With(_))
    }

    fn height(self) -> i32 {
        match self {
            SkillLine::With(_) => CHAR.height as i32 + 2,
            _ => ROW + 1,
        }
    }
}

/// The lines of party member `m`'s Skills tab, each list cheapest first.
fn skill_lines(
    party: &[Stats],
    m: usize,
) -> heapless::Vec<SkillLine, { crate::assets::SKILL_COUNT + skills::MAX_SLOTS + MAX_PARTY }> {
    let mut lines = heapless::Vec::new();
    let Some(stats) = party.get(m) else {
        return lines;
    };
    let spells = stats.spells().into_iter();
    lines.extend(spells.map(|(skill, progress)| SkillLine::Spell(skill, progress)));
    for partner in (0..party.len()).filter(|&p| p != m) {
        let with = |&d: &usize| skills::pair(party, m, d, Some(partner)).is_some();
        let mut doubles: heapless::Vec<usize, { crate::assets::SKILL_COUNT }> =
            (0..crate::assets::SKILL_COUNT).filter(with).collect();
        if doubles.is_empty() {
            continue;
        }
        doubles.sort_unstable_by_key(|&d| skills::by_mp(d));
        let _ = lines.push(SkillLine::With(partner));
        lines.extend(doubles.into_iter().map(|d| SkillLine::Double(d, partner)));
    }
    lines
}

/// The Skills tab for party member `m`: the [`draw_header`], their MP
/// under the name; then their spells and the doubles they'd do with each of
/// the others, the cursor on `row` (not counting sections).
fn draw_skills<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    body: &Rectangle,
    party: &[Stats],
    m: usize,
    row: Option<usize>,
    page: &str,
) -> Result<(), D::Error> {
    let Some(stats) = party.get(m) else {
        return Ok(());
    };
    let (left, top) = (body.top_left.x, body.top_left.y);
    let (right, bottom) = body.bottom_right().map_or((left, top), |p| (p.x, p.y));
    let char = CHAR.width as i32;
    draw_header(d, body, stats, page, Paging::Sideways(row.is_some()))?;
    let mut s = heapless::String::<12>::new();
    let at = Point::new(left + 20, top + 10);
    ui::text(d, "MP", at, GREY)?;
    let _ = write!(s, "{}/{}", stats.mp, stats.most_mp());
    ui::text(d, &s, at + Point::new(3 * char, 0), WHITE)?;

    let lines = skill_lines(party, m);
    let list_top = top + HEADER;
    let room = bottom + 1 - list_top;
    // The line with the cursor, and as many before it as fit with it.
    let at = row.and_then(|row| {
        let mut rows = lines.iter().enumerate().filter(|(_, l)| l.row());
        rows.nth(row).map(|(n, _)| n)
    });
    let mut first = 0;
    if let Some(at) = at {
        first = at;
        let mut used = lines[at].height();
        while first > 0 && used + lines[first - 1].height() <= room {
            first -= 1;
            used += lines[first].height();
        }
    }
    let mut y = list_top;
    let mut shown = 0;
    for (n, &line) in lines.iter().enumerate().skip(first) {
        if y + line.height() > bottom + 1 {
            break;
        }
        s.clear();
        match line {
            SkillLine::Spell(skill, progress) => {
                let price = stats.price(skill, progress);
                let _ = write!(s, "{}", price.amount());
                // Grey without the MP (or HP) for it.
                let short = !stats.affords(price);
                let after = [
                    (s.as_str(), if short { GREY } else { WHITE }),
                    (price.unit(), GREY),
                ];
                let color = match () {
                    _ if short => GREY,
                    _ if usable_here(stats, skill, progress) => YELLOW,
                    _ => WHITE,
                };
                let row = (skill, progress, stats.starred(skill));
                skills::draw_row(d, row, color, (left + 6, right, y), after)?;
            }
            // "with Rin", dotted out to the right.
            SkillLine::With(partner) => {
                let _ = write!(s, "with {}", party[partner].name);
                ui::text(d, &s, Point::new(left, y + 1), GREY)?;
                let from = left + (s.len() as i32 + 1) * char;
                for x in (from..=right).step_by(2) {
                    d.fill_solid(&Rectangle::new(Point::new(x, y + 6), Size::new(1, 1)), GREY)?;
                }
            }
            // Both their MP, grey if either is short.
            SkillLine::Double(double, with) => {
                let Some((own, partner, theirs)) = skills::shares(party, m, double, Some(with))
                else {
                    continue;
                };
                let _ = write!(s, "{own}+{theirs}");
                let short = !stats.affords(own) || !party[partner].affords(theirs);
                let color = if short { GREY } else { WHITE };
                let after = [(s.as_str(), color), ("MP", GREY)];
                skills::draw_row(d, (double, None, false), color, (left + 6, right, y), after)?;
            }
        }
        if at == Some(n) {
            ui::cursor(d, Point::new(left + 4, y + 6), false)?;
        }
        y += line.height();
        shown += 1;
    }
    let height = (bottom - list_top) as u32;
    ui::scrollbar(d, right + 3, list_top, height, (first, shown, lines.len()))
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
    /// a skill: dark, bad, or an accessory's.
    Worn(usize),
    /// The bad scroll in their charm: as for one burned in, and how much
    /// is left of purifying it.
    Charm,
}

/// All about a scroll for what it does to whoever wears it, dark, bad or
/// an accessory's, in a window over `area` as [`draw_skill_details`] has it: its icon and name, its
/// description, what it does to whoever wears it, and where a skill's says
/// how far it's learnt, "Cursed", or what it purifies into; in a charm,
/// the AP left to purify it, `purifying`, a bar draining as it goes.
fn draw_worn_details<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    area: &Rectangle,
    scroll: usize,
    purifying: Option<Progress>,
) -> Result<(), D::Error> {
    let def = &ITEMS[scroll];
    let line = CHAR.height as i32 + 1;
    let width = area.size.width - 6;
    let columns = ((width - 12) / CHAR.width) as usize;
    let mut effect = heapless::String::<32>::new();
    match def.gives() {
        true => _ = def.write_passive(&mut effect),
        false => def.write_effect(&mut effect),
    }
    let mut status = heapless::String::<32>::new();
    let color = match def.purifies {
        Some(clean) => {
            let verb = if purifying.is_some() {
                "Purifying"
            } else {
                "Purifies"
            };
            let _ = write!(status, "{verb} into {}", ITEMS[usize::from(clean)].name);
            WHITE
        }
        None if def.curse.is_some() => {
            let _ = status.push_str("Cursed");
            ui::VIOLET
        }
        None => {
            let _ = status.push_str("Burned in");
            WHITE
        }
    };
    let lines = || {
        let about = dialogue::lines(def.description, columns).map(|t| (t, WHITE));
        let effect = dialogue::lines(&effect, columns).map(|t| (t, GREY));
        let status = dialogue::lines(&status, columns).map(move |t| (t, color));
        about.chain(effect).chain(status)
    };
    let rows = lines().count() + usize::from(purifying.is_some());
    let height = 5 + ROW + 4 + rows as i32 * line + 3;
    let top = area.top_left.y + (area.size.height as i32 - height).max(0) / 2;
    let window = Rectangle::new(
        Point::new(area.top_left.x + 3, top),
        Size::new(width, height as u32),
    );
    ui::window(d, &window)?;
    let (left, right) = (window.top_left.x + 6, window.top_left.x + width as i32 - 6);
    let mut y = top + 5;
    skills::crisp(d, def.icon, Point::new(left, y))?;
    ui::text(d, def.name, Point::new(left + 14, y + 1), WHITE)?;
    y += ROW;
    divider(d, &window, y + 1)?;
    y += 4;
    for (text, color) in lines() {
        ui::text(d, text, Point::new(left, y), color)?;
        y += line;
    }
    // The AP left, counting down, beside the bar.
    if let Some(p) = purifying {
        let mut numbers = heapless::String::<16>::new();
        let _ = write!(numbers, "{} AP", p.ap);
        ui::text_right(d, &numbers, Point::new(right, y), WHITE)?;
        let width = (right - left - numbers.len() as i32 * CHAR.width as i32 - 4).max(0);
        skills::bar(
            d,
            Point::new(left, y + CHAR.height as i32 / 2),
            width as u32,
            p,
        )?;
    }
    Ok(())
}

/// A line of [`draw_skill_details`]: text, a learning or mastering bar, a
/// divider, or a double and whom it's done with.
enum Detail<'a> {
    Text(&'a str, Rgb565),
    Bar(Progress),
    Divider,
    Double(usize, usize),
}

/// All about what party member `member`'s Skills or Equip tab `shown`, in
/// a window over `area`: a scroll in a slot, a skill they can cast, a
/// double, or a scroll lent by what they wear ("DEF +6", where a slot's
/// says "Learn DEF +6"). Its
/// icon, name and MP; the description; what it does for them, by their
/// affinity, and its rank; how far it's learnt or mastered, in numbers;
/// and the doubles they can do with it in this party, whatever the MP.
/// What mastering it brings stays a surprise. What's under the name
/// scrolls from line `scroll.0`, and sets `scroll.1` to the furthest it
/// can.
fn draw_skill_details<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    area: &Rectangle,
    party: &[Stats],
    (member, shown): (usize, About),
    scroll: (usize, &Cell<usize>),
) -> Result<(), D::Error> {
    let Some(stats) = party.get(member) else {
        return Ok(());
    };
    let (skill, progress, with) = match shown {
        About::Slot(n) => {
            let Some(skill) = stats.scrolls[n].and_then(|s| skills::taught(usize::from(s.scroll)))
            else {
                return Ok(());
            };
            (skill, stats.learning(n).or(stats.mastering(n)), None)
        }
        // A skill: being learnt, or mastered by a scroll in a slot.
        About::Spell(n) => match stats.spells().get(n) {
            Some(&(skill, progress)) => {
                let mastering = (0..stats.slots())
                    .find_map(|n| stats.mastering(n).filter(|&(s, _)| s == skill));
                (skill, progress.map(|p| (skill, p)).or(mastering), None)
            }
            None => return Ok(()),
        },
        About::Double(double, with) => (double, None, Some(with)),
        About::Lent(scroll) => match skills::taught(scroll) {
            Some(skill) => (skill, None, None),
            None => return Ok(()),
        },
        About::Gear(_) => return Ok(()),
        About::Worn(scroll) => return draw_worn_details(d, area, scroll, None),
        About::Charm => {
            return match stats.purifying() {
                Some((scroll, left)) => draw_worn_details(d, area, scroll, Some(left)),
                None => Ok(()),
            };
        }
    };
    // A double: with whom, and both their MP.
    let shares = skills::shares(party, member, skill, with);
    let progress = progress.map(|(_, p)| p);
    let def = &SKILLS[skill];
    let line = CHAR.height as i32 + 1;
    let width = area.size.width - 6;
    let columns = ((width - 12) / CHAR.width) as usize;
    let about = || dialogue::lines(def.about, columns);
    // What it does for them, then its rank: none for a gain.
    let mut does = heapless::String::<32>::new();
    let learning = progress.filter(|p| !p.mastery);
    let power = stats.power(skill, learning);
    let rank = stats.rank(skill);
    let _ = match def.kind {
        Kind::Spell(spell, _) => write!(does, "{power} {} damage, rank {rank}", spell.name()),
        Kind::Heal(_) => write!(does, "Heals {power} HP, rank {rank}"),
        Kind::Mirror(_) => write!(does, "Reflects spells {power} turns"),
        Kind::Sap(_) => write!(does, "Draws {power} MP, rank {rank}"),
        Kind::Boost(boost) => write!(
            does,
            "{} for {} turns",
            boost.name(),
            crate::battle::BOOST_TURNS
        ),
        Kind::Steal if stats.mastered(skill) => write!(does, "Two goes at the rarest"),
        Kind::Steal => write!(does, "Takes an item a foe has"),
        Kind::Card => write!(does, "A foe's card, likelier weak"),
        Kind::Scan => write!(does, "Sees into a foe, a mind"),
        Kind::Redeem { .. } => write!(does, "A card for its two items"),
        Kind::Reveal { .. } => write!(does, "Shows what's hidden"),
        Kind::Tech(_, reach) => {
            let reach = match () {
                _ if reach.line() => ", a line",
                _ if reach.zone() => ", a zone",
                _ => "",
            };
            write!(does, "{power}% of a hit{reach}, rank {rank}")
        }
        Kind::Star { .. } if skills::heals(skill) => {
            write!(does, "Heals {power} HP each, rank {rank}")
        }
        Kind::Star { of, .. } => {
            let element = SKILLS[of].element().map_or("", items::Spell::name);
            write!(does, "{power} {element} damage each, rank {rank}")
        }
        // Learnt, it's for good; lent, while it's worn.
        Kind::Gain(growth, n) if matches!(shown, About::Lent(_)) => {
            write!(does, "{} +{n}", growth.short())
        }
        Kind::Gain(growth, n) => write!(does, "Learn {} +{n}", growth.short()),
        // Healing everyone: how much, as their partner heals.
        Kind::Double { .. } if skills::mends(skill) => match shares {
            Some((_, partner, _)) => {
                let hp = skills::mend_hp(party, member, skill, with).unwrap_or(power);
                write!(does, "Heals {hp} HP each, with {}", party[partner].name)
            }
            None => write!(does, "Heals each, rank {rank}"),
        },
        Kind::Double { spell, .. } => {
            let element = SKILLS[spell].element().map_or("", items::Spell::name);
            match shares {
                Some((_, partner, _)) => write!(
                    does,
                    "{power}% {element}, rank {rank}, with {}",
                    party[partner].name
                ),
                None => write!(does, "{power}% {element}, rank {rank}"),
            }
        }
    };
    let does = || dialogue::lines(&does, columns);
    // How far along: learning or mastering, the numbers beside the bar;
    // or mastered.
    let along = match progress {
        Some(p) if p.mastery => "Mastering",
        Some(_) => "Learning",
        None if stats.mastered(skill) => "Mastered",
        // Lent by a weapon, not learnt.
        None if stats.learnt[skill] == 0
            && (0..skills::MAX_SLOTS).any(|n| stats.lent(n) == Some(skill)) =>
        {
            "Lent while held"
        }
        None => "",
    };

    // The doubles they can do with it, and with whom.
    let doubles: heapless::Vec<(usize, usize), 8> = (0..crate::assets::SKILL_COUNT)
        .filter(|&double| {
            matches!(SKILLS[double].kind, Kind::Double { tech, spell, .. } if skill == tech || skill == spell)
        })
        .flat_map(|double| skills::partners(party, member, double).map(move |p| (double, p)))
        .collect();
    // Under the name, a line at a time, to scroll through.
    let mut body: heapless::Vec<Detail, 48> = heapless::Vec::new();
    let texts = about().map(|t| (t, WHITE)).chain(does().map(|t| (t, GREY)));
    body.extend(texts.map(|(text, color)| Detail::Text(text, color)));
    match progress {
        Some(p) => {
            let _ = body.push(Detail::Text(along, WHITE));
            let _ = body.push(Detail::Bar(p));
        }
        // Mastered in yellow; lent in white, as for one being learnt.
        None if along == "Mastered" => {
            let _ = body.push(Detail::Text(along, YELLOW));
        }
        None if !along.is_empty() => {
            let _ = body.push(Detail::Text(along, WHITE));
        }
        None => {}
    }
    if !doubles.is_empty() {
        let _ = body.push(Detail::Divider);
        let _ = body.push(Detail::Text("Doubles with", GREY));
        body.extend(
            doubles
                .iter()
                .map(|&(double, partner)| Detail::Double(double, partner)),
        );
    }
    let tall = |detail: &Detail| match detail {
        Detail::Divider => 4,
        Detail::Double(..) => ROW,
        Detail::Text(..) | Detail::Bar(_) => line,
    };
    // As tall as what's in it, up to the menu's height: then it scrolls,
    // up to where the last line shows.
    let head = 5 + ROW + 4;
    let all: i32 = body.iter().map(tall).sum();
    let height = (head + all + 3).min(area.size.height as i32 - 4);
    let room = height - head - 3;
    let (mut most, mut fits) = (body.len(), 0);
    while most > 0 && fits + tall(&body[most - 1]) <= room {
        most -= 1;
        fits += tall(&body[most]);
    }
    scroll.1.set(most);
    let first = scroll.0.min(most);
    let top = area.top_left.y + (area.size.height as i32 - height).max(0) / 2;
    let window = Rectangle::new(
        Point::new(area.top_left.x + 3, top),
        Size::new(width, height as u32),
    );
    ui::window(d, &window)?;
    let (left, right) = (window.top_left.x + 6, window.top_left.x + width as i32 - 6);
    let mut y = top + 5;
    let mut s = heapless::String::<8>::new();
    match (def.kind, shares) {
        (Kind::Gain(..), _) => {}
        (Kind::Double { .. }, Some((own, _, theirs))) => {
            let _ = write!(s, "{own}+{theirs} MP");
        }
        _ => {
            let price = stats.price(skill, learning);
            let _ = write!(s, "{} {}", price.amount(), price.unit());
        }
    }
    let row = (skill, None, stats.starred(skill));
    skills::draw_row(d, row, WHITE, (left, right, y), [("", GREY), (&s, GREY)])?;
    y += ROW;
    divider(d, &window, y + 1)?;
    y += 4;
    let (body_top, mut shown) = (y, 0);
    for detail in body.iter().skip(first) {
        if y + tall(detail) > body_top + room {
            break;
        }
        match *detail {
            Detail::Text(text, color) => ui::text(d, text, Point::new(left, y), color)?,
            // The numbers beside the bar.
            Detail::Bar(p) => {
                let mut numbers = heapless::String::<16>::new();
                let unit = if p.mastery { "" } else { " AP" };
                let _ = write!(numbers, "{}/{}{unit}", p.ap, p.needed);
                ui::text_right(d, &numbers, Point::new(right, y), WHITE)?;
                let width = (right - left - numbers.len() as i32 * CHAR.width as i32 - 4).max(0);
                let at = Point::new(left, y + CHAR.height as i32 / 2);
                skills::bar(d, at, width as u32, p)?;
            }
            Detail::Divider => divider(d, &window, y + 1)?,
            // With whom, on the right.
            Detail::Double(double, partner) => {
                let with = [("", GREY), (party[partner].name, GREY)];
                skills::draw_row(d, (double, None, false), WHITE, (left, right, y), with)?;
            }
        }
        y += tall(detail);
        shown += 1;
    }
    ui::scrollbar(
        d,
        right + 3,
        body_top,
        room as u32,
        (first, shown, body.len()),
    )?;
    Ok(())
}

/// The window over the Skills tab listing what can go in weapon slot
/// `slot`: Remove, then the scrolls in the bag, the cursor on `pick`; and
/// at the bottom the skill it teaches.
fn draw_scrolls<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    menu: &Rectangle,
    (inventory, stats): (&[u8], &Stats),
    (slot, pick): (usize, usize),
    ticks: u32,
) -> Result<(), D::Error> {
    let line = CHAR.height as i32;
    let header = line + 6;
    let footer = ROW + 6;
    let entries = 1 + scrolls(inventory, slot).count();
    let area = picker(menu);
    let room = area.size.height as i32 - header - footer - 4;
    let visible = (room / ROW).max(1) as usize;
    ui::window(d, &area)?;
    let left = area.top_left.x + 9;
    let right = area.top_left.x + area.size.width as i32 - 5;
    let top = area.top_left.y + 4;
    let mut s = heapless::String::<16>::new();
    let _ = match stats.worn(Slot::Accessory).filter(|_| slot >= CHARM) {
        Some(charm) => s.push_str(ITEMS[charm].name).map_err(|_| core::fmt::Error),
        None => write!(s, "Weapon slot #{}", slot + 1),
    };
    ui::text(d, &s, Point::new(left - 1, top), WHITE)?;
    divider(d, &area, top + line + 1)?;

    let first = (pick + 1).saturating_sub(visible);
    let rows = core::iter::once(None).chain(scrolls(inventory, slot).map(Some));
    let takes = |item| slot >= CHARM || stats.takes(item);
    for (i, item) in rows.enumerate().skip(first).take(visible) {
        let y = top + header + (i - first) as i32 * ROW;
        match item {
            None => ui::text(d, "Remove", Point::new(left + 13, y), GREY)?,
            // Grey where it can't go.
            Some(item) => {
                let color = if takes(item) { WHITE } else { GREY };
                skills::crisp(d, ITEMS[item].icon, Point::new(left - 1, y - 1))?;
                s.clear();
                let _ = write!(s, "x{}", inventory[item]);
                ui::text_right(d, &s, Point::new(right, y), color)?;
                // A long name scrolls, at the cursor, before its count.
                let room = right - (s.len() as i32 + 1) * CHAR.width as i32 - (left + 13);
                let shown = if i == pick { ticks } else { 0 };
                let at = Point::new(left + 13, y);
                ui::marquee(d, ITEMS[item].name, at, room.max(0) as u32, shown, color)?;
            }
        }
        if i == pick {
            ui::cursor(d, Point::new(left - 5, y + 4), false)?;
        }
    }
    let bottom = top + header + visible as i32 * ROW + 2;
    divider(d, &area, bottom)?;
    let middle = (left + right) / 2;
    if first > 0 {
        ui::more(d, Point::new(middle, top + line + 1), true)?;
    }
    if first + visible < entries {
        ui::more(d, Point::new(middle, bottom), false)?;
    }
    let list_top = top + header;
    let height = (bottom - 2 - list_top) as u32;
    ui::scrollbar(d, right + 2, list_top, height, (first, visible, entries))?;

    // What the scroll teaches, as in the list; a spell they know, grey,
    // or to master.
    let picked = pick
        .checked_sub(1)
        .and_then(|n| scrolls(inventory, slot).nth(n));
    // One that can't go there: why.
    if picked.is_some_and(|item| !takes(item)) {
        let at = Point::new(left - 1, bottom + 4);
        let width = (right - left + 1) as u32;
        return ui::marquee(
            d,
            "Its dark scroll keeps leaf ones out.",
            at,
            width,
            ticks,
            GREY,
        );
    }
    let Some(skill) = picked.and_then(skills::taught) else {
        return Ok(());
    };
    s.clear();
    let (after, color) = match SKILLS[skill].kind {
        _ if SKILLS[skill].master.is_some() && SKILLS[skill].cast() && stats.learnt[skill] == 1 => {
            ([("", GREY), ("Master", skills::YELLOW)], WHITE)
        }
        _ if SKILLS[skill].cast() && stats.learnt[skill] > 0 => {
            ([("", GREY), ("Known", GREY)], GREY)
        }
        Kind::Gain(growth, gain) => {
            let _ = write!(s, "+{gain}");
            ([(growth.short(), GREY), (s.as_str(), WHITE)], WHITE)
        }
        _ => {
            let _ = write!(s, "{}", SKILLS[skill].mp);
            ([(s.as_str(), WHITE), ("MP", GREY)], WHITE)
        }
    };
    skills::draw_row(
        d,
        (skill, None, stats.starred(skill)),
        color,
        (left - 1, right, bottom + 3),
        after,
    )
}

/// Before changing the piece of `stats` in `slot` with scrolls being
/// learnt or purified in it: those scrolls, with how far along, and
/// whether to go on.
fn draw_gear_warning<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    area: &Rectangle,
    stats: &Stats,
    slot: Slot,
    yes: bool,
) -> Result<(), D::Error> {
    let lines = ["Scrolls will lose", "their progress:"];
    let rows = stats.at_stake(slot).count() as i32;
    let choices = ["Continue", "Cancel"];
    let mut at = ui::ask(d, &lines, rows * (ROW + 1) + 2, choices, area.center(), yes)?;
    at.y += 1;
    for (scroll, progress) in stats.at_stake(slot) {
        skills::crisp(d, ITEMS[scroll].icon, at)?;
        let name = ITEMS[scroll].name;
        let text_at = at + Point::new(14, 0);
        ui::text(d, name, text_at, WHITE)?;
        let width = name.len() as u32 * CHAR.width;
        skills::bar(
            d,
            text_at + Point::new(0, CHAR.height as i32),
            width,
            progress,
        )?;
        at.y += ROW + 1;
    }
    Ok(())
}

/// The gear in the bag that goes in `slot`, the best first: what raises
/// its stat most, the later in the list of items of two the same.
fn fitting(inventory: &[u8], slot: Slot, who: u16) -> impl Iterator<Item = usize> {
    let raise = |item: usize| match ITEMS[item].effect {
        Effect::Equip(s, _, n) if s == slot => Some(n),
        _ => None,
    };
    let mut gear: heapless::Vec<usize, ITEM_COUNT> = owned(inventory)
        .filter(|&item| raise(item).is_some() && ITEMS[item].fits(who))
        .collect();
    gear.sort_unstable_by_key(|&item| core::cmp::Reverse((raise(item), item)));
    gear.into_iter()
}

/// Items the player has that a shop buys.
fn sellable(inventory: &[u8]) -> impl Iterator<Item = usize> + '_ {
    owned(inventory).filter(|&item| ITEMS[item].price.is_some())
}

/// Items the player has at least one of.
pub(crate) fn owned(inventory: &[u8]) -> impl Iterator<Item = usize> + '_ {
    inventory
        .iter()
        .enumerate()
        .filter(|(_, n)| **n > 0)
        .map(|(item, _)| item)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_lines_scroll_from_the_start_for_each_item() {
        let mut menu = Menu::new(None);
        let mut inventory = [0; ITEM_COUNT];
        (inventory[0], inventory[1]) = (1, 1);
        let mut party = [Stats::new(0)];
        let saves = core::array::from_fn(|_| None);
        let mut update = |menu: &mut Menu, pressed| {
            menu.update(pressed, &mut inventory, &mut party, &mut 0, &saves);
        };
        let none = Buttons::default();
        for _ in 0..10 {
            update(&mut menu, none);
        }
        assert_eq!(menu.shown_ticks, 10);
        update(&mut menu, Buttons { down: true, ..none });
        assert_eq!(menu.shown_ticks, 0);
    }

    /// Y opens an item's details, in the bag and in a shop alike; up and
    /// down go through the list with them open, Y or B close them.
    #[test]
    fn y_shows_an_items_details() {
        let (y, b, down) = (
            Buttons {
                y: true,
                ..Buttons::default()
            },
            Buttons {
                b: true,
                ..Buttons::default()
            },
            Buttons {
                down: true,
                ..Buttons::default()
            },
        );
        let mut inventory = [0; ITEM_COUNT];
        let mut party = [Stats::new(0)];
        let saves = core::array::from_fn(|_| None);
        // Nothing in the bag: nothing to show.
        let mut menu = Menu::new(None);
        menu.update(y, &mut inventory, &mut party, &mut 0, &saves);
        assert!(!menu.details);
        inventory[0] = 1;
        inventory[1] = 1;
        menu.update(y, &mut inventory, &mut party, &mut 0, &saves);
        assert!(menu.details);
        menu.update(down, &mut inventory, &mut party, &mut 0, &saves);
        assert_eq!((menu.cursor, menu.details), (1, true));
        // B closes them, not the menu.
        let action = menu.update(b, &mut inventory, &mut party, &mut 0, &saves);
        assert!(!menu.details && !matches!(action, Action::Close));
        static WARES: [(u16, u16); 1] = [(0, 30)];
        let mut shop = Menu::shop(Shop::Gold(&WARES));
        shop.update(y, &mut inventory, &mut party, &mut 0, &saves);
        assert!(shop.details);
        shop.update(y, &mut inventory, &mut party, &mut 0, &saves);
        assert!(!shop.details);
    }

    #[test]
    fn the_card_case_opens_from_the_bag() {
        let none = Buttons::default();
        let mut inventory = [0; ITEM_COUNT];
        inventory[CARD_CASE] = 1;
        let mut party = [Stats::new(0)];
        let saves = core::array::from_fn(|_| None);
        let mut menu = Menu::new(None);
        let mut update = |menu: &mut Menu, pressed| {
            menu.update(pressed, &mut inventory, &mut party, &mut 0, &saves)
        };
        update(&mut menu, Buttons { a: true, ..none });
        assert!(menu.case.is_some());
        // Left and right move around the grid, not between tabs.
        let mut cards = crate::cards::Collection::default();
        cards.add(crate::cards::Card::plain(1));
        cards.add(crate::cards::Card::plain(1));
        let right = Buttons {
            right: true,
            ..none
        };
        assert_eq!(
            menu.case_update(right, &cards),
            Some(Action::Play(Sfx::Cursor))
        );
        assert_eq!(menu.tab, Tab::Items);
        // A kind with two: A shows them, B goes back to the grid.
        let (a, b) = (Buttons { a: true, ..none }, Buttons { b: true, ..none });
        assert_eq!(menu.case_update(a, &cards), Some(Action::Play(Sfx::Open)));
        assert!(menu.case.as_ref().unwrap().browsing());
        assert_eq!(
            menu.case_update(right, &cards),
            Some(Action::Play(Sfx::Cursor))
        );
        assert_eq!(menu.case_update(b, &cards), Some(Action::Play(Sfx::Close)));
        assert!(menu.case.is_some(), "B goes back to the grid");
        assert_eq!(menu.case_update(b, &cards), Some(Action::Play(Sfx::Close)));
        assert!(menu.case.is_none(), "B goes back to the bag");
        assert_eq!(
            update(&mut menu, Buttons { b: true, ..none }),
            Action::Close
        );
    }

    fn press(
        menu: &mut Menu,
        pressed: Buttons,
        inventory: &mut [u8],
        party: &mut [Stats],
    ) -> Action {
        let saves = core::array::from_fn(|_| None);
        menu.update(pressed, inventory, party, &mut 0, &saves)
    }

    fn item(id: &str) -> usize {
        crate::assets::ITEM_IDS
            .iter()
            .position(|&i| i == id)
            .unwrap()
    }

    fn skill(id: &str) -> usize {
        crate::assets::SKILL_IDS
            .iter()
            .position(|&s| s == id)
            .unwrap()
    }

    const NONE: Buttons = Buttons {
        up: false,
        down: false,
        left: false,
        right: false,
        center: false,
        a: false,
        b: false,
        x: false,
        y: false,
        repeat: false,
    };
    const A: Buttons = Buttons { a: true, ..NONE };
    const B: Buttons = Buttons { b: true, ..NONE };
    const Y: Buttons = Buttons { y: true, ..NONE };
    const UP: Buttons = Buttons { up: true, ..NONE };
    const DOWN: Buttons = Buttons { down: true, ..NONE };
    const RIGHT: Buttons = Buttons {
        right: true,
        ..NONE
    };

    /// Card★ in the Skills tab, when there's the MP: A opens the cards to
    /// redeem.
    #[test]
    fn redeeming_from_the_skills() {
        let (mut inventory, mut party) = ([0; ITEM_COUNT], [Stats::new(0)]);
        let star = skill("card-star");
        (party[0].learnt[skill("card")], party[0].mp) = (2, 1);
        let row = party[0].spells().iter().position(|&(s, _)| s == star);
        let mut menu = Menu::new(None);
        menu.tab = Tab::Skills;
        press(&mut menu, A, &mut inventory, &mut party);
        for _ in 0..row.unwrap() {
            press(&mut menu, DOWN, &mut inventory, &mut party);
        }
        let a = press(&mut menu, A, &mut inventory, &mut party);
        assert_eq!(a, Action::Redeem(0, star));
        party[0].mp = 0;
        let a = press(&mut menu, A, &mut inventory, &mut party);
        assert_eq!(a, Action::Play(Sfx::Denied));
    }

    /// Scan★ on the map: beside Scan once it's mastered, and only then;
    /// the picker on it, the plain Scan grey; letting it go is at 0 MP,
    /// even with none left.
    #[test]
    fn scan_star_beside_scan() {
        let (mut inventory, mut party) = ([0; ITEM_COUNT], [Stats::new(0), Stats::new(1)]);
        let (scan, star) = (skill("scan"), skill("scan-star"));
        let spells: &'static [u16] = Box::leak(Box::new([star as u16]));
        static SCROLLS: [u16; 0] = [];
        (party[0].learnt[scan], party[1].learnt[scan]) = (1, 2);
        (party[0].mp, party[1].mp) = (99, 99);
        let knows = |stats: &Stats| stats.spells().iter().any(|&(s, _)| s == star);
        assert!(!knows(&party[0]) && knows(&party[1]));
        assert!(party[1].starred(star) && !party[1].starred(scan));
        let mut menu = Menu::cast(spells, &SCROLLS, &party, Need::Mp);
        assert_eq!(menu.tab, Tab::Cast);
        assert_eq!(
            press(&mut menu, A, &mut inventory, &mut party),
            Action::Cast(1, star)
        );
        party[1].mp = 0;
        let mut menu = Menu::cast(spells, &SCROLLS, &party, Need::Free);
        assert_eq!(
            press(&mut menu, A, &mut inventory, &mut party),
            Action::Cast(1, star)
        );
        press(&mut menu, UP, &mut inventory, &mut party);
        assert_eq!(
            press(&mut menu, A, &mut inventory, &mut party),
            Action::Play(Sfx::Denied),
            "a plain Scan cast"
        );
    }

    /// Casting at something that asks for Rock: on the spells when one can
    /// be cast, beside the Items; only "Use what?" when nobody knows one.
    #[test]
    fn casting_or_a_scroll() {
        let (mut inventory, mut party) = ([0; ITEM_COUNT], [Stats::new(0), Stats::new(1)]);
        static SPELLS: [u16; 1] = [6];
        let (rock, ice) = (skill("rock"), skill("ice"));
        assert_eq!(SPELLS[0] as usize, rock, "rock isn't spell 6");
        static SCROLLS: [u16; 0] = [];
        let menu = Menu::cast(&SPELLS, &SCROLLS, &party, Need::Mp);
        assert_eq!(menu.tabs(&party).as_slice(), [Tab::Use]);
        assert_eq!(menu.tab, Tab::Use);
        // Ice, known but no use here: grey, on the Items to begin with.
        party[1].learnt[ice] = 1;
        let mut menu = Menu::cast(&SPELLS, &SCROLLS, &party, Need::Mp);
        assert_eq!(menu.tabs(&party).as_slice(), [Tab::Cast, Tab::Use]);
        assert_eq!(menu.tab, Tab::Use);
        press(&mut menu, RIGHT, &mut inventory, &mut party);
        assert_eq!(menu.tab, Tab::Cast);
        assert_eq!(
            press(&mut menu, A, &mut inventory, &mut party),
            Action::Play(Sfx::Denied)
        );
        // Rock: there to begin with, cast for its caster's MP.
        party[0].learnt[rock] = 1;
        let mut menu = Menu::cast(&SPELLS, &SCROLLS, &party, Need::Mp);
        assert_eq!(menu.tab, Tab::Cast);
        assert_eq!(
            press(&mut menu, A, &mut inventory, &mut party),
            Action::Cast(0, rock)
        );
        party[0].mp = 0;
        assert_eq!(
            press(&mut menu, A, &mut inventory, &mut party),
            Action::Play(Sfx::Denied)
        );
        assert_eq!(
            press(&mut menu, B, &mut inventory, &mut party),
            Action::Picked(None)
        );
    }

    /// Gear to pick from comes best first.
    #[test]
    fn the_best_gear_first() {
        let mut inventory = [0; ITEM_COUNT];
        for id in ["bo-staff", "sword", "katana", "ninjaku", "big-sword"] {
            inventory[item(id)] = 1;
        }
        let attack = |item: usize| match ITEMS[item].effect {
            Effect::Equip(_, _, n) => n,
            _ => 0,
        };
        let weapons: std::vec::Vec<u16> =
            fitting(&inventory, Slot::Weapon, 0).map(attack).collect();
        assert_eq!(weapons.len(), 5);
        assert!(weapons.is_sorted_by(|a, b| a >= b), "{weapons:?}");
    }

    /// In the Equip tab, under the weapon, its slots: a scroll goes in
    /// one, and taking it out gives it back. The Skills tab is only for
    /// spells.
    #[test]
    fn scrolls_go_in_weapons_in_the_equip_tab() {
        let mut inventory = [0; ITEM_COUNT];
        let mut party = [Stats::new(0)];
        let mut menu = Menu::new(None);
        let (fury, staff) = (item("fury-scroll"), item("bo-staff"));
        inventory[fury] = 1;
        party[0].gear[Slot::Weapon as usize] = Some(staff as u16);
        assert!(!menu.tabs(&party).contains(&Tab::Skills));
        press(&mut menu, RIGHT, &mut inventory, &mut party);
        assert_eq!(menu.tab, Tab::Equip);
        // The slot under the weapon, then the scroll after Remove.
        press(&mut menu, A, &mut inventory, &mut party);
        press(&mut menu, DOWN, &mut inventory, &mut party);
        press(&mut menu, A, &mut inventory, &mut party);
        assert_eq!(menu.scroll_pick, Some(1));
        assert_eq!(
            press(&mut menu, A, &mut inventory, &mut party),
            Action::Play(Sfx::Equip)
        );
        assert_eq!(party[0].scrolls[0].map(|s| s.scroll), Some(fury as u16));
        assert_eq!(inventory[fury], 0);
        // Being learnt: asked first, no by default, and no keeps it.
        party[0].teach(10);
        press(&mut menu, A, &mut inventory, &mut party);
        assert_eq!(menu.confirm, Some((Asking::Reset, false)));
        press(&mut menu, B, &mut inventory, &mut party);
        assert_eq!(menu.scroll_pick, None);
        press(&mut menu, A, &mut inventory, &mut party);
        press(&mut menu, UP, &mut inventory, &mut party);
        press(&mut menu, A, &mut inventory, &mut party);
        assert_eq!(menu.scroll_pick, Some(0), "no other scroll to pick");
        press(&mut menu, A, &mut inventory, &mut party);
        assert_eq!((party[0].scrolls[0], inventory[fury]), (None, 1));
    }

    /// A cursed weapon in the Equip tab: it won't come off, its burned
    /// scroll won't come out (Y says what it does), and leaf scrolls aren't
    /// offered for the other slot.
    #[test]
    fn cursed_in_the_equip_tab() {
        let mut inventory = [0; ITEM_COUNT];
        let mut party = [Stats::new(0)];
        let mut menu = Menu::new(None);
        let (fang, fire, care) = (item("night-fang"), item("fire-scroll"), item("heal-scroll"));
        (inventory[fang], inventory[fire], inventory[care]) = (1, 1, 1);
        party[0].use_item(&mut inventory, fang);
        press(&mut menu, RIGHT, &mut inventory, &mut party);
        assert_eq!(menu.tab, Tab::Equip);
        press(&mut menu, A, &mut inventory, &mut party);
        let denied = Action::Play(Sfx::Denied);
        assert_eq!(press(&mut menu, A, &mut inventory, &mut party), denied);
        assert_eq!(
            (menu.message.as_str(), menu.pick),
            ("It won't come off!", None)
        );
        press(&mut menu, DOWN, &mut inventory, &mut party);
        assert_eq!(press(&mut menu, A, &mut inventory, &mut party), denied);
        assert_eq!(menu.message.as_str(), "It won't come out.");
        // Y: all about it, as for a scroll that teaches.
        press(&mut menu, Y, &mut inventory, &mut party);
        let blood = item("blood-scroll");
        assert!(menu.details && menu.about == About::Worn(blood));
        let mut does = Message::new();
        ITEMS[blood].write_effect(&mut does);
        assert_eq!(does, "Techs cost 2x MP, in HP");
        press(&mut menu, Y, &mut inventory, &mut party);
        // The other slot: care is there, but grey, and can't go in.
        press(&mut menu, DOWN, &mut inventory, &mut party);
        press(&mut menu, A, &mut inventory, &mut party);
        assert_eq!(scrolls(&inventory, 1).collect::<Vec<_>>(), [fire, care]);
        press(&mut menu, DOWN, &mut inventory, &mut party);
        assert_eq!(menu.scroll_pick, Some(2));
        assert_eq!(press(&mut menu, A, &mut inventory, &mut party), denied);
        assert_eq!((party[0].scrolls[1], menu.scroll_pick), (None, Some(2)));
        press(&mut menu, UP, &mut inventory, &mut party);
        press(&mut menu, A, &mut inventory, &mut party);
        assert_eq!(
            party[0].scrolls[1].map(|s| usize::from(s.scroll)),
            Some(fire)
        );
    }

    /// The Guard Ring has Wall burned in: DEF +6 while it's worn, all its
    /// own; in the Equip tab Wall's under it, and won't come out.
    #[test]
    fn burned_into_an_accessory() {
        let (ring, wall) = (item("guard-ring"), item("wall-scroll"));
        let mut message = Message::new();
        ITEMS[ring].write_effect(&mut message);
        assert_eq!(message, "Accessory DEF +6");
        let mut inventory = [0; ITEM_COUNT];
        let mut party = [Stats::new(0)];
        let defense = party[0].get(Stat::Defense);
        inventory[ring] = 1;
        party[0].use_item(&mut inventory, ring);
        assert_eq!(party[0].get(Stat::Defense), defense + 6);
        let rows = equip_rows(&party[0]);
        let under = rows.iter().position(|&r| matches!(r, EquipRow::Burned(..)));
        assert_eq!(burned_on(&party[0], rows[under.unwrap()]), Some(wall));
        let mut menu = Menu::new(None);
        press(&mut menu, RIGHT, &mut inventory, &mut party);
        press(&mut menu, A, &mut inventory, &mut party);
        for _ in 0..under.unwrap() {
            press(&mut menu, DOWN, &mut inventory, &mut party);
        }
        let denied = Action::Play(Sfx::Denied);
        assert_eq!(press(&mut menu, A, &mut inventory, &mut party), denied);
        assert_eq!(menu.message.as_str(), "It won't come out.");
        // Y: all about Wall, as in a weapon's slot, but lent.
        press(&mut menu, Y, &mut inventory, &mut party);
        assert!(menu.details && menu.about == About::Lent(wall));
        press(&mut menu, Y, &mut inventory, &mut party);
        // On the ring itself: all about it.
        press(&mut menu, UP, &mut inventory, &mut party);
        press(&mut menu, Y, &mut inventory, &mut party);
        assert!(menu.details && menu.about == About::Gear(ring));
        press(&mut menu, B, &mut inventory, &mut party);
        // Off, it's gone.
        party[0].unequip(&mut inventory, Slot::Accessory);
        assert_eq!(party[0].get(Stat::Defense), defense);
    }

    /// Bad gear: the Iron Anklet's Wall and Sloth, DEF +6 and SPD -3, both
    /// under it; Y on Sloth, what it does and what it purifies into.
    #[test]
    fn bad_gear_in_the_equip_tab() {
        let (anklet, wall, sloth) = (
            item("iron-anklet"),
            item("wall-scroll"),
            item("sloth-scroll"),
        );
        let mut message = Message::new();
        ITEMS[anklet].write_effect(&mut message);
        assert_eq!(message, "DEF +6, SPD -3");
        message.clear();
        ITEMS[sloth].write_effect(&mut message);
        assert_eq!(message, "SPD -3");
        message.clear();
        ITEMS[item("leak-scroll")].write_effect(&mut message);
        assert_eq!(message, "1/3 turns: -1 MP");
        let mut inventory = [0; ITEM_COUNT];
        let mut party = [Stats::new(0)];
        let (defense, speed) = (party[0].get(Stat::Defense), party[0].get(Stat::Speed));
        inventory[anklet] = 1;
        party[0].use_item(&mut inventory, anklet);
        assert_eq!(party[0].get(Stat::Defense), defense + 6);
        assert_eq!(party[0].get(Stat::Speed), speed - 3);
        assert_eq!(party[0].leak(), None);
        let rows = equip_rows(&party[0]);
        let burned: Vec<_> = rows
            .iter()
            .filter_map(|&r| burned_on(&party[0], r))
            .collect();
        assert_eq!(burned, [wall, sloth]);
        let mut menu = Menu::new(None);
        press(&mut menu, RIGHT, &mut inventory, &mut party);
        press(&mut menu, A, &mut inventory, &mut party);
        let under = rows
            .iter()
            .rposition(|&r| matches!(r, EquipRow::Burned(..)));
        for _ in 0..under.unwrap() {
            press(&mut menu, DOWN, &mut inventory, &mut party);
        }
        press(&mut menu, Y, &mut inventory, &mut party);
        assert!(menu.details && menu.about == About::Worn(sloth));
        assert_eq!(ITEMS[sloth].purifies, Some(item("haste-scroll") as u16));
        // The Brawl Band's Leak.
        let band = item("brawl-band");
        inventory[band] = 1;
        party[0].use_item(&mut inventory, band);
        assert_eq!(party[0].leak(), Some(3));
    }

    /// The Sea Kimono, for girls: not among a boy's armor to put on, and
    /// he's told so from the bag; a girl wears it.
    #[test]
    fn gear_for_girls() {
        let kimono = item("sea-kimono");
        let mut inventory = [0; ITEM_COUNT];
        inventory[kimono] = 1;
        let mut hero = Stats::new(0);
        assert_eq!(fitting(&inventory, Slot::Armor, 0).count(), 0);
        assert_eq!(
            hero.use_item(&mut inventory, kimono),
            "Only girls can wear it."
        );
        let rin = crate::assets::CHARACTERS
            .iter()
            .position(|c| c.name == "Rin");
        let mut rin = Stats::new(rin.unwrap() as u16);
        assert_eq!(fitting(&inventory, Slot::Armor, rin.character).count(), 1);
        rin.use_item(&mut inventory, kimono);
        assert_eq!(rin.worn(Slot::Armor), Some(kimono));
    }

    /// A picker reaches from the top of the tabs' text, where they're drawn,
    /// to a little past the menu's bottom border, on the whole screen.
    #[test]
    fn pickers_are_tall() {
        // As `window` on the 120 by 120 screen.
        let menu = Rectangle::new(Point::new(2, 2), Size::new(116, 116));
        let area = picker(&menu);
        assert_eq!(area.top_left.y, menu.top_left.y + 5);
        let (bottom, end) = (
            menu.bottom_right().unwrap().y,
            area.bottom_right().unwrap().y,
        );
        assert_eq!((end - bottom, end), (2, 119));
    }

    /// The Fishing Rod, the Hero's only: worn, a slot for bait, the bait
    /// in the bag to choose from, which stays in the bag but the one put
    /// in; others can't put it on, nor see it among their gear.
    #[test]
    fn a_rod_with_a_slot_for_bait() {
        let (rod, worms, shrimp) = (item("fishing-rod"), item("worms"), item("shrimp"));
        let mut message = Message::new();
        ITEMS[rod].write_effect(&mut message);
        assert_eq!(message, "Bait in its slot, Hero only");
        let mut inventory = [0; ITEM_COUNT];
        (inventory[rod], inventory[worms], inventory[shrimp]) = (1, 5, 3);
        inventory[item("apple")] = 1;
        let rin = crate::assets::CHARACTERS
            .iter()
            .position(|c| c.name == "Rin");
        let mut rin = Stats::new(rin.unwrap() as u16);
        assert!(fitting(&inventory, Slot::Accessory, rin.character).all(|i| i != rod));
        assert_eq!(rin.use_item(&mut inventory, rod), "Only Hero can wear it.");
        assert_eq!(inventory[rod], 1);
        let mut hero = Stats::new(0);
        assert!(fitting(&inventory, Slot::Accessory, 0).any(|i| i == rod));
        hero.use_item(&mut inventory, rod);
        assert_eq!(charm_slot(&hero), BAIT);
        assert_eq!(equip_rows(&hero).last(), Some(&EquipRow::Charm));
        let baits: Vec<usize> = scrolls(&inventory, BAIT).collect();
        assert!(baits.contains(&worms) && baits.contains(&shrimp) && baits.len() == 2);
        hero.purify(&mut inventory, Some(shrimp));
        assert_eq!(hero.charm.map(|c| usize::from(c.scroll)), Some(shrimp));
        assert_eq!(inventory[shrimp], 2, "the one in the slot");
        assert_eq!(hero.cleanse(9999), None, "bait isn't purified");
    }

    /// The Lotus Charm's slot, under it: A lists only bad scrolls; one in,
    /// its penalty's on, its bar under it, and Y says how much is left.
    /// Taking it out, or the charm off, once begun: asked first.
    #[test]
    fn the_charm_in_the_equip_tab() {
        let (charm, sloth, leak) = (
            item("lotus-charm"),
            item("sloth-scroll"),
            item("leak-scroll"),
        );
        let mut message = Message::new();
        ITEMS[charm].write_effect(&mut message);
        assert_eq!(message, "Purifies bad scrolls");
        let mut inventory = [0; ITEM_COUNT];
        (inventory[charm], inventory[sloth], inventory[leak]) = (1, 1, 1);
        inventory[item("fire-scroll")] = 1;
        let mut party = [Stats::new(0)];
        let speed = party[0].get(Stat::Speed);
        party[0].use_item(&mut inventory, charm);
        let rows = equip_rows(&party[0]);
        assert_eq!(rows.last(), Some(&EquipRow::Charm));
        assert_eq!(
            scrolls(&inventory, CHARM).collect::<Vec<_>>(),
            [leak, sloth]
        );
        // The Ink Charm's slot: the Empty Scroll only.
        let ink = item("ink-charm");
        let empty = item("empty-scroll");
        (inventory[ink], inventory[empty]) = (1, 1);
        let mut other = Stats::new(0);
        other.use_item(&mut inventory, ink);
        assert_eq!(charm_slot(&other), CATCHER);
        assert_eq!(charm_slot(&party[0]), CHARM);
        assert_eq!(scrolls(&inventory, CATCHER).collect::<Vec<_>>(), [empty]);
        assert!(!scrolls(&inventory, CHARM).any(|i| i == empty));
        other.purify(&mut inventory, Some(empty));
        assert!(other.catching() && other.purifying().is_none());
        assert_eq!(other.cleanse(9999), None, "an Empty Scroll isn't purified");
        assert!(other.catching());
        let mut menu = Menu::new(None);
        press(&mut menu, RIGHT, &mut inventory, &mut party);
        press(&mut menu, A, &mut inventory, &mut party);
        for _ in 1..rows.len() {
            press(&mut menu, DOWN, &mut inventory, &mut party);
        }
        press(&mut menu, A, &mut inventory, &mut party);
        assert_eq!(menu.scroll_pick, Some(1));
        press(&mut menu, DOWN, &mut inventory, &mut party);
        press(&mut menu, A, &mut inventory, &mut party);
        let had = party[0].charm.map(|c| usize::from(c.scroll));
        assert_eq!((had, inventory[sloth]), (Some(sloth), 0));
        assert_eq!(party[0].get(Stat::Speed), speed - 3);
        press(&mut menu, Y, &mut inventory, &mut party);
        assert!(menu.details && menu.about == About::Charm);
        let (_, left) = party[0].purifying().unwrap();
        assert_eq!(left.ap, skills::purify_needed(sloth));
        press(&mut menu, Y, &mut inventory, &mut party);
        // Begun: taking it out, or the charm off, asked first.
        party[0].charm.as_mut().unwrap().ap = 5;
        assert_eq!(party[0].purifying().unwrap().1.ap, left.needed - 5);
        press(&mut menu, A, &mut inventory, &mut party);
        assert_eq!(menu.confirm, Some((Asking::Reset, false)));
        press(&mut menu, B, &mut inventory, &mut party);
        press(&mut menu, UP, &mut inventory, &mut party);
        press(&mut menu, A, &mut inventory, &mut party);
        assert_eq!(menu.confirm, Some((Asking::Gear(Slot::Accessory), false)));
        // Off, the scroll's back in the bag, its penalty gone.
        party[0].unequip(&mut inventory, Slot::Accessory);
        assert_eq!((party[0].charm, inventory[sloth]), (None, 1));
        assert_eq!(party[0].get(Stat::Speed), speed);
    }

    /// The Skills tab lists the doubles too, after a section for whom
    /// they're with; they're for battles, so A does nothing with them, but
    /// Y shows all about them.
    #[test]
    fn doubles_in_the_skills_tab() {
        let mut inventory = [0; ITEM_COUNT];
        let mut party = [Stats::new(0), Stats::new(1)];
        party[0].learnt[skill("fire")] = 1;
        party[1].learnt[skill("passing-cut")] = 1;
        let lines = skill_lines(&party, 0);
        let double = |l: &SkillLine| matches!(l, SkillLine::Double(..));
        let doubles = lines.iter().filter(|l| double(l)).count();
        assert!(doubles > 0);
        assert!(matches!(lines[1], SkillLine::With(1)), "{lines:?}");
        let mut menu = Menu::new(None);
        press(&mut menu, RIGHT, &mut inventory, &mut party);
        press(&mut menu, RIGHT, &mut inventory, &mut party);
        press(&mut menu, A, &mut inventory, &mut party);
        press(&mut menu, DOWN, &mut inventory, &mut party);
        assert_eq!(menu.skill_row, Some(1), "past the section, on the double");
        assert_eq!(
            press(&mut menu, A, &mut inventory, &mut party),
            Action::Play(Sfx::Denied)
        );
        press(&mut menu, Y, &mut inventory, &mut party);
        assert!(menu.details);
        assert!(
            matches!(menu.about, About::Double(d, _) if matches!(SKILLS[d].kind, Kind::Double { .. }))
        );
    }

    /// A double one can do with either of two others is listed with
    /// each, in the Skills tab and in battle.
    #[test]
    fn a_double_with_each_partner() {
        let mut party = crate::items::Party::new();
        for c in 0..3 {
            let _ = party.push(Stats::new(c));
        }
        party[0].learnt[skill("fire")] = 1;
        party[1].learnt[skill("passing-cut")] = 1;
        party[2].learnt[skill("passing-cut")] = 1;
        let lines = skill_lines(&party, 0);
        let with = |p: usize| {
            lines
                .iter()
                .any(|l| matches!(l, SkillLine::Double(_, w) if *w == p))
        };
        assert!(with(1) && with(2), "{lines:?}");
        let listed = crate::battle::skill_list(&party, 0);
        let partners: std::vec::Vec<usize> = listed.iter().filter_map(|&(.., w)| w).collect();
        assert!(partners.contains(&1) && partners.contains(&2), "{listed:?}");
    }

    /// In the Equip tab's list left and right go to the others in the
    /// party, the cursor kept on what they have; Y on a scroll shows all
    /// about it, B closes that, then leaves the list.
    #[test]
    fn the_equip_tab_goes_through_the_party() {
        let mut inventory = [0; ITEM_COUNT];
        let mut party = [Stats::new(0), Stats::new(1)];
        let (fire, staff) = (item("fire-scroll"), item("bo-staff"));
        party[0].gear[Slot::Weapon as usize] = Some(staff as u16);
        inventory[fire] = 1;
        party[0].socket(&mut inventory, 1, Some(fire));
        let mut menu = Menu::new(None);
        press(&mut menu, RIGHT, &mut inventory, &mut party);
        press(&mut menu, A, &mut inventory, &mut party);
        for _ in 0..2 {
            press(&mut menu, DOWN, &mut inventory, &mut party);
        }
        assert_eq!(menu.equip_slot(&party), Some(1));
        assert_eq!(
            press(&mut menu, Y, &mut inventory, &mut party),
            Action::Play(Sfx::Open)
        );
        assert!(menu.details && menu.about == About::Slot(1));
        press(&mut menu, B, &mut inventory, &mut party);
        assert!(!menu.details);
        // Rin has no weapon with slots: gear only, the cursor on the last.
        press(&mut menu, RIGHT, &mut inventory, &mut party);
        assert_eq!(menu.member, 1);
        let rows = equip_rows(&party[1]).len();
        assert_eq!(menu.equip_row, Some(2.min(rows - 1)));
        press(&mut menu, B, &mut inventory, &mut party);
        assert_eq!((menu.equip_row, menu.tab), (None, Tab::Equip));
    }

    /// Changing a scroll mastering a skill asks first too, once it's
    /// begun: not before its uses have done anything.
    #[test]
    fn changing_a_scroll_mastering_asks() {
        let mut inventory = [0; ITEM_COUNT];
        let mut party = [Stats::new(0)];
        let (fire, scroll, staff) = (skill("fire"), item("fire-scroll"), item("bo-staff"));
        party[0].learnt[fire] = 1;
        party[0].gear[Slot::Weapon as usize] = Some(staff as u16);
        inventory[scroll] = 1;
        party[0].socket(&mut inventory, 0, Some(scroll));
        let mut menu = Menu::new(None);
        press(&mut menu, RIGHT, &mut inventory, &mut party);
        assert_eq!(menu.tab, Tab::Equip);
        press(&mut menu, A, &mut inventory, &mut party);
        press(&mut menu, DOWN, &mut inventory, &mut party);
        press(&mut menu, A, &mut inventory, &mut party);
        assert_eq!(
            (menu.confirm, menu.scroll_pick.is_some()),
            (None, true),
            "not begun"
        );
        press(&mut menu, B, &mut inventory, &mut party);
        party[0].practise(fire, 5);
        press(&mut menu, A, &mut inventory, &mut party);
        assert_eq!(menu.confirm, Some((Asking::Reset, false)));
    }

    /// Y on a skill shows all about it, scrolling once that's taller than
    /// the menu; B or Y closes it.
    #[test]
    fn skill_details() {
        use embedded_graphics::mock_display::MockDisplay;
        let mut inventory = [0; ITEM_COUNT];
        let mut party = [Stats::new(0), Stats::new(1)];
        party[0].learnt[skill("fire")] = 1;
        party[1].learnt[skill("passing-cut")] = 1;
        let mut menu = Menu::new(None);
        press(&mut menu, RIGHT, &mut inventory, &mut party);
        press(&mut menu, RIGHT, &mut inventory, &mut party);
        press(&mut menu, A, &mut inventory, &mut party);
        assert_eq!(
            press(&mut menu, Y, &mut inventory, &mut party),
            Action::Play(Sfx::Open)
        );
        // Too small a screen for all of it.
        let mut d = MockDisplay::<Rgb565>::new();
        d.set_allow_out_of_bounds_drawing(true);
        d.set_allow_overdraw(true);
        let saves = core::array::from_fn(|_| None);
        let cards = crate::cards::Collection::default();
        menu.draw(&mut d, &inventory, &cards, &party, 0, &saves)
            .unwrap();
        let most = menu.details_most.get();
        assert!(most > 0);
        for _ in 0..most + 2 {
            press(&mut menu, DOWN, &mut inventory, &mut party);
        }
        assert_eq!(menu.details_first, most, "no further than the last line");
        assert_eq!(
            press(&mut menu, UP, &mut inventory, &mut party),
            Action::Play(Sfx::Cursor)
        );
        assert_eq!(
            press(&mut menu, B, &mut inventory, &mut party),
            Action::Play(Sfx::Close)
        );
        assert!(!menu.details);
        assert_eq!(menu.tab, Tab::Skills);
    }

    /// Heal, once known, can be used from the Skills tab.
    #[test]
    fn healing_from_the_skills_tab() {
        let mut inventory = [0; ITEM_COUNT];
        let mut party = [Stats::new(0), Stats::new(1)];
        let heal = skill("heal");
        party[0].learnt[heal] = 1;
        party[1].hp = 1;
        let mp = party[0].mp;
        let mut menu = Menu::new(None);
        press(&mut menu, RIGHT, &mut inventory, &mut party);
        press(&mut menu, RIGHT, &mut inventory, &mut party);
        assert_eq!(menu.tab, Tab::Skills, "Skills for who knows one");
        press(&mut menu, A, &mut inventory, &mut party);
        assert_eq!(
            press(&mut menu, A, &mut inventory, &mut party),
            Action::Play(Sfx::Open)
        );
        press(&mut menu, DOWN, &mut inventory, &mut party);
        assert_eq!(
            press(&mut menu, A, &mut inventory, &mut party),
            Action::Play(Sfx::Heal)
        );
        assert_eq!(party[0].mp, mp - SKILLS[heal].mp);
        assert!(party[1].hp > 1);
    }

    /// Care mastered beside Care heals everyone from the Skills tab too,
    /// those standing, for its MP once; not when everyone's HP is full.
    #[test]
    fn healing_everyone_from_the_skills_tab() {
        let mut inventory = [0; ITEM_COUNT];
        let mut party = [Stats::new(0), Stats::new(1)];
        let (heal, all) = (skill("heal"), skill("heal*"));
        party[0].learnt[heal] = 2;
        (party[0].mp, party[0].hp, party[1].hp) = (30, 1, 1);
        let mut menu = Menu::new(None);
        press(&mut menu, RIGHT, &mut inventory, &mut party);
        press(&mut menu, RIGHT, &mut inventory, &mut party);
        press(&mut menu, A, &mut inventory, &mut party);
        press(&mut menu, DOWN, &mut inventory, &mut party);
        assert_eq!(
            press(&mut menu, A, &mut inventory, &mut party),
            Action::Play(Sfx::Open)
        );
        press(&mut menu, DOWN, &mut inventory, &mut party);
        assert_eq!(menu.target, Some(0), "choosing one");
        assert_eq!(
            press(&mut menu, A, &mut inventory, &mut party),
            Action::Play(Sfx::Heal)
        );
        assert_eq!(party[0].mp, 30 - SKILLS[all].mp);
        assert!(party[0].hp > 1 && party[1].hp > 1, "not everyone healed");
        for stats in &mut party {
            stats.hp = stats.max_hp;
        }
        assert_eq!(
            press(&mut menu, A, &mut inventory, &mut party),
            Action::Play(Sfx::Denied)
        );
    }

    /// Changing a weapon with scrolls being learnt in it, in the Equip tab:
    /// asked first; going on takes them out, progress lost.
    #[test]
    fn changing_a_weapon_with_scrolls_learning_asks() {
        let mut inventory = [0; ITEM_COUNT];
        let mut party = [Stats::new(0)];
        let (wall, staff) = (item("wall-scroll"), item("bo-staff"));
        party[0].gear[Slot::Weapon as usize] = Some(staff as u16);
        inventory[wall] = 1;
        party[0].socket(&mut inventory, 0, Some(wall));
        party[0].teach(20);
        let defense = party[0].defense;
        let mut menu = Menu::new(None);
        press(&mut menu, RIGHT, &mut inventory, &mut party);
        assert_eq!(menu.tab, Tab::Equip);
        press(&mut menu, A, &mut inventory, &mut party);
        press(&mut menu, A, &mut inventory, &mut party);
        assert_eq!(menu.confirm, Some((Asking::Gear(Slot::Weapon), false)));
        press(&mut menu, UP, &mut inventory, &mut party);
        press(&mut menu, A, &mut inventory, &mut party);
        assert_eq!(menu.pick, Some(0), "nothing else to wield");
        press(&mut menu, A, &mut inventory, &mut party);
        assert_eq!(
            (party[0].worn(Slot::Weapon), party[0].scrolls[0]),
            (None, None)
        );
        assert_eq!(inventory[wall], 1);
        assert!(party[0].defense < defense, "the gain so far went with it");
    }
}
