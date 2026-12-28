; Across the door at Akane's gran's in the night, from the outside: nobody's
; meant to see.
(on interact "open"
  (sound denied)
  (say "It's barred. From the outside.")
  (when (in-party rin)
    (unless here:rin-barred
      (set here:rin-barred)
      (emote angry rin)
      (say "Rin: Who locks people IN?"))))

(test "no way out in the night"
  (join rin)
  (set kurogane-night)
  (at 7 7)
  (press down 20)
  (expect (on-map gran-house))
  (interact)
  (expect (said "From the outside")))
