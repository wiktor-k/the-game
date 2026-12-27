; Tetsu, a smith once, in front of the forge: the elder's old friend. He
; hung the shrine's gate, knows another way there, and gives a Fire Scroll
; for the snow on it.
(on interact
  (face player)
  (if shrine-sumire
    (say "Tsukishiro? They buy my iron there, by the cartload. They never say what for.")
    (if shrine-found
      (say "And the gate held? Hah. Course it held.")
      (if met-tetsu
        (say "{highlight West out of the gate}. Fire for the snow. Go on, before my tea's cold.")
        (if (and met-hana (in-party hana))
          (do
            (say "Tetsu: The old man in Hinoki sent you? He still owes me for a sword.")
            (emote alert)
            (wait 40)
            (say "Tetsu: That wand. Lotus shrine. I hung the gate up there, forty years back. No lock on it. It listens for the bells.")
            (say "Hana: The river road is buried, sir. Might there be another way?")
            (say "Tetsu: Over the mountain. Pilgrims' Way, {highlight west of town}, and snowed in by the look of it."
              "Here. Mind your eyebrows.")
            (give fire-scroll)
            (set met-tetsu)
            (goal "Pilgrims' Way" "Over the mountain, west of Grod."))
          (say "No orders. My hands retired before I did."))))))

(on cast scan
  (think "Forty years, and I can still hear those bells."))
(on song else (notes) (emote smile))

(test "he sends Hana over the mountain, with fire"
  (join rin)
  (interact)
  (expect (said "retired"))
  (join hana)
  (set met-hana)
  (interact)
  (expect (said "listens for the bells"))
  (expect (has fire-scroll))
  (expect (goal "Pilgrims' Way"))
  (interact)
  (expect (said "Fire for the snow"))
  (set shrine-found)
  (interact)
  (expect (said "Course it held")))
