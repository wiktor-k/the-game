; Songs for the Pan Flute:
; (song id "Name" (notes …) (beats …) "About it." [(map …)] [(battle …)])
; - notes: the buttons playing them, low to high: down left right up a x y
;   (G A B C D E F); 3 to 13 of them. No song ends the way another goes.
; - beats: how long each note lasts when the song plays back, in tenths of
;   a second, 1 to 20.
; - map: what it does played on the map, if anything: sleep (monsters
;   nearby fall asleep: no fight unless struck first), dance (monsters
;   nearby dance, seeing nothing, till the map's left), clear (the day's
;   rain clears), rain (it rains for the day, on a map with rain) or (visit
;   map who): who, someone of that map, comes beside the party, wherever it
;   is, does their (on event visit …), and is gone.
; - battle: what it does played in battle, if anything: sleep (the monsters
;   but a boss lose their next turn, each if it nods off: more often than
;   not, and half as often each time it has already), slow (theirs come
;   half as often for three turns, as an ice scroll's), or a dish's boost
;   on everyone standing, half as strong (haste, guard, power, regen,
;   focus).
; - learnt by playing it after (teach-song id) shows its notes; once
;   played, nearby NPCs' (on song id …) sections run.

; Brahms' Lullaby, slow, in three.
(song lullaby "Lullaby"
  (notes left left up left left up left up y x a a up)
  (beats 3 3 9 3 6 12 3 3 6 9 3 6 9)
  "Soft and slow. Monsters nearby nod off." (map sleep) (battle sleep))
; Grieg's Morning Mood, lilting, long and short.
(song sun "Sun Song"
  (notes a right left down left right a right left down left right)
  (beats 4 2 4 2 4 2 4 2 4 2 4 6)
  "Bright and slow, like a morning. The clouds part." (map clear) (battle regen))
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
; Grieg's In the Hall of the Mountain King, its opening: trolls creeping
; in their hall.
(song mountain "Mountain King"
  (notes left right up a x up x)
  (beats 3 3 3 3 3 3 6)
  "Trolls creeping, then stomping. Monsters can't help but dance." (map dance) (battle slow))
; It's Raining, It's Pouring, the nursery rhyme's first line.
(song raining "It's Raining"
  (notes up up left a up left)
  (beats 3 6 3 3 6 8)
  "A nursery rhyme. Clouds gather and it rains." (map rain))
; Chopin's Raindrop Prelude, its opening, a semitone down (D-flat major
; to C); the rhythm by ear, slow and dotted.
(song raindrop "Raindrop"
  (notes x up down left right up a x y)
  (beats 12 4 4 6 2 4 4 4 12)
  "Slow and steady, like drops on a roof. It starts to rain." (map rain))

(song miki "Dark melody"
  (notes down left up right y x left up right down y x a)
  (beats 5 3 3 3 3 3 3 3 3 3 3 3 5)
  "a")
; Pop Goes the Weasel, how it ends. Hako's.
(song weasel "Pop, Weasel"
  (notes x left up right down)
  (beats 7 4 2 4 7)
  "Pop! Someone's listening for it." (map (visit shio-club Hako)))
