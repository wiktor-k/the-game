; The Burrow's musician: plays all the time; a song on request.
(on start
  (loop
    (notes)
    (wait 40)))
(on interact
  (face player)
  ; Once: his old flute, and the Lullaby on it.
  (unless song:lullaby
    (say "Kappa: You've got a listening face. Ever played?")
    (unless (has pan-flute)
      (give pan-flute)
      (say "Kappa: Here, my old flute. Seven reeds, a note on each button but B."))
    (say "Kappa: Now, the Lullaby. Slow, like this: A, up, right. A, up, right.")
    (teach-song lullaby)
    (say "Kappa: Play it near something mean, and watch it nod off.")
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
