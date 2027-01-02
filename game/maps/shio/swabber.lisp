; The slime that came out of a barrel (stowaway.lisp) and swabs the Hayate's
; deck. It's wetter after it than before; the hand has noticed (hand.lisp).
(on event out
  (hop)
  (say "Blop!"))

(on start
  (loop
    (wander 2)
    (one-of (wait 30) (wait 90))))

(on interact
  (face player)
  (emote smile)
  (say "Blop."))

(on cast scan
  (think "Swab. Swab. This is the best barrel I ever had."))
