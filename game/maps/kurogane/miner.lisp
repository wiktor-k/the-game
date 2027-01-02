; A miner with nothing to dig since the mine was shut, and three dice.
(on interact
  (face player)
  (if akane-saved
    (say "Down again tomorrow. With a lamp, and a song, like it was.")
    (say "Picks on the wall, arms on the table. It's been five moons."
      "That purple comes out of the rock. Don't wade. It eats boots, and then you."))
  (ask "A round of dice?"
    ("Yes"
      (dice (lesson duarte-taught)
        (level (bluff 45) (trust 5) (call 45) (sweat 70))
        (level (bluff 35) (trust 15) (call 45) (sweat 45))
        (level (bluff 30) (trust 25) (call 40) (sweat 25)))
      (if (success)
        (do
          (once miner-paid
            (say "Never mind gold. This came out of the rock, once. It holds.")
            (give wall-scroll)
            (end))
          (say "Again! I dig better than I lie."))
        (when (failure) (say "Ha! First luck since the spring."))))
    ("No"))
  (face down))

(on cast scan
  (if akane-saved
    (think "I'd have gone. I'd have gone, if they'd let men draw. I should've said so.")
    (think "She went down there. And I sat here and counted dots.")))

(test "dice, at the table"
  (interact)
  (expect (said "five moons"))
  (answer "Yes")
  (expect (up dice))
  (shot dice-miner))
