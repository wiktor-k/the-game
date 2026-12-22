(on interact
  (say "Mitsu, founder of Hinoki Village. The statue shines from all the hands rubbing it for luck.")
  (ask "Rub it?"
    ("Yes"
      (if (chance 1)
        (do
          (say "Something falls out of a crack in the statue!")
          (give question-seed))
        (say "You feel a little luckier.")))
    ("No")))
