; A seller of apples.
(const wares "Wares")
(const leave "Leave")

(on interact
  (once met-rin (say "Rin sent you?" "Rin: I did!"))
  (ask "Well?"
    ("{wares}" (say "Apples!") (give apple))
    ("{leave}")))

(include "seller.test.lisp")
