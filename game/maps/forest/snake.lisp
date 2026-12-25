; The snake in the Burrow, a card collector: cards for its scales, a
; row of the Cards for more, scales for its wares, and a game for those
; with scales to show.

(const give-cards "Give cards")
(const leave "Leave")
(const play "Play")
(const wares "Wares")

(on start
  (unless met-snake
    (set met-snake)
    (pose attack)
    (say "SSSSSS!")
    (say "Easy, easy! Put those away. If I wanted to bite, you'd know it.")
    (pose stand)
    (say "I collect cards. Bring me yours and we can strike a deal.")
    (errand snake "Snake's cards" card-case "The snake pays for cards, in scales.")))
(on interact
  (face player)
  ; Cards the player set free, having too many, end up here.
  (when (freed-cards)
    (say "Some cards crawled in here by themselves. Yours, by the smell. I pay for cards, sss.")
    (pay-freed))
  ; A full row of the Cards, once each (cards.lisp says for how much), as
  ; long as the bag holds that many more scales.
  (each-row
    (when (and (has-card {cards}) (not snake-row-{row}) (<= (+ (count scale) {scales}) 250))
      (set snake-row-{row})
      (say "A whole row of them in your Cards! For that, {scales} scales.")
      (give (scale {scales}))))
  (say "Cards, wares, or a game? Show your scales!")
  (loop
    (ask ""
      ; Cards for scales; a full set wins its prize, once.
      ("{give-cards}"
        (give-cards)
        (say "Pleasure doing business.")
        (when (and (all-cards) (not star-qube-given))
          (set star-qube-given)
          (done snake)
          (say "Wait... that's every card there is. Sss. All my life I've wanted to see that."
               "Here. My treasure, the Star Qube. Once, in battle, it hits every foe for 999.")
          (give star-qube)))
      ("{wares}"
        (shop-scales (ginseng 8) (fire-scroll 12) (ice-scroll 12) (thunder-scroll 12) (rock-scroll 12)
                     (heal-scroll 25) (scan-scroll 15) (empty-scroll 20) (card-scroll 50)))
      ; A game only for those with scales to show: 20, kept.
      (when (and (has scale 20) (enough-cards))
        ("{play}"
          (cards snake (deck zero-card mushroom-card bat-card spider-card snake-card owl-card eye-card) (skill 2))
          (if (won)
            (say "Sss... you play like a snake yourself. Take it.")
            (if (lost)
              (say "Mine now! Win it back, if you can.")
              (say "Another time, then.")))))
      ("{leave}" (break)))))

(include "snake.test.lisp")
