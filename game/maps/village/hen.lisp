(on start
  (loop
    (wander 2)
    (one-of (wait 20) (wait 50) (wait 90))))

(include "chicken.lisp")

(test "fed a worm, an egg by the morning, one a day"
  (seed 2)
  (give (worms 10))
  (at hen)
  (interact)
  (answer "{here-you-go}")
  (at hen)
  (interact)
  (expect (said "tomorrow"))
  (expect (has worms 9))
  (expect (not (has worms 10)))
  (sleep)
  (at egg)
  (interact)
  (expect (said "fresh egg"))
  (expect (has egg)))
