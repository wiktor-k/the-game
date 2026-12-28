(on interact
  (face player)
  (lock)
  ; What he makes of it, once a visit.
  (unless here:elder-news
    (set here:elder-news)
    (if shrine-sumire
      (say "Alive, all of them? Ho! ...Ho."
        "Tsukishiro. I'd hoped to be buried before I heard that name again.")
      (when met-hana
        (say "Tetsu, in Grod. If he asks about a sword, I'm out."))))
  (if got-permit
    (do
      (unless (has gold-cup)
        (say "The Gold Cup lies at the {highlight bottom of the mine}.")
        (goal "The Gold Cup" "Bring it back from the old mine."))
      ; The Hinoki Cup (hinoki-cup.lisp).
      (when (and hinoki-cup-told (enough-cards) (not tomorrow:hinoki-cup))
        (unless hinoki-cup-asked
          (set hinoki-cup-asked)
          (say "Shio has a Cup, the student says. Ho! So has Hinoki. Since this morning."
               "Same rules. Same price, too."))
        (ask "The Hinoki Cup? 200 gold?"
          ("Yes"
            (if (< (money) 200)
              (say "Come back with 200. I'll still be eighty.")
              (do
                (take-money 200)
                (tomorrow hinoki-cup)
                (trigger hinoki-cup)
                (end))))
          ("No")))
      (say "What is it?")
      (pick-item "Show what?"
        ; Cards only with the Cards to play them.
        (silver-cup
          (if (has card-case)
            (do
              (say "The Silver Cup? Ha! You want a friendly game?")
              (cards elder (deck spider-card snake-card owl-card eye-card skull-card flam-card master-card elder-card cyclops-card) (skill 3) friendly)
              (if (success)
                (say "Ho! I let you win. Bring me the Gold Cup, and I won't.")
                (say "Ho! Come back any time. I'm eighty, I've got all day.")))
            (say "Yes, yes, the Silver Cup. We need the Gold one.")))
        (gold-cup
          (set brought-gold-cup)
          (say "The Gold Cup! Ho ho! Tonight I'm going to sleep."
               "With nothing left to chase, the workers have cleared that tree {highlight past the bridge}.")
          (if (has card-case)
            (do
              (say "Now sit. The hardest game of cards in the village, and no mercy.")
              (cards elder (deck spider-card snake-card owl-card eye-card skull-card flam-card master-card elder-card cyclops-card) (skill 3))
              (if (success)
                (say "Ho! Forty years since I lost like that.")
                (if (failure)
                  (say "Beat me in a rematch, and the card is yours again.")
                  (say "Another time, then. I'm not going anywhere."))))
            (say "Now sit down, before you fall down."))
          (say "And go home. Your mother's been at my door three times.")
          (goal "The forest" "The trail past the bridge is clear.")
          (errand tell-mom "Tell Mom" gold-cup "She'll want to hear all about it."))))
    (do
      (unless asked-for-help
        (say "Ah, there you are. Sit, sit. Mind the jar."
             "Something's moved into the old mine, and every night it comes out.")
        (ask "Will you help us?"
          ("Yes")
          ("Do I have to?"
            (say "Ho! Your grandfather always asked that. Then he always went.")))
        (set asked-for-help))
      (if (not (has silver-cup))
        (do
          (say "Nobody goes down there without the {highlight Silver Cup}, our token of courage. And it's gone missing.")
          (goal "The Silver Cup" "Find it, our token of courage."))
        (if (not (in-party rin))
          (do
            (done river)
            (say "The Silver Cup! Ho! I never lost it, mind."
                 "But it's dangerous to go alone. Take {highlight Rin} with you.")
            (goal "Take Rin along" "She trains at the dojo."))
          (do
            (done river)
            (say "The cup, and Rin. Poor monsters!"
                 "The guard will want a permit. He always does.")
            (give permit)
            (say "And these are for running away. No shame in it, I'm eighty.")
            (give (smoke-bomb 3))
            (set got-permit)
            (goal "The Gold Cup" "Bring it back from the old mine.")))))))

(on cast steal
  (steals (smoke-bomb 50) (spider-card 35) (money 100 25) (owl-card 20) (mind-scroll 8)
    (else (face player) (say "Ho! I'm eighty, not dead.")))
  (when (success) (say "Ho! There's a draught in here.")))

; Hana heard out (elder-hana.lisp): where to go next.
(on event hana-heard
  (when amulet-stolen
    (errand amulet "The Amulet" amulet "Kagemaru took it. Get it back!"))
  (goal "Tetsu in Grod" "Offer the frog the cup to reach Grod."))

(include "hinoki-cup.lisp")
(include "elder.test.lisp")
