(on start
  (loop
    (face up)
    (wait 40)
    (wander 1)
    (face up)
    (one-of
      (wait 30)
      (wait 60)
      (do (face left) (wait 15) (face right) (wait 15) (face up) (wait 30)))))

(on interact
  (face player)
  ; What's going round, once a visit.
  (unless here:student-news
    (set here:student-news)
    (if shrine-sumire
      (say "Master says I've improved. A panda that's awake, he says.")
      (when met-hana
        (say "Did the ninja go like this? ...Or more like this?"))))
  (say "Hyah! Master says I hit like a sleepy panda.")
  (when (has card-case)
    (say "Cards, though! Master even lent me his.")
    (ask "A game?"
      ("Yes"
        (cards student (deck mouse-card slime-card larva-card mushroom-card bat-card spider-card snake-card skull-card flam-card master-card) (skill 0 1))
        (if (success)
          (say "Oh no. Please don't tell Master.")
          (if (failure)
            (say "Ha! Even a sleepy panda wins sometimes."
                 "Want your card back? Win a rematch.")
            (say "Back to kicking, then."))))
      ("No"))))

(on cast steal
  (steals (egg 60) (cookie 45) (skull-card 20) (fury-scroll 6)
    (else (face player) (say "Hyah! Ha, even I saw that one.")))
  (when (success) (say "I feel lighter. It's the training!")))
