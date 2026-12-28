; One of the girls at Kurogane's bellows: it's they who keep his fire hot.
; He beaten, they stop; home once Akane's said so (hall.lisp).
(on start
  (unless kurogane-beaten
    (loop
      (stance attack)
      (wait 24)
      (stance stand)
      (wait prop:rest))))
(on event kurogane-fell
  (stance stand)
  (wait prop:rest)
  (emote gasp))

(on interact
  (if kurogane-beaten
    (do (face player) (emote smile))
    (say "She doesn't look up. Push. Pull.")))

(on cast scan
  (if kurogane-beaten
    (think "It's quiet. It's QUIET.")
    (think "Push. Pull. If it goes out, he shouts. Push.")))
