; The guard at the mine's door: in only with the elder's permit, which he
; keeps; then he stands aside for good (guard-aside.lisp).
(on interact
  (face player)
  (say "Halt! Entry to the mine requires the elder's permit. Show me the Permit.")
  (pick-item "Show what?"
    (permit
      (take permit)
      (say "A permit from the elder. Everything's in order; I'll keep this."
           "Mind the bats down there.")
      (walk left 1)
      (face right)
      (set guard-moved))))

(test "in only with the permit, which he keeps"
  (at guard)
  (talk)
  (expect (said "Permit"))
  (press b)
  (expect (not guard-moved))
  (give permit)
  (at guard)
  (talk)
  (press a)
  (talk)
  (expect (and guard-moved (not (has permit))))
  (press up 40)
  (wait 40)
  (expect (on-map cave)))
