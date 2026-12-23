; The Burrow's stage: a song played on it, one from the songs or the
; player's own, is heard by all. Those at the tables (audience.lisp) and
; the Kappa react; coins for it once a day, by how well it went.
(on song else
  (when (player-on)
    (trigger performed)
    (wait 60)
    (unless (or tomorrow:stage-paid (= (grade) 0))
      (tomorrow stage-paid)
      (sound item)
      (if (= (grade) 4)
        (do (give-money 50) (say "Coins rain on the stage: 50 gold!"))
        (if (= (grade) 3)
          (do (give-money 30) (say "Coins land on the stage: 30 gold."))
          (if (= (grade) 2)
            (do (give-money 15) (say "A few coins roll up: 15 gold."))
            (do (give-money 5) (say "One coin rolls up: 5 gold."))))))))

(test "a tip by how it's played, once a day"
  (give pan-flute)
  (at 12 4)
  (play (down left right down))
  (shot stage)
  (expect (said "50 gold"))
  (expect (= (money) 50))
  (play (down left right down))
  (expect (= (money) 50))
  (sleep)
  (at 12 4)
  (play (down x down x))
  (expect (not (said "50 gold")))
  (expect (< (money) 100)))

(test "a song learnt will do too; off the stage nobody pays"
  (give pan-flute)
  (learn-song twinkle)
  (at 12 5)
  (play twinkle)
  (expect (= (money) 0))
  (at 12 4)
  (play twinkle)
  (expect (> (money) 0)))
