; The hall's iron gate, in the ruins: up for good once the bells are rung.
(on interact "look"
  (say "Iron, and not a scratch on it. Everything around it is broken."))
(on event bells-rung
  (lock)
  (wait 30)
  (camera gate)
  (until (calm))
  (sound door)
  (set shrine-open)
  (wait 60)
  (camera party)
  (until (calm)))
