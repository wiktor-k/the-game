; Racoon, a dealer, who knows what a lot is worth.
; Once it's over he has time for the odd bit of business: he puts a name to
; what nobody knows, and sells one thing an evening that he hasn't looked at.
(on interact
  (unless here:over
    (say "Racoon: Pretty words. I sell those too.")
    (end))
  (face player)
  (ask "Racoon: We never met. Well?"
    ("Identify"
      (if (< (money) 50)
        (say "Racoon: It's fifty to look.")
        (do
          (identify (else (say "Racoon: I know those. So do you.") (end)))
          (take-money 50)
          (say "Racoon: There. Now it has a name."))))
    ("Buy" (trigger racoon-sells))
    ("Nothing" (say "Racoon: Same time tomorrow?"))))

(on event racoon-sells
  (if tomorrow:racoon-sold
    (say "Racoon: One an evening. I'm not a shop.")
    (ask "Racoon: 150. Wrapped. I didn't look."
      ("Yes"
        (if (< (money) 150)
          (say "Racoon: Then neither do you.")
          (do
            (take-money 150)
            (tomorrow racoon-sold)
            (one-of
              (give-unknown sprout-band)
              (give-unknown dew-ring)
              (give-unknown swift-boots)
              (give-unknown brawl-band)
              (give-unknown iron-anklet)
              (give-unknown chain-mail)
              (give-unknown wasp-sai)
              (give-unknown leech-lance)))))
      ("No"))))

; Over, he thinks of what's hidden in his corner: a secret chest.
(on cast scan
  (if here:over
    (think "My good gloves, right in the corner here. And nobody's looked.")
    (if here:dark
      (think "I'm not putting my paws on that.")
      (think "About two thirds of a shop's price. Then I fold my arms."))))

; Better at it than anyone who tries.
(on cast steal
  (face player)
  (if (< (money) 50)
    (say "Racoon: I looked in yours first. You need it more than I do.")
    (do
      (take-money 50)
      (emote smug)
      (say "Racoon: Too slow. I'd been in yours already."))))

(test "a name for fifty"
  (give-money 60)
  (give-unknown wasp-sai dew-ring)
  ; Past the host's welcome.
  (interact)
  (set here:over)
  (at Racoon)
  (interact)
  (answer "Identify")
  (shot identify)
  (pick unknown:wasp-sai)
  (expect (said "Now it has a name"))
  (expect (and (has wasp-sai) (not (has unknown:wasp-sai)) (= (money) 10)))
  (at Racoon)
  (interact)
  (answer "Identify")
  (expect (said "fifty to look"))
  (expect (has unknown:dew-ring)))

(test "one thing an evening, wrapped"
  (give-money 400)
  ; Past the host's welcome.
  (interact)
  (set here:over)
  (at Racoon)
  (interact)
  (answer "Buy")
  (answer "Yes")
  (expect (= (money) 250))
  (at Racoon)
  (interact)
  (answer "Buy")
  (expect (said "not a shop"))
  (expect (= (money) 250)))

(test "worn, it's known"
  (give-unknown swift-boots)
  (wear unknown:swift-boots)
  (expect (and (worn swift-boots) (not (has unknown:swift-boots)))))

(test "and sometimes it won't let go"
  (give-unknown leech-lance)
  (wear unknown:leech-lance)
  (expect (and (cursed) (worn leech-lance))))
