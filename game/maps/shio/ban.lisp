; Ban, cooking noodles in his own kitchen, for sale; and the roof, which
; people walk on (a ladder outside, a chest up there).
(on interact
  (face player)
  (one-of
    (say "Footsteps on my roof again! That ladder's for the tiles, not for sightseeing.")
    (say "Sit, sit. Noodles. No, I didn't ask."))
  (shop noodles onigiri))

(test "up the ladder, and over the roofs to a chest"
  (join rin)
  (warp shiohama noodles-1)
  (wait 40)
  (at 15 18)
  (press up 70)
  (press right 200)
  (shot shio-roofs)
  (at 25 14)
  (press right 10)
  (interact)
  (expect (has sword)))
