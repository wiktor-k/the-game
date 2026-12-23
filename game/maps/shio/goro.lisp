; Goro, who hasn't spoken to his brother Juro (juro.lisp) in nine years:
; what they'd say goes back and forth through you.
(on interact
  (face player)
  (if shio-brothers-done
    (say "Fishing tomorrow, the two of us. He's bringing the net.")
    (if shio-net-hole
      (do
        (say "He said THAT? ...Well. It did have a hole."
             "Tell him the tide's at six. He'll know what I mean.")
        (set shio-tide-at-six))
      (do
        (say "My brother's over there. We don't speak. Nine years."
             "Tell him he owes me a net!")
        (set shio-owes-net)
        (errand brothers "Two brothers" fish "Goro and Juro talk only through you."))))
  (face left))
