; Ran, Shun's sister, behind a mask: a hard game of cards, and the Shio
; Cup, once a day: three open games in a row, for gold, and for the Ryujin
; card the first time it's won. Her guests play in it (cup-guest.lisp). She
; hasn't seen her own face in years: Mirror shows it to her, for a card.
(const a-game "A game")
(const the-cup "Shio Cup")

(on interact
  (face player)
  (if (enough-cards)
    (do (say "The mask? So you don't see me smile.")
      (ask "What'll it be?"
        ("{a-game}"
          (cards ran (deck owl-card eye-card skull-card flam-card racoon-card octopus-card mollusc-card cat-card yeti-card mimic-card) (skill 3))
          (if (success)
            (say "Hm. The mask is frowning.")
            (if (failure)
              (say "Mine. Come back for it. Please do.")
              (say "Run along, then."))))
        ("{the-cup}"
          (if tomorrow:shio-cup
            (say "Once a day. The others have to eat, too.")
            (do (say "Three games. Lose one and it's over.")
              (ask "200 gold?"
                ("Yes"
                  (if (< (money) 200)
                    (say "With what? The sea's full of fish. Sell some.")
                    (do
                      (take-money 200)
                      (tomorrow shio-cup)
                      (trigger shio-cup)
                      (end))))
                ("No")))))
        ("Nothing")))
    (say "Five cards, and I'll look at you. Not before."))
  (unless ran-saw-herself
    (say "I put it on when I was little. I couldn't tell you what's under it now. No mirrors in Shio, I've checked.")))

; The Cup: a round each, on till someone wins it; out at the first loss.
; Everyone's cards are a level up from the one's before. Whoever plays comes
; up to the table first (cup-guest.lisp), Ran out of the way
; behind it till it's hers.
(on event shio-cup
  (lock)
  (fade out)
  (walk up 1)
  (face down)
  ; In front of the table, wherever she was asked from.
  (lead cup-seat)
  (set here:shio-cup)
  (fade in)
  (trigger shun-up)
  (until (over shun-up))
  (loop
    (cards shun-cup (deck mouse-card larva-card snake-card owl-card octopus-card mollusc-card cat-card fish-card) (skill 1) friendly open)
    (when (or (success) (failure)) (break))
    (ask "Shun: Nobody won. Again?" ("Yes") ("No" (break))))
  (unless (success)
    (say "Shun: Ha! Tomorrow, then.")
    (trigger shio-cup-over)
    (end))
  (trigger cup-back)
  (until (over cup-back))
  (trigger kappei-up)
  (until (over kappei-up))
  (loop
    (cards kappei-cup (deck mushroom-card bat-card spider-card snake-card octopus-card mollusc-card fish-card skull-card) (skill 2) (level 1) friendly open)
    (when (or (success) (failure)) (break))
    (ask "Kappei: Nobody won. Again?" ("Yes") ("No" (break))))
  (unless (success)
    (say "Kappei: It'll dry. Everything dries.")
    (trigger shio-cup-over)
    (end))
  (trigger cup-back)
  (until (over cup-back))
  (walk down 1)
  (set here:ran-at-table)
  (say "Ran: So it's you. I'll read your hand like a menu.")
  (loop
    (cards ran-cup (deck owl-card eye-card skull-card flam-card racoon-card octopus-card mollusc-card gold-turnip-card) (skill 3) (level 2) friendly open)
    (when (or (success) (failure)) (break))
    (ask "Ran: Nobody won. Again?" ("Yes") ("No" (break))))
  (unless (success)
    (say "Ran: So close. The mask is smiling.")
    (trigger shio-cup-over)
    (end))
  (sound win)
  (trigger cup-cheer)
  (if shio-cup-won
    (do
      (say "Ran: Again! You'll have the roof off us.")
      (give-money 500)
      (give (scale 10)))
    (do
      (set shio-cup-won)
      (say "Ran: All three. Nobody ever has. This is yours.")
      (give ryujin-card)))
  ; Somebody from Hinoki saw it (cup-student.lisp).
  (unless hinoki-cup-told
    (trigger hinoki-idea)
    (until (over hinoki-idea)))
  (trigger shio-cup-over))

(on event shio-cup-over
  (fade out)
  (trigger cup-back)
  (until (over cup-back))
  (clear here:shio-cup)
  (if here:ran-at-table (clear here:ran-at-table) (walk down 1))
  (face down)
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
          (emote smile)
          (say "Here. My best. Don't tell Shun.")
          (set ran-saw-herself)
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
  (answer "Yes")
  (interact)
  (expect (up cards))
  (cards win)
  (cards draw)
  (answer "Yes")
  (expect (up cards))
  (cards win)
  (cards win)
  (expect (has-card ryujin-card))
  (expect (said "Hinoki needs a Cup"))
  (expect hinoki-cup-told)
  (expect (= (money) 200))
  (at Ran)
  (interact)
  (answer "{the-cup}")
  (expect (said "Once a day"))
  (sleep)
  (at Ran)
  (interact)
  (answer "{the-cup}")
  (answer "Yes")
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
  (answer "Yes")
  (interact)
  (cards win)
  (cards lose)
  (expect (not (up cards)))
  (expect (= (money) 0))
  (expect (not (has-card ryujin-card))))

(test "each up to the table before a word, wherever she was asked from"
  (give card-case (mouse-card 5))
  (give-money 200)
  (at 7 3)
  (press left)
  (interact)
  (answer "{the-cup}")
  (press a)
  (wait 240)
  (shot shio-cup)
  (interact)
  (expect (said "Me first"))
  (cards win)
  (expect (said "My turn"))
  (cards win)
  (expect (said "So it's you")))
