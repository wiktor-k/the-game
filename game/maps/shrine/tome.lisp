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
  (when (and shrine-tome (and (has soup-pot) (not soup-eaten)))
    (lock skippable)
    (face player)
    (say "Tome: Soup. Whose soup?")
    (emote dots)
    (wait 90)
    (set soup-eaten)
    (trigger supper)
    (wait 90)
    (say "Tome: ...Too much carrot." "Don't tell her that. Take her the pot, and tell her it was hot.")
    (end))
  (if shrine-tome
    (do
      (face player)
      (say "'{highlight Shio} by morning, then the boat to Tsukishiro.' If you see a ladle there, it's mine."))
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
  (say "Tome: I shut my eyes and kept my ears open. '{highlight Shio} by morning,' they said. 'Then the boat to Tsukishiro.'"
    "Four of them, and him. They took my good ladle."))
(on cast else)

(test "what he heard, lying still"
  (join hana)
  (cast heal)
  (expect (said "Tsukishiro"))
  (interact)
  (expect (said "ladle")))

(test "the soup from Hinoki, once"
  (set shrine-tome)
  (give soup-pot)
  (interact)
  (expect (said "Whose soup?"))
  (expect (said "Too much carrot"))
  (expect soup-eaten)
  (interact)
  (expect (said "ladle")))
