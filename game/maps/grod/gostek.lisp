; The other one at the counter, who knows his slimes.
(on interact
  (face player)
  (if slime
    (say "As big as a house, they say, and gone. Green or blue? Nobody can tell me!")
    (one-of
      (say "Green slimes are stronger than blue ones, but slower.")
      (say "There's a guy in there who shouts about a king. I've never seen a slime with a crown.")))
  (face up))

(on cast scan
  (think "Slurping is how you thank the cook. I'm very thankful."))
