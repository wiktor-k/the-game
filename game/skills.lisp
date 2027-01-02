; Skills, learnt from scrolls in a weapon's slots (items.lisp: a scroll's
; (teaches id)). Battles won teach them their monsters' AP; once a scroll
; has had what its skill needs, the character knows it and the scroll
; crumbles away.
;
; (spell id "Name" what (mp n) (learn n) "About.")
; - what: (fire n), (ice n), (thunder n) or (rock n), damage to one foe;
;   (void n), the same of no element, more to nobody and less to nobody;
;   (heal n), HP to one of the party; or (mirror n), ice magic, a barrier
;   on one of the party for n of their turns, as Reflect in Final Fantasy:
;   a spell cast at them (a monster's, or healing from the rest of the
;   party) bounces back to whoever cast it. Spells on everyone, and items,
;   go through. Each cast of a Mirror counts 20 towards learning or
;   mastering it. (sap n), ice magic: up to n MP drawn out of a foe, what it
;   has, for the caster, as monsters sap the party's for themselves. (boost name), leaf magic: a
;   dish's boost (items.lisp: haste, guard, power, regen or focus) on one
;   of the party for 3 of their turns, bounced by a Mirror as healing is;
;   each cast counts 20, as a Mirror's.
; - mp: what casting it costs once learnt; while it's being learnt, more
;   (twice at first), and it's weaker (half at first) and may fizzle.
; - learn: the AP to learn it; without, nobody does: it's for monsters and
;   cards (cards.lisp's does), or a weapon's own, lent while it's held by the
;   scroll burned into it. Faster in an element the character is at
;   home in (party.lisp's affinity), which learning it moves their way.
;   Healing is leaf magic, with an affinity of its own and no opposite;
;   so are boosts, and Call, waking what's left of a monster in its card.
;   With both of a weapon's slots learning (or mastering), each scroll gets
;   three quarters; two of the same skill learn it together, half as fast
;   again, and both crumble. Two of the same gain learn one each.
; - (rank n), optional: how long until the caster's next turn, 1 to 8, as
;   in Final Fantasy X: 3 (as an attack) unless given, 2 for something
;   quick, up to 8 for something mighty. A wait of rank/3 times their usual.
;
; (tech id "Name" (hit n) (mp n) (learn n) "About.")
; - a technique: a strike at one foe, n in a hundred of a plain attack's
;   damage, its defense counting; no element, so it moves no affinity.
;   Learnt and cast like a spell, rank too, but only in battle.
; - (line how) or (zone how), optional: it reaches more than one foe, each
;   hit as hard (its own defense counting). A line runs from the user
;   through the foe aimed at and on: (line dash), the user dashes along it,
;   or (line stone), a stone skips along it. A zone is round the foe aimed
;   at: (zone shuriken), a shuriken flies round it, or (zone spin), the
;   user spins there in a swirl of petals.
; - (later n), optional: the next turn of whoever it hits comes n in a
;   hundred of their usual wait later, a boss's too, as Final Fantasy X's
;   Delay Attack; once, till they've had that turn. The turn column shows it
;   while aiming.
;
; (cures), optional, in what heals: the status they have goes too, poison say;
;   without, it only gives HP, as items do. Mastered beside it, it's the same.
;
; (inflicts status n), optional, in a technique: what it may leave on whoever
;   it hits, stun, burn, slow, shock, sleep or poison, n times in a hundred.
;
; (runes "line" …), optional: what it's written in, as its scroll is, if one
;   teaches it, and as it's read when a monster does it: up to four lines of two
;   places, each a rune, its colour (r b g y) and its sign (t triangle, w waves, x
;   cross, o ring, d diamond, p plus), or .. for none. They've to say something
;   (game/README.md has the words), and who lays the same by hand gets this skill,
;   changed by what else is said; the first one here, where several say it. By
;   itself, with strike, struck, once or always, it's what gear does instead,
;   habits.lisp's, but for a gain.
; (uncopyable), optional: nobody's to have it off a monster. The build sees to it
;   that no scroll teaches it, and that its runes, longer lines or more of them, fit
;   on no board: they're there to be read, a word after the other.
; (grades "Ember" "Blaze" "Wildfire"), optional, beside those: what one laid by
;   hand is called, weaker, stronger and strongest; else always as it is. Its
;   reach comes after (Fire Line, Fire Wheel, Fire Rain).
;
; (map what), optional, in a spell: what it does cast on the map where
;   nobody takes one: (map freeze), the water ahead to ice; (map light),
;   light round the party on a dark map. Its scroll does the same.
;
; (anim name), optional, in a spell, a technique, a double, Steal or Card:
;   how it plays out in battle, one of anims.lisp's; unless given, by its
;   element or what it helps with, or how it reaches; a double's, its
;   technique's.
;
; (double id "Name" (of one other) (hit n) "About.")
; - a double technique, as in Chrono Trigger: two do it together, each their
;   half, both listed before. Never learnt: in the Skill list of either while
;   each knows theirs. Each pays the MP of theirs, and both wait (rank too)
;   as if each had done it. What it does goes by what it's of:
;   - a technique at a line or a zone, and a spell: n in a hundred of a plain
;     attack's damage to each foe reached, the spell's element counting, its
;     status too;
;   - such a technique and a healing spell, (heal n) in place of (hit n):
;     everyone standing healed n in a hundred of what the spell heals;
;   - two spells: n in a hundred of both to one foe, with no element for it to
;     resist; and it's shocked;
;   - a charge and Haste: the blow lands at once, n in a hundred of their
;     attack, nothing to break it;
;   - a healing spell and a Mirror, (heal n): the next of the party to fall
;     gets back up, once, with n in a hundred of what the spell heals;
;   - a Mirror and a spell: n in a hundred of the spell to one foe, then to
;     the next, and round again, for as long as A is on time, five at most.
;
; (charge id "Name" (hit n) (broken what …) (mp n) "About.")
; - a blow held back: chosen, whoever does it is ringed in yellow, and it
;   lands by itself on their next turn, as far away as its rank; they do
;   nothing else meanwhile. n in a hundred of their attack, before the
;   defense is taken off, so it's for hard shells; no harder than any other
;   on whoever defends. Two plain attacks make 200 at rank 3, 233 at 4,
;   267 at 5: it has to beat that.
; - (broken what …): what makes them lose it, their MP too, if it hurts them
;   before: anything of an element, or a blow taking so many in a hundred of
;   their most HP, 1 for any; or either.
; - With (learn n), a scroll teaches it; without, it's for monsters, called
;   ones too.
;
; (stance id "Name" (answer n) (mp n) "About.")
; - for themselves alone: they defend, and the first strike to land on them
;   before their next turn is answered with one of theirs, n in a hundred of
;   their attack; not a spell, nor what reaches several at once. (learn n) as
;   for a charge.
;
; (drain id "Name" (hit n) (mp n) "About.")
; - a bite: n in a hundred of a plain attack's damage, all of it back as HP.
;   No scroll teaches it: it's for monsters, called ones too.
;
; Monsters use these too, (skill id) in monsters.lisp: as strong as just
; learnt, for the same MP out of their own (mp n).
;
; (steal id "Name" (mp n) (learn n) "About.")
; (scan id "Name" (mp n) (learn n) "About."): at a foe, its HP, its
;   element, what it has and its (about …) from monsters.lisp; on the map,
;   at someone, their (on cast scan …). Mastered by uses, as Steal.
; - takes an item from a foe: what's on its list (its steal list in
;   monsters.lisp, or what it may drop), rarest first, each its chance in a
;   hundred; taken off the list, so stealing again tries the rest.
;   (master n) without more: the rarer what's stolen, the more towards
;   mastering it (100 less its chance); mastered, two goes at each.
;
; (card id "Name" (mp n) (learn n) "About.")
; - turns a foe into its card (the one it drops), not a boss, and only
;   with the Cards: 5 in a hundred at full HP, up to 90 near none. Taken,
;   it's beaten, but leaves no AP, gold or drops, nor does its (on dead …).
;   (master n) without more: 100 for each capture.
;
; (call id "Name" (mp n) (learn n) "About.")
; - a monster by its card, in the caster's place: see (calls …) in
;   cards.lisp. In battle only, and only with the Cards. (master n) without
;   more: a call counts as much as its card's strength.
; (wake id "Name" (of call) (mp n) "About.")
; - Call mastered, beside it (Call★): whoever sleeps in a card that's
;   unique. The card isn't used up, but rests till a night's sleep. Never
;   learnt: there once the Call skill is mastered.
; (recall id "Name" (of spell) (mp n) "About.")
; - those who came with whoever does it and fell are called again: a
;   monster's side, or by a card those along with it. It has that spell's
;   scroll for its look, which a monster doing it shows, and who's called.
;   For monsters, called ones too: no scroll teaches it.
; (mime id "Name" (of anyone) (mp n) "About.")
; - what was done last in the battle is done again, for no more than its own
;   MP and as strong as whoever does it: an attack, a skill, or defending;
;   not doubles, items, or what takes a card. (of allies): the last by
;   someone else on their side. Copied, it's gone, till somebody does
;   something else. For monsters, called ones too.
; (cover id "Name" (mp n) "About.")
; - defends till the next turn, and steps in between when one of the
;   others is struck at, taking it for them; spells, and what reaches
;   several, it lets by. For monsters, called ones too.
; (forage id "Name" (mp n) "About.")
; - something that grows or lies about here, one of the map's `forage`, or
;   of consts.lisp's forage-anywhere, once a battle. Whoever of the party
;   can do with all of it has it there and then, worst off first, food for
;   all too; or else it's for the bag, as bait and spices are. A foe eats it,
;   one of its side hurt, and then it's food if there's any, or has it on it
;   till it's beaten, as what it stole. For monsters, called ones too.
;
; (spread id "Name" (of spell) (all) (power n) (mp n) "About.")
; - a spell listed before it, reaching more, as one mastered beside it does,
;   see below, but a skill of its own: (all), every foe, or healing, the whole
;   party; (zone) round the foe aimed at or (line) through it, damage only;
;   n in a hundred as strong as that spell is for whoever casts it. No scroll
;   teaches it: burned into a weapon, one lends it while that's held.
;
; (redeem id "Name" (of card) (mp n) "About.")
; - Card mastered, beside it (Card★): redeems a card from the Cards for
;   the two items it becomes (cards.lisp). Never learnt: there once the
;   Card skill is mastered. From the Skills tab, or in battle (a turn).
; (reveal id "Name" (of scan) (mp n) "About.")
; - Scan mastered, beside it (Scan★): on the map, Y with nothing ahead
;   reveals what's hidden around; again, at 0 MP, hides it. Never learnt:
;   there once the Scan skill is mastered. Not in battle.
;
; (gain id "Name" what (learn n) "About.")
; - what: (attack n), (defense n), (speed n), (max-hp n) or (max-mp n),
;   more of it for good; while it's being learnt, as much of it as is
;   learnt. Learnt again and again, each time half as slow again as the
;   first.
;
; (master n what…), optional, in a spell or a technique: how it's mastered,
;   as in Tales of Phantasia. A scroll of a skill known already, in a
;   weapon's slot, counts the HP its uses take off foes or heal in battle
;   (no more than they had, or lacked); unseen in battle, a yellow bar in
;   the Skills tab. At n, after the battle, it's mastered and the scroll
;   crumbles away; a star after its name. Taking the scroll out or changing
;   the weapon loses the count, as for learning.
;   - In its place: (power n), n in a hundred as strong; (rank n), a
;     quicker rank; either or both.
;   - Beside it, the plain one still there: (zone) round the foe aimed at,
;     (line) from the caster through it, or (all) every foe (for healing,
;     the whole party), with (mp n), its own MP, and maybe (power n), n in
;     a hundred of the plain one's, and (anim name), how it plays out, if
;     not as the plain one. A spell only.
;
; Names: longer than 11 letters or so scroll in lists.

; Mastering: a long grind, a few thousand HP of uses.
(spell fire "Fire" (fire 40) (mp 4) (learn 150) (master 4000 (zone) (mp 8) (power 120) (anim fire-star))
  (map light) (runes ".. rt" "rd rw" ".. rx") (grades "Ember" "Blaze" "Wildfire")
  "Burns a foe.")
(spell ice "Ice" (ice 50) (mp 5) (learn 160) (master 4000 (line) (mp 9) (anim ice-star)) (map freeze)
  (runes ".. bx" "bp bw" ".. bt") (grades "Frost" "Hail" "Glacier")
  "Freezes a foe.")
(spell bolt "Bolt" (thunder 60) (mp 6) (learn 180) (master 5000 (all) (mp 14))
  (runes "yx yt" "yo yx" "yp yw") (grades "Spark" "Storm" "Tempest")
  "Lightning strikes a foe.")
(spell rock "Rock" (rock 45) (mp 5) (learn 160) (master 4000 (power 150))
  (runes "yw .." "yx yo" "yt ..") (grades "Pebble" "Crag" "Rockfall")
  "Drops a boulder on a foe.")
; Care: leaf magic. Its id stays heal, for saves.
(spell heal "Care" (heal 30) (mp 4) (learn 120) (master 3000 (all) (mp 10)) (cures)
  (runes "gp gx" "go gt" "gw gw") (grades "Salve" "Mend" "Bloom")
  "Heals someone, and what ails them.")
; The Lotus Wand's.
(spread tend "Tend" (of heal) (all) (power 50) (mp 3)
  (runes "rx gp" "gt yx" "gw bo")
  "Heals everyone a little.")
(spell mirror "Mirror" (mirror 3) (mp 6) (learn 100) (master 1000 (power 200))
  (runes "bo bx" "bd bw" "bw bt")
  "Sends spells back for a while.")
; What runes come to that say nothing (game/README.md): weak, and all the more MP
; the more of them there are.
(spell thud "Thud" (void 8) (mp 8) (anim thud) "A dull thud, for all that MP.")
; From bad scrolls purified: free MP for a turn, and a quicker ally.
(spell sap "Sap" (sap 4) (mp 0) (learn 120) (runes "bw bx" "bd bw" "bo bt")
  "Draws MP out of a foe.")
(spell haste "Haste" (boost haste) (mp 6) (learn 150) (runes "yo yt" "yo yx" "yd yw")
  "Hurries someone for a while.")
; No scroll teaches these yet: only runes say them.
(spell might "Might" (boost power) (mp 6) (runes "rt ro" "rw rd" "rx ..")
  "Someone hits harder for a while.")
(spell guard "Guard" (boost guard) (mp 6) (runes "yw .." "yx .." "yt .." "yo yd")
  "Someone shrugs off hits for a while.")
(spell regen "Regen" (boost regen) (mp 6) (runes "gx .." "gt go" "gw gd")
  "Someone heals bit by bit for a while.")
(spell focus "Focus" (boost focus) (mp 6) (runes "yw .." "yt .." "yx .." "yo yd")
  "Someone strikes truer for a while.")

; The master's, for Rin: quicker than a plain attack, and harder.
; Not to be mastered, quick as it is.
(tech quick-draw "Quick Draw" (hit 150) (mp 3) (learn 120) (rank 2)
  (anim quick-draw) (runes ".. bw" ".. bt" "bw bx" "bd bp")
  "A quick cut, harder than most.")
; A trickster's: hardly a scratch, but its turn can wait.
(tech trip "Trip" (hit 80) (later 50) (mp 2) (learn 140) (master 2000 (rank 2)) (anim trip)
  (runes ".. yt" ".. yx" "yd yw" "yo yx")
  "Trips a foe. Its turn comes later.")
; At more than one foe: harder than a plain attack too, as they cost MP and
; a longer wait.
(tech passing-cut "Passing Cut" (hit 160) (line dash) (mp 3) (learn 180) (rank 4)
  (master 4000 (power 150)) (runes "yw yw" "yt yd" "yx ..") "Cuts through a line of foes.")
(tech stone-skip "Stone Skip" (hit 130) (line stone) (mp 2) (learn 150)
  (master 4000 (power 150))
  (runes "bx bw" ".. yt" ".. bx")
  "Skips a stone down a line of foes.")
(tech pinwheel "Pinwheel" (hit 150) (zone shuriken) (mp 3) (learn 180) (rank 4)
  (master 4000 (power 150)) (runes ".. bw" ".. gt" "gp yx") "A shuriken round a foe and those near.")
(tech falling-petals "Falling Petals" (hit 220) (zone spin) (mp 4) (learn 240) (rank 5)
  (master 4000 (rank 3)) (runes "rw rw" "gt ro" "rx yx" ".. bp") "A spinning cut at a foe and those near.")
; No scroll teaches these yet: only runes say them.
(tech cut "Cut" (hit 130) (mp 2) (anim cut) (runes "yw .." "yt .." "yx ..") (grades "Nick" "Great Cut" "Great Cut")
  "A cut, harder than most.")
(tech daunt "Daunt" (hit 60) (mp 3) (inflicts stun 60) (anim claw) (runes "rt .." "rw rd" "rx ro")
  "A scare. It may lose its turn.")
(tech crack "Crack" (hit 80) (mp 3) (inflicts shock 70) (anim heavy-cut) (runes "yw yd" "yx yo" "yt ..")
  "Cracks a foe's guard.")
(tech nettle "Nettle" (hit 50) (mp 2) (inflicts poison 70) (anim puff) (runes "gx .." "gt go" "gw gp")
  "Stings a foe. It may be poisoned.")
; Doubles: `just doubles` says what they do in the time they take, beside the
; two apart: about as much at two foes, a little more at three or four, less
; at one, as whoever joins in needn't be ready.
(double flame-cut "Flame Cut" (of passing-cut fire) (hit 280) (rank 4) (anim flame-cut)
  "Cuts and burns a line of foes.")
(double frost-skip "Frost Skip" (of stone-skip ice) (hit 250) (anim frost-skip)
  "Skips ice down a line of foes.")
(double storm-wheel "Storm Wheel" (of pinwheel bolt) (hit 290) (rank 4) (anim storm-wheel)
  "Lightning on a foe and those near.")
(double landslide "Landslide" (of stone-skip rock) (hit 250) (anim landslide)
  "Rocks roll down a line of foes.")
(double first-snow "First Snow" (of falling-petals ice) (hit 400) (rank 5) (anim first-snow)
  "Ice on a foe and those near.")
; Healing: the shuriken round the party instead, everyone healed by 130 in a
; hundred of the partner's Care.
(double leaf-wheel "Leaf Wheel" (of pinwheel heal) (heal 130) (rank 4) (anim leaf-wheel) (cures)
  (uncopyable) (runes "gx gt gw" "yw yt yx" "gt gd")
  "Heals everyone, and what ails them.")

(steal steal "Steal" (mp 2) (learn 120) (master 100) (runes "bw bd" "bt bo" "bx bw")
  "Takes something a foe has.")

; Rin's: a scratch, and it's gone.
(charge still-blade "Still Blade" (hit 500) (broken 1) (mp 8) (learn 240)
  (master 4000 (rank 2)) (anim still-blade) (runes "yp .." "yd yw" ".. yt" "yx yx")
  "One great cut, next turn. A scratch breaks it.")

; Two spells, a blow hurried, and what a Mirror's good for.
(double steam "Steam" (of fire ice) (hit 90) (anim steam)
  "Scalds every foe. No armor helps.")
(double one-breath "One Breath" (of still-blade haste) (hit 400) (anim one-breath)
  "One great cut, right now.")
(double second-wind "Second Wind" (of heal mirror) (heal 150) (anim second-wind)
  "The next to fall gets back up.")
(double mirror-bolt "Mirror Bolt" (of mirror bolt) (hit 65) (anim mirror-bolt)
  "Lightning, and again with A in time.")

; Monsters'.
(charge slam "Slam" (hit 250) (broken rock 8) (mp 5)
  (uncopyable) (runes "yw yx yt" "yp yd" "yo yx yp")
  "A great blow, next turn. Rock breaks it, or a hard hit.")
(charge two-fists "Two Fists" (hit 300) (broken fire) (mp 6) (rank 4)
  (uncopyable) (runes "bx bw bt" "bx bw bt" "bp bd")
  "A great blow, next turn. Fire breaks it.")
; A card's, too: the Rock's.
(spell rockfall "Rockfall" (rock 140) (mp 12) (anim rockfall)
  "Rocks on everyone over there.")
; The Mimic's, and Ponta's.
(mime mime "Mime" (of anyone) (mp 0)
  (uncopyable)
  "Does what was done last, again.")
(mime me-too "Me Too" (of allies) (mp 0)
  "Does what your side did last, again.")
(stance coil "Coil" (answer 150) (mp 1) (rank 2)
  (runes "yw yw" "yt yp" "yx ..")
  "Defends, and strikes back once.")
(charge crush "Crush" (hit 350) (broken thunder) (mp 7) (rank 5)
  (uncopyable) (runes "gw gt gx" "gp gd" "go gx gx gp")
  "A great blow, next turn. Lightning breaks it.")
; Kurogane's, and his glaive's; and his alone, once he's hot.
(charge high-blade "High Blade" (hit 220) (broken thunder) (mp 5) (rank 4) (anim high-blade)
  (runes "yp yd" "yx yw" "yo yt" ".. yx")
  "A great blow, next turn. Lightning breaks it.")
(tech both-blades "Both Blades" (hit 90) (zone spin) (mp 3) (anim both-blades)
  (uncopyable) (runes "bw bt bx" "rw rt rx" "rt rd")
  "Cuts a foe and those near.")
; The Tengu's: each he reads out, braced behind it, is what he's made of from
; then on. What it's called lies; what it's written in doesn't.
(stance cold-bath "Cold Bath" (answer 110) (mp 0)
  (uncopyable) (runes "rt rw rx" "rd rt" "ro rx rp")
  "So he says.")
(stance hot-soup "Hot Soup" (answer 110) (mp 0)
  (uncopyable) (runes "bx bw bt" "bd bt" "bo bx bp")
  "So he says.")
(stance clear-sky "Clear Sky" (answer 110) (mp 0)
  (uncopyable) (runes "yt yx yw" "yd yt" "yo yx yp")
  "So he says.")
(stance soft-bed "Soft Bed" (answer 110) (mp 0)
  (uncopyable) (runes "yw yx yt" "yd yt" "yo yx yp")
  "So he says.")
(drain drain "Drain" (hit 50) (mp 1) (runes "gx .." "gt .." "gw gd" ".. go")
  "Bites a foe, and heals the biter.")

(scan scan "Scan" (mp 1) (learn 100) (master 60) (runes "bd bw" "bw bd" "bx ..")
  "Sees into a foe, or into a mind.")

(reveal scan-star "Scan" (of scan) (mp 1)
  "Reveals what's hidden around.")

(card card "Card" (mp 4) (learn 150) (master 12) (runes "gd gw" "go gt" "gt go")
  "Turns a weak foe into its card.")

(redeem card-star "Card" (of card) (mp 1) (rank 2)
  "Redeems a card for two items.")

(call call "Call" (mp 0) (learn 120) (master 40) (runes "go gt" "gt go" "gw gd")
  "Wakes what sleeps in a card, in your place.")
(wake call-star "Call" (of call) (mp 0)
  "Wakes who sleeps in a card there's only one of. It rests till morning.")
; The Cyclops's: Call, as fire has it, by the look of its scroll.
(recall fire-call "Call" (of fire) (mp 8) (anim fire-call)
  (uncopyable) (runes "rt rw rx" "rp ro" "rt rd")
  "Calls its own again, out of the fire.")
(cover cover "Cover" (mp 3) (rank 2)
  "Takes the blows meant for the others.")
(forage forage "Forage" (mp 2) (runes "gd gw" "gw gd" ".. go")
  "Finds something that grows or lies about.")

; Weapons' own, burned into them (items.lisp): there while they're held, and
; cheap, as the weapon does half of it; what's no harder than a plain attack,
; free.
(tech skewer "Skewer" (hit 90) (line dash) (mp 0)
  (runes "bp bw" "yx bt" "bo bx")
  "Runs through a line of foes.")
(spread blaze "Blaze" (of fire) (line) (power 75) (mp 3) (anim fire-star)
  (runes ".. rt" "rt rw" ".. yx")
  "Burns a line of foes.")
(tech eight-arms "Eight Arms" (hit 110) (later 30) (zone spin) (mp 2) (rank 4) (anim eight-arms)
  (runes "bw bd" "gt bd" "bx ..")
  "Cuts a foe and those near. Their turns come later.")
(drain feast "Feast" (hit 100) (mp 2) (anim bite)
  (runes "rd ro" ".. rx" ".. rt" "rw rw")
  "Strikes a foe, and heals the striker.")
(charge last-laugh "Last Laugh" (hit 420) (broken 10) (mp 3) (rank 5) (anim last-laugh)
  (runes "rw ro" "rt rx" "rx rp" ".. rd")
  "One great blow, next turn. A hard hit breaks it.")

(gain fury "Fury" (attack 3) (learn 100) (runes "rt rw" "rw ro" "rx rd") "Hits harder.")
(gain wall "Wall" (defense 6) (learn 100) (runes "yw yo" "yx yd" "yt yw") "Shrugs off hits.")
(gain dash "Dash" (speed 2) (learn 150) (runes "yt yo" "yx yd" "yw yw") "Moves sooner.")
(gain mind "Mind" (max-mp 5) (learn 100) (runes "bo bo" "bx bd" "bw .." "bt ..") "More MP.")
(gain life "Life" (max-hp 15) (learn 100) (runes ".. go" "gx gd" "gt .." "gw gw") "More HP.")
