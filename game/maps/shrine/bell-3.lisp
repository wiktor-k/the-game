; The bell on the left, the last; see bell-1.lisp.
(on interact "ring"
  (hum (down))
  (when (and here:bell-1 here:bell-2) (trigger bells-rung))
  (clear here:bell-1)
  (clear here:bell-2))
(on event ring-3 (hum (down)))
