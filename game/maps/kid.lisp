(on start
  (loop
    (wander 3)
    (one-of
      (wait 10)
      (wait 25)
      (wait 60)
      (do (wander 3) (wander 3))
      (do (face left) (wait 30) (face right) (wait 30)))))

(on interact
  (face player)
  (say "I'm not allowed on the bridge alone!")
  (unless (has silver-cup)
    (say "...Can you keep a secret? I wanted to wash the dusty Silver Cup in the river."
         "But I slipped and it fell in! Don't tell the elder!"))
  (when (has card-case)
    ; An errand: takoyaki, for his lucky card.
    (unless errand-takoyaki
      (if (has takoyaki)
        (ask "Is that takoyaki? Can I have it? Please, please?"
          ("Here you go."
            (take takoyaki)
            (set errand-takoyaki)
            (say "Yum! A deal's a deal: my lucky card. I fished it out of the river!")
            (give fish-card))
          ("Sorry."))
        (unless asked-takoyaki
          (set asked-takoyaki)
          (say "I'd trade my lucky card for some takoyaki..."))))
    (ask "You've got cards? Play me! For fun, or for real?"
      ("For fun"
        (cards kid (deck slime-card larva-card mushroom-card bat-card spider-card snake-card owl-card eye-card) (skill 3) friendly)
        (if (won) (say "Lucky! Again, again!") (when (lost) (say "Too easy!"))))
      ("For real"
        (cards kid (deck slime-card larva-card mushroom-card bat-card spider-card snake-card owl-card eye-card) (skill 3))
        (if (won)
          (say "No fair! ...Fine, take it.")
          (if (lost)
            (say "I win! That one's mine now."
                 "Unless you beat me next time. Rematch!")
            (say "Scared? Ha!"))))
      ("Not now"))))

(test "takoyaki for his lucky card, once"
  (give card-case takoyaki)
  (at kid)
  (interact)
  (answer "Here you go.")
  (expect (said "lucky card"))
  (answer "Not now")
  (expect (and (has-card fish-card) (not (has takoyaki))))
  (give takoyaki)
  (at kid)
  (interact)
  (expect (not (said "takoyaki")))
  (answer "Not now"))

(test "no Silver Cup in the chest by the pond, a card for the Cards"
  (map village)
  (at 3 4)
  (press up)
  (interact)
  (expect (said "no Silver Cup"))
  (expect (not (has-card larva-card)))
  (give card-case)
  (interact)
  (expect (said "no Silver Cup"))
  (expect (has-card larva-card)))
