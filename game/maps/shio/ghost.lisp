; The ghost Tama blames for the fish (tama.lisp), at the end of the
; breakwater in a ring of stones: only Scan★ shows him.
(on interact
  (face player)
  (if met-ghost
    (one-of
      (say "Ghost: Sit. The sea does most of the talking.")
      (say "Ghost: Tama leaves me shrimp. I haven't the stomach for it. Or a stomach."))
    (do
      (say "Ghost: You can see me? Eighty years, and nobody ever looks at the stones."
           "Ghost: Fish? What would I do with fish? I like to watch the boats come in."
           "Ghost: A gull left me this. You'll get more use out of it.")
      (set met-ghost)
      (give gull-plume)))
  (face down))

(on cast steal
  (say "Your hand goes through.")
  (face player)
  (say "Ghost: My pockets? Eighty years I've been looking for them."))

(test "seen with Scan★ in his ring, and his feather once"
  (learn scan)
  (master scan)
  (at 35 42)
  (shot shio-ring)
  (cast scan-star)
  (shot shio-ghost)
  (walk-to ghost)
  (interact)
  (expect (said "You can see me"))
  (expect (= (count gull-plume) 1))
  (interact)
  (expect (= (count gull-plume) 1)))
