; MIXEN, who wants to defeat the KING OF THE SLIMES, and comes along for that;
; once HE has fallen, he goes his own way.
(on start
  (when (in-party MIKSEN) (hide)))

(on interact
  (face player)
  (when slime
    (say "HE has fallen? The KING OF THE SLIMES? Without ME? ...Tell me everything. Slowly.")
    (end))
  (if met-MIKSEN
    (say "Back again? NOW are you going to defeat the KING OF THE SLIMES?")
    (do
      (say "I'm just a traveler who wants to defeat the KING OF THE SLIMES."
           "Are you going to defeat the KING OF THE SLIMES?")
      (set met-MIKSEN)))
  (ask "Want me to come along?"
    ("Yes"
      (say "KING OF THE SLIMES, here we come!")
      (join MIKSEN)
      (hide))
    ("No"
      (say "I'll be waiting here. So will HE."))))

(on event king-falls
  (when (in-party MIKSEN)
    (lock)
    (say "MIXEN: The KING OF THE SLIMES! Defeated! By US!")
    (say "MIXEN: ...I never planned any further than that. I'll go and tell everyone.")
    (leave MIKSEN)))

(test "along till the king has fallen, then off to tell everyone"
  (at MIXEN)
  (interact)
  (answer "Yes")
  (expect (in-party MIKSEN))
  (at slimeboss)
  (press down 20)
  (expect (up fight))
  (shot slime-king)
  (fight win)
  (expect slime)
  (expect (said "By US"))
  (expect (not (in-party MIKSEN))))

(test "three of them already: he's along all the same, and off in the end, waiting or not"
  (join rin)
  (join hana)
  (at MIXEN)
  (interact)
  (answer "Yes")
  (expect (up party))
  (press b)
  (expect (in-party MIKSEN))
  (at slimeboss)
  (press down 20)
  (fight win)
  (expect (said "By US"))
  (expect (not (in-party MIKSEN))))
