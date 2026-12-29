; The window at Akane's gran's, by the bed the party wakes in, with the mine
; in it. In the night the lanterns outside light it, and looking out of it
; shows her go (akane-going.lisp).
(on interact "look"
  (if kurogane-night
    (do
      (lock)
      (say "Lights, outside.")
      (fade out)
      (set lantern-walk)
      (warp kurogane gran-door))
    (if akane-saved
      (say "The mine, and nobody looking at it.")
      (say "The mine. Someone's left their sandals beside it, in a row."))))

(test "the mine, and the lights at night"
  (interact)
  (expect (said "in a row"))
  (set kurogane-night)
  (interact)
  (expect (said "Lights"))
  (expect (and akane-gone (not lantern-walk))))
