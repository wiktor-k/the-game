; Duarte, a passenger on the Hayate, from a country far away, waiting for
; the wind: liar's dice, as it's played where he's from. For fun as often
; as asked, for gold once a day. He plays a level better each time he's
; beaten, a level worse each time he wins. The first round ever is played
; with the cups off, to show how it goes.
(on interact
  (face player)
  (unless duarte-taught
    (say "Foreign dice, they say, and nobody plays. Sit, sit!"
      "How many of one number, under both cups? Say more than I do. Or call me a liar."))
  (ask "Dice?"
    ("For fun" (clear here:duarte-bet))
    ("For money"
      (when tomorrow:duarte-bet
        (say "Once a day for gold. The captain counts, too.")
        (end))
      (when (< (money) 10)
        (say "I only hear a few coins in there.")
        (end))
      (ask-money "How much?" 10 50 100)
      (take-money (offered-money))
      (tomorrow duarte-bet)
      (set here:duarte-bet))
    ("No" (end)))
  ; In percent: how often he bluffs; how much likelier he thinks a number
  ; you bid; how likely a bid has to be, or he calls it a lie; how often
  ; he sweats over a bid of his own that he doesn't believe in.
  (dice (lesson duarte-taught)
    (level (bluff 60) (trust 0) (call 40) (sweat 90))
    (level (bluff 30) (trust 12) (call 50) (sweat 60))
    (level (bluff 30) (trust 25) (call 40) (sweat 30)))
  (if (won)
    (if here:duarte-bet
      (do (give-money (* 2 (offered-money))) (say "All there. Count it. I would."))
      (say "Hm! Again. This time I'll listen."))
    (if here:duarte-bet
      (say "The sea takes, the cup takes. Tomorrow?")
      (say "You told me everything, and didn't notice."))))

(on cast scan
  (think "Nobody sees my eyes. It's just so warm under this hat."))

(test "how it goes, then for fun as often as asked"
  (interact)
  (expect (said "liar"))
  (answer "For fun")
  (expect (up dice))
  (dice win)
  (expect (said "Again"))
  (interact)
  (expect (not (said "liar")))
  (answer "For fun")
  (dice lose)
  (expect (said "everything")))

(test "for money, as much as you like, once a day"
  (interact)
  (answer "For money")
  (expect (said "a few coins"))
  (give-money 80)
  (interact)
  (answer "For money")
  (shot dice-bet)
  (offer 70)
  (expect (up dice))
  (dice win)
  (expect (= (money) 150))
  (interact)
  (answer "For money")
  (expect (said "Once a day"))
  (sleep)
  (interact)
  (answer "For money")
  (offer 100)
  (dice lose)
  (expect (= (money) 50)))

(test "thinking better of it, no money's gone, nor the day's game"
  (give-money 80)
  (interact)
  (answer "For money")
  (press b)
  (expect (= (money) 80))
  (interact)
  (answer "For money")
  (offer 10)
  (expect (up dice)))
