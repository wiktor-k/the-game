; The warehouses' own tests: the crates in the second, the way down to the
; smugglers in the first.

(test "nine pushes to the chest behind the crates"
  (at 13 7)
  (shot shio-crates)
  ; Up the right gap, a crate along to the far end.
  (walk-to 15 4)
  (push left)
  (push left)
  (push left)
  (push left)
  ; Up in its place: one out of the way ahead, one aside.
  (walk-to 11 4)
  (push up)
  (push left)
  ; The first, along past the gap it left.
  (walk-to 10 2)
  (push right)
  (push right)
  ; Round it, and the last one by the chest.
  (walk-to 13 1)
  (push right)
  (walk-to chest)
  (interact)
  (expect (has gold-sushi)))

(test "back in place, entered again"
  (at 15 4)
  (push left)
  (walk-to 13 8)
  (press down 30)
  (wait 40)
  (expect (on-map shiohama))
  (press up 30)
  (wait 40)
  (at 15 4)
  (push left)
  (expect (on-map shio-store)))

(test "down the hatch, to the smugglers' way"
  (no-monsters)
  (walk-to 4 3)
  (press left 30)
  (wait 40)
  (expect (on-map shio-passage))
  (press up 30)
  (wait 40)
  (expect (on-map shio-store)))
