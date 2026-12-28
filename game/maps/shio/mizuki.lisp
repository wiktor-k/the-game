; Captain Mizuki by her ship, the Hayate, which doesn't sail yet; a hard
; game of cards for her card.
(on event wind
  (emote star)
  (say "Mizuki: A wind! ...Gone. Not a sockful."))

(on interact
  (face player)
  (unless met-mizuki
    (set met-mizuki)
    (say "The Hayate. Fastest ship on this coast, standing still."
         "No wind, no papers, no orders. Go aboard if you like. She enjoys the company."))
  ; The lamp of Misaki, once a visit.
  (when (and shio-lamp-lit (not here:mizuki-news))
    (set here:mizuki-news)
    (say "There's the lamp. I never leave port without something to come back to."))
  (when (and shrine-sumire (not mizuki-asked))
    (set mizuki-asked)
    (say "Tsukishiro? A black ship left for it four nights ago. Against the wind. Don't ask me how."
      "Mine needs wind and papers. The day she has both, we're going after that one."))
  (if (enough-cards)
    (do (say "A game while we wait?")
      (ask "For my own card."
        ("Yes"
          (cards mizuki (deck snake-card owl-card skull-card flam-card octopus-card mollusc-card parrot-card yeti-card captain-card) (skill 3))
          (if (success)
            (say "Boarded and sunk. The card's yours.")
            (if (failure)
              (say "The sea takes. Come and take back.")
              (say "I'll be here. Clearly."))))
        ("No")))
    (say "Nine days. I've named the barnacles.")))

(on cast scan
  (if shrine-sumire
    (think "Against the wind. Nobody sails against the wind. I want that ship.")
    (think "Barnabas the Third hasn't opened today. Is it something I said?")))

(test "aboard, or a game"
  (give card-case (mouse-card 5))
  (at Mizuki)
  (interact)
  (expect (said "standing still"))
  (answer "Yes")
  (expect (up cards)))

(test "asked about Tsukishiro, once"
  (set met-mizuki)
  (set shrine-sumire)
  (at Mizuki)
  (interact)
  (expect (said "black ship"))
  (interact)
  (expect (not (said "black ship"))))

(test "aboard her ship, anywhere along the plank, and ashore again"
  (at 20 38)
  (exit right)
  (expect (on-map shio-ship))
  (warp shiohama gangway)
  (exit right)
  (expect (on-map shio-ship))
  (exit down)
  (expect (on-map shiohama)))
