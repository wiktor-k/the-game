; The cave's other mailbox (see clearing-cards.lisp), the same code:
; scrolls and weapons for next to nothing; and as no shop sells those with
; scrolls burned in, one each of them.
(on interact "open"
  (code "SHOP, it says. The code?"
    ((up up down down x)
      (ask "Which drawer?"
        ("Scrolls"
          (shop (call-scroll 1) (card-scroll 1) (scan-scroll 1) (empty-scroll 1) (haste-scroll 1) (mirror-scroll 1)
                (sap-scroll 1) (still-scroll 1)))
        ("Weapons"
          (shop (katana 1) (big-sword 1) (dojo-blade 1) (sword 1) (harpoon 1) (bo-staff 1)
                (flam-katana 1) (kagutsuchi 1) (ink-harpoon 1) (akkorokamui 1) (snake-sword 1) (orochi 1)
                (bat-ninjaku 1) (nobusuma 1) (skull-blade 1) (gashadokuro 1)))
        ("With scrolls" (give study-tome prayer-wand lotus-wand night-fang thorn-blade wasp-sai leech-lance))))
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
  (answer "Scrolls")
  (expect (sells call-scroll))
  (press b)
  (interact)
  (enter (up up down down x))
  (answer "Weapons")
  (expect (sells orochi))
  (press b)
  (interact)
  (enter (up up down down x))
  (answer "With scrolls")
  (expect (has lotus-wand)))

(test "Call mastered and the cards to call by, to play on from"
  (join rin)
  (join hana)
  (master call hana)
  (at clearing-cards)
  (interact)
  (enter (up up down down x))
  (expect (has-card cyclops-card)))
