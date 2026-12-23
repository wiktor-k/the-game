; Sen, fishing off the first pier.
(on event wind
  (face player)
  (emote alert)
  (say "Sen: Not on the pier! You'll call the wind... there. You've called it.")
  (face left))

(on interact
  (face player)
  (one-of
    (say "Bites are good off the end. Octopus, if you've the arms for it.")
    (say "No music out here. My uncle hummed once. We found his hat."))
  (face left))
