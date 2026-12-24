; The Low Tide's keeper, at its door in the smugglers' way: in with a
; member's card, the Burrow's Mole's to give (bar-keeper.lisp); kept, and
; from then on he stands aside.
(on interact
  (face player)
  (say "Members only. Card?")
  (pick-item "Show what?"
    (club-card
      (say "From my cousin's stage? Then you can play. In, in. Mind the wet.")
      (sound door)
      (set shio-club-open)
      (done club))
    (else (say "No card, no tide."))))

(on cast scan
  (think "I can't read. It's how the card smells."))

(test "in only with the card, which stays"
  (no-monsters)
  (at Keeper)
  (interact)
  (press b)
  (interact)
  (expect (said "No card, no tide"))
  (give club-card)
  (at Keeper)
  (interact)
  (pick club-card)
  (expect (and shio-club-open (has club-card)))
  (at 8 5)
  (exit up)
  (expect (on-map shio-club)))
