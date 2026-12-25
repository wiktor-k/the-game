; Kappei at Ran's, there while the Shio Cup is on (ran.lisp): up to the
; table for his game, then back to the side.
(on event kappei-up
  (walk right 2)
  (face down)
  (set here:kappei-at-table)
  (say "Kappei: Glub. My turn."))

(on event cup-back
  (when here:kappei-at-table
    (clear here:kappei-at-table)
    (walk left 2)
    (face right)))

(include "cup-guest.lisp")
