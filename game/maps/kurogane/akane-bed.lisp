; Akane's bed: her cards all over it, but not the morning she's gone.
(on interact "look"
  (if kurogane-night
    (say "Akane's bed. Nobody's slept in it.")
    (if (and akane-gone (not akane-saved))
      (say "Her cards, on the pillow, squared up neatly. She never squares them up.")
      (say "Akane's bed. Cards all over it."))))

(test "what it tells"
  (interact)
  (expect (said "all over"))
  (set kurogane-night)
  (interact)
  (expect (said "slept in it"))
  (clear kurogane-night)
  (set akane-gone)
  (interact)
  (expect (said "squared up")))
