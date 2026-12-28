; The Hayate's bosun, who keeps an eye on the crew: where they've got to,
; when Mizuki wants them.
(on interact
  (face player)
  (when (and crew-wanted (not hayate-paid))
    (if (and dozer-aboard pair-aboard (not hand-ashore))
      (say "All aboard. I've hidden the shore from them.")
      ; Those still ashore.
      (do
        (unless dozer-aboard (say "One's still ashore, snoring."))
        (unless pair-aboard (say "Two are still at the tavern, arguing about it."))
        (when hand-ashore (say "One's still knocking on doors he shouldn't."))))
    (end))
  (when hayate-sailed
    (say "We've forgotten how to do anything but wait. It's coming back.")
    (end))
  (if (and shio-lamp-lit (not here:bosun-news))
    (do
      (set here:bosun-news)
      (say "Captain saw the lamp and had us coil every rope. Twice."))
    (say "Captain says wait. We wait very well by now.")))

(on cast scan
  (think "The captain says good morning to the barnacles. By name."))
