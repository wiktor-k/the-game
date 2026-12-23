; The fisher by the river, starving: her rod for any food, then worms for
; sale, and a warm stew wanted.
(on interact
  (face player)
  (if fed-fisher
    (do
      ; An errand: a warm stew, for gold.
      (unless errand-stew
        (if (has veggie-stew)
          (ask "Is that veggie stew? It smells like home... Could I have it?"
            ("Here you go."
              (take veggie-stew)
              (set errand-stew)
              (say "Warm at last! Here, for your trouble.")
              (give-money 150))
            ("Not today."))
          (unless asked-stew
            (set asked-stew)
            (say "What I'd give for a warm veggie stew, out here on the cold bank..."))))
      (if (has silver-cup)
        (say "Any luck? Try the pond too.")
        (say "Something shiny glints down there. Maybe you'll hook it!"))
      (say "Need worms? I dig them up fresh.")
      (shop worms))
    (do
      (say "Shh, the fish are... oh, who am I kidding."
           "Not a single bite in three days. I'm starving!")
      (ask "Got anything to eat?"
        ("Yes"
          (pick-item "Give what?"
            (food
              (take picked)
              (say "Mmm! I feel alive again. Thank you!"
                   "Here, take my rod. I've had enough fishing for a while.")
              (give fishing-rod)
              (give worms 10)
              (say "Face the water and press A. When the float dips, pull, quick!"
                   "A worm a cast. When they run out, I've got more.")
              (set fed-fisher))))
        ("No" (say "Oh... I'll just sit here and starve, then.")))))
  (face down))

(test "her rod for any food"
  (give apple)
  (give permit)
  (at fisher)
  (interact)
  (expect (said "starving"))
  (answer "Yes")
  (press a)
  (interact)
  (expect (and (has fishing-rod) (has worms 10) (not (has apple)) (has permit)))
  (at fisher)
  (interact)
  (expect (said "shiny")))
