; Ren, running round the fountain after Mio (mio.lisp).
(on start
  (loop
    (run left 2) (wait 15) (run right 2) (wait 25)
    (one-of (wait 20) (wait 70))))

(on interact
  (face player)
  (one-of
    (say "Can't talk! Sea monster!")
    (say "I've got nine pearls. What do they even eat?")
    (say "Grandma counts our fingers when we come home.")))
