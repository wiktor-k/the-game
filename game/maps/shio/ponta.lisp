; Ponta, in a tanuki mask: he shows buttons one after another, and you do
; as he does. Longer each time; a prize the first time each is done.
(on interact "play"
  (face player)
  (say "Ponta: Do as I do! How long?")
  (ask ""
    ("Short"
      (simon "Now you!" 4 arrows)
      (if (success)
        (do (emote star) (if ponta-short (say "Easy, huh? Go longer.") (do (set ponta-short) (give cookie))))
        (do (emote grin) (say "Nope! That was me, not you."))))
    ("Longer"
      (simon "Now you!" 6 arrows)
      (if (success)
        (do (emote star) (if ponta-longer (say "Good fingers!") (do (set ponta-longer) (give honey))))
        (do (emote grin) (say "So close. So wrong."))))
    ("All buttons"
      (simon "Now you!" 8)
      (if (success)
        (if ponta-all
          (do (emote love) (say "Are you sure YOU'RE not wearing the mask?"))
          (do
            (emote gasp)
            (say "Nobody's ever done that one!")
            (when (has card-case)
              (set ponta-all)
              (give ponta-card))))
        (do (emote grin) (say "My gran does this one. Asleep."))))
    ("No")))

(on cast scan
  (think "Left, up, left... don't lose count, don't lose count."))

; Any tune, and he nods along.
(on song else (notes) (emote grin))

; Stolen from: now it's he who does as you do, in a fight. Something for
; beating him at that, once.
(on cast steal
  (lock)
  (face player)
  (emote grin)
  (say "Ponta: My turn! I'll do as YOU do!")
  (fight Ponta ponta)
  (when (failure)
    (emote grin)
    (say "Ponta: You fell down first. You lose!"))
  (when (success)
    (emote dizzy)
    (once ponta-copied
      (say "Ponta: You do too many things! Here, it does it better than me.")
      (give mirror-scroll)
      (end))
    (say "Ponta: Ow. Why do you do THAT?")))

(test "as Ponta does, short and right, then wrong"
  (at Ponta)
  (interact)
  (answer "Short")
  (shot ponta-asks)
  (simon win)
  (expect ponta-short)
  (expect (has cookie))
  (interact)
  (answer "Longer")
  (simon lose)
  (expect (not ponta-longer)))

(test "all the buttons, for his card"
  (give card-case)
  (at Ponta)
  (interact)
  (answer "All buttons")
  (simon win)
  (expect (has-card ponta-card)))

(test "stolen from, he does as you do"
  (learn steal)
  (at Ponta)
  (cast steal)
  (expect (said "as YOU do"))
  (expect (up fight))
  (fight lose)
  (expect (said "You lose"))
  (expect (not (has mirror-scroll)))
  (walk-to Ponta)
  (cast steal)
  (fight win)
  (expect (= (count mirror-scroll) 1))
  (walk-to Ponta)
  (cast steal)
  (fight win)
  (expect (= (count mirror-scroll) 1)))
