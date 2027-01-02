; The Hayate's hand, swabbing its deck, who knows a password
; (auction/door.lisp); not there while Mizuki's short of crew (hand-ashore).
(on start
  (loop
    (walk right 1)
    (wait 90)
    (walk left 1)
    (wait 60)))

(on interact
  (face player)
  (when slime-aboard
    (say "It swabs after me. It's wetter than before. I've said nothing. It looks so happy.")
    (end))
  (if crew-wanted
    (say "Swab the deck, she says. With what, she hasn't asked. Yet.")
    (say "Swab the deck, she says. It rained this morning.")))

(on cast scan
  (if auction-known
    (think "Left, right. If I stop, she'll remember the ropes.")
    (do
      (think "Knock. Right, right, up, left, A. If the captain asks, I swab.")
      (hint code right right up left a))))
