; Tetsu, before his cold forge (kiln.lisp), with his tea.
(include "tetsu-talk.lisp")

(test "he sends Hana over the mountain, with fire"
  (join rin)
  (interact)
  (expect (said "retired"))
  (join hana)
  (set met-hana)
  (interact)
  (expect (said "listens for the bells"))
  (expect (has fire-scroll))
  (expect (goal "Pilgrims' Way"))
  (interact)
  (expect (said "Fire for the snow"))
  (set shrine-found)
  (interact)
  (expect (said "Course it held")))
