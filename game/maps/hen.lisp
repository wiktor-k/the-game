(on start
  (loop
    (wander 2)
    (one-of (wait 20) (wait 50) (wait 90))))

(include "chicken.lisp")
