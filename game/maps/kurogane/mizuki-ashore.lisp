; Mizuki on Kurogane's pier, by the Hayate: back to Shio whenever asked
; (shio/hayate-back.lisp).
(on interact
  (face player)
  (ask "Back to Shio?"
    ("Yes" (set sailing-back) (warp overworld kurogane))
    ("No"))
  (face up))

(on cast scan
  (think "No black sail. Coal on the water, though. She was here."))

(test "back to Shio, on deck, whenever asked"
  (interact)
  (shot kurogane-pier)
  (answer "Yes")
  (expect (on-map shio-ship))
  (expect (not sailing-back)))
