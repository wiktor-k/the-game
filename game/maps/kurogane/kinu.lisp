; Kinu, the smith, back at her anvil: iron, what goes with it, and something
; hot for miners.
(on interact
  (face player)
  ; Of runes, to who has them, once a visit.
  (when (and (has runes) (not here:kinu-runes))
    (set here:kinu-runes)
    (say "Kinu: Pa had {runes-fire} on his hammer, and {icon rp}{icon rt} under it. It never went cold."))
  (say "Kinu: Iron. It's got to be good for something.")
  (shop sword big-sword chain-mail sword-guard meat-stew roast-meat ginseng))

(on cast scan
  (think "He hit the cold side every time. I could've told him. I nearly did."))

(on cast steal
  (steals (ore 60) (money 60 20) (iron-anklet 8)
    (else (face player) (say "Kinu: I was five moons in a mine with a demon. Put it back."))))

(test "open again, once she's back"
  (set akane-saved)
  (interact)
  (expect (sells big-sword))
  (expect (sells sword-guard)))

(test "a word about runes, to who has them"
  (set akane-saved)
  (give runes)
  (interact)
  (expect (said "never went cold")))
