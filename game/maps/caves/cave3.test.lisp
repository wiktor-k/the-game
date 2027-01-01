; The Cyclops' hall's own tests: the fight, the chests after it.

(test "the Gold Cup taken, she says the way out: a smoke bomb"
  (set cyclops-beaten)
  (join rin)
  (at 11 8)
  (press up)
  (interact)
  (expect (said "smoke bomb"))
  (expect (has gold-cup)))

(test "not a word of it without her"
  (set cyclops-beaten)
  (at 11 8)
  (press up)
  (interact)
  (expect (not (said "smoke bomb")))
  (expect (has gold-cup)))

(test "the Cyclops sees the party coming, its Flams join; beaten, its chests"
  (give card-case)
  (at 11 17)
  (press up 120)
  (expect (foes 3))
  (fight win)
  (expect (and cyclops-beaten (has cyclops-eye)))
  (at 13 8)
  (press up)
  (interact)
  (expect (has-card cyclops-card))
  (at 9 8)
  (press up)
  (interact)
  (expect (has fire-scroll)))

(test "a brazier by the Cyclops, as they fight"
  (at 11 17)
  (press up 120)
  (shot brazier)
  (expect (foes 3)))
