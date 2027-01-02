; Kugi, Tetsu's helper, before his forge in Grod, shut: Tetsu's a slime, one of
; those under the stone bear. Spring Water brings him back (tetsu-slime.lisp);
; from then on Kugi's in the forge with him (kugi-in.lisp).
(on interact
  (face player)
  (unless tetsu-told
    (lock)
    (say "Kugi: Tetsu? He's out. He's... a slime.")
    (emote dots)
    (wait 60)
    (say "Kugi: A polite man came, about some gate. He asked Tetsu twice. Then, blop.")
    (say "Kugi: Spring Water brings him back. I tried! But they all look the same down there, and one's a KING.")
    (say "Kugi: {highlight Over the bridge, the stone bear. Knock at its feet.} He's the green one. He'll be cross.")
    (set tetsu-told)
    (goal "A green slime" "Tetsu, under the stone bear.")
    (give spring-water)
    (end))
  (if (has spring-water)
    (say "Kugi: Over the bridge, the stone bear. Knock at its feet. He's the green one.")
    (say "Kugi: No water left? That KING sits on a spring, if you ask me.")))

(on cast scan
  (think "If he stays a slime, is the forge mine? ...No. Bad Kugi."))

(test "what became of Tetsu, and the water for it"
  (interact)
  (expect (said "a slime"))
  (expect (said "Knock at its feet"))
  (expect (has spring-water))
  (expect (goal "A green slime"))
  (shot grod-kugi)
  (interact)
  (expect (said "the green one"))
  (expect (= (count spring-water) 1)))
