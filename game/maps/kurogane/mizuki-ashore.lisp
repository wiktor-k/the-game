; Mizuki on Kurogane's pier, by the Hayate: back to Shio whenever asked,
; or wherever the player steers (shio/hayate-back.lisp).
(on interact
  (face player)
  (ask "Back to Shio?"
    ("Yes"
      (ask "Want to steer?"
        ("Yes" (set steering))
        ("No"))
      (set sailing-back)
      (warp overworld kurogane))
    ("No"))
  (face up))

(on cast scan
  (think "No black sail. Coal on the water, though. She was here."))

(test "back to Shio, on deck, whenever asked"
  (interact)
  (shot kurogane-pier)
  (answer "Yes")
  (answer "No")
  (expect (on-map shio-ship))
  (expect (not sailing-back)))

(test "or at the helm"
  (interact)
  (answer "Yes")
  (answer "Yes")
  (expect (on-map overworld))
  (expect steering))
