; The fisher by the river, starving: her rod for any food, then worms for
; sale, and a warm stew wanted.

(on interact
  (face player)
  ; What's going round, once a visit.
  (unless here:fisher-news
    (set here:fisher-news)
    (if shrine-sumire
      (say "Those bells over the river went quiet. Then last night, there they were again.")
      (when met-hana
        (say "Somebody ran over that bridge like the river was on fire. Not a bite till noon."))))
  (if fed-fisher
    (do
      ; An errand: a warm stew, for gold.
      (unless errand-stew
        (if (has veggie-stew)
          (do (say "Is that veggie stew? It smells like home...")
            (ask "Could I have it?"
              ("Yes"
                (say "Warm at last! Here, for your trouble.")
                (take veggie-stew)
                (set errand-stew)
                (done stew)
                (give-money 150))
              ("No")))
          (do
            (unless asked-stew
              (set asked-stew)
              (say "What I'd give for a warm {icon veggie-stew}veggie stew, out here on the cold bank..."))
            (errand stew "Warm stew" veggie-stew "The fisher wants a warm veggie stew."))))
      (if (has silver-cup)
        (say "Any luck? Try the pond too.")
        (say "Something shiny glints down there. Maybe you'll hook it!"))
      (say "Need worms? I dig them up fresh.")
      (shop worms))
    (do
      (say "Shh, the fish are... oh, who am I kidding."
           "Three days without a bite. The fish haven't had one either.")
      (ask "Got anything to eat?"
        ("Yes"
          (pick-item "Give what?"
            ((kind food)
              (say "Mmm! ...Mmm. Here, take my rod. I've had enough of fish for a while.")
              (take (picked))
              (give (worms 10) fishing-rod)
              (set fed-fisher)
              (say "Face the water, hold {icon a} and let go to cast. When it bites, {icon a}, quick!"
                   "Hold {icon a} to reel in, and ease off when it thrashes."
                   "A worm a bite. When they run out, I've got more."))))
        ("No" (say "Oh... I'll just sit here and starve, then.")))))
  (face down))

(on cast steal
  (steals (worms 70) (worms 70) (scale 40) (fish 20)
    (else (face player) (say "The only bite in days, and it's you.")))
  (when (success) (say "Hm? Thought I had a bite.")))

; No song does any good here.
(on song else
  (face player)
  (emote annoyed)
  (say "Shh! There's one fish down there, and now it knows.")
  (face down))

(test "her rod for any food"
  (give apple permit)
  (at fisher)
  (interact)
  (expect (said "without a bite"))
  (answer "Yes")
  (press a)
  (interact)
  (expect (and (has fishing-rod) (has worms 10) (not (has apple)) (has permit)))
  (at fisher)
  (interact)
  (expect (said "shiny")))

(test "a warm stew for gold, once"
  (set fed-fisher)
  (at fisher)
  (interact)
  (press b)
  (expect (errand stew))
  (give veggie-stew)
  (at fisher)
  (interact)
  (answer "Yes")
  (expect (said "Warm at last"))
  (press b)
  (expect (and (>= (money) 150) (not (has veggie-stew))))
  (expect (done stew))
  (give veggie-stew)
  (at fisher)
  (interact)
  (expect (not (said "veggie stew"))))
