; Juro, Goro's brother (goro.lisp).
(on interact
  (face player)
  (if shio-brothers-done
    (say "Nine years over a net. Don't tell how it ended.")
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
        (say "That's my brother. I've nothing to say to him."))))
  (face right))

(on cast scan
  (if shio-brothers-done
    (think "Nine years. Think of all the fish.")
    (think "I mended that net eight years ago. It's under my bed.")))

; It can only have been his brother.
(on cast steal
  (steals (onigiri 55) (worms 55) (calamari 35) (money 80 30)
    (else (face player) (say "Did HE send you?") (face right)))
  (when (success)
    (with Goro (emote question))
    (if shio-brothers-done
      (say "He's eaten my lunch again. ...I'd missed that.")
      (say "My lunch! That's my brother all over. Tell him that!"))))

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

(test "what neither brother says"
  (learn scan)
  (cast scan)
  (expect (thought "mended that net"))
  (set shio-brothers-done)
  (cast scan)
  (expect (thought "all the fish")))
