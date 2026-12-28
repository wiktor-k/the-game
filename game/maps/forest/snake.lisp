; The snake in the Burrow, a card collector (snake-cards.lisp).

(const hello "Cards, wares, or a game? Show your scales!")
(const found "Some cards crawled in here by themselves. Yours, by the smell. I pay for cards, sss.")
(const whole-row "A whole row of them in your Cards!")
(const thanks "Pleasure doing business.")
(const every-card "Wait... that's every card there is. Sss. All my life I've wanted to see that.")
(const prize "Here. My treasure, the Star Qube. Once, in battle, it hits every foe for 999.")
(const beaten "Sss... you play like a snake yourself. Take it.")
(const winner "Mine now! Win it back, if you can.")
(const nobody "Another time, then.")

(on start
  (unless met-snake
    (set met-snake)
    (pose attack)
    (say "SSSSSS!")
    (say "Easy, easy! Put those away. If I wanted to bite, you'd know it.")
    (pose stand)
    (say "I collect cards. Bring me yours and we can strike a deal.")
    (errand snake "Snake's cards" card-case "The snake pays for cards, in scales.")))

(on cast steal
  (face player)
  (say "Pockets? Sss. Find me the trousers first."))

(include "../snake-cards.lisp")
(include "snake.test.lisp")
