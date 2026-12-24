; The start screen's script: an NPC nobody sees, alone on the start
; screen's own map.
; - (on start …): runs as the start screen comes up; its (music …) plays
;   there, and without one it's quiet.
; - (on event credits …): what Credits shows, before the choices come back.
; - (on event new-game …): New Game, the start screen still behind it: who
;   joins the party, what's said, and last (wake map point), where the
;   game begins.

(on start (music "22 - Dream"))

(on event new-game
  (fade out)
  (join hiro)
  (say "Up you get, dear!"
       "The elder's asked for you twice already.")
  (wake home bed-side))

(on event credits
  (page "StarCube"
        ""
        "Art, music, sound:"
        "Ninja Adventure"
        "by Pixel-boy & AAA"
        "(CC0)"
        "pixel-boy.itch.io"))
