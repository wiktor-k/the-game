; Renzo, the old priest by the frog's square.
(on interact
  (face player)
  (one-of
    (say "The day's first catch goes to the frog. Skip it, and the sea skips you.")
    (say "No music on the piers. Music calls the wind, and the wind calls for roofs.")
    (say "People leave the frog fish. The cats leave the frog bones. Everyone's pious."))
  (face up))

; Songs played nearby, off the piers.
(on song else (emote content))
