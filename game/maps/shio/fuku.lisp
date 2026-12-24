; Grandma Fuku, with Mio and Ren to bring up.
(on interact
  (face player)
  (when (and (knows-song raining) (not fuku-knows))
    (set fuku-knows)
    (say "Rain, rain, all day long, and the wash out! Who taught them that song? ...Who taught YOU?")
    (end))
  (one-of
    (say "Sand in the beds. Sand in the rice. Those two will be the end of me.")
    (say "In my day we were too tired to run.")
    (say "Pearls from a fish bucket! Children's stories.")))

(on cast scan
  (think "Let them run. ...I'll never tell them that."))
