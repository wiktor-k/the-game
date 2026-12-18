; Songs for the Pan Flute: (song id "Name" (notes …) "About it.")
; - notes: the buttons playing them, low to high: down left right up a x y
;   (C D E G A, then C D an octave up); 3 to 12 of them. No song ends the
;   way another goes.
; - learnt by playing it after (teach-song id) shows its notes; once
;   played, nearby NPCs' (on song id …) sections run. Two do something of their own (see game/README.md):
;   sun, which clears the rain away, and lullaby, which puts the monsters
;   nearby to sleep.
(song lullaby "Lullaby" (notes a up right a up right)
  "Soft and slow. Monsters nearby nod off.")
(song sun "Sun Song" (notes right up y right up y)
  "Bright and quick. The clouds part.")
