(const not-now "Not now.")
(const yes-join-me "Yes, join me!")

(on start
  (when (in-party rin) (hide)))

(on interact
  (face player)
  (if met-rin
    (one-of
      (say "Hey, you! Back to lose at arm wrestling again?")
      (say "Everyone's playing cards these days. Not me: I'm not getting lazy like them."))
    (do
      (say "Hey, it's you! I wondered when you'd drop by."
           "Remember when we were kids and you fell in the pond chasing a frog? I still laugh about it."
           "Everyone in the village is playing cards these days. Not me: I'm not getting lazy like them."
           "I even threw my own card in the bin. Practice, practice, practice!")
      (set met-rin)))
  (ask "Going into that old mine? Want me to come along?"
    ("{yes-join-me}"
      (if (party-full)
        (say "Your party's full. Make some room and come back.")
        (do (say "Just like old times! Lead the way.")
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
  (expect (said "old times"))
  (expect (in-party rin)))

(test "not with a full party"
  (join hana)
  (join MIKSEN)
  (at Rin)
  (interact)
  (answer "{yes-join-me}")
  (expect (said "party's full"))
  (expect (not (in-party rin))))
