; Talking to the hen: fed a worm, she lays an egg in the pen by the next
; morning, one at a time, golden one time in ten. `tomorrow:egg-laid` is what (tomorrow egg-laid)
; sets until then.

(const here-you-go "Here you go.")

(on interact
  (say "Cluck?")
  (when (has worms)
    (if (or egg-laid tomorrow:egg-laid golden-laid tomorrow:golden-laid)
      (say "She's had her worm. Come back tomorrow.")
      (ask "She eyes your worms. Give her one?"
        ("{here-you-go}"
          (take worms)
          (say "Cluck cluck! She gobbles it up and fluffs her feathers.")
          ; Once in a while, a golden one.
          (if (chance 10) (tomorrow golden-laid) (tomorrow egg-laid)))
        ("No.")))))

(on cast scan
  (think "Worm. Worm worm. Worm?"))

; Songs played nearby: the Lullaby settles her, the morning one wakes her.
(on song lullaby (emote sleepy))
(on song sun (emote alert))
