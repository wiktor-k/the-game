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

(on song miki (vanish))

(test "rubbed, it brings luck"
  (seed 1)
  (at statue)
  (interact)
  (answer "Yes")
  (expect (said "luckier"))
  (expect (not (has question-seed))))

(test "once in a long while a seed falls out"
  (seed 546)
  (at statue)
  (interact)
  (answer "Yes")
  (expect (said "falls out"))
  (expect (has question-seed)))
