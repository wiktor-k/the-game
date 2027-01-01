; The bowl by the stone frog: the day's first catch goes in it. For a fish
; left, once a day, everyone's rested.
(on interact "give"
  (if tomorrow:shio-fed
    (say "A fish lies in the bowl. The frog looks pleased. It always does.")
    (do
      (say "An empty bowl. The day's first catch goes to the frog.")
      (pick-item "Leave what?" fish shrimp calamari octopus)
      (take (picked))
      (tomorrow shio-fed)
      (sound rest)
      (heal)
      (until (calm))
      (say "A warm breeze off the sea. Everyone feels rested."))))

(test "a fish a day, and everyone's rested"
  (join rin)
  (wound 1)
  (give (shrimp 2))
  (at bowl)
  (interact)
  (pick shrimp)
  (expect (full-hp))
  (expect (= (count shrimp) 1))
  (at bowl)
  (interact)
  (expect (said "looks pleased")))
