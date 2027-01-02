//! The Equip tab: gear put on and taken off, scrolls in its slots.

use super::*;

impl Menu {
    /// The weapon slot with the cursor in the Equip tab, if it's on one,
    /// or [`CHARM`].
    pub(super) fn equip_slot(&self, party: &[Stats]) -> Option<usize> {
        let stats = party.get(self.member)?;
        match equip_rows(stats, self.has_runes).get(self.equip_row?) {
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
    pub(super) fn choose_equip(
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
        let last = |member: usize| {
            equip_rows(&party[member], self.has_runes)
                .len()
                .saturating_sub(1)
        };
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
        let rows = equip_rows(stats, self.has_runes);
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
                (self.details, self.scrolled, self.about) = (true, Scrolled::default(), about);
                Action::Play(Sfx::Open)
            }
            EquipRow::Gear(slot) if pressed.y => match stats.worn(SLOTS[slot]) {
                Some(item) => {
                    (self.details, self.about) = (true, About::Gear(item));
                    Action::Play(Sfx::Open)
                }
                None => Action::None,
            },
            EquipRow::Gear(slot)
                if pressed.a
                    && let Some(why) = stats.clings(SLOTS[slot]) =>
            {
                self.say(format_args!("{why}"));
                Action::Play(Sfx::Denied)
            }
            EquipRow::Scroll(n)
                if pressed.y
                    && let Some(slot) = stats.scrolls[n] =>
            {
                let about = match stats.laid(n) {
                    _ if stats.stuck(n) || stats.waiting(Slot::Weapon, n) => {
                        About::Worn(slot.scroll.into())
                    }
                    Some(laid) if laid.skill().is_none() => About::Does(Slot::Weapon, n),
                    _ => About::Slot(n),
                };
                (self.details, self.scrolled, self.about) = (true, Scrolled::default(), about);
                Action::Play(Sfx::Open)
            }
            EquipRow::Scroll(n) if pressed.a && stats.stuck(n) => {
                self.say(format_args!("{}", items::STUCK));
                Action::Play(Sfx::Denied)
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
            EquipRow::Runes(slot)
                if pressed.y
                    && let Some(laid) = stats.piece(SLOTS[slot])
                    && laid.worn().is_some() =>
            {
                // After the burned in ones.
                let n = stats.boards(SLOTS[slot]) - 1;
                (self.details, self.about) = (true, About::Does(SLOTS[slot], n));
                Action::Play(Sfx::Open)
            }
            EquipRow::Board(slot) | EquipRow::Runes(slot) if pressed.a => {
                self.boards = Some(Boards::new(SLOTS[slot], inventory, stats));
                Action::Play(Sfx::Open)
            }
            // The charm's: Y all about what's in it, A what to put there.
            EquipRow::Charm
                if pressed.y
                    && let Some(slot) = stats.charm =>
            {
                let about = About::Worn(slot.scroll.into());
                (self.details, self.scrolled, self.about) = (true, Scrolled::default(), about);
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
                    let any = fitting(inventory, SLOTS[slot], stats).next().is_some();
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
    pub(super) fn choose_scroll(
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
            self.scroll_pick = None;
            let Some(stats) = party.get_mut(self.member) else {
                return Action::None;
            };
            if slot >= CHARM {
                stats.purify(inventory, scroll);
            } else if scroll.is_some_and(|scroll| stats.refuses(scroll)) {
                self.message = stats.refusal(self.dice);
                self.message_ticks = self.message_lasts();
                return Action::Play(Sfx::Denied);
            } else {
                stats.socket(inventory, slot, scroll);
            }
            // One that wasn't known has a name in its row now; a bad one is
            // there for a while.
            if slot < CHARM && stats.stuck(slot) {
                self.say(format_args!("{}", items::STUCK));
                return Action::Play(Sfx::Denied);
            }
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

    /// What to wear in `slot`: up and down choose, A puts it on or, on
    /// Remove, takes off what's there; B goes back.
    pub(super) fn choose_gear(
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
        let chosen = ui::step(pick, pressed, 1 + fitting(inventory, slot, stats).count());
        self.pick = Some(chosen);
        if pressed.a {
            let sound = match chosen.checked_sub(1) {
                None if stats.unequip(inventory, slot) => Sfx::Close,
                None => return Action::Play(Sfx::Denied),
                Some(n) => {
                    let item = fitting(inventory, slot, stats).nth(n);
                    match item {
                        Some(item) if stats.refuses(item) => {
                            self.message = stats.refusal(self.dice);
                            self.message_ticks = self.message_lasts();
                            Sfx::Denied
                        }
                        // A cursed one says so, an unknown one what it is.
                        Some(item) if items::cursed(item) || items::known(item) != item => {
                            self.message = stats.use_item(inventory, item);
                            self.message_ticks = self.message_lasts();
                            match items::cursed(items::known(item)) {
                                true => Sfx::Curse,
                                false => Sfx::Equip,
                            }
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
}

/// A row of the Equip tab: a piece of gear (its slot in [`SLOTS`]), or one
/// of the weapon's slots for scrolls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EquipRow {
    Gear(usize),
    Scroll(usize),
    /// The boards of the piece in slot `.0`, under it: to lay runes on, or only to
    /// look at.
    Board(usize),
    /// The runes on the board of the piece in slot `.0`, not a weapon.
    Runes(usize),
    /// The nth scroll burned into the piece in slot `.0`, not a weapon.
    Burned(usize, usize),
    /// The accessory's slot to purify a bad scroll in, the Lotus Charm's.
    Charm,
}

/// Their accessory's slot, in the scroll picker: [`CHARM`] or [`BAIT`].
pub(super) fn charm_slot(stats: &Stats) -> usize {
    match stats.worn(Slot::Accessory).map(|item| &ITEMS[item]) {
        Some(def) if def.rod => BAIT,
        _ => CHARM,
    }
}

/// The rows of the Equip tab for one of the party: each piece of gear,
/// the weapon's slots under it, and their boards if they're `has_runes`, with the
/// Runes; and an accessory's burned scrolls, or its slot to purify in.
pub(super) fn equip_rows(
    stats: &Stats,
    has_runes: bool,
) -> heapless::Vec<EquipRow, { 2 * SLOTS.len() + 2 * skills::MAX_SLOTS + 3 }> {
    let mut rows = heapless::Vec::new();
    for (slot, &kind) in SLOTS.iter().enumerate() {
        let _ = rows.push(EquipRow::Gear(slot));
        let burned = stats.worn(kind).map_or(0, |item| ITEMS[item].burned.len());
        match kind {
            Slot::Weapon => {
                rows.extend((0..stats.slots()).map(EquipRow::Scroll));
            }
            _ => {
                rows.extend((0..burned).map(|n| EquipRow::Burned(slot, n)));
                let runes = has_runes && stats.lays(kind);
                rows.extend(runes.then_some(EquipRow::Runes(slot)));
            }
        }
        let boards = has_runes && stats.boards(kind) > 0;
        rows.extend(boards.then_some(EquipRow::Board(slot)));
        if kind == Slot::Accessory && stats.purifies() {
            let _ = rows.push(EquipRow::Charm);
        }
    }
    rows
}

/// The scroll burned in on `row` of the Equip tab, if it's one.
pub(super) fn burned_on(stats: &Stats, row: EquipRow) -> Option<usize> {
    match row {
        EquipRow::Scroll(n) if stats.burned(n) => stats.scrolls[n].map(|s| usize::from(s.scroll)),
        EquipRow::Burned(slot, n) => {
            let item = stats.worn(SLOTS[slot])?;
            ITEMS[item].burned.get(n).map(|&scroll| usize::from(scroll))
        }
        _ => None,
    }
}

/// The scrolls in the bag for weapon slot `slot`, those that teach a
/// skill (some may not go in, see [`Stats::takes`]), the Empty Scroll, and, as
/// the list of items ends in them, last those that aren't known; or for
/// [`CHARM`], the bad ones; [`BAIT`], bait.
pub(super) fn scrolls(inventory: &[u8], slot: usize) -> impl Iterator<Item = usize> + '_ {
    owned(inventory).filter(move |&item| match slot {
        CHARM => ITEMS[item].bad.is_some(),
        BAIT => ITEMS[item].bait.is_some(),
        _ => {
            let unknown = ITEMS[item].effect == Effect::Scroll && ITEMS[item].unknown.is_some();
            unknown || ITEMS[item].empty || skills::taught(item).is_some()
        }
    })
}

/// The gear in the bag that goes in `slot`, the best first: what raises
/// its stat most, the later in the list of items of two the same; those
/// that aren't known last.
pub(super) fn fitting(inventory: &[u8], slot: Slot, who: &Stats) -> impl Iterator<Item = usize> {
    let raise = |item: usize| match ITEMS[item].effect {
        Effect::Equip(s, _, n) if s == slot => Some(n),
        _ => None,
    };
    let mut gear: heapless::Vec<usize, ITEM_COUNT> = owned(inventory)
        .filter(|&item| raise(item).is_some() && ITEMS[item].fits(who))
        .collect();
    gear.sort_unstable_by_key(|&item| {
        core::cmp::Reverse((ITEMS[item].unknown.is_none(), raise(item), item))
    });
    gear.into_iter()
}
