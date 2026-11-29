; Monsters. Place one in a map with an object property `monster` naming it;
; give it a script to make it wander. Touching one starts a battle.
;
; (monster id "Name" "Sprite" (hp n) (attack n) (defense n) (speed n) (exp n) (gold n))
; - Sprite: a folder in assets/ninja-adventure/Actor/Monster, or for a boss in
;   Actor/Boss, whose Idle.png (square frames side by side) it plays.
; - (music "track"): optional, a track for its battles instead of the usual.
; - (boss): optional, there's no running from it.
; - speed: how often its turn comes, compared with the party's.
; - exp, gold: what beating it gives the party.
;
; What it does is a script, like an NPC's, with these sections, all optional:
; - (on turn …): its turn. It runs from the top until an action, which is
;   the turn; without one, the monster attacks.
; - (on attacked …): after someone in the party strikes it; an action is
;   its answer, at whoever struck.
; - (on dead …): as it falls. (drop item chance) leaves an item behind,
;   chance in a hundred; an action is one last thing before it's gone.
; Actions: (attack); (drain), a weaker bite that heals it as much; spells,
; (fire n), (ice n) and (thunder n), n damage whatever the defense; (heal n),
; n HP back to a hurt one of its side, itself too, at random, or (heal-all n)
; to each hurt one; (revive),
; bringing the fallen others back. Heal and revive only happen if there's
; anyone to heal or bring back; else the script goes on.
; (say "text") puts up a battle message. Conditions, with if, when, unless,
; and, or and not: (chance n), n in a hundred; (alone), the others there
; were have all fallen; (alone n), and it's its nth turn like that;
; (hp-below n), under n in a hundred of its HP.

(monster slime "Slime" "Slime" (hp 30) (attack 8) (defense 4) (speed 6) (exp 6) (gold 3)
  (on dead (drop apple 50) (drop onigiri 30) (drop ice-scroll 4) (drop slime-card 5)))
(monster bat "Bat" "BlueBat" (hp 22) (attack 9) (defense 2) (speed 15) (exp 8) (gold 4)
  (on turn
    (if (chance 40) (do (say "Drain!") (drain)) (attack)))
  (on dead (drop apple 50) (drop onigiri 25) (drop thunder-scroll 4) (drop bat-card 5)))
(monster snake "Snake" "Snake" (hp 45) (attack 13) (defense 5) (speed 11) (exp 16) (gold 8)
  (on dead (drop apple 50) (drop yakitori 20) (drop ice-scroll 5) (drop snake-card 4)))
(monster skull "Skull" "Skull" (hp 60) (attack 15) (defense 8) (speed 8) (exp 24) (gold 12)
  (on dead
    (drop apple 50) (drop cookie 25) (drop sushi 5) (drop thunder-scroll 5) (drop skull-card 3)
    (when (chance 30) (say "One last bite!") (attack))))
(monster slime2 "Slime2" "Slime2" (hp 50) (attack 12) (defense 4) (speed 3) (exp 20) (gold 10)
  (on dead (drop apple 50) (drop yakitori 25)))
(monster flam "Flam" "Flam" (hp 70) (attack 14) (defense 5) (speed 9) (exp 30) (gold 15)
  (on dead (drop apple 50) (drop noodles 20) (drop fire-scroll 6) (drop flam-card 3)))
; Sparring in the dojo; looks like the master.
(monster master "Master" "Monk" (hp 150) (attack 14) (defense 8) (speed 12) (exp 40) (gold 0))
; Its Flams stand by it: hitting it while they do gets fire back. Once
; they've fallen it counts down, and brings them back on its fifth turn.
(monster cyclops "Cyclops" "DemonCyclop" (hp 350) (attack 26) (defense 12) (speed 6) (exp 300) (gold 400)
  (music "34  - Fight") (boss)
  (on turn
    (when (alone 1) (say "Four..."))
    (when (alone 2) (say "Three..."))
    (when (alone 3) (say "Two..."))
    (when (alone 4) (say "One..."))
    (when (alone 5) (say "Rise, my Flams!") (revive))
    (attack))
  (on attacked
    (unless (alone) (say "Counter: Fire!") (fire 40)))
  (on dead (drop cyclops-eye 100)))
(monster slime3 "Slime3" "Slime3" (hp 700) (attack 27 ) (defense 13) (speed 9) (exp 600) (gold 800)
  (music "34  - Fight") (boss)
  (on dead (drop small-key 100)))

(monster YellowsBat "bat" "YellowsBat" (hp 50) (attack 12) (defense 6) (speed 10) (exp 30) (gold 10))