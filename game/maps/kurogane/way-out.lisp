; The stairs up from the mine's lower levels: the one above is gone, grown
; anew when next entered, so they lead out, and say so first. The top one's
; just lead out. Nothing attacks while it's asked.
(on touch
  (lock)
  (ask "Leave the mine?"
    ("Yes" (warp kurogane mine))
    ("No")))

(test "asked first, then out"
  (map mine-4)
  (at 4 15)
  (press up 20)
  (expect (offers "Yes"))
  (answer "No")
  (expect (on-map mine-4))
  (press down)
  (press up 20)
  (answer "Yes")
  (expect (on-map kurogane)))
