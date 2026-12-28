; Akane at her gran's the day the party comes: supper, cards, and the boat
; again. Gone in the morning (gran.lisp).
(include "akane-plays.lisp")

(const play "Cards")

(on start (when kurogane-night (hide)))
(on interact
  (face player)
  (say "Akane: Eat, eat! Before it goes cold. Before the boat goes.")
  (ask "And?"
    (when (enough-cards) ("{play}" (trigger play)))
    ("Tonight?" (say "Akane: Tonight I'm early to bed. That's all. That's all it is."))
    ("Nothing"))
  (face down))

(on cast scan
  (think "Gran, warm. Hana, here. The kid won twice. It's been a good day."))

(test "supper, and a game"
  (set met-akane)
  (give card-case (mouse-card 5))
  (at Akane)
  (interact)
  (expect (said "Before the boat goes"))
  (answer "{play}")
  (expect (up cards)))
