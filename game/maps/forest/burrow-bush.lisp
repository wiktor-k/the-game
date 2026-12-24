(on start
  (when burrow-open (hide)))
(on interact
  (say "A tough bush. Something rustles under it.")
  (take-spell))
(on cast fire
  (set burrow-open)
  (say "The bush burns away! A ladder leads down into the dark.")
  (hide))
(on cast else)

(test "Fire burns it away"
  (learn fire)
  (cast fire)
  (expect (said "burns away"))
  (expect burrow-open))

(test "a Fire Scroll too, used up; the snake's burrow under it, and back"
  (give fire-scroll)
  (interact)
  (expect (said "tough bush"))
  (press a)
  (interact)
  (expect (said "burns away"))
  (expect (not (has fire-scroll)))
  (exit up)
  (interact)
  (expect (said "rears up"))
  (expect (on-map burrow))
  (press up 10)
  (interact)
  (expect (said "Not a word"))
  (expect (on-map forest)))
