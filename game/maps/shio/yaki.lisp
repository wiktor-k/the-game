; Yaki, the Refiner: bad gear taken apart, its two scrolls given back whole.
(on interact
  (face player)
  (say "Half good, half bad? I melt out the quarrel.")
  (refine (else (say "Nothing odd on you? Come back when there is.") (end)))
  (say "There. Two scrolls, as good as new. The rest pays Hoto."))

(on cast scan
  (think "Hoto sneezed in the last one. They'll never know."))

(test "bad gear into two scrolls"
  (give iron-anklet)
  (at Yaki)
  (interact)
  (pick iron-anklet)
  (expect (said "as good as new"))
  (expect (and (has wall-scroll) (has sloth-scroll) (not (has iron-anklet))))
  (at Yaki)
  (interact)
  (press b)
  (interact)
  (expect (said "Nothing odd")))
