; The auction's room's own test: what's hidden in it.

(test "Racoon's gloves, in his corner: whoever wears them steals"
  (learn scan)
  (master scan)
  (interact)
  (at 2 4)
  (cast scan-star)
  (shot auction-hidden)
  (walk-to chest)
  (interact)
  (expect (has thief-gloves))
  (wear thief-gloves)
  (at White)
  (cast steal)
  (expect (said "I'm staff")))
