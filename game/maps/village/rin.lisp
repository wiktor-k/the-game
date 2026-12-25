(on start
  (when (in-party rin) (hide)))

(on interact
  (face player)
  (if met-rin
    (one-of
      (say "Hey, you! Back to lose at arm wrestling again?")
      (say "Cards, cards, cards. Does nobody punch things any more?"))
    (do
      (say "Hey! Fallen into any ponds lately? That frog's still laughing."
           "The whole village plays cards now. Mine's in the bin. I've got wood to punch!")
      (set met-rin)))
  (say "The old mine? I'm coming!")
  (ask "...I am coming, right?"
    ("Yes"
      (if (party-full)
        (say "All full? Then somebody stays home. Not me!")
        (do (say "Finally, something that hits back!")
            (join rin)
            (hide))))
    ("No"
      (say "Suit yourself. I'll be here, punching wood."))))

(test "joins when asked, and only then"
  (at Rin)
  (interact)
  (answer "No")
  (expect (not (in-party rin)))
  (at Rin)
  (interact)
  (answer "Yes")
  (expect (said "hits back"))
  (expect (in-party rin)))

(test "not with a full party"
  (join hana)
  (join MIKSEN)
  (at Rin)
  (interact)
  (answer "Yes")
  (expect (said "stays home"))
  (expect (not (in-party rin))))
