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
      "If you go, take this dojo's ring from the chest.")
    ; With Rin along: his quick draw, for her.
    (if (and (in-party rin) (not got-draw-scroll))
        (do
          (say "Rin. Your hands have grown quick."
            "My quick draw, written down. Put it in your blade and learn it.")
          (say "Rin: ...You hate writing." "Master: I do.")
          (give draw-scroll)
          (set got-draw-scroll))
        (say "Rin still drops her left hand when she's winning. Stand on that side of her."))))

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
