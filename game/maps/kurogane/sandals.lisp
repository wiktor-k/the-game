; The sandals by the mine, a pair for each who went down; the last ones,
; Akane's, from the morning she's gone.
(on interact "look"
  (say "Sandals, toes to the road. Dusty. Nobody's come back for them."))

(test "in a row"
  (at 10 6)
  (press right)
  (interact)
  (expect (said "Dusty")))
