; Tetsu, a slime, behind the king of them: Spring Water brings him back
; (tetsu-back.lisp). Slime-y, who came along from here once, is home for good.
(on start
  (when (in-party Knight) (leave Knight))
  (loop
    (one-of (wait 120) (wait 200))
    (hop)))

(on event king-falls
  (emote alert)
  (hop))

(on interact
  (face player)
  (emote angry)
  (say "Blop. Blop! ...BLOP.")
  (when (has spring-water)
    (pick-item "Pour what?"
      (spring-water
        (lock)
        (take spring-water)
        (sound heal)
        (emote gasp)
        (wait 60)
        (flash)
        (trigger uncursed)
        (hide)))))

(on cast scan
  (think "Forty years a smith, and now: no HANDS."))

(test "Spring Water, and he's himself again, and off to his forge"
  (no-monsters)
  (interact)
  (expect (said "BLOP"))
  (shot tetsu-slime)
  (expect (not (up menu)))
  (give spring-water)
  (interact)
  (pick spring-water)
  (expect (said "Two of them"))
  (expect tetsu-forge)
  (expect (not (has spring-water)))
  (expect (goal "Tetsu's forge"))
  (warp grod forge-door)
  (press up 30)
  (expect (on-map grod-forge)))
