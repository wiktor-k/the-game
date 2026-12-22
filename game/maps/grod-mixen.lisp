(on start
  (when (in-party MIKSEN) (hide)))

(on interact
  (face player)
  (if met-MIKSEN
    (say "Back again?NOW YOU GOING TO DEFEAT KING OF THE SLIMES?")
    (do
      (say "I am a jus a traveler who want to defeat KING OF THE SLIMES"
           "You going to defeat KING OF THE SLIMES?")
      (set met-MIKSEN)))
  (ask "Want me to come along?"
    ("Yes, join me!"
      (say "We defeat king of the slimes")
      (join MIKSEN)
      (hide))
    ("Not now."
      (say "I will be waiting here"))))
