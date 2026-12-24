; A chest in the smugglers' way, sealed by magic: Sap draws it out, MP for
; everyone, and there's a plain chest.
(on interact
  (unless (can-cast sap)
    (say "A chest, humming. No keyhole: magic holds the lid. It's full to the brim with it."))
  (take-spell))
(on cast sap
  (sound rest)
  (flash)
  (heal)
  (set shio-seal-gone)
  (say "The magic pours out and into everyone. HP and MP full. The hum stops."))
(on cast else
  (say "The seal drinks it up, and hums a little louder."))

(test "drawn out with Sap: everyone full, and the chest opens"
  (no-monsters)
  (join rin)
  (wound 1)
  (at seal)
  (interact)
  (expect (said "humming"))
  (shot shio-seal)
  (give sap-scroll)
  (at seal)
  (interact)
  (pick sap-scroll)
  (expect (said "pours out"))
  (expect (full-hp))
  (expect shio-seal-gone)
  (at 3 17)
  (press up 4)
  (interact)
  (expect (has glass-charm)))
