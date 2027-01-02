; Nao, washing by the river in Grod: who comes through, and who doesn't.
(on interact
  (face player)
  (if shrine-sumire
    (one-of
      (say "Pilgrims! Twelve of them. I've never washed so many socks.")
      (say "Three notes over the mountain, and next thing, sandals all down the road."))
    (one-of
      (say "The pass is snowed in. Not one pilgrim since. Ine still makes her beds.")
      (say "They've mended the bridge. For a while, people went under it.")))
  (face down))

(on cast scan
  (think "One sock. There's always one sock."))
