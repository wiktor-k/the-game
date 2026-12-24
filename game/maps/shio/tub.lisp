; Nori's tub of fish, getting warm: Ice on it, and there's a fish from him
; (nori.lisp), once a day.
(on interact
  (unless (can-cast ice)
    (say "Nori's best, going warm. They've started to look at each other."))
  (take-spell))
(on cast ice
  (tomorrow shio-iced)
  (trigger iced))
(on cast else)

(test "Ice on it, for a fish a day"
  (at tub)
  (interact)
  (expect (said "going warm"))
  (learn ice)
  (at tub)
  (cast ice)
  (shot shio-iced)
  (expect (said "Take one"))
  (expect (= (count fish) 1))
  (at iced-tub)
  (interact)
  (expect (said "relieved")))
