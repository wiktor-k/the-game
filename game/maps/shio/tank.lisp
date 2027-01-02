; The fish tank below the Hayate's deck: what the Fishing Log says was caught
; swims in it (tank-fish.lisp).
(on interact "look"
  (if (or (caught fish) (caught trout) (caught carp) (caught sea-bream) (caught swordfish) (caught flounder)
          (caught lantern-eel) (caught flying-fish))
    (say "Somebody in there looks back at you.")
    (say "Water, a stone, some weed. Nobody home.")))

(test "nobody in it, before anything's caught"
  (interact)
  (expect (said "Nobody home"))
  (shot tank-empty))
