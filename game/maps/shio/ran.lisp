; Ran, Shun's sister, behind a mask: a hard game of cards, and the Shio
; Cup, once a day: three open games in a row, for gold, and for the Ryujin
; card the first time it's won. Her guests play in it (cup-guest.lisp). She
; hasn't seen her own face in years: Mirror shows it to her, for a card.
(const a-game "A game.")
(const the-cup "The Shio Cup.")
(const im-in "I'm in.")

(on interact
  (face player)
  (if (enough-cards)
    (ask "The mask? So you don't see me smile. What'll it be?"
      ("{a-game}"
        (cards ran (deck owl-card eye-card skull-card flam-card racoon-card octopus-card mollusc-card cat-card) (skill 3))
        (if (won)
          (say "Hm. The mask is frowning.")
          (if (lost)
            (say "Mine. Come back for it. Please do.")
            (say "Run along, then."))))
      ("{the-cup}"
        (if tomorrow:shio-cup
          (say "Once a day. The others have to eat, too.")
          (ask "Three in a row, hands open. One loss and you're out. 200 gold?"
            ("{im-in}"
              (if (< (money) 200)
                (say "With what? The sea's full of fish. Sell some.")
                (do
                  (take-money 200)
                  (tomorrow shio-cup)
                  (trigger shio-cup))))
            ("Another day."))))
      ("Nothing."))
    (say "Five cards, and I'll look at you. Not before."))
  (unless ran-saw-herself
    (say "I put it on when I was little. I couldn't tell you what's under it now. No mirrors in Shio, I've checked.")))

; The Cup: a round each, on till someone wins it; out at the first loss.
(on event shio-cup
  (lock)
  (fade out)
  (set here:shio-cup)
  (fade in)
  (say "Shun: Me first! Sister's rules, so nobody keeps a card.")
  (loop
    (cards shun-cup (deck mouse-card larva-card snake-card owl-card octopus-card mollusc-card cat-card fish-card) (skill 1) friendly open)
    (when (or (won) (lost)) (break))
    (ask "Shun: Nobody won. Again?" ("Again.") ("I give up." (break))))
  (unless (won)
    (say "Shun: Ha! Tomorrow, then.")
    (trigger shio-cup-over)
    (end))
  (say "Kappei: Glub. I've seen your cards now. You've seen mine. Fair.")
  (loop
    (cards kappei-cup (deck mushroom-card bat-card spider-card snake-card octopus-card mollusc-card fish-card skull-card) (skill 2) friendly open)
    (when (or (won) (lost)) (break))
    (ask "Kappei: Nobody won. Again?" ("Again.") ("I give up." (break))))
  (unless (won)
    (say "Kappei: It'll dry. Everything dries.")
    (trigger shio-cup-over)
    (end))
  (say "Ran: So it's you. I'll be reading your hand like a menu.")
  (loop
    (cards ran-cup (deck owl-card eye-card skull-card flam-card racoon-card octopus-card mollusc-card gold-turnip-card) (skill 3) friendly open)
    (when (or (won) (lost)) (break))
    (ask "Ran: Nobody won. Again?" ("Again.") ("I give up." (break))))
  (unless (won)
    (say "Ran: So close. The mask is smiling.")
    (trigger shio-cup-over)
    (end))
  (sound win)
  (trigger shio-cup-cheer)
  (if shio-cup-won
    (do
      (say "Ran: Again! You'll have the roof off us.")
      (give-money 500)
      (give (scale 10)))
    (do
      (set shio-cup-won)
      (say "Ran: All three. Nobody ever has. Then this is yours: there's only the one.")
      (give ryujin-card)))
  (trigger shio-cup-over))

(on event shio-cup-over
  (fade out)
  (clear here:shio-cup)
  (fade in))

(on cast scan
  (think "What if I've been smiling all along?"))

(on cast mirror
  (face player)
  (if ran-saw-herself
    (say "Again? ...Oh, go on.")
    (do
      (say "Is that... me? I'd forgotten the freckles.")
      (if (has card-case)
        (do
          (set ran-saw-herself)
          (emote smile)
          (say "Here. My best. Don't tell Shun.")
          (give gold-turnip-card))
        (say "I'd give you my best card, if you'd anywhere to keep it. Come back with something.")))))
(on cast else)

(test "shown her own face, a card for it, once"
  (give card-case)
  (learn mirror)
  (at Ran)
  (cast mirror)
  (expect (said "freckles"))
  (expect (has-card gold-turnip-card))
  (heal)
  (at Ran)
  (cast mirror)
  (expect (said "Again")))

(test "a game, with five cards"
  (interact)
  (expect (said "Not before"))
  (give card-case (mouse-card 5))
  (interact)
  (answer "{a-game}")
  (expect (up cards)))

(test "the Shio Cup: all three beaten, a card there's only one of, then gold"
  (give card-case (mouse-card 5))
  (give-money 400)
  (interact)
  (answer "{the-cup}")
  (answer "{im-in}")
  (interact)
  (expect (up cards))
  (cards win)
  (cards draw)
  (answer "Again")
  (expect (up cards))
  (cards win)
  (cards win)
  (expect (has-card ryujin-card))
  (expect (= (money) 200))
  (interact)
  (answer "{the-cup}")
  (expect (said "Once a day"))
  (sleep)
  (at Ran)
  (interact)
  (answer "{the-cup}")
  (answer "{im-in}")
  (interact)
  (cards win)
  (cards win)
  (cards win)
  (expect (= (money) 500))
  (expect (= (count scale) 10)))

(test "one loss, and out"
  (give card-case (mouse-card 5))
  (give-money 200)
  (interact)
  (answer "{the-cup}")
  (answer "{im-in}")
  (interact)
  (cards win)
  (cards lose)
  (expect (not (up cards)))
  (expect (= (money) 0))
  (expect (not (has-card ryujin-card))))

(test "her guests, there for the Cup"
  (set here:shio-cup)
  (at 6 6)
  (press up)
  (shot shio-cup))
