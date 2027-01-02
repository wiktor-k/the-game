; The keeper of Grod's gate: in it, and it's shut, till there's a smith
; again (tetsu-forge); then beside it. The frog takes the party back to the
; village meanwhile.
(on interact
  (face player)
  (if tetsu-forge
    (one-of
      (say "There's a smith, there's a gate. Go on through.")
      (say "Anyone says thank you to me too nicely, I shut it again."))
    (do
      (say "Gate's shut. The last one I let out said thank you. So politely. Then we'd no smith.")
      (if tetsu-told
        (say "No smith, no gate.")
        (say "{highlight Kugi}'s at the forge. Ask there.")))))

(on cast scan
  (if tetsu-forge
    (think "Shut, open. Open, shut. It's a good gate.")
    (think "I thanked him back. That's what I can't get over.")))

(test "nobody out till there's a smith"
  (interact)
  (expect (said "So politely"))
  (at 22 33)
  (press down 90)
  (expect (on-map grod))
  (shot grod-gate)
  (set tetsu-forge)
  (warp grod entrance)
  (at 22 33)
  (exit down)
  (expect (on-map overworld)))
