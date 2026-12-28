(on interact
  (face player)
  ; What's going round, once a visit.
  (unless here:monk-news
    (set here:monk-news)
    (if shrine-sumire
      (say "You've all come back standing straighter. That isn't my doing.")
      (when met-hana
        (say "Quick hands, and no anger in them. Somebody trained that ninja well, and long."))))
  (if (not (has gold-cup))
    (say "Something has been moving down the mine at night."
      "If you go, take this dojo's ring from the {highlight chest}.")
    ; With Rin along: his quick draw, for her.
    (if (and (in-party rin) (not got-draw-scroll))
        (do
          (say "Rin. Your hands have grown quick."
            "My quick draw, written down. Put it in your blade and learn it.")
          (say "Rin: ...You hate writing." "Master: I do.")
          (give draw-scroll)
          (set got-draw-scroll))
        ; Then what she's worst at.
        (if (and (in-party rin) shrine-sumire (not got-still-scroll))
          (do
            (lock)
            (say "Rin. You still can't wait." "This one is nothing but waiting.")
            (say "Rin: ...How long?" "Master: You'll know.")
            (give still-scroll)
            (set got-still-scroll))
          (say "Rin still drops her left hand when she's winning. Stand on that side of her.")))))

(on cast steal
  (steals (onigiri 30) (spring-water 20) (ginseng 15) (wall-scroll 4)
    (else (face player) (say "Your shoulder moved first.")))
  (when (success) (face player) (say "I let you have that.")))

; Songs played nearby.
(on song lullaby (emote content))
(on song joy (face player) (emote smile))

(test "his quick draw for Rin, once the Gold Cup's back"
  (give gold-cup)
  (at monk)
  (interact)
  (expect (not (has draw-scroll)))
  (join rin)
  (at monk)
  (interact)
  (expect (said "quick draw"))
  (expect (= (count draw-scroll) 1))
  (at monk)
  (interact)
  (expect (= (count draw-scroll) 1)))

(test "his other scroll for Rin, once they're back from the shrine"
  (give gold-cup)
  (join rin)
  (set got-draw-scroll)
  (at monk)
  (interact)
  (expect (not (has still-scroll)))
  (set shrine-sumire)
  (at monk)
  (interact)
  (expect (said "nothing but waiting"))
  (expect (= (count still-scroll) 1))
  (at monk)
  (interact)
  (expect (= (count still-scroll) 1)))
