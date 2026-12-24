; Misaki's lamp, out: Fire lights it for good.
(on interact
  (unless (can-cast fire)
    (say "The lamp of Misaki, cold. It wants a fire."))
  (take-spell))

(on cast fire
  (sound fire)
  (flash)
  (set shio-lamp-lit)
  (done lamp)
  (say "The flame catches, and the whole room with it."))
(on cast else
  (say "Hiss. Nothing."))

(test "lit with Fire, and Tomoe pays"
  (at Tomoe)
  (interact)
  (expect (errand lamp))
  (at lamp)
  (learn fire)
  (cast fire)
  (expect shio-lamp-lit)
  (expect (done lamp))
  (at Tomoe)
  (interact)
  (expect (= (money) 200))
  (expect (has spyglass)))
