; Suzu, out of her barrel, with what Sumire hid along with her: the scroll
; that calls monsters, only Hana's to read.
(on event suzu-out
  (show)
  (emote crying)
  (wait 60)
  (face player)
  (say "Suzu: I kept quiet! I counted. I got to nine thousand.")
  (emote dots)
  (wait 40)
  (say "Suzu: Sumire pushed this in after me. She said don't read it out loud. So I only read it quiet."
    "Something in the woods went quiet too.")
  (give call-scroll))
(on interact
  (face player)
  (if shrine-open
    (say "You rang them right. You only got them wrong a bit.")
    (say "Sumire's inside. She shut the gate. It only listens to the bells.")))
