; What Tetsu says, before his forge in Grod or at its anvil (tetsu.lisp,
; tetsu-in.lisp): a smith once, the elder's old friend. He hung the shrine's
; gate, knows another way there, and gives a Fire Scroll for the snow on it.
; With the forge lit he sells iron, and to who has the Runes, he cuts a board
; for them into what's of iron.
(const iron "Iron")
(const carve "Carve")
(const leave "Leave")

(on interact
  (face player)
  (when (and met-hana (in-party hana) (not met-tetsu) (not shrine-found) (not shrine-sumire))
    (say "Tetsu: The old man in Hinoki sent you? He still owes me for a sword.")
    (emote alert)
    (wait 40)
    (say "Tetsu: That wand. Lotus shrine. I hung the gate up there, forty years back. No lock on it. It listens for the bells.")
    (say "Hana: The river road is buried, sir. Might there be another way?")
    (say "Tetsu: Over the mountain. Pilgrims' Way, {highlight west of town}, and snowed in by the look of it."
      "Here. Mind your eyebrows.")
    (give fire-scroll)
    (set met-tetsu)
    (goal "Pilgrims' Way" "Over the mountain, west of Grod.")
    (end))
  (if shrine-sumire
    (say "Tsukishiro? They buy my iron there, by the cartload. They never say what for.")
    (if shrine-found
      (say "And the gate held? Hah. Course it held.")
      (if met-tetsu
        (say "{highlight West out of the gate}. Fire for the snow. Go on, before my tea's cold.")
        (unless tetsu-forge
          (say "No orders. My hands retired before I did.")))))
  (unless tetsu-forge (end))
  (when (and (has runes) (not tetsu-signs))
    (set tetsu-signs)
    (say "Tetsu: Those signs. Cut them into the shrine's gate, once, off a drawing. Nobody said what for."))
  (ask "Tetsu: What'll it be?"
    ("{iron}" (shop sword big-sword chain-mail))
    (when (has runes)
      ("{carve}"
        (pick-item "Carve what?"
          (chain-mail (take chain-mail) (set here:carved rune-mail))
          (iron-anklet (take iron-anklet) (set here:carved rune-anklet))
          (else (say "Tetsu: Iron, I said. And take it off first.") (end)))
        (lock)
        (face down)
        (sound rock)
        (wait 24)
        (sound rock)
        (wait 24)
        (sound rock)
        (flash)
        (wait 30)
        (face player)
        (say "Tetsu: There. Room for your scribbles.")
        (give here:carved)))
    ("{leave}")))

(on cast scan
  (if tetsu-forge
    (think "Hands still know how. Nobody told them they'd stopped.")
    (think "Forty years, and I can still hear those bells.")))
(on song else (notes) (emote smile))
