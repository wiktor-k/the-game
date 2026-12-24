; Monsters.
(monster slime "Slime" "Slime" (hp 10) (attack 4) (defense 2) (speed 5) (ap 1) (gold 1)
  (about "It wobbles."))

(monster kagemaru "Kagemaru" "NinjaDark" (hp 500) (attack 24) (defense 4) (speed 10) (ap 500) (gold 500)
  (about "Quick hands.")
  (boss)
  (on turn (attack))
  (on dead (drop apple 50)))
