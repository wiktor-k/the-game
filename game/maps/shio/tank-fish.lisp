; One of the fish in the tank below the Hayate's deck: there once one like it
; was caught. `fish` in Tiled is which, `far` how many tiles it
; swims back and forth: each has its place, so they're never in each other's way.
(on start
  (unless (caught prop:fish) (hide))
  (loop
    (one-of (wait 20) (wait 80) (wait 140))
    (walk right prop:far)
    (one-of (wait 20) (wait 80) (wait 140))
    (walk left prop:far)))
