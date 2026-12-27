; Shimi, the Low Tide's bookworm ("paper fish", what eats old books), on its
; carpet: he eats scrolls, and a monster of the player's Cards knows what was
; in them, whichever of its cards calls it.
(on interact
  (face player)
  (unless (has card-case)
    (say "Shimi: No monsters? Then who'd listen?")
    (end))
  (one-of
    (say "Shimi: Paper! Did you bring paper?")
    (say "Shimi: I read, they listen. Then I eat."))
  (teach-monsters)
  (sound page)
  (hop)
  (sound page)
  (hop)
  (sound page)
  (hop)
  (one-of
    (say "Shimi: Mm. Dusty.")
    (say "Shimi: A bit dry in the middle.")
    (say "Shimi: I didn't see that ending coming.")))

(on cast scan
  (think "I've never read a book. I've finished hundreds."))

(test "a monster taught, for its scrolls, once there are enough"
  (interact)
  (expect (said "who'd listen"))
  (give card-case (flam-card 2))
  (give (heal-scroll 9))
  (interact)
  (expect (up teaching))
  (press a)
  (press a)
  (press b)
  (press b)
  (expect (not (up teaching)))
  (expect (= (count heal-scroll) 9))
  (give heal-scroll)
  (interact)
  (press a)
  (shot teach)
  (press a)
  (press a)
  (expect (not (up teaching)))
  (expect (not (has heal-scroll))))
