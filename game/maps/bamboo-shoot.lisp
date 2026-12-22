(on interact
  (unless (can-cast heal)
    (say "A bamboo shoot against the cliff. Bamboo grows fast, but not this fast."))
  (take-spell))
(on cast heal
  (set here:bamboo-grown))
