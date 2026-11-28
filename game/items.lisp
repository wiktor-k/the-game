; Items: (item id "Name" "icon" effect "Description")
;
; - id: name used in scripts, e.g. (give potion)
; - icon: image in assets/ninja-adventure/Items
; - effect: (heal hp), (heal all), or key: kept for scripts, not used up

(item potion "Potion" "Potion/LifePot.png" (heal 30)
  "Restores 30 HP.")

(item onigiri "Onigiri" "Food/Onigiri.png" (heal 10)
  "A rice ball. Restores 10 HP.")

(item medipack "Medipack" "Potion/Medipack.png" (heal all)
  "Restores all HP.")

(item dynamite "Dynamite" "Projectile/Dynamite.png" key
  "Clears rubble. Stand well back.")
