; The sailors' mailbox at the head of the first pier: a keypad, and a small
; drawer for each of three codes, something else in it every day. The codes
; are about: a shanty (bosun.lisp), a crab (crab.lisp), and someone asleep
; (dozer.lisp).
(const empty "Empty. Till tomorrow.")

(on interact "open"
  (code "The sailors' mailbox. Three drawers."
    ((a a x a right)
      (if tomorrow:mailbox-top
        (say "{empty}")
        (once tomorrow:mailbox-top
          (sound door)
          (one-of (give apple) (give cookie) (give onigiri) (give yakitori)))))
    ((up left left down left)
      (if tomorrow:mailbox-middle
        (say "{empty}")
        (once tomorrow:mailbox-middle
          (sound door)
          (one-of (give (worms 3)) (give turnip-seeds) (give carrot-seeds) (give cabbage-seeds)))))
    ((x down down y left)
      (if tomorrow:mailbox-bottom
        (say "{empty}")
        (once tomorrow:mailbox-bottom
          (sound door)
          (one-of (give smoke-bomb) (give spring-water) (give heal-scroll)))))
    (else (say "Nothing clicks."))))

(test "each drawer once a day, and the keypad always"
  (at mailbox)
  (shot mailbox)
  (interact)
  (enter (a a a a a))
  (expect (said "Nothing"))
  (interact)
  (enter (a a x a right))
  (expect tomorrow:mailbox-top)
  (interact)
  (shot mailbox-keys)
  (enter (a a x a right))
  (expect (said "{empty}"))
  (interact)
  (enter (up left left down left))
  (expect tomorrow:mailbox-middle)
  (interact)
  (enter (x down down y left))
  (expect tomorrow:mailbox-bottom)
  (sleep)
  (expect (not tomorrow:mailbox-top))
  (at mailbox)
  (interact)
  (enter (a a x a right))
  (expect tomorrow:mailbox-top))
