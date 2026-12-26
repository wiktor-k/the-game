; The sailors' mailbox at the head of the first pier: a drawer each for three
; of Shio, a code each on the keypad, something else in it every day. Whose
; they are says where to find the codes: old Uta hums his (uta.lisp), the
; crab on the beach walks it (crab.lisp), and the sailor asleep beside the
; mailbox mumbles it (dozer.lisp).
(const musician "Musician's")
(const crab "Crab's")
(const sailor "Sailor's")
(const empty "Empty. Till tomorrow.")
(const wrong "Nothing clicks.")

(on interact "open"
  (ask "Which mailbox?"
    ("{musician}"
      (code "The musician's code?"
        ((a a x a right)
          (if tomorrow:mailbox-musician
            (say "{empty}")
            (once tomorrow:mailbox-musician
              (sound door)
              (one-of (give apple) (give cookie) (give onigiri) (give yakitori)))))
        (else (say "{wrong}"))))
    ("{crab}"
      (code "The crab's code?"
        ((up left left down left)
          (if tomorrow:mailbox-crab
            (say "{empty}")
            (once tomorrow:mailbox-crab
              (sound door)
              (one-of (give (worms 3)) (give turnip-seeds) (give carrot-seeds) (give cabbage-seeds)))))
        (else (say "{wrong}"))))
    ("{sailor}"
      (code "The sailor's code?"
        ((x down down y left)
          (if tomorrow:mailbox-sailor
            (say "{empty}")
            (once tomorrow:mailbox-sailor
              (sound door)
              (one-of (give smoke-bomb) (give spring-water) (give heal-scroll)))))
        (else (say "{wrong}"))))
    (else)))

(test "each drawer once a day, by its own code"
  (join rin)
  (join hana)
  (at mailbox)
  (interact)
  (shot mailbox)
  (answer "{crab}")
  (shot mailbox-keys)
  (enter (a a x a right))
  (expect (said "{wrong}"))
  (interact)
  (answer "{musician}")
  (enter (a a x a right))
  (expect tomorrow:mailbox-musician)
  (interact)
  (answer "{musician}")
  (enter (a a x a right))
  (expect (said "{empty}"))
  (interact)
  (answer "{crab}")
  (enter (up left left down left))
  (expect tomorrow:mailbox-crab)
  (interact)
  (answer "{sailor}")
  (enter (x down down y left))
  (expect tomorrow:mailbox-sailor)
  (sleep)
  (expect (not tomorrow:mailbox-musician)))
