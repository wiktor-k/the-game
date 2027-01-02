//! What the player has the party do: the commands, what's chosen in them,
//! whom it's aimed at.

use super::*;

impl Battle {
    /// Scan★ from party member `member`'s skills: held, its look and the
    /// secret points it shows, for its MP now and one each of their turns;
    /// chosen again, let go for nothing.
    pub(super) fn scan_star(
        &mut self,
        party: &mut Party,
        member: usize,
        (skill, progress): (usize, Option<Progress>),
    ) {
        // No words: its look coming in, or going, says it.
        if self.focus == Some(member) {
            self.focus = None;
        } else {
            let price = party[member].price(skill, progress);
            self.pay(party, member, price);
            self.focus = Some(member);
            if self.hint.is_none() {
                self.hint = self.pick_hint();
            }
        }
        self.message.clear();
        self.phase = Phase::Show(SHOW_TICKS);
    }

    /// A monster that would take something, at random, and one of the
    /// items it would.
    pub(super) fn pick_hint(&mut self) -> Option<(usize, u16)> {
        let takers = (0..self.enemies.len())
            .filter(|&e| self.enemies[e].hp > 0 && !self.enemies[e].def.items.is_empty());
        let takers: heapless::Vec<usize, MAX_ENEMIES> = takers.collect();
        if takers.is_empty() {
            return None;
        }
        let e = takers[self.roll() as usize % takers.len()];
        let items = self.enemies[e].def.items;
        let (item, _) = items[self.roll() as usize % items.len()];
        Some((e, item))
    }

    /// The NPC that Scan★ shows would take an item, and the item, while
    /// it's still in the fight.
    pub fn hint(&self) -> Option<(usize, usize)> {
        let (e, item) = self.hint?;
        let enemy = &self.enemies[e];
        (enemy.hp > 0).then_some((enemy.npc, usize::from(item)))
    }

    /// The living monsters (a bit mask) party member `m`'s technique done
    /// `reach`'s way at monster `target` reaches.
    pub(super) fn reached(&self, m: usize, reach: Reach, target: usize) -> u8 {
        let (from, to) = (
            self.middle(Fighter::Party(m)),
            self.middle(Fighter::Enemy(target)),
        );
        self.targets()
            .filter(|&e| {
                e == target || sweep::reaches(reach, from, to, self.middle(Fighter::Enemy(e)))
            })
            .fold(0, |mask, e| mask | 1 << e)
    }

    /// How such a technique reaching the monsters in `hit` plays out.
    pub(super) fn course(&self, m: usize, reach: Reach, target: usize, hit: u8) -> Course {
        let (from, to) = (
            self.middle(Fighter::Party(m)),
            self.middle(Fighter::Enemy(target)),
        );
        Course::new(reach, from, to, &self.middles(hit))
    }

    /// The monsters (a bit mask) the party member choosing whom to strike
    /// is aiming at, see [`Aim`].
    pub(super) fn aimed(&self, party: &Party) -> u8 {
        let Phase::Target { enemy, .. } = self.phase else {
            return 0;
        };
        match self.aim(party) {
            Aim::One => 1 << enemy,
            Aim::All => self.targets().fold(0, |mask, e| mask | 1 << e),
            Aim::Reach(doer, reach) => self.reached(doer, reach, enemy),
        }
    }

    /// What the party member choosing whom to strike is aiming: a
    /// technique, a double (whoever does its technique), or a spell
    /// mastered to a zone or a line, as far as it reaches; a blast or a
    /// spell mastered to all, every monster.
    pub(super) fn aim(&self, party: &Party) -> Aim {
        let (Phase::Target { item, skill, .. }, Fighter::Party(m)) = (self.phase, self.turn) else {
            return Aim::One;
        };
        if blasts(item) {
            return Aim::All;
        }
        skill.map_or(Aim::One, |s| self.aim_of(party, m, s))
    }

    /// What party member `m` doing skill `s` aims.
    pub(super) fn aim_of(&self, party: &Party, m: usize, s: usize) -> Aim {
        match skills::def(s).kind {
            Kind::Tech(_, reach) => Aim::Reach(m, reach),
            Kind::Double { tech, .. } => {
                match (skills::def(tech).kind, skills::pair(party, m, s, self.with)) {
                    (Kind::Tech(_, reach), Some((doer, _))) => Aim::Reach(doer, reach),
                    _ => Aim::One,
                }
            }
            Kind::Star { spread, .. } => match spread {
                Spread::Zone => Aim::Reach(m, Reach::Spin),
                Spread::Line => Aim::Reach(m, Reach::Dash),
                Spread::All => Aim::All,
            },
            Kind::Wild(..) => Aim::All,
            _ => Aim::One,
        }
    }

    /// Who `item` can go to: the party, then any monster that does
    /// something with it.
    pub(super) fn takers(
        &self,
        item: usize,
        party: &Party,
    ) -> heapless::Vec<Fighter, { MAX_PARTY + MAX_ENEMIES }> {
        let takers = self.targets().filter(|&e| self.handler(e, item).is_some());
        (0..party.len())
            .map(Fighter::Party)
            .chain(takers.map(Fighter::Enemy))
            .collect()
    }

    /// The phase's part of [`Battle::update`].
    #[allow(clippy::too_many_arguments)]
    pub(super) fn play_phase(
        &mut self,
        pressed: Buttons,
        member: usize,
        party: &mut Party,
        inventory: &mut [u8],
        cards: &mut cards::Collection,
        gold: &mut u32,
        npcs: &mut [Npc],
    ) -> (Outcome, Option<Sfx>) {
        let mut sound = None;
        match self.phase {
            // A button for each, see [`Battle::buttons`].
            Phase::Command => {
                self.miming = None;
                let offered = self.offered(party).filter(|_| pressed.left);
                self.phase = match () {
                    _ if let Some((e, n)) = offered => Phase::Offer(e, n),
                    _ if pressed.up && party[member].at_limit() => {
                        Phase::LimitTarget(self.targets().next().unwrap_or(0))
                    }
                    _ if pressed.a => Phase::Target {
                        enemy: self.targets().next().unwrap_or(0),
                        item: None,
                        skill: None,
                    },
                    _ if pressed.b => Phase::Confirm(Sure::Defend),
                    _ if pressed.x && party[member].called.is_some() => {
                        Phase::Confirm(Sure::Return)
                    }
                    _ if pressed.x => {
                        self.items = Some(self.item_menu());
                        Phase::Item
                    }
                    _ if pressed.y && !skill_list(party, member).is_empty() => Phase::Skill(0),
                    _ => Phase::Command,
                };
                if self.phase != Phase::Command {
                    self.begun = true;
                    sound = Some(Sfx::Cursor);
                } else if pressed.y {
                    sound = Some(Sfx::Denied);
                }
            }
            // All about the one with the cursor, as in the menu.
            Phase::Skill(_) if let Some(scrolled) = &mut self.details => {
                sound = match pressed.b || pressed.y {
                    true => {
                        self.details = None;
                        Some(Sfx::Close)
                    }
                    false => scrolled.update(pressed),
                };
            }
            Phase::Skill(_) if pressed.y => {
                self.details = Some(Scrolled::default());
                sound = Some(Sfx::Open);
            }
            Phase::Skill(before) => {
                let spells = skill_list(party, member);
                let cursor = ui::step(before, pressed, spells.len());
                self.phase = Phase::Skill(cursor);
                if cursor != before {
                    sound = Some(Sfx::Cursor);
                }
                if pressed.b {
                    self.phase = Phase::Command;
                } else if pressed.a
                    && let Some(&(skill, progress, with)) = spells.get(cursor)
                {
                    sound = Some(Sfx::Cursor);
                    // Copying: on as if they'd picked what's copied.
                    let mime = matches!(skills::def(skill).kind, Kind::Mime { .. });
                    let what = match mime {
                        true => self.mimed(Fighter::Party(member), skill),
                        false => Some(Did::Skill(skill)),
                    };
                    let can = affordable(party, member, (skill, progress, with))
                        && self.allows(skill, party);
                    (self.with, self.miming) = (with, mime.then_some(skill));
                    match what.filter(|_| can) {
                        Some(Did::Attack) => {
                            let enemy = self.targets().next().unwrap_or(0);
                            self.phase = Phase::Target {
                                enemy,
                                item: None,
                                skill: None,
                            };
                        }
                        Some(Did::Defend) => self.phase = Phase::Confirm(Sure::Defend),
                        Some(Did::Skill(skill)) => {
                            self.pick_skill(party, member, (skill, progress));
                        }
                        None => {
                            self.miming = None;
                            sound = Some(Sfx::Denied);
                        }
                    }
                }
            }
            Phase::Confirm(_) | Phase::Target { skill: None, .. }
                if let (true, Some(mime)) = (pressed.b, self.miming) =>
            {
                self.phase = Phase::Skill(self.skill_cursor(party, member, mime));
            }
            Phase::Confirm(_) | Phase::Offer(..) if pressed.b => self.phase = Phase::Command,
            Phase::Offer(e, n) if pressed.a => {
                (self.phase, sound) = self.take_up((e, n), member, party, npcs);
            }
            Phase::Offer(..) => {}
            Phase::LimitTarget(_) if pressed.b => self.phase = Phase::Command,
            Phase::LimitTarget(foe) if pressed.a => {
                sound = self.begin_limit(member, foe, party);
            }
            Phase::LimitTarget(foe) => {
                let foes: heapless::Vec<usize, MAX_ENEMIES> = self.targets().collect();
                let at = foes.iter().position(|&f| f == foe).unwrap_or(0);
                let arrows = Buttons {
                    up: pressed.up || pressed.left,
                    down: pressed.down || pressed.right,
                    ..Buttons::default()
                };
                let next = foes.get(ui::step(at, arrows, foes.len())).copied();
                let next = next.filter(|_| !self.limit_helps(party)).unwrap_or(foe);
                if next != foe {
                    sound = Some(Sfx::Cursor);
                }
                self.phase = Phase::LimitTarget(next);
            }
            Phase::Limit(t) => sound = self.limit_on(t + 1, pressed, party, npcs),
            Phase::Confirm(Sure::Return) if pressed.a => {
                sound = Some(self.send_home(member));
            }
            Phase::Confirm(_) if pressed.a => {
                sound = Some(Sfx::Cursor);
                // Guarding needs no words, just a beat before the next turn.
                self.guarding |= 1 << member;
                self.did(Fighter::Party(member), Did::Defend);
                self.phase = Phase::Show(SHOW_TICKS / 4);
            }
            Phase::Confirm(_) => {}
            Phase::SkillTarget {
                skill,
                member: before,
            } => {
                // Some are for nobody else.
                let who = match skills::def(skill).kind {
                    Kind::Stance(_) | Kind::Recall { .. } | Kind::Cover | Kind::Forage => before,
                    _ => ui::step(before, pressed, party.len()),
                };
                if who != before {
                    sound = Some(Sfx::Cursor);
                }
                self.phase = Phase::SkillTarget { skill, member: who };
                if pressed.b {
                    self.phase = Phase::Skill(self.skill_cursor(party, member, skill));
                } else if pressed.a && party[who].hp == 0 && !at_all(skill) {
                    // Healing doesn't reach the fallen.
                    sound = Some(Sfx::Denied);
                } else if pressed.a {
                    sound = self.cast(party, member, skill, Fighter::Party(who));
                }
            }
            Phase::Target {
                enemy: target,
                item,
                skill,
            } => {
                let targets: heapless::Vec<usize, MAX_ENEMIES> = self.targets().collect();
                let at = targets.iter().position(|&t| t == target).unwrap_or(0);
                let moved = pressed.up || pressed.down || pressed.left || pressed.right;
                let forward = pressed.down || pressed.right;
                let at = if moved && !targets.is_empty() {
                    (at + if forward { 1 } else { targets.len() - 1 }) % targets.len()
                } else {
                    at
                };
                let target = targets.get(at).copied().unwrap_or(0);
                self.phase = Phase::Target {
                    enemy: target,
                    item,
                    skill,
                };
                if moved {
                    sound = Some(Sfx::Cursor);
                }
                if pressed.b {
                    self.phase = match (item, skill) {
                        (Some(_), _) => Phase::Item,
                        (_, Some(skill)) => Phase::Skill(self.skill_cursor(party, member, skill)),
                        _ => Phase::Command,
                    };
                } else if let (true, Some(skill)) = (pressed.a, skill)
                    && skills::def(skill).kind == Kind::Card
                    && self.card_of(target).is_none()
                {
                    // Card at a boss, or one without a card: no.
                    self.say(format_args!("No card for it."));
                    sound = Some(Sfx::Denied);
                } else if let (true, Some(skill)) = (pressed.a, skill) {
                    sound = self.cast(party, member, skill, Fighter::Enemy(target));
                } else if let (true, Some(item)) = (pressed.a, item)
                    && self.handler(target, item).is_some()
                {
                    // A scroll it does something with: that, not the spell.
                    let (phase, sfx) = self.give(target, item, member, (party, inventory, npcs));
                    (self.phase, sound) = (phase, sfx);
                } else if let (true, Some(item)) = (pressed.a, item)
                    && let Effect::Blast(damage) = ITEMS[item].effect
                {
                    self.items = None;
                    inventory[item] -= 1;
                    let hit = self.targets().fold(0, |mask, e| mask | 1 << e);
                    let who = Fighter::Party(member);
                    let blast = Impact::Blast {
                        damage,
                        spell: None,
                    };
                    let foe = Fighter::Enemy(target);
                    (self.phase, sound) = self.stage_at(ANIM_BLAST, (who, foe), hit, blast);
                } else if let (true, Some(item)) = (pressed.a, item)
                    && let Effect::Spell(spell, damage) = ITEMS[item].effect
                {
                    self.items = None;
                    inventory[item] -= 1;
                    sound = self.begin(
                        SPELL_ANIMS[spell as usize],
                        Fighter::Party(member),
                        Fighter::Enemy(target),
                        Impact::spell(spell, damage),
                    );
                } else if pressed.a {
                    (self.phase, sound) = self.plain_attack(member, target, party);
                }
            }
            // A card for its two items, in the bag at once; the turn's
            // used. B goes back to the skills.
            Phase::Redeem(skill) => {
                let caster = &mut party[member];
                let price = caster.price(skill, None);
                let redeeming = self.redeeming.get_or_insert_with(Default::default);
                let affords = caster.affords(price);
                let (step, sfx) = redeeming.update(pressed, cards, inventory, affords);
                sound = sfx;
                match step {
                    case::Step::Open => {}
                    case::Step::Closed => {
                        self.redeeming = None;
                        self.phase = Phase::Skill(self.skill_cursor(party, member, skill));
                    }
                    case::Step::Redeemed(card) => {
                        self.redeeming = None;
                        caster.pay(price);
                        self.say(format_args!("Got {}.", case::yields(card)));
                        self.phase = Phase::Show(SHOW_TICKS);
                    }
                }
            }
            // A monster by its card; B goes back to the skills.
            Phase::Call(skill) => {
                let calling = self.calling.get_or_insert_with(Default::default);
                let (pick, sfx) = calling.update(pressed, cards);
                sound = sfx;
                if pick != case::Pick::Open {
                    self.calling = None;
                    self.phase = Phase::Skill(self.skill_cursor(party, member, skill));
                }
                if let case::Pick::Card(card) = pick {
                    let spells = party[member].spells();
                    let known = spells.iter().find(|&&(s, _)| s == skill);
                    let known = known.copied().unwrap_or((skill, None));
                    sound = self.call(party, member, known, (cards, card));
                }
            }
            Phase::Item => {
                if self.items.is_none() {
                    self.items = Some(self.item_menu());
                }
                let menu = self.items.as_mut().unwrap();
                let no_saves = core::array::from_fn(|_| None);
                match menu.update(pressed, inventory, party, gold, &no_saves) {
                    Action::Picked(Some(PAN_FLUTE)) => self.phase = Phase::Flute,
                    Action::Picked(Some(item)) => {
                        sound = Some(Sfx::Cursor);
                        self.phase = if let Effect::Spell(..) = ITEMS[item].effect {
                            Phase::Target {
                                enemy: self.targets().next().unwrap_or(0),
                                item: Some(item),
                                skill: None,
                            }
                        } else if let Effect::Blast(_) = ITEMS[item].effect {
                            // Every monster at once: pointed at, to confirm.
                            Phase::Target {
                                enemy: self.targets().next().unwrap_or(0),
                                item: Some(item),
                                skill: None,
                            }
                        } else {
                            Phase::ItemTarget {
                                item,
                                who: Fighter::Party(member),
                            }
                        };
                    }
                    Action::Picked(None) => {
                        self.items = None;
                        self.phase = Phase::Command;
                    }
                    Action::Play(sfx) => sound = Some(sfx),
                    _ => {}
                }
            }
            // The game plays the flute meanwhile.
            Phase::Flute => {}
            // Who gets it, or everyone, to confirm. The party first, then
            // any monster that likes it, left and right too: they're over
            // there.
            Phase::ItemTarget { item, who: before } => {
                let all = ITEMS[item].for_all();
                let who = if all {
                    before
                } else {
                    let takers = self.takers(item, party);
                    let at = takers.iter().position(|&t| t == before).unwrap_or(0);
                    let arrows = Buttons {
                        up: pressed.up || pressed.left,
                        down: pressed.down || pressed.right,
                        ..Buttons::default()
                    };
                    let at = ui::step(at, arrows, takers.len());
                    takers.get(at).copied().unwrap_or(before)
                };
                if who != before {
                    sound = Some(Sfx::Cursor);
                }
                self.phase = Phase::ItemTarget { item, who };
                if pressed.b {
                    self.phase = Phase::Item;
                } else if pressed.a && all {
                    self.items = None;
                    sound = Some(self.use_on_all(item, party, inventory));
                } else if let (true, Fighter::Enemy(e)) = (pressed.a, who) {
                    let (phase, sfx) = self.give(e, item, member, (party, inventory, npcs));
                    (self.phase, sound) = (phase, sfx);
                } else if let (true, Fighter::Party(who)) = (pressed.a, who) {
                    self.items = None;
                    sound = self.use_on_one(item, who, party, inventory);
                }
            }
            Phase::Gather(ticks) if ticks < GATHER_TICKS => self.phase = Phase::Gather(ticks + 1),
            // Struck first: then the turns as they'd have been.
            Phase::Gather(_) if let Some(strike) = self.first_strike => match strike {
                Strike::Attack if party[0].hp > 0 => {
                    (self.phase, sound) = self.plain_attack(0, 0, party);
                }
                Strike::Skill { member, skill } if party[member].hp > 0 => {
                    sound = self.cast(party, member, skill, Fighter::Enemy(0));
                }
                _ => self.next_turn(party),
            },
            Phase::Gather(_) => match self.do_itself(party) {
                Some(sfx) => sound = sfx,
                None => self.next_turn(party),
            },
            Phase::Scan(_) if pressed.a || pressed.b => {
                self.phase = self.after_act();
                sound = Some(Sfx::Cursor);
            }
            Phase::Scan(_) => {}
            Phase::Show(ticks) if ticks > 0 => {
                self.phase = Phase::Show(ticks - 1);
                if ticks == 1 {
                    self.step_back();
                }
            }
            // What a monster did is there long enough to be read.
            Phase::Show(_) if self.names() => {}
            Phase::Show(_) if let Some(m) = self.leaving(party) => {
                sound = Some(self.send_home(m));
            }
            Phase::Show(_) => {
                // Points needn't be beaten.
                if !self.enemies.iter().any(|e| e.hp > 0 && e.of.is_none()) {
                    sound = Some(self.win(party, gold, inventory));
                } else if let Some((who, up)) = self.risen(party) {
                    sound = self.begin(ANIM_RISE, who, who, up);
                } else if party.iter().all(|s| s.hp == 0) {
                    self.say(format_args!("The party has fallen..."));
                    self.phase = Phase::Lost;
                    sound = (!self.sparring).then_some(Sfx::GameOver);
                } else if let Some(sfx) = self.do_itself(party) {
                    sound = sfx;
                } else {
                    self.next_turn(party);
                }
            }
            Phase::Windup(ticks) if ticks > 0 => self.phase = Phase::Windup(ticks - 1),
            Phase::Windup(_) => {
                sound = match self.turn {
                    Fighter::Enemy(i) => self.enemy_turn(i, party, npcs),
                    who => self.release(who, party),
                }
            }
            Phase::Hop(ticks) if ticks < u16::from(crate::HOP_TICKS) => {
                self.phase = Phase::Hop(ticks + 1);
            }
            Phase::Hop(_) => {
                (self.phase, sound) = self.then.take().unwrap_or((Phase::Show(0), None));
            }
            Phase::Act(played, ticks) => {
                let ticks = ticks + 1;
                self.time(&played, ticks, pressed.a);
                self.phase = Phase::Act(played, ticks);
                sound = self.play_on(played, ticks, party, (inventory, cards), npcs);
            }
            // A moment's cheer, then off they go: what it brought comes in
            // notes.
            Phase::Won(ticks) if ticks < WIN_POSE => self.phase = Phase::Won(ticks + 1),
            Phase::Won(_) => return (Outcome::Won, None),
            Phase::Fled(ticks) if ticks > 0 => self.phase = Phase::Fled(ticks - 1),
            Phase::Fled(_) => return (Outcome::Fled, None),
            Phase::Ending(ticks) if ticks > 0 => self.phase = Phase::Ending(ticks - 1),
            Phase::Ending(_) => return (Outcome::Ended, None),
            Phase::Lost => {
                if pressed.a {
                    return (Outcome::Lost, None);
                }
            }
        }
        (Outcome::Fighting, sound)
    }

    /// The items to choose from: what's of use in battle, the Pan Flute
    /// first if a song's learnt.
    pub(super) fn item_menu(&self) -> Menu {
        let mut menu = Menu::pick(CONSUMABLES, None, &[]);
        menu.also = self.flute.then_some(PAN_FLUTE);
        menu
    }

    /// Whether the Pan Flute is up, picked from the items: the game plays
    /// it, then [`Battle::played`].
    pub fn fluting(&self) -> bool {
        self.phase == Phase::Flute
    }

    /// `skill` picked by `member`, `progress` along: whom it's for, or by
    /// which card, or done at once.
    fn pick_skill(
        &mut self,
        party: &mut Party,
        member: usize,
        (skill, progress): (usize, Option<Progress>),
    ) {
        match skills::def(skill).kind {
            Kind::Redeem { .. } => {
                self.redeeming = Some(case::Redeeming::default());
                self.phase = Phase::Redeem(skill);
            }
            kind @ (Kind::Call | Kind::Wake { .. }) => {
                self.calling = Some(case::Calling::new(kind != Kind::Call));
                self.phase = Phase::Call(skill);
            }
            Kind::Reveal { .. } => self.scan_star(party, member, (skill, progress)),
            _ if skills::on_party(skill) => self.phase = Phase::SkillTarget { skill, member },
            _ => {
                let enemy = self.targets().next().unwrap_or(0);
                self.phase = Phase::Target {
                    enemy,
                    item: None,
                    skill: Some(skill),
                };
            }
        }
    }

    /// The Pan Flute put away, after `step`: a song played, or a note
    /// missed, which loses the turn; or unplayed, back to the items. A
    /// song's boost goes on everyone standing, half as strong as a dish's;
    /// a sleep, on every monster it sticks to, see [`LULL_CHANCE`], for its
    /// next turn; a slow, as an ice scroll's.
    pub(crate) fn played(&mut self, step: &flute::Step, party: &Party) -> Option<Sfx> {
        let song = match *step {
            flute::Step::Away(Some(song)) => song,
            flute::Step::Missed => {
                self.items = None;
                self.phase = Phase::Show(SHOW_TICKS / 4);
                return Some(Sfx::Denied);
            }
            _ => {
                self.phase = Phase::Item;
                return Some(Sfx::Close);
            }
        };
        self.items = None;
        self.phase = Phase::Show(SHOW_TICKS / 4);
        match SONGS[song].battle {
            Some(SongEffect::Boost(boost)) => {
                let standing = (0..party.len()).filter(|&m| party[m].hp > 0);
                let boosted = standing
                    .filter(|&m| self.give_boost(Fighter::Party(m), boost, true))
                    .fold(0, |mask, m| mask | 1 << m);
                if boosted == 0 {
                    return None;
                }
                self.say(format_args!("All: {}!", boost.name()));
                self.help(ANIM_BOOST, self.turn, boosted, Impact::Aid)
            }
            Some(effect @ (SongEffect::Sleep | SongEffect::Slow)) => {
                let status = match effect {
                    SongEffect::Sleep => Status::Sleep,
                    _ => Status::Slow,
                };
                let mut any = false;
                for e in 0..self.enemies.len() {
                    if !self.may_have(Fighter::Enemy(e), party) {
                        continue;
                    }
                    if status == Status::Sleep {
                        let before = self.enemies[e].lulled;
                        if !self.sticks(LULL_CHANCE >> before.min(8)) {
                            continue;
                        }
                        self.enemies[e].lulled = before.saturating_add(1);
                    }
                    self.afflict(Fighter::Enemy(e), status);
                    any = true;
                }
                if !any {
                    self.say(format_args!("They're wide awake."));
                }
                self.phase = Phase::Show(SHOW_TICKS / 2);
                None
            }
            None => None,
        }
    }

    /// Party member `who` has `item`, food or a potion, and the sound of it:
    /// what it does shown, or that it does nothing.
    pub(super) fn use_on_one(
        &mut self,
        item: usize,
        who: usize,
        party: &mut Party,
        inventory: &mut [u8],
    ) -> Option<Sfx> {
        let (before, had, mp) = (party[who].hp, inventory[item], party[who].mp);
        let message = party[who].use_item(inventory, item);
        let healed = party[who].hp - before;
        let restored = party[who].mp - mp;
        if restored > 0 {
            self.popup(self.over(Fighter::Party(who)), restored, Number::Mp);
        }
        // A golden dish: what it raised, for good.
        let grown = match ITEMS[item].effect {
            Effect::Grow(growth, n) if inventory[item] < had => Some((growth, n)),
            _ => None,
        };
        if let Some((growth, n)) = grown {
            let name = party[who].name;
            self.say(format_args!("{name}: {} +{n}!", growth.label()));
        }
        // Back on their feet: their turns come again.
        if before == 0 && healed > 0 {
            let fighter = Fighter::Party(who);
            self.wait[Self::slot(fighter)] = self.delay(fighter, party);
        }
        // A dish boosts even at full HP, then eaten all the same.
        let boost = ITEMS[item].boost.filter(|_| party[who].hp > 0);
        if let Some(boost) = boost {
            if healed == 0 {
                inventory[item] -= 1;
            }
            self.give_boost(Fighter::Party(who), boost, false);
            self.say(format_args!("{}: {}!", party[who].name, boost.name()));
        }
        if party[who].loves(item) && (healed > 0 || boost.is_some()) {
            self.hearts[who] = BUBBLE_TICKS;
        }
        if healed > 0 || restored > 0 || boost.is_some() || grown.is_some() {
            // What it gives, even past their max.
            if let Some(heal) = party[who].heal_of(item) {
                self.popup(self.over(Fighter::Party(who)), heal, Number::Hp);
            }
            let anim = match before {
                0 => ANIM_REVIVE,
                _ => ANIM_HEAL,
            };
            self.help(anim, self.turn, 1 << who, Impact::Aid)
        } else {
            self.message = message;
            Some(Sfx::Denied)
        }
    }

    /// Uses `item`, one for the whole party, and the sound of it: a smoke
    /// bomb gets everyone away, but not from a boss; food for everyone
    /// heals those it can.
    pub(super) fn use_on_all(
        &mut self,
        item: usize,
        party: &mut Party,
        inventory: &mut [u8],
    ) -> Sfx {
        if ITEMS[item].effect == Effect::Flee {
            if self.enemies.iter().any(|e| e.def.boss) {
                self.say(format_args!("Can't get away!"));
                self.phase = Phase::Show(SHOW_TICKS);
                return Sfx::Denied;
            }
            inventory[item] -= 1;
            self.phase = Phase::Fled(FLEE_TICKS);
            return Sfx::Door;
        }
        let before: heapless::Vec<u16, MAX_PARTY> = party.iter().map(|s| s.hp).collect();
        items::use_on(party, 0, inventory, item);
        let healed = before.iter().zip(party.iter()).any(|(&hp, s)| s.hp > hp);
        // A dish boosts everyone standing, eaten even if nobody was hurt.
        let boost = ITEMS[item].boost;
        if !healed && boost.is_none() {
            return Sfx::Denied;
        }
        if !healed {
            inventory[item] -= 1;
        }
        // Everyone standing gets it, what it gives shown even past their max.
        for m in (0..party.len()).filter(|&m| party[m].hp > 0) {
            if let Some(heal) = party[m].heal_of(item) {
                self.popup(self.over(Fighter::Party(m)), heal, Number::Hp);
            }
            if let Some(boost) = boost {
                self.give_boost(Fighter::Party(m), boost, false);
            }
            if party[m].loves(item) {
                self.hearts[m] = BUBBLE_TICKS;
            }
        }
        if let Some(boost) = boost {
            self.say(format_args!("All: {}!", boost.name()));
        }
        let sound = self.help(ANIM_HEAL, self.turn, standing(party), Impact::Aid);
        sound.unwrap_or(Sfx::Heal)
    }
}
