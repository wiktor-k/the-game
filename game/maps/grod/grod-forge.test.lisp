; Tetsu's forge, open and lit again.

(test "the fire, and who let it go out"
  (walk-to 4 5)
  (shot grod-forge)
  (at Kugi)
  (interact)
  (expect (said "You were a slime"))
  (at Kugi)
  (interact)
  (expect (said "Kugi:"))
  (walk-to 5 6)
  (exit down)
  (expect (on-map grod)))
