; Monsters. Place one in a map with an object property `monster` naming it;
; give it a script to make it wander. Touching one starts a battle.
;
; (monster id "Name" "Sprite" (hp n) (attack n) (defense n) (speed n) (exp n) (gold n))
; - Sprite: a folder in assets/ninja-adventure/Actor/Monster, or for a boss in
;   Actor/Boss, whose Idle.png (square frames side by side) it plays.
; - (music "track"): optional, a track for its battles instead of the usual.
; - (boss): optional, there's no running from it.
; - (counter): optional, it answers every attack on it with Fire (half again
;   as strong as its attack) while others fight beside it.
; - (revive n): optional, on its nth turn after the others fell it brings
;   them back.
; - (drain n): optional, chance in a hundred that its turn is a weaker bite
;   that heals it by as much.
; - (drop item chance): optional, any number: an item it may leave behind,
;   chance in a hundred.
; - speed: how often its turn comes, compared with the party's.
; - exp, gold: what beating it gives the party.

(monster slime "Slime" "Slime" (hp 30) (attack 8) (defense 4) (speed 6) (exp 6) (gold 3)
  (drop apple 50) (drop onigiri 30))
(monster bat "Bat" "BlueBat" (hp 22) (attack 9) (defense 2) (speed 15) (exp 8) (gold 4)
  (drain 40) (drop apple 50) (drop onigiri 25))
(monster snake "Snake" "Snake" (hp 45) (attack 13) (defense 5) (speed 11) (exp 16) (gold 8)
  (drop apple 50) (drop yakitori 20))
(monster skull "Skull" "Skull" (hp 60) (attack 15) (defense 8) (speed 8) (exp 24) (gold 12)
  (drop apple 50) (drop cookie 25) (drop sushi 5))
(monster slime2 "Slime2" "Slime2" (hp 50) (attack 12) (defense 4) (speed 3) (exp 20) (gold 10)
  (drop apple 50) (drop yakitori 25))
(monster flam "Flam" "Flam" (hp 70) (attack 14) (defense 5) (speed 9) (exp 30) (gold 15)
  (drop apple 50) (drop noodles 20))
; Sparring in the dojo; looks like the master.
(monster master "Master" "Monk" (hp 150) (attack 14) (defense 8) (speed 12) (exp 40) (gold 0))
(monster cyclops "Cyclops" "DemonCyclop" (hp 350) (attack 26) (defense 12) (speed 6) (exp 300) (gold 400)
  (music "34  - Fight") (boss) (counter) (revive 5)
  (drop cyclops-eye 100))
(monster slime3 "Slime3" "Slime3" (hp 700) (attack 27 ) (defense 13) (speed 9) (exp 600) (gold 800)
  (music "34  - Fight") (boss) (counter) (revive 5) (drop small-key 100))

(monster YellowsBat "bat" "YellowsBat" (hp 50) (attack 12) (defense 6) (speed 10) (exp 30) (gold 10))