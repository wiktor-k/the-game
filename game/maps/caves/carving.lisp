; A stone tablet against the wall of the cyclops's hall, a tune carved in
; it: with the flute, the Mountain King, played after its notes.
(on interact "read"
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
