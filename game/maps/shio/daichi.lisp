; Daichi, at Shiohama's gate. The soup Ben's wife sent the shrine came to
; him, the wrong way: over to Tome (shrine/tome.lisp), then the pot back to
; her (village/bens-wife.lisp).
(on interact
  (face player)
  (when (and shrine-sumire (not soup-sent))
    (say "A pot of soup came by, for the lotus shrine, all the way from Hinoki. Wrong road! I kept it warm. I had one spoon.")
    (set soup-sent)
    (give soup-pot)
    (errand soup "The soup pot" soup-pot "To the shrine, while it's warm.")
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
  (press down 40)
  (press a)
  (expect (on-map shiohama)))

(test "in at one door, out at the other"
  (warp shiohama noodles-1)
  (exit up)
  (expect (on-map shio-noodles))
  (warp shio-noodles entrance-2)
  (exit down)
  (expect (on-map shiohama))
  (at noodles-2)
  (exit up)
  (expect (on-map shio-noodles)))

(test "the soup from Hinoki, once the shrine's cared for"
  (interact)
  (expect (said "Welcome"))
  (set shrine-sumire)
  (interact)
  (expect (said "pot of soup"))
  (expect (has soup-pot))
  (expect (errand soup))
  (interact)
  (expect (not (said "pot of soup"))))
