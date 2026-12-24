(on start
  (when (in-party MIKSEN) (hide)))

(on interact
  (face player)
  (if met-MIKSEN
    (say "Back again? NOW are you going to defeat the KING OF THE SLIMES?")
    (do
      (say "I'm just a traveler who wants to defeat the KING OF THE SLIMES."
           "Are you going to defeat the KING OF THE SLIMES?")
      (set met-MIKSEN)))
  (ask "Want me to come along?"
    ("Yes, join me!"
      (say "KING OF THE SLIMES, here we come!")
      (join MIKSEN)
      (hide))
    ("Not now."
      (say "I'll be waiting here. So will HE."))))
