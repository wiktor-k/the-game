; Genzo beside the mine, having stepped aside (headman.lisp); with his
; daughter back, he tells who woke what's down there.
(on interact
  (face player)
  (if akane-saved
    (if black-ship-told
      (say "Genzo: I've burnt the straws.")
      (do
        (set black-ship-told)
        (say "Genzo: Five moons ago a black ship came for iron. A polite man, no longer young."
          "Genzo: He went down alone. He bowed to me when he came up. It's rung down there ever since."
          "Genzo: He took his iron to Tsukishiro.")
        (goal "The black ship" "On to Tsukishiro, with its iron.")))
    (say "Genzo: So it could just be said."))
  (face down))

(on cast scan
  (if akane-saved
    (think "She lets me hold her hand. I don't know why she does.")
    (think "Sayo. Sayo. Sayo.")))

(test "the black ship, once his daughter's back"
  (set mine-open)
  (at Genzo-aside)
  (interact)
  (expect (said "just be said"))
  (set akane-saved)
  (interact)
  (expect (said "A polite man"))
  (expect (goal "The black ship"))
  (interact)
  (expect (said "burnt the straws")))
