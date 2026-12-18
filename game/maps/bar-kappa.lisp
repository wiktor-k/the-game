; The Burrow's musician: plays all the time; a song on request.
(on start
  (loop
    (notes)
    (wait 40)))
(on interact
  (face player)
  (ask "Kappa: A song for you? Something sad, or something happy?"
    ("Sad"
      (music "7 - Sad Theme")
      (emote sad)
      (say "Kappa: Slow, then. For rainy days."))
    ("Happy"
      (music "20 - Good Time")
      (emote grin)
      (say "Kappa: Quick, then! Tap along."))
    ("Nothing"
      (music)
      (say "Kappa: My own tune, then."))))

(on cast scan
  (think "Seven notes would do for any tune. Nobody ever asks for the lullaby, though."))
