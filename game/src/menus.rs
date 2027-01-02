//! What opens over the map and takes the buttons till it's closed: the
//! menu, shops, the Cards; and what's chosen there.

use core::fmt::Write as _;

use crate::{
    Buttons, Game, Note, Opens,
    assets::{self, Sfx, Use},
    battle::Strike,
    case::{self, Lesson},
    fishing::log,
    flute,
    items::Gain,
    journal,
    listing::Done,
    menu::{self, Action, Menu},
    npc::{self, CastAt, Fight, Pick},
    save::Slots,
    skills::{self, Kind},
};

impl Game {
    /// The menu as it is here.
    fn new_menu(&self) -> Menu {
        let slots = self.map.safe().then(|| Slots::save(&self.saves, self.slot));
        let mut menu = Menu::new(slots);
        menu.escape = self.map.exit().is_some();
        menu.journal = journal::Page::new(self.journal.clone());
        menu.log = log::Page::new(self.log.clone());
        menu.unseen = self.unseen;
        menu.ahead = self.skills_ahead();
        menu
    }

    /// What can be cast from the Skills tab: what Y would have to choose
    /// from here, at a monster sneaked up on, or what's ahead.
    fn skills_ahead(&self) -> menu::Ahead {
        if let Some((_, monster)) = self.monster_ahead() {
            let no_card = self.no_card(monster).is_some();
            let mut ahead = menu::Ahead::default();
            for (_, skill) in menu::casts(&self.party, true) {
                let skips = no_card && skills::def(skill).kind == Kind::Card;
                let skill = skills::base(skill) as u16;
                if !skips && !ahead.skills.contains(&skill) {
                    let _ = ahead.skills.push(skill);
                }
            }
            return ahead;
        }
        let Some(Pick::Casting { spells, at, .. }) = self.casting_ahead() else {
            return menu::Ahead::default();
        };
        menu::Ahead {
            skills: self.castable(spells, at),
            need: self.casting_needs(at),
            who: match at {
                CastAt::Npc(npc) => Some((self.npcs[npc].actor, self.npcs[npc].def.name)),
                _ => None,
            },
        }
    }

    /// Those of `spells` of use `at` there: Steal only from someone who has
    /// something.
    fn castable(&self, spells: &[u16], at: CastAt) -> heapless::Vec<u16, { assets::SKILL_COUNT }> {
        let steals = matches!(at, CastAt::Npc(npc) if self.stealable(npc));
        let does = |&&s: &&u16| steals || skills::def(usize::from(s)).kind != Kind::Steal;
        spells.iter().filter(does).copied().collect()
    }

    /// Y where a [`Hint`](assets::Hint) says to use `item`: the bag, on it.
    pub(crate) fn open_bag_at(&mut self, item: usize) {
        let mut menu = self.new_menu();
        menu.point_at(item, &self.inventory);
        self.menu = Some(menu);
        self.play(Sfx::Open);
    }

    /// X: the menu, or the bag on what just came.
    pub(crate) fn open_menu(&mut self) {
        let mut menu = self.new_menu();
        // Just got something: the bag opens on it, and its note, if
        // still up, goes; the cursor shows what came.
        if let Some((opens, _)) = self.recent.take() {
            match opens {
                Opens::Gain(gain) => {
                    // Cards: the Cards open, on the card's kind if it's
                    // one; B back to the bag, on the Cards.
                    let (item, case) = match gain {
                        Gain::Item(item) => (item, None),
                        Gain::Card(card) => (assets::CARD_CASE, Some(case::Case::at(card))),
                        Gain::Cards => (assets::CARD_CASE, Some(case::Case::default())),
                    };
                    menu.point_at(item, &self.inventory);
                    (menu.case, menu.browsed) = (case, true);
                }
                Opens::Errand(n) => menu.show_errand(n),
            }
            if self.notes.front().and_then(Note::opens).is_some() {
                self.notes.pop_front();
                self.note_ticks = 0;
            }
        }
        self.menu = Some(menu);
        self.play(Sfx::Open);
    }

    /// An item's script is over: back to the menu it ran over, as it was; but if
    /// something came of it, in the bag or off to somewhere, the menu's gone at once.
    pub(crate) fn back_to_menu(&mut self) {
        let away = self.transition.is_some() || self.battle.is_some();
        match self.under.take() {
            Some((_, had)) if away || had != self.inventory => {}
            Some((menu, _)) if !self.guest => self.menu = Some(menu),
            under => self.under = under,
        }
    }

    /// The menu open, or a shop, or a choice of something from the bag.
    pub(crate) fn update_menu(&mut self, pressed: Buttons) {
        let mut along = self.along();
        let Some(menu) = &mut self.menu else { return };
        // The snake's shop takes Scales, from the bag.
        let scales = matches!(self.shop, Some(npc::Shop::Scales(..)));
        let mut purse = u32::from(self.inventory[assets::SCALE]);
        let gold = if scales { &mut purse } else { &mut self.gold };
        let inventory = &mut self.inventory;
        menu.dice = self.rng;
        menu.browsed |= pressed.up || pressed.down || pressed.a;
        let before = menu.looking(inventory);
        let action = match menu
            .case_update(pressed, &self.cards)
            .filter(|_| !pressed.x)
            .or_else(|| menu.forge_update(pressed, inventory, &self.cards))
        {
            Some(action) => action,
            None => menu.update(pressed, inventory, &mut along, gold, &self.saves),
        };
        let all = self.party.iter_mut().chain(&mut self.waiting);
        all.zip(along).for_each(|(stats, now)| *stats = now);
        if scales {
            self.inventory[assets::SCALE] = purse as u8;
        }
        self.chosen(action);
        if let Some(menu) = &mut self.menu {
            // Where the cursor was as it moved on, too.
            for gain in [before, menu.looking(&self.inventory)] {
                if let Some(gain) = gain.filter(|_| menu.browsed) {
                    self.unseen.look(gain);
                }
            }
            if !menu.in_items() {
                menu.browsed = false;
                self.unseen.leave();
            }
            menu.unseen = self.unseen;
            // What was looked at in the Log.
            if menu.log.open {
                self.log = menu.log.log.clone();
            }
        }
    }

    /// Does what was chosen in the menu.
    fn chosen(&mut self, action: Action) {
        match action {
            Action::None => {}
            Action::Play(sfx) => self.play(sfx),
            // The cookbook, back to the bag.
            Action::Close if self.menu.as_ref().is_some_and(Menu::reading) => {
                self.open_bag_at(assets::COOKBOOK);
            }
            Action::Read => {
                let dishes = npc::Dishes::cooked(&self.flags);
                self.menu = Some(Menu::book(dishes, false));
                self.play(Sfx::Open);
            }
            Action::Close => {
                (self.menu, self.shop) = (None, None);
                if let Pick::Forging(_) | Pick::Cooking = self.pick {
                    self.pick = Pick::Picked(None);
                }
                self.play(Sfx::Close);
            }
            // The Pan Flute, from Y where it'd do something: no spell
            // for whoever asked, then.
            Action::Picked(Some(assets::PAN_FLUTE))
                if matches!(self.pick, Pick::Casting { .. }) =>
            {
                self.menu = None;
                self.pick = match self.pick {
                    Pick::Casting {
                        at: CastAt::Water(_) | CastAt::Reveal | CastAt::Dispel,
                        ..
                    } => Pick::None,
                    _ => Pick::Picked(None),
                };
                self.flute_up(flute::Flute::new());
            }
            // A scroll, when casting: used up for its spell.
            Action::Picked(Some(item)) if matches!(self.pick, Pick::Casting { .. }) => {
                self.menu = None;
                self.inventory[item] -= 1;
                if let Some(skill) = skills::taught(item) {
                    self.cast_spell(skill, 0);
                }
            }
            // Sneaking up on a monster: no skill after all, or one to
            // strike first with.
            Action::Picked(None) if self.sneaking.is_some() => {
                (self.menu, self.sneaking) = (None, None);
                self.play(Sfx::Close);
            }
            Action::Cast(member, skill) if let Some((npc, monster)) = self.sneaking => {
                (self.menu, self.sneaking) = (None, None);
                self.strike_first(npc, monster, Strike::Skill { member, skill });
            }
            Action::Forge(made, card) => {
                self.menu = None;
                self.pick = Pick::Smithing(made as u16, card);
            }
            Action::Picked(picked) => {
                self.menu = None;
                // Nobody waits for one at water, or for Scan★.
                self.pick = match self.pick {
                    Pick::Casting {
                        at: CastAt::Water(_) | CastAt::Reveal | CastAt::Dispel,
                        ..
                    } => Pick::None,
                    _ => Pick::Picked(picked.map(|item| item as u16)),
                };
                if picked.is_none() {
                    self.play(Sfx::Close);
                }
            }
            // One from the Skills tab, as if from Y.
            Action::CastAhead(member, skill) => {
                self.menu = None;
                match self.monster_ahead() {
                    Some((npc, monster)) => {
                        self.strike_first(npc, monster, Strike::Skill { member, skill });
                    }
                    None => {
                        self.precast = Some((member, skill));
                        self.cast_ahead();
                    }
                }
            }
            // A spell, for its caster's MP.
            Action::Cast(member, skill) => {
                self.menu = None;
                let free = match self.pick {
                    Pick::Casting { at, .. } => self.casting_needs(at).free(skill),
                    _ => false,
                };
                let caster = &mut self.party[member];
                caster.mp -= if free { 0 } else { caster.cost(skill, None) };
                caster.lean_with(skill, skills::CAST_STEP);
                self.cast_spell(skill, member);
            }
            Action::Redeem(member, skill) => {
                self.redeem = Some((member, skill, case::Redeeming::default()));
                self.play(Sfx::Open);
            }
            Action::Save(slot) => self.save_to(slot),
            Action::Delete(slot) => self.delete_save(slot),
            Action::Use(item) => {
                self.under = self.menu.take().map(|menu| (menu, self.inventory));
                if let Some(def) = crate::items::script(item) {
                    self.bring(def);
                }
            }
            Action::Party => {
                self.menu = None;
                self.choose_party();
            }
            Action::Flute => {
                self.menu = None;
                self.flute_up(flute::Flute::new());
            }
            // In a puff of smoke, out of the dungeon.
            Action::Escape(item) => {
                if let Some(exit) = self.map.exit() {
                    self.inventory[item] -= 1;
                    self.menu = None;
                    self.play(Sfx::Door);
                    self.transition = Some((exit, 0));
                }
            }
        }
    }

    /// The fight a script picks, with the NPC it names, if it's there.
    pub(crate) fn start_fight(&mut self) {
        let Fight::Asking { npc, monster, .. } = self.fight else {
            return;
        };
        let there = |n: &npc::Npc| n.def.name == npc && n.present();
        match self.npcs.iter().position(there) {
            Some(i) => self.start_battle(i, monster),
            None => {
                self.bring_back();
                self.fight = Fight::Fought(None);
            }
        }
    }

    /// The list a script opened, till it's closed, or they're off to what
    /// was picked.
    pub(crate) fn update_listing(&mut self, pressed: Buttons) {
        let Some(listing) = &mut self.listing else {
            return;
        };
        let (done, sound) = listing.update(pressed, &mut self.flags);
        if let Some(sfx) = sound {
            self.play(sfx);
        }
        if !matches!(done, Done::Open) {
            self.listing = None;
        }
        if let Done::Go(warp) = done {
            self.transition = Some((warp, 0));
        }
    }

    /// Giving cards away, till the Cards close.
    pub(crate) fn update_giving(&mut self, pressed: Buttons) {
        let Some(give) = &mut self.give else { return };
        let scales = &mut self.inventory[assets::SCALE];
        let (closed, sound) = give.update(pressed, &mut self.cards, scales);
        if let Some(sfx) = sound {
            self.play(sfx);
        }
        if closed {
            (self.give, self.giving) = (None, false);
        }
    }

    /// Teaching a monster, till one's taught, told in a note, or the Cards
    /// close: the script that asked goes on, or ends.
    pub(crate) fn update_teaching(&mut self, pressed: Buttons) {
        let Some(teaching) = &mut self.teaching else {
            return;
        };
        let (lesson, sound) = teaching.update(pressed, &mut self.cards, &mut self.inventory);
        if let Some(sfx) = sound {
            self.play(sfx);
        }
        let scroll = match lesson {
            Lesson::Open => return,
            Lesson::Closed => None,
            Lesson::Taught { card, scroll } => {
                let skill = skills::taught(scroll).map_or_default(|s| skills::def(s).name);
                let mut line = crate::battle::Line::new();
                let _ = write!(line, "{} learnt {skill}!", assets::CARDS[card].name);
                let _ = self.notes.push_back(Note::Line(line, true, None));
                self.play(Sfx::LevelUp);
                Some(scroll as u16)
            }
        };
        self.teaching = None;
        self.pick = Pick::Picked(scroll);
    }

    /// Redeeming cards, for a skill's price each.
    pub(crate) fn update_redeeming(&mut self, pressed: Buttons) {
        let Some((member, skill, redeem)) = &mut self.redeem else {
            return;
        };
        let mut all = self.party.iter_mut().chain(&mut self.waiting);
        let Some(caster) = all.nth(*member) else {
            return;
        };
        let price = caster.price(*skill, None);
        let affords = caster.affords(price);
        let (step, sound) = redeem.update(pressed, &mut self.cards, &mut self.inventory, affords);
        match step {
            case::Step::Open => {}
            case::Step::Closed => self.redeem = None,
            case::Step::Redeemed(_) => caster.pay(price),
        }
        if let Some(sfx) = sound {
            self.play(sfx);
        }
    }

    /// What casting `at` there takes.
    fn casting_needs(&self, at: CastAt) -> menu::Need {
        let steal = (assets::SKILLS.iter()).position(|s| s.kind == Kind::Steal);
        match (at, steal) {
            (CastAt::Dispel, _) => menu::Need::LetGo,
            (CastAt::Npc(npc), Some(steal)) if self.no_tries(npc) => menu::Need::But(steal as u16),
            _ => menu::Need::Mp,
        }
    }

    /// Opens what a script asked for, which waits till it's over: a shop,
    /// the bag to pick from, the Cards, a game of them, a fight, the save
    /// screen.
    pub(crate) fn open_asked(&mut self) {
        // A script opened a shop; it waits until the shop closes. Or it
        // asks for an item, like a door for its key.
        if let Some(wares) = self.shop
            && self.menu.is_none()
        {
            self.menu = Some(Menu::shop(wares));
            self.play(Sfx::Open);
        }
        // Or opens the Cards, to give them away.
        if self.giving && self.give.is_none() {
            self.give = Some(case::Giving::default());
            self.play(Sfx::Open);
        }
        if self.pick == Pick::Teaching && self.teaching.is_none() {
            self.teaching = Some(case::Teaching::new(&self.cards));
            self.play(Sfx::Open);
        }
        self.open_pockets();
        if let Pick::Asking {
            items,
            title,
            pairs,
        } = self.pick
            && self.menu.is_none()
        {
            self.menu = Some(Menu::pick(items, title, pairs));
            self.play(Sfx::Open);
        }
        if let Pick::Forging(wares) = self.pick
            && self.menu.is_none()
        {
            self.menu = Some(Menu::forge(wares, self.cards.counts()));
            self.play(Sfx::Open);
        }
        if self.pick == Pick::Cooking && self.menu.is_none() {
            let dishes = npc::Dishes::cooked(&self.flags);
            self.menu = Some(Menu::book(dishes, true));
            self.play(Sfx::Open);
        }
        if let Pick::Casting {
            spells,
            scrolls,
            at,
        } = self.pick
            && self.menu.is_none()
            && self.spell_fx.is_none()
        {
            let spells = self.castable(spells, at);
            // Chosen already, in the Skills tab.
            if let Some((member, skill)) = self.precast.take()
                && spells.contains(&(skills::base(skill) as u16))
            {
                self.chosen(Action::Cast(member, skill));
                return;
            }
            let need = self.casting_needs(at);
            let mut menu = Menu::cast(&spells, scrolls, &self.party, need);
            menu.also = self.flute_useful().then_some(assets::PAN_FLUTE);
            if let Some(Use::Spell(spell)) = self.hint() {
                menu.point_at_spell(spell, &self.party);
            }
            self.menu = Some(menu);
            self.play(Sfx::Open);
        }
        if let Fight::Cards { .. } = self.fight
            && self.duel.is_none()
        {
            self.deal();
            return;
        }
        if let Fight::Dice {
            levels,
            each,
            lesson,
            who,
        } = self.fight
            && self.dice.is_none()
        {
            // The best there is, if the player's beaten better ones.
            let level = levels.get(usize::from(self.dice_level)).or(levels.last());
            if let Some(&level) = level {
                let face = self.npcs.get(who).and_then(|npc| npc.def.bust);
                self.dice = Some(crate::Dice::new(level, (each, lesson), face, &mut self.rng));
                self.play(Sfx::Open);
            }
            return;
        }
        // A script picks a fight, for one of the party maybe.
        if let Fight::Asking { one, .. } = self.fight
            && self.battle.is_none()
        {
            if !(one && self.ask_who()) {
                self.start_fight();
            }
            return;
        }
        // A save point.
        if self.saving && self.slots.is_none() {
            self.slots = Some(Slots::save(&self.saves, self.slot));
            self.play(Sfx::Open);
        }
    }
}
