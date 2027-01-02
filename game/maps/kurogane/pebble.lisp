; A small stone that comes down now and then, from somebody on the summit.
(on start
  (hide)
  (unless tengu-beaten
    (loop
      (one-of (wait 120) (wait 260) (wait 430))
      (show)
      (sound rock)
      (hop)
      (hop)
      (wait 60)
      (vanish))))
