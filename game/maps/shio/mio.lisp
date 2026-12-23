; Mio, running round the fountain after Ren (ren.lisp).
(on start
  (loop
    (run up 1) (wait 20) (run down 2) (wait 20) (run up 1)
    (one-of (wait 30) (wait 90))))

(on interact
  (face player)
  (if shio-fish-solved
    (say "We gave the pearls back. Most of them.")
    (one-of
      (say "Ren's a sea monster. I'm a bigger one.")
      (say "We find pearls in Nori's fish bucket! Don't tell Grandma."))))

(on cast scan
  (think "If I hold my breath, I'm invisible."))
