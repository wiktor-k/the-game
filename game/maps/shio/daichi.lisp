; Daichi, at Shiohama's gate.
(on interact
  (face player)
  ; What's going round, once a visit.
  (when (and (and met-daichi shrine-sumire) (not here:daichi-news))
    (set here:daichi-news)
    (say "A pot of soup came by, for the lotus shrine. Wrong road! I sent it back. I had one spoon.")
    (end))
  (if met-daichi
    (one-of
      (say "A goat came through last spring. You're the most since.")
      (say "The guard in Hinoki has a mine. I have this road. It's a good road."))
    (do
      (set met-daichi)
      (say "Welcome to Shiohama! Just Shio, once you've had the noodles."
           "First thing you catch here goes to the frog. Ask anyone why. Everyone knows; nobody agrees."))))

(on cast scan
  (think "Eleven today. Twelve, if the goat was a person."))

(test "a welcome, once"
  (at Daichi)
  (interact)
  (expect (said "Shio, once"))
  (at Daichi)
  (interact)
  (expect (not (said "Welcome"))))

(test "off the gate, the overworld; near the pier, back in"
  (at Daichi)
  (warp shiohama entrance)
  (shot shio-gate)
  (exit up)
  (expect (on-map overworld))
  (exit down)
  (expect (on-map shiohama)))

(test "in at one door, out at the other"
  (warp shiohama nori-1)
  (exit up)
  (expect (on-map shio-nori))
  (warp shio-nori entrance-3)
  (exit down)
  (expect (on-map shiohama))
  (at 12 33)
  (exit up)
  (expect (on-map shio-nori)))

(test "the soup from Hinoki, once the shrine's cared for"
  (interact)
  (expect (said "Welcome"))
  (set shrine-sumire)
  (interact)
  (expect (said "pot of soup")))
