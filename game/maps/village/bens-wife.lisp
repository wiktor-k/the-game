(on interact
  (face player)
  (lock)
  ; The soup she sent the shrine, eaten (shrine/tome.lisp): her pot back.
  (when (and soup-eaten (has soup-pot))
    (say "My pot, and not a drop left!")
    (ask "What did they say?"
      ("It was hot"
        (say "Hot! After all that road. Well! ...Well."))
      ("Too much carrot"
        (if errand-carrots
          (say "Too much...? They were YOUR carrots!")
          (say "Too much...? There's no such thing."))))
    (take soup-pot)
    (done soup)
    (say "Here. Ben grew two of these, and he won't tell a soul how.")
    (give (gold-turnip 2))
    (end))
  ; What's going round, once a visit.
  (unless here:bens-wife-news
    (set here:bens-wife-news)
    (if shrine-sumire
      (say "I've sent soup to the shrine. The long way round, the poor pot.")
      (when met-hana
        (say "That shrine girl looked at me, and I swear she knew my whole hand."))))
  (unless (has card-case)
    (if met-old-man
      (say "Ben gave you some of his yakitori? He must like you.")
      (say "Ben's out with his cabbages. He talks to them more than to me."))
    (say "No cards? At your age? Here, my old ones.")
    (give card-case mouse-card slime-card larva-card mushroom-card bat-card)
    (say
      "An arrow takes the card it points at. If that one points back, the stronger wins."))
  ; An errand: three carrots for her soup, a rare seed for them.
  (unless errand-carrots
    (if (has carrot 3)
      (do (say "Are those carrots?")
        (ask "Could I have three for my soup?"
          ("Yes"
            (take carrot 3)
            (set errand-carrots)
            (done carrots)
            (say "Perfect. Here, a seed from the river bank. Ben won't go near it.")
            (give question-seed))
          ("No")))
      (do
        (unless asked-carrots
          (set asked-carrots)
          (say "Three {icon carrot}carrots, and my soup would be perfect..."))
        (errand carrots "Three carrots" carrot "Ben's wife needs them for her soup."))))
  (ask "A friendly game?"
    ("Yes"
      (cards bens-wife (deck mouse-card slime-card larva-card mushroom-card bat-card) (skill 0) friendly)
      (if (success) (say "My, you're a natural!") (say "Ha! I've still got it.")))
    ("No")))

(on cast steal
  (steals (cookie 60) (cookie 60) (bat-card 30) (veggie-stew 25)
    (else (face player) (say "That's my knitting. The cards are in the other pocket."))))

(test "the Cards with five cards in them"
  (interact)
  (expect (said "my old ones"))
  (answer "No")
  (expect
    (and (has card-case) (has-card mouse-card) (has-card slime-card) (has-card larva-card)
      (has-card mushroom-card) (has-card bat-card))))

(test "her soup pot, back from the shrine"
  (set soup-eaten)
  (give soup-pot)
  (interact)
  (answer "Too much carrot")
  (expect (said "no such thing"))
  (expect (has gold-turnip 2))
  (expect (not (has soup-pot))))

(test "a friendly game"
  (interact)
  (answer "Yes")
  (expect (up cards)))

(test "three carrots for her soup, once"
  (give card-case (carrot 3))
  (interact)
  (answer "Yes")
  (expect (said "a seed from the river"))
  (answer "No")
  (expect (and (has question-seed) (not (has carrot))))
  (give (carrot 3))
  (interact)
  (expect (not (said "carrots")))
  (answer "No"))
