; Shun, who trades in cards: one of the sea's or the caves' for gold,
; whichever's on top, now and then a Mimic; and a game. His sister Ran plays harder (ran.lisp).
(const a-card "A card")
(const a-game "A game")

(on interact
  (face player)
  (if (not (has card-case))
    (say "Cards of the sea! Oh, you've nothing to keep them in. Ask about in Hinoki.")
    (ask "A card, 80 gold?"
      ("{a-card}"
        (if (>= (money) 80)
          (do
            (take-money 80)
            (if (chance 10)
              (give mimic-card)
              (one-of (give octopus-card) (give mollusc-card) (give cat-card) (give lizard-card)))
            (say "No swaps. Well, one swap: more gold."))
          (say "80 gold. The sea's deep, and so is my rent.")))
      ("{a-game}"
        (cards shun (deck mouse-card larva-card snake-card owl-card octopus-card mollusc-card cat-card fish-card lizard-card) (skill 1))
        (if (success)
          (say "Take it, take it. I know where to get more.")
          (if (failure)
            (say "Mine! Win it back, or buy another.")
            (say "Another time."))))
      ("Nothing"))))

(on cast scan
  (think "Smile. Don't look at the till. Ran counts the till."))

(test "a card for gold"
  (give card-case)
  (give-money 100)
  (at Shun)
  (interact)
  (answer "{a-card}")
  (expect (= (money) 20))
  (expect
    (or (has-card octopus-card) (has-card mollusc-card) (has-card cat-card) (has-card lizard-card)
      (has-card mimic-card)))
  (at Shun)
  (interact)
  (answer "{a-card}")
  (expect (said "80 gold"))
  (expect (= (money) 20)))
