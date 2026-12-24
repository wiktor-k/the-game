(on start
  (when (in-party Knight) (hide)))

(on interact
  (face player)
  (if met-Slime-y
    (say "Back again? NOW you get me in the squad? I'm bored...")
    (do
      (say "Hello!" "You going to fun place?")
      (set met-Slime-y)))
  (ask "Want me to come along?"
    ("Yes, join me!"
      (say "Yahoo!!!")
      (join Knight)
      (hide))
    ("Not now."
      (say "Okay..."))))
