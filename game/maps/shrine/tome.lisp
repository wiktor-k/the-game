; Tome, the cook: out cold till someone casts Care on him. What he heard,
; lying still: where they went.
(on start
  (unless shrine-tome
    (stance down)
    (loop
      (one-of (wait 240) (wait 330) (wait 420))
      (when shrine-tome (break))
      (emote dizzy))))
(on interact
  (if shrine-tome
    (do
      (face player)
      (say "'Shio by morning, then the boat to Tsukishiro.' I heard it plain. And they took my good ladle."))
    (do
      (unless (can-cast heal) (say "He's breathing. One eye is open. Now it isn't."))
      (take-spell))))
(on cast heal
  (when shrine-tome (emote smile) (end))
  (set shrine-tome)
  (stance stand)
  (face player)
  (emote dizzy)
  (wait 40)
  (say "Tome: I shut my eyes and kept my ears open. 'Shio by morning,' they said. 'Then the boat to Tsukishiro.'"
    "Four of them, and him. They took my good ladle."))
(on cast else)

(test "what he heard, lying still"
  (join hana)
  (cast heal)
  (expect (said "Tsukishiro"))
  (interact)
  (expect (said "ladle")))
