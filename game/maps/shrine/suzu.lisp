; Suzu, out of her barrel.
(on event suzu-out
  (show)
  (emote crying)
  (wait 60)
  (face player)
  (say "Suzu: I kept quiet! I counted. I got to nine thousand."
    "Sumire put me in. She said wait till it's quiet out there. It was quiet for AGES."))
; Soup, from Hinoki (tome.lisp).
(on event supper (emote love))
(on interact
  (face player)
  (if shrine-open
    (say "You rang them right. You only got them wrong a bit.")
    (say "Sumire's inside. She shut the gate. It only listens to {highlight the bells}.")))

(test "where Sumire is"
  (set shrine-suzu)
  (warp shrine gate)
  (at Suzu)
  (interact)
  (expect (said "Sumire's inside")))
