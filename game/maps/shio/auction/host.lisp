; The auctioneer: three lots an evening, once a day. The lots are in
; lots.lisp; what the bidders do is all here, their own files have what they
; say and think.
(on start (trigger next-lot))

(on interact
  (if here:over
    (say "Host: Auction? What auction?")
    (say "Host: Touch nothing! Look at everything!")))

; The next lot on the table, the player up to it, free to look and talk.
(on event next-lot
  (lock)
  (set here:n (+ here:n 1))
  (lead table)
  (when (= here:n 1)
    (hop)
    (say "Host: In, in! No names, no faces, no refunds!"))
  (trigger pick-lot)
  (until (over pick-lot))
  (sound item)
  (hop)
  ; The same boasts for a jar of honey and a cursed sword, a different one
  ; each time; what he says as it goes answers them.
  (if (= here:n 1)
    (one-of
      (set here:boast 1)
      (set here:boast 2)
      (set here:boast 3)
      (set here:boast 4)
      (set here:boast 5)
      (set here:boast 6)
      (set here:boast 7)
      (set here:boast 8))
    (set here:boast (+ here:boast 3)))
  (when (> here:boast 8) (set here:boast (- here:boast 8)))
  (when (= here:boast 1) (say "Host: Kings have wept for less!"))
  (when (= here:boast 2) (say "Host: A thousand guards gave chase!"))
  (when (= here:boast 3) (say "Host: One owner! He had no more use for it!"))
  (when (= here:boast 4) (say "Host: From a place no map dares to show!"))
  (when (= here:boast 5) (say "Host: My own mother begged me not to sell it!"))
  (when (= here:boast 6) (say "Host: The sea gave it up! It wants it back!"))
  (when (= here:boast 7) (say "Host: I haven't slept since I found it!"))
  (when (= here:boast 8) (say "Host: Touch it once, you're never the same!"))
  (clear here:racoon-out)
  (clear here:frog-out)
  (clear here:white-out)
  (clear here:out)
  ; The most each will pay. Racoon knows what things are worth, and touches
  ; nothing dark.
  (if here:rare
    (set here:racoon-most here:worth)
    (one-of
      (set here:racoon-most (/ (* here:worth 7) 12))
      (set here:racoon-most (/ (* here:worth 8) 12))
      (set here:racoon-most (/ (* here:worth 9) 12))))
  (when here:dark
    (set here:racoon-out)
    (with Racoon (emote cross)))
  ; Frog goes by its mood: bored, fine, in love.
  (one-of
    (do (set here:frog-most (/ here:worth 2)) (with Frog (emote bored)))
    (do (set here:frog-most (/ (* here:worth 5) 6)) (with Frog (emote smile)))
    (do (set here:frog-most (/ (* here:worth 3) 2)) (with Frog (emote love))))
  (when (= here:n 1) (say "Host: Have a look. Then have a seat!"))
  (clear here:sat))

; here:bid is the last bid, here:top whose it is: 1 Racoon, 2 Frog, 3 White,
; 4 the player.
(on event sit
  (lock)
  (set here:sat)
  (tomorrow auction-held)
  ; Onto the cushion from well behind it: so the party's there, not in
  ; front, and faces the host too.
  (lead behind)
  (lead seat)
  (camera Host)
  (say "Host: Twenty! Who'll give me more?")
  (set here:bid 20)
  (set here:top 0)
  (bubble here:bid)
  (wait 50)
  ; A round: a go for each, the player's last. One with no raise ends it.
  ; With the player out, the others don't take their time.
  (loop
    (clear here:raised)
    ; By how much: more, the higher it is. It says nothing of the worth.
    (set here:step (* 5 (+ 1 (/ here:bid 50))))

    ; White, the host's man: only against the player, right after them,
    ; and only nearly to what it's worth.
    (when (and (= here:top 4) (not here:white-out))
      (if (> (+ here:bid here:step) (/ (* here:worth 11) 12))
        (do (set here:white-out) (say "White: Ahem. Ahem."))
        (do
          (set here:bid (+ here:bid here:step))
          (set here:top 3)
          (set here:raised)
          (with White (emote smug) (wait 30) (hop) (bubble here:bid))
          (wait 40))))

    (unless (or here:racoon-out (= here:top 1))
      (if (> (+ here:bid here:step) here:racoon-most)
        (do (set here:racoon-out) (with Racoon (emote cross)))
        (do
          (set here:bid (+ here:bid here:step))
          (set here:top 1)
          (set here:raised)
          (with Racoon (hop) (bubble here:bid))))
      (wait 15)
      (unless here:out (wait 25)))

    (unless (or here:frog-out (= here:top 2))
      (if (> (+ here:bid here:step) here:frog-most)
        (do (set here:frog-out) (with Frog (emote sad)))
        (do
          (set here:bid (+ here:bid here:step))
          (set here:top 2)
          (set here:raised)
          (with Frog (hop) (hop) (bubble here:bid))))
      (wait 15)
      (unless here:out (wait 25)))

    (unless (or here:out (= here:top 4))
      (if (< (money) (+ here:bid here:step))
        (do (set here:out) (say "Host: Light purse? Shame!"))
        (ask-money "Your bid?"
          (+ here:bid here:step) (+ here:bid here:step) (money)
          (step here:step)
          (else "pass" (set here:out))))
      (unless here:out
        ; Two steps at once, and White's afraid to be left with it.
        (when (and (not here:white-out) (>= (offered-money) (+ here:bid (* 2 here:step))))
          (set here:white-out)
          (say "White: Ahem. Ahem."))
        (set here:bid (offered-money))
        (set here:top 4)
        (set here:raised)
        (bubble here:bid party)
        ; Over what it's worth.
        (when (> here:bid here:worth) (with Racoon (emote grin)))
        (wait 40)))
    (unless here:raised (break)))

  (say "Host: Going... going...")
  (sound rock)
  (shake 8)
  (hop)
  (bubble)
  (when (= here:boast 1) (say "Host: GONE! Somewhere, a king weeps!"))
  (when (= here:boast 2) (say "Host: GONE! If a guard asks, we never met!"))
  (when (= here:boast 3) (say "Host: GONE! He won't want it back! Probably!"))
  (when (= here:boast 4) (say "Host: GONE! Don't ask me the way!"))
  (when (= here:boast 5) (say "Host: GONE! Forgive me, Mother!"))
  (when (= here:boast 6) (say "Host: GONE! Keep it away from water!"))
  (when (= here:boast 7) (say "Host: GONE! Tonight, I sleep!"))
  (when (= here:boast 8) (say "Host: GONE! Wash your hands after!"))
  (when (= here:top 1) (with Racoon (emote content)))
  (when (= here:top 2) (with Frog (emote love) (hop) (hop)))
  (when (= here:top 3) (say "Host: To... him. Again."))
  (when (= here:top 4)
    (take-money here:bid)
    (give here:lot))
  (clear here:lot)
  ; Till it's been held up.
  (when (= here:top 4) (wait 75))
  (camera party)
  (if (< here:n 3)
    (trigger next-lot)
    (do
      (set here:over)
      (say "Host: That's all! You were never here!"))))

; Somebody's hand in somebody's pocket, or on the lot: everyone's offended,
; and the party's out. The door doesn't open again that day (door.lisp).
(on event thief
  (lock)
  (with Frog (face player) (emote gasp))
  (with White (face player) (emote gasp))
  (with Racoon (face player) (emote grin))
  (hop)
  (say "Host: A THIEF! In a room full of honest smugglers!")
  (emote angry)
  (shake 8)
  (say "Host: OUT!")
  (tomorrow auction-thief)
  (fade out)
  (sound door)
  (warp shio-passage auction-door))

(on cast steal (trigger thief))

(test "sold to whoever bids most: something, and the money's gone"
  (give-money 2000)
  (interact)
  (expect (= here:n 1))
  (at lot)
  (shot auction-lot)
  (interact)
  (at cushion)
  (interact)
  (shot auction-bid)
  (offer 600)
  (expect (and (= (money) 1400) (= here:n 2))))

(test "three lots, all passed, then it's over for the day"
  (give-money 2000)
  (interact)
  (at cushion)
  (interact)
  (press b)
  (interact)
  (expect (= here:n 2))
  (at cushion)
  (interact)
  (press b)
  (interact)
  (expect (= here:n 3))
  (at cushion)
  (interact)
  (press b)
  (interact)
  (expect (and here:over tomorrow:auction-held))
  (expect (= (money) 2000))
  (at Racoon)
  (interact)
  (expect (said "never met"))
  (answer "Nothing")
  (at Frog)
  (interact)
  (expect (said "never here"))
  (at White)
  (interact)
  (expect (said "sweep")))

(test "White follows a small raise at once"
  (give-money 2000)
  (interact)
  (at cushion)
  (interact)
  (press a)
  (expect (= here:top 3)))

(test "a hand on the lot, and out, till tomorrow"
  (join rin)
  (learn steal)
  (interact)
  (at lot)
  (cast steal)
  (expect (said "honest smugglers"))
  (shot auction-thief)
  (expect (on-map shio-passage))
  (expect tomorrow:auction-thief))

(test "none of them likes it, each in their way"
  (join rin)
  (learn steal)
  (give-money 80)
  (interact)
  (at White)
  (cast steal)
  (expect (said "I'm staff"))
  (at Racoon)
  (cast steal)
  (expect (said "Too slow"))
  (expect (= (money) 30))
  (cast steal)
  (expect (said "need it more"))
  (expect (= (money) 30))
  (at Frog)
  (cast steal)
  (expect (said "soup money"))
  (expect (on-map shio-passage)))
