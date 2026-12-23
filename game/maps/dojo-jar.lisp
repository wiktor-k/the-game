; The bin in the dojo: Rin's own card, once there are the Cards to keep it.
(on interact
  (if dojo-jar
    (say "An empty bin.")
    (if (has card-case)
      (do
        (say "Rin's own card, in the bin. She won't miss it.")
        (set dojo-jar)
        (give rin-card))
      (say "Huh? Just a card in the bin."))))

(test "Rin's card waits for the Cards"
  (walk-to jar)
  (interact)
  (expect (said "Just a card"))
  (give card-case)
  (walk-to jar)
  (interact)
  (expect (said "Rin's own card"))
  (expect dojo-jar)
  (walk-to jar)
  (interact)
  (expect (said "empty")))
