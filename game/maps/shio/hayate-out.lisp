; The Hayate as the world's map shows it, at Shio's pier, and out to
; Kurogane with the party in it (sailing-out): by itself, or as the player
; steers it (steering), to land where they like, at the ports on the world's
; map. X takes them on deck, at sea there, where Mizuki sails on
; (mizuki.lisp). In port it's got to over ice, if at all.
(on start
  (when sailing-out
    (music "39 - Boat")
    (when steering
      (ride hayate steered)
      (end))
    (ride hayate)
    (walk down 20)
    (walk left 1)
    (ride off)
    (clear sailing-out)
    (set spot:pier kurogane pier)
    (set mizuki-ashore)
    (warp kurogane pier)))

(on interact "deck"
  (if sailing-out
    (warp shio-ship back)
    (warp shio-ship entrance)))

(test "out to Kurogane, on deck for a while on the way"
  (set hayate-paid)
  (set sailing-out)
  (warp overworld shiohama)
  (wait 260)
  (shot hayate-sails)
  (press x)
  (expect (on-map shio-ship))
  (expect here:at-sea)
  (shot hayate-deck)
  (warp overworld shiohama)
  (shot hayate-sails-on)
  (expect (on-map kurogane))
  (expect (not sailing-out)))

(test "steered: nobody lands on a shore, and at a port with A"
  (set hayate-paid)
  (set sailing-out)
  (set steering)
  (warp overworld shiohama)
  (press down 60)
  (press left 160)
  (press up 60)
  (press a)
  (expect (on-map overworld))
  (press down 60)
  (press x)
  (expect (on-map shio-ship))
  (at 16 6)
  (press up)
  (interact)
  (answer "Yes")
  (expect (on-map overworld))
  (press right 160)
  (press down 230)
  (press left 60)
  (shot kurogane-port)
  (press a)
  (expect (on-map kurogane))
  (expect (not steering))
  (expect (not sailing-out)))
