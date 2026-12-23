(on interact
  (face player)
  (lock)
  (if got-permit
    (do
      (unless (has gold-cup)
        (say "The Gold Cup lies at the bottom of the mine."))
      (say "What is it?")
      (pick-item "Show what?"
        ; Cards only with the Cards to play them.
        (silver-cup
          (if (has card-case)
            (do
              (say "The Silver Cup? Ha! You want a friendly game?")
              (cards elder (deck spider-card snake-card owl-card eye-card skull-card flam-card master-card elder-card cyclops-card) (skill 3) friendly)
              (if (won)
                (say "Not bad at all. Now bring me the Gold Cup, and we'll play for real.")
                (say "Practice makes perfect. Come back any time.")))
            (say "Yes, yes, the Silver Cup. we need the Gold one.")))
        (gold-cup
          (set brought-gold-cup)
          (say "The Gold Cup! The mine is ours again, thanks to you."
               "While you were down there, our workers cleared the fallen tree past the bridge.")
          (if (has card-case)
            (do
              (say "And now you've earned my trial: the hardest game of cards in the village.")
              (cards elder (deck spider-card snake-card owl-card eye-card skull-card flam-card master-card elder-card cyclops-card) (skill 3))
              (if (won)
                (say "Remarkable. I haven't lost like that in forty years.")
                (if (lost)
                  (say "Beat me in a rematch, and the card is yours again.")
                  (say "Another time, then. I'm not going anywhere."))))
            (say "Rest now, you've earned it."))
          (say "Your monther will certainly want to hear all about it."))))
    (do
      (unless asked-for-help
        (say "Ah, there you are. Sit, sit."
             "Monsters have crept into the old mine. More come out every night.")
        (ask "Will you help us?"
          ("Of course!")
          ("Do I have to?"
            (say "Ha! You'll help anyway, I can see it in your eyes.")))
        (set asked-for-help))
      (if (not (has silver-cup))
        (say "First, find the Silver Cup, our token of courage.")
        (if (not (in-party rin))
          (say "The Silver Cup! Splendid."
               "But it's dangerous to go alone. Take Rin with you.")
          (do
            (say "The Silver Cup, and Rin at your side. Very well."
                 "Here is a permit for the mine.")
            (give permit)
            (say "And take these, in case of trouble.")
            (give (smoke-bomb 3))
            (set got-permit)))))))

(test "help asked once, then a permit for the Silver Cup with Rin along"
  (at Elder)
  (interact)
  (expect (said "Monsters"))
  (answer "Of course!")
  (expect (said "find the Silver Cup"))
  (at Elder)
  (interact)
  (expect (not (said "Monsters")))
  (expect (not (has permit)))
  (give silver-cup)
  (at Elder)
  (interact)
  (expect (said "dangerous to go alone"))
  (expect (not (has permit)))
  (join rin)
  (at Elder)
  (interact)
  (expect (said "a permit for the mine"))
  (expect (and (has permit) (has smoke-bomb 3) (has silver-cup) got-permit)))

(test "shown the Silver Cup, a friendly game with the Cards"
  (set got-permit)
  (give silver-cup)
  (at Elder)
  (interact)
  (press a)
  (interact)
  (expect (said "Yes, yes"))
  (give card-case mouse-card slime-card larva-card mushroom-card bat-card)
  (at Elder)
  (interact)
  (press a)
  (interact)
  (expect (said "a friendly game?")))

(test "shown the Gold Cup, his trial"
  (set got-permit)
  (give silver-cup gold-cup card-case mouse-card slime-card larva-card mushroom-card bat-card)
  (at Elder)
  (interact)
  (press down)
  (press a)
  (interact)
  (expect (said "earned my trial")))

(test "the fallen tree on the forest trail, gone once the Gold Cup's brought"
  (map village)
  (at 12 26)
  (press left 240)
  (wait 40)
  (expect (on-map village))
  (at 12 25)
  (press left 240)
  (wait 40)
  (expect (on-map village))
  (set brought-gold-cup)
  (at 12 26)
  (press left 240)
  (wait 40)
  (expect (on-map forest))
  (press right 30)
  (wait 40)
  (expect (on-map village)))

(test "his door, a few steps off the path to the bridge, which crosses the river"
  (map village)
  (no-monsters)
  (at 13 18)
  (walk-to house-elder-door)
  (press up 30)
  (wait 40)
  (expect (on-map house-elder))
  (press down 30)
  (wait 40)
  (expect (on-map village))
  (walk-to 13 28))
