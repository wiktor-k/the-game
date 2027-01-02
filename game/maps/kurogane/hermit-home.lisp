; The hermit back by his hut, the Tengu beaten; no, he's never met him.
(on interact
  (face player)
  (once hermit-bump
    (say "Hermit: This bump? I slipped. On a leaf.")
    (face down)
    (end))
  (one-of
    (say "Hermit: The Tengu, beaten? I heard he let you.")
    (say "Hermit: He reads poems up there, they say. To the clouds. They rained.")
    (say "Hermit: You read more slowly now. Good."))
  (face down))

(on cast scan
  (think "Read, cover to cover. ...I should write another."))

(test "a bump, and what he's heard"
  (set tengu-lesson)
  (set hermit-gone)
  (set tengu-beaten)
  (at Hermit-home)
  (interact)
  (expect (said "On a leaf"))
  (interact)
  (expect (not (said "On a leaf"))))
