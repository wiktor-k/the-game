; Genzo, Kurogane's headman, keeping the mine: it's he who holds the straws.
; The morning after Akane, Hana has him step aside.
(on start
  (unless (or kurogane-beaten lantern-walk)
    (loop
      (one-of (wait 600) (wait 800) (wait 1000))
      (sound rock))))

(on interact
  (unless akane-gone
    (face player)
    (if met-akane
      (say "Genzo: You're for the evening boat, Akane says. She's right. Mind the time.")
      (say "Genzo: The mine's shut. There's nothing to see, and nothing to buy."))
    (face down)
    (end))
  (unless (in-party hana)
    (say "Genzo: Go home, children.")
    (end))
  (lock skippable)
  (face player)
  (say "Genzo: Go home, children.")
  (lead before-genzo)
  (spread)
  (turn-to hana)
  (wait 30)
  (say "Hana: I'm sorry. Where is Akane?")
  ; At the sandals.
  (face right)
  (wait 80)
  (say "Genzo: One, every moon. And he leaves the rest of us be."
    "Genzo: We draw straws. I hold them. The first one short was my Sayo's.")
  (wait 40)
  (say "Genzo: This moon we even had to send HER. Nobody could look at anybody.")
  (when (in-party rin)
    (emote angry rin)
    (wait 40)
    (say "Rin: You didn't have to. You just did."))
  (face down)
  (say "Genzo: Nobody comes back up from there.")
  (emote dots hana)
  (wait 100)
  (say "Hana: Stand aside.")
  (emote gasp)
  (when (in-party rin) (emote gasp rin))
  (wait 80)
  (walk left 1)
  (face right)
  (learn-limit hana)
  (goal "The mine" "Akane's in there. Bring her back.")
  (set mine-open))

(on cast scan
  (if akane-gone
    (think "I held them out to her, and she smiled at me. At ME.")
    (think "Six straws. My hand didn't shake. It should have.")))

(test "in the way till Hana's said it"
  (join rin)
  (join hana)
  (interact)
  (expect (said "mine's shut"))
  (set met-akane)
  (at Genzo)
  (interact)
  (expect (said "evening boat"))
  (set akane-gone)
  (at Genzo)
  (interact)
  (expect (said "Where is Akane"))
  (expect (said "had to send HER"))
  (expect (said "Stand aside"))
  (expect (goal "The mine"))
  (expect mine-open)
  (shot kurogane-genzo)
  (at mine)
  (exit up)
  (expect (on-map mine-1)))
