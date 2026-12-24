; Sachi, keeping the inn Nami-ya: a bed for 20 gold.
(on interact
  (face player)
  ; Who stayed here after the shrine.
  (when (and shrine-sumire (not sachi-asked))
    (set sachi-asked)
    (say "Five men, one night. The old one laid an extra place at supper, and nobody sat there."))
  (ask "The Nami-ya. Bed and breakfast, 20 gold?"
    ("A bed, please."
      (if (>= (money) 20)
        (do
          (take-money 20)
          (sleep)
          (heal)
          (say "Slept well? Breakfast's rice. It's always rice."))
        (say "20 gold, dear. The sea's free to look at.")))
    ("Not now.")))

(on cast scan
  (think "Nine breakfasts he's had. He's paid for six."))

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
