; Items: (item id "Name" "icon" effect "Description")
;
; - id: name used in scripts, e.g. (give potion)
; - icon: image in assets/ninja-adventure/Items
; - effect: (heal hp), (heal all), key: kept for scripts, not used up, or
;   gear, worn by one party member and raising one of attack, defense or
;   speed: (weapon (attack n)), (armor (defense n)), (accessory (speed n)).
;   A weapon with a SpriteInHand.png next to its icon shows when striking.

(item potion "Potion" "Potion/LifePot.png" (heal 30)
  "Restores 30 HP.")

(item onigiri "Onigiri" "Food/Onigiri.png" (heal 10)
  "A rice ball. Restores 10 HP.")

(item medipack "Medipack" "Potion/Medipack.png" (heal all)
  "Restores all HP.")

(item dynamite "Dynamite" "Projectile/Dynamite.png" key
  "Clears rubble. Stand well back.")

(item ninjaku "Ninjaku" "Weapons/Ninjaku/Sprite.png" (weapon (attack 3))
  "A short, straight ninja blade.")

(item katana "Katana" "Weapons/Katana/Sprite.png" (weapon (attack 4))
  "A samurai's curved sword.")

(item big-sword "Big Sword" "Weapons/BigSword/Sprite.png" (weapon (attack 8))
  "Heavy, and it hits like it.")

(item chain-mail "Chain Mail" "Gear/Armor.png" (armor (defense 4))
  "Iron rings that turn a blade.")

(item guard-ring "Guard Ring" "Gear/Ring.png" (accessory (defense 2))
  "A ring that wards off blows.")

(item swift-boots "Swift Boots" "Gear/Boot.png" (accessory (speed 3))
  "Light boots. Turns come sooner.")
