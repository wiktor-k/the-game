(on start
  (loop
    (face right)
    (wait 90)
    (face down)
    (wait 60)))
(on event card-game
  (lock)
  (if (enough-cards)
    (do
      (say "The bear licks the honey jar clean, then sits down and paws at the cards in the bag.")
      (cards bear (deck slime-card larva-card mushroom-card bat-card spider-card racoon-card bear-card) (skill 1))
      (if (success)
        (say "The bear grunts and lumbers off into the trees.")
        (say "The bear hugs its cards and lumbers off, into the trees.")))
    (say "The bear licks the honey jar clean and lumbers off into the trees, happy."))
  (vanish)
  (set bear-away))

(test "beaten, it's away till a night's sleep, then back"
  (press up 10)
  (expect (up fight))
  (fight win)
  (expect (and bear-beaten bear-away))
  (sleep)
  (expect (not bear-away))
  (warp forest bridge)
  (at bear)
  (press up 10)
  (expect (up fight)))

(test "given honey, it plays for its own, then goes"
  (give card-case)
  (give (slime-card 5))
  (trigger card-game)
  (wait 5)
  (interact)
  (expect (said "licks the honey"))
  (cards win)
  (expect (said "lumbers off"))
  (expect bear-away))

(test "without cards enough, it just goes"
  (trigger card-game)
  (wait 5)
  (interact)
  (expect (said "happy"))
  (expect bear-away))
