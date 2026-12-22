(on interact
  (unless (can-cast ice)
    (say "A deep puddle fills the gap. Too deep to wade through."))
  (take-spell))
(on cast ice
  (set here:puddle-frozen)
  (say "The puddle freezes solid! The ice looks safe to walk on."))
(on cast else)
