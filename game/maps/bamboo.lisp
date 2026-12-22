(on interact
  (say "A bucket of water."))
(on cast fire
  (do (set here:water-evaporated) (when raining (wait 120) (clear here:water-evaporated))))
