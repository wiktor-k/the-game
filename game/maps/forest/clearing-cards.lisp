; A mailbox in a cave behind the water of a clearing nothing points to, for
; trying things out: this one has cards to call by, and those one of a kind
; that Call★ wakes, any that aren't in the Cards. No one tells the code
; (world.lisp allows it).
(on interact "open"
  (code "CARDS, it says. The code?"
    ((up up down down x)
      (sound door)
      (unless (has card-case) (give card-case))
      (give (flam-card 3) (octopus-card 3) (gold-slime-card 3) (slime-card 3) (gold-turnip-card 4))
      (unless (has-card zero-card) (give zero-card))
      (unless (has-card bear-card) (give bear-card))
      (unless (has-card master-card) (give master-card))
      (unless (has-card guard-card) (give guard-card))
      (unless (has-card cyclops-card) (give cyclops-card)))
    (else (say "Nothing clicks."))))
