; Mizuki on Kurogane's pier, by the Hayate: back to Shio whenever asked,
; or wherever the player steers (shio/hayate-back.lisp). She doesn't leave
; the pier: the first straw was hers, and she sailed.
(on interact
  (face player)
  (when (and akane-gone (not akane-saved) (not here:mizuki-told))
    (set here:mizuki-told)
    (say "I was born here. The first short straw was mine. I had a ship. Sayo hadn't."
      "Don't look at me. Go down there."))
  (when (and kurogane-home (not mizuki-waved))
    (set mizuki-waved)
    (say "Sayo waved. ...I waved back."))
  (ask "Back to Shio?"
    ("Yes"
      (ask "Want to steer?"
        ("Yes" (set steering))
        ("No"))
      (set sailing-back)
      (clear mizuki-ashore)
      (warp overworld kurogane))
    ("No"))
  (face up))

(on cast scan
  (if akane-saved
    (think "Home. I might even walk up to the houses. Tomorrow.")
    (if akane-gone
      (think "Five moons I've sailed everywhere but here.")
      (think "No black sail. Coal on the water, though. She was here."))))

(test "back to Shio, on deck, whenever asked"
  (interact)
  (shot kurogane-pier)
  (answer "Yes")
  (answer "No")
  (expect (on-map shio-ship))
  (expect (not sailing-back)))

(test "aboard without her, and off at the same pier; in Shio, at Shio's"
  (set hayate-paid)
  (at 22 12)
  (exit down)
  (expect (on-map shio-ship))
  (expect mizuki-ashore)
  (shot hayate-kurogane)
  (exit down)
  (expect (on-map kurogane))
  (at Mizuki)
  (interact)
  (answer "Yes")
  (answer "No")
  (expect (on-map shio-ship))
  (expect (not mizuki-ashore))
  (at 9 8)
  (exit down)
  (expect (on-map shiohama)))

(test "or at the helm"
  (interact)
  (answer "Yes")
  (answer "Yes")
  (expect (on-map overworld))
  (expect steering))

(test "why she stays on the pier"
  (set met-akane)
  (set akane-gone)
  (interact)
  (expect (said "straw was mine"))
  (answer "No")
  (set akane-saved)
  (set kurogane-home)
  (at Mizuki)
  (interact)
  (expect (said "waved back")))
