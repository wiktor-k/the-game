(on interact
  (face player)
  ; What's going round, once a visit.
  (unless here:ben-news
    (set here:ben-news)
    (if shrine-sumire
      (say "The bells are back. Cabbages like them. Don't laugh.")
      (when met-hana
        (say "Half the hill came down across the river. I look at it every morning, and never a pebble."))))
  (if (not met-old-man)
    (do
      (say "Mind the cabbages! ...Oh, it's you."
           "Everyone walks over that bridge down south. All my life, and nobody's ever looked under it."
           "You look thin. Here, yakitori. Press {icon x} to open your bag.")
      (give yakitori)
      (set met-old-man))
    (if (not ben-seeds)
      (do
        (say "Still here? Then make yourself useful. Seeds.")
        (give (turnip-seeds 3) (carrot-seeds 2))
        (set ben-seeds)
        (say "Plant them in {highlight soft soil}. They'll be ready the next day."
             "If you want more, they're 10 gold a bag."))
      (do
        (say "Still here? The river won't cross itself. Seeds?")
        (shop (off here:ben-off) turnip-seeds carrot-seeds cabbage-seeds)
        ; The statue's seed (statue.lisp).
        (when (chance 30)
          (say "My mother planted something once. A present from Mitsu, she said. He'd been dead three hundred years."))))))

(on cast steal
  (steals (turnip-seeds 60) (turnip-seeds 60) (cabbage 45) (yakitori 35) (question-seed 12)
    (else (face player) (say "My cabbages have quicker hands than you.")))
  (when (success) (say "Something's been at my seeds. Snails, I bet.")))

; Scanned: his ring, hidden at home (a secret chest there, its code too).
(on cast scan
  (think "My Dew Ring's locked away beside the dresser at home. Up, down, A, like hoeing. Safe from the cabbages.")
  (hint code up down a))

; One of his own was picked, see garden.lisp.
(on event bens-cabbage
  (if ben-cabbage
    (say "Ben: Another one? Hmph... Eat your greens, then.")
    (do
      (set ben-cabbage)
      (say "Ben: Hey! That's my cabbage!"
           "Ben: ...Well, a growing kid needs vegetables. Keep it, and plant something in its place."))))

; Rain, on his cabbages.
(on song raining
  (face player)
  (emote love)
  (set here:ben-off 40)
  (say "Rain! Do that every week, and I'll put you in my will."))
(on song sun (emote sad))

(test "his pockets, a few tries at them"
  (learn steal)
  (at Ben)
  (cast steal)
  (expect (up stealing))
  (wait 30)
  (shot stealing)
  (pick turnip-seeds)
  (press b)
  (expect (not (up stealing))))
