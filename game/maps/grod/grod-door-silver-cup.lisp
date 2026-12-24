(on start
  (when stairs-unlocke (hide)))

(on interact "open"
  (say "A locked door. Stairs lead down behind it."))

(on touch
  (pick-item silver-cup)
  (sound door)
  (set stairs-unlocke)
  (hide)
  (say "The key turns. The door swings open."))
