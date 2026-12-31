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
  ; What's going round, once a visit.
  (unless here:kid-news
    (set here:kid-news)
    (if shrine-sumire
      (say "I can hear bells! Mama says they were always there. I never listened.")
      (when met-hana
        (say "Is it true a ninja exploded? Did he EXPLODE?"))))
  (say "I'm not allowed on the bridge alone!")
  (unless (has silver-cup)
    (say "...Can you keep a secret? The Silver Cup was all dusty, so I washed it in the river."
         "And now it's IN the river! Don't tell the elder!")
    (errand river "In the river" silver-cup "The Silver Cup is down there. Shh!"))
  (when (has card-case)
    ; An errand: takoyaki, for his lucky card.
    (unless errand-takoyaki
      (if (has takoyaki)
        (do (say "Is that takoyaki? Can I have it?")
          (ask "Please, please?"
            ("Yes"
              (say "Yum! A deal's a deal: my lucky card. I fished it out of the river!")
              (take takoyaki)
              (set errand-takoyaki)
              (done takoyaki)
              (give fish-card))
            ("No")))
        (do
          (unless asked-takoyaki
            (set asked-takoyaki)
            (say "I'd trade my lucky card for some {icon takoyaki}takoyaki..."))
          (errand takoyaki "Takoyaki" takoyaki "The kid swaps his lucky card for it."))))
    (say "You've got cards? Play me!")
    (ask "For fun, or real?"
      ("For fun"
        (cards kid (deck slime-card larva-card mushroom-card bat-card spider-card snake-card owl-card eye-card) (skill 3) friendly)
        (if (success) (say "Lucky! Again, again!") (when (failure) (say "Too easy!"))))
      ("For real"
        (cards kid (deck slime-card larva-card mushroom-card bat-card spider-card snake-card owl-card eye-card) (skill 3))
        (if (success)
          (say "No fair! ...Fine, take it.")
          (if (failure)
            (say "I win! That one's mine now."
                 "Unless you beat me next time. Rematch!")
            (say "Scared? Ha!"))))
      ("No"))))

(on cast steal
  (steals (cookie 70) (slime-card 45) (mushroom-card 35) (smoke-bomb 25)
    (else (face player) (say "MAMAAA!")))
  (when (success) (say "Hee hee! That tickles!")))

(test "takoyaki for his lucky card, once"
  (give card-case takoyaki)
  (at kid)
  (interact)
  (answer "Yes")
  (expect (said "lucky card"))
  (answer "No")
  (expect (and (has-card fish-card) (not (has takoyaki))))
  (give takoyaki)
  (at kid)
  (interact)
  (expect (not (said "takoyaki")))
  (answer "No"))
