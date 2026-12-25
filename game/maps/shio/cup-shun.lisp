; Shun at Ran's, there while the Shio Cup is on (ran.lisp): up to the table
; for his game, then back to the side.
(on event shun-up
  (walk left 2)
  (face down)
  (set here:shun-at-table)
  (say "Shun: Me first!"))

(on event cup-back
  (when here:shun-at-table
    (clear here:shun-at-table)
    (walk right 2)
    (face left)))

(include "cup-guest.lisp")
