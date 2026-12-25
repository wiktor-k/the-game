; The fountain on the plaza: a coin in it, for luck.
(on interact "toss"
  (say "Coins glint at the bottom.")
  (ask "Toss one in?"
    ("Yes"
      (if (>= (money) 1)
        (do
          (take-money 1)
          (sound item)
          (if (chance 5)
            (do
              (say "It skips off the stone and comes back with friends.")
              (give-money 30))
            (say "Plink.")))
        (say "Not a coin to your name.")))
    ("No")))

(test "a coin in, and now and then thirty back"
  (interact)
  (answer "Yes")
  (expect (said "Not a coin"))
  (give-money 10)
  (interact)
  (answer "No")
  (expect (= (money) 10))
  (interact)
  (answer "Yes")
  (expect (or (= (money) 9) (= (money) 39))))
