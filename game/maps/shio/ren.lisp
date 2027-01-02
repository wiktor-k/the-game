; Ren, running round the fountain after Mio (mio.lisp), and always losing:
; Haste on him, and he wins a race for once.
(on start
  (loop
    (run left 2) (wait 15) (run right 2) (wait 25)
    (one-of (wait 20) (wait 70))))

(on interact
  (face player)
  ; Of runes, to who has them, once a visit.
  (when (and (has runes) (not here:ren-runes))
    (set here:ren-runes)
    (say "Mio's sandals say {icon yd}{icon yp}. Mine say {icon yp}{icon yd}. That's CHEATING, isn't it?")
    (end))
  (if shio-race
    (one-of
      (say "I won once. ONCE. I'm telling everybody.")
      (say "Grandma counts our fingers when we come home."))
    (one-of
      (say "Mio always wins. My legs won't go faster than this. Can you hurry them up?")
      (say "Can't talk! Losing!"))))

(on cast scan
  (think "If I ran the other way round, she'd come straight at me. ...Nah."))

(on cast haste
  (face player)
  (if shio-race
    (say "Not again! I threw up.")
    (do
      (emote alert)
      (say "Whoa. My legs! Mio! MIO! Race you!")
      (trigger race)
      (run left 5)
      (run right 5)
      (emote grin)
      (say "I WON! Did you see? Did you SEE? Here, my best pearl. It's a ring now, I bit it.")
      (set shio-race)
      (give pearl-ring))))
(on cast else)

(test "hurried along, he wins for once, and there's a pearl in it"
  (at Ren)
  (interact)
  (learn haste)
  (at Ren)
  (cast haste)
  (expect (said "I WON"))
  (expect (= (count pearl-ring) 1))
  (heal)
  (at Ren)
  (cast haste)
  (expect (said "Not again"))
  (expect (= (count pearl-ring) 1)))

(test "a word about runes, to who has them"
  (give runes)
  (at Ren)
  (interact)
  (expect (said "CHEATING")))
