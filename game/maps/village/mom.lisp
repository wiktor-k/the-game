; Mom, at home: an allowance, the Amulet as the Hero first leaves, her old
; card once it's found in the bookshelf, cooking once the Gold Cup's found,
; and a tune she hums.

(const cook "Cook")

(on event mom-saw-card
  (lock)
  (face player)
  (say "My old card! Just look at that hair. Take it, dear, before anyone sees.")
  (give mom-card)
  (face down)
  (wait 1))

(on event mom-calls
  (lock)
  (face player)
  (walk down 1)
  (face player)
  (say "Wait, dear! Not without this.")
  (give amulet)
  (say "Your grandfather's. There, now you even stand like him.")
  (set got-amulet)
  (walk up 1)
  (face down))

; She hums as she works; played back to her on the Pan Flute, she knows it.
(on start
  (unless asked-for-help
    (goal "See the elder" "He's waiting for you at his house."))
  (loop
    (one-of (wait 480) (wait 600) (wait 720) (wait 840))
    (hum (a right down))))

(on song (a right down)
  (face player)
  (say "That tune... your grandfather hummed it, walking me home along the river.")
  (face down))

(on interact
  (face player)
  (unless got-allowance
    (say "Your allowance, dear. Not all of it on sweets!")
    (give-money 200)
    (set got-allowance))
  ; What she makes of it all, once each.
  (when (and (in-party rin) (not mom-met-rin))
    (set mom-met-rin)
    (say "Rin! You'll bring him back in one piece, won't you?"
      "Rin: One piece. Maybe two."))
  (when (and (in-party hana) (not mom-met-hana))
    (set mom-met-hana)
    (say "And who's this? Sit, dear, sit. There's always a spare bowl in this house."))
  (when (and amulet-stolen (not mom-knows))
    (set mom-knows)
    (say "Stolen? ...But you're not hurt? Then never mind, dear. Your grandfather always said it wanted to go home."))
  (when (and shrine-sumire (not mom-heard))
    (set mom-heard)
    (say "Those bells. I stopped humming last night, and they went on without me."))
  ; Cooking, once the Gold Cup is found: two things to put together. What's
  ; cooked is in the cookbook from then on, its cooked: flag.
  (when (has gold-cup) (done tell-mom))
  (if (has gold-cup)
    (ask "Hungry? What shall we make?"
      ("{cook}"
        (pick-item "Cook with what?"
          ((onigiri fish) (take onigiri) (take fish) (give sushi) (set cooked:sushi)
            (say "Sushi! Makes you quick as a fish in a fight."))
          ((onigiri shrimp) (take onigiri) (take shrimp) (give sushi) (set cooked:sushi)
            (say "Sushi! Makes you quick as a fish in a fight."))
          ((onigiri calamari) (take onigiri) (take calamari) (give sushi) (set cooked:sushi)
            (say "Sushi! Makes you quick as a fish in a fight."))
          ((onigiri egg) (take onigiri) (take egg) (give tamago-sushi) (set cooked:tamago-sushi)
            (say "Tamago sushi! Shows you weak spots in a fight."))
          ((onigiri honey) (take onigiri) (take honey) (give mochi) (set cooked:mochi)
            (say "Sweet mochi! It puts anyone back on their feet."))
          ; With what Shiohama's spice seller has (kiku.lisp).
          ((fish wasabi) (take fish) (take wasabi) (give sashimi) (set cooked:sashimi)
            (say "Sashimi! That green clears the nose. Eat it in a fight and nothing blurs."))
          ((calamari curry-spice) (take calamari) (take curry-spice) (give sea-curry) (set cooked:sea-curry)
            (say "Sea curry! Shared in a fight, you all hit harder."))
          ((onigiri kelp) (take onigiri) (take kelp) (give kelp-roll) (set cooked:kelp-roll)
            (say "Kelp rolls! In a fight, they make you tough."))
          ((octopus kelp) (take octopus) (take kelp) (give hot-pot) (set cooked:hot-pot)
            (say "Hot pot! Shared in a fight, it keeps you all going."))
          ((egg octopus) (take egg) (take octopus) (give takoyaki) (set cooked:takoyaki)
            (say "Takoyaki! Shared in a fight, you all hit harder."))
          ((egg cabbage) (take egg) (take cabbage) (give okonomiyaki) (set cooked:okonomiyaki)
            (say "Okonomiyaki! Share it in a fight. Nothing gets through a full stomach."))
          ((raw-meat carrot) (take raw-meat) (take carrot) (give meat-stew) (set cooked:meat-stew)
            (say "Meat stew! Makes you hit like a bear in a fight."))
          ((turnip carrot) (take turnip) (take carrot) (give veggie-stew) (set cooked:veggie-stew)
            (say "Veggie stew! Keeps you going, turn after turn."))
          ((gold-turnip carrot) (take gold-turnip) (take carrot) (give gold-stew) (set cooked:gold-stew)
            (say "Gold stew! It makes you hardier, for good."))
          ((gold-turnip fish) (take gold-turnip) (take fish) (give gold-sushi) (set cooked:gold-sushi)
            (say "Gold sushi! You'll be stronger, for good."))
          ((gold-turnip honey) (take gold-turnip) (take honey) (give gold-mochi) (set cooked:gold-mochi)
            (say "Gold mochi! It makes you tougher, for good."))
          ((golden-egg onigiri) (take golden-egg) (take onigiri) (give gold-tamago) (set cooked:gold-tamago)
            (say "Golden tamago! It makes you quicker, for good."))
          (worms (say "Not in my kitchen!"))
          (cookie (say "Sweets after the main dish, dear!"))
          (else (say "Nothing? A cold pot is no use to anyone, dear."))))
      ("Nothing"))
    (if (not asked-for-help)
      (say "{highlight The elder} is still waiting for you, dear. Off you go!")
      (say "Come home when it's done, dear. We'll cook something nice."))))

(on cast steal
  (steals (cookie 90) (cookie 90) (okonomiyaki 40) (money 200 15)
    (else (face player) (say "If you're hungry, dear, just say so.")))
  (when (success) (face player) (say "I saw that, dear. Take some for your friends, too.")))

(include "mom.test.lisp")
