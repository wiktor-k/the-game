; Goro, who hasn't spoken to his brother Juro (juro.lisp) in nine years:
; what they'd say goes back and forth through you.
(on interact
  (face player)
  (if shio-brothers-done
    (say "Fishing tomorrow, us two. He brings the net.")
    (if shio-net-hole
      (do
        (say "He said THAT? ...Well. It did have a hole."
             "Tell him the tide's at six. He'll know.")
        (set shio-tide-at-six))
      (do
        (say "My brother's over there. We don't speak. Nine years."
             "Tell him he owes me a net!")
        (set shio-owes-net)
        (errand brothers "Two brothers" fish "Goro and Juro talk only through you."))))
  (face left))

(on cast scan
  (if shio-brothers-done
    (think "The blue bowl's back on my side of the table.")
    (think "He kept the blue bowl. I've eaten my soup from a cup for nine years.")))

; It can only have been his brother.
(on cast steal
  (steals (fish 55) (money 60 45) (wasabi 35) (kelp-roll 20)
    (else (face player) (say "First my brother, now you!") (face left)))
  (when (success)
    (with Juro (emote question))
    (if shio-brothers-done
      (say "Have it, Juro. You could've asked.")
      (say "Tell my brother I felt that!"))))
