; Monsters made for tests, one thing each: what tests expect of them is
; here, so the game's own (`monsters.lisp`) can change without them. Read
; after those, as if one list, see `fixtures.rs`; written the same way. With
; MP for any skill, for tests that give them others.

; Plain: it only attacks, and splits when struck, now and then.
(monster test-slime "Slime" "Slime" (hp 30) (mp 99) (attack 8) (defense 4) (speed 6) (ap 6) (gold 3)
  (anim tackle)
  (rare test-gold-slime 5)
  (on hit (when (chance 25) (say "The slime splits!") (split)))
  (on dead (drop ice-scroll 4) (drop slime-card 5) (drop onigiri 30) (drop apple 50)))
; Comes instead of it, and runs.
(monster test-gold-slime "Gold Slime" "GoldSlime" (hp 16) (mp 99) (attack 6) (defense 30) (speed 12) (ap 200) (gold 50)
  (anim tackle)
  (on turn (when (chance 35) (flee))))
; Drains.
(monster test-bat "Bat" "BlueBat" (hp 22) (mp 99) (attack 9) (defense 2) (speed 15) (ap 8) (gold 4)
  (anim swoop) (anim drain bite)
  (immune rock)
  (on turn (if (chance 40) (do (say "Drain!") (skill drain)) (attack))))
; No element, no answer.
(monster test-snake "Snake" "Snake" (hp 45) (mp 99) (attack 13) (defense 5) (speed 11) (ap 16) (gold 8)
  (anim bite))
; Immune to ice; a last bite as it falls.
(monster test-skull "Skull" "Skull" (hp 60) (mp 99) (attack 15) (defense 8) (speed 8) (ap 24) (gold 12)
  (anim hurl)
  (immune ice)
  (on dead (when (chance 30) (say "One last bite!") (attack))))
; Feeds on fire.
(monster test-flam "Flam" "Flam" (hp 70) (mp 99) (attack 14) (defense 5) (speed 9) (ap 30) (gold 15)
  (anim burn)
  (absorb fire))
; Takes what's given it.
(monster test-racoon "Racoon" "Racoon" (hp 34) (mp 99) (attack 10) (defense 5) (speed 10) (ap 10) (gold 12)
  (on item apple (say "It shares a bite!") (skill heal giver))
  (on item cookie (say "It shares a bite!") (skill heal giver)))
; Given what it wants, it stops fighting.
(monster test-bear "Bear" "Bear" (hp 260) (mp 99) (attack 22) (defense 9) (speed 7) (ap 150) (gold 80)
  (anim maul)
  (on item honey (end-battle) (trigger test-fed)))
; Strikes three times a blow.
(monster test-octopus "Octopus" "GreenOctopus" (hp 110) (mp 99) (attack 23) (defense 7) (speed 10) (ap 34) (gold 20)
  (anim arms))
; A boss with two beside it: it answers blows while they stand, and
; brings them back, counting down.
(monster test-cyclops "Cyclops" "DemonCyclop" (hp 360) (mp 99) (attack 24) (defense 8) (speed 6) (ap 300) (gold 400)
  (anim smash)
  (music "34  - Fight") (boss) (immune status) (immune fire)
  (on turn
    (when (alone 1) (say "Four..."))
    (when (alone 2) (say "Three..."))
    (when (alone 3) (say "Two..."))
    (when (alone 4) (say "One..."))
    (when (alone 5) (skill fire-call))
    (attack))
  (on attacked
    (unless (alone) (say "Counter: Fire!") (skill fire)))
  (on dead (drop cyclops-eye 100) (drop fury-scroll 100) (drop question-seed 2)))
; A boss that feeds on ice.
(monster test-ice-boss "Ice Boss" "Slime3" (hp 700) (mp 99) (attack 27) (defense 13) (speed 9) (ap 600) (gold 800)
  (boss) (immune status) (absorb ice))
; A boss with a weak point, a Mirror, a zone technique, and a way out.
(monster test-heart "Weak Point" "HeartRed" (hp 999) (mp 99) (attack 0) (defense 0) (speed 1) (ap 0) (gold 0)
  (on hurt (hurt test-ninja (* (damage) 5))))
(monster test-ninja "Ninja" "NinjaDark" (hp 500) (mp 99) (attack 28) (defense 4) (speed 10) (ap 500) (gold 500)
  (anim two-cuts)
  (boss) (immune status) (point test-heart secret)
  (on turn
    (when (= (% (turn) 5) 1) (say "Mirror!") (skill mirror))
    (one-of (skill pinwheel) (attack)))
  (on dead
    (drop smoke-bomb 100)
    (say "Enough of this!")
    (retreat)))
; Stands in for whoever's beside it, every turn.
(monster test-knight "Knight" "Knight" (hp 100) (mp 99) (attack 5) (defense 5) (speed 9) (ap 5) (gold 5)
  (on turn (skill cover)))
; Comes with a point anyone sees, put out by ice, and with things to do:
; once each, for one of them or for anyone, as itself or as another.
(monster test-brazier "Brazier" "Flam" (hp 50) (mp 99) (attack 0) (defense 99) (speed 99) (ap 0) (gold 0)
  (on element ice (become test-ash)))
(monster test-ash "Ash" "Skull" (hp 50) (mp 99) (attack 0) (defense 99) (speed 99) (ap 0) (gold 0))
(monster test-host "Host" "NinjaDark" (hp 600) (mp 99) (attack 1) (defense 0) (speed 30) (ap 5) (gold 5)
  (boss) (point test-brazier)
  (on turn
    (unless self:met
      (set self:met)
      (skill mirror))
    (when (= (turn) 2)
      (offer "HELP" party (say "Help comes.") (heal))
      (offer "TALK" rin self (dispel) (boost guard 50) (set self:moved) (say "He listens."))
      (become test-moved))
    (attack)))
(monster test-moved "Moved" "NinjaDark" (hp 600) (mp 99) (attack 1) (defense 0) (speed 30) (ap 5) (gold 5)
  (boss)
  (on turn
    (when self:moved (say "Sorry.") (pass))
    (unless (point test-brazier) (say "So cold.") (pass))
    (attack)))
; Looks for something every turn, or hits hardly at all.
(monster test-forager "Forager" "Racoon" (hp 200) (mp 99) (attack 1) (defense 0) (speed 30) (ap 5) (gold 5)
  (on turn (skill forage)))
