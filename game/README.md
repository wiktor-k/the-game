# Game

The game's rules, and the lists they read: `items.lisp`, `party.lisp`,
`monsters.lisp`, `skills.lisp`, `habits.lisp`, `anims.lisp`, `cards.lisp` and
`consts.lisp` here, read by `build.rs` with the `script` crate;
`start.lisp` is the start screen's script. What the game itself says and
plays, of chests, garden squares and fishing, is in `consts.lisp` too. Maps are in
[`maps/README.md`](maps/README.md), scripts in
[`script/README.md`](../script/README.md).

Pictures and sounds are named by their path in the assets, e.g.
`Items/Food/Onigiri.png`: ours in `assets/starcube` if it's there, else
the pack's in `assets/ninja-adventure` (see
[`assets/README.md`](assets/README.md)).

## Items

`game/items.lisp` lists the items: the name used in scripts, the name shown,
an icon from `Items` in the assets and what it does:

```lisp
(item yakitori "Yakitori" "Food/Yakitori.png" (heal 30) "Restores 30 HP." (price 30))
(item small-key "Small Key" "Treasure/SilverKey.png" key "Opens one door.")
```

Outside battles, an item got (from a chest, a script, a shop) is held up
over the leader's head for a moment (`HOLD_TICKS`), the first if several,
and noted: "Got Yakitori".

Effects: `(heal n)`, `(heal full)`, `(heal-all n)` (everyone in the party),
`(revive n)` (a fallen one back up with n HP; healing doesn't reach the
fallen), `(mp n)` (n MP to one standing), `flee` (away from a battle; from
the menu, out of a dungeon),
`(fire n)`, `(ice n)`, `(thunder n)`, `(rock n)` (n damage to one monster,
whatever its defense, in battle only; see elements below), `(blast n)` (n
damage to every monster at once, whatever its defense and element, in
battle only, like the Star Qube) and `key` (never used up; scripts check for it
with `(has …)`, ask for it with `(pick-item …)` and take it with `(take …)`).
Food, with icons from `Items/Food`, says so, `(kind food)`, for scripts to ask
for any, `(pick-item (kind food))`; any other kind will do as well. A `seed`
is planted in a garden plot and grows `(yield n)` of what it `(grows item)`
overnight (see Garden plots in [`maps/README.md`](maps/README.md)); `(on interact …)` is a script, run as
it's used from the menu (`Game::bring`, see Map scripts in
[`script/README.md`](../script/README.md)). `(grow stat n)` raises `max-hp`, `max-mp`,
`attack`, `defense` or `speed` by n for good, eaten from the menu (who eats
it chosen with the stat before and after, like gear) or in battle, for a
turn. Scrolls in a weapon's slots teach skills (see Skills below):
`(teaches skill)` names the one from `skills.lisp`, and a `scroll` effect
is for a scroll that does nothing else. `(lesson n)` after `teaches`: a
monster can be taught it too, for n of the scroll (see Call, in Skills).

A dish has `(cooked (item item) …)`: the two things it's made of, each pair
another way. Whoever cooks it with the player, `(cook …)`, sets its flag,
`cooked:` and its name; those set are what's in the cookbook (`npc::Dishes`),
the item `cookbook`, a list as a shop's (`Menu::book`). At a fire or a stove
(`maps/pot.lisp`), `(cook-book)`, as many of one are made at once as there's
food for, of whichever pair there's most of (`Dish::best`); opened from the bag
it's only to read.

The `(price n)` at the end is optional: it's what shops ask, and they buy
the item back for half. Items without one can't be bought or sold. Food
can have a `(boost …)` too, for battles only: `haste` (turns twice as
often), `guard` and `power` (half as much defense or attack again), `regen`
(a tenth of the HP back at each turn) or `focus` (30 more in a hundred for
critical hits), for `BOOST_TURNS` more of the eater's turns, and everyone's
if it heals all. Its icon (`Ui/Boost`) follows the effect in the menu and
the item preview in battle. In battle it's eaten even at full HP, shown by
a ring in its colour around them and named when eaten; outside, it only
heals.

Gear is worn, one piece per slot, and raises one stat (`attack`, `defense`
or `speed`, and for an accessory `luck`, shown as LUK on the Status
screen):

```lisp
(item katana "Katana" "WeaponCharacter/Katana/Sprite.png" (weapon (attack 4)) "A samurai's sword.")
(item chain-mail "Chain Mail" "Gear/Armor.png" (armor (defense 4) (speed -1)) "Iron rings.")
(item swift-boots "Swift Boots" "Gear/Boot.png" (accessory (speed 3)) "Light boots.")
```

A weapon whose icon has a `SpriteInHand.png` next to it (all of the pack's
`Items/Weapons` do) shows in the hand when striking. A weapon's hidden
`(critical n)` adds n in a hundred to the 5 of a critical hit (twice the
damage); its hidden `(kill n)` makes n in a hundred of its Attacks that
land, on anything not `(immune status)`, kill outright, with "Death" over the foe in
violet instead of a number, as in Final Fantasy (no overkill). Just as
hidden, an Attack with a weapon of an `(element fire)` counts as fire at a
monster of one (`elemental`; one that feeds on it heals), one that
`(inflicts poison n)` leaves the status n times in a
hundred, and one that `(drains n)` gives n in a hundred of the damage back as
HP (`Battle::gear_does`). Gear's hidden `(counter n)` strikes back at a monster that hits
its wearer, n times in a hundred. Gear may change one more stat, up or
down, like the chain mail's `(speed -1)`; the item's details and the gear
picker list every stat a swap changes, the picker under the piece's
description, as in the item list. The picker has the best first, what
raises its stat most. `Items/Gear` holds armor and accessory
icons cut out of the pack's `Ui/Skill Icon`. A weapon's `(slots n)`, 1
or 2 (`MAX_SLOTS`), holds scrolls; they show as rings after its name,
filled where a scroll is.

`(burned scroll …)` burns scrolls into a weapon's first slots: their rings
are filled from the start, and they're there while it's worn, greyed in
the Equip tab, never coming out (A says so; Y shows all about it, as
for any scroll, a dark one "Cursed" in violet where a skill says how far
it's learnt). A dark
scroll, `(curse …)` instead of `(teaches …)`, makes the weapon cursed:
once put on, with a jingle and "It won't let go of Rin!", it won't come
off (nor be swapped) until the stone frog, offered ginseng, lifts every
curse in the party, the pieces going into the bag, still cursed; a
character leaving keeps it. Those most at home in leaf magic, the leaf on
their Status, won't put on a cursed weapon (`Stats::refuses`): it stays in
the bag, with a line of theirs from `party.lisp`, `(refuses "…" …)`; one
already on stays. A dark scroll gets no AP, so it never wears
off, and keeps leaf scrolls out of the other slot: grey in the scroll
picker, which says why at the bottom (as it does for a scroll that's only
for someone else). The Night Fang has the
Blood Scroll, `(curse (blood 2))`: techniques, doubles' too, cost twice
their MP in HP and no MP, shown as "6HP", never taking the last HP (grey
without enough), the HP lost rising over them. The Thorn Blade has the
Bane Scroll, `(curse (recoil 8))`: an eighth of every blow its wearer
lands on a monster, rounded up, comes back at them, never the last HP. The
Leech Lance and the Wasp Sai ask for less: the MP itself in HP, and a
sixteenth.

An AP x2 or x3 Scroll, `(ap-times n)` instead of `(teaches …)`, burns
into a weapon only, teaching nothing: the scroll in the other slot gets
`n` times a battle's AP (`Stats::ap_times`); the note still says the
battle's own. Y on it says what it does and "Burned in". The Study Tome
has AP x2; nothing gives it yet.

A scroll that teaches in a weapon helps, burned into an accessory, while
that's worn (`Stats::passives`): one of a stat gives as much of it, of HP
or MP, more to have (`Stats::most_hp`, `most_mp`; `max_hp` is their own,
as saved), and another what its `(passive …)` in `items.lisp` says:

| `(passive …)` | Scroll | Gives |
| ------------- | ------ | ----- |
| `(hp n)`, `(mp n)` | Care, Sap | n% of their most back at each of their turns in battle, alive (`Stats::trickle`) |
| `(resist element)` | Fire, Ice, Bolt, Rock | the element's damage halved (`Stats::resisted`) |
| `(mirror n)` | Glass | a monster's spell at them bounces back at it, n times in a hundred (`Battle::bounce`) |
| `(boost name)` | Haste | the dish's boost as a battle starts |
| `(scan)` | Scan | a bar of HP under each monster |
| `(steal)` | Thief | Steal, a step further than they've learnt it: at all, or a go more at each thing (`Stats::goes`) |

Techniques', Card's and Call's have none, so they can't be burned into one. The Sprout Band (Care, behind the mine's spikes) and the Dew Ring
(Sap, a secret chest in Ben's house, Scan★ shows it) are such, and those
found in Shiohama; the Thief Gloves are in another at its auction. No accessory has an open slot for one.

The Empty Scroll, `(empty)`, goes in a weapon's slot, and no runes on that slot's
board while it's there: greyed, as what's burned in, but it comes out. A monster's
spell, Sap, scroll or technique at who holds it (`Battle::catch`, after a Mirror's
bounce) turns it into the first item teaching that skill once it's over, right
there (`Stats::catch`), to learn and cast at once: the scroll shows over their
head, and it's said after the battle. But only if its runes have no more rows than
the slot's board, and a dark scroll beside it doesn't keep it out: else there's a
puff, and it stays empty. The blow lands all the same. The Burrow's snake sells
them, and there's one in a chest on a pillar in the mine, and in Shiohama's store.

An accessory with `(bait)` is a fishing rod: its slot (picker slot
`BAIT`) takes items with `(bait)` only, the bait to fish with while it's
worn (see Fishing).

Any gear with `(only id)` is for that character alone, with `(only
girls)` or `(only boys)` for those with `(girl)` or `(boy)` in
`party.lisp`: it's not among the others' gear to put on, and using it on
them from the bag says "Only Hero can wear it." `(only (leaf n))`, or
an element for leaf, is for whoever's at home in it by that much (see
Affinity, in Skills). The Fishing Rod is the Hero's only; Ayame in Shiohama sews a kimono for girls and a tunic for
boys.

An accessory may have one or two scrolls burned in too, of a gain to
attack, defense or speed (`script::burn_in`): their gains are its own
stats while it's worn, lent and never learnt, so the item list, the
gear picker and its previews show it all as one, "Accessory DEF +6".
Its own stat is optional, `(accessory (burned wall-scroll))`, and two
stats are the most it may change. Its rings show filled after its name,
and the Equip tab lists the scrolls under it, greyed, as a weapon's
burned ones; Y on one shows the same as in a weapon's slot, but what it
does says "DEF +6" where a slot's says "Learn DEF +6". The Guard Ring has
Wall.

A bad scroll, `(bad …)` and `(purifies scroll)` instead of `(teaches …)`,
only gets in a weapon's slot unknown, see below (the scroll picker lists
none that's known). Bad gear is an accessory with a bad one burned in beside
a good one (or a stat of its own): a stat penalty, `(bad (speed -3))`, folds
into its stats after the good ones' gains at build ("DEF +6, SPD -3"); a
Leak, `(bad (leak 3))`, is the battle's: at one in three of the wearer's
turns, if they have any, 1 MP drips away, the number white with "MP" as when
a monster saps it (`Stats::leak`). Y on a dark or bad scroll shows its
description, what it does in grey, then "Cursed" in violet on a dark one:
that a bad one can be purified is left to find out. The Brawl Band has Fury
and Leak; the Iron Anklet, Wall and Sloth. No shop sells gear with scrolls
burned in: `(shop …)` and `(shop-scales …)` won't build with one, but for
`(shop (item price))`, a price of its own.

The Lotus Charm, `(accessory (slots 1))`, has a slot instead of burned
scrolls, under it in the Equip tab: A there lists only the bad scrolls in
the bag ("Lotus Charm" over the picker). The one in it is purified by
battles' AP, all of it, not shared with the weapon's slots, as much as
learning what it purifies into takes (`skills::purify_needed`); its
penalty's on meanwhile. Under its name a bar drains as it goes; Y shows the
same box as for one burned in. Done, the clean scroll goes in the bag with a
lingering note, "Leak Scroll purified into Sap Scroll!", and the slot's
empty. Taking it out once begun, or the charm off (or another accessory on),
asks first, as for a weapon's scrolls; it goes back in the bag, its progress
lost. It's saved with the character (`Stats::charm`). The stone frog gives
the Lotus Charm the first time it lifts a curse (`got-lotus-charm`). The
Refiner's `(refine)` splits a piece of bad gear in the bag into its two
scrolls, the piece gone (script/README.md).

Gear can come unknown, `(give-unknown …)` (script/README.md): an item the
build makes (`script::unknowns`), last in the list, so last among what fits,
and in the bag before key items, which come after everything else there
(`menu::owned`). `ItemDef::unknown` says what it is, `items::known` too;
worn (`Stats::put_on`), it's that from then on, and says so. So can scrolls
that teach, and bad ones, till they're in a weapon's slot (`Stats::socket`).
A bad one is stuck there (`Stats::stuck`): it won't come out, nor the weapon
off (`Stats::clings`; "Stuck, for now."), and its penalty's on, till
battles' AP, all of it, has worked it loose (`Stats::loosen`), as much as
purifying it takes, or the stone frog lifts the curse: it goes in the bag
then ("Sloth Scroll came loose!"), as bad as it was. Only the Lotus Charm
purifies.

A weapon may be `(forged weapon card gold)`: at a forge, `(forge)`
(script/README.md), a list as a shop's (`Menu::forge`) shows all there
are, those there isn't all of it for greyed, with the weapon and the card
each takes, faded if missing, and the gold of what there is. It takes the
weapon from the bag, not off anyone, and a spare card, never the last of
its kind (`Recipe::lacks`): which copy is chosen first, from the worst on
(`menu/forge.rs`), under the list what it'd make. A weapon `(finer other
level)` is what comes of a card at that level or up instead of the other
(`items::makes`), its name in yellow. `(tint "light" "middle" "dark")`
draws a weapon's metal, on its icon and in the hand, and the slash of its
Attacks in other colours, done by the build (`tinted` in
`ui/src/pictures.rs`): the lightest shade of its own gets the first, the next
the second, the others the third. The five there are, each with a finer
one, come from Yaki in Shiohama.

Sap and Haste, the spells the bad scrolls purify into: Sap, `(sap n)`,
ice magic for 0 MP, draws n MP (by the caster's ice affinity), no more
than it has, out of a foe for the caster, as monsters sap the party's for
themselves; Haste, `(boost haste)`,
leaf magic, gives one of the party the dish's Haste for its 3 turns,
bounced by a Mirror as healing is.

A weapon can have a skill of its own, by a scroll that's only ever burned
in, teaching a skill without `(learn n)`: there while the weapon's held
(`Stats::lent`). Any kind will do, or `(spread id "Name" (of spell) (all)
(power n) …)`, a spell reaching more, as one mastered beside it does
(`Kind::Star`, `own`): the Lotus Wand's Tend, Care for everyone, half as
strong. When what's burned into a weapon changes, older saves get it as
they're read (`Stats::burn_in_again`). The finer forged weapons have what
the monster they're made with does, and the Harpoon and the Ink Harpoon
Skewer, through a line.

## Shops

`(shop item …)` opens a shop selling these items, at their prices or,
written `(item price)`, at the shop's own, even for items with none like
scrolls; the script carries on once the player leaves it:

```lisp
(on interact
  (say "Welcome! Have a look around.")
  (shop onigiri cookie ninjaku katana chain-mail)
  (say "Come again!"))
```

Buying or selling asks how many: left and right change it by one, up and
down by ten, up to what the gold pays for and the bag holds (99 of a
kind, or an item's `(most n)`: 250 Scales), or what there is to sell.

The snake in its burrow under a bush in the forest's nook (casting Fire
burns it away) collects cards: `(give-cards)` takes them for Scales, its
own money, and `(shop-scales …)` sells for them. A card's worth its
strength, its kind's and a point for each level (`case::worth`): A on a kind
shows its copies, best first, the worst chosen, left and right for
another, A asks. Scales are an item (`scale`), never sold. Only spare cards can be given:
the last of a kind is dimmed and kept. Unique cards given away come back
into their owners' hands, to be won again.
It pays for every full row of the Cards (`cards.lisp`), once each, on
talking to it.
With 20 Scales to show (kept), it plays cards too, at skill 2, with the
Zero Rock, unique, in its hand. Closing its Cards with every card there
is wins its prize once, the Star Qube (`star-qube-given`).
His brother Nyoro, in the Low Tide under Shiohama, does all of it too
(`maps/snake-cards.lisp`, included by both, each with his own words): rows and
the prize are once for the two of them, and a card lost to one can be won back
from the other, as both play as `snake`.

## Party

`game/cast.lisp` has a form on everyone who matters, for whoever writes
what they say; none of it goes into the game, and the build warns of what's
still to be written.

`game/party.lisp` lists the characters who can be in the party; the first
one starts in it, scripts add others with `(join id)` and take them out
with `(leave id)`:

```lisp
(character rin "Rin" "Samurai" (hp 90 90) (mp 24 24) (attack 6) (defense 6) (speed 13) (gear katana) (favorite takoyaki) (affinity (thunder 10) (rock -10)))
```

The third part is a folder in `Actor/Character` in the assets:
its sprite walks on the map and shows in the menu. On the map the party
runs, one and a half steps a tick (`RUN`), unless B is held to walk, as
in the newer Chrono Trigger; those following keep 16 steps behind either
way. It can be a monster's
from `Actor/Monster` too, like `Skull`; those have no poses of their own,
so they strike, fall and cheer as they stand. Stats are without gear;
`(gear …)` lists what they start with on; `(favorite …)`, a food that
heals them half as much again ("Loves it!", a heart in battle);
`(girl)` or `(boy)`, whose gear fits them;
`(affinity …)`, how at home they are in each element and in leaf magic
(`(leaf n)`), −50 to 50 (0 if left out; see Skills). The party
holds three
(`MAX_PARTY`), who walk and fight. Any number more are along, waiting
(`Game::waiting`): one who joins with no room has the player choose who walks
(`src/choosing.rs`), as `(choose-party)` and Y on the Status tab do. The map goes
dark, the party steps apart, drawn over it, so that there's room for it anywhere
(`ui::lineup`, for the scripts' editor too), and A on one of them, never the leader,
brings down a bar with those waiting, to swap one in. Those waiting earn no AP;
`(heal)` heals them too, and the menu has all of them (`Game::along`): their gear,
their skills, items used on them. Whoever leaves keeps their stats and
skills (the save
keeps them too) for when they join again; the first in the party is the one
walking on the map, the others `FOLLOW_GAP` steps behind each other. One
who joins steps out of the NPC whose script has them join, then walks into
line.

Hana (`Princess`) joins on the bridge past the forest's fallen log
(`bridge.tmx`, `ambush.lisp`): walking onto it, the music turns tense
(`(music …)`, the forest's again after), Rin hears footsteps, the
camera follows Hana running from Kagemaru, a rogue ninja (`NinjaDark`,
`kagemaru` in `monsters.lisp`); she falls, he raises his blade, she joins
and they fight him, a deadly fight; beaten, he gets up, sees the Hero's
Amulet, makes off with it (`(snatch amulet)`, off whoever wears it or out
of the bag; `amulet-stolen`) and vanishes. Once (`ambush-done`). She comes hurt (14 of 72 HP), with the Prayer Wand
(Care burned in, lent while she holds it, and her own Care Scroll half
learnt: `(scrolls …)` in `party.lisp`), on her way to the village elder. Walking into his house with her
(`elder-hana.lisp`), once (`met-hana`): she asks for his best people to
guard her shrine, he says they're beside her, and has her wake the Gold
Cup (`gold-cup-awake`), which the stone frog only takes once woken; and
names his old friend Tetsu in Grod. Leaving home the first time, Mom
calls the Hero back and gives the Amulet, a family heirloom (`got-amulet`,
in `home.tmx`). Beaten in the battle, Kagemaru gets away in smoke
(`(retreat)`), the battle won. Softer than the Cyclops (DEF 4)
so blows tell, he keeps a Mirror up three of every five turns (spells at
him come back), uses the techniques the scrolls teach (Pinwheel and
Falling Petals hit those beside the target too) and Sap now and then.
After the fight the party stands side by side, turned to Hana as she
speaks (`(spread)`, `(turn-to hana)`); at the elder's, side by side.

From there the story goes on in data. The first time the frog takes the
party to Grod, a scene elsewhere comes first, played as Kagemaru
(`black-hall.tmx`, `master.lisp`; `seen-master`). In Grod, its
gate shut (`gatekeeper.lisp`), Tetsu's a slime, as his helper tells
(`kugi.lisp`; `tetsu-told`), under the stone bear, behind the Slime King,
who leaves Spring Water. That brings him back (`tetsu-slime.lisp`), his
forge open and the gate with it (`tetsu-forge`). There he sends them over
the mountain with fire, a blade and mail (`tetsu.lisp`; `met-tetsu`), and with
the Runes he cuts a board into what's of iron. The
Pilgrims' Way (`trail.tmx`, off the overworld's west road): a bridge over
a gorge, then down into it by a vine Care grows (`trail-vine`) and under
the bridge to a drift Fire melts (`trail-drift`), a frozen lake to slide
over, a camp, where Hana dreams of the shrine as it was
(`shrine-memory.tmx`; `trail-camped`, `shrine-dreamt`). The shrine in
ruins (`shrine.tmx`, `shrine-found`), the same map, its people woken with
Care, one flag each (`shrine-daigo`, …); the hall (`shrine-hall.tmx`)
opens to the three bells, rung or played to (a right down)
(`bell-1.lisp`; `shrine-open`). Sumire in there sends them on
(`shrine-sumire`).

## Battles

`game/monsters.lisp` lists the monsters:

```lisp
(monster bat "Bat" "BlueBat" (hp 22) (attack 9) (defense 2) (speed 15) (ap 8) (gold 4)
  (on turn
    (if (chance 40) (do (say "Drain!") (skill drain)) (attack)))
  (on dead (drop onigiri 25) (drop apple 50)))
```

The third part is a folder in `Actor/Monster` in the assets
(or a character's, for a monster that looks like a person). In a map, a
point object with a `monster` property naming one places it; a `sprite`
gives it other looks. It does its kind's `(routine …)` there, over and
over, or the routine its `routine` property names, starting a random
while in so two don't go in step, unless it has a `script` of its own or
lies in ambush: wandering
and waiting, and being busy for a while (`npc::Idle`), which changes what
it sees (`Npc::sight`):

| Step | Looks | Sees |
| ---- | ----- | ---- |
| `(doze ticks)` | still, a sleepy bubble | nothing; no fight even touched, but the leader within a tile wakes it (an alarm bubble, facing them) unless sneaking with B held |
| `(eat ticks)` | facing down, nibbling | half as far |
| `(chat ticks)` | facing whoever's nearest, bubbles in turn | half as far |
| `(dance ticks)` | hopping, turning every `DANCE_TURN` ticks | as far as ever, all round as it turns |

Slimes dance now and then, bats and mushrooms doze, snakes doze or eat,
racoons eat, flams chat, spiders sit still a while, then scuttle; skulls
just patrol.

What a monster does in battle is its script: see
[`script/README.md`](../script/README.md), Battle scripts. Its skills are the
party's, from `skills.lisp`, `(skill id)`; those its script uses, and
those `(knows skill …)` lists that its fight goes without, are what it knows
when its card calls it (see Call, in Skills). What it leaves
(its `drop`s) goes in the bag as it vanishes, kept even if the party then
loses or runs (a note each then). Won, the party cheers for a second
(`WIN_POSE`, cut short by any button held, so holding a way walks
straight off) and the battle is over, walking on while what it brought
comes in notes at the top, one after another, each scrolling by if it
doesn't fit, gone after two seconds or with A: one line names it all,
each with its icon, with the AP and the gold, "Got Apple, 3 AP and
$100"; then a note for each skill learnt or mastered, the scroll
crumbling said with it ("Hero learnt Fury! ATK +3 The scroll crumbles
away."), up for four seconds, as it's easy to miss while walking off.

`(steal item n)` is what Steal can take from it, n in a hundred each, any
number of them; without any, what it may drop (not what it always does).
Each is taken off its list once stolen.

A battle is where it starts: everyone after the leader steps out to a side
(`Game::spread_out`), the monsters near enough walk to the nearest spot in
view. Whoever isn't in it stays where they are, in grey (`Gray`), and nobody
steps to where they stand, if there's other room; things (`Sprite::prop`) keep
their colours.

A script's `(fight npc monster one)` is for one of the party alone
(`single.rs`): a box where a text's would be has them side by side with their
HP and MP (`Who`), those fallen not to be picked. Till it's over, whoever's
picked is all the party there is, where the leader stood, and the others are
kept apart (`Aside`), stepping well back to look on in grey: so turns, blows,
AP and items are that one's. Gong's ring under the Low Tide
(`maps/shio/gong.lisp`) is five of those in a row, for a bet in Scales.

Overkill, as in Final Fantasy X: a blow that fells a monster and does at
least its max HP shows a small orange "OVERKILL" over the number. Its AP
count double, as does the HP it took towards mastering the skill that did
it, and each of its drops gets two goes, as if the rarer of two were
left; a card it leaves comes a level up (`Battle::levelled_cards`). Both
numbers are constants in `game/src/battle.rs`: `OVERKILL`, the blow in a
hundred of the max HP, and `OVERKILL_BONUS`, what AP and HP count, in a
hundred.

Timed hits, as in Super Mario RPG (`battle/timing.rs`): A pressed as a
strike, technique or spell of the party's lands adds a quarter of the damage
(`EXTRA`), its own golden number, with a star and a `ding`. When it's on time
is by the animation (`Play::window`): from the start of the step before the
`(hit)` to the end of the one after, 12 ticks (`ON_TIME`) either way at most.
What comes before is its rhythm, a weapon raised, a step back, a moment's
wait, all in `anims.lisp`: a weapon names its own with `(anim name)`, a light
one's sooner than a big sword's, as techniques do. Nothing to be timed lands
within 10 ticks of its start (a test checks), or pressing A twice would do.
Nothing in the game says so: the master's strikes are on time (`(timed n)`,
how often, in a hundred), when he spars. Only once the player's done it do the
buttons in the corner: A is `HIT` as a blow of theirs plays, and `BLOCK` as one
plays that can be parried, once one was (`Battle::timed_word`; `Found`, saved),
with a ring from it as the word comes up, and another as it's time
(`Battle::timed_ring`).

Each `(hit)` is a try of its own (`Play::try_at`), adding to its own share of
the damage, and only a try's first press counts: too soon for one, there's
still the next, and mashing helps with none. After a hit, a third of the way
to the next is still late for it, the next third too soon for the other. Hits
under 16 ticks apart (`APART`) are one try, for all of them, and so is all that
a technique cuts along a line or in a zone.

A monster's blow is parried the same way, a strike, a technique or a spell:
A pressed in the 12 ticks before a hit lands (`Play::parry`), not after, takes
a quarter off, golden beside the rest, whoever it's at with their weapon up
against it; not asleep or stunned. Gear that `(parry n)` gives n MP for it
(`Battle::steady`): the Sword Guard. A drain drinks as much less. As what has
landed can't be undone, a monster's `(hit)` comes a few ticks after it looks
to have hit; it draws back first, to be seen coming.

`(rare id n)` makes one of them on a map, n times in a hundred, monster `id`
instead, looking like it from the start, at most one each time the map is
entered: a slime is sometimes a gold slime, which runs off unless beaten
quickly.

A boss is a folder in `Actor/Boss` instead, drawn big from its `Idle.png`;
hit in battle, it plays its `Hit.png` (frames as tall, `ACT_FRAME` ticks
each, `MonsterDef::flinch`) instead of blinking. With a `Charge.png` and an
`Attack.png`, it's seen raising what it strikes with, where its animation has
`(pose raise)`, and striking at `(pose attack)`; a blow it holds back, it
keeps raised (`MonsterDef::act`). Plus `(music "track")` for its own battle music and `(boss)`: no running
away by a smoke bomb, no first strike and no Card. `(immune status)`, which
each of them has too, keeps every status off it, met or called
(`Battle::may_have`). Effects come from
`FX` in the assets, party poses from each character's
`SeparateAnim` folder (`Attack.png`, `Dead.png`, `Item.png`).

A monster may have one element: `(immune fire)` takes nothing from fire,
`(absorb fire)` heals by it (fire, ice, thunder or rock). Fire and ice
oppose each other, thunder and rock: the opposite element does twice the
damage to one immune, three times to one that absorbs. A monster's plain
attacks are of the element it absorbs, if any (`MonsterDef::strikes_in`), met
or called; its techniques and bites of none. The number says what an element
did: a small "IMMUNE" over the 0, "WEAK" over what's more, "RESIST" over what
gear halved (`Number::by_element`), once for a blow in several parts, an
overkill's word before it. Strikes, the party's and monsters', land the striker's `(luck n)` in a
hundred of the target's (10 for anyone without), from `MIN_HIT` (25) to
`MAX_HIT` (95) times in a hundred; a miss shows "Miss". Only plain attacks
miss: spells, techniques, charges, bites and a stance's answer always land,
whoever's (`Impact::sure`). A monster's Steal fails as often as an attack
misses, the party's by each item's chance. A monster's skills take MP too, out of its
`(mp n)`: without enough, its script goes on (`Battle::affords`). Monsters' HP at the start of a battle and spells' damage vary by
`SPREAD` (10%) either way; hits already vary with attack.

A spell that hurts someone may leave a status for some of their turns
(`battle/statuses.rs`), on the party as on monsters, shown by a blinking
ring around them and a bubble on their turns; never on one
`(immune status)`. The
chance is `STATUS_CHANCE` (20%) in `game/src/battle.rs`, or
`STATUS_CHANCE_MASTERED` (40%) when one of the party has mastered the
spell:

| Spell | Status | |
| ----- | ------ | - |
| rock | stun | the next turn is lost |
| fire | burn | 3 turns, a tenth of their HP at the start of each |
| ice | slow | 3 turns, which come half as often |
| thunder | shock | 3 turns, their defense halved |
| | sleep | the next turn is lost: the Lullaby's (see The Pan Flute) |
| | poison | till cured, a twentieth of their HP at the start of each turn |

A monster's strikes leave one with `(inflicts poison n)`, any of these, n
in a hundred. A new status replaces the one before. The party's never
take their last HP, and go as they fall, with the battle, and with healing
that has `(cures)`: Care, plain or mastered, and Leaf Wheel, for a monster as
for the party. Items only give HP.

A battle starts when the party touches a monster, or steps into its sight
(its `reach`, ahead of it, see `maps/README.md`; its kind's `(sight n)`
if not given). Monsters within three
tiles of that one join it. Sneaking up on one from beside or behind
(walking, with B held, helps) and pressing A from up to a tile away
(`FIRST_STRIKE`) is a first strike: the leader's plain Attack lands
before the first turn, out of turn, so the turns come as they would
have. Y there instead chooses a skill to strike first with, as casting
on the map is chosen, time stopped meanwhile: anyone's learnt spells,
techniques, Steal, Card (grey without the Cards, or at a monster with
no card, saying why) and spells mastered beside their plain ones, not
healing nor doubles, paid for as in battle. Either way a small blue
"SNEAK" is over its damage (an overkill's "OVERKILL" instead), and
nothing else shows until it's over, the battle's music neither, so a
monster felled by it leaves just a cheer and its spoils, the map's music
playing on. Not on a boss, nor one in ambush. Beaten
monsters are gone until the map is entered again, unless `defeated`, and
on the last three maps left (`LEFT` in `days.rs`), so going there and back
brings nobody back, till a night's sleep; what's kept of it, `Game::left`,
isn't saved. Nor does any attack on a map just come to till the party takes
a step (`Game::still`).

A monster the leader's plain attack is sure to fell in one blow
(`battle::fells`, `Game::weak`) doesn't attack: it sees the party from two
tiles off at least, and is off with an alarm bubble, a little slower than
they run, as long as they're near (`Game::scare`, `Npc::run_off`). Touched,
it's struck first, as with A from a tile off; in a battle it's as any other.
Not so a boss, one in ambush or in a chest, one
with a `defeated` flag, nor one that's `brave` in Tiled.

A monster may come with points, up to three (`(point id)` in
`monsters.lisp`): monsters struck and cast at as any, but taking no turns,
not needed to win, and gone when it goes (`Enemy::of`). One stands where the
map has a point object by its id, or halfway to the party. What a blow or an
element does to it is its script's, and its monster's can ask whether it's
there, `(point id)`: without its brazier, put out by Ice, the Cyclops calls
nobody back. They take up room in the battle (`MAX_ENEMIES`).

What a monster's script offers, `(offer "WORD" who target …)`, as Final
Fantasy X's trigger commands, is in the lower left corner on the turn of
whoever can do it: a word by a left arrow (`ui::Cross`). Left points at whom
it's for, A does it, B goes back (`Phase::Offer`, `Battle::take_up`).

Each character has a limit break, the `(limit …)` of `party.lisp`, once a
script has them learn it, `(learn-limit who)`. Its gauge (`Stats::limit`)
fills as they're hurt, as the others are (`Battle::strain`), or by the MP they
spend (`Battle::strive`), by what `party.lisp` says: about as much as they
have, or twice their MP. Full, their HP bar is a rainbow, a dark one where
there's none, with a sound and a sparkle. Then Up, on their turn, its name in
the lower left corner over what Left does, points at whom it's for; A begins it
and empties the gauge (`battle/limit.rs`, `Phase::Limit`), and it's done by an
input of its own, along the bottom:

- `mash`: A as often as it's pressed in three seconds, a blow each.
- `steps`: eight arrows to copy in five seconds, a cut for each right one, a
  wrong one only lost; all right, one more at every foe.
- `bells`: A as a line comes to each of six bells, as early or late as 9 ticks
  (`IN_TIME`), HP and MP for everyone standing each time; earlier, that one's
  missed, so mashing rings none. All rung, the fallen get up and everyone has
  Regen.

No monster answers it, and nobody mimes it.
The gauge is kept between battles, in the save too, and is on the Status tab.
It drops with every tile walked where there are no monsters (`Map::safe`,
`Game::calm_down`), and a night's sleep empties it.

Turns come by speed, as in Final Fantasy X: a turn waits `TURN / speed`, and
the column on the right shows who's next. What a party member does has a
rank, the wait after it in thirds of their usual one: an attack and spells 3
(`NORMAL_RANK`), defending and items 2 (`QUICK_RANK`), a spell anything from
1 to 8 with `(rank n)` in `skills.lisp`. On their turn each button does
something, always in the corner at the bottom right, as on the map
(`Battle::buttons`): A attacks, B defends, X opens the bag and Y the skills,
if they've any; then A does it and B goes back. The cursor's over whomever
it's aimed at, or on another side of them where that's off the screen
(`ui::cursor_by`), with a window only for what it changes for good, or a
dish's boost; a monster's name is Scan's to tell. The HP someone would get
is on the bar under them, blinking in the colour it would have then, and MP
on a second one, there only for that; confirmed, the bar fills up to it once
it lands (`battle/gauges.rs`). The column shows where their next turn would
land, for the skill or target under the cursor, or defending. Defending
doubles their defense till their next turn, and makes a monster's big blow,
`(attack 200)`, a plain one; it's warned of a turn before, by a message and
a bubble over it that stays till then (`emote` in
[`script/README.md`](../script/README.md)).

A monster doing a skill hops first, or as it casts (`Phase::Hop`), and the skill's
scroll and name are shown for a second at least (`Battle::doing`, `NAMED`), beside
what its script has it say; copying, the one it copies by. With the Runes in
the bag X is `READ` meanwhile (`battle/reading.rs`): what the skill, or the one
it copies, is written in unrolls in the corner, and nothing goes on till A, B or
X puts it away. All that monsters do is written in runes, a test checks.

### Animations

`anims.lisp` says how plain attacks (the party's and monsters'), thefts,
bombs, spells, a monster's scrolls, techniques, doubles and what helps
(healing, food, a Mirror, a boost, coming back) play out: a list of
steps each, `(pose attack) (lunge) (effect slash) (hit) (wait 10)
(back)`, the file's top saying what they are. A skill or a monster names
its own with `(anim name)`; unless it does, by element or by how it
reaches. A monster may name one for its bite that drains, `(anim drain
name)`, and its sap, `(anim sap name)`, too; its techniques play as the
party's. The build checks that they're there and fit: a technique at a
line or a zone cuts along it (`dash`, `throw`, `circle`, `spin`), all else
lands, `(hit)`, but a monster's may be either, cutting its target alone.
Two hits split the damage (`anim::Part`), its status or its misses
counting once, their numbers stacking up. A zone's cuts each it reaches as
it passes, missing one or another.

`anim.rs` (`Play`) works out from the ticks alone where whoever does it
is, what effects show and when it lands; `battle.rs` keeps what lands
(`Impact`, `Battle::strikes`). HP a spell heals lands with its `(hit)`;
food's is there at once. A spell a Mirror turns back plays `reflect` on
whoever's behind it, then its own the other way; monsters beaten, or off
in smoke, play `vanish`, and those changed or come `appear`, gone or there
from its `(hit)` on. `(wash "rrggbb")` turns the field to shades of a colour
till it's over, but not the effects (`Play::wash`): Fire★'s red and Ice★'s blue, theirs
by `(anim name)` in `(master …)`. Cast on the map, a spell shows its
animation's first effect.

## Skills

`game/skills.lisp` lists the skills, each taught by a scroll
(`(teaches …)` in `items.lisp`):

```lisp
(spell fire "Fire" (fire 40) (mp 4) (learn 150) "A burst of flame.")
(spell heal "Care" (heal 30) (mp 4) (learn 120) "Leaf magic that heals.")
(spell quake "Quake" (rock 120) (mp 20) (learn 400) (rank 6) "Shakes the earth.")
(tech quick-draw "Quick Draw" (hit 150) (mp 3) (learn 120) (rank 2) "A cut faster than the eye.")
(tech pinwheel "Pinwheel" (hit 150) (zone shuriken) (mp 3) (learn 180) (rank 4) "…")
(gain fury "Fury" (attack 3) (learn 100) "Hits harder, for good.")
```

The menu's tabs are Items, Equip, Skills (once someone knows or is learning
a spell), Status, Journal, and Save at a save point; in a shop Buy, Sell,
Equip and Status. The Equip tab lists a character's gear, the weapon's slots
on lines under it, scrolling with its own bar; left and right go through the
party. A on a piece chooses what to wear, on a slot the scroll for it. The
Skills tab lists their spells, grey without the MP for them (what costs none
says none, in every list: `Price::shown`), yellow what's of use right here:
healing, and what Y would have to choose from where they stand, at someone
ahead, water, a monster sneaked up on, or around (`Menu::ahead`); A closes
the menu and casts it. What heals asks who, the party, then what's ahead if
it takes it, as it looks; then under "with Rin" and so on the doubles they'd
do with each of the others, both MP shown ("4+6"); gains are in their stats.
The Journal (`src/journal.rs`) lists what scripts note, see `errand` in
[`script/README.md`](../script/README.md): the main goal on top, then the
favours asked, the newest first, those done grey at the bottom; A shows who
asked and where. What came into the bag, and cards, have a little star,
glinting every second, paler once the cursor's been on them, gone when the
Items are left (`src/unseen.rs`), the Items tab while there's one in it; not
what's bought, taken off, or more of what's there. Status, Equip and Skills
share a top: sprite, name, and which of the party ("1/2"), with a small
arrow under it on Status (down goes to the next) and arrows either side in
Equip's and Skills' lists (left and right do). Battles won give the
monsters' `(ap n)` to each scroll in the weapons of those standing, 75% each
with both slots learning or mastering (mastering's HP shares the same way,
rounded up, so a Card catch counts 1 either way); at `learn` AP the skill is
learnt and the scroll crumbles away. Two of the same spell or technique
learn or master it together, so half as fast again, and both crumble; two of
the same gain each learn one of their own. Taking a scroll out, or changing
the weapon, loses its progress, so both ask first once it has any. Y on a
skill or a double, or a scroll in the Equip tab, shows all about it: its MP,
what it does, by its `"About."`, the one line battle and the Cards show too,
how far it's learnt or mastered, and the doubles it makes with the party (MP
aside), scrolling with up and down when taller than the menu; what mastering
brings stays a surprise. Y on a piece of gear in the Equip tab shows all
about it, as in the item list.

Scrolls are written in runes (`defs::Rune`), a colour (r b g y) and a sign
each (t triangle, w waves, x cross, o ring, d diamond, p plus), two across and
up to four rows: `(runes ".. rt" "rd rw" ".. rx")`, `..` where there's none, on the
skill it teaches, in `skills.lisp`, or on a dark one itself, in `items.lisp`. They're
pictured by `Ui/Runes.png`, a colour a row. The Runes
(`runes`, a key item; `src/runes/bag.rs`) open from the bag: the runes there are,
those there are none of faint, and left and right, those in one piece, if there are
any. Who has it sees what a scroll or a skill is written in in its details (Y),
unless the scroll isn't known; on a scroll in the bag A takes it apart, its runes
kept and the scroll gone. Each rune is an item too (`script::add_runes`),
`rune-rt` a red triangle, of the kind `rune`, to give, sell or ask for as any, but
in no list of the bag's. What the buttons do is in the corner
where there's more than usual (`Menu::draw_hints`). Who has it finds "Edit board" under each
piece with a board to lay runes on in the Equip tab (`src/runes/boards.rs`): a
weapon's, one for each slot, the scroll's paper over it if there's one, which A
takes out; or armor's and an accessory's own, where runes teach nothing but do
something by themselves (below). What's burned in is there too, greyed, with a
little padlock; where that's all there is, the row says "View board", and left and right
only go from one to the next. Y goes from the boards to the runes in
the bag and back, and nothing else does: on the boards arrows go from place to
place, and A lifts a rune to lay it elsewhere; on the runes left and right go by
sign, up and down by colour, and A takes one to lay. B puts away what's in hand.
X lists the skills
anyone's learnt, each with what it's written in and who knows it, grey without all the runes or the room for
it, those missing faint: A lays what there is. What would lose what's been
learnt asks first. A weapon says what its boards are like, `(board "#b" "b#"
"##")` for each slot no scroll's burned into: three or four rows of two places,
`#` or the colour that's at home there; other gear has one only if it says so.
Runes on it go back in the bag as it's taken off (`Stats::pieces`, and
`src/skills/laid.rs` for what's on any gear).

Some runes are two or more in one piece, in a line or bent, of a colour or two:
`(joined rt rw bx)` in `items.lisp`, or a bent one's rows, `(joined "rt .." "rw rx")`,
each an item after the single ones, `rune-rt-rw-bx` and `rune-rt-rwrx`, called as
it sounds, Ramizo. In the editor they're past the four colours, if there are any. In
hand Y turns one, a quarter round, or a half if it's too long for a row; laid over
others, those are back in the bag, whole; and it's lifted as one (`defs::Board`
knows which runes are one). It counts as one for the AP to learn what's laid. If all
on it says something, that's a tenth stronger, for a tenth less MP for each rune past
its first, one MP at least; if only some does, the rest does no harm. What's learnt
by a scroll is laid again in single runes, one's own as it was. They don't come out
of scrolls.

What runes say is read by `defs::read_runes`, along the rows and down the columns,
as in a crossword; a word counts if all its runes hang together with what it's
about, and backwards it's the opposite:

| signs | | signs | |
|---|---|---|---|
| `twx` / `xwt` | fire / ice | `op` / `po` | leaves a status / cures |
| `txw` / `wxt` | thunder / rock | `dp` / `pd` | quick / held back a turn |
| `xtw` / `wtx` | leaf / steel | `td` / `dt` | reaches further / less far, a bit stronger |
| `od` / `do` | gives / takes | `oxp`, `oxxp` / `pxo` | stronger / weaker and cheaper |
| `dw`, `to` crossed in a square | Scan, Card | `dx` / `xd`, `pt` / `tp` | once / always, as one strikes / is struck |

Each colour more, but on a place of its own, reaches further too: one foe, a line,
those round it, all; what helps, everyone.

The rest is nonsense, and does something all the same, as in Treasure of the
Rudras: what says nothing is called as its signs sound (ra, mi, zo, lo, do, ba:
Ralomi), a weak thud of no element, `thud` in `skills.lisp`, for 4 MP and 4 more a
rune; the editor's board tells if one rune more would make it say something. Two
things at once (Fice?), or a word and its opposite (Fire?), hit four of those
standing, whoever they are, the party too, with the one and the other by turns,
half as strong: Care heals whoever it gets to. They're learnt as any, and cost no
fewer AP.

Which skill that is, the skills' own runes say: the first whose mean the same, as
fire, fire give or steel line; the others that do, like Skewer, a weaker Passing
Cut, are only learnt from their scrolls. What's `(uncopyable)` is never it: nobody's
to have it off a monster, so its runes, a word a line, fit on no board, and no
scroll teaches it, the build checks; it's only to be read, and its words tried.
What can't be more or less, like Steal, or a stat's gain, is that skill
itself. Any other is a skill of one's own (`src/skills/own.rs`): that one, its
`base`, stronger or weaker, for more MP or less, reaching further, sooner or a turn
late, all packed into a number that goes wherever a skill's does (`skills::def`).
Its name comes from its base's `(grades …)`, how far it reaches and when it comes
(Quick Fire, Blaze Line; `Skill::names` in the script crate). It's cast while it's
being learnt, as a scroll's; learnt, for 60 AP and 30 more for each rune, the runes
crumble. Someone knows sixteen of their own at most, and of two that do the same,
only as strong as each other or for other MP, the later. Doubles, and what a spell
does on the map, take it for its base; Mime as it is, but monsters the base. Held
back, it's lost to the opposite element, or if it has none, to any scratch. It
can't be mastered.

With a when, runes are what gear does by itself while it's worn, a habit, in a
weapon's slot too: `habits.lisp` (`src/habits.rs`) has each, `(habit "Burning Edge"
(written fire strike sting) (inflicts burn 20) "Strikes may burn.")`. As one
strikes, only with Attack; as one's struck, by a blow that lands; once, as a battle
starts; always. Struck, a cure or a weaker word guards against what it's about. Most
are more of what gear or scrolls do anyway. `(casts n)` does the skill the runes say
besides (`src/battle/itself.rs`), n times in a hundred, after what's going on and
before the next turn: harm at who was struck or struck them, or the first foe as a
battle starts, healing for who's worst off, if anyone's hurt, the rest for its
wearer. It takes its MP each time, and doesn't happen without; those that give or
take are `free`. All do more the stronger what's said is, and more where they
belong: strike in a weapon, struck in armor, the rest in an accessory. Of an
element's gains, `give always`, a weapon teaches them instead. What says a when
that's no habit is nonsense or nothing.

Steal, `(steal id "Name" (mp n) (learn n) (master n) "About.")` (the
Thief Scroll teaches it), takes an item from a foe: the first of its steal
list, rarest first, that comes up at its chance, off the list then; "Couldn't
steal." if none does, "Nothing to steal." once it's empty. Learning, it
fails as often as other skills do. What it takes counts towards mastering
it, the rarer the more: a tenth of 100 less the item's chance, rounded up,
1 to 10; mastered, it has two goes at each, and one more with the Thief
Gloves on (`Stats::goes`).

On the map, Y right in front of someone with an `(on cast steal …)`
(`script/README.md`) offers it to who's learnt it or wears the Thief Gloves
(its scroll isn't used up for a try). Some only do something about it; a `(steals …)` in it opens a
window (`stealing.rs`) with all they have, each thing with its chance, to
pick from, asked first; what's gone is grey, "Got". A few tries ever, three
unless their script says, are kept in the save (`Game::robbed`); with none
left it still opens, all grey, for no MP. Each try, whatever comes of it,
moves the thief 2 away from leaf magic and the rest of the party 1
(`skills::sway`): so they heal less, till they've healed enough, a point a
cast; Hana may put on a cursed weapon then, and the Call Scroll wait for her
to be at home enough in it again. It counts towards mastering Steal as in
battle.

A song on the Pan Flute (see there) takes the mind of whoever hears it, with
something left in their pockets and a try at it, off them, if anyone along
steals (`Game::distract`): for ten seconds out on the map (`LISTENS`; not
while a menu or the window's up), a note in a bubble over them, blinking the
last three, each thing's an eighth likelier for each grade of the song's, D
to S: at best half as much again. The window has those chances in yellow. A
failed try ends it. The songs learnt are a C to an A; an S takes a tune of
the player's own.

Card, `(card id "Name" (mp n) (learn n) (master n) "About.")` (the Card
Scroll teaches it), needs the Cards (grey in the list without them, "Needs
the Cards"). Aimed at a monster, it turns it into its card, the first
`(drop card …)` in its script: 5 in a hundred at full HP up to 90 near
death, less while learning, as other skills fail. Caught, the monster goes
up in smoke as if beaten, its card rising where it stood, "Got Slime
card!" and in the Cards right away; it leaves no gold, AP or drops, and
its `(on dead …)` doesn't run. A miss says "It slips free!" and uses the
turn; a boss, or a monster with no card, "No card for it." before
anything. Each catch counts 1 towards mastering it, `(master 12)`. Mastered, it brings
`(redeem id "Name" (of card) (mp n) "About.")`, Card★: a card for the two
items in its `(becomes …)`, from the Skills tab (yellow, like Care) or in
battle, where it uses the turn. It opens the Cards, "Redeem", the
caster's MP on top, under the card with the cursor what it yields ("Apple
x2", "Onigiri and Apple"); A asks "Redeem Slime for Onigiri and Apple?"
(on three lines, "Redeem it" for a name too long for the screen), Yes the
answer at first, No for a `unique` card, which warns it may be gone for
good. Not without the MP, or without room in the bag for both.

Call, `(call id "Name" (mp n) (learn n) (master n) "About.")`
(`battle/call.rs`; the Call Scroll teaches it, to whoever's at home in leaf
magic by 30), is leaf magic: it puts a monster in the caster's place by its card, for the rest of a battle. It opens the Cards
(`case/calling.rs`): those with no `(calls …)` in `cards.lisp` dimmed, and
those there's only one of, as the last is kept; A on another shows its
copies, best first, the worst chosen, and what comes: its kind's stats and, for each point
of the copy's strength (its kind's and its level), 20 HP and 3 ATK
more, and for each of its arrows, 1 SPD and 1 DEF. Of its kind's `(mp n)` it
has half by a copy just got, a sixth more a level, and all at the last. Its HP is (100 + a)%
of that, by the caster's leaf affinity. It's at home in its kind's
element and what it casts, 5 a point, and as far from the opposite one, unless
its kind says where, `(affinity (ice n) …)`, as in `party.lisp`: the Mimic and
Ponta, who copy anything, say `(affinity)`, nowhere;
the icons beside its name show in what. A spell or a blow on it counts its element,
as on the same monster met: what it's immune to does nothing, what it
absorbs heals it, the opposite hurts it twice or three times over.
The copy is used up (not if it fizzles, being learnt). The monster acts at
once, commanded like one of the party but for the bag: Attack, as its kind
strikes, in its element, what that `(inflicts …)` too; the skills its kind
knows; Defend; and Return, on X, a turn, asking first as Defend does. In the
battle it's the `Stats` in the caster's place (`Stats::called`), theirs kept
in `Battle::away` till it falls, returns or the battle's over: then they're
back as they were, and learn from it if it's won.

A card's `(calls …)` may name two more: they come along, in the others'
places, with half of what the card's strength gives, and go when the first
does. One of them fallen is gone (`Battle::gone`) till a recall,
`(recall id "Name" (of spell) (mp n) "About.")`, the Cyclops's Call,
brings back all who fell, with all their HP. It looks as that spell's scroll
does; a monster's script calls its side again with it, the box saying who
after that icon, "Call: Flams".

`(teach-monsters)` in a script (`case/teaching.rs`) opens the Cards to teach a
monster a skill, for `(lesson n)` of its scroll, in `items.lisp`; without one
none can be taught it, nor what the kind knows by itself or hasn't the MP for.
It's the kind that learns (`Collection::taught`, saved by its card): whoever
comes of it knows the skill, by any copy or along with another, and it counts
in what they're at home in. A kind knows one that way; the next goes in its
place. Monsters met know only what's in `monsters.lisp`.

A card may do something instead, `(does skill-or-item …)`: called, it's up
over the caster and does one of these at random, once (`Battle::does`),
nobody coming in their place. Whatever it is, it's for everyone: a spell at
every foe, its element counting, a bomb; healing, a dish or a boost for all
of the party. `(skill n)` is n in a hundred as strong, and all but a bomb is
the stronger the more they're at home in leaf magic, as a monster's HP.

Each call counts the copy's strength towards mastering Call. Mastered, it
brings `(wake id "Name" (of call) (mp n) "About.")`, Call★: the same by a
`unique` card, which to Call is fast asleep. The card isn't used up, but
rests till a night's sleep (`Collection::resting`, saved).

Mime, `(mime id "Name" (of anyone) (mp n) "About.")` (`battle/mime.rs`), does
again what was done last in the battle, by anyone else, or with `(of
allies)` by someone else on their side: an Attack, Defend or a skill, as
strong as whoever does it, for no MP but its own, keeping them as long as
that would. Not doubles, items, or what takes a card. The list says what it
would be, "Now: Fire". Copied, it's gone till somebody does something else,
so nobody goes on with the same alone (`Battle::did`). It's ice magic, as a
Mirror is, and looks like it. For monsters, called
ones too: the Mimic's copies anyone, in its own fight too, Ponta's his side.

Cover, `(cover id "Name" (mp n) "About.")`, is for monsters, called ones
too: it defends, and till its next turn it steps in before anyone else on its
side who's struck at (`Battle::step_in`), taking the blow: an Attack, a
charge's, a bite, a technique at one of them. Spells, and what reaches
several, it lets by.

Forage, `(forage id "Name" (mp n) "About.")`, is for monsters too, called
ones and foes: something that grows or lies about there, by the map's
`forage` list. One called finds it once a battle, and it's had at once if
nothing of it goes to waste (`Battle::needs`): by the worst off of those short
of as much HP or MP as it gives, of half their HP if it gives all, or by
someone fallen it brings back; or else it's in the bag. A foe eats it, if one
of its side's hurt, and then it finds something to eat if there's any
on the list; else it has it on it, as what it stole, for whoever beats it, and
looks no more.

A charge, `(charge id "Name" (hit n) (broken what …) (mp n) (learn n)
"About.")` (`Battle::held`, `Battle::release`), is a blow held back: chosen
and paid for, whoever does it is ringed in yellow, and on their next turn, as
far away as its rank, it lands by itself, on whom it was for or, them gone,
another. A monster's is for nobody yet, unless its script aims it, `(skill id
last)`, say: then they're ringed in red. n in a hundred of their attack, before the defense is taken off
(techniques' is after), at most 100 on whoever defends. They do nothing else
meanwhile. Haste and Slow change the wait, a stun only puts it off; being
hurt by a spell of `broken`'s element, or a blow taking so many in a hundred
of their most HP (rounded up, so 1 is any), loses it, a dizzy bubble showing
(`Battle::jolt`). The Still Scroll teaches one, only to Rin; those without
`(learn n)` no scroll does: they're for monsters, called ones too.

A stance, `(stance id "Name" (answer n) (mp n) "About.")`, is for themselves
alone: they defend, and the first strike to land on them before their next
turn (an Attack, or a technique at one of them; no spell) is answered with a
plain one, n in a hundred of their attack. No scroll teaches the one there
is, the snake's Coil.

Drain, `(drain id "Name" (hit n) (mp n) "About.")`, is for monsters, called
ones too: no scroll teaches it. A bite, n in a hundred of a plain strike,
all it takes back as HP.

Mirror, `(spell id "Name" (mirror n) (mp n) (learn n) "About.")` (the
Glass Scroll teaches it), is ice magic cast at one of the party: for `n`
of their turns, as Reflect in Final Fantasy, a white ring blinks round
them and a spell cast at them, a monster's or healing from the rest of the
party, bounces back to whoever cast it; one bounced back to
a monster counts its element. Spells on everyone, items and scrolls go
through, as does their own healing. Each cast counts 20 towards learning
or mastering it; `(master n (power p))` makes it last `p` in a hundred as
long.

A spell (`fire`, `ice`, `thunder` or `rock` damage to one foe, or `heal`
for one of the party) is learnt once and cast with the Skill command in
battle (healing ones, like Care, from the Skills tab too); a scroll of one already known does
nothing in a slot. A technique (`tech`) is learnt and used the same way,
in battle only: a strike at one foe, `(hit n)` in a hundred of a plain
attack's damage, its defense counting, with no element; its scroll is
plain (`ScrollEmpty.png`), and the master gives Rin his Quick Draw's. With
`(line dash)` or `(line stone)` it reaches every foe on the line from the
user through the one aimed at and on (10 px either side), with `(zone
shuriken)` or `(zone spin)` every foe within 32 px of it (24 for a spin);
while aiming, a dotted line or circle shows them, a white cursor over the
one aimed at and faint ones over the rest, as in Chrono Trigger (lit less
in the turn column too), and each is hit in turn as the dash, stone,
shuriken or spin passes (`game/src/sweep.rs`). A monster's reaches those of
the party it would, aimed at one of them: a line gets a second one about four
times in ten. With `(later n)`, Trip's,
the next turn of whoever it hits comes n in a hundred of their usual wait
later, a boss's too, once till they've had it (`Battle::trip`); the turn
column shows it while aiming. A double
(`(double id "Name" (of one other) (hit n) …)`) is in the Skill list of
either of two party members while each knows one of the two skills it's of,
once for each who'd do it with them (`skills::partners`; the one picked is
`Battle::with`): each pays the MP of theirs ("6+4", grey if either is
short), and both their next turns wait by its rank (both lit in the turn
column while choosing). What it does goes by its halves (`Duet::of`):

- a line or zone technique and a spell: the technique, the element and its
  status counting on each foe hit; with healing, `(heal n)`, the party
  healed instead;
- two spells, Steam: n in a hundred of both at one foe, no element in its
  damage, though both set off what they do to it (`(on element …)`), and
  it's shocked;
- a charge and Haste, One Breath: the blow lands there and then;
- healing and a Mirror, Second Wind: the next of the party to fall gets back
  up (`Battle::risen`), once; green rings meanwhile, and no other;
- a Mirror and a spell, Mirror Bolt: pressed on time, it goes on to the next
  foe, up to four times more (`Battle::bounces`).

While
being learnt, at progress p from 0 to 1, it can
already be cast: MP × (2 − p), power × (½ + ½p), and it works (40 +
60p)% of the time, else "The spell fizzles!", the MP gone. A gain
(`attack`, `defense`, `speed`, `max-hp`, `max-mp`) counts in as it's
learnt (by progress, rounded down: all of it only once learnt), and can be learnt again and again, each time slower: `learn` × (1
+ times / 2). Constants are in `game/src/skills.rs`.

Mastering, as in Tales of Phantasia (`(master n …)` on a spell or a
technique): a scroll of a skill known already, in a weapon's slot, counts
the HP its uses take off foes or heal in battle, no more than they had or
lacked, up to n; a yellow bar in the Skills tab, nothing in battle. After
the battle that gets there, the skill is mastered (`learnt` 2, so saves
need nothing more) and the scroll crumbles; taking it out or changing the
weapon loses the count, as for learning. Mastered in its place (`(power
n)`, `(rank n)`) the skill gets a star; beside it (`(zone)`, `(line)` or
`(all)` with `(mp n)` and maybe `(power n)`, in a hundred of the plain
one's; spells only) the build adds a starred skill of its
own (`fire*`) after the plain one, listed once that's mastered: the spell's
effect on every foe it reaches at once, its element and status counting,
or healing the whole party (from the Skills tab too). How far a zone
reaches is `zone()` in `game/src/sweep.rs`: the shuriken's, and the spin's,
also a mastered spell's. Skill lists are
cheapest first (then in `skills.lisp` order), doubles after the rest; Y opens all
about one (`draw_skill_details`), in battle as in the menu.
In the menu Y there again forgets one they've learnt, once that's asked
(`Stats::forget`): one out of runes is gone, a scroll's is on its scroll again, since
a puzzle may need it.

Affinity: learning a spell adds 10 to its element and takes 10 from the
opposite one (fire and ice, thunder and rock), each cast that works 1
(`CAST_STEP`), within ±50. Healing (Care), boosts and Call are leaf magic, the same with no
opposite (`affinity[LEAF]`, after the four elements; saved at the end, so
older saves load). Spells learn (100 + a)% as fast and are (100 + 2a)% as
strong above 0, (100 + a)% below: twice as strong at 50, half at −50. A
scroll used in battle is a quarter stronger than its spell's base, so
more than one cast with no affinity, less than one at home in the
element. The status screen shows what they're most at home in.

Scan, `(scan …)` in `skills.lisp`, cast at a foe opens a window over the
battle (`Phase::Scan`): its name and HP, its element (immune or absorbing),
what there still is to steal, what it may drop (`Battle::loot`), and its
`(about …)` from `monsters.lisp`; A or B closes it. The Scan Scroll teaches
it, sold by the Burrow's snake. On the map, Scan at someone runs their `(on
cast scan …)`, which may `(think …)`: the Kappa, the Mole, Ben, the miner,
the hen, the frog and the thief do, two of them about what Scan★ shows.
Mastered by uses, as Steal, Scan has Scan★ beside it, `(reveal …)` in
`skills.lisp` (as Card has Card★), for the map only: Y with nothing else
ahead casts it around the leader (`CastAt::Reveal`): until they step
`REVEAL` pixels from there, the map is grey (`scaled::Gray`) but for
`secret` NPCs and warps, there in colour, and everything outside a circle of
`REVEAL` pixels sways (`scaled::Wave`), no ring around it: where the swaying
rows leave gaps, by the circle and at the screen's sides, what's there
unswayed shows through. Scan★ again, from Y with nothing else ahead, lets it
go at 0 MP (`CastAt::Dispel`): something revealed might be in the way.
Revealed so far: a hatch in the Burrow's corner down to an old cellar
(`burrow-cellar.tmx`, the Study Tome and the AP x3 Scroll), and a chest in
Ben's house. Its look comes in by degrees (`SCAN_RAMP`): the wave first,
then the grey; let go, the other way round. All in, it shows over what's in
the circle, in colour (`Game::peek`): over a chest that's still shut, a
mimic too, the icon of what's in it, what it really is if it's unknown
(`Npc::holds`), blinking; and over whoever listens for a song or a tune, a
few notes from the middle of it, in a bubble, as the flute's staff has it
(`flute::draw_passage`): half of its notes and three at most, one song after
another.

In battle Scan★ is in the Skill list: held (`Battle::focus`), the same
look plays, centred halfway from the party to the secret points (or the
monsters), which show in colour and can be struck; it takes 1 MP at each
of its holder's turns, ends when they're out, and a blow on them makes
them let go 1 time in 5 (`FOCUS_LOST`), said; chosen again, it's let go
for nothing. A point of a monster's that's `secret` (see Battles) is unseen
and unstruck without it: Kagemaru's passes blows on five times over, `(on
hurt (hurt kagemaru (* (damage) 5)))`: any blow, strike, spell, technique or
blast. Once the look is all in, for a second
(`HINT_TICKS`), what a monster would take, `(on item …)`, blinks over it
in colour: one monster and one item, picked at random when Scan★ is
first held, for the whole fight (`Battle::hint`).

## Action hints

A small triangle bobs over what A would start (`Game::actionable`), or
beside or under it where there's no room on the screen over it, like
something on a wall at a map's top edge (`ui::cursor_by`, as in battle). Not
over what's hidden, `(on interact hidden …)`, unless it takes a spell.

In the bottom right corner, the buttons as on a pad (X up, Y left, A
right, B down), empty grey rings: A lit, white with its letter, while it'd
do something here (`Game::a_does`: a monster ahead to strike first,
someone ahead to talk to, water ahead to fish in with the rod), Y while it
would (`Game::y_does`: someone ahead whose `(on cast …)`, its flag checks
gone through, does something, as a plot only with something growing
(`Npc::takes`), water to freeze, the flute around, or Scan★ with a secret
thing or way within its reach: a hint, that, Scan★ working anywhere;
`Game::y_hint`), X while it opens the bag on what just came.

Beside each lit one, what it does, in a word of up to `HINT` (5) letters:
for A what the script says, `(on interact "rest" …)`, else by kind: TALK to
people and animals, OPEN a chest, CHECK one that was opened, READ a sign,
TAKE an item lying about, SOW, PICK or WEED a garden square, LOOK at
anything else; FIGHT and FISH are the game's own. Y's is always USE, as it
opens the picker with all there is to choose from, spells, scrolls and the
flute; X's is BAG.

B's only there in a scene that may be skipped, `(lock skippable)`, by itself:
SKIP, as it starts, or when it's pressed, and while it's held a yellow ring
closes round it (`skip.rs`, `Pad::held`). Not over a text, unless it's held.

They fade in over `HINT_FADE` ticks, and out while neither would, or while
something else is up. They're as round as the screen's own pixels make them;
lit ones and their words have a black outline, one of those wide, to read on
sand and snow (`ui::Pad`), its corners grey, but in dark places and on
windows, where grey would stick out. Rings spread from one not to be missed
(`Pad::ripples`): Y where a `hint` says to use something that can be, and A
in a battle till the first button's pressed.

## Ice on water

Y facing water on the ground (level 0, a tile with the pack's water colour
in it and collision there, not in a `flowing` rectangle), or poison, with Ice known or
an Ice Scroll in the bag opens the Cast picker for it; cast, the 3×3 tiles
around the first unfrozen water tile ahead (up to `CAST_REACH`) freeze
(`Map::freeze`, a bit per tile, gone with the map). The build makes each
water tile's frozen twin (`FROZEN`), drawn in its place. Stepping onto ice
slides the leader `SLIDE` pixels a tick that way, into the middle of the
tiles across: it stops when something's in the way, then any direction
slides again, or off the ice once square on a tile.

## Poison

The pack's purple pools are poison (`poison.rs`), known by their colours, as
water is, and walked into, with no collision. Whoever of the party has their feet
in it (level 0, nothing on it there) loses a twentieth of their most HP `FIRST`
ticks after someone stepped in, then every `EVERY`, never the last one; not in a
talk or a scene, nor in a battle. They turn violet for a moment, the number rises
and their HP shows (`Game::draw_poisoned`), with the sound `bubble`. Gear proof
against poison (`(proof poison n)`, `habits.lisp`) keeps it off as often. Anyone in
it, the party or not, wades: their feet aren't drawn, ripples round them are
(`Wading`), and it bubbles (`draw_bubbles`). Ice freezes it as it does water.

## Reflections

Whoever stands above water, on a bank, a pier or a bridge, shows in it
(`mirror.rs`): drawn a second time upside down, before anything else on
the ground's level, only where the ground shows the pack's plain water
colour, `SHOWN` eighths of them mixed with it, the rows swaying. So banks,
foam, bridges and the streaks on ice cover it. The row they're mirrored in
(`Game::waterline`) is up to `BANK` pixels under their feet, a bank's
height.

In a map's `mirror` rectangles they show the same way, but upright, facing
the other way up or down, `CLEAR` eighths of them, only on the tiles' plain
`GLASS`. An NPC's `reflection` is what's drawn of it in both. Only who's
drawn as someone shows, not what's painted on the map.

## The Pan Flute

The Pan Flute (`PAN_FLUTE`, a key item) from the bag closes the menu and
plays (`flute.rs`, the music turned down). Y offers it too, at the top of
its items (`Menu::also`), where it'd do something (`Game::flute_useful`):
someone near enough to hear it who reacts to a song or has pockets to pick
(see Steal), a monster awake for the Lullaby, rain for the Sun Song, or a
dry day where it can rain, or snow hard, for a rain song. First a song
learnt is chosen (from `songs.lisp`, `Flute::choosing`): they're stacked along the top,
on parchment like the staff, set apart from the menus,
the one on top with its name and notes and an edge of the next few
showing under it, arrows for more above or below, the staff faded; up and
down bring another on top with a rustle of paper (`Sfx::Page`), A plays it, B puts the flute away. With one
learnt or none, it plays at once, and B puts it away. Then ↓ ← → ↑ A X Y
each sound a note, low to high, G A B C D E F (as many tunes as fit on
seven notes), synthesized by the build (`NOTE_SFX`): held up to a second
and a half, the next note fading it out (`audio::Mixer`), so a note
lasts as long as a song's beat for it. A staff along the bottom, a treble clef at
its start, shows them on its lines and between by pitch, G on the second
line up, each an eighth note (its button the head, a stem and a flag),
over the song chosen's faint ones; notes that begin another
song learnt bring that one on top instead. B goes back to choosing.
Notes of no song are a song of the player's own: after `melody::FEWEST`
(4) of them, a pause of two seconds (`PAUSE`), or `MAX_NOTES` (13) a
moment after the last, ends it, graded (`melody::grade`, `Step::Free`).
Those within `SONG_REACH` pixels with an `(on song else …)`, or pockets to
pick, hear it, the flute put away; without any it goes back to choosing.
Its grade: shape (mostly steps; turning up and down, a leap wider than a fifth turning back at
once; no note thrice in a row, three different at least), intervals (how
sweet its moves sound on average, by their size: steps and thirds best,
the tritone and the seventh worst) and ending (the last note, as it came
to it: where it began, a third or fifth above, or by a step), each 0 to
3, and a letter for the total, S for all 9, A, B, C, D, or 4 to 0 for
scripts' `(grade)`; a song learnt has one too. The Burrow's stage
(`stage.lisp`) pays by it. Once the notes played end as any
song learnt's, it plays back in its rhythm (its `(beats …)`, tenths of
a second each), lit on the staff, and the flute's put away: NPCs within
`SONG_REACH` pixels run their `(on song id …)`, or `(on song else …)`
for a song without one (`Game::sing`). Notes played ending as a tune
someone within `SONG_REACH` listens for (`(on song (notes …))`, its event
`song:` and a digit each note, `flute::tune`) are heard at once, a song
learnt or not: the flute's put away a moment later, and their section
runs (`Game::hear`); the flute's of use near them. The Kappa, the Mole, the hen, the
frog, the monk, the thief, the elder, the miner and his wife react to
some, with a bubble (the Kappa plays along); the miner gives the Iron
Anklet for his waking song, Frere Jacques. A song's `(map …)` does more:
`sleep` (the Lullaby) puts monsters there to sleep (`Npc::asleep`: still,
a sleepy bubble over them, no fight unless struck first, until the map
is left), `dance` (the Mountain King) sets them dancing (`Npc::danced`:
hopping and turning, their scripts still, seeing nothing, not even
touched, until the map is left; A still strikes first), `clear` (the
Sun Song) clears the day's rain, and `rain` (It's Raining, Raindrop)
brings it for the day, on a map with `rain`; on one with `snow`, it snows
hard instead. `(visit map who)` (Pop, Weasel) brings someone of another map
beside the leader (`Game::visit`), to do their `(on event visit …)`, and
they're gone: one more NPC on the map while they're there, as an item's
script is.

`(teach-song id)` brings the flute up with no choosing, the song's notes
faint on the staff: each played after them lights up, a wrong one shows
in red and ends the try, the staff up a while longer (`MISSED`) to see
it, as does B; played right to the end, the song's
learnt (its flag `song:id`, `(knows-song id)`), to the sound of an item
got; else it isn't, and the script goes on either way. The Burrow's
Kappa gives the flute and teaches the Lullaby, the Sun Song and Ode to
Joy, one a visit; the miner's wife, in the village, once the mine's
rubble is gone and the party has a flute, Twinkle, Frere Jacques and the
Bridal Chorus. A stone tablet against the wall of the Cyclops's hall
(`carving.lisp`) has the Mountain King cut into it: without the flute,
rows of marks like notes; with it, the song to play after them.

In battle the flute is first among the items (`Battle::flute`, set when the
battle starts) once a song's learnt, for anyone's turn, battle time stopped
while it's up (`Phase::Flute`; the game plays it, `Flute::battle`). The
stack shows what each song does there, its `(battle …)` in `songs.lisp`: a
boost's icon, a sleepy bubble or a slow one. A note that begins no song
learnt shows in red, the song chosen still faint, and after `MISSED` the
turn is lost (`Step::Missed`); B goes back as on the map, and with nothing
chosen, back to the items. Played right, the song plays back and then
(`Battle::played`): a boost goes on everyone standing, half as strong as a
dish's (a quarter more attack or defense, a twentieth of max HP back, two
thirds the wait, half the added critical chance; `Battle::sung`), not over a
dish's; `sleep` puts monsters not `(immune status)` to sleep for their next
turn (`Status::Sleep`, a sleepy bubble), each by its own chance,
`LULL_CHANCE`, halved for each time it has dozed off before; `slow` slows
them as an ice scroll's would. The Lullaby lulls, the Mountain King slows,
the Sun Song regenerates, Ode to Joy gives power, Twinkle focus, Frere
Jacques haste, the Bridal Chorus guard.

## Sparks

`(spark line)` sets a `Spark` off along a named polyline
(`SCRIPT_LINES`, numbered by the build as `SCRIPT_WARPS` are):
`SPARK_SPEED` pixels a tick, a crackling arc `SPARK_ARC` ticks long
behind it and glints left along the way. At a plate with no block on
it, it goes out in a puff; the script waits until it's done and reads
the plates' flags.

## Jumping gaps

Holding a direction into a `gap` rectangle (`MapData::gaps`) for
`JUMP_LEAN` ticks jumps it (`Game::leap`): `JUMP_SPEED` pixels a tick, to
the nearest spot past it with room, at most `MAX_JUMP` pixels away. Anyone
in the party whose hitbox is over a gap is drawn in their `Jump.png` pose,
lifted up to `JUMP_HEIGHT` pixels by how far across they are
(`Game::airborne`), so followers jump it too, on the leader's trail.

## Fishing

Fish swim in a map's `fishing` rectangles (`fishing.rs`, `Pond`): one
for every `FISH_AREA` square pixels of a rectangle, at most `PER_WATER`,
each one of its `catches` by weight (cards only with the `card-case`),
and as long as chance has it, between its kind's `(size from to)` in cm,
two dice, so seldom near either end (`fishing/length.rs`). Their shadows
are the water drawn again, darker, through the outline of what each is
(its icon's, `Sheet::shape`, cropped and shrunk to fit, the longer the
fish the less, mirrored swimming right; `Shade`, as people's shadows),
under ice hidden. They swim about on their own dice, so the game's don't
change; one caught comes back after `RESPAWN`.

A map's `catch` points lie in its waters (`Lying`), shadows that don't
move, each caught once (a flag, `catch:{map}:{object id}`, remembers it):
the float landing within `SNAG` pixels of one, the hook catches on it
after `SNAGGING` ticks (a "!", no bait taken, no hurry), and A pulls it
in without a fight (`STILL`), its `say` said then. Fish keep `KEEP`
pixels from it, turning back short, so by it it's all there is to catch:
the Silver Cup in the village's river, by the fisher, the first catch.

With a rod (an accessory with `(bait)`, the Fishing Rod) in the bag or
worn, facing water in a `fishing` rectangle, A held charges a cast, a
bar under the leader (as a party member's HP bar in battle) filling and
emptying again (`CHARGE`); let go, the float flies out, the fuller the
farther, from the nearest water `NEAREST` up to `FARTHEST` pixels out,
where there's water. The bait is what's in the slot of a rod worn, else
`BAIT` (worms, in `game/build.rs`), from the bag, the one in the slot
staying there; with none of it in the bag, `no-bait` is said instead, or
for the slot's, `no-slotted-bait` (`consts.lisp`). `(bait big)`, the
Shrimp, brings only fish of 40 cm and up (`BIG`), from farther
(`NOTICE`). A fish within `NOTICE` pixels of the float may notice it
(one tick in `NOTICES`, twice as often in the rain), comes over, nibbles
0 to 2 times (the float dips; A then scares it off) and bites: a "!", a
splash, and the bait's taken. A within `BITE` ticks hooks it, else it
gets away. B, or A with nothing at the float, reels in before a bite,
the bait kept.

Hooked, it runs off with some line first, then the fight: A held reels
in, straining the line, the bar under the leader filling, a little while
the fish is calm, fast while it thrashes; let go, it eases and a
thrashing fish runs with the line. Before thrashing it winds up (`TELL`:
the float dips, the rings widen); the line goes yellow past half, red
past three quarters, slack and bowed while let go. Full (`FULL`), the
line snaps; out past `GONE`, or farther yet from well back from the
water (`Fishing::gone`), it's gone; brought in to `LAND` pixels past the
nearest water, it's caught, held up in the item pose. How one fights
goes by its length (`Fight::of`): the longer, the slower it's reeled in,
the more the line strains and the longer it thrashes. A test has a bot
land any length seeing what it does a third of a second late, and none
of the longest at twice that.

What's caught swimming is kept in the Fishing Log (`fishing/log.rs`),
with or without the item, `fishing-log`, that opens it from the bag: for
each water, by its rectangles' `water`, and each kind, how many, and the
biggest. The waters are in the order something was first caught there,
those with nothing left to find last, in grey; a star's by one till its
page has been up since something new was caught there, and by the Log in
the bag when it was. A page has each of the water's kinds in it, as a
shade till it's caught; where no weather comes, darker.

## Liar's dice

A script's `(dice …)` (`dice.rs`, `dice/draw.rs`; the pictures are
`Ui/Dice.png`): one against one, up to three dice each, under cups, each seeing
only their own. A bid is a tower of dice: how many of all of them
show a number. Theirs is red, the player's blue: up and down make it higher
or lower, left and right change the number, A bids it; it has to be
taller than the one before, or as tall with a higher number, and there's no
end to how tall. Y calls their bid a lie, and B asks whether to give up.
Then the cups come off, the dice bid light up, and whoever's wrong hands a
die, outlined in red, over to the other and begins the next round. Out of
dice, they've lost.

They decide in `Dice::decide`, by their own dice, by chance and by what the
player bid, as well as their level says, see `dice` in
[`script/README.md`](../script/README.md); the level goes up when they're
beaten and down when they win (`Game::dice_level`, saved). The table comes
up over the map, which stays where it was, half as light, clouds and water
going on.

## Cards

`game/cards.lisp` lists the cards for `(cards …)` games, in rows of five
(`CARD_ROW`), as the Cards show them; only the last may have fewer:

```lisp
(row small (scales 14)
  (card slime-card "Slime" "Slime" (strength 1) (arrows n e)
    "Sticky, but harmless." (becomes onigiri apple))
  …)
```

A row has an id, and what the snake in the Burrow gives for all five.
Scripts and their tests go through them with `(each-row …)`, see
[`script/README.md`](../script/README.md).

A card's third part is a folder in `Actor/Monster` or `Actor/Character`, an
item's id (its icon), or any picture in the asset pack by its path (or in
`Items`, as icons are named): the card shows its first 16×16 frame. Arrows, of `n ne e se s
sw w nw`, are drawn on the card's edges and corners; the strength, 1 to 15 (A to F past 9),
at the bottom right. A card with `(strength 0)` and no arrows is a
blocker, half blue half red: put down, it's like the board's rocks, no
one's, never flipped or counted, so never won or lost, but a perfect game
takes it with the rest. `(becomes item item)`, after the line about it,
is what Card★ redeems it for (see Skills); every card has one. `(calls
monster …)`, if there, is who comes when it's called, and who along with it
(see Call, in Skills); on a `unique` one, by Call★. `(does …)` is what it
does then instead.

Cards come from chests (`chest` naming a card), `(give …)` and monsters'
`(drop …)`, but only once the player has the `card-case` item; until then
none come in (monsters don't drop them at all), and chests with a card
stay shut. A card there's only one of belongs in a chest (or a script that
checks `(has card-case)`), not in the drop of a monster that can be beaten
only once. A card marked `unique` (after its line about it) is one of a
kind: once the player has one, opponents leave it out of their hand, unless
they won it from the player, or the game's `friendly`. Every other card must come again and again,
which a test checks, as Call uses them up: dropped by a monster that's back
on its map each time, or by its `rare` kind, in the deck of a game
that isn't `friendly`, among fishing `catches`, or in an item's `(random
…)`. The Cards show those not found yet as silhouettes. A game started
with `(cards …)` plays `card-music` (`consts.lisp`).

Each card the player has is one of its own (`cards::Card`, kept in a
`cards::Collection`): its kind, its arrows and its experience. A new
one, found, dropped, caught or given, has its kind's arrows, one time in
two with one moved to a way it doesn't point (`Card::new`). A game, but
a friendly one, earns each card played a point, and one more for each card it turns over; at
`LEVELS` (16, 48 and 96 points) it goes up a level, its kind's strength
and the level its strength (to 15), a gold pip beside it for each
level: once the game's over, a card that went up one sparkles on the
board, its new pip there, and a note after the game says so. The player keeps `KEPT` (240):
past that, wherever the last came from, the Cards open once it's told, and
don't close till enough were set free, a spare one at a time
(`Giving::free`), their worth in Scales kept (`Collection::freed`) for a
script's `(pay-freed)`, the snake's. There's room for `MAX_CARDS` (255) meanwhile; one more is
lost, and traps.
Opponents play their own of each card in their deck: from `WINDOW` (6)
of it, weakest first whatever the order it's listed in, moving a card
up every `WINS_A_CARD` (3) games the party has won against them till it
holds their strongest (`duel::window`); and better (`Card::theirs`: a
level for each step past the first, maybe one more, and from step 2
maybe an arrow more, at 3 maybe two) a step every `WINS_A_STEP` (5)
wins since that card joined the window (`duel::joined`), as if levelled
by playing, up to their skill (`duel::bonus`): a card new to their hand
comes plain. Only wins count, friendly ones
too, a perfect game as many as the cards it takes (`Outcome::wins`), so losing never makes it harder; first games are against their
weakest, plain. How well they play is their skill, or with `(skill n
most)`, from it a skill better every `WINS_A_SKILL` (15) wins up to the
most (`duel::grown`), the cards' bonus capped by the most. The wins are
saved, by opponent.
Cards change hands as they are. Picking a hand, A on a kind whose cards
differ asks which, best first (by level, then arrows); the Cards and
the picker show the best of each kind, and in the Cards, A on a kind
the player has more than one of shows them all the same way, to browse
(`case::draw_copies`), A or B back. Giving cards to the snake, and
Card★, take the worst of a kind. A board has two rocks or three.

A game may have rules (`duel::Rules`), words at the end of `(cards …)`:
`(level n)`, how many levels up their cards start; `friendly`; `open`,
both hands shown, and the opponent playing by the player's too (from skill
3 weighing the best answer to each move); `sudden-death`, a draw going on
with the cards that are each side's on the board. Ran's Shio Cup in
Shiohama (`ran.lisp`) and, once it's won, the elder's Hinoki Cup in the
village (`hinoki-cup.lisp`) are three open, friendly games in a row, each
one's cards a level up from the last's (`(level n)`). In the Shio Cup the
opponents have names of their own (`ran-cup`), so only the Cup makes them
better at it; in the Hinoki Cup their usual ones, and decks of five, so
they play all of them, grown with every game won against them. Their
guests share a script, `cup-guest.lisp`, and differ by their properties.

## Start screen

The game boots to it (`src/title.rs`): black, the star cube far to the
left, a quarter of it in sight, and the choices bottom right with no
window behind them, wrapping round from one end to the other: New Game,
Continue (with a save: the latest, and then
it's under the cursor), Load (the save slots without New Game; B goes
back) and Credits. Each choice has an angle for the cube, which turns
slowly to it, swaying a little; the angles and the speed are consts at the
top of `title.rs`.

The cube (`src/cube.rs`) is drawn with vectors at the screen's own pixels:
a glass cube with bevelled edges and cut corners, each cut a little
different, its facets giving back a studio's lights as they turn, a
faceted star and bubbles inside. It's painted a row at a time, back to
front, blending, each pixel covered as much as a shape overlaps it, and
dithered to the screen's colours; no frame is kept.

The start screen is a map of its own, built by `build.rs` (`TITLE`, not
among the maps): nothing on it but `start.lisp`'s script, run all along by
an NPC nobody sees, and a game boots there with nobody in the party. Its
`(on start …)` plays the screen's `(music …)` (without one it's quiet);
`(on event credits …)` is what Credits shows, a `(page …)` read on with A
or B, before the choices come back; `(on event new-game …)` is New Game
(from the screen, or the slots after losing a battle), the cube still
behind it and in the scene's light: who joins, what's said, and last
`(wake map point)`, where the game begins (the build requires it; the
world check starts there). Leaving the start screen's map ends it.

## Saving

`(save)` opens the save slots; where there are no monsters on the map the
menu has a Save tab too.

A save holds the flags, items, cards (each with its arrows and experience),
the last hand played (each card's kind and level, picked again at that
level if one's left, else the best), the cards opponents won and the games
won against each, who's been stolen from, the journal, gold, party (and who
left it) and where the player stands. Flags and items go by number, a bit
for each flag and a byte for each item, how many; the rest is named by
hashes of its name. Either way it still loads after `items.lisp`, the
scripts or the maps change (whatever is gone is left out).

`saved.lisp` gives each flag and item its number, for good, and each name an
object keeps, `self:crop` (at the save's end, a byte or more each), and says
what a flag means. What it doesn't have yet works, but isn't saved, with a warning
as the game's built; `just check` fails till `just fix` has added it, with
the next number free. A number never changes or goes: a new name for a flag
is written there too, and one that's gone stays as `(removed …)`, not to be
used again, or the build fails. A test holds the list against the last
commit's. `here:` flags aren't in it: they last only while on a map.

The format has a version, 3: what's added goes at its end. Those before
still load, whatever their age (`src/save/old.rs`): version 2, with flags
and items by name, and 1, which had grown at its end for long. A save fits
in two 4K sectors; a test checks that the fullest does, with room to spare.

Each frontend stores it its own way: the device in the last three 4K
sectors of the flash, and a longer one's rest in the three before (`memory.x`
keeps the program out of them), the web
version in the browser's local storage, the simulator in
`~/.starcube/save1.bin` … `save3.bin` (moved there from `~/.the-game`,
the game's old name, the first time it runs).

`just unpack save1` writes the simulator's `save1.bin` as text beside it,
`save1.lisp`, to look into or change by hand, every flag, item, card and
stat by its name; `just pack save1` makes it a save again and keeps the one
before as `save1.old`. A mistake in it is an error with its line, and
nothing's written. It reads saves of any version and writes today's. With a
`/` in it, it's a path to any other save. What may be in the text is at the
top of `src/save/text.rs`. An opponent at cards no longer in the game is a
number, the hash the save has.

## Sound

The game reports what should be heard (`Game::take_audio`: start a track,
play an effect, how loud the music and what's heard nearby are) and
`game::audio::Mixer` turns that into samples, so the simulator, the browser
and the console sound the same. `game/build.rs` converts music (OGG) and
effects (WAV) to mono 16 kHz IMA ADPCM, about 8 KB per second; the effects
are listed in `SFX` in `game/build/audio.rs`. Of a track that plays the
same music twice, as many of the pack's do, only the first half goes in: it
loops anyway. The sounds maps' `ambient` rectangles name are made to loop,
their ends blended together, and as loud as each other; the mixer plays one
at a time beside the music, its volume gliding to what the game says. The
files stay as they are. On the console the mixer runs on the second core
and streams to the amplifier over I2S (PIO and DMA).

## World check

`src/world.rs` (a test) reads the maps and scripts as a graph: each map's
walkable areas by the game's own collision, joined by warps and by gates
(solid things with `when`/`unless`), and each script section as what it
needs on the way to what it gives. A gate is out of the way once its
`unless` flag is set, or the flag its start section hides it on (`(on
start (when rubble-cleared (hide)))`). Water that freezes is walked on
once Ice can be cast (a scroll of it got), sliding not followed. An
`(on song …)` section runs from where it's heard, with the Pan Flute got
and the song learnt (any of them for `else`; a tune takes none). A code
is known once someone tells it, `(hint code …)`, and what's `secret` is
there once Scan★ can be cast. From
the start (where `start.lisp`'s new-game wakes the leader, with what it
gives) it opens up in
rounds, each item with where it first comes from, and reports what's never
reached (maps, warps, chests and NPCs), things needed but never got, gates with a way around (not
switches, whose flag another script reads), things given for nothing
again and again, and items there's no getting (`unobtainable`: nothing
that's reached gives them, no script, chest, shop, drop, steal, catch, box,
Card★, purifying, burning in or gear of whoever joins); scenes where someone of the party speaks (`Rin: …`) who
may not be along, not joined yet or gone again (an `(in-party …)` in the
script settles it); who walks into a wall, everyone watched going about
for a while; what a shop sells for less than shops pay; and loose ends (`loose.rs`), by the scripts alone:
flags set and never asked about, or the other way round (as the build has
it, `build/uses.rs`), favours never done, songs that do
nothing and nobody minds; locks whose code no one tells, and hints of
none (`untold`, `idle-hint`). It ends with the people who always say the
same. In the graph, blue dotted arrows run from where a gate's
flag, or what its own script needs, comes from.

The test fails on findings `world.lisp` doesn't allow (`(allow key)`, the
key printed after each finding), and on an allow that no longer matches.

```
just world                                      # the report
WORLD_DOT=world.dot cargo test -p game world    # and the graph
dot -Tsvg world.dot > world.svg
```

## Boss bench

`src/bench.rs` (an ignored test) fights a monster again and again in a
bare arena, a bot choosing for the party (`decide`: finish the last foe if a
strike will, heal whoever's below 40%, raise the fallen, drink below 25% MP,
call the strongest monster there's a spare card of, else what does the most
harm they can pay for, no spell at a mirror), each run its own seed, and sums up: won,
lost, turns, HP and MP left, items used. Same seed, party and data, same
fight.

```
BENCH_MONSTER=Kagemaru BENCH_SAVE=~/.starcube/save1.bin \
  cargo test -q -p game --release bench -- --ignored --nocapture
```

`BENCH_MONSTER` takes a list too (`Slime,Bat,Snake`). Without `BENCH_SAVE`
it's `BENCH_PARTY` (`hiro,rin,hana`) as they join, the bag empty.
`BENCH_RUNS` (1000), `BENCH_SEED` (1), `BENCH_CSV=file` (a row a run),
`BENCH_TRACE=1` (every choice).

`journeys` plays the way to a boss from the start, by the world check's
rounds (`world::way_to`), step by step (`steps`): in each round what's found
or given where there's nobody to fight, then map after map its monsters, and
what's behind them; those of `BENCH_PARTY` join as they do in the game. What a
script has them fight for, the master's sword, they fight for. Monsters come
in groups as the game makes them: touching one, those within `JOIN_DISTANCE`
join (the boss's too); bosses a scene has them fight on the way, as Kagemaru
on the bridge, once. After each fight they put on the best gear and fill
empty weapon slots with scrolls; the boss they meet rested.

Low on HP, the party rests where the game lets it: somewhere to (`heal`, a
bed) on the map or a warp away, like the frog statue; else home, for a night's
sleep and the shops, what they sell by then. They're home before each round
with a fight in it, too. Where they last slept is their save: beaten, they go
on from there, as they were. Three times by the same monsters (`TRIES`),
they're stuck, the journey over (`stuck %`, and by whom).

Three players (`BENCH_PLAYER`, all by default), each a set of strategies
(`Player` in `bench.rs`):

- simple: gear by the number it shows, the weapon with the most attack, the strongest strike of their own at
  the weakest foe, buys gear; a first strike 10 times in a hundred (`sneak`).
- casual: weapons with slots first, for whoever has the most MP, never fights
  twice, buys gear and keeps 3 things healing HP; does doubles and mastered
  spells too, counting all they reach; blows and parries on time 30 times in a
  hundred (`timing`), first strikes 30.
- expert: slotted weapons on the way, the most attack for bosses, everything
  fought twice, the strike and foe that hurt most for the time it takes,
  elements and defense counting, a boss after those beside it, keeps 5 things
  healing HP and 5 MP; in long fights Haste and a Mirror against spells, Sap
  when out of MP (`Tactics`); on time 70, first strikes 60.

They have the cards given, in chests and on the ground, a copy for each place;
casual and expert play for more, 3 and 10 games against each who plays for
keeps once they've met, as the card bench's bot does (below), and visit the
snake from home (`barter`): spare cards and full rows for Scales, but for a
few to call with the Call Scroll, and for those a scroll of each kind nobody
has. Past the cards the player keeps, some go free before a fight, as the game
asks.

They fish, too (`fishing/bot.rs`): once in each water they come to, from its
banks as they can be walked to, 3 and 6 bites at most, as long as there are
worms, none bought. It's the real thing, cast where a shadow is, but seen and
done as late as a person would, about 22 and 14 ticks (`slow`): a bite missed,
or a fish let thrash too long. What's caught is eaten, or a card.
`bites=10,slow=30` in `BENCH_TWEAK` changes it.

At home they cook and garden (`bench/kitchen.rs`). What's made of what is read
from the scripts (`world::Swap`): whatever gives food for items, a dish, or
leaves it for the next day, a garden square sown, the hen's worm; or only
once, the fisher's rod for something to eat. Casual cooks and sows what's in
the bag; expert makes every dish once, buying and growing what's missing, and
tries whatever else there is to eat (`cook=0` to `2`). What grew is there when
they're next home, a night each. Dishes that make one stronger for good are
the leader's; the others are eaten as any food, and by the expert in a long
fight, for the boost.

What they wear (`bench/gear.rs`) casual and expert judge by all it does,
stats, critical hits, what a blow leaves, what's burned in (`worth`), and what
a curse costs; one they put on stays till the frog lifts it for ginseng, and
its Lotus Charm purifies their bad scrolls. They have weapons forged when
there's a card to spare, the best there is of it, refine bad gear and sell
what nobody wears. They catch weak monsters with Card, till it's mastered or
for a card they've none of, and with Card★ redeem cards for better gear or
what they've never had.

Casual and expert steal when it's clearly better (`bench/thief.rs`): when what
a try brings in on the whole, in gold, is twice what the turn costs, the MP
and healing what the monsters do in the time. A scroll of something they can't
do yet, a stat for good or new gear is worth more than its price, a fourth of
the same food less. Expert knows what each monster has, casual what they've
seen with Scan, which they try on new ones; the Thief Scroll goes in a free
slot first, and expert has it ready for a boss with something worth it.

Once someone's learnt Steal, casual and expert rob the people they've met, too
(`thief::rob`, `rob=0` and they don't), when they're home: each once, with
all the tries there are, every time at what brings in the most, by what it's
worth to them (as above; money as it is, a card they've none of as what has
no price) and how likely it is. It costs them leaf affinity as it does the
player.

`BENCH_SAVE_OUT=~/.starcube/save3.bin` writes the first journey's party
and bag at the boss as a save, near it with the flags set by then, to
play the fight (`{player}` in the path is the player's).
`BENCH_TWEAK=laps=2,sneak=0,without=spring-water` changes a strategy for
each player (`Player::tweaked`), to see what one's worth. The cards
monsters drop are kept, and with the Call Scroll spent on the boss; as it
comes after every fight there is, `call=1` gives it and the Cards from the
start (it's Hana's alone, so there's no calling before she joins).
`games=5` changes how many games of cards they play against each.

What takes a spell, Scan★ or the Pan Flute to get to, things, shops and
lessons alike (`world::Takes`, from walking the world without each), waits
until they have it, and then they go round for it (`search`); but for what the
way to the boss takes itself. For Scan★ casual and expert buy Scan from the
snake, and a second scroll to master it with, and scan foes till it is.

Songs they learn from whoever teaches them, once they have the flute
(`Kit::songs`). In a long fight casual and expert have whoever hits weakest
play the one with the best boost, when nobody has any: its notes are pressed
as the player would, and right 70 and 95 times in a hundred (`flute`; 0, and
they never play).

Limit breaks they do once they've learnt them on the way: blows at a boss,
or a foe that takes more than two of theirs, what heals when they need it.
Simple gets 50 of a hundred parts right, casual 75, expert 95 (`deft`). With
`limits=1` everyone knows theirs from the start, whether anything teaches them
yet or not. Gauges last through rests on the way, and empty at home. What a foe
offers, by Left, they take up at once, to see what it is; expert knows, and
leaves what only tells something, and keeps what heals till it's needed.

`just reach` shows what's hard to get to in practice: a table of what
things on the maps take, spells, Scan★, or a code heard from someone, with
how many of a hundred of each player have it in the end (`just reach Bear`:
by then), and where it opens something. Then the same of all gear, and all
there is to eat and drink: how many ever had it, and where it comes from; and
what they steal, how many a journey, from which monsters and people.

`just doubles` weighs the double techniques (`bench/duets.rs`): by parties who
got to Kagemaru and the Yeti, at one to four of the last plain monster met on
the way, each one's harm; then, a turn of both counting as two, that in a
hundred of its two halves done apart, and of the best those two can do.

```
BENCH_MONSTER=Cyclops cargo test -q -p game --release journeys -- --ignored --nocapture
```

`just balance` shows what a change to the data does to the whole way: for
a monster of each stretch (Skull, Bear, Cyclops, Kagemaru, Lizard, Yeti,
Kurogane) and each player, how many of a hundred win, in how many turns,
with what HP left, how often they were beaten before, the spells, gold and cards
they have, how many they call, the limit breaks they do and offers they take
up in that fight, and the fish they caught. The first time it's kept (`target/balance.txt`); after a change to
the data what's different is shown as `was > is`, the rest as it was, the
same seeds playing the same. `just balance keep` compares with now from
then on.

## Card bench

`src/card_bench.rs` (an ignored test, `just cards [runs] [games] [who]`)
plays campaigns of cards against each opponent the world check meets
(`world::card_games`): from the round they're first played, with the
cards the party has by then (given, in chests, on the ground, fished; not
monsters', won by chance), a copy for each place, game after game as a player would: wins
growing the opponent's window, bonus and skill, cards changing hands
both ways, the party's levelling with play, the strongest five picked
each time. A bot plays for the party as an opponent at skill 1 (casual)
or 3 (expert) would. For each, the share of games won in games 1–10,
11–30 and after, the game by which the opponent is grown all the way
(the median, and in how many campaigns), how often the party ends up
with too few cards for a hand, and its cards at the start and the end.
`CARDS_RUNS` (20), `CARDS_GAMES` (60), `CARDS_WHO=snake,bear`,
`BENCH_SEED` (1).
