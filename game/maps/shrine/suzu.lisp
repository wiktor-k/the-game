; Suzu, out of her barrel, with what Sumire hid along with her: the scroll
; that calls monsters, only Hana's to read.
(on event suzu-out
  (show)
  (emote crying)
  (wait 60)
  (face player)
  (say "Suzu: I kept quiet! I counted. I got to nine thousand.")
  (trigger suzu-gives))
(on event suzu-gives
  (set suzu-gave)
  (emote dots)
  (wait 40)
  (say "Suzu: Sumire pushed this in after me. She said don't read it out loud. So I only read it quiet."
    "Something in the woods went quiet too.")
  (give call-scroll))
; Soup, from Hinoki (tome.lisp).
(on event supper (emote love))
(on interact
  (face player)
  ; Out before she had it to give.
  (unless suzu-gave (trigger suzu-gives) (end))
  (if shrine-open
    (say "You rang them right. You only got them wrong a bit.")
    (say "Sumire's inside. She shut the gate. It only listens to the bells.")))

(test "out before she had the scroll to give, she gives it when asked, once"
  (set shrine-suzu)
  (warp shrine gate)
  (at Suzu)
  (interact)
  (expect (said "read it quiet"))
  (expect (has call-scroll))
  (interact)
  (expect (said "Sumire's inside")))
