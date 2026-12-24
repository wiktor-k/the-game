(const not-now "Not now.")
(const yes-join-me "Yes, join me!")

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
  (ask "You're going down the old mine? Take me along!"
    ("{yes-join-me}"
      (if (party-full)
        (say "Your party's full. Make some room and come back.")
        (do (say "Finally, something that hits back!")
            (join rin)
            (hide))))
    ("{not-now}"
      (say "Suit yourself. I'll be here, punching wood."))))

(test "joins when asked, and only then"
  (at Rin)
  (interact)
  (answer "{not-now}")
  (expect (not (in-party rin)))
  (at Rin)
  (interact)
  (answer "{yes-join-me}")
  (expect (said "hits back"))
  (expect (in-party rin)))

(test "not with a full party"
  (join hana)
  (join MIKSEN)
  (at Rin)
  (interact)
  (answer "{yes-join-me}")
  (expect (said "party's full"))
  (expect (not (in-party rin))))
