(on start
  (when rubble-cleared (hide)))

(on interact
  (set seen-rubble)
  (unless (can-cast rock)
    (say "Rubble blocks the stairs down. Fists won't move this."))
  (take-spell))

(on touch
  (set seen-rubble)
  (unless (can-cast rock)
    (say "Rubble blocks the stairs down. Fists won't move this."))
  (take-spell))

(on cast rock
  (sound boom)
  (set rubble-cleared)
  (hide)
  (say "BOOM! The rubble shatters. Stairs lead down into the dark."))
(on cast else
  (unless (can-cast rock)
    (when (in-party rin)
      (say "Rin: The miner might know how to move it. Let's ask him."))))
