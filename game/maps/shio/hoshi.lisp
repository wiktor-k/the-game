; Hoshi, who watches the stars, and one light that isn't one, in the
; Kamome while it's light. He knows what a ring of stones means, there's one
; by the tavern: something in it that only Scan★ shows.
(on interact
  (face player)
  ; What's going round, once a visit.
  (when (and (and met-hoshi shio-lamp-lit) (not here:hoshi-news))
    (set here:hoshi-news)
    (say "Misaki's lit, and I've lost eleven stars. They're still there. I checked my notes.")
    (end))
  (unless met-hoshi
    (set met-hoshi)
    (say "Stones in a ring, and nothing in the middle? Then you're not looking properly."
         "There's one right outside. I can't scan. I only count.")
    (end))
  (one-of
    (say "Stones in a ring? Look with more than eyes.")
    (say "There's a light in the cliff at night. It isn't a star: stars don't swear when they stub a toe.")
    (say "I've counted the stars twice. I got two answers.")))

(on cast scan
  (think "That one moved. ...No. I moved."))

(test "the ring by the tavern: a chest in it, with Scan★"
  (interact)
  (expect (said "in a ring"))
  (learn scan)
  (master scan)
  (warp shiohama tavern-1)
  (walk-to 3 30)
  (cast scan-star)
  (walk-to 4 29)
  (press up 10)
  (interact)
  (expect (has coral-ring)))
