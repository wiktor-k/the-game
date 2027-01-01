; Hako, a mimic, in the Low Tide: something he swallowed wants out, and he has
; the hiccups; what's come up lies about him. A fright cures them: trolls, by
; the Mountain King, as the ghost by him hasn't managed. Then he teaches the end
; of Pop Goes the Weasel and is off. Played anywhere, it brings him, (map
; (visit …)) in songs.lisp, to sell what he's swallowed since.
(on start
  (when hako-free (hide) (end))
  (loop
    (one-of (wait 90) (wait 150) (wait 220))
    (unless hako-cured (emote gasp) (hop))))

(on interact
  (face player)
  (when hako-cured (trigger hako-teaches) (end))
  (hop)
  (one-of
    (say "Hako: Hic! Mind the cheese. Hic! It was a whole one.")
    (say "Hako: Three days. Hic! Three days, and things keep coming up.")
    (say "Hako: Hic! We'd trolls by my old cave. Hic! Nobody there had this.")))

(on song mountain
  (when hako-cured (end))
  (lock)
  (emote alarm)
  (hop)
  (wait 30)
  (sound close)
  (face up)
  (wait 90)
  (face player)
  (say "Hako: Trolls! Where?")
  (wait 100)
  (emote dots)
  (wait 80)
  (say "Hako: ...Not a hic. Not one!")
  (set hako-cured)
  (trigger hako-teaches))

(on song else (emote gasp))

(on event hako-teaches
  (lock)
  (face player)
  (say "Hako: I'll owe nobody. Here's how my tune ends. You know it. Everyone does.")
  (teach-song weasel)
  (unless (knows-song weasel)
    (say "Hako: It goes pop, not plop. Again!")
    (end))
  (hop)
  (say "Hako: Pop! Play that, and you've company.")
  (set hako-free)
  (face up)
  (sound close)
  (wait 20)
  (vanish))

; Called, wherever the party is. The list of what's of use now gets longer as
; they get about.
(on event visit
  (lock)
  (face player)
  (camera Hako)
  (wait 40)
  (one-of
    (say "Hako: Pop! That's my tune.")
    (say "Hako: I was heavier yesterday. Come, look.")
    (say "Hako: Ooh. Is this where you live?"))
  (loop
    (ask "Hako: Well?"
      ("Wares"
        (if met-akane
          (shop onigiri noodles spring-water ginseng
            (some 5 cookie mochi sushi curry-udon hot-pot smoke-bomb heal-scroll thunder-scroll rock-scroll (sprout-band 150)
              (dew-ring 150) (glass-charm 200) (spyglass 150) (guard-ring 150) (iron-anklet 120) swift-boots (coral-ring 200) (ember-ring 200) (storm-ring 200)
              (pearl-ring 200)))
          (shop onigiri noodles spring-water ginseng
            (some 4 cookie mochi sushi curry-udon hot-pot smoke-bomb curry-spice wasabi heal-scroll fire-scroll
              ice-scroll thunder-scroll rock-scroll (sprout-band 150) (dew-ring 150) (glass-charm 200)))))
      ("Been far?"
        (one-of
          (say "Hako: Up a mountain. Cold. I ate a hat.")
          (say "Hako: Under a bed, three weeks. Lovely. Nobody looked.")
          (say "Hako: On a ship. They sat on me. All the way.")
          (say "Hako: A castle. Full of keys. I don't hold with keys.")))
      ("Nothing" (break))))
  (say "Hako: Mind your fingers.")
  (face up)
  (sound close)
  (wait 20)
  (vanish))

(on cast scan
  (think "Is it the anchor? It's the anchor."))

(on cast steal
  (face player)
  (sound close)
  (say "Snap! All your fingers are still there. He counts them too."))

(test "the hiccups, till there are trolls; then his tune, and he's off"
  (interact)
  (expect (said "Hic!"))
  (give pan-flute)
  (learn-song joy)
  (learn-song mountain)
  (at Hako)
  (shot hako)
  (play joy)
  (expect (not hako-cured))
  (play mountain)
  (expect (said "Not a hic"))
  (play weasel)
  (expect (and (knows-song weasel) hako-free))
  (expect (said "you've company")))

(test "called by it, he sells, and is gone"
  (set hako-free)
  (give pan-flute)
  (learn-song weasel)
  (warp forest entrance)
  (play weasel)
  (expect (offers "Wares"))
  (answer "Been far?")
  (expect (said "Hako: "))
  (answer "Wares")
  (expect (sells ginseng))
  (shot hako-wares)
  (press b)
  (answer "Nothing")
  (expect (said "Mind your fingers")))
