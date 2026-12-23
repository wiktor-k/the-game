; Daichi, at Shiohama's gate.
(on interact
  (face player)
  (if met-daichi
    (one-of
      (say "Nine years at this gate. You're the most that's ever happened.")
      (say "The guard in Hinoki has a mine. I have this road. It's a good road."))
    (do
      (set met-daichi)
      (say "Welcome to Shiohama! Just Shio, once you've had the noodles."
           "First thing you catch here goes to the frog. Ask anyone why. Everyone knows; nobody agrees."))))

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
  (wait 40)
  (shot shio-gate)
  (press up 60)
  (wait 40)
  (expect (on-map overworld))
  (press down 40)
  (wait 40)
  (expect (on-map shiohama)))

(test "in at one door, out at the other"
  (warp shiohama nori-1)
  (wait 40)
  (press up 30)
  (wait 40)
  (expect (on-map shio-nori))
  (warp shio-nori entrance-3)
  (wait 40)
  (press down 30)
  (wait 40)
  (expect (on-map shiohama))
  (at 12 33)
  (press up 40)
  (wait 40)
  (expect (on-map shio-nori)))
