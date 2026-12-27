; The Low Tide's door, in the smugglers' way, with a hole to peek through:
; another object, there while here:club-peek. In with a member's card, the
; Burrow's Mole's to give (bar-keeper.lisp); kept, and from then on the
; door's open (unless shio-club-open).
(on start
  ; Shut again, however the talk ended.
  (loop (until here:club-peek) (clear here:club-peek)))

(on interact "knock"
  (sound rock)
  (wait 30)
  (set here:club-peek)
  (say "Voice: Members only. Card?")
  (pick-item "Show what?"
    (club-card
      (say "Voice: From my cousin's stage? Then you can play. In, in. Mind the wet.")
      (clear here:club-peek)
      (sound door)
      (set shio-club-open)
      (done club))
    (else (say "Voice: No card, no tide."))))

(on cast scan
  (think "I can't read. It's how the card smells."))

(test "in only with the card, which stays"
  (no-monsters)
  (interact)
  (press b)
  (interact)
  (expect (said "No card, no tide"))
  (expect (not here:club-peek))
  (give club-card)
  (interact)
  (pick club-card)
  (expect (and shio-club-open (has club-card)))
  (exit up)
  (expect (on-map shio-club)))
