; The cave's other mailbox (see clearing-cards.lisp), the same code:
; scrolls for next to nothing.
(on interact "open"
  (code "SHOP, it says. The code?"
    ((up up down down x)
      (shop (call-scroll 1) (card-scroll 1) (scan-scroll 1) (empty-scroll 1) (haste-scroll 1) (mirror-scroll 1)
            (sap-scroll 1) (still-scroll 1)))
    (else (say "Nothing clicks."))))

(test "each opens by the code"
  (join hana)
  (at clearing-cards)
  (interact)
  (shot clearing-cave)
  (enter (up up down down a))
  (expect (said "Nothing clicks"))
  (interact)
  (enter (up up down down x))
  (expect (and (has card-case) (has-card flam-card) (has-card cyclops-card)))
  (at clearing-shop)
  (interact)
  (enter (up up down down x))
  (expect (sells call-scroll)))

(test "Call mastered and the cards to call by, to play on from"
  (join rin)
  (join hana)
  (master call hana)
  (at clearing-cards)
  (interact)
  (enter (up up down down x))
  (expect (has-card cyclops-card)))
