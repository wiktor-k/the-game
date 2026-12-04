; Cards for the card game.
;
; (card id "Name" "Sprite" (strength n) (arrows dir ...) "About it.")
; - id: name used in scripts, e.g. (give slime-card 2), (drop slime-card 5)
;   in a monster's (on dead ...), or a chest's chest property. Without the
;   Cards (the card-case item) none come in: chests with a card stay shut until then.
; - Name: shown in the game, at most 11 letters.
; - Sprite: a folder in Actor/Character or Actor/Monster; the card shows the
;   first frame. Or an icon in Items, like "Resource/Rock.png".
; - strength: 1 to 9, who wins when two cards point at each other.
; - arrows: which ways it points, of n ne e se s sw w nw. An arrow flips the
;   card it points at, unless that card points back: then they fight.
;   (strength 0) and (arrows) with none: a blocker, like a rock where it's
;   put: no one's, never flipped; only a perfect game takes it.
; - About it: a line shown in the Cards.
; - unique: optional, one of a kind. Once the player has one, opponents
;   don't play it, so there's never two; unless they won it from the
;   player, to be won back.

; Weak: what Ben's wife starts you with, and what slimes and bats leave.

(card mouse-card "Mouse" "Mouse" (strength 1) (arrows e s)
  "Small, and quick to run.")

(card slime-card "Slime" "Slime" (strength 1) (arrows n e)
  "Sticky, but harmless.")

(card larva-card "Larva" "Larva" (strength 1) (arrows s w)
  "It wriggles.")

(card mushroom-card "Mushroom" "Mushroom" (strength 2) (arrows n s)
  "Don't eat it.")

(card bat-card "Bat" "BlueBat" (strength 2) (arrows ne nw)
  "Flaps about in the dark, high over falling rocks.")

(card spider-card "Spider" "SpiderRed" (strength 2) (arrows se sw nw)
  "Eight legs, all of them quick.")

; Middling.

(card snake-card "Snake" "Snake" (strength 3) (arrows n e sw)
  "Hisses at everyone.")

(card owl-card "Owl" "Owl" (strength 3) (arrows ne se sw nw)
  "Wise, they say.")

(card eye-card "Eye" "Eye" (strength 3) (arrows n ne e se)
  "It sees you.")

(card skull-card "Skull" "Skull" (strength 4) (arrows e s w)
  "It may bite once more. Frost doesn't bother bones.")

(card flam-card "Flam" "Flam" (strength 4) (arrows n e s w)
  "Burns bright, burns out. Feeds on fire.")

(card racoon-card "Racoon" "Racoon" (strength 3) (arrows n e w nw)
  "Whatever you dropped, it has it now.")

; Strong: from the people who play, and the mine's depths.

(card mom-card "Mom" "Princess" (strength 5) (arrows n e s w nw)
  "Always right."
  unique)

(card elder-card "Elder" "OldMan3" (strength 5) (arrows n ne se sw nw)
  "Slow, but sees far."
  unique)

(card rin-card "Rin" "Samurai" (strength 6) (arrows n ne e s sw w)
  "Rin's own card."
  unique)

(card master-card "Master" "Monk" (strength 7) (arrows n ne e s w)
  "The dojo's pride."
  unique)

(card guard-card "Guard" "Knight" (strength 7) (arrows n ne e se s)
  "None shall pass. Only the guard has one."
  unique)

(card hunter-card "Hunter" "Hunter" (strength 6) (arrows n ne e sw w)
  "Camps in Hinoki Forest. Never misses."
  unique)

(card bear-card "Bear" "Bear" (strength 7) (arrows n ne e se s w)
  "Hinoki Forest's own. Doesn't share."
  unique)

(card cyclops-card "Cyclops" "Cyclope" (strength 8) (arrows ne e se sw w nw)
  "The mine's one eye. No fire can hurt it."
  unique)

(card fish-card "Fish" "Fish" (strength 3) (arrows ne e se w)
  "The one that didn't get away.")

(card gold-turnip-card "Gold Turnip" "GoldTurnip" (strength 4) (arrows n ne e se s sw w nw)
  "Grown from a ? Seed. Lucky.")

; A blocker: like a rock where it's put, no one's.
(card zero-card "Zero Rock" "Resource/Rock.png" (strength 0) (arrows)
  "Blocks a square, like a rock."
  unique)
