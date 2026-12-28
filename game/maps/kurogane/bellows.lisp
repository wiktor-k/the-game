; One of the girls at Kurogane's bellows: it's they who keep his fire hot.
; With him beaten she's bellows-still.lisp's. Property `rest`: how long she
; does between two pushes.
(on start
  (loop
    (stance attack)
    (wait 24)
    (stance stand)
    (wait prop:rest)))

(on interact
  (say "She doesn't look up. Push. Pull."))

(on cast scan
  (think "Push. Pull. If it goes out, he shouts. Push."))
