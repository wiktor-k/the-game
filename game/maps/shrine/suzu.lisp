; Suzu, out of her barrel.
(on event suzu-out
  (show)
  (emote crying)
  (wait 60)
  (face player)
  (say "Suzu: I kept quiet! I counted. I got to nine thousand."))
(on interact
  (face player)
  (if shrine-open
    (say "You rang them right. You only got them wrong a bit.")
    (say "Sumire's inside. She shut the gate. It only listens to the bells.")))
