; The hermit, in the way up by his pond, till he's had the party take a scroll
; apart: he gives them the Runes, and one of his own to start with. Who he is
; shows in the water, and nobody says so.
(on interact
  (face player)
  (unless hermit-met
    (say "Hermit: You climb the way you read. Straight past everything."
      "Hermit: Here, two of mine. Look at one closely. Then take it apart.")
    (set hermit-met)
    (unless (has runes) (give runes))
    (give fire-scroll)
    (give rock-scroll)
    (errand hermit "One scroll" fire-scroll "In the bag: look, and take it apart.")
    (face down)
    (end))
  (unless (has (kind rune))
    (one-of
      (say "Hermit: Still in one piece? It's in your bag. LOOK at it.")
      (say "Hermit: Any scroll will do. They all come apart."))
    (face down)
    (end))
  (say "Hermit: There. All it ever said was one thing. Now it's up to you."
    "Hermit: Lay them on a blade. See what it answers.")
  (done hermit)
  (walk right 2)
  (face down)
  (wait 40)
  (say "Hermit: Up there? That's the Tengu's wind. It never moves HIM. So strong. And handsome, they say.")
  (set tengu-lesson))

(on cast scan
  (think "Don't look at the water. Don't look at the water."))

(test "his scroll taken apart, and he's out of the way"
  (at 8 4)
  (press right)
  (interact)
  (expect (and (has runes) (has fire-scroll)))
  (expect (errand hermit))
  (interact)
  (expect (said "Hermit"))
  (shot hermit)
  ; The journal first, with the errand.
  (press x)
  (press x)
  (press x)
  (press y)
  (press a)
  (press up)
  (press a)
  (press x)
  (expect (and (has rune-rt) (not (has fire-scroll))))
  (interact)
  (expect (said "handsome"))
  (expect tengu-lesson)
  (expect (done hermit))
  (walk-to 9 3)
  (exit up)
  (expect (on-map kuro-summit)))

(test "the Tengu's in the water"
  (at 8 4)
  (shot hermit-pond))
