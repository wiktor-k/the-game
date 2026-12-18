; Songs for the Pan Flute:
; (song id "Name" (notes …) (beats …) "About it." [(battle …)])
; - notes: the buttons playing them, low to high: down left right up a x y
;   (G A B C D E F); 3 to 13 of them. No song ends the way another goes.
; - beats: how long each note lasts when the song plays back, in tenths of
;   a second, 1 to 20.
; - battle: what it does played in battle, if anything: sleep (the
;   monsters but a boss lose their next turn), or a dish's boost on
;   everyone standing, half as strong (haste, guard, power, regen, focus).
; - learnt by playing it after (teach-song id) shows its notes; once
;   played, nearby NPCs' (on song id …) sections run. Two do something of
;   their own (see game/README.md): sun, which clears the rain away, and
;   lullaby, which puts the monsters nearby to sleep.

; Brahms' Lullaby, slow, in three.
(song lullaby "Lullaby"
  (notes left left up left left up left up y x a a up)
  (beats 3 3 9 3 6 12 3 3 6 9 3 6 9)
  "Soft and slow. Monsters nearby nod off." (battle sleep))
; Grieg's Morning Mood, lilting, long and short.
(song sun "Sun Song"
  (notes a right left down left right a right left down left right)
  (beats 4 2 4 2 4 2 4 2 4 2 4 6)
  "Bright and slow, like a morning. The clouds part." (battle regen))
; Beethoven's Ode to Joy, steady.
(song joy "Ode to Joy"
  (notes right right up a a up right left down down left right)
  (beats 4 4 4 4 4 4 4 4 4 4 4 6)
  "A happy tune." (battle power))
; Twinkle, Twinkle, Little Star, its first line.
(song twinkle "Twinkle"
  (notes down down a a x x a)
  (beats 4 4 4 4 4 4 8)
  "A nursery tune, for falling asleep." (battle focus))
; Frere Jacques, Are You Sleeping?
(song frere "Frere Jacques"
  (notes down left right down down left right down right up a)
  (beats 4 4 4 4 4 4 4 4 4 4 8)
  "A round for waking up." (battle haste))
; Wagner's Bridal Chorus.
(song bridal "Bridal Chorus"
  (notes down up up up down a right up)
  (beats 5 4 1 10 5 4 1 10)
  "Here comes the bride." (battle guard))
