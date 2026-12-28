(on interact
  (face player)
  (say "Careful! It takes ten of us to shift a tree like that."
       "And all ten are up every night, chasing things back into the mine."))

(on cast steal
  (steals (onigiri 60) (noodles 45) (roast-meat 40) (money 50 35)
    (else (face player) (say "Ten of us on this tree, and you go through my pockets?"))))
