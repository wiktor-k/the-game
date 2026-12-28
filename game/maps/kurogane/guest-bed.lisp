; The bed at Akane's gran's: a night there once she's asked (gran.lisp), a
; rest whenever from the next day on.
(on interact "rest"
  (when kurogane-night
    (say "Not a sound from the mine tonight. It's hard to sleep without it.")
    (end))
  (if akane-gone
    (ask "Rest a while?"
      ("Yes"
        (sleep)
        (heal))
      ("No"))
    (if met-akane
      (trigger offer)
      (say "Fresh sheets, turned down. Nobody's using them."))))

(test "asked for, then a rest whenever"
  (join hana)
  (interact)
  (expect (said "Fresh sheets"))
  (set met-akane)
  (interact)
  (expect (offers "Yes"))
  (answer "No")
  (set akane-gone)
  (wound 1)
  (interact)
  (answer "Yes")
  (expect (full-hp)))
