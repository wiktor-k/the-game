; Kune, the third of the snakes (snake-cards.lisp), on a small island: he has a
; room on a ship, and its key, and no ship. Aboard, he sells (shio/kune.lisp).
(on interact
  (face player)
  (say "Snake: I've a room on a ship, sss. Here's the key to it. The ship sailed.")
  (ask "Join crew?"
    ("Yes"
      (say "Kune: Kune's the name. I'll bring the shelf.")
      (give room-key)
      (set kune-aboard)
      (vanish))
    ("No")))

(on cast scan
  (think "My brothers collect cards. I collect harbours."))

(test "he gives the key to his room, and then he's aboard"
  (set lock-seen)
  (at snake)
  (interact)
  (answer "No")
  (expect (not (has room-key)))
  (interact)
  (answer "Yes")
  (expect (has room-key))
  (warp ship-rooms entrance)
  (walk-to 15 5)
  (press up 20)
  (pick room-key)
  (expect ship+))
