; The strong room's door, the third warehouse's: a keypad, its code only old
; Isao's to know, and his parrot's (parrot.lisp). It opens from inside too.
(on interact
  (code "The strong room. The code?"
    ((down down up left a)
      (sound door)
      (set shio-vault-open)
      (say "Clunk. The door swings open."))
    (else (say "It won't open."))))

(test "opened with what the parrot says"
  (at strong-room)
  (interact)
  (enter (up up up up up))
  (expect (not shio-vault-open))
  (interact)
  (enter (down down up left a))
  (expect shio-vault-open)
  (press up 40)
  (wait 40)
  (expect (on-map shio-store3)))
