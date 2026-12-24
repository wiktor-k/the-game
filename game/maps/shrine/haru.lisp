; Haru, who tends the lotus: out cold till someone casts Care on him.
(on start
  (unless shrine-haru
    (stance down)
    (loop
      (one-of (wait 240) (wait 330) (wait 420))
      (when shrine-haru (break))
      (emote dizzy))))
(on interact
  ; What the party does with its cards, once a visit: those who are up hear.
  ; A card played with gains levels, and calls a stronger monster.
  (when (and shrine-haru (and (has card-case) (not here:haru-cards)))
    (set here:haru-cards)
    (face player)
    (emote gasp)
    (trigger cards-played)
    (wait 90)
    (say "Haru: A GAME? We press them like flowers, so that they'd come when they're called.")
    (emote dots)
    (wait 90)
    (say "Haru: ...Though the ones you've played do look stronger for it. Don't tell Suzu.")
    (end))
  (if shrine-haru
    (do
      (face player)
      (say "The roots are fine. Roots are stubborn."))
    (do
      (unless (can-cast heal) (say "He's cold, but breathing."))
      (take-spell))))
(on cast heal
  (when shrine-haru (emote smile) (end))
  (set shrine-haru)
  (stance stand)
  (face player)
  (emote dizzy)
  (wait 40)
  (say "Haru: The lotus shut before he came. An hour before. How did they know?"))
(on cast else)

; Soup, from Hinoki (tome.lisp).
(on event supper (when shrine-haru (emote love)))

(test "what they do with cards down there, once a visit"
  (set shrine-haru)
  (interact)
  (expect (said "Roots are stubborn"))
  (give card-case)
  (interact)
  (expect (said "come when they're called"))
  (expect (said "stronger for it"))
  (interact)
  (expect (said "Roots are stubborn")))
