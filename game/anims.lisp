; How blows, spells and techniques play out in battle, and the effects they
; play.
;
; (effect name "file" width [(pace n)] [(frame n)])
; - file: a sheet in the pack's FX, frames side by side, each so many pixels
;   wide. A frame shows for n ticks (60 a second), 4 if not given; (frame n)
;   shows that one alone, from 0, of a sheet of different ones.
;
; (anim name step …): its steps, one after another. Those marked * take
; time, the next waits for them.
; - (sound name): a sound effect, as scripts' (sound …).
; - (pose attack), (pose cheer), arms up, or (pose stand): the party's; most
;   monsters have none.
; - (lunge [n])*: a small step in toward the target, in n ticks (8).
; - (walk-to [n])*, (run-to [n])*: right up to it, n pixels a tick (2, 4).
; - (back [n])*: back to where they stand, in n ticks (8).
; - (effect name [n] [self]): played over each of those it's at, or with
;   self, over whoever does it; n ticks a frame, if not its own pace.
; - (hit): what it does lands: the damage, whether it misses, the element,
;   as the game worked out. Two or more split it, the last what's left.
; - (shake n): the screen shakes for n ticks. (flash): it flashes white, as
;   at a critical hit.
; - (wait n)*: n ticks; (wait)*: till the effects playing are over.
; For a technique at a line or a zone of foes, one of these instead of
; (hit): each is hit as what cuts passes, with an effect on them if given.
; - (dash [effect])*: along the line, afterimages behind.
; - (throw what [effect])*: a thing thrown, skipping from one to the next.
; - (circle what [effect])*: a thing thrown round the zone and back.
; - (spin what [effect])*: up to it, spinning in a swirl of these.
;
; Skills (skills.lisp) and monsters' plain attacks (monsters.lisp) name
; theirs with (anim name). Unless they do: slash and claw, the party's
; strikes and monsters'; steal, a theft, or Card; blast, a bomb at every
; foe; a spell's its element's, a scroll a monster uses fire-scroll and so
; on; a technique's dash, stone, shuriken or spin, by how it reaches.
; Healing, a Mirror's shield, monsters coming and going and the doubles
; aren't here: the game has those.

(effect slash "Attack/Cut/SpriteSheet.png" 32)
(effect claw "Attack/Claw/SpriteSheet.png" 32)
(effect star "Magic/Circle/SpriteSheetSpark2.png" 32)
(effect fire "Elemental/Flam/SpriteSheet.png" 25)
(effect ice "Elemental/Ice/SpriteSheetB.png" 32)
(effect thunder "Elemental/Thunder/SpriteSheet.png" 20)
(effect rock "Elemental/RockSpike/SpriteSheet.png" 54)
; Thrown and swirling.
(effect pebble "Particle/RockGray.png" 16 (frame 1))
(effect shuriken "Projectile/BigShuriken.png" 23 (pace 2))
(effect petal "Particle/LeafPink.png" 12 (pace 3))
(effect shard "Projectile/IceSpike.png" 18 (pace 2))
; Trails, sparkles and smoke.
(effect ember "Particle/Fire.png" 8 (pace 2))
(effect glint "Particle/Spark.png" 10 (pace 2))
(effect spark "Magic/Circle/SpriteSheetSpark.png" 32)
(effect shield "Magic/Shield/SpriteSheetBlue.png" 24)
(effect ring "Magic/Circle/SpriteSheetOrange.png" 32)
(effect smoke "Smoke/Smoke/SpriteSheet.png" 32)

; Strikes.
(anim slash (pose attack) (lunge) (effect slash) (hit) (wait 10) (back))
(anim claw (lunge) (effect claw) (hit) (wait 10) (back))
(anim steal (pose attack) (lunge) (hit) (wait 10) (back))
; Faster than the eye: up to it and back in the time of a plain cut.
(anim quick-draw (pose attack) (run-to 8) (effect slash 2) (hit) (wait 6) (back 6))

; Bombs.
(anim blast (sound thunder) (effect star) (wait 8) (shake 8) (hit) (wait))

; Spells.
(anim fire (pose cheer) (sound fire) (effect fire) (wait 12) (hit) (wait))
(anim ice (pose cheer) (sound ice) (effect ice) (wait 12) (hit) (wait))
(anim thunder (pose cheer) (sound thunder) (effect thunder) (wait 12) (hit) (wait))
(anim rock (pose cheer) (sound rock) (effect rock) (wait 12) (shake 8) (hit) (wait))
; A monster's scroll shows first, and plays slower.
(anim fire-scroll (wait 50) (sound fire) (effect fire 6) (wait 18) (hit) (wait))
(anim ice-scroll (wait 50) (sound ice) (effect ice 6) (wait 18) (hit) (wait))
(anim thunder-scroll (wait 50) (sound thunder) (effect thunder 6) (wait 18) (hit) (wait))
(anim rock-scroll (wait 50) (sound rock) (effect rock 6) (wait 18) (shake 8) (hit) (wait))

; Techniques at a line or a zone.
(anim dash (dash slash) (wait 10) (back))
(anim stone (throw pebble))
(anim shuriken (circle shuriken slash))
(anim spin (spin petal slash) (back))
