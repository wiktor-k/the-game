; Characters who can be in the party; the first one starts in it. Scripts
; add others with (join id).
;
; (character id "Name" "Sprite" (hp now max) (mp now max) (attack n) (defense n) (speed n) (gear id ...))
; - id: name used in scripts, e.g. (join rin)
; - Sprite: a folder in Actor/Character in the assets; its
;   SpriteSheet.png walks on the map and shows in the menu.
; - speed: how often their turn comes in battle.
; - (luck n): optional, 10 if not; their strikes land their luck in a hundred
;   of the foe's, from 25 to 95 times in a hundred.
; - attack, defense, speed are without gear; (gear ...) lists the items from
;   items.lisp they start with on, at most one per slot.
; - (scrolls (id ap) …): optional, scrolls they start with in their
;   weapon's free slots, each with ap towards its skill.
; - (favorite id): optional, a food from items.lisp that heals them half as
;   much again.
; - (girl) or (boy): optional, whose gear fits them, (only girls) or (only
;   boys) in items.lisp.
; - (refuses "Line." …): optional, what they say, one at random, to a
;   cursed weapon when most at home in leaf magic, as they won't put it on;
;   their name comes before it, 40 letters with it at most. Without any:
;   "Hero refuses to equip it."
; - (affinity (fire n) …): optional, how at home they are with each
;   element, -50 to 50: spells in it learn faster and hit harder, up to
;   twice as hard at 50, half as hard at -50. (leaf n): the same for leaf
;   magic, healing, which has no opposite.
; - (limit "Name" input (hit n) what): optional, their limit break, once a
;   script has them learn it, (learn-limit id): done by Up on their turn in
;   battle, once its gauge is full. Input: mash, A as often as it's pressed, a
;   blow each at one foe; steps, a row of arrows to copy, a cut each, and one
;   at every foe if all are right, n in a hundred of a plain attack's damage
;   each; or bells, (heal n), A as each rings, n in a hundred of everyone's
;   most HP and MP each, and if all are in time, the fallen up and Regen.
;   What fills its gauge: hurt, being hurt; others, the others being hurt; or
;   magic, the MP they spend.

(character hiro "Hero" "Boy" (hp 100 100) (mp 10 10) (attack 9) (defense 8) (speed 10) (gear ninjaku) (boy) (favorite okonomiyaki) (affinity (fire 10) (ice -10))
  (limit "Eight Steps" steps (hit 60) others))
(character rin "Rin" "Samurai" (hp 90 90) (mp 24 24) (attack 6) (defense 6) (speed 13) (gear katana) (girl) (favorite takoyaki) (affinity (thunder 10) (rock -10))
  (refuses "This stinks!" "No honour in that." "Not in my hands!")
  (limit "Left Hand" mash (hit 25) hurt))
(character MIKSEN "MIKSEN" "NinjaBlue" (hp 200 200) (mp 20 20) (attack 20) (defense 16) (speed 18) (gear big-sword) (boy) (favorite sushi))
(character hana "Hana" "Princess" (hp 14 72) (mp 30 30) (attack 4) (defense 5) (speed 11) (gear prayer-wand) (scrolls (heal-scroll 60)) (girl) (favorite apple) (affinity (leaf 20))
  (refuses "I don't want this!" "It feels wrong..." "Take it away!")
  (limit "Supper Bells" bells (heal 8) magic))
; Slime-y, who came along from under Grod's bear once: only in saves from then.
(character Knight "slimey" "slime2" (hp 64 101) (mp 10 10) (attack 9) (defense 8) (speed 9) (gear katana) (favorite apple))
