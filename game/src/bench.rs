//! The boss bench: a party against a monster again and again, a bot
//! choosing for them ([`decide`]), each run its own seed: how often they
//! win, in how many turns, with what left and used.
//!
//! ```text
//! BENCH_MONSTER=Kagemaru cargo test -q -p game --release bench -- --ignored --nocapture
//! ```
//!
//! Journeys from the start to bosses: `just journeys Bear,Kagemaru 200`;
//! and what a change to the data did to them all: `just balance`.
//!
//! - `BENCH_MONSTER`: a monster's name, or several: `Slime,Bat,Snake`.
//! - `BENCH_SAVE=~/.starcube/save1.bin`: that save's party and bag; else
//!   `BENCH_PARTY` (`hiro,rin,hana`) as they join, the bag empty. A
//!   journey's party is of these too, once they've joined.
//! - `BENCH_RUNS` (1000), `BENCH_SEED` (the first seed, 1).
//! - `BENCH_CSV=bench.csv`: a row a run.
//! - `BENCH_TRACE=1`: every choice, with everyone's HP and MP.
//! - `BENCH_PLAYER=simple,casual,expert` (all, for journeys; casual for
//!   single fights): see [`Player`].
//! - `BENCH_TWEAK=laps=2,mp=2,without=spring-water`: a strategy changed
//!   for each player, see [`Player::tweaked`]. `call=1`: the Call Scroll
//!   and the Cards from the start, not only once they're given; `call=0`:
//!   never the scroll. `with=trip-scroll`: one of it from the start.
//!   `games=10`: games of cards with everyone who plays;
//!   `timing=50`: how many of a hundred blows are on time. `limits=1`:
//!   everyone knows their limit break from the start.
//! - `BENCH_SAVE_OUT=~/.starcube/save3.bin`: the first journey's party at
//!   the boss, as a save to load and play the fight.
//!
//! The same seed with the same party and game data plays out the same.

mod duets;
mod gear;
mod kitchen;
mod thief;

use std::collections::{BTreeSet, VecDeque};
use std::fmt::Write as _;
use std::string::String;
use std::vec::Vec;
use std::{format, println};

use defs::Loot;

use crate::assets::{
    self, CARD_COUNT, CARDS, ITEM_COUNT, ITEMS, MONSTERS, ROW_SCALES, SKILLS, SONGS,
};
use crate::battle::{self, Battle, Choice, Fighter, MonsterDef};
use crate::card_bench;
use crate::cards::{Card, Collection, HAND, Skill};
use crate::fishing::bot;
use crate::flute::SongEffect;
use crate::items::{Boost, Effect, Gain, Input, LIMIT_FULL, Party, Slot, Stat, Stats};
use crate::map::Map;
use crate::npc::Op;
use crate::save::Save;
use crate::skills::{Duet, Kind};
use crate::world::{Find, Found, Takes, Ware, Way};
use crate::{Buttons, Game};
use gear::{Taste, outfit};
use kitchen::Kitchen;
use thief::Thieves;

/// Heals whoever's below this many in a hundred of their HP.
const HEAL_BELOW: u32 = 40;
/// Heals everyone at once with two or more below this many.
const HEAL_ALL_BELOW: u32 = 60;
/// A fight's long if the foes' HP is more than this many rounds of plain
/// strikes: worth some preparing.
const LONG_FIGHT: u32 = 5;
/// Healing less than this isn't what anyone stocks up on: a turnip, worms.
const FILLING: u16 = 20;
/// Drinks for MP below this many in a hundred of theirs.
const DRINK_BELOW: u32 = 25;
/// Tries for a monster's card with this many of its HP left in a hundred.
const CARD_BELOW: u32 = 35;
/// Ticks between the notes of a song played.
const NOTE_APART: u32 = 12;
/// Losing this often to the same monsters, they give up.
const TRIES: u32 = 3;
/// Cards of a kind kept back from the snake, to call from with the Call
/// Scroll: all but the last.
const CALLS_KEPT: u8 = 3;
/// A battle longer than this (ticks) is called off.
const MAX_TICKS: u32 = 60 * 60 * 20;

/// How a player picks gear, see [`outfit`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Gear {
    /// The weapon with the most attack.
    Power,
    /// Weapons with slots first, to learn on the way.
    Slots,
    /// The same, but for bosses the most attack.
    SlotsThenPower,
}

/// What a player buys when they sleep, see [`shop`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Buying {
    Nothing,
    /// Better gear, as they pick it.
    Gear,
    /// That, and enough to keep so many things healing HP, and MP.
    Supplies {
        heal: u8,
        mp: u8,
    },
}

/// A kind of player: their strategies, `BENCH_PLAYER`.
#[derive(Clone, Copy, Debug)]
struct Player {
    name: &'static str,
    gear: Gear,
    /// How many times they fight everything on the way.
    laps: usize,
    /// Whether they pick the strike and foe that hurt most, elements
    /// counting; else the strongest strike at the weakest foe.
    weaknesses: bool,
    buying: Buying,
    /// Whether they have the Call Scroll from the start, or never; else
    /// once it's given.
    call: Option<bool>,
    /// How many games of cards they play against each opponent met on the
    /// way, and how well, as an opponent of that skill.
    games: usize,
    plays: Skill,
    /// How often they press A just as their blows land, or a monster's do,
    /// to parry, in a hundred.
    timing: u32,
    /// How often they sneak up on monsters for a first strike, the same.
    sneak: u32,
    /// Whether everyone knows their limit break from the start; else once
    /// it's learnt. And how many of its parts they get right, in a hundred.
    limits: bool,
    deft: u32,
    /// How they fight.
    tactics: Tactics,
    /// How many bites they fish for in each water met on the way, and how
    /// many ticks it takes them to see and do something, about.
    bites: u32,
    slow: u32,
    /// What they cook and grow.
    kitchen: Kitchen,
    /// Whether they steal from people, once someone can.
    robs: bool,
    /// How often they get a song right on the Pan Flute, in a hundred; none,
    /// they never play it.
    flute: u32,
}

/// What a player makes of a fight, each knowing what those before do.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Tactics {
    /// The strongest strike or spell of their own, over and over.
    Plain,
    /// Doubles and mastered spells too, at as many as they reach.
    Together,
    /// Haste, a Mirror against spells, and Sap for MP; and they know what
    /// there is to steal, unseen.
    Clever,
}

impl Player {
    const ALL: [Player; 3] = [
        Player {
            name: "simple",
            gear: Gear::Power,
            laps: 1,
            weaknesses: false,
            buying: Buying::Gear,
            call: None,
            games: 0,
            plays: 1,
            timing: 0,
            sneak: 10,
            limits: false,
            deft: 50,
            tactics: Tactics::Plain,
            bites: 0,
            slow: 30,
            kitchen: Kitchen::Never,
            robs: false,
            flute: 0,
        },
        Player {
            name: "casual",
            gear: Gear::Slots,
            laps: 1,
            weaknesses: false,
            buying: Buying::Supplies { heal: 3, mp: 0 },
            call: None,
            games: 3,
            plays: 1,
            timing: 30,
            sneak: 30,
            limits: false,
            deft: 75,
            tactics: Tactics::Together,
            bites: 3,
            slow: 22,
            kitchen: Kitchen::AtHand,
            robs: true,
            flute: 70,
        },
        Player {
            name: "expert",
            gear: Gear::SlotsThenPower,
            laps: 2,
            weaknesses: true,
            buying: Buying::Supplies { heal: 5, mp: 5 },
            call: None,
            games: 10,
            plays: 3,
            timing: 70,
            sneak: 60,
            limits: false,
            deft: 95,
            tactics: Tactics::Clever,
            bites: 6,
            slow: 14,
            kitchen: Kitchen::Keen,
            robs: true,
            flute: 95,
        },
    ];
    const CASUAL: Player = Player::ALL[1];

    /// `BENCH_TWEAK`'s changes to a strategy: `laps=2`, `heal=3`, `mp=2`,
    /// `weak=1` (weaknesses), `gear=power|slots|swap`, `call=1` or `0`
    /// (see [`Player::call`]), `games=3` (of cards, against each),
    /// `timing=50` (blows on time, in a hundred), `sneak=50` (first strikes),
    /// `limits=1` (everyone's limit break from the start), `deft=50` (its
    /// parts done right, in a hundred),
    /// `tactics=0` to `2`, see [`Tactics`], `bites=6` (fished for in each
    /// water), `slow=20` (ticks to see and do something), `cook=0` to `2`,
    /// see [`Kitchen`], `flute=70` (songs played right, in a hundred),
    /// `rob=0` or `1` (steals from people),
    /// `without=item` (no shop sells it), `with=item` (one from the start).
    fn tweaked(mut self) -> Player {
        for tweak in std::env::var("BENCH_TWEAK")
            .unwrap_or_default()
            .split(',')
            .filter(|t| !t.is_empty())
        {
            let (what, value) = tweak
                .split_once('=')
                .unwrap_or_else(|| panic!("BENCH_TWEAK: {tweak}?"));
            let n = || {
                value
                    .parse()
                    .unwrap_or_else(|_| panic!("BENCH_TWEAK: {tweak}?"))
            };
            let (heal, mp) = match self.buying {
                Buying::Supplies { heal, mp } => (heal, mp),
                _ => (0, 0),
            };
            match what {
                "laps" => self.laps = usize::from(n()),
                "heal" => self.buying = Buying::Supplies { heal: n(), mp },
                "mp" => self.buying = Buying::Supplies { heal, mp: n() },
                "weak" => self.weaknesses = n() > 0,
                "call" => self.call = Some(n() > 0),
                "games" => self.games = usize::from(n()),
                "timing" => self.timing = n().into(),
                "sneak" => self.sneak = n().into(),
                "limits" => self.limits = n() > 0,
                "deft" => self.deft = n().into(),
                "bites" => self.bites = n().into(),
                "slow" => self.slow = n().into(),
                "flute" => self.flute = n().into(),
                "rob" => self.robs = n() > 0,
                "cook" => {
                    self.kitchen = match n() {
                        0 => Kitchen::Never,
                        1 => Kitchen::AtHand,
                        _ => Kitchen::Keen,
                    }
                }
                "tactics" => {
                    self.tactics = match n() {
                        0 => Tactics::Plain,
                        1 => Tactics::Together,
                        _ => Tactics::Clever,
                    }
                }
                "gear" => {
                    self.gear = match value {
                        "power" => Gear::Power,
                        "slots" => Gear::Slots,
                        "swap" => Gear::SlotsThenPower,
                        _ => panic!("BENCH_TWEAK: gear=power, slots or swap"),
                    }
                }
                "with" | "without" => {}
                _ => panic!("BENCH_TWEAK: {tweak}?"),
            }
        }
        self
    }

    /// Those in `BENCH_PLAYER` (`simple,casual,expert`), or `default`;
    /// tweaked.
    fn chosen(default: &[Player]) -> Vec<Player> {
        Self::named(default)
            .into_iter()
            .map(Player::tweaked)
            .collect()
    }

    fn named(default: &[Player]) -> Vec<Player> {
        match std::env::var("BENCH_PLAYER") {
            Ok(names) => (names.split(','))
                .map(|n| {
                    let found = Player::ALL
                        .into_iter()
                        .find(|p| p.name.eq_ignore_ascii_case(n));
                    found.unwrap_or_else(|| panic!("no player {n}: simple, casual or expert"))
                })
                .collect(),
            Err(_) => default.to_vec(),
        }
    }
}

/// What a party goes about with.
#[derive(Clone)]
struct Kit {
    party: Party,
    /// How many of each item.
    bag: [u8; ITEM_COUNT],
    gold: u32,
    cards: Collection,
    /// The rows of cards the snake has paid for.
    rows: [bool; ROW_SCALES.len()],
    /// Which of the way's finds that take more than walking there they've
    /// got.
    sought: Vec<bool>,
    /// Whether they play the Pan Flute, and the songs they've learnt.
    plays: bool,
    songs: Vec<usize>,
    /// Whom they've played all their games of cards with.
    played: Vec<&'static str>,
    /// The maps they've fished on; how many bit, and were caught.
    fished: Vec<usize>,
    bites: u32,
    caught: u32,
    /// The swaps there are only once that they've made: with whom, for what.
    swapped: Vec<((usize, usize), Vec<u16>)>,
    /// What's growing till they're next home, and where.
    growing: Vec<((usize, usize), Vec<u16>)>,
    /// What they've ever had in the bag.
    had: Vec<bool>,
    /// The monsters they've seen with Scan, or stolen from; how often
    /// they've tried to steal, from people too, and what from whom.
    seen: Vec<&'static str>,
    tries: u32,
    stolen: Vec<(&'static str, Loot)>,
    /// The people they've stolen from, by `Pockets::who`.
    robbed: Vec<u32>,
    /// Gold spent.
    spent: u32,
    /// What makes each card found its own.
    rng: u32,
}

impl Kit {
    /// `party` with nothing.
    fn of(party: Party) -> Self {
        Self {
            party,
            bag: [0; ITEM_COUNT],
            gold: 0,
            cards: Collection::default(),
            rows: [false; ROW_SCALES.len()],
            sought: Vec::new(),
            plays: false,
            songs: Vec::new(),
            played: Vec::new(),
            fished: Vec::new(),
            bites: 0,
            caught: 0,
            swapped: Vec::new(),
            growing: Vec::new(),
            had: vec![false; ITEM_COUNT],
            seen: Vec::new(),
            tries: 0,
            stolen: Vec::new(),
            robbed: Vec::new(),
            spent: 0,
            rng: 1,
        }
    }

    /// Notes what's in the bag, or on anyone, as had.
    fn note(&mut self) {
        for worn in self.party.iter().flat_map(|s| s.gear).flatten() {
            self.had[usize::from(worn)] = true;
        }
        for (had, &n) in self.had.iter_mut().zip(&self.bag) {
            *had |= n > 0;
        }
    }

    /// Notes `monster` as seen.
    fn see(&mut self, monster: &'static str) {
        if !self.seen.contains(&monster) {
            self.seen.push(monster);
        }
    }
}

/// How a run went.
struct Run {
    seed: u32,
    /// Won, lost, or neither in time (`None`).
    won: Option<bool>,
    /// Party turns.
    turns: u32,
    ticks: u32,
    /// HP and MP left, in a hundred of the party's most.
    hp: u32,
    mp: u32,
    /// The first monster's HP left at the end, in a hundred of its most:
    /// how far a lost fight got.
    foe: u32,
    /// What came out of the bag.
    used: [u8; ITEM_COUNT],
    /// Monsters called, limit breaks done, and offers taken up.
    called: u32,
    limits: u32,
    offers: u32,
}

/// What party member `m` does: finish the last foe if a strike will; heal
/// whoever's low (a limit break, a spell, else something to eat), raise the
/// fallen; take up what a foe offers, an expert when it's good for something;
/// their limit break, at a foe worth it; drink when out of MP; what's clever,
/// if they are; call the strongest monster
/// there's a spare card of, in a fight to `spend` them on; else what does
/// the most harm for the time it takes, no spell at a mirror. A monster
/// called does the same, but for the bag. `kit` is what they've ever had, and
/// seen with Scan.
fn decide(
    game: &Game,
    battle: &Battle,
    m: usize,
    player: Player,
    spend: bool,
    kit: &Kit,
) -> Choice {
    let (party, inventory) = (&game.party, &game.inventory);
    let me = &party[m];
    let foes: Vec<(usize, u16, u16, bool)> = battle.foes().collect();
    let Some(&(weakest, least, ..)) = foes.iter().min_by_key(|f| f.1) else {
        return Choice::Defend;
    };
    let skills: Vec<usize> = (battle::skill_list(party, m).into_iter())
        .filter(|&listed| battle::affordable(party, m, listed) && battle.allows(listed.0, party))
        .map(|(s, ..)| s)
        .collect();
    let known = |wanted: fn(Kind) -> bool| skills.iter().copied().find(|&s| wanted(SKILLS[s].kind));
    let bag = me.called.is_none();
    let has = |effect: fn(&Effect) -> bool| {
        (0..ITEM_COUNT).find(|&i| bag && inventory[i] > 0 && effect(&ITEMS[i].effect))
    };
    let share = |a: u16, b: u16| u32::from(a) * 100 / u32::from(b.max(1));
    let expert = player.weaknesses;
    // A plain strike's damage, `power` in a hundred of it; an expert knows
    // how much gets through.
    let plain = u32::from(me.get(Stat::Attack));
    let struck = |attack: u32, power: u16, e: usize| {
        let stopped = if expert {
            u32::from(battle.foe(e).defense) / 2
        } else {
            0
        };
        (attack * u32::from(power) / 100)
            .saturating_sub(stopped)
            .max(1)
    };
    // One weak enough to go in its card: till that's mastered, or a card
    // they've none of.
    if let Some(card) = known(|kind| kind == Kind::Card).filter(|_| player.tactics > Tactics::Plain)
        && let Some(e) = foes.iter().map(|f| f.0).find(|&e| {
            let new = (battle.card_of(e)).is_some_and(|c| game.cards.count(c.into()) == 0);
            let weak = share(battle.enemy_hp(e), battle.foe(e).hp) <= CARD_BELOW;
            weak && battle.card_of(e).is_some() && (new || !me.mastered(card))
        })
    {
        return Choice::Skill(card, Fighter::Enemy(e));
    }
    if foes.len() == 1 && struck(plain, 80, weakest) >= u32::from(least) {
        return Choice::Attack(weakest);
    }
    // Several hurt: what heals all of them.
    let hurt = |below: u32| {
        (0..party.len())
            .filter(move |&i| party[i].hp > 0 && share(party[i].hp, party[i].most_hp()) < below)
    };
    // Whoever's offered something wants to know what it is; an expert knows
    // what only tells something, and waits with what heals till it's needed.
    let bad = hurt(HEAL_ALL_BELOW).count() > 1
        || hurt(HEAL_BELOW).count() > 0
        || party.iter().any(|s| s.hp == 0);
    if let Some((e, n)) = battle.offer(party) {
        let ops = battle.offer_ops((e, n));
        let tells = (ops.iter()).all(|op| matches!(op, Op::Say(_) | Op::Emote(..)));
        let heals = ops.contains(&Op::Heal);
        if !expert || !tells && (bad || !heals) {
            return Choice::Offer(e, n);
        }
    }
    let limit = me.limit_break().filter(|_| me.at_limit());
    if let Some(limit) = limit {
        let sturdy = foes.iter().max_by_key(|f| (battle.foe(f.0).boss, f.1));
        let worth = |f: &&(usize, u16, u16, bool)| {
            battle.foe(f.0).boss || u32::from(f.1) > struck(plain, 100, f.0) * 2
        };
        match (limit.input, sturdy.filter(worth)) {
            (Input::Bells, _) if bad => return Choice::Limit(weakest),
            (Input::Mash | Input::Steps, Some(&(e, ..))) => return Choice::Limit(e),
            _ => {}
        }
    }
    if player.tactics >= Tactics::Together
        && hurt(HEAL_ALL_BELOW).count() > 1
        && let Some(&s) = skills.iter().find(|&&s| crate::skills::heals_all(s))
    {
        return Choice::Skill(s, Fighter::Party(m));
    }
    // Someone low.
    let low = hurt(HEAL_BELOW).min_by_key(|&i| share(party[i].hp, party[i].most_hp()));
    if let Some(i) = low {
        if let Some(s) = known(|kind| matches!(kind, Kind::Heal(_))) {
            return Choice::Skill(s, Fighter::Party(i));
        }
        // What fits best what they lack.
        let lacks = party[i].most_hp() - party[i].hp;
        let heals = |item: usize| match ITEMS[item].effect {
            Effect::Heal(n) | Effect::HealAll(n) => Some(n),
            Effect::HealFull => Some(party[i].most_hp()),
            _ => None,
        };
        let food = (0..ITEM_COUNT)
            .filter(|&item| bag && inventory[item] > 0)
            .filter_map(|item| Some((heals(item)?.abs_diff(lacks), item)))
            .min();
        if let Some((_, item)) = food {
            return Choice::Item(item, Fighter::Party(i));
        }
    }
    // Someone down.
    if let Some(i) = (0..party.len()).find(|&i| party[i].hp == 0)
        && let Some(item) = has(|e| matches!(e, Effect::Revive(_)))
    {
        return Choice::Item(item, Fighter::Party(i));
    }
    // A blow held back: an expert breaks it with its element, or defends if
    // it might fell them.
    let held = foes.iter().find_map(|f| {
        let skill = battle.holding(Fighter::Enemy(f.0))?;
        match SKILLS[skill].kind {
            Kind::Charge { hit, element, .. } => Some((f.0, hit, element)),
            _ => None,
        }
    });
    if let Some((e, hit, element)) = held.filter(|_| expert) {
        let breaks = |s: &&usize| matches!(SKILLS[**s].kind, Kind::Spell(spell, _) if Some(spell) == element);
        if let Some(&s) = skills.iter().find(breaks) {
            return Choice::Skill(s, Fighter::Enemy(e));
        }
        let most = u32::from(battle.foe(e).attack) * u32::from(hit) * 3 / 200;
        let taken = most.saturating_sub(u32::from(me.get(Stat::Defense)) / 2);
        if taken >= u32::from(me.hp) {
            return Choice::Defend;
        }
    }
    // Out of MP: something to drink, or some of theirs.
    let clever = player.tactics >= Tactics::Clever;
    if me.most_mp() > 0 && share(me.mp, me.most_mp()) < DRINK_BELOW {
        if let Some(item) = has(|e| matches!(e, Effect::Mp(_))) {
            return Choice::Item(item, Fighter::Party(m));
        }
        if let Some(sap) = known(|kind| matches!(kind, Kind::Sap(_))).filter(|_| clever) {
            return Choice::Skill(sap, Fighter::Enemy(weakest));
        }
    }
    // Scan, as long as it gets them nearer to mastering it.
    let scan = (0..me.slots()).find_map(|n| {
        let (skill, progress) = me.mastering(n)?;
        let more = SKILLS[skill].kind == Kind::Scan && progress.ap < progress.needed;
        (more && skills.contains(&skill)).then_some(skill)
    });
    if let Some(scan) = scan {
        return Choice::Skill(scan, Fighter::Enemy(weakest));
    }
    // In a long fight: Haste or a dish for whoever hits hardest, a Mirror
    // for the weakest of them against one who casts spells.
    let all: u32 = foes.iter().map(|f| u32::from(f.1)).sum();
    let strength: u32 = party.iter().map(|s| u32::from(s.get(Stat::Attack))).sum();
    if clever && all > strength * LONG_FIGHT {
        let standing = || (0..party.len()).filter(|&i| party[i].hp > 0);
        let slow = standing()
            .filter(|&i| battle.boost(Fighter::Party(i)).is_none())
            .max_by_key(|&i| party[i].get(Stat::Attack));
        if let (Some(haste), Some(i)) = (known(|kind| matches!(kind, Kind::Boost(_))), slow) {
            return Choice::Skill(haste, Fighter::Party(i));
        }
        let boosts = |&item: &usize| bag && inventory[item] > 0 && ITEMS[item].boost.is_some();
        // One for everyone over one for whoever hits hardest.
        let shared = |&item: &usize| matches!(ITEMS[item].effect, Effect::HealAll(_));
        let dish = (0..ITEM_COUNT).filter(boosts).max_by_key(shared);
        if let (Some(dish), Some(i)) = (dish, slow) {
            return Choice::Item(dish, Fighter::Party(i));
        }
        // Someone to get back up, before anyone's down.
        let wind = |&&s: &&usize| crate::skills::duet(s) == Some(Duet::Wind);
        if let Some(&wind) = skills.iter().find(wind) {
            return Choice::Skill(wind, Fighter::Party(m));
        }
        let casts = |e: usize| {
            let mut skills = battle.foe(e).skills.iter();
            skills.any(|&s| matches!(SKILLS[usize::from(s)].kind, Kind::Spell(..)))
        };
        let behind = standing().any(|i| battle.mirror(i) > 0);
        let frail = standing().min_by_key(|&i| party[i].hp);
        if let (Some(mirror), Some(i)) = (known(|kind| matches!(kind, Kind::Mirror(_))), frail)
            && !behind
            && foes.iter().any(|f| casts(f.0))
        {
            return Choice::Skill(mirror, Fighter::Party(i));
        }
    }
    // Something of theirs, clearly worth a turn: an expert knows what there
    // is, others once they've seen it with Scan, new ones first.
    let sly = bag && player.tactics > Tactics::Plain && thief::steals(party);
    let seen = |e: usize| clever || kit.seen.contains(&battle.foe(e).name);
    let new = foes.iter().map(|f| f.0).find(|&e| !seen(e));
    if let (true, Some(scan), Some(e)) = (sly, known(|kind| kind == Kind::Scan), new) {
        return Choice::Skill(scan, Fighter::Enemy(e));
    }
    if let Some(steal) = known(|kind| kind == Kind::Steal).filter(|_| sly) {
        let thieves = Thieves {
            party,
            bag: inventory,
            had: &kit.had,
        };
        let rich = (foes.iter().map(|f| f.0))
            .filter(|&e| seen(e))
            .max_by_key(|&e| thieves.haul(battle.steal_list(e)));
        let mp = SKILLS[steal].mp.into();
        let up = || foes.iter().map(|f| battle.foe(f.0));
        if let Some(e) = rich.filter(|&e| thieves.tempted(battle.steal_list(e), up(), mp)) {
            return Choice::Skill(steal, Fighter::Enemy(e));
        }
    }
    // Or a song for everyone, played by whoever hits the least, while nobody
    // has a boost.
    if player.tactics > Tactics::Plain && all > strength * LONG_FIGHT && battle.flute && bag {
        let standing = || (0..party.len()).filter(|&i| party[i].hp > 0);
        let least = standing().min_by_key(|&i| party[i].get(Stat::Attack));
        let boosted = standing().any(|i| battle.boost(Fighter::Party(i)).is_some());
        let helps = |s: &usize| match SONGS[*s].battle {
            Some(SongEffect::Boost(Boost::Haste)) => 3,
            Some(SongEffect::Boost(Boost::Power)) => 2,
            Some(SongEffect::Boost(_)) => 1,
            _ => 0,
        };
        let learnt = |s: &usize| game.flags[usize::from(SONGS[*s].flag)];
        let song = (0..SONGS.len()).filter(learnt).max_by_key(helps);
        if let Some(song) = song.filter(|s| helps(s) > 0)
            && least == Some(m)
            && !boosted
        {
            return Choice::Song(song);
        }
    }
    // Someone to call.
    let call = known(|kind| kind == Kind::Call).filter(|_| spend);
    if let Some(call) = call {
        let most = (0..CARD_COUNT)
            .filter(|&c| game.cards.count(c) > 1)
            .filter_map(|c| {
                let taught = game.cards.taught(*CARDS[c].calls.first()?);
                Some((c, Stats::called(me, game.cards.best(c)?, taught)?))
            })
            .max_by_key(|(_, s)| u32::from(s.max_hp) * u32::from(s.attack));
        if let Some((card, _)) = most {
            return Choice::Call(call, card);
        }
    }
    // What does the most harm for its time: a spell's damage (an expert's,
    // its element counting at the foe), a technique's share of a plain
    // strike, on each foe it reaches; at the weakest foe, or for an expert
    // whichever it hurts most, a boss last.
    let magic =
        |element, power: u16, e: usize| match battle::elemental(battle.foe(e), element, power) {
            (_, true) if expert => 0,
            (damage, _) if expert => u32::from(damage),
            _ => u32::from(power),
        };
    let mirrored = |e: usize| foes.iter().any(|f| f.0 == e && f.3);
    let harm = |s: usize, e: usize| -> u32 {
        match SKILLS[s].kind {
            Kind::Spell(..) if mirrored(e) => 0,
            Kind::Spell(element, power) => magic(element, power, e),
            // Tripping, what the foe would have done meanwhile too.
            Kind::Tech(power, _) => {
                let later = match battle.tripped(e) || player.tactics == Tactics::Plain {
                    true => 0,
                    false => u32::from(SKILLS[s].later),
                };
                struck(plain, power, e) + u32::from(battle.foe(e).attack) * later / 100
            }
            Kind::Charge { hit, .. } => struck(plain, hit, e),
            Kind::Star { of, power, .. } if player.tactics >= Tactics::Together => {
                match SKILLS[of].kind {
                    Kind::Spell(element, plain) if !mirrored(e) => magic(
                        element,
                        (u32::from(plain) * u32::from(power) / 100) as u16,
                        e,
                    ),
                    _ => 0,
                }
            }
            Kind::Double { .. } if player.tactics >= Tactics::Together => {
                let doer = crate::skills::pair(party, m, s, None).map_or(m, |(doer, _)| doer);
                let attack = u32::from(party[doer].get(Stat::Attack));
                let power = crate::skills::duet_power(party, m, s, None).unwrap_or(0);
                match crate::skills::duet(s) {
                    Some(Duet::Element(_, element)) => {
                        magic(element, struck(attack, power, e) as u16, e)
                    }
                    Some(Duet::Steam(_)) => power.into(),
                    Some(Duet::Hurry) => struck(attack, power, e),
                    // As often as their timing lets it.
                    Some(Duet::Bounce(element)) => {
                        let often = f64::from(player.timing.min(95)) / 100.0;
                        let times = (1.0 - often.powi(5)) / (1.0 - often);
                        (f64::from(magic(element, power, e)) * times) as u32
                    }
                    _ => 0,
                }
            }
            _ => 0,
        }
    };
    // How long until their next turn, in thirds of a plain strike's; a
    // charge's turn it lands on besides, a double's for both.
    let takes = |s: usize| {
        let rank = u32::from(me.rank(s)).max(1);
        match SKILLS[s].kind {
            Kind::Charge { .. } => rank + 3,
            Kind::Double { .. } => rank * 2,
            _ => rank,
        }
    };
    let total = |s: usize, at: usize| -> u32 {
        let reached = battle.would_reach(party, m, s, at);
        (foes.iter())
            .filter(|f| reached & 1 << f.0 != 0)
            .map(|f| harm(s, f.0))
            .sum()
    };
    let mut best = (0, Choice::Attack(weakest));
    let guarded = foes.iter().any(|f| !battle.foe(f.0).boss);
    let mut at: Vec<(u16, usize)> = (foes.iter())
        .filter(|f| match expert {
            true => !(guarded && battle.foe(f.0).boss),
            false => f.0 == weakest,
        })
        .map(|f| (f.1, f.0))
        .collect();
    // The same harm: on the weaker foe, and for nothing.
    at.sort_unstable();
    for (_, e) in at {
        let mut consider = |harm: u32, rank: u32, choice: Choice| {
            let value = harm * 300 / rank;
            if value > best.0 {
                best = (value, choice);
            }
        };
        consider(struck(plain, 100, e), 3, Choice::Attack(e));
        for &s in &skills {
            consider(total(s, e), takes(s), Choice::Skill(s, Fighter::Enemy(e)));
        }
    }
    best.1
}

/// Timing blows with A, on time `often` in a hundred, and the parts of limit
/// breaks, right `deft` in a hundred.
struct Taps {
    seed: u32,
    often: u32,
    deft: u32,
    /// Tries so far, and which of a blow's one is on.
    tries: u32,
    at: Option<usize>,
}

impl Taps {
    fn new(seed: u32, player: Player) -> Self {
        let (tries, at) = (0, None);
        Self {
            seed,
            often: player.timing,
            deft: player.deft,
            tries,
            at,
        }
    }

    /// What to press now, while a blow that can be timed plays in `battle`:
    /// a try takes one press.
    fn press(&mut self, battle: &Battle) -> Option<Buttons> {
        let now = battle.on_time()?;
        self.tries += u32::from(self.at != battle.nth_try());
        self.at = battle.nth_try();
        Some(Buttons {
            a: now && self.luck() < self.often,
            ..Buttons::default()
        })
    }

    /// Of a hundred, for this try.
    fn luck(&self) -> u32 {
        ((self.seed.wrapping_add(self.tries)).wrapping_mul(0x9e37_79b9) >> 16) % 100
    }

    /// What to press now for the limit break being done in `battle`: a wrong
    /// arrow, or no A, for a part they don't get right.
    fn perform(&mut self, battle: &Battle) -> Option<Buttons> {
        let right = battle.limit_press()?;
        if right == Buttons::default() {
            return Some(right);
        }
        self.tries += 1;
        let wrong = Buttons {
            up: right.down,
            down: right.up || right.left || right.right,
            ..Buttons::default()
        };
        Some(if self.luck() < self.deft {
            right
        } else {
            wrong
        })
    }

    /// `game` went on a tick: once a blow's over the next is a try anew.
    fn done(&mut self, game: &Game) {
        if (game.battle.as_ref()).is_none_or(|b| b.on_time().is_none()) {
            self.at = None;
        }
    }
}

/// A fight of `kit` against `monsters` together, which it comes out of
/// changed: AP learnt, drops taken, items used; and cards, if it's one to
/// `spend` them on. Any other but a boss's may begin sneaked up on.
fn fight(monsters: &[u16], kit: &mut Kit, seed: u32, player: Player, spend: bool) -> Run {
    let arena = crate::battle_tests::arena_of(monsters);
    let mut game = Game::with_map(Map::new(arena), crate::Point::new(46, 46));
    (game.party, game.inventory, game.gold) = (kit.party.clone(), kit.bag, kit.gold);
    (game.cards, game.rng) = (kit.cards.clone(), seed | 1);
    for stats in game.party.iter_mut().filter(|_| player.limits) {
        stats.limit = stats.limit.or(Some(0));
    }
    // The game asks before anything else, and the fight would never begin.
    card_bench::set_free(&mut game.cards);
    for &song in &kit.songs {
        game.flags[usize::from(SONGS[song].flag)] = true;
    }
    let a = Buttons {
        a: true,
        ..Buttons::default()
    };
    let boss = spend || monsters.iter().any(|&m| MONSTERS[usize::from(m)].boss);
    let luck = seed.wrapping_mul(0x85eb_ca6b) >> 16;
    if !boss && luck % 100 < player.sneak {
        game.strike_first(0, monsters[0], battle::Strike::Attack);
    }
    // Whom they're stealing from, and what they had before.
    let mut robbing: Option<(usize, Vec<(u16, u8)>)> = None;
    let mut notes: VecDeque<Buttons> = VecDeque::new();
    let mut taps = Taps::new(seed, player);
    let (mut turns, mut ticks, mut foe) = (0, 0, 100);
    let (mut called, mut limits, mut offers) = (0, 0, 0);
    let most = u32::from(MONSTERS[usize::from(monsters[0])].hp).max(1);
    game.update(Buttons::default());
    let battle = game.battle.as_mut().expect("the fight never began");
    // Misses, and spells that vary, as in the game.
    battle.set_steady(false);
    while ticks < MAX_TICKS {
        // A song, note by note, a moment apart.
        if game.flute.is_some() {
            let press = ticks % NOTE_APART == 0;
            let next = press.then(|| notes.pop_front()).flatten();
            game.update(next.unwrap_or_default());
            ticks += 1;
            continue;
        }
        let Some(battle) = game.battle.as_ref() else {
            break;
        };
        foe = u32::from(battle.enemy_hp(0)) * 100 / most;
        // A choice when it's theirs; otherwise A now and then, to read on.
        let pressed = match battle.choosing() {
            Some(m) => {
                let choice = decide(&game, battle, m, player, spend, kit);
                if std::env::var("BENCH_TRACE").is_ok() {
                    let foes: Vec<(usize, u16, u16, bool)> = battle.foes().collect();
                    let hp: Vec<u16> = game.party.iter().map(|s| s.hp).collect();
                    let mp: Vec<u16> = game.party.iter().map(|s| s.mp).collect();
                    println!(
                        "{} {choice:?}  party HP {hp:?} MP {mp:?}  foes {foes:?}",
                        game.party[m].name
                    );
                }
                match choice {
                    Choice::Call(..) => called += 1,
                    Choice::Limit(_) => limits += 1,
                    Choice::Offer(..) => offers += 1,
                    _ => {}
                }
                robbing = None;
                if let Choice::Skill(skill, Fighter::Enemy(e)) = choice {
                    match SKILLS[skill].kind {
                        Kind::Scan => kit.see(battle.foe(e).name),
                        Kind::Steal => {
                            kit.tries += 1;
                            robbing = Some((e, battle.steal_list(e).to_vec()));
                        }
                        _ => {}
                    }
                }
                if let Choice::Song(song) = choice {
                    let luck = (seed.wrapping_add(turns)).wrapping_mul(0xc2b2_ae35) >> 16;
                    notes = song_presses(song, kit.songs.len() > 1, luck % 100 < player.flute);
                }
                game.battle.as_mut().unwrap().choose(choice);
                turns += 1;
                a
            }
            // A try takes one press, for a blow of theirs or at them: on
            // time, or none.
            None => match taps.press(battle).or_else(|| taps.perform(battle)) {
                Some(pressed) => pressed,
                None if ticks % 2 == 0 => a,
                None => Buttons::default(),
            },
        };
        game.update(pressed);
        ticks += 1;
        taps.done(&game);
        if let (Some((e, had)), Some(battle)) = (&robbing, &game.battle)
            && let Some(&(item, _)) = had.iter().find(|i| !battle.steal_list(*e).contains(i))
        {
            kit.stolen.push((battle.foe(*e).name, Loot::Item(item)));
            kit.see(battle.foe(*e).name);
            robbing = None;
        }
    }
    let won = match (game.battle.is_some(), game.slots.is_some()) {
        (true, _) => None,
        (false, lost) => Some(!lost),
    };
    let sum = |f: fn(&Stats) -> u16| {
        game.party
            .iter()
            .map(|s| u32::from(f(s)))
            .sum::<u32>()
            .max(1)
    };
    let mut used = [0; ITEM_COUNT];
    for (i, used) in used.iter_mut().enumerate() {
        *used = kit.bag[i].saturating_sub(game.inventory[i]);
    }
    *kit = Kit {
        party: game.party.clone(),
        bag: game.inventory,
        gold: game.gold,
        cards: game.cards.clone(),
        ..kit.clone()
    };
    Run {
        seed,
        won,
        turns,
        ticks,
        hp: sum(|s| s.hp) * 100 / sum(|s| s.most_hp()),
        mp: sum(|s| s.mp) * 100 / sum(|s| s.most_mp()),
        foe: if won == Some(true) { 0 } else { foe },
        used,
        called,
        limits,
        offers,
    }
}

/// What's pressed to play `song`, picked first if there's a choice; got
/// `right`, or its last note wrong.
fn song_presses(song: usize, choice: bool, right: bool) -> VecDeque<Buttons> {
    let press = |set: fn(&mut Buttons)| {
        let mut buttons = Buttons::default();
        set(&mut buttons);
        buttons
    };
    // Low to high, as `flute::note` has them.
    let note = |n: u8| match n {
        0 => press(|b| b.down = true),
        1 => press(|b| b.left = true),
        2 => press(|b| b.right = true),
        3 => press(|b| b.up = true),
        4 => press(|b| b.a = true),
        5 => press(|b| b.x = true),
        _ => press(|b| b.y = true),
    };
    let pick = choice.then(|| press(|b| b.a = true));
    let mut notes = SONGS[song].notes.to_vec();
    if let Some(last) = notes.last_mut().filter(|_| !right) {
        *last = (*last + 1) % 7;
    }
    pick.into_iter()
        .chain(notes.into_iter().map(note))
        .collect()
}

impl Run {
    /// One that never came.
    fn never(seed: u32) -> Self {
        Self {
            seed,
            won: Some(false),
            turns: 0,
            ticks: 0,
            hp: 0,
            mp: 0,
            foe: 100,
            used: [0; ITEM_COUNT],
            called: 0,
            limits: 0,
            offers: 0,
        }
    }
}

/// What to fight with: a save's, or the three as they join.
fn kit() -> Kit {
    if let Ok(path) = std::env::var("BENCH_SAVE") {
        let path = path.replacen('~', &std::env::var("HOME").unwrap_or_default(), 1);
        let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let save = Save::decode(&bytes).unwrap_or_else(|| panic!("{path}: not a save"));
        return Kit {
            party: save.party,
            bag: save.inventory,
            gold: save.gold,
            cards: save.cards,
            ..Kit::of(Party::new())
        };
    }
    Kit::of(wanted().into_iter().map(Stats::new).collect())
}

/// Who the party is of, `BENCH_PARTY`: index into `CHARACTERS`.
fn wanted() -> Vec<u16> {
    let ids = std::env::var("BENCH_PARTY").unwrap_or_else(|_| "hiro,rin,hana".into());
    (ids.split(','))
        .map(|id| {
            let c = assets::CHARACTER_IDS.iter().position(|&c| c == id);
            c.unwrap_or_else(|| panic!("no character {id}: {:?}", assets::CHARACTER_IDS)) as u16
        })
        .collect()
}

/// The `p`th percentile of `values`, sorted.
fn percentile(values: &[u32], p: usize) -> u32 {
    values
        .get((values.len().saturating_sub(1)) * p / 100)
        .copied()
        .unwrap_or(0)
}

/// The bot calls a monster by a card it has a spare one of, in a fight to
/// spend it on.
#[test]
fn bots_call() {
    let call = (0..SKILLS.len()).find(|&s| SKILLS[s].kind == Kind::Call);
    let card = (0..CARD_COUNT).find(|&c| crate::cards::callable(c));
    let (call, card) = (call.unwrap(), card.unwrap());
    let mut kit = Kit::of([Stats::new(0)].into_iter().collect());
    kit.party[0].learnt[call] = 1;
    kit.bag[assets::CARD_CASE] = 1;
    let mut called = |spend| {
        kit.cards.add(crate::cards::Card::plain(card));
        let foe = assets::CARDS[card].calls[0];
        fight(&[foe], &mut kit.clone(), 1, Player::CASUAL, spend).called
    };
    assert_eq!([called(true), called(false), called(true)], [0, 0, 1]);
}

#[test]
#[ignore = "a benchmark: BENCH_MONSTER=name, see the module"]
fn bench() {
    let var = |name: &str, default: u32| {
        std::env::var(name)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    let names = std::env::var("BENCH_MONSTER").unwrap_or_else(|_| "Kagemaru".into());
    for name in names.split(',') {
        // By its name, any case.
        let monster = (MONSTERS
            .iter()
            .position(|m| m.name.eq_ignore_ascii_case(name)))
        .unwrap_or_else(|| {
            let names: Vec<&str> = MONSTERS.iter().map(|m| m.name).collect();
            panic!("no monster {name}: {names:?}")
        });
        bench_one(monster as u16, &var);
    }
}

/// The runs against `monster`, summed up.
fn bench_one(monster: u16, var: &dyn Fn(&str, u32) -> u32) {
    let kit = kit();
    let (runs, first) = (var("BENCH_RUNS", 1000), var("BENCH_SEED", 1));
    let results: Vec<Run> = (first..first + runs)
        .map(|seed| {
            let player = Player::chosen(&[Player::CASUAL])[0];
            fight(&[monster], &mut kit.clone(), seed, player, true)
        })
        .collect();

    let who: Vec<String> = (kit.party.iter())
        .map(|s| {
            format!(
                "{} (HP {}, MP {}, ATK {}, DEF {})",
                s.name,
                s.most_hp(),
                s.most_mp(),
                s.get(Stat::Attack),
                s.get(Stat::Defense)
            )
        })
        .collect();
    let mut out = format!(
        "{} against {}, {runs} runs from seed {first}\n",
        MONSTERS[usize::from(monster)].name,
        who.join(", ")
    );
    let won: Vec<&Run> = results.iter().filter(|r| r.won == Some(true)).collect();
    let lost = results.iter().filter(|r| r.won == Some(false)).count();
    let _ = writeln!(
        out,
        "won {} ({}%), lost {lost}, called off {}",
        won.len(),
        won.len() * 100 / results.len().max(1),
        results.len() - won.len() - lost
    );
    let stat = |f: fn(&Run) -> u32| {
        let mut v: Vec<u32> = won.iter().map(|r| f(r)).collect();
        v.sort_unstable();
        format!(
            "{} ({}–{})",
            percentile(&v, 50),
            percentile(&v, 10),
            percentile(&v, 90)
        )
    };
    if !won.is_empty() {
        let _ = writeln!(
            out,
            "won, median (10th–90th): turns {}, HP left {}%, MP left {}%",
            stat(|r| r.turns),
            stat(|r| r.hp),
            stat(|r| r.mp)
        );
    }
    let mut used = Vec::new();
    for i in 0..ITEM_COUNT {
        let total: u32 = results.iter().map(|r| u32::from(r.used[i])).sum();
        if total > 0 {
            used.push(format!(
                "{} {:.2}",
                assets::ITEM_IDS[i],
                f64::from(total) / f64::from(runs)
            ));
        }
    }
    if !used.is_empty() {
        let _ = writeln!(out, "used a run: {}", used.join(", "));
    }
    println!("{out}");
    if let Ok(path) = std::env::var("BENCH_CSV") {
        let mut csv = String::from("seed,won,turns,ticks,hp_left,mp_left,items_used\n");
        for r in &results {
            let won = match r.won {
                Some(true) => "won",
                Some(false) => "lost",
                None => "off",
            };
            let used: u32 = r.used.iter().map(|&n| u32::from(n)).sum();
            let _ = writeln!(
                csv,
                "{},{won},{},{},{},{},{used}",
                r.seed, r.turns, r.ticks, r.hp, r.mp
            );
        }
        std::fs::write(&path, csv).unwrap();
    }
}

/// A save of `kit` before the boss of `way`: where it's met, the flags set
/// by then, to load and play the fight.
fn save_at(way: &Way, kit: &Kit) -> Vec<u8> {
    let mut game = Game::with_map(Map::new(assets::MAPS[way.map]), way.at);
    (game.party, game.inventory) = (kit.party.clone(), kit.bag);
    (game.gold, game.cards) = (kit.gold, kit.cards.clone());
    for &f in &way.flags {
        game.flags[usize::from(f)] = true;
    }
    game.save_to(0);
    let (_, bytes) = game.to_store.take().expect("saved");
    assert!(Save::decode(&bytes).is_some_and(|s| s.party.len() == kit.party.len()));
    bytes.to_vec()
}

/// Whether `BENCH_TWEAK` has `how` with `item`: `without=item`, `with=item`.
fn tweaks(how: &str, item: usize) -> bool {
    let tweaks = std::env::var("BENCH_TWEAK").unwrap_or_default();
    (tweaks.split(',')).any(|t| t.split_once('=') == Some((how, assets::ITEM_IDS[item])))
}

/// Whether `item` is for sale, `BENCH_TWEAK=without=item` aside.
fn sold(item: u16) -> bool {
    !tweaks("without", item.into())
}

/// What `player` buys with `kit`'s gold from `wares`, asleep by the shops:
/// gear better than what's worn, as they pick it, put on at once; then
/// enough to keep so many things healing HP, and MP, the most for the
/// gold first.
fn shop(kit: &mut Kit, wares: &[(u16, u16)], player: Player) {
    if player.buying == Buying::Nothing {
        return;
    }
    let taste = player.gear.taste(false);
    let wares: Vec<(u16, u16)> = wares.iter().copied().filter(|&(i, _)| sold(i)).collect();
    // Gear: the best upgrade anyone gets, until none's left to afford.
    loop {
        let upgrade = (wares.iter().copied())
            .filter(|&(_, price)| u32::from(price) <= kit.gold)
            .filter_map(|(i, price)| {
                let whose = (kit.party.iter()).filter(|s| gear::better(s, i.into(), taste));
                let most = whose.map(|s| gear::worth(s, Some(i.into()), taste)).max();
                Some((most?, i, price))
            })
            .max_by_key(|&(most, ..)| most);
        let Some((_, item, price)) = upgrade else {
            break;
        };
        kit.gold -= u32::from(price);
        crate::items::add(&mut kit.bag, item.into(), 1);
        outfit(kit, taste);
    }
    let Buying::Supplies { heal, mp } = player.buying else {
        return;
    };
    for (keep, mp_too) in [(heal, false), (mp, true)] {
        let of = |i: usize| match ITEMS[i].effect {
            Effect::Heal(n) | Effect::HealAll(n) if !mp_too && n >= FILLING => n,
            Effect::Mp(n) if mp_too => n,
            _ => 0,
        };
        let best = (wares.iter().copied())
            .filter(|&(i, _)| of(usize::from(i)) > 0)
            .max_by_key(|&(i, price)| {
                u32::from(of(usize::from(i))) * 100 / u32::from(price.max(1))
            });
        let Some((item, price)) = best else { continue };
        let had = |bag: &[u8; ITEM_COUNT]| {
            (0..ITEM_COUNT)
                .filter(|&i| of(i) > 0)
                .map(|i| u32::from(bag[i]))
                .sum::<u32>()
        };
        while had(&kit.bag) < u32::from(keep) && u32::from(price) <= kit.gold {
            kit.gold -= u32::from(price);
            crate::items::add(&mut kit.bag, item.into(), 1);
        }
    }
}

/// `player`'s games of cards with those met by round `now` and not played
/// yet, all of theirs at once, as long as there's a hand to play.
fn play_cards(kit: &mut Kit, way: &Way, now: usize, player: Player, seed: u32) {
    let mut game = card_bench::table(kit.cards.clone(), seed);
    for opponent in way.games.iter().filter(|g| g.round <= now) {
        if kit.played.contains(&opponent.who) || game.cards.total() < HAND {
            continue;
        }
        kit.played.push(opponent.who);
        for _ in 0..player.games {
            card_bench::play(&mut game, opponent, player.plays);
        }
    }
    kit.cards = game.cards;
}

/// `player`'s fishing at each water met by round `now` and not fished yet,
/// with the rod, while there's bait.
fn go_fishing(kit: &mut Kit, way: &Way, now: usize, player: Player, seed: u32) {
    let case = kit.bag[assets::CARD_CASE] > 0;
    for bank in way.banks.iter().filter(|bank| bank.round <= now) {
        let bites = player.bites.min(kit.bag[assets::BAIT].into());
        if kit.bag[assets::FISHING_ROD] == 0 || bites == 0 || kit.fished.contains(&bank.map) {
            continue;
        }
        kit.fished.push(bank.map);
        let seed = seed.wrapping_add(bank.map as u32);
        let fished = bot::fish(bank, bites, player.slow, case, seed);
        kit.bag[assets::BAIT] -= fished.bites as u8;
        kit.bites += fished.bites;
        kit.caught += fished.caught.len() as u32;
        for gain in fished.caught {
            match gain {
                Gain::Item(i) => _ = crate::items::add(&mut kit.bag, i, 1),
                Gain::Card(card) => kit.cards.add(Card::new(card, &mut kit.rng)),
                Gain::Cards => {}
            }
        }
    }
}

/// The snake's trade: Scales for the cards set free before, then spare
/// cards for Scales, the worst of a kind first, but for a few to call with
/// the Call Scroll, or one for the forge; Scales for full rows, once each;
/// then a scroll of each kind from `wares` that nobody has, those worth a
/// slot, the best and then the cheapest first.
fn barter(kit: &mut Kit, wares: &[(u16, u16)]) {
    if wares.is_empty() {
        return;
    }
    let freed = std::mem::take(&mut kit.cards.freed);
    crate::items::add(&mut kit.bag, assets::SCALE, freed);
    let has = |kit: &Kit, scroll: usize, skill: usize| {
        let slotted =
            |s: &Stats| (s.scrolls.iter().flatten()).any(|x| usize::from(x.scroll) == scroll);
        // Another Scan Scroll's for mastering it.
        let knows = |s: &Stats| match SKILLS[skill].kind {
            Kind::Scan => s.mastered(skill),
            _ => s.learnt[skill] > 0,
        };
        let theirs = |s: &Stats| knows(s) || slotted(s);
        kit.bag[scroll] > 0 || kit.party.iter().any(theirs)
    };
    let calls = (0..ITEM_COUNT).any(|i| {
        crate::skills::taught(i).is_some_and(|s| SKILLS[s].kind == Kind::Call && has(kit, i, s))
    });
    for card in 0..CARD_COUNT {
        let forged = |i: &crate::items::ItemDef| i.forged.as_ref().is_some_and(|r| r.card == card);
        let keep = match calls && crate::cards::callable(card) {
            true => CALLS_KEPT,
            false if ITEMS.iter().any(forged) => 2,
            false => 1,
        };
        while kit.cards.count(card) > keep
            && let Some(spare) = kit.cards.take_worst(card)
        {
            crate::items::add(&mut kit.bag, assets::SCALE, spare.strength());
        }
    }
    let counts = kit.cards.counts();
    for (row, cards) in counts.chunks(assets::CARD_ROW).enumerate() {
        if !kit.rows[row] && cards.iter().all(|&n| n > 0) {
            kit.rows[row] = true;
            crate::items::add(&mut kit.bag, assets::SCALE, ROW_SCALES[row]);
        }
    }
    let mut wanted: Vec<(usize, u16)> = (wares.iter())
        .map(|&(i, price)| (usize::from(i), price))
        .filter(|&(i, _)| rank(i) > 0 && crate::skills::taught(i).is_some_and(|s| !has(kit, i, s)))
        .collect();
    wanted.sort_by_key(|&(i, price)| (std::cmp::Reverse(rank(i)), price));
    for (scroll, price) in wanted {
        if u16::from(kit.bag[assets::SCALE]) >= price {
            kit.bag[assets::SCALE] -= price as u8;
            crate::items::add(&mut kit.bag, scroll, 1);
        }
    }
}

/// Round for what they couldn't get to before, by round `now`: behind a
/// bush, hidden, for a song; and the songs there are to learn.
fn search(kit: &mut Kit, way: &Way, now: usize) {
    kit.sought.resize(way.finds.len(), false);
    // One thing may open up another: the flute the songs.
    for _ in 0..2 {
        for (n, find) in way.finds.iter().enumerate() {
            let there = !find.takes.nothing() && find.round <= now && find.beat.is_none();
            if there && !kit.sought[n] && can(kit, find.takes) {
                kit.sought[n] = true;
                take(kit, find);
            }
        }
        for &(round, song, takes) in &way.songs {
            let flute = kit.plays && kit.bag[assets::PAN_FLUTE] > 0;
            if round <= now && flute && !kit.songs.contains(&song) && can(kit, takes) {
                kit.songs.push(song);
            }
        }
    }
}

/// Whether `kit`'s party has all it `takes`.
fn can(kit: &Kit, takes: Takes) -> bool {
    takes.each().all(|bit| match bit {
        Takes::FLUTE => kit.plays && kit.bag[assets::PAN_FLUTE] > 0,
        skill => has(kit, skill),
    })
}

/// `find` in the bag, or along.
fn take(kit: &mut Kit, find: &Find) {
    match find.what {
        Found::Item(i) => _ = crate::items::add(&mut kit.bag, i.into(), 1),
        Found::Card(c) => kit.cards.add(Card::new(c.into(), &mut kit.rng)),
        Found::Gold(n) => kit.gold += n,
        Found::Member(c) => {
            let along = kit.party.iter().any(|s| s.character == c);
            if !along && wanted().contains(&c) {
                let _ = kit.party.push(Stats::new(c));
            }
        }
        Found::Limit(c) => {
            let who = kit.party.iter_mut().find(|s| s.character == c);
            if let Some(stats) = who {
                stats.limit = Some(LIMIT_FULL);
            }
        }
    }
}

/// Scan★, that shows what's hidden.
fn scan_star() -> usize {
    usize::from(assets::REVEAL_SPELLS[0])
}

/// Whether anyone in `kit`'s party can cast `skill` on the map: knowing it,
/// learning it, or from a scroll in the bag; one beside a mastered one,
/// having mastered that.
fn has(kit: &Kit, skill: usize) -> bool {
    match SKILLS[skill].kind {
        Kind::Star { of, own: false, .. }
        | Kind::Reveal { of }
        | Kind::Redeem { of }
        | Kind::Wake { of } => kit.party.iter().any(|s| s.mastered(of)),
        // Its scroll's no good for that.
        Kind::Steal => kit.party.iter().any(|s| s.knows(skill)),
        _ => {
            let scroll = |i: usize| kit.bag[i] > 0 && crate::skills::taught(i) == Some(skill);
            let knows = |s: &Stats| s.spells().iter().any(|&(known, _)| known == skill);
            kit.party.iter().any(knows) || (0..ITEM_COUNT).any(scroll)
        }
    }
}

/// A rest on the way: everyone's HP and MP back.
fn rest(party: &mut Party) {
    for stats in party.iter_mut() {
        (stats.hp, stats.mp) = (stats.most_hp(), stats.most_mp());
    }
}

/// A night's sleep: a rest, and calm again, their gauges empty.
fn sleep(party: &mut Party) {
    rest(party);
    for stats in party.iter_mut() {
        stats.limit = stats.limit.map(|_| 0);
    }
}

/// How a scroll ranks for an empty slot: Call, strikes and Scan, then Care,
/// then stats and Card.
fn rank(scroll: usize) -> u8 {
    match crate::skills::taught(scroll).map(|s| SKILLS[s].kind) {
        Some(Kind::Call) => 4,
        Some(Kind::Spell(..) | Kind::Tech(..) | Kind::Scan) => 3,
        Some(Kind::Heal(_)) => 2,
        Some(Kind::Gain(..) | Kind::Card) => 1,
        _ => 0,
    }
}

/// A journey to a boss, see [`journey`].
struct Journey {
    /// The fight with the boss; lost before it began if they got `stuck`.
    fight: Run,
    /// What the party came to it with.
    kit: Kit,
    /// How often it was beaten on the way.
    beaten: u32,
    /// The monster that beat them [`TRIES`] times, for good.
    stuck: Option<u16>,
}

/// A step of a journey.
enum Step<'w> {
    /// Home, for a night's sleep and the shops.
    Home,
    Find(&'w Find),
    /// Monsters together, on a map.
    Fight(usize, &'w [u16]),
}

/// The steps of a journey, each in its round: home before each round with
/// a fight in it, then who joins, and what's found where there's nobody to
/// fight, then map after map its monsters and what's behind them. Each lap
/// after the first only the monsters, but no bosses.
fn steps(way: &Way, laps: usize) -> Vec<(usize, Step<'_>)> {
    let mut steps = vec![(0, Step::Home)];
    for round in 0..=way.round {
        let foes = way.foes.iter().filter(|f| f.0 == round);
        let mut maps: Vec<usize> = foes.clone().map(|f| f.1).collect();
        maps.dedup();
        let finds = || (way.finds.iter()).filter(|f| f.round == round && f.takes.nothing());
        let joins = |f: &Find| matches!(f.what, Found::Member(_));
        let safe = finds().filter(|f| !maps.contains(&f.map) || joins(f));
        steps.extend(safe.map(|f| (round, Step::Find(f))));
        if !maps.is_empty() {
            steps.push((round, Step::Home));
        }
        for &map in &maps {
            let there = foes.clone().filter(|f| f.1 == map);
            steps.extend(there.map(|f| (round, Step::Fight(map, &f.2[..]))));
            let behind = finds().filter(|f| f.map == map && !joins(f));
            steps.extend(behind.map(|f| (round, Step::Find(f))));
        }
    }
    for _ in 1..laps {
        steps.push((way.round, Step::Home));
        // Bosses don't come back.
        let boss = |m: &u16| MONSTERS[usize::from(*m)].boss;
        let foes = way.foes.iter().filter(|f| !f.2.iter().any(boss));
        steps.extend(foes.map(|(_, map, foes)| (way.round, Step::Fight(*map, &foes[..]))));
    }
    steps
}

/// A night at home in round `now`: everyone's HP and MP back, and what
/// `player` does there: the garden, fishing, the forge, cards, shops,
/// cooking, the snake, a look round with Scan★, and what's not worn sold.
fn home(kit: &mut Kit, way: &Way, now: usize, player: Player, seed: u32) {
    sleep(&mut kit.party);
    kitchen::pick(kit);
    if player.kitchen > Kitchen::Never {
        kitchen::trade(kit, way, now);
    }
    if player.bites > 0 {
        go_fishing(kit, way, now, player, seed);
    }
    let taste = player.gear.taste(false);
    if taste.all {
        gear::redeem(kit, taste);
        gear::forge(kit, way, now, taste);
    }
    let had = kit.gold;
    shop(kit, &by_now(kit, &way.wares, now), player);
    kit.spent += had - kit.gold;
    if player.kitchen > Kitchen::Never {
        let wares = by_now(kit, &way.wares, now);
        kitchen::cook(kit, way, &wares, now, player);
        kitchen::sow(kit, way, &wares, now, player);
    }
    if player.games > 0 {
        play_cards(kit, way, now, player, seed);
        barter(kit, &by_now(kit, &way.scale_wares, now));
    }
    search(kit, way, now);
    if player.robs {
        thief::rob(kit, way, now);
    }
    outfit(kit, taste);
    kit.note();
    if taste.all {
        gear::clear_out(kit, way, now, taste);
        outfit(kit, taste);
    }
}

/// What's sold in round `now` of `wares` where `kit`'s party can get to, each
/// item at its lowest price.
fn by_now(kit: &Kit, wares: &[Ware], now: usize) -> Vec<(u16, u16)> {
    let mut sold: Vec<(u16, u16)> = (wares.iter())
        .filter(|ware| ware.round <= now && can(kit, ware.takes))
        .map(|ware| (ware.item, ware.price))
        .collect();
    sold.sort_unstable();
    sold.dedup_by_key(|w| w.0);
    sold
}

/// One journey to `boss`, the party of those [`wanted`]: from round to
/// round, taking what's found and fighting each monster once, asleep
/// whenever under half their HP, dressed and slotted after each fight.
/// Beaten, it's back to where they last slept, as they were; [`TRIES`]
/// times by the same, they're stuck. Then, rested, the boss.
fn journey(way: &Way, seed: u32, player: Player) -> Journey {
    let mix = |n: usize| seed.wrapping_mul(0x9e37_79b9).wrapping_add(n as u32);
    let mut kit = Kit::of(Party::new());
    kit.rng = mix(0) | 1;
    kit.plays = player.flute > 0;
    let leader = Stats::new(0);
    let _ = kit.party.push(leader);
    let calls = |&i: &usize| crate::skills::taught(i).is_some_and(|s| SKILLS[s].kind == Kind::Call);
    if let (Some(call), Some(scroll)) = (player.call, (0..ITEM_COUNT).find(calls)) {
        kit.bag[scroll] = call.into();
        kit.bag[assets::CARD_CASE] |= u8::from(call);
    }
    for item in (0..ITEM_COUNT).filter(|&i| tweaks("with", i)) {
        kit.bag[item] += 1;
    }
    let steps = steps(way, player.laps);
    // Where they last slept, and how often each step beat them.
    let mut saved = (0, kit.clone());
    let mut lost = vec![0; steps.len()];
    let (mut at, mut beaten) = (0, 0);
    while let Some((now, step)) = steps.get(at) {
        match *step {
            Step::Home => {
                home(&mut kit, way, *now, player, mix(at) | 1);
                saved = (at + 1, kit.clone());
            }
            Step::Find(find) => {
                let had = kit.clone();
                let seed = mix(at).wrapping_add(beaten * 7919);
                let won = (find.beat)
                    .is_none_or(|m| fight(&[m], &mut kit, seed, player, false).won == Some(true));
                // Lost, they leave it.
                match won {
                    true => take(&mut kit, find),
                    false => kit = had,
                }
            }
            Step::Fight(map, foes) => {
                let hp = |of: fn(&Stats) -> u16| -> u32 {
                    kit.party.iter().map(|s| u32::from(of(s))).sum()
                };
                if hp(|s| s.hp) * 2 < hp(Stats::most_hp) {
                    match way.rest_near.contains(&map) {
                        true => rest(&mut kit.party),
                        false => home(&mut kit, way, *now, player, mix(at) | 1),
                    }
                    saved = (at, kit.clone());
                }
                let seed = mix(at).wrapping_add(beaten * 7919);
                // The most attack for a boss, if that's how they play.
                let boss = foes.iter().any(|&m| MONSTERS[usize::from(m)].boss);
                if boss && player.gear == Gear::SlotsThenPower {
                    outfit(&mut kit, player.gear.taste(true));
                    thief::get_ready(&mut kit, foes);
                }
                if fight(foes, &mut kit, seed, player, false).won != Some(true) {
                    (beaten, lost[at]) = (beaten + 1, lost[at] + 1);
                    if lost[at] == TRIES {
                        return Journey {
                            fight: Run::never(seed),
                            kit,
                            beaten,
                            stuck: Some(foes[0]),
                        };
                    }
                    (at, kit) = saved.clone();
                    continue;
                }
                outfit(&mut kit, player.gear.taste(false));
            }
        }
        kit.note();
        at += 1;
    }
    match way.rest_near.contains(&way.map) {
        true => rest(&mut kit.party),
        false => home(&mut kit, way, way.round, player, mix(at) | 1),
    }
    search(&mut kit, way, way.round);
    if player.robs {
        thief::rob(&mut kit, way, way.round);
    }
    kit.note();
    if player.gear == Gear::SlotsThenPower {
        outfit(&mut kit, player.gear.taste(true));
        thief::get_ready(&mut kit, &way.boss);
    }
    // Those joining just before it, as they come.
    for &c in &way.late {
        let _ = kit.party.push(Stats::new(c));
    }
    Journey {
        fight: fight(&way.boss, &mut kit.clone(), seed, player, true),
        kit,
        beaten,
        stuck: None,
    }
}

/// `BENCH_RUNS` journeys by `player`, or `runs` of them, each its own seed.
fn many(way: &Way, player: Player, runs: u32) -> Vec<Journey> {
    let number = |name: &str| std::env::var(name).ok().and_then(|v| v.parse().ok());
    let first = number("BENCH_SEED").unwrap_or(1u32);
    let runs = number("BENCH_RUNS").unwrap_or(runs);
    (first..first + runs)
        .map(|seed| journey(way, seed, player))
        .collect()
}

/// A journey to each boss in `BENCH_MONSTER` from the start, fighting all
/// on the way once, `BENCH_RUNS` times: how often they win, and how they
/// came.
#[test]
#[ignore = "a benchmark: BENCH_MONSTER=name, see the module"]
fn journeys() {
    let names = std::env::var("BENCH_MONSTER").unwrap_or_else(|_| "Cyclops".into());
    for name in names.split(',') {
        let boss = MONSTERS
            .iter()
            .position(|m| m.name.eq_ignore_ascii_case(name));
        let boss = boss.unwrap_or_else(|| panic!("no monster {name}")) as u16;
        let way = crate::world::way_to(boss).unwrap_or_else(|| panic!("{name} is never fought"));
        let mut met: Vec<(&str, usize)> = Vec::new();
        for &m in way.foes.iter().flat_map(|(_, _, g)| g) {
            let name = MONSTERS[usize::from(m)].name;
            match met.iter_mut().find(|(n, _)| *n == name) {
                Some((_, n)) => *n += 1,
                None => met.push((name, 1)),
            }
        }
        let met: Vec<String> = met.iter().map(|(n, k)| format!("{n} ×{k}")).collect();
        let mut items: Vec<&str> = (way.finds.iter())
            .filter_map(|find| match find.what {
                Found::Item(i) if find.takes.nothing() => Some(assets::ITEM_IDS[usize::from(i)]),
                _ => None,
            })
            .collect();
        items.sort_unstable();
        items.dedup();
        let with: Vec<&str> = way.boss[1..]
            .iter()
            .map(|&m| MONSTERS[usize::from(m)].name)
            .collect();
        let mut out = format!(
            "{name} (with {}), reached in round {}: {} fights on the way, {} monsters ({}); given {}\n",
            if with.is_empty() {
                "none".into()
            } else {
                with.join(", ")
            },
            way.round,
            way.foes.len(),
            way.foes.iter().map(|(_, _, g)| g.len()).sum::<usize>(),
            met.join(", "),
            items.join(", ")
        );
        for player in Player::chosen(&Player::ALL) {
            let results = many(&way, player, 1000);
            // The first journey's party at the boss, as a save to play it.
            if let Ok(path) =
                std::env::var("BENCH_SAVE_OUT").map(|p| p.replace("{player}", player.name))
            {
                let path = path.replacen('~', &std::env::var("HOME").unwrap_or_default(), 1);
                std::fs::write(&path, save_at(&way, &results[0].kit))
                    .unwrap_or_else(|e| panic!("{path}: {e}"));
                let _ = writeln!(out, "saved the {} party at {name} to {path}", player.name);
            }
            let won = results.iter().filter(|j| j.fight.won == Some(true)).count();
            let _ = writeln!(
                out,
                "{}: won {won} of {} ({}%)",
                player.name,
                results.len(),
                won * 100 / results.len().max(1)
            );
            let median = |mut v: Vec<u32>| {
                v.sort_unstable();
                format!(
                    "{} ({}–{})",
                    percentile(&v, 50),
                    percentile(&v, 10),
                    percentile(&v, 90)
                )
            };
            let _ = writeln!(
                out,
                "beaten on the way: {}; gold at the boss: {}; cards: {}; caught {} of {} bites",
                median(results.iter().map(|j| j.beaten).collect()),
                median(results.iter().map(|j| j.kit.gold).collect()),
                median((results.iter().map(|j| j.kit.cards.total() as u32)).collect()),
                median(results.iter().map(|j| j.kit.caught).collect()),
                median(results.iter().map(|j| j.kit.bites).collect())
            );
            let mut stuck: Vec<(usize, &str)> = Vec::new();
            for m in results.iter().filter_map(|j| j.stuck) {
                let name = MONSTERS[usize::from(m)].name;
                match stuck.iter_mut().find(|(_, n)| *n == name) {
                    Some((n, _)) => *n += 1,
                    None => stuck.push((1, name)),
                }
            }
            stuck.sort_unstable_by_key(|s| std::cmp::Reverse(s.0));
            if !stuck.is_empty() {
                let by: Vec<String> = stuck.iter().map(|(n, by)| format!("{by} ×{n}")).collect();
                let _ = writeln!(out, "stuck at: {}", by.join(", "));
            }
            let timed_out = results.iter().filter(|j| j.fight.won.is_none()).count();
            let _ = writeln!(
                out,
                "the boss: {} turns, party HP left {}%, its HP left {}%; called {} to it; timed out: {timed_out}",
                median(results.iter().map(|j| j.fight.turns).collect()),
                median(results.iter().map(|j| j.fight.hp).collect()),
                median(results.iter().map(|j| j.fight.foe).collect()),
                median(results.iter().map(|j| j.fight.called).collect())
            );
            // How each who came did, and what they'd learnt.
            let came: Vec<&Journey> = results.iter().filter(|j| j.stuck.is_none()).collect();
            let party = came.first().map_or(&[][..], |j| &j.kit.party[..]);
            for (m, stats) in party.iter().enumerate() {
                let of = |f: fn(&Stats) -> u16| {
                    median(came.iter().map(|j| u32::from(f(&j.kit.party[m]))).collect())
                };
                let _ = writeln!(
                    out,
                    "{}: HP {}, MP {}, ATK {}, DEF {}",
                    stats.name,
                    of(|s| s.most_hp()),
                    of(|s| s.most_mp()),
                    of(|s| s.get(Stat::Attack)),
                    of(|s| s.get(Stat::Defense))
                );
                let mut learnt: Vec<String> = Vec::new();
                for skill in 0..SKILLS.len() {
                    let k = came
                        .iter()
                        .filter(|j| j.kit.party[m].learnt[skill] > 0)
                        .count();
                    if k > 0 {
                        learnt.push(format!("{} {}%", SKILLS[skill].name, k * 100 / came.len()));
                    }
                }
                if !learnt.is_empty() {
                    let _ = writeln!(out, "  learnt: {}", learnt.join(", "));
                }
            }
        }
        println!("{out}");
    }
}

/// Something measured of the journeys to one fight: what it's called, and
/// how.
type Measure = (&'static str, fn(&[Journey]) -> u32);

/// What [`balance`] shows.
const MEASURES: [Measure; 13] = [
    ("won %", |all| {
        let won = all.iter().filter(|j| j.fight.won == Some(true)).count();
        (won * 100 / all.len().max(1)) as u32
    }),
    ("turns", |all| middle(all, |j| j.fight.turns)),
    ("HP left %", |all| middle(all, |j| j.fight.hp)),
    ("beaten before", |all| middle(all, |j| j.beaten)),
    ("stuck %", |all| {
        let stuck = all.iter().filter(|j| j.stuck.is_some()).count();
        (stuck * 100 / all.len().max(1)) as u32
    }),
    ("spells known", |all| {
        middle(all, |j| {
            let learnt = |s: &Stats| s.learnt.iter().filter(|&&n| n > 0).count() as u32;
            j.kit.party.iter().map(learnt).sum()
        })
    }),
    ("gold spent", |all| middle(all, |j| j.kit.spent)),
    ("gold left", |all| middle(all, |j| j.kit.gold)),
    ("cards", |all| middle(all, |j| j.kit.cards.total() as u32)),
    ("called", |all| middle(all, |j| j.fight.called)),
    ("limit breaks", |all| middle(all, |j| j.fight.limits)),
    ("offers taken", |all| middle(all, |j| j.fight.offers)),
    ("fish", |all| middle(all, |j| j.kit.caught)),
];

/// The median of `of` over all journeys.
fn middle(all: &[Journey], of: fn(&Journey) -> u32) -> u32 {
    let mut values: Vec<u32> = all.iter().map(of).collect();
    values.sort_unstable();
    percentile(&values, 50)
}

/// The balance of the whole way: journeys to each monster in
/// `BENCH_MONSTER` by each kind of player, a row each, kept in the file
/// `BALANCE`; the next time what's changed since is shown beside it. With
/// `BENCH_KEEP` set, or no file yet, it's this time's that's kept.
#[test]
#[ignore = "a benchmark: just balance"]
fn balance() {
    let path = std::env::var("BALANCE").expect("BALANCE, the file it's kept in");
    let kept = std::fs::read_to_string(&path).unwrap_or_default();
    let names = std::env::var("BENCH_MONSTER").expect("BENCH_MONSTER, who to fight");
    let mut now = String::new();
    let wide = 14;
    let mut head = format!("{:<20}", "");
    for (measure, _) in MEASURES {
        let _ = write!(head, "{measure:>wide$}");
    }
    println!("{head}");
    for name in names.split(',') {
        let boss = (MONSTERS.iter()).position(|m| m.name.eq_ignore_ascii_case(name));
        let boss = boss.unwrap_or_else(|| panic!("no monster {name}")) as u16;
        let way = crate::world::way_to(boss).unwrap_or_else(|| panic!("{name} is never fought"));
        for player in Player::chosen(&Player::ALL) {
            let all = many(&way, player, 100);
            let who = format!("{name} {}", player.name);
            let mut row = format!("{who:<20}");
            for (measure, of) in MEASURES {
                let (key, value) = (format!("{who}: {measure}"), of(&all));
                let was = (kept.lines()).find_map(|line| {
                    let was = line.strip_prefix(&key)?.trim();
                    was.parse::<u32>().ok()
                });
                let shown = match was {
                    Some(was) if was != value => format!("{was} > {value}"),
                    _ => format!("{value}"),
                };
                let _ = write!(row, "{shown:>wide$}");
                let _ = writeln!(now, "{key} {value}");
            }
            println!("{row}");
        }
    }
    if kept.is_empty() || std::env::var("BENCH_KEEP").is_ok_and(|v| !v.is_empty()) {
        std::fs::write(&path, now).unwrap_or_else(|e| panic!("{path}: {e}"));
        println!("Kept in {path}, to compare with.");
    } else {
        println!("Was > is, since what's kept in {path}.");
    }
}

/// How many of a hundred of each kind of player have what things on the maps
/// take, in the end, or by the time they get to `BENCH_MONSTER`: a table, a
/// skill a row, and where it opens something; two more of what they've ever
/// had, gear and food, and where it comes from; and what they steal, how
/// many a journey.
#[test]
#[ignore = "a benchmark: just reach"]
fn reach() {
    let name = std::env::var("BENCH_MONSTER").unwrap_or_default();
    let way = match (MONSTERS.iter()).position(|m| m.name.eq_ignore_ascii_case(&name)) {
        Some(boss) => crate::world::way_to(boss as u16),
        None if name.is_empty() => crate::world::way_through(),
        None => panic!("no monster {name}"),
    };
    let way = way.unwrap_or_else(|| panic!("{name} is never fought"));
    let players = Player::chosen(&Player::ALL);
    let journeys: Vec<Vec<Journey>> = players.iter().map(|&p| many(&way, p, 100)).collect();
    let mut head = format!("{:<12}", "");
    for player in &players {
        let _ = write!(head, "{:>8}", player.name);
    }
    let row = |name: &str, has: &dyn Fn(&Kit) -> bool, places: BTreeSet<String>| {
        let mut row = format!("{name:<12}");
        for all in &journeys {
            let n = all.iter().filter(|j| has(&j.kit)).count();
            let _ = write!(row, "{:>7}%", n * 100 / all.len().max(1));
        }
        let places: Vec<String> = places.into_iter().collect();
        println!("{row}  {}", places.join(", "));
    };
    println!("{head}  opens");
    for (skill, places) in crate::world::takes() {
        let name = match skill {
            Some(s) if s == scan_star() => "Scan*",
            Some(s) => &SKILLS[s].name,
            None => "a code heard",
        };
        row(name, &|kit| skill.is_none_or(|s| has(kit, s)), places);
    }
    let gear = |i: usize| matches!(ITEMS[i].effect, Effect::Equip(..));
    for wanted in [&gear as &dyn Fn(usize) -> bool, &crate::world::food] {
        println!("\n{head}  comes from");
        for (item, places) in crate::world::sources(wanted) {
            row(ITEMS[item].name, &|kit| kit.had[item], places);
        }
    }
    println!("\n{head}  stolen a journey, from whom");
    let mean = |name: &str, of: &dyn Fn(&Kit) -> usize, from: &str| {
        let mut row = format!("{name:<12}");
        for all in &journeys {
            let n: usize = all.iter().map(|j| of(&j.kit)).sum();
            let _ = write!(row, "{:>8.2}", n as f64 / all.len().max(1) as f64);
        }
        println!("{row}  {from}");
    };
    mean("tries", &|kit| kit.tries as usize, "");
    mean("robbed", &|kit| kit.robbed.len(), "people");
    mean("taken", &|kit| kit.stolen.len(), "");
    let monsters = MONSTERS.iter().flat_map(|def| {
        let things = def.steals.iter().map(|&(item, _)| Loot::Item(item));
        things.map(|loot| (def.name, loot))
    });
    let people = way.victims.iter().flat_map(|victim| {
        let things = victim.pockets.things.iter().map(|&(loot, _)| loot);
        things.map(|loot| (victim.name, loot))
    });
    let mut told: Vec<(&str, Loot)> = Vec::new();
    for thing in monsters.chain(people) {
        let of = |kit: &Kit| kit.stolen.iter().filter(|s| **s == thing).count();
        if !told.contains(&thing) && journeys.iter().flatten().any(|j| of(&j.kit) > 0) {
            told.push(thing);
            mean(&crate::stealing::named(thing.1).1, &of, thing.0);
        }
    }
}

/// A way with nothing on it, for tests.
fn nowhere() -> Way {
    Way {
        round: 0,
        finds: Vec::new(),
        late: Vec::new(),
        foes: Vec::new(),
        rest_near: Default::default(),
        boss: Vec::new(),
        flags: Vec::new(),
        map: 0,
        at: crate::Point::zero(),
        wares: Vec::new(),
        scale_wares: Vec::new(),
        games: Vec::new(),
        banks: Vec::new(),
        forges: Vec::new(),
        songs: Vec::new(),
        swaps: Vec::new(),
        victims: Vec::new(),
    }
}

/// What a foe offers is taken up at once, but an expert keeps what heals
/// till it's needed.
#[test]
fn bots_take_up_offers() {
    let arena = crate::battle_tests::arena(crate::fixtures::monster("Host"));
    let mut game = Game::with_map(Map::new(arena), crate::Point::new(46, 46));
    (game.party[0].max_hp, game.party[0].hp) = (999, 999);
    let offered = |game: &Game| {
        let battle = game.battle.as_ref()?;
        battle.offer(&game.party).filter(|_| battle.commanding())
    };
    let offer = (0..5000).find_map(|tick| {
        if let Some(battle) = game.battle.as_mut().filter(|b| b.commanding()) {
            battle.choose(Choice::Defend);
        }
        let a = tick % 2 == 0;
        game.update(Buttons {
            a,
            ..Buttons::default()
        });
        offered(&game)
    });
    let (e, n) = offer.expect("nothing offered");
    let taken = |game: &Game| {
        let battle = game.battle.as_ref().unwrap();
        let kit = Kit::of(game.party.clone());
        Player::ALL
            .map(|player| decide(game, battle, 0, player, false, &kit) == Choice::Offer(e, n))
    };
    assert_eq!(taken(&game), [true, true, false]);
    game.party[0].hp = 99;
    assert_eq!(taken(&game), [true; 3]);
}

/// A limit break learnt on the way is done once its gauge is full, at a
/// boss or for the party when it's hurt; slept on, it's empty again.
#[test]
fn bots_do_their_limit_breaks() {
    let boss = (0..MONSTERS.len()).find(|&m| MONSTERS[m].boss && MONSTERS[m].points.is_empty());
    let foe = boss.unwrap() as u16;
    for (c, def) in assets::CHARACTERS.iter().enumerate() {
        let Some(limit) = &def.limit else { continue };
        let mut kit = Kit::of(std::iter::once(Stats::new(c as u16)).collect());
        let learnt = Find {
            round: 0,
            map: 0,
            takes: Takes::default(),
            beat: None,
            what: Found::Limit(c as u16),
        };
        take(&mut kit, &learnt);
        assert!(kit.party[0].at_limit(), "{} never learnt it", def.name);
        let mut slept = kit.party.clone();
        sleep(&mut slept);
        assert_eq!(slept[0].limit, Some(0));
        // Hurt, but not beaten before their turn.
        let stats = &mut kit.party[0];
        (stats.max_hp, stats.hp, stats.speed) = (5000, 1900, 99);
        let run = fight(&[foe], &mut kit, 1, Player::CASUAL, true);
        assert!(run.limits > 0, "{} never did {}", def.name, limit.name);
    }
}

/// Songs played in battle note by note, one of several learnt or the only
/// one: right, everyone has its boost; a note wrong, nobody.
#[test]
fn songs_are_played_note_by_note() {
    let boosts = |s: &usize| matches!(SONGS[*s].battle, Some(SongEffect::Boost(_)));
    let learnt: Vec<usize> = (0..SONGS.len()).filter(boosts).collect();
    for songs in [&learnt[..], &learnt[..1]] {
        for (song, right) in songs.iter().flat_map(|&s| [(s, true), (s, false)]) {
            let arena = crate::battle_tests::arena_of(&[0]);
            let mut game = Game::with_map(Map::new(arena), crate::Point::new(46, 46));
            for &song in songs {
                game.flags[usize::from(SONGS[song].flag)] = true;
            }
            game.inventory[assets::PAN_FLUTE] = 1;
            game.party[0].speed = 99;
            let mut notes = song_presses(song, songs.len() > 1, right);
            let mut chosen = false;
            let mut boosted = false;
            for tick in 0..3000 {
                let pressed = match (&game.flute, &mut game.battle) {
                    (Some(_), _) if tick % NOTE_APART == 0 => notes.pop_front().unwrap_or_default(),
                    (None, Some(battle)) if battle.choosing() == Some(0) && !chosen => {
                        chosen = true;
                        battle.choose(Choice::Song(song));
                        Buttons::default()
                    }
                    _ => Buttons::default(),
                };
                game.update(pressed);
                let battle = game.battle.as_ref();
                boosted |= battle.is_some_and(|b| b.boost(Fighter::Party(0)).is_some());
            }
            assert!(chosen && notes.is_empty(), "never played");
            assert_eq!(boosted, right, "{}", SONGS[song].name);
        }
    }
}

/// A fight comes about with more cards than the player keeps, too: some go
/// free first.
#[test]
fn too_many_cards_stop_no_fight() {
    let mut kit = Kit::of(std::iter::once(Stats::new(0)).collect());
    kit.cards = card_bench::collected(&[0; crate::cards::KEPT + 1], &mut 1);
    assert!(kit.cards.too_many());
    let run = fight(&[0], &mut kit, 1, Player::CASUAL, false);
    assert!(run.turns > 0 && !kit.cards.too_many());
}

/// The snake takes spare cards, never the last of a kind, pays for those
/// set free, and sells one of what nobody has.
#[test]
fn spare_cards_buy_scrolls() {
    let mut kit = Kit::of(std::iter::once(Stats::new(0)).collect());
    kit.cards = card_bench::collected(&[0; 4], &mut 1);
    kit.cards.freed = 2;
    let worth: u8 = kit.cards.all[1..].iter().map(|c| c.strength()).sum();
    let scroll = (0..ITEM_COUNT).find(|&i| rank(i) == 3).unwrap();
    for _ in 0..2 {
        barter(&mut kit, &[(scroll as u16, 1)]);
        assert_eq!(kit.cards.count(0), 1);
        assert_eq!(kit.bag[scroll], 1);
        assert_eq!(kit.bag[assets::SCALE], 2 + worth - 1);
    }
}

/// A journey takes what it finds as it goes, what's behind a monster only
/// once it's beaten; beaten itself, it's back where it slept, and gives up
/// after a few times.
#[test]
fn a_journey_goes_step_by_step() {
    let strongest = (0..MONSTERS.len()).max_by_key(|&m| (MONSTERS[m].attack, MONSTERS[m].hp));
    let weakest = (0..MONSTERS.len())
        .filter(|&m| MONSTERS[m].attack > 0)
        .min_by_key(|&m| u32::from(MONSTERS[m].hp) * u32::from(MONSTERS[m].attack));
    let (safe, wild) = (0, 1);
    let find = |round, map, what| Find {
        round,
        map,
        takes: Takes::default(),
        beat: None,
        what,
    };
    let way = |foe: usize| Way {
        round: 2,
        finds: vec![
            find(1, wild, Found::Gold(7)),
            find(1, safe, Found::Gold(20)),
            find(0, safe, Found::Gold(100)),
        ],
        foes: vec![(1, wild, vec![foe as u16])],
        boss: vec![weakest.unwrap() as u16],
        map: wild,
        ..nowhere()
    };
    let easy = way(weakest.unwrap());
    let gold = |step: &Step| match step {
        Step::Home => "home".into(),
        Step::Fight(..) => "fight".into(),
        Step::Find(find) => format!("{:?}", find.what),
    };
    let steps: Vec<String> = steps(&easy, 1).iter().map(|(_, s)| gold(s)).collect();
    let expected = ["home", "Gold(100)", "Gold(20)", "home", "fight", "Gold(7)"];
    assert_eq!(steps, expected);
    let through = journey(&easy, 1, Player::ALL[0]);
    assert!(through.stuck.is_none() && through.kit.gold >= 127);
    let hard = journey(&way(strongest.unwrap()), 1, Player::ALL[0]);
    assert_eq!((hard.beaten, hard.fight.won), (TRIES, Some(false)));
    assert_eq!(hard.stuck, Some(strongest.unwrap() as u16));
    assert!(hard.kit.gold < 127, "found what it was kept from");
}

/// What bots do in a fight: a foe that's all but beaten is finished rather
/// than someone fed; what's eaten fits what they lack; a strike goes to
/// those beside a boss before it.
#[test]
fn bots_fight_sensibly() {
    let expert = Player::ALL[2];
    let choice = |monsters: &[u16], ready: &dyn Fn(&mut Game)| {
        let arena = crate::battle_tests::arena_of(monsters);
        let mut game = Game::with_map(Map::new(arena), crate::Point::new(46, 46));
        let _ = game.party.push(Stats::new(0));
        game.party.truncate(1);
        game.update(Buttons::default());
        while !game.battle.as_ref().unwrap().commanding() {
            game.update(Buttons::default());
        }
        ready(&mut game);
        let battle = game.battle.as_ref().unwrap();
        let kit = Kit::of(game.party.clone());
        decide(&game, battle, 0, expert, false, &kit)
    };
    let boss = (0..MONSTERS.len()).find(|&m| MONSTERS[m].boss && MONSTERS[m].points.is_empty());
    let other = (0..MONSTERS.len()).find(|&m| !MONSTERS[m].boss && MONSTERS[m].hp > 60);
    let (boss, other) = (boss.unwrap() as u16, other.unwrap() as u16);
    assert_eq!(choice(&[boss, other], &|_| {}), Choice::Attack(1));
    // By how much they heal, the least first.
    let mut food: Vec<(u16, usize)> = (0..ITEM_COUNT)
        .filter_map(|i| match ITEMS[i].effect {
            Effect::Heal(n) => Some((n, i)),
            _ => None,
        })
        .collect();
    food.sort_unstable();
    let (little, much) = (food[0], food[food.len() - 1]);
    let hurt = |game: &mut Game| {
        game.inventory[little.1] = 1;
        game.inventory[much.1] = 1;
        let hero = &mut game.party[0];
        (hero.max_hp, hero.hp) = (much.0 * 2, much.0 / 2);
    };
    let eats = Choice::Item(much.1, Fighter::Party(0));
    assert_eq!(choice(&[boss], &hurt), eats);
    let nearly = |game: &mut Game| {
        hurt(game);
        game.battle.as_mut().unwrap().set_enemy_hp(0, 1);
    };
    assert_eq!(choice(&[boss], &nearly), Choice::Attack(0));
}
