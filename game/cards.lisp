; Cards for the card game, in rows of five, as the Cards show them; the
; last may have fewer.
;
; (row id (scales n) (card …) …)
; - id: name used in scripts, as {row} in (each-row …).
; - scales: what the snake in the Burrow gives for all of it, once: its
;   cards' strength twice.
;
; (card id "Name" "Sprite" (strength n) (arrows dir ...) "About it.")
; - id: name used in scripts, e.g. (give (slime-card 2)), (drop slime-card 5)
;   in a monster's (on dead ...), or a chest's chest property. Without the
;   Cards (the card-case item) none come in: chests with a card stay shut until then.
; - Name: shown in the game, at most 11 letters.
; - Sprite: a folder in Actor/Character or Actor/Monster; or an item's id,
;   for its icon; or any picture in the asset pack, by its path in it
;   ("Actor/Animal/Cat/SpriteSheet.png", or in Items "Resource/Rock.png").
;   The card shows its first 16×16 frame.
; - strength: 1 to 15, who wins when two cards point at each other; shown
;   in hex, 10 to 15 as A to F.
; - arrows: which ways it points, of n ne e se s sw w nw. An arrow flips the
;   card it points at, unless that card points back: then they fight.
;   (strength 0) and (arrows) with none: a blocker, like a rock where it's
;   put: no one's, never flipped; only a perfect game takes it.
; - About it: a line shown in the Cards.
; - (becomes item item): the two items Card★ redeems it for, the same twice
;   or two; every card has them.
; - (calls monster …): optional, who comes when it's called (skills.lisp's
;   call): one of monsters.lisp's, in the caster's place till the battle's
;   over, it falls or it's sent home, stronger by the card's strength,
;   quicker by its arrows, the card used up. It takes two of a kind; one
;   that's unique is for Call★, not used up but at rest till a night's
;   sleep. It strikes as its kind does, what that inflicts too, in the
;   element it absorbs if any, and knows the skills its kind's script uses
;   and those it (knows …). Any more, two at most, come along in the others'
;   places, half as much stronger, and go when it does.
; - (does skill-or-item …): instead of (calls …), what it does when it's
;   called, once, one of these at random, and nobody comes: a spell,
;   healing or a boost of skills.lisp's, mastered ones too (fire*), or
;   (skill n), n in a hundred as strong; or an item, a dish for everyone or
;   a bomb. Whatever it is, it's for everyone, all the foes or all the
;   party, the more the more they're at home in leaf magic.
; - unique: optional, one of a kind. Once the player has one, opponents
;   don't play it, so there's never two; unless they won it from the
;   player, to be won back, or the game's friendly, and no card at stake.

; Weak: what Ben's wife starts you with, and what slimes and bats leave.
(row small (scales 14)
  (card mouse-card "Mouse" "Mouse" (strength 1) (arrows e s)
    "Small, and quick to run."
    (becomes apple apple) (calls mouse))
  (card slime-card "Slime" "Slime" (strength 1) (arrows n e)
    "Sticky, but harmless."
    (becomes onigiri apple) (calls slime))
  (card larva-card "Larva" "Larva" (strength 1) (arrows s w)
    "It wriggles."
    (becomes worms worms) (calls larva))
  (card mushroom-card "Mushroom" "Mushroom" (strength 2) (arrows n s)
    "Don't eat it."
    (becomes ginseng onigiri) (calls mushroom))
  (card bat-card "Bat" "BlueBat" (strength 2) (arrows ne nw)
    "Flaps about in the dark, high over falling rocks."
    (becomes smoke-bomb apple) (calls bat)))

; Middling: of the mine and the woods.
(row dark (scales 30)
  (card spider-card "Spider" "SpiderRed" (strength 2) (arrows se sw nw)
    "Eight legs, all of them quick."
    (becomes yakitori smoke-bomb) (calls spider))
  (card snake-card "Snake" "Snake" (strength 3) (arrows n e sw)
    "Hisses at everyone."
    (becomes egg egg) (calls snake))
  (card owl-card "Owl" "Owl" (strength 3) (arrows ne se sw nw)
    "Wise, they say."
    (becomes cookie mind-scroll) (calls owl))
  (card eye-card "Eye" "Eye" (strength 3) (arrows n ne e se)
    "It sees you."
    (becomes spring-water ice-scroll) (calls eye))
  (card skull-card "Skull" "Skull" (strength 4) (arrows e s w)
    "It may bite once more. Frost doesn't bother bones."
    (becomes smoke-bomb life-scroll) (calls skull)))

; Two more of theirs, and the first who play.
(row home (scales 46)
  (card flam-card "Flam" "Flam" (strength 4) (arrows n e s w)
    "Burns bright, burns out. Feeds on fire."
    (becomes fire-scroll roast-meat) (calls flam))
  (card racoon-card "Racoon" "Racoon" (strength 3) (arrows n e w nw)
    "Whatever you dropped, it has it now."
    (becomes honey cookie) (calls racoon))
  (card mom-card "Mom" "Woman" (strength 5) (arrows n e s w nw)
    "Always right."
    unique
    (becomes meat-stew okonomiyaki))
  (card elder-card "Elder" "OldMan3" (strength 5) (arrows n ne se sw nw)
    "Slow, but sees far."
    unique
    (becomes mind-scroll ginseng))
  (card rin-card "Rin" "Samurai" (strength 6) (arrows n ne e s sw w)
    "Rin's own card."
    unique
    (becomes night-fang katana)))

; Strong: from the people who play, and the mine's depths.
(row strong (scales 70)
  (card master-card "Master" "Monk" (strength 7) (arrows n ne e s w)
    "The dojo's pride."
    unique
    (becomes dojo-blade fury-scroll) (calls master))
  (card guard-card "Guard" "Knight" (strength 7) (arrows n ne e se s)
    "None shall pass. Only the guard has one."
    unique
    (becomes chain-mail guard-ring) (calls guard))
  (card hunter-card "Hunter" "Hunter" (strength 6) (arrows n ne e sw w)
    "Camps in Hinoki Forest. Never misses."
    unique
    (becomes swift-boots roast-meat))
  (card bear-card "Bear" "Bear" (strength 7) (arrows n ne e se s w)
    "Hinoki Forest's own. Doesn't share."
    unique
    (becomes honey gold-mochi) (calls bear))
  (card cyclops-card "Cyclops" "Cyclope" (strength 8) (arrows ne e se sw w nw)
    "The mine's one eye. No fire can hurt it."
    unique
    (becomes cyclops-eye gold-sushi) (calls cyclops flam flam)))

; Of the water: fished, Shiohama's caves', the Kappa's and the captain's.
(row water (scales 52)
  (card fish-card "Fish" "Fish" (strength 3) (arrows ne e se w)
    "The one that didn't get away."
    (becomes fish calamari))
  (card kappa-card "Kappa" "KappaGreen" (strength 6) (arrows n ne e sw w nw)
    "Knows every tune there is on seven reeds."
    unique
    (becomes sushi spring-water))
  (card octopus-card "Octopus" "GreenOctopus" (strength 4) (arrows ne e se sw nw)
    "An arm for every arrow, and three to spare."
    (becomes octopus takoyaki) (calls octopus))
  (card mollusc-card "Mollusc" "Mollusc" (strength 5) (arrows n s)
    "Hard to move, harder to open."
    (becomes kelp wall-scroll) (calls mollusc))
  (card captain-card "Mizuki" "NinjaWater" (strength 8) (arrows n ne e se s sw)
    "Captain of the Hayate. Hates waiting."
    unique
    (becomes hot-pot harpoon)))

; Odds and ends; the last a blocker, like a rock where it's put, no one's.
(row odd (scales 28)
  (card gold-turnip-card "Gold Turnip" "GoldTurnip" (strength 4) (arrows n ne e se s sw w nw)
    "Grown from an odd seed. Lucky."
    (becomes gold-turnip turnip-seeds) (does hot-pot okonomiyaki (fire* 300)))
  (card cat-card "Cat" "Actor/Animal/Cat/SpriteSheet.png" (strength 2) (arrows n ne e w nw)
    "It was never near the fish."
    (becomes shrimp shrimp))
  (card yeti-card "Yeti" "Grey Trex" (strength 6) (arrows e s w)
    "Asleep most of the year. The rest is short."
    (becomes hot-pot honey) (calls yeti))
  (card frost-card "Frost" "Flam2" (strength 5) (arrows ne se sw nw)
    "Burns blue, burns cold. Feeds on ice."
    (becomes ice-scroll spring-water) (calls frost))
  (card zero-card "Rock" "Resource/Rock.png" (strength 0) (arrows)
    "Blocks a square, like a rock."
    unique
    (becomes ore ore) (does rockfall)))

; Shiohama's: the ship's parrot, and those only ever won, the Cups' prizes
; and off people there.
(row prize (scales 66)
  (card parrot-card "Parrot" "Actor/Animal/Parrot/SpriteSheetRed.png" (strength 3) (arrows n ne se sw nw)
    "Says everything twice. Everything twice."
    (becomes cookie cookie))
  (card ryujin-card "Ryujin" "Ryujin" (strength 10) (arrows n ne e se sw w nw)
    "King under the sea. Whoever wins the Shio Cup holds it, and there's only the one."
    unique
    (becomes mirror-scroll petal-scroll))
  (card seiryu-card "Seiryu" "Seiryu" (strength 10) (arrows ne e se s sw w nw)
    "King over the forest. Whoever wins the Hinoki Cup holds it, and there's only the one."
    unique
    (becomes life-scroll petal-scroll))
  (card tomoe-card "Tomoe" "OldWoman" (strength 7) (arrows n ne e se w nw)
    "Sees everything from up there."
    unique
    (becomes sea-curry fire-scroll))
  (card ponta-card "Ponta" "MaskRacoon" (strength 6) (arrows n e s w)
    "Does as you do, a moment later."
    unique
    (becomes honey honey) (calls ponta)))

; Quick, sly or quick and sly: the smugglers' way's, the golden ones, and
; what a thief left behind on the bridge.
(row sly (scales 52)
  (card lizard-card "Lizard" "Lizard" (strength 4) (arrows n e sw w)
    "It moved. No, it didn't. Yes, it did."
    (becomes dash-scroll yakitori) (calls lizard))
  (card mimic-card "Mimic" "Mimic" (strength 6) (arrows n ne nw)
    "Keep your fingers off the edge."
    (becomes glass-charm ginseng) (calls mimic))
  (card gold-slime-card "Gold Slime" "GoldSlime" (strength 3) (arrows n ne e s w nw)
    "Shines even face down."
    (becomes golden-egg question-seed) (calls gold-slime))
  (card gold-racoon-card "Gold Racoon" "GoldRacoon" (strength 5) (arrows ne e s w nw)
    "Blink and it's gone. Check your sleeve."
    (becomes petal-scroll honey) (calls gold-racoon))
  (card kagemaru-card "Kagemaru" "NinjaDark" (strength 8) (arrows n ne se s sw nw)
    "Quick hands. Count your cards."
    unique
    (becomes thorn-blade smoke-bomb)))

; Kurogane's, the island and the one under it.
(row island (scales 50)
  (card akane-card "Akane" "SorcererBlack" (strength 7) (arrows n ne e s w)
    "Sees to everyone else first, then beats you."
    unique
    (becomes life-scroll sea-curry) (does (heal* 150)))
  (card kurogane-card "Kurogane" "NinjaBlue" (strength 9) (arrows n e se sw w)
    "The island's named after him. Or the other way round."
    unique
    (becomes wall-scroll gold-mochi) (calls kurogane-woken))
  (card tengu-card "Tengu" "Tengu" (strength 9) (arrows n ne e se w nw)
    "Terribly strong. And handsome, they say."
    unique
    (becomes dash-scroll haste-scroll) (calls tengu-read)))
