; Tests of ambush.lisp, included at its end.

(test "Hana chased by Kagemaru, fought off beside her; he takes the Amulet; she joins, once"
  (join rin)
  (give amulet)
  (set got-amulet)
  (wear amulet)
  (at 37 7)
  (press left 40)
  (interact)
  (expect (said "Leave her"))
  (expect (up fight))
  (shot battle)
  (fight win)
  (expect (said "Where does a boy get that"))
  (expect (said "took the Amulet"))
  (expect (said "I'm Hana"))
  (expect (not (has amulet)))
  (expect amulet-stolen)
  (expect (and (in-party hana) ambush-done))
  (expect (goal "Hana's plea"))
  (press right 40)
  (press left 40)
  (interact)
  (expect (not (said "footsteps"))))

(test "losing to him is the end"
  (join rin)
  (at 37 7)
  (press left 40)
  (interact)
  (fight lose)
  (expect (up save)))

(test "walking on high up"
  (join rin)
  (at 37 5)
  (press left 40)
  (interact)
  (expect (said "footsteps"))
  (expect (up fight)))

(test "walking on low down"
  (join rin)
  (at 37 8)
  (press left 40)
  (interact)
  (expect (said "footsteps"))
  (expect (up fight)))
