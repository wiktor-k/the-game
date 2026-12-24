; Tests of seller.lisp, included at its end.

(test "an apple"
  (interact)
  (answer "{wares}")
  (expect (has apple)))

(test "nothing"
  (interact)
  (answer "{leave}")
  (expect (not (has apple))))
