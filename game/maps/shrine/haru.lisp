; Haru, who tends the lotus: out cold till someone casts Care on him.
(on start
  (unless shrine-haru
    (stance down)
    (loop
      (one-of (wait 240) (wait 330) (wait 420))
      (when shrine-haru (break))
      (emote dizzy))))
(on interact
  (if shrine-haru
    (do
      (face player)
      (say "The roots are fine. Roots are stubborn."))
    (do
      (unless (can-cast heal) (say "He's cold, but breathing."))
      (take-spell))))
(on cast heal
  (when shrine-haru (emote smile) (end))
  (set shrine-haru)
  (stance stand)
  (face player)
  (emote dizzy)
  (wait 40)
  (say "Haru: The lotus shut before he came. An hour before. How did they know?"))
(on cast else)

; Soup, from Hinoki (tome.lisp).
(on event supper (when shrine-haru (emote love)))
