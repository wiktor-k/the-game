; Daigo, who kept the gate: out cold till someone casts Care on him.
(on start
  (unless shrine-daigo
    (stance down)
    (loop
      (one-of (wait 240) (wait 330) (wait 420))
      (when shrine-daigo (break))
      (emote dizzy))))
(on interact
  (if shrine-daigo
    (do
      (face player)
      (if shrine-sumire
        (say "I'll have the gate up by spring. Bring me nails.")
        (say "I keep a gate. One thing to do, and look.")))
    (do
      (unless (can-cast heal) (say "He's breathing, barely."))
      (take-spell))))
(on cast heal
  (when shrine-daigo (emote smile) (end))
  (set shrine-daigo)
  (stance stand)
  (face player)
  (emote dizzy)
  (wait 40)
  (say "Daigo: He didn't break in. He bowed to me, and walked through. Like he'd done it a thousand times."))
(on cast else)

; Soup, from Hinoki (tome.lisp).
(on event supper (when shrine-daigo (emote love)))
; Cards, played with (haru.lisp).
(on event cards-played (when shrine-daigo (emote gasp)))

(test "Care gets him up"
  (join hana)
  (interact)
  (press b)
  (cast heal)
  (expect (said "He bowed"))
  (interact)
  (expect (said "One thing")))
