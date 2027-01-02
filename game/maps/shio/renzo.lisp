; Renzo, the old priest, by the stone frog.
(on interact
  (face player)
  ; Of runes, to who has them, once a visit.
  (when (and (has runes) (not here:renzo-runes))
    (set here:renzo-runes)
    (say "Over a sickbed we hang {icon gp}{icon go}. My neighbour hung it the other way round. We no longer visit.")
    (face up) (end))
  ; What's going round, once a visit.
  (when (and shrine-sumire (not here:renzo-news))
    (set here:renzo-news)
    (say "Three notes over the mountain this morning. The frog was wet, and it hadn't rained.")
    (face up)
    (end))
  (one-of
    (say "The day's first catch goes to the frog. Skip it, and the sea skips you.")
    (say "No music on the piers. Music calls the wind, and the wind calls for roofs.")
    (say "People leave the frog fish. The cats leave the frog bones. Everyone's pious."))
  (face up))

(on cast scan
  (think "I ate the first fish once. I was six. I've been waiting ever since."))

; Songs played nearby, off the piers.
(on song else (emote content))

(test "a word about runes, to who has them"
  (give runes)
  (interact)
  (expect (said "sickbed")))
