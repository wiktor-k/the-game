; Snow packed across the way, three drifts side by side: Fire melts them
; all, for good.
(on interact
  (unless (can-cast fire)
    (say "A drift, frozen hard as brick. Hands won't do."))
  (take-spell))
(on cast fire
  (sound fire)
  (set trail-drift))
(on cast else)
