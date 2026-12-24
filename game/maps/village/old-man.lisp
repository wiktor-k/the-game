(on interact
  (face player)
  ; What's going round, once a visit.
  (unless here:ben-news
    (set here:ben-news)
    (if shrine-sumire
      (say "The bells are back. Cabbages like them. Don't laugh.")
      (when met-hana
        (say "Half the hill came down across the river. Forty years I've looked at it, and never a pebble."))))
  (if (not met-old-man)
    (do
      (say "Ah, a visitor! I'm Ben. There's a bridge down south."
           "You can walk over it... or under it, along the river bank."
           "You look tired. Take this yakitori. Press X to open your bag.")
      (give yakitori)
      (set met-old-man))
    (if (not ben-seeds)
      (do
        (say "Still here? Fancy a bit of gardening, then? Here, some seeds.")
        (give (turnip-seeds 3) (carrot-seeds 2))
        (say "Plant them in soft soil. They'll be ready the next day."
             "If you want more, they're 10 gold a bag.")
        (set ben-seeds))
      (do
        (say "Still here? The river won't cross itself. Seeds?")
        (shop turnip-seeds carrot-seeds cabbage-seeds)))))

; Scanned: his ring, hidden at home (a secret chest there, its code too).
(on cast scan
  (think "My Dew Ring's locked away beside the dresser at home. Up, down, A, like hoeing. Safe from the cabbages."))
