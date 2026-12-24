(on start
  (when stairs-unlocke (hide)))

(on interact "open"
  (say "A locked door. Stairs lead down behind it."))

(on touch
  (pick-item small-key)
  (take small-key)
  (sound door)
  (set stairs-unlocke)
  (hide)
  (say "The key turns. The door swings open."))
