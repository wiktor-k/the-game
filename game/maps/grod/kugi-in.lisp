; Kugi, back at work in the forge with Tetsu.
(on interact
  (face player)
  (unless kugi-fire
    (set kugi-fire)
    (say "Kugi: First thing he says? 'Who let my fire go out?' You did, I said. You were a slime.")
    (end))
  (one-of
    (say "Kugi: He hums at work now. It's mostly bubbling.")
    (say "Kugi: Don't say 'blop'. He hits harder.")))

(on cast scan
  (think "Nine bottles I poured out down there. One of them follows me now."))
