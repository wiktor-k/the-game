; Mom, at home: an allowance, the Amulet as the Hero first leaves, her old
; card once it's found in the bookshelf, cooking once the Gold Cup's found,
; and a tune she hums.

(const i-have-an-idea "I have an idea")
(const not-now "Not now")

(on event mom-saw-card
  (lock)
  (face player)
  (say "Oh, my old card! I don't play anymore, dear. Take it, if you like.")
  (give mom-card)
  (face down)
  (wait 1))

(on event mom-calls
  (lock)
  (face player)
  (walk down 1)
  (face player)
  (say "Wait, dear! Before you go..."
       "Take your grandfather's amulet.")
  (give amulet)
  (say "Now off you go. The elder is waiting!")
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
    (say "Here's your allowance. Don't spend it all at once!")
    (give-money 200)
    (set got-allowance))
  ; What she makes of it all, once each.
  (when (and (in-party hana) (not mom-met-hana))
    (set mom-met-hana)
    (say "And who's this? Sit, dear, sit. There's always a spare bowl in this house."))
  (when (and amulet-stolen (not mom-knows))
    (set mom-knows)
    (say "The amulet, stolen? ...Oh, never mind, dear. Your grandfather always said it wanted to go home."))
  (when (and shrine-sumire (not mom-heard))
    (set mom-heard)
    (say "Those bells. I stopped humming last night, and they went on without me."))
  ; Cooking, once the Gold Cup is found: two things to put together.
  (when (has gold-cup) (done tell-mom))
  (if (has gold-cup)
    (ask "Hungry? What shall we make?"
      ("{i-have-an-idea}"
        (pick-item "Cook with what?"
          ((onigiri fish) (take onigiri) (take fish) (give sushi)
            (say "Sushi, rolled just right!" "Eat it in a fight and you'll be quick as a fish."))
          ((onigiri shrimp) (take onigiri) (take shrimp) (give sushi)
            (say "Sushi, rolled just right!" "Eat it in a fight and you'll be quick as a fish."))
          ((onigiri calamari) (take onigiri) (take calamari) (give sushi)
            (say "Sushi, rolled just right!" "Eat it in a fight and you'll be quick as a fish."))
          ((onigiri egg) (take onigiri) (take egg) (give tamago-sushi)
            (say "Tamago sushi, sweet and fluffy." "Eaten in a fight, it sharpens your eye for weak spots."))
          ((onigiri honey) (take onigiri) (take honey) (give mochi)
            (say "Sweet mochi. It puts anyone back on their feet!"))
          ; With what Shiohama's spice seller has (kiku.lisp).
          ((fish wasabi) (take fish) (take wasabi) (give sashimi)
            (say "Sashimi, and oh! That green goes straight up the nose." "Eat it in a fight and nothing blurs."))
          ((calamari curry-spice) (take calamari) (take curry-spice) (give sea-curry)
            (say "Sea curry! Enough for the whole party." "Share it in a fight and everyone hits harder."))
          ((onigiri kelp) (take onigiri) (take kelp) (give kelp-roll)
            (say "Kelp rolls, dear. Your grandfather lived on these at sea." "Eat it in a fight and you'll be harder to knock about."))
          ((octopus kelp) (take octopus) (take kelp) (give hot-pot)
            (say "Hot pot! Everyone lean in." "Share it in a fight and it keeps you all going."))
          ((egg octopus) (take egg) (take octopus) (give takoyaki)
            (say "Takoyaki! Enough for the whole party." "Share it in a fight and everyone hits harder. Octopus power!"))
          ((egg cabbage) (take egg) (take cabbage) (give okonomiyaki)
            (say "Okonomiyaki, sizzling hot! Enough for the whole party." "Share it in a fight. Nothing gets through a full stomach!"))
          ((raw-meat carrot) (take raw-meat) (take carrot) (give meat-stew)
            (say "Meat stew, thick and hearty!" "Eat it in a fight and you'll hit like a bear."))
          ((turnip carrot) (take turnip) (take carrot) (give veggie-stew)
            (say "Veggie stew, warm and hearty." "Eat it in a fight and it keeps you going, turn after turn."))
          ((gold-turnip carrot) (take gold-turnip) (take carrot) (give gold-stew)
            (say "Gold stew!" "Eat it and you'll be hardier for good, dear."))
          ((gold-turnip fish) (take gold-turnip) (take fish) (give gold-sushi)
            (say "Gold sushi!" "This one makes you stronger, and it stays."))
          ((gold-turnip honey) (take gold-turnip) (take honey) (give gold-mochi)
            (say "Gold mochi, sticky and sweet." "Nothing knocks you over after this one."))
          ((golden-egg onigiri) (take golden-egg) (take onigiri) (give gold-tamago)
            (say "Golden tamago..." "Eat it and your feet will never forget it."))
          (worms (say "Not in my kitchen!"))
          (cookie (say "Sweets after the main dish, dear!"))
          (else (say "Nothing? Then come back when you have an idea."))))
      ("{not-now}"))
    (if (not asked-for-help)
      (say "The elder is still waiting for you, dear. Off you go!")
      (do
        (if (in-party rin)
          (say "Oh, Rin! Keep an eye on my little hero for me, will you?"
               "Rin: Don't worry, I'll bring him back in one piece!")
          (one-of
            (say "Be careful out there, dear.")
            (say "Did you eat your breakfast?")))
        (say "Come home once the elder's errand is done. We'll cook something nice.")))))

(include "mom.test.lisp")
