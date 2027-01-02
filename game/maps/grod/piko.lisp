; Piko, who knocks on the stone bear's feet: something's under it.
(on start
  (loop
    (one-of (wait 90) (wait 200))
    (hop)))

(on interact
  (face player)
  (if slime
    (say "I knocked on the bear again. Nobody home! Was that YOU?")
    (one-of
      (say "You can knock on the bear. Down at its feet. I did. Something went BLOP.")
      (say "That was our house, over there. We took the door, so nobody gets in.")))
  (face left))

(on cast scan
  (think "If I stand on its head, I can see the sea. ...I can see the wall."))
