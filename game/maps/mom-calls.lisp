; Leaving home the first time: Mom calls the Hero back and gives the
; Amulet (her (on event mom-calls …)); the way's shut until she has.
(on start (when got-amulet (hide)))
(on touch
  (hide)
  (trigger mom-calls))
