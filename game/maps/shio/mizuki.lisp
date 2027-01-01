; Captain Mizuki by her ship, the Hayate; a hard game of cards for her
; card. After the shrine she wants her crew back (sailor.lisp, dozer.lisp,
; hand.lisp), papers (kenji.lisp) and 300 gold, and is on deck from then on
; (hayate-paid). There she wants wind, once, and sails to Kurogane as often
; as asked, with the player at the helm if they like (hayate-out.lisp). Called
; on deck on the way, the Hayate waits on the world's map till she's told to
; go on. At Kurogane she's on the pier instead (mizuki-ashore).
(on event wind
  (emote star)
  (say "Mizuki: A wind! ...Gone. Not a sockful."))

(on interact
  (face player)
  (when here:at-sea
    (ask "Good wind. Go on?"
      ("Yes" (if sailing-back (warp overworld kurogane) (warp overworld shiohama)))
      ("No"))
    (end))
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
  (when (and shrine-sumire (not crew-wanted))
    (set crew-wanted)
    (set hand-ashore)
    (say "And hands. Four of mine went ashore to stretch their legs. Nine days ago.")
    (errand hayate "The Hayate" ship-papers "Find four of the crew, then papers.")
    (end))
  (when (and crew-wanted (not hayate-paid))
    (unless (has ship-papers)
      (if (and dozer-aboard pair-aboard (not hand-ashore))
        (say "All six! One's even awake. Now Kenji. He'll want to count them.")
        (if (or dozer-aboard pair-aboard (not hand-ashore))
          (say "Not all of them. The bosun knows who's missing. Counting keeps him off the ropes.")
          (say "Four of them. They can't be far. They've no money left.")))
      (end))
    (unless here:papers-seen
      (say "That's Kenji's ink on your thumb. Well?")
      (pick-item "Show what?" ship-papers)
      (set here:papers-seen)
      (say "Stamped. He must like you."))
    (ask "300 gold, all of you?"
      ("Yes")
      ("No" (end)))
    (when (< (money) 300)
      (say "The sea's waited nine days. It'll wait for that, too.")
      (end))
    (lock)
    (take-money 300)
    (take ship-papers)
    (done hayate)
    (say "Kurogane first. That black ship sat low in the water. Iron, and there's one place for iron.")
    (goal "Kurogane" "By ship, after the black one's iron.")
    (walk-to gangway)
    (set hayate-paid)
    (end))
  (when (and hayate-paid (not hayate-sailed))
    (if (has pan-flute)
      (say "No music on the piers. It calls the wind. ...This isn't a pier. Well?")
      (do
        (say "Now wind. ...You there. Yes. Go on, whistle.")
        (trigger cast-off)))
    (end))
  (when hayate-sailed
    (ask "To Kurogane?"
      ("Yes"
        (ask "Want to steer?"
          ("Yes" (set steering))
          ("No"))
        (trigger cast-off)
        (end))
      ("No")))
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
    (if hayate-sailed
      (say "Barnabas the Third held on. All the way!")
      (say "Nine days. I've named the barnacles."))))

; Any song on deck, and there's the wind she's waited for.
(on song else
  (when (and hayate-paid (not hayate-sailed)) (trigger cast-off)))

(on event cast-off
  (lock)
  (unless hayate-sailed
    (clouds 4)
    (leaves 8)
    (wait 60)
    (emote alert)
    (hop)
    (say "Mizuki: ...There. THERE! Cast off!")
    (set hayate-sailed))
  (set sailing-out)
  (warp overworld shiohama))

(on cast scan
  (when here:at-sea
    (think "Barnabas the Third's still holding on. Good lad.")
    (end))
  (if hayate-sailed
    (think "She flew. She FLEW.")
    (if shrine-sumire
      (think "Against the wind. Nobody sails against the wind. I want that ship.")
      (think "Barnabas the Third hasn't opened today. Is it something I said?"))))

(include "mizuki.test.lisp")
