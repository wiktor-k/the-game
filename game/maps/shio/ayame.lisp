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
  (shop (off here:ayame-off) rain-poncho sea-kimono sailor-coat)
  (face down))

(on cast scan
  (think "I cut that tunic for someone. He sailed before I'd done the sleeves."))

; Whom she cut the tunic for, the wrong song brings back.
(on song bridal
  (emote heartbreak)
  (set here:ayame-off 0)
  (say "...Not that one."))
(on song sun
  (face player)
  (emote smile)
  (set here:ayame-off 15)
  (say "Good drying weather, that one. Go on, try something on.")
  (face down))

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
