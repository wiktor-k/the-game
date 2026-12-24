; A vine at the gorge's edge, dry and frozen: Care has it grow down the
; cliff, to climb by, for good.
(on interact
  (unless (can-cast heal)
    (say "A vine, frozen brown. It hangs on by one root."))
  (take-spell))
(on cast heal
  (sound heal)
  (set trail-vine))
(on cast fire
  (say "The vine's barely alive. Fire would be the end of it."))
(on cast else)
