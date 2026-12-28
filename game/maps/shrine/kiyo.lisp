; Kiyo, at the foot of the trail with something hot: a pilgrim of forty
; winters, who's never seen snow here before.
(on interact
  (face player)
  (if shrine-open
    (say "I heard them! Three bells, all the way down here. You heard them too?")
    (if met-kiyo
      (one-of
        (say "I listen every evening. Nothing but wind.")
        (say "My knees say it'll snow. My knees are very late."))
      (do
        (set met-kiyo)
        (say "Forty winters I've walked up there, and never needed boots."
             "It doesn't snow here. Not while the bells ring."))))
  (say "Something hot, before you go?")
  (shop (off here:kiyo-off) noodles hot-pot ginseng spring-water)
  (face right))

; The bells' tune (bell-1.lisp), that he's come to hear.
(on song (a right down)
  (face player)
  (emote love)
  (set here:kiyo-off 30)
  (say "That's them! That's how they go! Sit. Have something hot.")
  (face right))
(on song else (notes) (emote smile))

(test "something hot; what she says of the snow, and the bells"
  (at Kiyo)
  (interact)
  (expect (said "Not while the bells ring"))
  (expect (sells noodles))
  (press b)
  (set shrine-open)
  (interact)
  (expect (said "I heard them")))
