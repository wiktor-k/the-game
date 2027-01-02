; Slime-y, bored behind the king of the slimes, who comes along for some fun;
; back here, he may stay.
(on start
  (when (in-party Knight)
    (hide)
    (ask "Slime-y stays here?"
      ("Yes"
        (leave Knight)
        (show)
        (say "Was fun place! Bye bye!"))
      ("No"))))

(on interact
  (face player)
  (if met-Slime-y
    (say "Back again? NOW you get me in the squad? I'm bored...")
    (do
      (say "Hello!" "You going to fun place?")
      (set met-Slime-y)))
  (ask "Want me to come along?"
    ("Yes"
      (when (party-full)
        (say "Squad full... Okay...")
        (end))
      (say "Yahoo!!!")
      (join Knight)
      (hide))
    ("No"
      (say "Okay..."))))

(test "along, and back home again"
  (set slime)
  (at Slime-y)
  (interact)
  (answer "Yes")
  (expect (in-party Knight))
  (warp grod bear)
  (warp grod-system-domow entrance)
  (answer "No")
  (expect (in-party Knight))
  (warp grod bear)
  (warp grod-system-domow entrance)
  (answer "Yes")
  (expect (not (in-party Knight)))
  (at Slime-y)
  (interact))
