; A door in the smugglers' way, by the ladder up to the warehouse, with a
; hole to peek through: another object, there while here:peek. The
; password's a sailor's, on the Hayate; once given, the voice knows the
; face. Open, `unless here:open`, it's gone, and there's the way in.
(on start
  ; Shut again, however the talk ended.
  (loop (until here:peek) (clear here:peek)))

(on interact "knock"
  (sound rock)
  (wait 30)
  (set here:peek)
  (when tomorrow:auction-thief
    (say "Voice: Hands in your own pockets. Till tomorrow.")
    (end))
  (when tomorrow:auction-held
    (say "Voice: Nothing left. Tomorrow.")
    (end))
  (if auction-known
    (say "Voice: You. In.")
    (do
      (say "Voice: What.")
      (code "Voice: Password?"
        ((right right up left a) (say "Voice: Quick. In.") (set auction-known))
        (else (say "Voice: Wrong door.") (end)))))
  (clear here:peek)
  (sound door)
  (set here:open))

(test "in with the password, then with the face"
  (no-monsters)
  (interact)
  (enter (up up up up up))
  (expect (said "Wrong door"))
  (interact)
  (shot auction-door)
  (enter (right right up left a))
  (expect here:open)
  (exit up)
  (expect (on-map shio-auction))
  (interact)
  (walk-to 4 6)
  (exit down)
  (expect (on-map shio-passage))
  (at door)
  (interact)
  (expect (said "You. In."))
  (exit up)
  (expect (on-map shio-auction)))

(test "once a day"
  (no-monsters)
  (tomorrow auction-held)
  (interact)
  (expect (said "Tomorrow"))
  (expect (not here:open))
  (sleep)
  (interact)
  (expect (not (said "Tomorrow"))))

(test "not for thieves, that day"
  (no-monsters)
  (set auction-known)
  (tomorrow auction-thief)
  (interact)
  (expect (said "your own pockets"))
  (expect (not here:open))
  (sleep)
  (interact)
  (expect (said "You. In.")))
