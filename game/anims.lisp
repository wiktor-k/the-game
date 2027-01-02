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
; - (pose raise), the weapon up, (pose attack), (pose cheer), arms up, or
;   (pose stand): the party's, and the first two a boss's with pictures of
;   it, Charge.png and Attack.png; monsters have none, and hop at (pose cheer)
;   and (pose raise), a quarter of a second, if nothing else here moves them.
;   So one that moves nobody needs a pose, to show who does it. (pose cheer
;   partner): the other of a double's.
; - (step-back [n])*: a small step away from the target, in n ticks (8);
;   (lunge [n])*: one in toward it.
; - (walk-to [n])*, (run-to [n])*: right up to it, n pixels a tick (2, 4).
; - (back [n])*: back to where they stand, in n ticks (8).
; - (effect name [n] [self]): played over each of those it's at, or with
;   self, over whoever does it; n ticks a frame, if not its own pace.
; - (hit): what it does lands: the damage, whether it misses, the element,
;   as the game worked out, or the HP it gives. Two or more split it, the
;   last what's left. What strikes or heals needs one; a Mirror, a boost
;   or coming back doesn't.
; - (shake n): the screen shakes for n ticks. (flash): it flashes white, as
;   at a critical hit. (wash "rrggbb"): the field turns to shades of a
;   colour till it's over; effects keep theirs.
; - (wait n)*: n ticks; (wait)*: till the effects playing are over.
; For a technique at a line or a zone of foes, one of these instead of
; (hit): each is hit as what cuts passes, with an effect on them if given,
; and another left behind along the way, a trail, if given.
; - (dash [effect [trail]])*: along the line, afterimages behind.
; - (throw what [effect [trail]])*: a thing thrown, skipping from one to the
;   next.
; - (circle what [effect [trail]])*: a thing thrown round the zone and back.
; - (spin what [effect [trail]])*: up to it, spinning in a swirl of these.
; For what helps the party:
; - (round what [trail])*: a thing thrown once round all of them.
; For anyone:
; - (fall what [n])*: a thing falls onto each of those it's at, in n ticks
;   (20).
;
; How long it takes from the start to the (hit) is its rhythm: A is on time
; from the step before the (hit) to the end of the one after, 12 ticks each
; way at most. Give each its own, never under 15 ticks to the (hit), or
; it's no more than pressing A twice. A monster's is parried from 12 ticks
; before the (hit) till then, not after. Every (hit) is a try of its own, for
; its own share, if it's 16 ticks or more after the one before; closer, it's
; the same try. What a technique cuts along its way is one.
;
; Weapons (items.lisp), skills (skills.lisp) and monsters' plain attacks
; (monsters.lisp) name theirs with (anim name), and monsters their bite to drain and their sap,
; (anim drain name) and (anim sap name). A monster's may be one for a line
; or a zone: it's at its target alone. Unless they do: slash and claw, the party's
; strikes and monsters'; steal, a theft, or Card; blast, a bomb at every
; foe; a spell's its element's, a scroll a monster uses fire-scroll and so
; on; a technique's dash, stone, shuriken or spin, by how it reaches;
; a double's its technique's; and what helps, heal, food too, mirror, boost
; and revive. A Mirror turning a spell back shows reflect, then the
; element's own plays the other way. A monster beaten, or off in smoke, is
; gone at the (hit) of vanish; one changed or come is there from the (hit)
; of appear; one called by its card and who called it trade places at that
; of call; stare is a monster's (skill scan), at someone, and
; charge a blow held back till their next turn; limit, fist, step and bell are
; limit breaks', over whoever they're at while the rest goes on. On the map, a spell shows its first effect, with its first
; sound.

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
(effect boulder "Projectile/SpriteSheetRock.png" 16 (pace 4))
(effect snow "Particle/Snow.png" 8 (pace 3))
; Trails, sparkles and smoke.
(effect ember "Particle/Fire.png" 8 (pace 2))
(effect glint "Particle/Spark.png" 10 (pace 2))
(effect spark "Magic/Circle/SpriteSheetSpark.png" 32)
(effect shield "Magic/Shield/SpriteSheetBlue.png" 24)
(effect ring "Magic/Circle/SpriteSheetOrange.png" 32)
(effect smoke "Smoke/Smoke/SpriteSheet.png" 32)
; Monsters'.
(effect bite "Attack/ClawDouble/SpriteSheet.png" 32)
(effect cuts "Attack/CutDouble/SpriteSheet.png" 32)
(effect arm "Slash/SpriteSheetSlash01.png" 26 (pace 3))
(effect splash "Elemental/Water/SpriteSheet.png" 44 (pace 3))
(effect ink-ball "InkBall.png" 16)
(effect ink-splash "InkSplash.png" 44 (pace 3))
(effect spores "Smoke/SmokeCircular/SpriteSheet.png" 30 (pace 3))
(effect wisp "Magic/Spirit/SpriteSheetBlue.png" 32 (pace 5))

; Strikes, by weapon, from the lightest: a ninjaku's, a katana's, a sword's
; and any other's, a harpoon's, held back, then sudden, and a big sword's.
(anim jab (pose raise) (step-back 6) (wait 4) (pose attack) (lunge 6) (effect slash 3) (hit) (wait 10) (back 6))
(anim cut (pose raise) (wait 14) (pose attack) (lunge 7) (effect slash 3) (hit) (wait 10) (back))
(anim slash (pose raise) (step-back) (wait 10) (pose attack) (lunge) (effect slash) (hit) (wait 10) (back))
(anim thrust (pose raise) (step-back 12) (wait 14) (pose attack) (lunge 6) (effect slash 3) (hit) (wait 10) (back))
(anim heavy-cut (pose raise) (step-back 14) (wait 16) (pose attack) (lunge 10) (effect slash 5) (shake 5) (hit) (wait 12) (back 12))
; A monster's: it draws back first, to be seen coming, and lands a moment
; after it's there, for a parry a moment late to count.
(anim claw (step-back 10) (wait 12) (lunge) (effect claw) (wait 4) (hit) (wait 8) (back))
(anim steal (pose attack) (lunge) (hit) (wait 10) (back))
; Faster than the eye, after a long breath.
(anim quick-draw (pose raise) (wait 24) (pose attack) (run-to 5) (effect slash 2) (hit) (wait 10) (back 6))

; Low, and at the feet.
(anim trip (pose raise) (wait 8) (step-back 10) (wait 6) (pose attack) (run-to 5) (effect arm 2) (hit) (wait 12) (back))

; Sheathed till then: a flash, and it's done.
(anim still-blade (wait 34) (pose attack) (flash) (run-to 14) (effect cuts 3) (shake 6) (hit) (wait 16) (back 10))

; All round, and it sticks.
(anim eight-arms (pose raise) (step-back) (wait 8) (spin ink-ball arm) (back))
; A long breath, then all teeth.
(anim last-laugh (pose raise) (shake 3) (wait 26) (pose attack) (run-to 8) (effect bite 4) (shake 10) (hit) (wait 14) (back 12))

; Bombs.
(anim blast (sound thunder) (effect star) (wait 8) (shake 8) (hit) (wait))

; Spells: arms up, then they come.
(anim fire (pose cheer) (wait 12) (sound fire) (effect fire) (wait 12) (hit) (wait))
(anim ice (pose cheer) (wait 12) (sound ice) (effect ice) (wait 12) (hit) (wait))
(anim thunder (pose cheer) (wait 12) (sound thunder) (effect thunder) (wait 12) (hit) (wait))
(anim rock (pose cheer) (wait 12) (sound rock) (effect rock) (wait 12) (shake 8) (hit) (wait))
; One after another, from high up.
; Of no element, and not much of anything.
(anim thud (pose cheer) (wait 12) (sound hit) (effect smoke) (wait 8) (shake 3) (hit) (wait))
(anim rockfall (pose cheer) (shake 20) (wait 12)
  (fall boulder) (sound rock) (effect smoke) (shake 8) (hit)
  (fall boulder) (sound rock) (effect smoke) (shake 8) (hit)
  (fall boulder) (sound rock) (effect smoke) (effect rock 3) (shake 16) (hit) (wait))
; Mastered, the whole field in their light.
(anim fire-star (pose cheer) (wait 10) (sound fire) (wash "ff4430") (wait 8) (effect fire) (wait 12) (hit) (wait) (wait 8))
(anim ice-star (pose cheer) (wait 10) (sound ice) (wash "5c8cff") (wait 8) (effect ice) (wait 12) (hit) (wait) (wait 8))
; A monster's scroll shows first, and plays slower.
(anim fire-scroll (wait 50) (sound fire) (effect fire 6) (wait 18) (hit) (wait))
(anim ice-scroll (wait 50) (sound ice) (effect ice 6) (wait 18) (hit) (wait))
(anim thunder-scroll (wait 50) (sound thunder) (effect thunder 6) (wait 18) (hit) (wait))
(anim rock-scroll (wait 50) (sound rock) (effect rock 6) (wait 18) (shake 8) (hit) (wait))

; What helps.
(anim heal (pose cheer) (sound heal) (effect spark) (wait 1) (hit) (wait))
(anim mirror (pose cheer) (sound ice) (effect shield) (wait))
(anim boost (pose cheer) (sound heal) (effect spark) (wait))
(anim rise (wait 8) (sound revive) (effect ring) (wait 16) (hit) (effect spark) (wait))
(anim revive (pose cheer) (sound revive) (effect ring) (wait 24))

; One bouncing on to the next, and the next.
(anim bounce (sound thunder) (effect thunder 3) (wait 18) (hit) (wait 8))

; A spell turned back; monsters going, and coming.
(anim reflect (sound ice) (effect shield) (wait))
(anim vanish (wait 12) (hit) (effect smoke) (wait))
(anim appear (sound door) (effect smoke) (wait 8) (hit) (wait))
(anim call (pose cheer) (sound revive) (effect ring) (wait 24) (sound door) (effect smoke) (wait 8) (hit) (wait))
(anim fire-call (pose cheer) (sound revive) (effect ring) (wait 24) (sound fire) (effect fire) (wait 12) (hit) (wait))

; Nosing about here and there, and up with it.
(anim forage (pose cheer) (effect spores 3) (wait 24) (pose cheer) (effect spores 3) (wait 24) (hit) (wait 50))

(anim charge (sound revive) (effect ring 5) (wait 24))
; Limit breaks: their gauge full, or theirs begun; and a part each time it's
; done right, a fist, a step's cut, a bell.
(anim limit (sound revive) (effect ring 2) (effect spark 3) (wait))
(anim fist (sound hit) (effect star 2) (wait))
(anim step (sound slash) (effect cuts 2) (wait))
(anim bell (sound ding) (effect spark 3) (wait))
(anim stare (pose cheer) (sound encounter) (effect ring 6) (wait 40))

; Techniques at a line or a zone.
(anim dash (pose raise) (wait 14) (dash slash) (wait 10) (back))
(anim stone (pose raise) (wait 10) (throw pebble))
(anim shuriken (pose raise) (wait 18) (circle shuriken slash))
(anim spin (pose raise) (step-back) (wait 8) (spin petal slash) (back))

; Doubles: the partner's spell on whoever does it first, then their
; technique with it.
(anim flame-cut (pose cheer partner) (sound fire) (effect fire 2 self) (wait) (pose stand partner)
  (dash fire ember) (wait 10) (back))
(anim frost-skip (pose cheer partner) (sound ice) (effect ice 2 self) (wait) (pose stand partner)
  (throw shard ice glint))
(anim storm-wheel (pose cheer partner) (sound thunder) (effect thunder 2 self) (wait) (pose stand partner)
  (circle shuriken thunder glint))
(anim landslide (pose cheer partner) (sound rock) (effect rock 2 self) (wait) (pose stand partner)
  (throw boulder rock) (shake 8))
(anim first-snow (pose cheer partner) (sound ice) (effect ice 2 self) (wait) (pose stand partner)
  (step-back) (wait 8) (spin snow ice glint) (back))
; Both at once, then a cloud of it.
(anim steam (pose cheer) (pose cheer partner) (sound fire) (effect fire 3) (wait 14) (sound ice) (effect ice 3) (wait 18)
  (sound boom) (effect smoke 5) (shake 6) (hit) (wait))
; Hurried by the partner, there and through before the glint's gone.
(anim one-breath (pose raise) (pose cheer partner) (sound heal) (effect spark 3 self) (wait 26) (pose attack) (flash)
  (run-to 16) (effect cuts 3) (shake 8) (hit) (wait 16) (back 10))
(anim second-wind (pose cheer) (pose cheer partner) (sound ice) (effect shield) (wait 18) (sound heal) (effect spark) (wait))
; Off the mirror, then on from whoever it hits: a beat to press A to.
(anim mirror-bolt (pose cheer) (pose cheer partner) (sound ice) (effect shield 3 self) (wait 16) (sound thunder)
  (effect thunder 3) (wait 14) (hit) (wait 8))
(anim leaf-wheel (pose cheer) (pose cheer partner) (wait 16) (sound slash) (round shuriken petal) (sound heal)
  (effect spark) (wait 1) (hit) (wait))

; Monsters' own, as claw. A slime's whole body; a bat's from above and
; away; teeth.
(anim tackle (step-back 12) (wait 8) (run-to 3) (wait 3) (shake 3) (hit) (wait 4) (back 10))
(anim swoop (step-back 18) (run-to 5) (effect claw 3) (wait 3) (hit) (wait 6) (back 8))
(anim bite (step-back 10) (wait 8) (run-to 5) (effect bite 3) (wait 4) (hit) (wait 8) (back 8))
; Still, then there and gone.
(anim dart (wait 26) (run-to 8) (effect bite 3) (wait 3) (hit) (wait 10) (back 4))
(anim hurl (step-back) (wait 10) (throw pebble) (wait 10) (back))
(anim burn (step-back) (wait 8) (lunge) (sound fire) (effect fire 2) (wait 8) (hit) (wait) (back))
(anim chill (step-back 12) (wait 14) (lunge) (sound ice) (effect ice 2) (wait 8) (hit) (wait) (back))
(anim puff (step-back 14) (wait 4) (lunge 12) (effect spores) (wait 6) (hit) (wait) (back))
; One paw, then the teeth.
(anim maul (step-back 14) (wait 10) (walk-to 3) (effect claw 3) (wait 4) (hit) (wait 12) (effect bite 3) (shake 6) (hit) (wait 8) (back))
(anim palm (step-back 12) (wait 16) (run-to 6) (effect star 3) (wait 3) (shake 4) (hit) (wait 10) (back))
(anim smash (lunge 16) (wait 14) (run-to 6) (effect star) (wait 4) (shake 14) (hit) (wait 14) (back 14))
(anim squash (step-back 14) (wait 6) (run-to 2) (effect spores 4) (wait 4) (shake 18) (hit) (wait 14) (back 16))
; Kurogane's: a blade up, and down. The one held high takes its time, and the
; floor feels it; both, and the embers fly.
(anim cleave (pose raise) (step-back) (wait 14) (pose attack) (lunge 6) (hit) (wait 16) (back 10))
(anim high-blade (pose raise) (step-back 14) (wait 18) (pose attack) (run-to 6) (effect star) (shake 18) (hit) (wait 20) (back 14))
(anim both-blades (pose raise) (step-back) (wait 12) (spin ember slash) (wait 6) (back))
; Two cuts, there and back in between.
(anim two-cuts (step-back 6) (wait 24) (run-to 8) (effect slash 3) (wait 3) (hit) (wait 4) (back 8) (wait 4)
  (run-to 8) (effect cuts 3) (wait 3) (hit) (wait 6) (back 6))
; An octopus's: arm after arm, and ink. A shell brought down on the water.
; Its last arm waits.
(anim arms (step-back 10) (wait 10) (lunge) (effect arm) (wait 3) (hit) (wait 8) (step-back 6) (lunge 6) (effect arm) (wait 3) (hit)
  (wait 8) (step-back 6) (wait 12) (lunge 6) (effect arm) (wait 3) (hit) (wait 9) (back))
(anim ink (pose cheer) (throw ink-ball ink-splash) (wait 28))
(anim slam (step-back 12) (wait 10) (walk-to 2) (effect splash) (wait 4) (shake 10) (hit) (wait) (back 14))
; MP drawn out.
(anim wisp (pose cheer) (sound ice) (effect wisp) (wait 14) (hit) (wait))
