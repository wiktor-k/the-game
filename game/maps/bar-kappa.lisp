; The Burrow's musician: plays all the time; a song on request.
(on start
  (loop
    (notes)
    (wait 40)))
(on interact
  (face player)
  ; His old flute, once, and the Lullaby on it, till it's played right.
  (unless (knows-song lullaby)
    (unless (has pan-flute)
      (say "Kappa: You've got a listening face. Here, my old flute.")
      (give pan-flute))
    (say "Kappa: The Lullaby. Play it after me.")
    (teach-song lullaby)
    (if (knows-song lullaby)
      (say "Kappa: Play it near something mean, and watch it nod off.")
      (say "Kappa: Not quite. Again whenever you like."))
    (end))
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
  (think "Funny how every tune there is fits on seven reeds."))
