; Mogu, the Burrow's Mole's sister, behind the Low Tide's counter: her
; prices are in Scales, the snake's money.
(on interact
  (face player)
  (one-of
    (say "Mogu: So my brother's stage has standards after all.")
    (say "Mogu: No gold down here. It rusts. No, it doesn't. I just don't like it."))
  (shop-scales (calamari 4) (takoyaki 8) (spring-water 10) (haste-scroll 45) (petal-scroll 60)))

(on cast scan
  (think "He digs right past my door, and never knocks."))

(test "for Scales, not gold"
  (give-money 500)
  (interact)
  (expect (sells calamari))
  (press a)
  (press a)
  (press b)
  (expect (not (up shop)))
  (expect (not (has calamari)))
  (give (scale 4))
  (interact)
  (press a)
  (press a)
  (press b)
  (expect (not (up shop)))
  (expect (= (count calamari) 1))
  (expect (= (count scale) 0))
  (expect (= (money) 500)))
