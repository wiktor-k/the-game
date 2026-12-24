; The Burrow's musician: plays all the time; a song on request.

(const sad "Sad")

(on start
  (loop
    (notes)
    (wait 40)))
(on interact
  (face player)
  ; His old flute, once; then his songs, one a visit, each till it's
  ; played right.
  (unless (knows-song lullaby)
    (unless (has pan-flute)
      (say "Kappa: You've got a listening face. Here, my old flute.")
      (give pan-flute))
    (say "Kappa: The Lullaby. Play it after me.")
    (teach-song lullaby)
    (if (knows-song lullaby)
      (say "Kappa: Play it near something mean, and watch it nod off.")
      (say "Kappa: Not quite. Again whenever you like."))
    (end))
  (unless (knows-song sun)
    (say "Kappa: Another? The Sun Song, for rainy days.")
    (teach-song sun)
    (if (knows-song sun)
      (say "Kappa: Play it out in the rain.")
      (say "Kappa: Not quite. Again whenever you like."))
    (end))
  (unless (knows-song joy)
    (say "Kappa: One more, just for joy.")
    (teach-song joy)
    (unless (knows-song joy)
      (say "Kappa: Not quite. Again whenever you like."))
    (end))
  (ask "Kappa: A song for you? Something sad, or something happy?"
    ("{sad}"
      (music "7 - Sad Theme")
      (emote sad)
      (say "Kappa: Slow, then. For rainy days."))
    ("Happy"
      (music "20 - Good Time")
      (emote grin)
      (say "Kappa: Quick, then! Tap along."))
    ("Nothing"
      (music)
      (say "Kappa: My own tune, then."))))

; Someone played on the stage (stage.lisp): for a perfect song, his card,
; once.
(on event performed
  (face right)
  (if (= (grade) 4)
    (do
      (emote star)
      (notes)
      (when (and (has card-case) (not got-kappa-card))
        (set got-kappa-card)
        (say "Kappa: Now that's a song. Here, my card!")
        (give kappa-card)))
    (when (>= (grade) 2) (emote grin)))
  (wait 90)
  (face down))

(on cast scan
  (think "Funny how every tune there is fits on seven reeds."))

; Songs played nearby: he nods off to the Lullaby and plays along with
; the others.
(on song lullaby (face player) (emote sleepy))
(on song sun (face player) (emote grin) (notes))
(on song joy (face player) (emote star) (notes))

(test "teaches his songs, one a visit, each till it's played right"
  (interact)
  (press down)
  (expect (not (up flute)))
  (interact)
  (expect (said "Not quite"))
  (expect (has pan-flute))
  (expect (not (knows-song lullaby)))
  (interact)
  (play lullaby)
  (expect (said "nod off"))
  (interact)
  (play sun)
  (expect (said "in the rain"))
  (interact)
  (play joy)
  (expect (and (knows-song lullaby) (knows-song sun) (knows-song joy)))
  (interact)
  (answer "{sad}")
  (expect (said "rainy days")))

(test "Scan reads his mind"
  (learn scan)
  (cast scan)
  (expect (thought "seven reeds")))

(test "his card for a perfect song on the stage, once"
  (give pan-flute card-case)
  (at 12 4)
  (play (down left right down))
  (expect (said "my card"))
  (expect (has-card kappa-card))
  (play (down left right down))
  (expect (not (said "my card"))))
