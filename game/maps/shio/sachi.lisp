; Sachi, keeping the inn Nami-ya: a bed for 20 gold.
(on interact
  (face player)
  (ask "Welcome to the Nami-ya. A bed and breakfast, 20 gold?"
    ("A bed, please."
      (if (>= (money) 20)
        (do
          (take-money 20)
          (sleep)
          (heal)
          (say "Slept well? Breakfast's rice. It's always rice."))
        (say "20 gold, dear. The sea's free to look at.")))
    ("Not now.")))

(test "a bed for 20 gold, and none without"
  (join rin)
  (wound 1)
  (at Sachi)
  (interact)
  (answer "A bed")
  (expect (said "free to look at"))
  (give-money 50)
  (at Sachi)
  (interact)
  (answer "A bed")
  (expect (full-hp))
  (expect (= (money) 30)))
