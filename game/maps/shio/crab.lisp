; A crab on the beach. The same five steps over and over, then it hurries
; back: they're the code of its drawer in the mailbox (mailbox.lisp).
(on start
  (loop
    (wait 150)
    (walk up 1)
    (wait 24)
    (walk left 1)
    (wait 24)
    (walk left 1)
    (wait 24)
    (walk down 1)
    (wait 24)
    (walk left 1)
    (hint code up left left down left)
    (wait 100)
    (run right 1)
    (run up 1)
    (run right 2)
    (run down 1)))

(on interact
  (say "It raises a claw, and waits for you to move."))

(on cast scan
  (think "One, two, three, four, five. Did I lock it? Better go and look."))

(on song else (emote content))
