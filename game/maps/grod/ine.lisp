; Ine, keeping the pilgrims' inn in Grod: a bed for ten gold, or for a song.
; Nobody's come since the pass was snowed in; once the shrine's bells are
; heard again (shrine-sumire), pilgrims do.
(on interact
  (face player)
  (if shrine-sumire
    (say "Ine: Full house! ...Nearly. One's always yours.")
    (say "Ine: Six beds, and not a crease in them."))
  (unless here:ine-song
    (say "Ine: Ten gold, or a song. Pilgrims pay in songs."))
  (ask "Stay the night?"
    ("Yes"
      (unless here:ine-song
        (when (< (money) 10)
          (say "Ine: Then sing me something.")
          (end))
        (take-money 10))
      (clear here:ine-song)
      (with bed (sleep))
      (heal)
      (if shrine-sumire
        (say "Ine: They talked half the night. I heard every word.")
        (say "Ine: You've slept in one! Now I've one to make. Thank you.")))
    ("No")))

(on song else
  (face player)
  (emote love)
  (set here:ine-song)
  (say "Ine: That's the night paid for."))

(on cast scan
  (think "Corner, corner, fold, smooth. Corner, corner, fold..."))

(test "a bed for ten gold, or a song"
  (join rin)
  (wound 1)
  (interact)
  (answer "Yes")
  (expect (said "sing me something"))
  (give-money 10)
  (interact)
  (answer "Yes")
  (expect (said "one to make"))
  (expect (full-hp))
  (expect (= (money) 0))
  (give pan-flute)
  (learn-song raindrop)
  (at Ine)
  (play raindrop)
  (expect (said "paid for"))
  (interact)
  (answer "Yes")
  (expect (said "one to make")))

(test "full, once the bells are heard again"
  (set shrine-sumire)
  (at Ine)
  (interact)
  (expect (said "Full house"))
  (press b)
  (shot grod-inn-full))
