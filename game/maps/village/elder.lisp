(const of-course "Of course!")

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
        (say "The Gold Cup lies at the bottom of the mine.")
        (goal "The Gold Cup" "Bring it back from the old mine."))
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
            (say "Yes, yes, the Silver Cup. We need the Gold one.")))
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
          (say "Your mother will certainly want to hear all about it.")
          (goal "The forest" "The trail past the bridge is clear.")
          (errand tell-mom "Tell Mom" gold-cup "She'll want to hear all about it."))))
    (do
      (unless asked-for-help
        (say "Ah, there you are. Sit, sit."
             "Monsters have crept into the old mine. More come out every night.")
        (ask "Will you help us?"
          ("{of-course}")
          ("Do I have to?"
            (say "Ha! You'll help anyway, I can see it in your eyes.")))
        (set asked-for-help))
      (if (not (has silver-cup))
        (do
          (say "First, find the Silver Cup, our token of courage.")
          (goal "The Silver Cup" "Find it, our token of courage."))
        (if (not (in-party rin))
          (do
            (done river)
            (say "The Silver Cup! Splendid."
                 "But it's dangerous to go alone. Take Rin with you.")
            (goal "Take Rin along" "She trains at the dojo."))
          (do
            (done river)
            (say "The Silver Cup, and Rin at your side. Very well."
                 "Here is a permit for the mine.")
            (give permit)
            (say "And take these, in case of trouble.")
            (give (smoke-bomb 3))
            (set got-permit)
            (goal "The Gold Cup" "Bring it back from the old mine.")))))))

; Hana heard out (elder-hana.lisp): where to go next.
(on event hana-heard
  (when amulet-stolen
    (errand amulet "The Amulet" amulet "Kagemaru took it. Get it back!"))
  (goal "Tetsu in Grod" "Offer the frog the cup to reach Grod."))

(include "elder.test.lisp")
