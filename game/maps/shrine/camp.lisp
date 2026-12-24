; The camp's first evening, once, with Hana along: by the fire she falls
; asleep, and dreams of the shrine as it was (shrine-memory).
(on start (when (or trail-camped (not (in-party hana))) (hide)))
(on touch
  (lock)
  (hide)
  (set trail-camped)
  (lead fire-side)
  (spread)
  (wait 40)
  (say "Hana: The last fire before the shrine. We always stopped here.")
  (emote sleepy hana)
  (wait 60)
  (fade out)
  (sound rest)
  (heal)
  (warp shrine-memory gate))

(test "the first evening at the camp is a dream of the shrine"
  (join rin)
  (join hana)
  (wound 1)
  (warp trail entrance)
  (at 14 17)
  (press right 60)
  (interact)
  (expect (on-map shrine-memory))
  (expect trail-camped))
