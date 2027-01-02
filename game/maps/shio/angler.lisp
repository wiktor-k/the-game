; An old angler at the end of the short pier.
(on interact
  (face player)
  ; Of runes, to who has them, once a visit.
  (when (and (has runes) (not here:angler-runes))
    (set here:angler-runes)
    (say "{icon bt}{icon bd}, cut into the rod. My father's. It casts to the far rock by itself.")
    (face right) (end))
  ; What's going round, once a visit.
  (when (and shio-lamp-lit (not here:angler-news))
    (set here:angler-news)
    (say "That lamp's on the water all night. The big one came up to look at it. So did I.")
    (face right)
    (end))
  (one-of
    (say "Six days, six fish. Five went to the frog.")
    (say "The young reel. I wait. The fish gets bored first."))
  (face right))

(on cast scan
  (think "If I ever catch the big one, I'll have no reason to come here."))

(test "a word about runes, to who has them"
  (give runes)
  (interact)
  (expect (said "far rock")))
