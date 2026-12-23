(on interact
  (say "A bucket of water."))
(on cast fire
  (do (set prop:unless)
    (if prop:other (do (set here:door-open) (sound door))
      (do (wait 120) (unless here:door-open (clear prop:unless))))))
