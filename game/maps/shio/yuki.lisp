; Yuki, the yeti off Kurogane's shore (kurogane/yeti.lisp), in his corner below
; the Hayate's deck, by a tub of ice: he makes what's eaten cold.
(on interact
  (face player)
  (one-of
    (say "Yuki: Ice good. Boat good.")
    (say "Yuki: Hayate goes to snow? One day?"))
  (cook "Yuki: What on ice?"
    (sushi (say "Yuki: Small fish bed."))
    (tamago-sushi (say "Yuki: Egg sleeps too."))
    (sashimi (say "Yuki: Only fish. Best."))
    (kelp-roll (say "Yuki: Sea, rolled up."))
    (mochi (say "Yuki: Snow! ...Not snow. Good."))
    (else (say "Yuki: More ice for Yuki."))))

(on cast ice
  (emote love)
  (say "Yuki: Ohhh."))
(on cast fire
  (emote crying)
  (say "Yuki: No. No no."))
(on cast scan
  (think "Snow is home. Boat knows the way. Yuki sits. Yuki is good at sitting."))

(test "cold dishes, by his tub of ice"
  (set yuki-aboard)
  (at Yuki)
  (give onigiri fish wasabi)
  (interact)
  (pick fish)
  (pick wasabi)
  (expect (said "Only fish"))
  (expect (has sashimi))
  (shot yuki))
