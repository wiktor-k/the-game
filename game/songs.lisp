; Songs for the Pan Flute: (song id "Name" (notes …) "About it.")
; - notes: the buttons playing them, low to high: down left right up a x y
;   (G A B C D E F); 3 to 12 of them. No song ends the way another goes.
; - learnt by playing it after (teach-song id) shows its notes; once
;   played, nearby NPCs' (on song id …) sections run. Two do something of
;   their own (see game/README.md): sun, which clears the rain away, and
;   lullaby, which puts the monsters nearby to sleep.

; Brahms' Lullaby.
(song lullaby "Lullaby" (notes left left up left left up left up y x a a)
  "Soft and slow. Monsters nearby nod off.")
; Grieg's Morning Mood.
(song sun "Sun Song" (notes a right left down left right a right left down left right)
  "Bright and slow, like a morning. The clouds part.")
; Beethoven's Ode to Joy.
(song joy "Ode to Joy" (notes right right up a a up right left down down left right)
  "A happy tune.")
