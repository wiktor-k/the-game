; Sen, fishing off the first pier.
(on event wind
  (face player)
  (emote alert)
  (say "Sen: Not on the pier! You'll call the wind... there. You've called it.")
  (face left))

(on interact
  (face player)
  ; What's going round, once a visit.
  (when (and shio-lamp-lit (not here:sen-news))
    (set here:sen-news)
    (say "Misaki's lit. Good for ships. Now the fish can see my face.")
    (face left)
    (end))
  (one-of
    (say "Good bites off the end. Octopus, if you've the arms.")
    (say "No music here. Uncle hummed once. We found his hat."))
  (face left))

(on cast scan
  (think "It was a good hat."))
