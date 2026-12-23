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
  (wait 90)
  (interact)
  (expect (said "burns away"))
  (expect (not (has fire-scroll)))
  (press up 30)
  (wait 40)
  (interact)
  (expect (said "rears up"))
  (expect (on-map burrow))
  (press up 10)
  (interact)
  (expect (said "Not a word"))
  (wait 40)
  (expect (on-map forest)))
