; The cave's third mailbox, the same code: what helps trying things out. Any
; flag set or cleared, to play something over; and the medal that goes back to
; any stone frog met.
(on interact "open"
  (code "TOOLS, it says. The code?"
    ((up up down down x)
      (loop
        (ask "Which drawer?"
          ("Flags" (flags))
          ("Frog Medal" (unless (has frog-medal) (give frog-medal)))
          ("Nothing" (break)))))
    (else (say "Nothing clicks."))))

(test "a flag set and cleared, and back to a frog by the medal"
  (interact)
  (enter (up up down down x))
  (answer "Flags")
  (expect (up list))
  (shot flags)
  (press b)
  (answer "Frog Medal")
  (expect (has frog-medal))
  (answer "Nothing")
  (at 6 5)
  (press up 4)
  (interact)
  (answer "Nothing")
  (press x)
  (press a)
  (expect (up list))
  (shot frogs)
  (press a)
  (expect (on-map clearing-cave)))
