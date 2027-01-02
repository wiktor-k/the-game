; Items: (item id "Name" "icon" effect "Description" (price n))
;
; - id: name used in scripts, e.g. (give onigiri)
; - Name: up to 11 letters, what fits in the item list.
; - icon: image in Items in the assets (ours, else the pack's). A
;   scroll whose skill has no picture of its own (like Fire's
;   ScrollFire.png) is Object/ScrollWritten.png; ScrollEmpty.png is the
;   Empty Scroll's.
; - effect: (heal hp), (heal full): all of one's HP, (heal-all hp): hp to
;   everyone in the party, (revive hp): a fallen one back up with hp (other
;   healing doesn't reach the fallen), (mp n): n MP to one standing,
;   flee: gets the party away from a battle
;   (not a boss's), a spell at one monster in battle: (fire n), (ice n) or
;   (thunder n) or (rock n), n damage whatever its defense, (blast n): n
;   damage to every monster in battle, whatever its defense and element,
;   key: kept for scripts, not
;   used up, or gear, worn by one party member and raising one of attack,
;   defense or speed: (weapon (attack n)), (armor (defense n)),
;   (accessory (speed n)); an accessory may raise luck too: (accessory (luck n)).
;   Gear may change one more stat, up or down: (armor (defense 4) (speed -1)).
;   A weapon with a SpriteInHand.png next to its icon shows when striking.
;   A weapon may also add a hidden (critical n): n more chances in a hundred
;   of a critical hit, double damage, on top of everyone's 5; and a hidden
;   (kill n): n chances in a hundred that an Attack that lands kills
;   outright ("Death" over it), not one (immune status); else it's a normal hit. Its
;   Attacks may have more to them, just as hidden: (element fire), or ice,
;   thunder or rock, counting at a monster of one; (inflicts poison n), or
;   burn, slow, shock, stun or sleep, left on what they hit, n
;   times in a hundred; (drains n), n in a hundred of the damage back as
;   HP. (anim name): how its Attacks play out, one of anims.lisp's; slash
;   if not. Any gear may
;   add a hidden (counter n): n chances in a hundred of striking back when
;   a monster hits; or (parry n): n MP back for each blow its wearer parries,
;   A pressed as it lands. A weapon may hold scrolls: (slots 1) or (slots 2).
;   With the Runes, runes are laid there too, on a board: (board "#b" "b#"
;   "##") in the weapon, for each slot no scroll is burned into, three or four
;   rows of two places, each # or the letter of a colour (see runes below) that's
;   at home there: a rune that is makes what they say a bit stronger, and its
;   colour doesn't make it reach further. Three rows of plain places unless given.
;   Armor and accessories may have one too, but then it's always given: runes
;   there teach nothing, but do what habits.lisp says while it's worn, if they say
;   when; in a weapon's slots too.
;   (burned scroll …) burns scrolls into its first slots: their dots filled
;   from the start, there while it's worn, never coming out. A dark
;   one curses it: worn, it won't come off until the frog lifts it, it
;   keeps leaf scrolls (those with Care's look, like Life's) out of the
;   other slot, and it gets no AP. One teaching a spell or technique lends
;   it while the weapon's held: cast at its full MP, never learnt from it.
;   An AP x2 or x3 Scroll, (ap-times n), gives the other slot n times
;   the battles' AP.
;   An accessory may have one or two scrolls raising attack, defense or
;   speed (like Wall) burned in, with or without a stat of its own: their
;   gains are its stats, lent while it's worn: (accessory (burned wall-scroll))
;   is DEF +6; with (defense 2) first, DEF +8. Two stats at most. Others
;   help in their own way there, see (passive …). Bad gear
;   has a bad scroll burned in beside a good one: its penalty too while
;   it's worn, the piece never changing. Only chests and monsters give gear
;   with scrolls burned in: no shop sells it, but at a price of its own,
;   (shop (item price)). (accessory (slots 1)) has a
;   slot instead, nothing burned: a bad scroll in it is purified by the
;   wearer's battle AP, all of it, as much as learning what it purifies
;   into takes, its penalty on meanwhile; then the clean scroll goes in
;   the bag. (accessory (bait)) is a fishing rod: its slot holds bait,
;   fished with while it's worn. Any gear may be for one character only:
;   (only hiro), or for the girls or the boys of party.lisp: (only girls).
;   scroll: only goes in a weapon's slot, to learn its skill; (only hana)
;   after it, or girls or boys, only in theirs. For whoever's as much at
;   home in an element, or leaf magic: (only (leaf 30)), gear too.
; - Description: one line under the item list, scrolling if it doesn't fit
;   (about 17 letters fit); the line under it says what the effect does.
; - price: optional; what shops ask for it, and they buy it back for half.
; - (most n): optional, 99 if not, 250 at most: how many the bag holds; the
;   rest is lost.
; - (teaches skill): for a scroll, the skill from skills.lisp it teaches in a
;   weapon's slot. Burned into an accessory, it helps while that's worn: one
;   teaching more of a stat, HP or MP gives as much of it, another what its
;   (passive …) says: (hp n) or (mp n), n% of the wearer's most HP or MP
;   back at each of their turns in battle; (resist fire), or ice, thunder or
;   rock, that element's damage halved; (mirror n), a monster's spell at
;   them bounced back n times in a hundred; (boost haste), or another
;   dish's, as a battle starts; (scan), the monsters' HP bars; (steal),
;   Steal for who hasn't learnt it, a go more at each thing for who has.
;   Without either, it can't be burned into one.
;   (lesson n) too: a monster can be taught its skill, (teach-monsters), for
;   n of them; without, none can.
;   A dark scroll has a curse instead: (curse (blood n)),
;   techniques cost n times their MP, in HP (never the last), and no MP;
;   (curse (recoil n)), one in n of the HP the wearer's blows take comes
;   back at them (never the last). A bad scroll has a penalty instead, and
;   the scroll it purifies into: (bad (leak n)), one in n of the wearer's
;   turns in battle, 1 MP lost; or (bad (speed -n)), attack or defense
;   too, so much less of it; and (purifies scroll), one that teaches. A
;   scroll giving more AP has (ap-times n) instead, only burned in. The Empty
;   Scroll, (empty), goes in a weapon's slot to turn into another there.
;   Shops don't sell or buy items without one, like key items.
; - (forged weapon card gold): for a weapon, what a forge, (forge), makes it
;   from, all used up: another weapon, a card to spare and gold.
; - (finer weapon level): for a weapon, what a forge makes instead of that
;   one, which is (forged …), from a card at this level, 1 to 3, or up.
; - (tint "light" "middle" "dark"): for a weapon, the colours of its metal
;   and its strike, from light to dark, red, green and blue as "ffecaa": one
;   picture, many blades.
; - (kind food): it's eaten, as party.lisp's favorites and whoever asks for
;   something to eat, (pick-item (kind food)), go by. Any other kind works too,
;   (kind fish), and every item is of the kind the word after its icon says:
;   key, scroll, seed, weapon, armor or accessory.
; - (grows item), (yield n): for a seed, what comes of it, and how many, as a
;   script gets them, (get item yield 1).
; - (cooked (item item) …): for a dish, what it's made of, two things, each
;   pair another way: by who cooks it, (cook …) in script/README.md, and from
;   then on by the cookbook.
; - (runes "row" …): for a scroll that teaches nothing, a dark one say, what it's
;   written in, as the Runes and a weapon's board show it: up to four rows of
;   two places, each a rune or .. for none, as skills have them, skills.lisp; one
;   that teaches is written as its skill is.
; - (size from to): for what's caught, how long one is, in cm, by chance: the
;   longer, the bigger its shadow and the harder it fights; the Fishing Log
;   has the longest. Whatever a water's `catches` has needs one.
; - (bait): fishing bait, in a rod's slot; (bait big), only fish of 40 cm
;   and up go for it, from farther.

; The bag shows them in this order, but for key items, which come after all the
; rest.

; Food heals, and brings back the fallen: healing items are always food,
; from Items/Food, never potions or the like.

(item onigiri "Onigiri" "Food/Onigiri.png" (heal 10)
  "A rice ball."
  (kind food) (price 12))

(item apple "Apple" "Food/SeedBig3.png" (heal 6)
  "Crisp and sweet."
  (kind food) (price 5))

(item egg "Egg" "Food/SeedLargeWhite.png" (heal 15)
  "Fresh and warm."
  (kind food) (price 10))

(item golden-egg "Golden Egg" "Food/GoldenEgg.png" (heal 15)
  "A happy hen's rare gift."
  (kind food))

(item cookie "Cookie" "Food/FortuneCookie.png" (heal 20)
  "Its fortune: 'Rest is a weapon too.'"
  (kind food) (price 20))

(item yakitori "Yakitori" "Food/Yakitori.png" (heal 30)
  "Grilled skewers."
  (kind food) (price 30))

(item noodles "Noodles" "Food/Noodle.png" (heal 50)
  "Hot noodle soup."
  (kind food) (price 50))

(item sushi "Sushi" "Food/Sushi.png" (heal 80)
  "Fresh river fish."
  (kind food) (price 90) (boost haste)
  (cooked (onigiri fish) (onigiri shrimp) (onigiri calamari)))

(item honey "Honey" "Food/Honey.png" (heal full)
  "A jar of honey."
  (kind food) (price 120))

(item roast-meat "Roast Meat" "Food/Meat.png" (heal-all 40)
  "Plenty to share."
  (kind food) (price 100))

; A little MP back: sold, and dropped now and then.
(item spring-water "Spring Water" "Potion/WaterPot.png" (mp 10)
  "From a hidden spring. It clears the head."
  (price 60))

(item ginseng "Ginseng" "Food/TeaLeaf.png" (revive 30)
  "Bitter, but it wakes."
  (kind food) (price 150))

; The Burrow's, for monsters (bar-keeper.lisp): as good as the village's,
; to whoever can look at it.

(item mud-cookie "Mud Cookie" "Food/MudCookie.png" (heal 20)
  "Real mud. The good kind."
  (kind food) (price 20))

(item grub-skewer "Grub Skewer" "Food/GrubSkewer.png" (heal 30)
  "Grilled. Mostly."
  (kind food) (price 30))

(item eye-broth "Eye Broth" "Food/EyeBroth.png" (heal 50)
  "It looks back."
  (kind food) (price 50))

(item slime-jelly "Slime Jelly" "Food/SlimeJelly.png" (heal-all 40)
  "Still wobbling. Enough to share, if anyone wants to."
  (kind food) (price 95))

(item bog-water "Bog Water" "Food/BogWater.png" (mp 10)
  "Something in it winks. It clears the head."
  (price 60))

(item old-cheese "Old Cheese" "Food/OldCheese.png" (revive 30)
  "The smell alone gets anyone up."
  (kind food) (price 150))

; Caught fishing (CATCHES in build.rs).

(item shrimp "Shrimp" "Food/Shrimp.png" (heal 12)
  "Tiny, but tasty."
  (kind food) (price 8) (bait big) (size 4 16))

(item fish "Fish" "Food/Fish.png" (heal 25)
  "Still wriggling."
  (kind food) (price 20) (size 15 45))

(item calamari "Calamari" "Food/Calamari.png" (heal 45)
  "Chewy rings."
  (kind food) (price 40) (size 20 60))

(item octopus "Octopus" "Food/Octopus.png" (heal-all 25)
  "Eight arms: enough to share."
  (kind food) (price 60) (size 30 95))

; A rare one for each water, nowhere else.

(item trout "Trout" "Food/Trout.png" (heal 60)
  "Pink all along, and it knows it."
  (kind food) (price 90) (size 30 80))

(item carp "Carp" "Food/Carp.png" (heal 60)
  "It has seen every worm there is."
  (kind food) (price 90) (size 40 100))

(item flounder "Flounder" "Food/Flounder.png" (heal 60)
  "Both eyes on you."
  (kind food) (price 90) (size 25 70))

(item sea-bream "Sea Bream" "Food/SeaBream.png" (heal 80)
  "For days worth a feast."
  (kind food) (price 120) (size 30 100))

(item lantern-eel "Lantern Eel" "Food/LanternEel.png" (heal 80)
  "It brings its own light."
  (kind food) (price 150) (size 60 160))

(item swordfish "Swordfish" "Food/Swordfish.png" (heal-all 60)
  "It swung first."
  (kind food) (price 200) (size 110 240))

(item flying-fish "Flying Fish" "Food/FlyingFish.png" (heal 80)
  "It was on its way somewhere."
  (kind food) (price 150) (size 20 50))

; Shiohama's, to cook with: little to eat on their own.

(item kelp "Kelp" "Food/Kelp.png" (heal 6)
  "Salty, and it squeaks."
  (kind food) (price 10))

(item wasabi "Wasabi" "Food/Wasabi.png" (heal 1)
  "Clears the nose. And the room."
  (kind food) (price 25))

(item curry-spice "Curry Spice" "Food/CurrySpice.png" (heal 1)
  "A pouch of yellow warmth."
  (kind food) (price 30))

; The garden: what (grows …) of a seed is ripe the next morning. Used from the
; menu, an item with (on interact …) does what it says, as an NPC's script
; does: script/README.md.

(item turnip-seeds "Turnip Seed" "Food/Seed2.png" seed
  "Turnips by tomorrow."
  (price 10) (grows turnip) (yield 2))

(item carrot-seeds "Carrot Seed" "Food/Seed1.png" seed
  "Carrots by tomorrow."
  (price 10) (grows carrot) (yield 2))

(item cabbage-seeds "Cabbageseed" "Food/Seed3.png" seed
  "Cabbages by tomorrow."
  (price 10) (grows cabbage) (yield 2))

(item turnip "Turnip" "Food/SeedBig2.png" (heal 8)
  "Crisp and white."
  (kind food) (price 6))

(item carrot "Carrot" "Food/SeedBig1.png" (heal 8)
  "Sweet and crunchy."
  (kind food) (price 6))

(item cabbage "Cabbage" "Food/Cabbage.png" (heal 10)
  "Leafy and round."
  (kind food) (price 8))

(item gold-turnip "Gold Turnip" "Food/GoldTurnip.png"
  (on interact
    (ask "Open it?"
      ("Yes"
        (take gold-turnip)
        (one-of
          (weight 45 (give honey))
          (weight 12 (give fire-scroll))
          (weight 11 (give ice-scroll))
          (weight 11 (give thunder-scroll))
          (weight 11 (give rock-scroll))
          (weight 10 (if (has card-case) (give gold-turnip-card) (give honey)))))
      ("No")))
  "Something rattles inside."
  (price 200))

; What Mom cooks.

(item tamago-sushi "Tamago" "Food/Sushi2.png" (heal 50)
  "Sweet egg on rice."
  (kind food) (price 30) (boost focus)
  (cooked (onigiri egg)))

(item mochi "Mochi" "Food/Nut.png" (revive 60)
  "Soft and sweet. Puts anyone back on their feet."
  (kind food) (price 60)
  (cooked (onigiri honey)))

(item takoyaki "Takoyaki" "Food/Nut2.png" (heal-all 50)
  "Octopus balls, enough to share."
  (kind food) (price 70) (boost power)
  (cooked (egg octopus)))

(item okonomiyaki "Okonomiyaki" "Food/Okonomiyaki.png" (heal-all 40)
  "Cabbage pancake, for everyone."
  (kind food) (price 50) (boost guard)
  (cooked (egg cabbage)))

(item veggie-stew "Veggie Stew" "Food/Stew.png" (heal 100)
  "Hearty and warm."
  (kind food) (price 40) (boost regen)
  (cooked (turnip carrot)))

(item raw-meat "Raw Meat" "Food/Beaf.png" (heal 5)
  "Better cooked. Mom would know how."
  (kind food) (price 30))

(item meat-stew "Meat Stew" "Food/MeatStew.png" (heal 120)
  "Thick, with big chunks of meat."
  (kind food) (price 60) (boost power)
  (cooked (raw-meat carrot)))

; With Shiohama's spices.
(item sashimi "Sashimi" "Food/Sashimi.png" (heal 110)
  "Thin slices, and a sting."
  (kind food) (price 80) (boost focus)
  (cooked (fish wasabi)))

(item sea-curry "Sea Curry" "Food/SeaCurry.png" (heal-all 70)
  "Rings in gold, enough to share."
  (kind food) (price 110) (boost power)
  (cooked (calamari curry-spice)))

(item kelp-roll "Kelp Roll" "Food/KelpRoll.png" (heal 60)
  "Rice in a green coat."
  (kind food) (price 40) (boost guard)
  (cooked (onigiri kelp)))

(item hot-pot "Hot Pot" "Food/HotPot.png" (heal-all 90)
  "Everyone leans in."
  (kind food) (price 130) (boost regen)
  (cooked (octopus kelp)))

; Ban's noodles (ban.lisp).
(item kelp-soba "Kelp Soba" "Food/KelpSoba.png" (mp 30)
  "Cold and dark, like a clear night. It clears the head."
  (kind food) (price 70)
  (cooked (noodles kelp)))

(item curry-udon "Curry Udon" "Food/CurryUdon.png" (heal-all 60)
  "Thick noodles, enough to share. Nobody sits still after it."
  (kind food) (price 120) (boost haste)
  (cooked (noodles curry-spice)))

(item ramen "Ramen" "Food/Ramen.png" (heal full)
  "Everything in one bowl."
  (kind food) (price 110) (boost guard)
  (cooked (noodles raw-meat)))

; Golden dishes: what they raise stays, eaten in battle or out.
(item gold-stew "Gold Stew" "Food/GoldStew.png" (grow max-hp 10)
  "Shines in the bowl."
  (kind food) (cooked (gold-turnip carrot)))

(item gold-sushi "Gold Sushi" "Food/GoldSushi.png" (grow attack 1)
  "Glitters like a fish's scales."
  (kind food) (cooked (gold-turnip fish)))

(item gold-mochi "Gold Mochi" "Food/GoldMochi.png" (grow defense 1)
  "Heavy, sweet and golden."
  (kind food) (cooked (gold-turnip honey)))

(item gold-tamago "Gold Tamago" "Food/GoldTamago.png" (grow speed 1)
  "Golden egg on rice, light as a feather."
  (kind food) (cooked (golden-egg onigiri)))

(item gold-ramen "Gold Ramen" "Food/GoldRamen.png" (grow max-mp 5)
  "Golden broth. The mind goes quiet, and stays so."
  (kind food) (cooked (noodles gold-turnip)))

; Scrolls cast a spell in battle; monsters drop them now and then. In a
; weapon's slot, they teach their skill instead (skills.lisp). A quarter
; stronger than the spell's base: more than it's cast with no affinity,
; less than at home in its element.

(item fire-scroll "Fire Scroll" "Object/ScrollFire.png" (fire 50)
  "Warm to the touch."
  (price 40) (teaches fire) (lesson 8) (passive (resist fire)))

(item ice-scroll "Ice Scroll" "Object/ScrollIce.png" (ice 60)
  "Frost on the edges."
  (price 60) (teaches ice) (lesson 8) (passive (resist ice)))

(item thunder-scroll "Bolt Scroll" "Object/ScrollThunder.png" (thunder 75)
  "It crackles."
  (price 80) (teaches bolt) (lesson 8) (passive (resist thunder)))

(item rock-scroll "Rock Scroll" "Object/ScrollRock.png" (rock 55)
  "Heavy as a stone."
  (price 70) (teaches rock) (lesson 8) (passive (resist rock)))

; Its id stays heal-scroll, for saves.
(item heal-scroll "Care Scroll" "Object/ScrollPlant.png" (heal 40)
  "Smells of fresh herbs."
  (price 50) (teaches heal) (lesson 10) (passive (hp 10)))

; Scrolls that only teach, in a weapon's slot: more of a stat for good, as
; often as one is learnt. Never sold; monsters drop them.

(item fury-scroll "Fury Scroll" "Object/ScrollFire.png" scroll
  "Hot, and it makes the grip tighten."
  (teaches fury))

(item wall-scroll "Wall Scroll" "Object/ScrollRock.png" scroll
  "Sturdy as a castle wall."
  (teaches wall))

(item dash-scroll "Dash Scroll" "Object/ScrollThunder.png" scroll
  "Quick as a lightning flash."
  (teaches dash))

(item mind-scroll "Mind Scroll" "Object/ScrollIce.png" scroll
  "Cool and clear as a winter morning."
  (teaches mind))

(item life-scroll "Life Scroll" "Object/ScrollPlant.png" scroll
  "Green, and somehow warm."
  (teaches life))

; Techniques' scrolls are plain: no element. The master's quick draw, for
; Rin; the rest found behind a puzzle, sold dear, or dropped rarely.
(item draw-scroll "Draw Scroll" "Object/ScrollWritten.png" scroll
  "The master's own brushwork."
  (teaches quick-draw) (lesson 4))

; His other one, for Rin alone, once they're back from the shrine.
(item still-scroll "Still Scroll" "Object/ScrollWritten.png" scroll
  "One dot, in the middle of an empty page."
  (teaches still-blade) (only rin))

(item cut-scroll "Cut Scroll" "Object/ScrollWritten.png" scroll
  "One long stroke across the paper."
  (teaches passing-cut) (lesson 4))

(item thief-scroll "Thief Scroll" "Object/ScrollWritten.png" scroll
  "Light fingers, in ink."
  (teaches steal) (lesson 4) (passive (steal)))

(item card-scroll "Card Scroll" "Object/ScrollWritten.png" scroll
  "A blank card, pressed flat."
  (teaches card))

; The shrine's own, for Hana alone: Sumire gives it (sumire.lisp).
(item call-scroll "Call Scroll" "Object/ScrollPlant.png" scroll
  "Pressed leaves, hundreds of them, and a name on each."
  (teaches call) (only (leaf 30)))

(item mirror-scroll "Glass Scroll" "Object/ScrollIce.png" scroll
  "It shows your face back."
  (teaches mirror) (lesson 4) (passive (mirror 25)))

(item sap-scroll "Sap Scroll" "Object/ScrollIce.png" scroll
  "Thirsty paper, cold to the touch."
  (teaches sap) (lesson 4) (passive (mp 10)))

(item haste-scroll "Haste Scroll" "Object/ScrollThunder.png" scroll
  "The ink looks still wet."
  (teaches haste) (lesson 4) (passive (boost haste)))

; Dark scrolls: burned into cursed gear, teaching nothing, never coming out.
(item blood-scroll "Blood Scroll" "Object/ScrollDark.png" scroll
  "Written in something red."
  (curse (blood 2))
  (runes ".. rx" ".. rt" "rx rw" "rd ro"))

(item bane-scroll "Bane Scroll" "Object/ScrollDark.png" scroll
  "The letters have thorns."
  (curse (recoil 8))
  (runes "rt ro" "rw .." "rx .." "rd ro"))

; Two that ask for less.
(item nick-scroll "Nick Scroll" "Object/ScrollDark.png" scroll
  "Every line ends in a scratch."
  (curse (recoil 16))
  (runes "rt .." "rw rp" "rx rx" "rd ro"))

(item vein-scroll "Vein Scroll" "Object/ScrollDark.png" scroll
  "The ink runs, slowly, one way."
  (curse (blood 1))
  (runes "rx rd" "rt ro" "rw rt"))

; Bad scrolls: burned into bad gear beside a good one, a penalty while
; it's worn.
(item leak-scroll "Leak Scroll" "Object/ScrollIce.png" scroll
  "Damp, and it drips."
  (bad (leak 3)) (purifies sap-scroll)
  (runes "bx bd" "bw bo" "bt bo"))

(item sloth-scroll "Sloth Scroll" "Object/ScrollWritten.png" scroll
  "Heavy as a wet blanket."
  (bad (speed -3)) (purifies haste-scroll)
  (runes "yt yw" "yx yd" "yw yo"))

(item skip-scroll "Skip Scroll" "Object/ScrollWritten.png" scroll
  "Ripples drawn in a row."
  (teaches stone-skip) (lesson 4))

(item trip-scroll "Trip Scroll" "Object/ScrollWritten.png" scroll
  "A foot, drawn a little too far out."
  (teaches trip) (lesson 4))

(item wheel-scroll "Wheel Scroll" "Object/ScrollWritten.png" scroll
  "A circle drawn in one turn of the brush."
  (teaches pinwheel) (lesson 4))

(item scan-scroll "Scan Scroll" "Object/ScrollWritten.png" scroll
  "Eyes in the margins."
  (teaches scan) (lesson 4) (passive (scan)))

(item petal-scroll "Petal Scroll" "Object/ScrollWritten.png" scroll
  "Pressed petals between the lines."
  (teaches falling-petals) (lesson 4))

; A weapon's own, only ever burned in: what it does while it's held.
(item tend-scroll "Tend Scroll" "Object/ScrollPlant.png" scroll
  "Small leaves, a great many."
  (teaches tend))
(item spear-scroll "Spear Scroll" "Object/ScrollWritten.png" scroll
  "One long line, with no stop."
  (teaches skewer))
(item blaze-scroll "Blaze Scroll" "Object/ScrollFire.png" scroll
  "Scorched along one edge, end to end."
  (teaches blaze))
(item arms-scroll "Arms Scroll" "Object/ScrollWritten.png" scroll
  "Eight hands wrote it, at once."
  (teaches eight-arms))
(item coil-scroll "Coil Scroll" "Object/ScrollWritten.png" scroll
  "Rolled up tight. It won't lie flat."
  (teaches coil))
(item feast-scroll "Feast Scroll" "Object/ScrollIce.png" scroll
  "Somebody bit off the corner."
  (teaches feast))
(item laugh-scroll "Laugh Scroll" "Object/ScrollWritten.png" scroll
  "One word, over and over."
  (teaches last-laugh))
(item blade-scroll "Blade Scroll" "Object/ScrollWritten.png" scroll
  "Hammered, not written."
  (teaches high-blade))

; Burned into a weapon: its other slot gets twice or three times the
; battles' AP.
(item double-scroll "AP x2 Scroll" "Object/ScrollWritten.png" scroll
  "Two hands copied it."
  (ap-times 2)
  (runes "yw yd" "yt .." "yx yd"))

(item triple-scroll "AP x3 Scroll" "Object/ScrollWritten.png" scroll
  "Three hands copied it."
  (ap-times 3)
  (runes "yo yw" "yx yt" "yp yx" ".. yd"))

; In a weapon's slot: a monster's spell or technique hitting who holds it turns
; it into the scroll of that, right there, if its runes fit on the slot's board.
(item empty-scroll "Empty Scroll" "Object/ScrollEmpty.png" scroll
  "Waiting for words."
  (empty))

; Smoke bombs are the way out of a battle.

(item smoke-bomb "Smoke Bomb" "Projectile/Bomb.png" flee
  "Vanish in a puff."
  (price 15))

; The snake's prize for a full set of cards, once.
(item star-qube "Star Qube" "Object/StarQube.png" (blast 999)
  "Starlight in a box. Once.")

(item ore "Ore" "Resource/Ore.png" key
  "Rock with a glint of metal in it.")

(item small-key "Small Key" "Treasure/SilverKey.png" key
  "Opens one door.")

(item gold-cup "Gold Cup" "Treasure/GoldCup.png" key
  "Proof of a hero.")

(item silver-cup "Silver Cup" "Treasure/SilverCup.png" key
  "It smells of home.")

(item soup-pot "Soup Pot" "Object/Pot.png" key
  "From Hinoki, for the lotus shrine.")

(item scale "Scales" "Treasure/Scale.png" key
  "The snake's money, a card's strength each."
  (most 250))

(item club-card "Club Card" "Object/ClubCard.png" key
  "Member of the Low Tide. It's damp.")

(item permit "Permit" "Other/Letter.png" key
  "The elder's seal: into the mine.")

(item ship-papers "Ship Papers" "Object/Paper.png" key
  "The Hayate's, for Mizuki. Stamped twice, to be sure.")

(item fishing-rod "Fishing Rod" "WeaponCharacter/Fishing Rod/Sprite.png"
  (accessory (bait) (only hiro))
  "The fisher's. Face the water and hold A.")

(item fishing-log "Fishing Log" "Object/Book.png" key
  "What you've caught, and where.")

(item cookbook "Cookbook" "Object/Cookbook.png" key
  "What you've cooked, and what goes in it.")

; Runes in one piece, in a line or bent: each is an item by its runes, rune-rt-rw-bx,
; those beside each other in one, rune-yw-yxyd-yt, and _ where there's none before
; one; it's called as it sounds, and lies on a board as one, turned any way. It counts as one rune
; for the AP it takes to learn what's laid; and if all on it says something, that's
; stronger, for less MP.
(joined ro rx rp)
(joined ro rd)
(joined bt bw bx)
(joined bo bd)
(joined bd bp)
(joined gt gx gw)
(joined go gp)
(joined yx yt yw)
(joined yo yd)
(joined yt yd)
; Of two colours.
(joined rt rw bx)
(joined gt gx yw)
(joined ro gd)
(joined bp yt)
(joined rd yx)
(joined bo gp)
; Bent ones, a row each from the corner on, as on a board. The Tengu's own weight, and
; an edge of fire, all there; the rest only begin something.
(joined "yw .." "yx yd" "yt ..")
(joined "rp rt" ".. rw" ".. rx")
(joined "bx bd" "bw ..")
(joined "gp go" ".. gx")

; In a weapon's slot where runes are laid: never given. Its name's what they
; say, once they do.
(item own-scroll "Loose Runes" "Object/ScrollWritten.png" key
  "Runes of your own, saying nothing yet.")

(item pan-flute "Pan Flute" "Object/PanFlute.png" key
  "Seven reeds, a note on each button. Use it to play.")

(item worms "Worms" "Food/Worms.png" (heal 1)
  "Fishing bait, one a bite. Edible, just about."
  (kind food) (price 8) (bait))

(item ninjaku "Ninjaku" "WeaponCharacter/Ninjaku/Sprite.png" (weapon (attack 3) (critical 8) (anim jab))
  "A ninja's blade."
  (price 80))

(item katana "Katana" "WeaponCharacter/Katana/Sprite.png" (weapon (attack 4) (critical 15) (anim cut))
  "A samurai sword."
  (price 120))

(item big-sword "Big Sword" "WeaponCharacter/BigSword/Sprite.png" (weapon (attack 8) (anim heavy-cut))
  "Heavy, hits hard."
  (price 400))

(item dojo-blade "Dojo Blade" "WeaponCharacter/Sword2/Sprite.png" (weapon (attack 6) (critical 12) (slots 1) (board "#b" "##" "b#"))
  "The master's own sword.")

(item sword "Sword" "WeaponCharacter/Sword/Sprite.png" (weapon (attack 5) (critical 10) (slots 1) (board "r#" "##" "#r"))
  "Plain and sturdy, with room for a scroll."
  (price 160))

; Tetsu's own, for who brought him back (grod/tetsu.lisp).
(item tetsu-blade "Tetsu Blade" "WeaponCharacter/Katana/Sprite.png" (weapon (attack 7) (critical 12) (slots 1) (board "y#" "##" "#y") (anim cut))
  "Plain, and dead straight. He signed it, small."
  (tint "e6f0f5" "96afc3" "55697d"))

(item harpoon "Harpoon" "WeaponCharacter/Fork/Sprite.png" (weapon (attack 7) (critical 14) (slots 2) (burned spear-scroll) (board "y#" "##" "#y") (anim thrust))
  "Barbed, and still sharp."
  (price 380))

(item bo-staff "Bo Staff" "WeaponCharacter/Stick/Staff.png" (weapon (attack 2) (slots 2))
  "A light staff with room for two scrolls."
  (price 60))

; Mom's, the first time the Hero leaves home: no shop takes it.
(item amulet "Amulet" "Gear/Charm.png" (accessory (defense 1))
  "A family heirloom. It wards off status effects.")

; A scholar's: what's in its other slot is learnt twice as fast.
(item study-tome "Study Tome" "WeaponCharacter/Book/Sprite.png"
  (weapon (attack 1) (slots 2) (burned double-scroll))
  "Margins full of notes.")

; Hana's, from the lotus shrine.
(item prayer-wand "Prayer Wand" "WeaponCharacter/MagicWand/Sprite.png"
  (weapon (attack 3) (slots 2) (burned heal-scroll)
          (board "g#" "##" "#g"))
  "A shrine maiden's wand.")

; Left at the shrine, in its ruins.
(item lotus-wand "Lotus Wand" "WeaponCharacter/MagicWand/Sprite.png"
  (weapon (attack 9) (slots 2) (burned tend-scroll)
          (board "#g" "g#" "#g" "##")
          (only hana))
  "Cut from the pond's oldest root.")

(item shrine-robe "Shrine Robe" "Equipment/Cloth/KimonoWhite.png" (armor (defense 9) (speed 1) (only hana))
  "White, for the bells at evening.")

(item evening-bell "Evening Bell" "Gear/Bell.png" (accessory (defense 2) (burned mind-scroll) (only hana))
  "Small enough for a sleeve, loud enough for a valley.")

; Cursed: once worn, they won't come off until the frog lifts the curse.
(item night-fang "Night Fang" "WeaponCharacter/NightFang/Sprite.png"
  (weapon (attack 12) (critical 10) (slots 2) (burned blood-scroll)
          (board "r#" "#r" "r#" "##")
          (anim cut))
  "A black blade. It thirsts.")

(item thorn-blade "Thorn Blade" "WeaponCharacter/Rapier/Sprite.png"
  (weapon (attack 10) (slots 2) (burned bane-scroll)
          (board "r#" "#r" "r#" "##")
          (anim thrust))
  "Thorns on the grip, too.")

; Cursed as well, but one could live with these.
(item wasp-sai "Wasp Sai" "WeaponCharacter/Sai/Sprite.png"
  (weapon (attack 8) (critical 18) (slots 2) (burned nick-scroll)
          (board "r#" "#r" "r#" "##")
          (anim jab))
  "It stings. Them, mostly.")

(item leech-lance "Leech Lance" "WeaponCharacter/Lance2/Sprite.png"
  (weapon (attack 9) (slots 2) (burned vein-scroll)
          (board "r#" "#r" "r#" "##")
          (anim thrust))
  "It won't touch ink. It's thirsty for something else.")

; Forged by Yaki in Shiohama (yaki.lisp): what slept in the card is in the
; blade; from a card that's played a lot, a finer one, with a name of its
; own, as in Chrono Trigger and Final Fantasy.
(item flam-katana "Flam Katana" "WeaponCharacter/Katana/Sprite.png"
  (weapon (attack 7) (critical 15) (element fire) (anim cut))
  "Warm to the touch. It never quite goes out."
  (forged katana flam-card 300)
  (tint "ffecaa" "f68c42" "c44236"))
(item cinderbrand "Cinderbrand" "WeaponCharacter/Katana/Sprite.png"
  (weapon (attack 10) (critical 15) (slots 1) (burned blaze-scroll) (element fire) (inflicts burn 20) (anim cut))
  "It burned through its first scabbard."
  (finer flam-katana 2)
  (tint "ffffe6" "ffbe32" "eb5a28"))

(item ink-harpoon "Ink Harpoon" "WeaponCharacter/Fork/Sprite.png"
  (weapon (attack 9) (critical 14) (slots 2) (burned spear-scroll)
          (board "#b" "##" "b#")
          (inflicts slow 25) (anim thrust))
  "It drips. What it sticks drags its feet."
  (forged harpoon octopus-card 400)
  (tint "c8b4f0" "8264be" "503c82"))
(item kraken-spear "Kraken Spear" "WeaponCharacter/Fork/Sprite.png"
  (weapon (attack 11) (critical 14) (slots 2) (burned arms-scroll)
          (board "#b" "b#" "#b" "##")
          (inflicts slow 40) (anim thrust))
  "Eight barbs now. They wriggle."
  (finer ink-harpoon 2)
  (tint "e6c8ff" "a546dc" "461478"))

(item snake-sword "Snake Sword" "WeaponCharacter/Sword/Sprite.png"
  (weapon (attack 7) (critical 10) (slots 1)
          (board "#g" "##" "g#")
          (inflicts poison 30))
  "The scabbard hisses."
  (forged sword snake-card 300)
  (tint "b4e664" "92d65c" "4c8e4e"))
(item basilisk "Basilisk" "WeaponCharacter/Sword/Sprite.png"
  (weapon (attack 10) (critical 10) (slots 2) (burned coil-scroll)
          (board "g#" "#g" "g#" "##")
          (inflicts poison 50))
  "It strikes before it's drawn."
  (finer snake-sword 2)
  (tint "78ff50" "50dc3c" "1e8c32"))

(item bat-ninjaku "Bat Ninjaku" "WeaponCharacter/Ninjaku/Sprite.png"
  (weapon (attack 6) (critical 8) (drains 25) (anim jab))
  "What it takes, it shares."
  (forged ninjaku bat-card 250)
  (tint "f0a0aa" "c85064" "82283c"))
(item bloodwing "Bloodwing" "WeaponCharacter/Ninjaku/Sprite.png"
  (weapon (attack 9) (critical 8) (slots 1) (burned feast-scroll) (drains 40) (anim jab))
  "Folded, it sleeps. Open, it drinks."
  (finer bat-ninjaku 2)
  (tint "ff7d8c" "dc283c" "780a1e"))

(item skull-blade "Skull Blade" "WeaponCharacter/BigSword/Sprite.png"
  (weapon (attack 10) (kill 6) (anim heavy-cut))
  "It grins. The rest of it is teeth."
  (forged big-sword skull-card 500)
  (tint "f5f0d2" "b4aa8c" "6e6450"))
(item skullreaver "Skullreaver" "WeaponCharacter/BigSword/Sprite.png"
  (weapon (attack 13) (slots 1) (burned laugh-scroll) (kill 10) (anim heavy-cut))
  "It used to grin. Now it laughs."
  (finer skull-blade 2)
  (tint "ffffff" "d2dcb4" "96825a"))

(item chain-mail "Chain Mail" "Gear/Armor.png" (armor (defense 4) (speed -1))
  "Iron-ring armor."
  (price 250))

; Tetsu's, in Grod, out of the one above (grod/tetsu-talk.lisp).
(item rune-mail "Rune Mail" "Gear/Armor.png" (armor (defense 7) (speed -1) (board "y#" "#y" "y#" "##"))
  "Iron rings, with room cut for runes.")

; Ayame's, in Shiohama (ayame.lisp).
(item rain-poncho "Rain Poncho" "Equipment/Cloth/PonchoBlue.png" (armor (defense 6) (board "#b" "##" "b#"))
  "Waxed. Rain runs right off it."
  (price 400))

(item sea-kimono "Sea Kimono" "Equipment/Cloth/KimonoBlue.png" (armor (defense 7) (speed 2) (only girls))
  "Light as spray."
  (price 700))

(item sailor-coat "Sailor Coat" "Equipment/Cloth/Tunic.png" (armor (defense 8) (attack 2) (only boys))
  "Sleeves made for hauling ropes."
  (price 700))

(item guard-ring "Guard Ring" "Gear/Ring.png" (accessory (burned wall-scroll))
  "Wards off blows."
  (price 150))

; The frog's, for the first curse it lifts: a bad scroll in its slot is
; purified by battles' AP, all of it, into a scroll that teaches.
(item lotus-charm "Lotus Charm" "Gear/Lotus.png" (accessory (slots 1))
  "A lotus, white as snow.")

; Bad gear: something good, something bad, both for good.
(item brawl-band "Brawl Band" "Gear/Ring.png" (accessory (burned fury-scroll leak-scroll))
  "Hits hard, and drips."
  (price 120))

(item iron-anklet "Iron Anklet" "Gear/Boot.png" (accessory (burned wall-scroll sloth-scroll))
  "Sturdy, and so heavy."
  (price 120))

; Tetsu's, out of the one above.
(item rune-anklet "Rune Anklet" "Gear/Boot.png" (accessory (defense 2) (board "r#" "##" "#r"))
  "Sturdy, and light, with room cut for runes.")

(item sprout-band "Sprout Band" "Gear/Ring.png" (accessory (burned heal-scroll))
  "Wounds close as you fight."
  (price 150))

(item dew-ring "Dew Ring" "Gear/Ring.png" (accessory (burned sap-scroll))
  "The mind clears as you fight."
  (price 150))

; Shiohama's, for favours done and things found: scrolls that teach
; elsewhere, helping whoever wears them.
(item spyglass "Spyglass" "Gear/Spyglass.png" (accessory (burned scan-scroll))
  "Brings the far side near."
  (price 150))

(item glass-charm "Glass Charm" "Gear/CharmGlass.png" (accessory (burned mirror-scroll))
  "You can see yourself in it, waving back."
  (price 200))

(item gull-plume "Gull Plume" "Resource/feather.png" (accessory (burned haste-scroll))
  "First to the fish, every time."
  (price 200))

;   Where the hermit sat.
(item red-plume "Red Plume" "Resource/FeatherRed.png" (accessory (speed 2) (luck 5))
  "Somebody's proud of it."
  (price 300))

(item coral-ring "Coral Ring" "Gear/RingCoral.png" (accessory (burned ice-scroll life-scroll))
  "Grew in cold water, and minds it no more."
  (price 200))

(item storm-ring "Storm Ring" "Gear/RingStorm.png" (accessory (burned thunder-scroll dash-scroll))
  "It hums before the rain."
  (price 200))

(item ember-ring "Ember Ring" "Gear/RingEmber.png" (accessory (burned fire-scroll fury-scroll))
  "Warm, even in the sea."
  (price 200))

(item pearl-ring "Pearl Ring" "Gear/RingPearl.png" (accessory (burned mind-scroll sap-scroll))
  "Out of a bucket of fish."
  (price 200))

; Kurogane's own, as he falls.
(item iron-glaive "Iron Glaive" "WeaponCharacter/Lance/Sprite.png"
  (weapon (attack 12) (critical 12) (slots 2) (burned blade-scroll)
          (board "y#" "#r" "y#" "##")
          (anim heavy-cut))
  "Black iron, still warm.")

; The smith's, in Kurogane: a blow met in time, as it lands, is parried.
(item sword-guard "Sword Guard" "Gear/SwordGuard.png" (accessory (defense 1) (parry 3) (board "#y" "##" "y#"))
  "A blow met in time clears the mind."
  (price 300))

; Racoon's, hidden at the auction: Steal for whoever wears them.
(item thief-gloves "Thief Gloves" "Equipment/Hand/GlovesLeather.png" (accessory (burned thief-scroll))
  "Soft leather. They fit every pocket."
  (price 300))

(item swift-boots "Swift Boots" "Gear/Boot.png" (accessory (speed 3) (defense -1))
  "Light and quick."
  (price 200))

(item cyclops-eye "Cyclops Eye" "Resource/GemRed.png" (accessory (defense 2) (counter 25))
  "Now and then it strikes back.")

(item Master-Obliterator "Obliterator" "Projectile/Dynamite.png" (weapon (attack 9) (critical 8))
  "Swung, not thrown. Please."
  (price 80))

; Last, so it's at the bottom of the bag, as what's unknown is: gear and
; scrolls given with (give-unknown …), which the build makes items of their
; own.
(item question-seed "Seed" "Food/QuestionSeed.png" seed
  "What will it grow?"
  (grows gold-turnip))

; For trying things out: back to any stone frog the party's talked to.
(item frog-medal "Frog Medal" "Treasure/FrogMedal.png" (on interact (travel))
  "Ribbit, and you're there."
  (most 1))

(item stone-frog "Stone Frog" "Treasure/StoneFrog.png" key
  "From the shrine's pond. It has never seen the sea."
  (most 1))

(item room-key "Ship key" "Treasure/SilverKey.png" key
  "opens door in the ship.")

; These stay last: at the bottom of the bag they're easy to get to, up from the
; top.
(item runes "Runes" "Object/Runes.png" key
  "Scrolls and skills, rune by rune.")

(item card-case "Cards" "Object/Cards.png" key
  "All your cards. Use it to look through them.")
