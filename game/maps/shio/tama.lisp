; Tama, on the quay with four cats and no doubts.
(on interact
  (face player)
  (if met-ghost
    (say "You MET him? I told them there's a ghost! Nobody says sorry to me.")
    (if shio-fish-solved
      (say "I said it wasn't the cats. Did I say ghost? I said octopus.")
      (one-of
        (say "MY cats, thieves? They only eat shrimp.")
        (say "It's the ghost under the cliff that takes the fish. Everyone knows that.")))))

(on cast scan
  (think "Nine cats in Shio. Four are here. Then who feeds the other five?"))
