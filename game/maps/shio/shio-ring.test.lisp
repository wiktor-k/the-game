; Gong's ring (gong.lisp).

(test "over the water to Gong, and back up the ladder"
  (at 3 9)
  (press right 60)
  (walk-to Gong)
  (interact)
  (expect (said "No Scales"))
  (walk-to 6 9)
  (press left 60)
  (walk-to 3 3)
  (exit up)
  (expect (on-map shio-club)))
