; The bottom of the mine: the frog, Kurogane, and the chests after him.

(test "a frog on the way in"
  (at frog)
  (interact)
  (expect (offers "Save"))
  (shot kurogane-frog))

(test "he sees the party coming; beaten, his glaive and the chests"
  (give card-case)
  (at 14 15)
  (press up 200)
  (expect (foes 1))
  (fight win)
  (expect (and kurogane-beaten (has iron-glaive)))
  (at 12 7)
  (press up)
  (interact)
  (expect (has gold-stew))
  (at 16 7)
  (press up)
  (interact)
  (expect (has-card kurogane-card))
  (shot kurogane-lit))

(test "he's there once"
  (set kurogane-beaten)
  (at 14 15)
  (press up 200)
  (expect (not (foes 1))))

(test "a word to who'd see it, about his blade"
  (join rin)
  (at 14 15)
  (press up 200)
  (fight "LOOK")
  (expect (said "in a storm")))
