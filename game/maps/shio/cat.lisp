; A cat about Shiohama; a tail gives some of them away.
(on start
  (loop
    (wander 2)
    (one-of (wait 60) (wait 140) (wait 240))))

(on interact
  (one-of
    (say "Mrow.")
    (say "It looks away, far too slowly.")
    (say "A shrimp's tail sticks out of its mouth.")))

(on cast scan
  (think "Fish? What fish? I had shrimp."))

; Songs played nearby.
(on song lullaby (emote sleepy))
(on song else (emote alert))
