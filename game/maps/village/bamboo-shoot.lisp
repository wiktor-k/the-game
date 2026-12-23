(on interact
  (unless (can-cast heal)
    (say "A bamboo shoot against the cliff. Bamboo grows fast, but not this fast."))
  (take-spell))
(on cast heal
  (set here:bamboo-grown))

(test "Care grows it into bamboo to climb, to the chest on top, and down"
  (interact)
  (expect (said "not this fast"))
  (learn heal)
  (cast heal)
  (press up 120)
  (press down 7)
  (press right 60)
  (interact)
  (expect (has skip-scroll))
  (walk-to 18 2)
  (press down 120)
  (walk-to 20 6))
