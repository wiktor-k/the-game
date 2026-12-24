; Ayame, who mends the nets, and sews: armor for sale, some for girls and
; some for boys.
(on interact
  (face player)
  (if shio-fish-solved
    (say "So it was customers, ringing my bells. I've tied on more.")
    (one-of
      (say "I tie a bell into every net. All week it's rung at night, over by the cliff.")
      (say "A hole's just a net that changed its mind.")))
  (say "Between nets, I sew. Try something on.")
  (shop rain-poncho sea-kimono sailor-tunic)
  (face down))

(on cast scan
  (think "I cut that tunic for someone. He sailed before I'd done the sleeves."))

(test "a kimono for the girls, a tunic for the boys"
  (join rin)
  (at Ayame)
  (interact)
  (expect (sells sea-kimono))
  (press down)
  (press y)
  (shot shio-kimono)
  (press down)
  (shot shio-tunic))
