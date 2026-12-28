; Akane by the crane, till the party's off the pier (arrival.lisp); then
; she runs home, to be met there (akane-home.lisp).
(on start (when met-akane (hide)))
(on event go-home
  (run-to gran-door)
  (hide))
(on interact
  (face player)
  (say "The boat's still there? Good. Good.")
  (face up))
(on cast scan
  (think "Six more hours. That's a whole evening."))
