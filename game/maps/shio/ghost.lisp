; The ghost Tama blames for the fish (tama.lisp), at the end of the
; breakwater in a ring of stones: only Scan★ shows him.
(on interact
  (face player)
  (if met-ghost
    (one-of
      (say "Ghost: Sit. The sea does most of the talking.")
      (say "Ghost: Tama leaves me shrimp. I haven't the stomach for it. Or a stomach."))
    (do
      (set met-ghost)
      (say "Ghost: You can see me? Eighty years, and nobody ever looks at the stones."
           "Ghost: Fish? What would I do with fish? I like to watch the boats come in."
           "Ghost: A gull left me this. You'll get more use out of it.")
      (give gull-feather)))
  (face down))

(test "seen with Scan★ in his ring, and his feather once"
  (learn scan)
  (master scan)
  (at 54 55)
  (shot shio-ring)
  (cast scan-star)
  (wait 60)
  (shot shio-ghost)
  (walk-to ghost)
  (interact)
  (expect (said "You can see me"))
  (expect (= (count gull-feather) 1))
  (interact)
  (expect (= (count gull-feather) 1)))
