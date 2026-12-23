; Juro, Goro's brother (goro.lisp).
(on interact
  (face player)
  (if shio-brothers-done
    (say "Nine years over a net. Don't tell anyone how it ended.")
    (if shio-tide-at-six
      (do
        (say "Six? ...That's when we used to go out.")
        (emote smile)
        (say "I'll bring the net. Here, you've walked more than the tide.")
        (give dash-scroll)
        (set shio-brothers-done)
        (done brothers))
      (if shio-owes-net
        (do
          (say "A net? It had a hole in it when he LENT it to me! Tell him that!")
          (set shio-net-hole))
        (say "That's my brother there. I've nothing to say to him."))))
  (face right))

(test "back and forth, till they go fishing"
  (at Juro)
  (interact)
  (expect (said "nothing to say"))
  (at Goro)
  (interact)
  (expect (errand brothers))
  (at Juro)
  (interact)
  (expect (said "a hole"))
  (at Goro)
  (interact)
  (at Juro)
  (interact)
  (expect (done brothers))
  (expect (= (count dash-scroll) 1))
  (at Goro)
  (interact)
  (expect (said "Fishing tomorrow")))
