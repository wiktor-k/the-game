; One of the two at the counter of Grod's noodle shop: what became of the
; old village.
(on interact
  (face player)
  (if slime
    (say "Quiet in the old village, these nights. Somebody must have had a word with them.")
    (one-of
      (say "Careful. To the west is the old village. Nobody lives there now.")
      (say "We moved in a day. Pots, beds, doors. The bear wouldn't budge.")))
  (face up))

(on cast scan
  (think "If I eat slowly, it's tomorrow's dish."))
