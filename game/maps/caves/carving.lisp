; A stone tablet against the wall of the cyclops's hall, a tune carved in
; it: with the flute, the Mountain King, played after its notes.
(on interact
  (unless (has pan-flute)
    (say "Rows of marks are cut into the stone, like notes.")
    (end))
  (when (knows-song mountain)
    (say "The trolls' tune, cut into the stone.")
    (end))
  (teach-song mountain))

(test "notes in the stone, a tune with the flute"
  (no-monsters)
  (at carving)
  (interact)
  (expect (said "like notes"))
  (give pan-flute)
  (at carving)
  (interact)
  (play mountain)
  (expect (knows-song mountain))
  (at carving)
  (interact)
  (expect (said "trolls' tune")))

(test "the Cyclops sees the party coming, its Flams join; beaten, its chests"
  (map cave3)
  (give card-case)
  (at 11 17)
  (press up 120)
  (expect (foes 3))
  (fight win)
  (expect (and cyclops-beaten (has cyclops-eye)))
  (at 13 8)
  (press up)
  (interact)
  (expect (has-card cyclops-card)))
