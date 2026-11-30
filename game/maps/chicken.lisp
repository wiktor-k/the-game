; Talking to the hen: fed a worm, she lays an egg in the pen by the next
; morning, one at a time. `tomorrow:egg-laid` is what (tomorrow egg-laid)
; sets until then.
(on talk
  (say "Cluck?")
  (when (has worms)
    (if (or egg-laid tomorrow:egg-laid)
      (say "She's had her worm. Come back tomorrow.")
      (ask "She eyes your worms. Give her one?"
        ("Here you go."
          (take worms)
          (say "Cluck cluck! She gobbles it up and fluffs her feathers.")
          (tomorrow egg-laid))
        ("No.")))))
