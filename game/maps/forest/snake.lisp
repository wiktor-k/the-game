; The snake in the Burrow, a card collector: cards for its scales, a
; row of the Cards for more, scales for its wares, and a game for those
; with scales to show.
(on start
  (unless met-snake
    (set met-snake)
    (pose attack)
    (say "A snake! It rears up, hissing.")
    (say "Easy, easy! Put those away. If I wanted to bite, you'd know it.")
    (pose stand)
    (say "I collect cards. Bring me yours and we can strike a deal.")))
(on interact
  (face player)
  ; A full row of the Cards, five kinds, its cards' strength twice in
  ; scales, once each.
  (when (and (not snake-row-1) (has-card mouse-card) (has-card slime-card) (has-card larva-card) (has-card mushroom-card) (has-card bat-card))
    (set snake-row-1)
    (say "A whole row of them in your Cards! For that, 14 scales.")
    (give (scale 14)))
  (when (and (not snake-row-2) (has-card spider-card) (has-card snake-card) (has-card owl-card) (has-card eye-card) (has-card skull-card))
    (set snake-row-2)
    (say "A whole row of them in your Cards! For that, 30 scales.")
    (give (scale 30)))
  (when (and (not snake-row-3) (has-card flam-card) (has-card racoon-card) (has-card mom-card) (has-card elder-card) (has-card rin-card))
    (set snake-row-3)
    (say "A whole row of them in your Cards! For that, 46 scales.")
    (give (scale 46)))
  (when (and (not snake-row-4) (has-card master-card) (has-card guard-card) (has-card hunter-card) (has-card bear-card) (has-card cyclops-card))
    (set snake-row-4)
    (say "A whole row of them in your Cards! For that, 70 scales.")
    (give (scale 70)))
  (loop
    ; A game of cards only for those with scales to show: 20, kept.
    (if (and (has scale 20) (enough-cards))
      (ask "Cards for scales, scales for wares, or a game?"
        ("Give cards" (set here:snake-cards))
        ("Wares" (set here:snake-wares))
        ("Play"
          (cards snake (deck zero-card mushroom-card bat-card spider-card snake-card owl-card eye-card) (skill 2))
          (if (won)
            (say "Sss... you play like a snake yourself. Take it.")
            (if (lost)
              (say "Mine now! Win it back, if you can.")
              (say "Another time, then."))))
        ("Leave" (break)))
      (ask "Cards for scales, or scales for wares?"
        ("Give cards" (set here:snake-cards))
        ("Wares" (set here:snake-wares))
        ("Leave" (break))))
    ; Cards for scales, asked for either way; a full set wins its prize,
    ; once.
    (when here:snake-cards
      (clear here:snake-cards)
      (give-cards)
      (say "Pleasure doing business.")
      (when (and (all-cards) (not star-qube-given))
        (set star-qube-given)
        (say "Wait... every card there is, all of them yours? Sss, a true collector!"
             "Such a collection deserves my treasure: the Star Qube."
             "Starlight in a box. Once, in battle, it hits every foe for 999.")
        (give star-qube)))
    ; The wares, asked for either way.
    (when here:snake-wares
      (clear here:snake-wares)
      (shop-scales (ginseng 8) (fire-scroll 12) (ice-scroll 12) (thunder-scroll 12) (rock-scroll 12)
                   (heal-scroll 25) (scan-scroll 15) (empty-scroll 20) (card-scroll 50)))))

(test "a full row of the Cards, once"
  (give card-case mouse-card slime-card larva-card mushroom-card)
  (set met-snake)
  (at snake)
  (interact)
  (answer "Leave")
  (expect (not (has scale)))
  (give bat-card)
  (at snake)
  (interact)
  (expect (said "whole row"))
  (answer "Leave")
  (expect (= (count scale) 14))
  (at snake)
  (interact)
  (answer "Leave")
  (expect (= (count scale) 14)))

(test "a game of cards only with 20 scales to show"
  (give card-case (scale 19) (bear-card 5))
  (set met-snake)
  (interact)
  (expect (said "or scales for wares?"))
  (answer "Leave")
  (give scale)
  (interact)
  (answer "Play")
  (expect (up cards)))

(test "cards for scales; the wares"
  (give card-case (bear-card 2))
  (set met-snake)
  (interact)
  (answer "Give cards")
  (expect (up giving))
  (press b)
  (expect (said "Pleasure"))
  (answer "Wares")
  (expect (sells ginseng)))

(test "every card there is wins the Star Qube, once"
  (give card-case zero-card mouse-card slime-card larva-card mushroom-card bat-card spider-card)
  (give snake-card owl-card eye-card skull-card flam-card racoon-card mom-card elder-card)
  (give rin-card master-card guard-card hunter-card bear-card fish-card gold-turnip-card)
  (set met-snake)
  (set snake-row-1)
  (set snake-row-2)
  (set snake-row-3)
  (set snake-row-4)
  (interact)
  (answer "Give cards")
  (press b)
  (answer "Leave")
  (expect (not (has star-qube)))
  (give cyclops-card)
  (interact)
  (answer "Give cards")
  (press b)
  (answer "Leave")
  (expect (said "Star Qube"))
  (expect (has star-qube))
  (interact)
  (answer "Give cards")
  (press b)
  (answer "Leave")
  (expect (= (count star-qube) 1)))
