; The Hayate's bosun, waiting for wind. The shanty he hums over the ropes
; opens the mailbox's top drawer (mailbox.lisp).
(on start
  (loop
    (one-of (wait 240) (wait 420))
    (hum (a a x a right))
    (hint code a a x a right)))

(on interact
  (face player)
  (if (and shio-lamp-lit (not here:bosun-news))
    (do
      (set here:bosun-news)
      (say "Captain saw the lamp and had us coil every rope. Twice."))
    (say "Captain says wait. We wait very well by now.")))

(on cast scan
  (one-of
    (think "The captain says good morning to the barnacles. By name.")
    (think "Can't fetch my letters without humming it any more.")))
