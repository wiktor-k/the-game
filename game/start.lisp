; The start screen's script: an NPC nobody sees, on no map.
; - (on start …): runs as the start screen comes up; its (music …) plays
;   there, and without one it's quiet.
; - (on event credits …): what Credits shows, before the choices come back.

(on start (music "22 - Dream"))

(on event credits
  (page "StarCube"
        ""
        "Art, music, sound:"
        "Ninja Adventure"
        "by Pixel-boy & AAA"
        "(CC0)"
        "pixel-boy.itch.io"))
