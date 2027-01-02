; Dashi, the cook of Grod's noodle shop: one dish a day, whatever anyone
; wishes. Her stove's there for who has a cookbook (pot.lisp).
(const noodles-day "Dashi: Noodles today.")
(const soba-day "Dashi: Kelp soba today.")
(const udon-day "Dashi: Curry udon today. Eat slowly.")

(on interact
  (face player)
  (unless here:dashi-rule
    (set here:dashi-rule)
    (say "Dashi: One dish a day. I don't do wishes."))
  (if (= (% (day) 3) 0)
    (do (say "{noodles-day}") (shop noodles))
    (if (= (% (day) 3) 1)
      (do (say "{soba-day}") (shop kelp-soba))
      (do (say "{udon-day}") (shop curry-udon))))
  (when (and (has cookbook) (not here:dashi-stove))
    (set here:dashi-stove)
    (say "Dashi: Not what you wanted? Stove's there.")))

(on cast scan
  (think "Tomorrow, soup. No. Yes. ...No."))

(test "another dish each day, and the stove for who has a cookbook"
  (interact)
  (expect (said "I don't do wishes"))
  (shot grod-noodles)
  (press b)
  (expect (not (said "Stove's there")))
  (give cookbook onigiri fish)
  (set cooked:sushi)
  (sleep)
  (at Dashi)
  (interact)
  (press b)
  (expect (said "Stove's there"))
  (interact)
  (at stove)
  (interact)
  (pick sushi)
  (expect (has sushi)))
