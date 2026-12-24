; The bell on the right, the second; see bell-1.lisp.
(on interact "ring"
  (hum (right))
  (if (and here:bell-1 (not here:bell-2))
    (set here:bell-2)
    (do (clear here:bell-1) (clear here:bell-2))))
(on event ring-2 (hum (right)))
