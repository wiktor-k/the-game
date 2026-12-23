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

(test "fists won't move it; Rin's hint; a Rock Scroll clears the stairs down"
  (join rin)
  (at 27 7)
  (press up 10)
  (interact)
  (expect (said "Fists won't"))
  (expect (said "miner"))
  (expect (not (up menu)))
  (expect (not rubble-cleared))
  (give rock-scroll)
  (press up 10)
  (expect (up menu))
  (pick rock-scroll)
  (expect (said "BOOM"))
  (expect (and rubble-cleared (not (has rock-scroll))))
  (press up 30)
  (wait 40)
  (expect (on-map cave2)))

(test "the ledge, up the ladder, along to its chest"
  (no-monsters)
  (at 5 16)
  (press up 150)
  (walk-to chest)
  (interact)
  (expect (has chain-mail)))
