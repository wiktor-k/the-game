; Monsters.
(monster slime "Slime" "Slime" (hp 10) (attack 4) (defense 2) (speed 5) (ap 1) (gold 1)
  (about "It wobbles."))

(monster kagemaru "Kagemaru" "NinjaDark" (hp 500) (attack 24) (defense 4) (speed 10) (ap 500) (gold 500)
  (about "Quick hands.")
  (boss)
  (on turn (attack))
  (on dead (drop apple 50)))

; Called by cards: one by what it casts, one as it says.
(monster flam "Flam" "Flam" (hp 10) (mp 4) (attack 4) (defense 2) (speed 5) (ap 1) (gold 1)
  (on turn (skill fire)))
(monster mimic "Mimic" "Mimic" (hp 10) (mp 4) (attack 4) (defense 2) (speed 5) (ap 1) (gold 1)
  (affinity)
  (on turn (skill fire)))
