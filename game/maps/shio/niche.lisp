; The place between the two torches, below the Hayate's deck: empty, till
; the stone frog Sumire gives (shrine/sumire.lisp) is put there.
(on interact "look"
  (unless (has stone-frog)
    (say "Two torches, and a place for something between them.")
    (end))
  (take stone-frog)
  (sound rock)
  (shake 20)
  (set frog-aboard)
  (say "Ribbit. Much better. A bag's no place to grow."
    "So that's the sea I hear. Ribbit. A pond with no manners."))

(test "empty, till Sumire's frog sits there; then it's a frog as any"
  (interact)
  (expect (said "Two torches"))
  (shot ship-niche)
  (give stone-frog)
  (interact)
  (expect (said "no manners"))
  (expect (not (has stone-frog)))
  (shot ship-frog)
  (interact)
  (answer "Save"))
