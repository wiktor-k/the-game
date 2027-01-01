; The cave's third mailbox, the same code: what helps trying things out. Any
; flag set or cleared, to play something over; the medal that goes back to any
; stone frog met; everyone's limit break, learnt and its gauge full, as often
; as it's opened; and the bosses, each back where they're met, by their flags
; and a warp there, the party rested.
(on interact "open"
  (code "TOOLS, it says. The code?"
    ((up up down down x)
      (loop
        (ask "Which drawer?"
          ("Flags" (flags))
          ("Frog Medal" (unless (has frog-medal) (give frog-medal)))
          ("Limits" (learn-limit hiro) (learn-limit rin) (learn-limit hana))
          ("Bosses" (trigger bosses) (end))
          (else (break)))))
    (else (say "Nothing clicks."))))

(on event bosses
  (ask "Which one?"
    ("Cyclops" (heal) (clear cyclops-beaten) (warp cave3 entrance))
    ; From the start: Hana joins them after, and he takes the Amulet again.
    ("Kagemaru"
      (heal)
      (leave hana)
      (join rin)
      (clear ambush-done)
      (clear amulet-stolen)
      (when (and got-amulet (not (has amulet))) (give amulet))
      (warp bridge entrance))
    ("Big slime" (heal) (clear slime) (warp grod-system-domow entrance))
    ; Akane there to see it, and to come home after.
    ("Kurogane"
      (heal)
      (join hana)
      (set mine-open)
      (set akane-gone)
      (clear akane-saved)
      (clear kurogane-beaten)
      (warp mine-4 entrance))
    (else)))

(test "a flag set and cleared, and back to a frog by the medal"
  (interact)
  (enter (up up down down x))
  (answer "Flags")
  (expect (up list))
  (shot flags)
  (press b)
  (answer "Frog Medal")
  (expect (has frog-medal))
  (answer "Limits")
  (press b)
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

(test "the Hero's limit break, on the Status tab"
  (interact)
  (enter (up up down down x))
  (answer "Limits")
  (press b)
  (press x)
  (press right)
  (press right)
  (shot limit-status))

(test "a boss beaten, there again"
  (set cyclops-beaten)
  (interact)
  (enter (up up down down x))
  (answer "Bosses")
  (answer "Cyclops")
  (expect (on-map cave3))
  (at 11 17)
  (press up 120)
  (expect (foes 3)))

(test "Kagemaru, with Hana chased by him again"
  (join hana)
  (set ambush-done)
  (interact)
  (enter (up up down down x))
  (answer "Bosses")
  (answer "Kagemaru")
  (expect (on-map bridge))
  (expect (not (in-party hana)))
  (press left 200)
  (expect (said "Somebody's running"))
  (interact)
  (expect (foes 1))
  (fight win)
  (expect (in-party hana)))

(test "Kurogane, with Akane at the bellows again"
  (set kurogane-beaten)
  (set akane-saved)
  (interact)
  (enter (up up down down x))
  (answer "Bosses")
  (answer "Kurogane")
  (expect (on-map mine-4))
  (press right 90)
  (interact)
  (expect (said "No, no, NO")))
