; A guard who steps aside, once.
(on interact
  (unless guard-moved
    (say "Go on, then.")
    (set guard-moved)
    (trigger step-aside)))

(on event step-aside
  (unless guard-moved (set guard-moved))
  (lead gate)
  (errand supper "Supper" takoyaki "The guard is hungry."))
