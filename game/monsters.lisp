; Monsters. Place one in a map with an object property `monster` naming it;
; it does its kind's routine there, or a script of its own. Touching one
; starts a battle, as does coming into its sight.
;
; (monster id "Name" "Sprite" (hp n) (mp n) (attack n) (defense n) (speed n) (ap n) (gold n))
; - Sprite: a folder in Actor/Monster in the assets, or for a boss in
;   Actor/Boss, whose Idle.png (square frames side by side) it plays; hit,
;   Hit.png, if there is one, raising its weapon Charge.png, and striking
;   Attack.png, their frames as big.
; - (mp n): the most MP it has, 0 if not said: its skills cost what the
;   party's do, and without the MP for one it goes on in its script; what Sap
;   draws out of it goes, what it Saps itself comes back. Called by its card
;   it has half of that by one just got, two thirds and five sixths a level
;   on, all at the last.
; - (music "track"): optional, a track for its battles instead of the usual.
; - (boss): optional, there's no running from it by a smoke bomb, striking it
;   first on the map, or taking its card with Card.
; - (immune status): optional, no status sticks to it, met or called (stun,
;   burn, slow, shock, sleep, poison), nor does a weapon kill it outright.
; - (about "…"): optional, what Scan says of it, under its HP, element and
;   what it has.
; - (affinity (ice n) …): optional, how at home it is called, as in party.lisp,
;   -50 to 50, whatever its card; (affinity) is in nothing. Without it, 5 for
;   each point of its card's strength in what it casts, as far from the
;   opposite, or else in the element it's immune to or absorbs.
; - (rare id n): optional, n in a hundred that one of these on a map is
;   monster id instead, looking it from the start, at most one each time the
;   map is entered: a gold slime for a slime.
; - (steal item n): optional, any number: what Steal can take from it, n in a
;   hundred each; without any, what it may drop (not what it always does).
; - speed: how often its turn comes, compared with the party's.
; - (luck n): optional, 10 if not; its strikes land its luck in a hundred of
;   the target's, from 25 to 95 times in a hundred.
; - (inflicts poison n): optional, its strikes that hurt poison, n times in
;   a hundred: a little HP each turn till they're healed, or the battle's
;   over; or any other status, stun, burn, slow, shock or sleep.
; - (timed n): optional, its strikes are on time n times in a hundred, a
;   quarter harder with a star, as the party's are with A pressed as they
;   land.
; - (point id): optional, three at most: monster id comes with it into
;   battle, where the map has a point object of its name, or halfway to the
;   party: struck and cast at like any, never taking a turn, not to be
;   beaten to win, gone when it goes. What a blow or an element does is its
;   own script's: (on hurt (hurt it (* (damage) 5))) passes blows on.
;   (point id secret): seen and struck only through Scan★.
; - (anim name): optional, how its plain attack plays out, one of
;   anims.lisp's; claw if not. (anim drain name) and (anim sap name): its
;   bite that drains, as its plain attack if not, and its sap, ice if not.
; - (knows skill …): optional, skills of skills.lisp's it can use when it's
;   called by its card, besides those its script uses: for one that holds
;   back in its fight.
; - (sight n): optional, 1 if not: how many tiles ahead it sees the party,
;   placed without a `reach`. 2 at most: the screen shows some four each
;   way, and the party should see it first.
; - (routine [name] …): optional, what it does on the map, over and over,
;   placed without a script or an ambush, starting a random while in so
;   two don't go in step; one unnamed, the default, and any named ones, for
;   a placed monster's `routine` property to pick: map script steps, among them (doze
;   ticks), asleep, seeing nothing, woken by the leader within a tile unless
;   sneaking; (eat ticks) and (chat ticks), seeing half as far; (dance
;   ticks), hopping and turning about.
; - ap, gold: what beating it gives: AP teaches the scrolls in the party's
;   weapons, gold goes in the purse.
;
; What it does is a script, like an NPC's, with these sections, all optional:
; - (on turn …): its turn. It runs from the top until an action, which is
;   the turn; without one, the monster attacks.
; - (on attacked …): after someone in the party strikes it; an action is
;   its answer, at whoever struck.
; - (on dead …): as it falls. (drop item chance) leaves an item (or card)
;   behind, chance in a hundred: just one, the first that comes up, so list
;   them rarest first; sure ones (100), like a boss's key, all come on top.
;   An overkill gives each two goes.
;   Cards drop only with the Cards. An action is one last thing before it's
;   gone.
; - (on hurt …): at once whenever any blow hurts it, a strike, spell,
;   technique or blast; no actions, they're for the sections above.
; - (on hit …): instead of (on attacked …), after a strike lands on it;
;   (on element fire …), and ice, thunder and rock, after anything of that
;   element hits it: a spell, one at everyone too, a double (Steam is of
;   both), a weapon's strike.
; - (on item id …): when the party gives it that item in battle (a choice
;   whenever the item is used, after the party; for a scroll, instead of
;   its spell), once per item. It takes it; an action is its answer. Two
;   more commands, here and anywhere in a monster's script: (end-battle),
;   the battle's over, nobody won; (trigger name), once it's over every NPC
;   on the map with an (on event name …) runs it.
; - (immune fire) or (absorb fire): optional, nothing or HP from that
;   element (fire, ice, thunder or rock), its plain attacks of the one it
;   absorbs; the opposite one (fire and ice, thunder and rock) does it twice
;   the damage, or three times if it absorbs. A spell that hurts may leave a
;   status for some of their turns, on the party too: rock stuns (one turn lost), fire burns (a
;   tenth of their HP a turn), ice slows (turns half as often), thunder
;   shocks (defense halved).
;
; Actions: (attack), or (attack n), n in a hundred as hard, but on whoever
; defends; (skill id), one of skills.lisp's, as strong as the party's just
; learnt, for its MP, and their next turn as far away as its rank: a spell, a
; technique, a charge, held back till that turn, steal, an item from the bag
; (never a key item, its luck against the target's), given back when it's
; beaten, lost if it flees, drain, a stance, or scan, a stare at someone,
; ringed in red: its next turn is a blow at them, twice as hard. Healing goes
; to a hurt one of its side,
; itself too, Haste to one not hasted, a friend first, a Mirror on itself;
; fire-call brings the fallen others back, Cover stands in for the others when
; they're struck, Forage finds something to eat or have on it, mime does again what was done last; with nobody to help,
; nothing done, or not the MP, the script goes on, and what (say …) said just
; before isn't shown. Those it uses
; here are the ones it knows when its card calls it, with those of (knows …).
; (defend), bracing itself, ringed in blue: twice the defense till its next
; turn; (flee), running away, leaving nothing; (pass), nothing this turn. A last word aims attack
; and skill, a charge too: last (the last to attack it), giver (the last to give it an
; item) or random; (skill heal giver) heals that one of the party.
; (hurt id n), not an action: monster id in the battle loses n HP, where
; (damage) in (on hit …) or (on hurt …) is the blow's damage.
; (become id), turning into that monster, keeping its share of HP, or
; (become id full) all; (summon id), another beside it; (split), another
; of its kind, each with half its HP, or (split full), the new one with
; all; up to 4 monsters in all. (use item): food heals its side, a revive
; brings one back, a scroll hits the party; shown, and never running out.
; (say "text") puts up a battle message, (emote name) a bubble over it till
; its next turn. (set self:name) and (clear
; self:name): its own flags, clear as the battle starts, kept as it turns into
; another. (heal): all the party's HP and MP back, the fallen up. (dispel),
; not an action: its Mirror and its boost gone. (boost power n), not an
; action: whoever gave it something last, or did what it offers, gets that
; dish's boost for n of their turns, 3 if not said.
; (offer "WORD" who target …), not an action: from now on, on who's turn
; (anyone's, left out), the party can do it by Left, WORD by the arrow, in
; place of what they'd do: pointed at target (party, self, or a point), what
; follows runs then, as in an (on item …). Once, till it's offered again.
; Conditions, with if, when, unless, and, or and not: (chance n), n in a
; hundred; (point id), its point's still there; (alone), the others there were have all fallen; (alone n), and
; it's its nth turn like that; (hp-below n), under n in a hundred of its
; HP; self:name; comparisons of numbers and (turn), its turn from 1, e.g.
; (= (turn) 3). See script/README.md.

; Struck, a slime may split in two, each with half its HP. It sticks to a
; foot now and then: a softer hit, but the next turn's a while off.
(monster slime "Slime" "Slime" (hp 30) (mp 6) (attack 8) (defense 4) (speed 6) (ap 6) (gold 3)
  (about "Splits when struck.")
  (anim tackle)
  (routine (wander 2) (wait 40) (wander 2) (one-of (dance 150) (wait 60)) (wander 2) (wait 60))
  (routine lazy (wait 120) (wander 1) (doze 400))
  (routine dancer (dance 300) (wander 2) (wait 30))
  (rare gold-slime 5)
  (on turn (when (chance 15) (say "The slime sticks!") (skill trip)))
  (on hit (when (chance 25) (say "The slime splits!") (split)))
  (steal mind-scroll 15) (steal slime-jelly 30)
  (on dead (drop question-seed 1) (drop ice-scroll 4) (drop slime-card 5) (drop mind-scroll 6) (drop onigiri 30) (drop apple 50)))
; Now and then a slime is golden: tough, quick to run, worth a scroll.
(monster gold-slime "Gold Slime" "GoldSlime" (hp 16) (mp 14) (attack 6) (defense 30) (speed 12) (ap 200) (gold 50)
  (about "Hard as metal, quick to flee.")
  (anim tackle)
  (on turn
    (when (chance 35) (flee))
    (when (chance 15) (emote alarm) (say "The slime swells up!") (skill crush))
    (when (chance 15) (say "The slime sticks!") (skill trip)))
  (on dead (drop gold-slime-card 20) (drop question-seed 30) (drop golden-egg 40)))
(monster bat "Bat" "BlueBat" (hp 22) (mp 8) (attack 9) (defense 2) (speed 15) (ap 8) (gold 4)
  (about "Drinks blood to heal.")
  (anim swoop) (anim drain bite)
  (routine (wander 3) (wait 20) (wander 3) (wait 20) (wander 3) (doze 360))
  (routine restless (wander 3) (wait 10) (wander 3) (wait 10) (wander 3) (doze 60))
  (routine sleepy (doze 900) (wander 1) (wait 60))
  (immune rock)
  (on turn
    (if (chance 40) (skill drain) (attack)))
  (steal dash-scroll 15) (steal yakitori 60)
  (on dead (drop question-seed 1) (drop thunder-scroll 4) (drop bat-card 5) (drop dash-scroll 6) (drop onigiri 25) (drop apple 50)))
(monster snake "Snake" "Snake" (hp 45) (mp 12) (attack 13) (defense 5) (speed 11) (ap 16) (gold 8)
  (inflicts poison 25)
  (about "Coiled, it waits for a blow to answer.")
  (anim bite)
  (routine (wander 4) (wait 30) (wander 4) (wait 60) (one-of (doze 240) (eat 180) (wait 60)))
  (on turn
    (when (chance 35) (emote dots) (say "The snake coils up and waits.") (skill coil))
    (attack))
  (steal life-scroll 15) (steal noodles 55)
  (on dead (drop question-seed 1) (drop snake-card 4) (drop ice-scroll 5) (drop life-scroll 6) (drop yakitori 20) (drop apple 50)))
(monster skull "Skull" "Skull" (hp 60) (mp 15) (attack 15) (defense 8) (speed 8) (ap 24) (gold 12)
  (about "Old bones that throw rocks.")
  (anim hurl)
  (sight 2)
  (routine (wander 3) (wait 50) (wander 3) (wait 50))
  (immune ice)
  (on turn (when (chance 10) (skill rock)) (attack))
  (steal wall-scroll 20) (steal sushi 45)
  (on dead
    (drop question-seed 1) (drop skull-card 3) (drop sushi 5) (drop wall-scroll 8) (drop spring-water 10) (drop rock-scroll 15)
    (drop cookie 25)
    (drop apple 50)
    (when (chance 30) (say "One last bite!") (attack))))
(monster slime2 "Slime2" "Slime2" (hp 50) (mp 6) (attack 12) (defense 4) (speed 3) (ap 20) (gold 10)
  (about "Like rubber: blows bounce, spells don't.")
  (anim tackle)
  (on hit (when (chance 40) (say "The blow bounces right back!") (attack 50)))
  (steal life-scroll 20) (steal slime-jelly 45)
  (on dead (drop question-seed 1) (drop life-scroll 8) (drop yakitori 25) (drop apple 50)))
(monster flam "Flam" "Flam" (hp 70) (mp 24) (attack 14) (defense 5) (speed 9) (ap 30) (gold 15)
  (about "A living flame. Fire feeds it.")
  (anim burn)
  (routine (wander 3) (wait 30) (chat 300) (wander 3) (wait 40))
  (absorb fire)
  (on turn (when (chance 15) (skill fire)) (attack))
  (steal fury-scroll 20) (steal fire-scroll 50)
  (on dead (drop question-seed 1) (drop flam-card 3) (drop fire-scroll 6) (drop fury-scroll 8) (drop noodles 20) (drop apple 50)))
; Hinoki Forest.
; Mushrooms are slow and tough and mend each other. Lightning makes them
; grow, they say.
(monster mushroom "Mushroom" "Mushroom" (hp 40) (mp 16) (attack 9) (defense 7) (speed 3) (ap 10) (gold 5)
  (about "Its spores heal it.")
  (anim puff)
  (routine (doze 480) (wander 1) (wait 60))
  (absorb thunder)
  (on turn (when (chance 50) (say "Spores!") (skill heal)) (attack))
  (on element thunder (split))
  (steal heal-scroll 20) (steal ginseng 40)
  (on dead
    (drop question-seed 1) (drop heal-scroll 4) (drop mushroom-card 5) (drop life-scroll 6) (drop ginseng 8) (drop spring-water 12)
    (drop apple 40)))
(monster spider "Spider" "SpiderRed" (hp 26) (mp 8) (attack 11) (defense 3) (speed 14) (ap 9) (gold 4)
  (about "Its bite drains.")
  (anim drain bite)
  (sight 2)
  (routine (wait 150) (wander 2) (wander 2) (wander 2))
  (on turn (if (chance 35) (do (say "Bite!") (skill drain)) (attack)))
  (steal fury-scroll 15) (steal spring-water 45)
  (on dead
    (drop question-seed 1) (drop spider-card 5) (drop fury-scroll 6) (drop spring-water 10) (drop yakitori 15) (drop apple 40)))
; Racoons carry more gold than they should, and sometimes run off with it.
; Now and then one finds something, and has it on it till it's beaten.
; Fed an apple or a cookie, a racoon shares: it heals whoever fed it.
(monster racoon "Racoon" "Racoon" (hp 34) (mp 12) (attack 10) (defense 5) (speed 10) (ap 10) (gold 12)
  (about "Fond of apples and cookies.")
  (routine (wander 3) (wait 30) (eat 240) (wander 3) (wait 40))
  (rare gold-racoon 5)
  (on item apple (say "The racoon nibbles it and shares a bite!") (skill heal giver))
  (on item cookie (say "The racoon nibbles it and shares a bite!") (skill heal giver))
  (on turn (when (chance 8) (flee)) (when (chance 12) (skill steal)) (when (chance 6) (skill forage)))
  (steal dash-scroll 15) (steal trip-scroll 35) (steal honey 50)
  (on dead (drop question-seed 1) (drop racoon-card 5) (drop dash-scroll 6) (drop cookie 15) (drop apple 40)))
(monster gold-racoon "Gold Racoon" "GoldRacoon" (hp 20) (mp 16) (attack 8) (defense 30) (speed 14) (ap 150) (gold 120)
  (about "Shy and shiny, gone in a blink.")
  (on item apple (say "The racoon nibbles it and shares a bite!") (skill heal giver))
  (on item cookie (say "The racoon nibbles it and shares a bite!") (skill heal giver))
  (on item fish (say "It washes the fish. Twice.") (end-battle))
  (on turn
    (when (= (turn) 1) (offer "LOOK" hana self (say "Hana: Does it wash everything it eats?")))
    (when (chance 35) (flee))
    (when (chance 12) (skill steal)))
  (on dead (drop gold-racoon-card 20) (drop petal-scroll 30) (drop question-seed 40)))
; The bear: back every day. Beaten, it leaves meat; given honey, it stops
; fighting and, on the map, plays cards for its own (its NPC's card-game).
; Hurt, it may find itself something to eat. Now and then it rears up, and slams down the
; turn after, unless a rock or a hard blow topples it.
(monster bear "Bear" "Bear" (hp 260) (mp 20) (attack 22) (defense 9) (speed 7) (ap 150) (gold 80)
  (about "Wants honey above all.")
  (anim maul)
  (knows two-fists)
  (on item honey (end-battle) (trigger card-game))
  (on turn
    (when (= (turn) 4) (offer "LOOK" hana self (say "Hana: It keeps sniffing at your bag.")))
    (when (and (hp-below 40) (chance 30)) (skill forage))
    (when (chance 35) (emote alarm) (say "The bear rears up!") (skill slam))
    (attack))
  (steal wall-scroll 35) (steal honey 60)
  (on dead (drop raw-meat 100) (drop wall-scroll 20)))
; Shiohama's: the sea cave and the smugglers' way.
; An octopus inks the party's minds dark; rock slides off it, so thunder
; hurts it twice.
(monster octopus "Octopus" "GreenOctopus" (hp 110) (mp 18) (attack 21) (defense 7) (speed 10) (ap 65) (gold 35)
  (about "Eight arms, and ink that clouds the mind.")
  (knows forage)
  (anim arms) (anim sap ink)
  (routine (wander 2) (wait 60) (one-of (dance 160) (doze 200) (wait 80)) (wander 2))
  (immune rock)
  (on turn
    ; With a Mollusc beside it, that heals.
    (when (chance 30) (skill leaf-wheel))
    (when (chance 25) (say "Ink!") (skill sap))
    (when (chance 25) (skill pinwheel))
    (attack))
  (steal sap-scroll 15) (steal takoyaki 50)
  (on dead
    (drop question-seed 1) (drop sap-scroll 4) (drop octopus-card 5) (drop thunder-scroll 6) (drop mind-scroll 7) (drop spring-water 10) (drop octopus 20)
    (drop shrimp 50)))
; A mollusc shuts itself up, now and then, and mends; its shell shines. Fire
; opens it, and it stays open: no more shutting itself up, nor shining. Its
; HP outlast one Fire, twice as strong on it, or there'd be nothing to open.
(monster mollusc "Mollusc" "Mollusc" (hp 120) (mp 24) (attack 19) (defense 15) (speed 4) (ap 32) (gold 18)
  (about "A shell first, a mollusc second. Fire opens it.")
  (anim slam)
  (routine (doze 420) (wander 1) (wait 80))
  (immune ice)
  (on turn
    (when (and (hp-below 60) (chance 40)) (skill heal))
    (unless self:open
      (when (and (hp-below 60) (chance 30)) (say "It shuts itself up!") (defend))
      (when (chance 10) (skill mirror)))
    (attack))
  (on element fire (unless self:open (set self:open) (say "It springs open!")))
  (steal wall-scroll 20) (steal sashimi 45)
  (on dead (drop question-seed 1) (drop mollusc-card 5) (drop ice-scroll 5) (drop wall-scroll 8) (drop calamari 15) (drop kelp 50)))
(monster lizard "Lizard" "Lizard" (hp 75) (mp 12) (attack 24) (defense 6) (speed 17) (ap 48) (gold 24)
  (about "Darts at whoever struck last. Hates cold.")
  (anim dart)
  (sight 2)
  (routine (wander 4) (wait 15) (wander 4) (wait 15) (one-of (doze 180) (wait 40)))
  (on turn
    (when (chance 20) (say "It darts right through!") (skill passing-cut last))
    (attack last))
  (steal dash-scroll 20) (steal meat-stew 50)
  (on dead (drop question-seed 1) (drop lizard-card 5) (drop fire-scroll 6) (drop dash-scroll 8) (drop yakitori 25) (drop apple 40)))
; The Pilgrims' Way's, in the snow.
; Frost is a cold flame: ice feeds it, fire hurts it three times over; its
; touch slows.
(monster frost "Frost" "Flam2" (hp 90) (mp 20) (attack 20) (defense 7) (speed 11) (ap 48) (gold 24)
  (about "A flame that burns cold. Warm it.")
  (anim chill)
  (routine (wander 3) (wait 30) (chat 240) (wander 3) (wait 40))
  (absorb ice) (inflicts slow 20)
  (on turn (when (chance 25) (skill ice)) (attack))
  (steal mind-scroll 20) (steal ice-scroll 50)
  (on dead (drop question-seed 1) (drop frost-card 3) (drop ice-scroll 6) (drop mind-scroll 6) (drop spring-water 12) (drop noodles 25) (drop apple 40)))
; A yeti is slow, and hits like a hill; it dozes a lot. It starts by
; lifting both fists, for the turn after; fire makes it think again, but
; singed, it goes for whoever attacked it last.
(monster yeti "Yeti" "Grey Trex" (hp 240) (mp 18) (attack 30) (defense 9) (speed 7) (ap 180) (gold 90)
  (about "Slow, strong, and mostly asleep.")
  (anim smash)
  (routine (doze 420) (wander 1) (wait 90))
  (on item hot-pot (say "It sniffs the pot and forgets about you.") (end-battle))
  (on turn
    (when (= (turn) 4) (offer "LOOK" hana self (say "Hana: Look, it's shivering.")))
    (when self:singed (clear self:singed) (attack 150 last))
    (when (= (% (turn) 3) 1) (emote alarm) (say "It lifts both fists!") (skill two-fists))
    (attack))
  (on element fire (set self:singed) (emote angry))
  (steal coral-ring 15) (steal honey 50)
  (on dead (drop question-seed 1) (drop yeti-card 5) (drop wall-scroll 8) (drop fury-scroll 8) (drop honey 10) (drop raw-meat 20) (drop apple 40)))
; Weak ones, for their cards. In Shiohama's first warehouse, after the rice:
; mice go for anyone.
(monster mouse "Mouse" "Mouse" (hp 16) (mp 6) (attack 7) (defense 2) (speed 18) (ap 4) (gold 2)
  (about "Small, and quick to run.")
  (knows forage)
  (anim tackle)
  (sight 2)
  (routine (wander 3) (wait 10) (wander 3) (wait 10) (wander 3) (eat 60))
  (on turn (when (chance 15) (skill steal)))
  (steal old-cheese 30)
  (on dead (drop question-seed 1) (drop mouse-card 5) (drop cookie 15) (drop apple 30)))
; In the strong room, shut for years.
(monster larva "Larva" "Larva" (hp 40) (mp 6) (attack 5) (defense 8) (speed 5) (ap 4) (gold 2)
  (about "It wriggles.")
  (anim tackle)
  (routine (doze 300) (wander 1) (wait 60) (eat 120))
  (on turn (when (chance 20) (emote dots) (say "The larva curls up.") (skill coil)))
  (on dead (drop question-seed 1) (drop larva-card 5) (drop worms 50)))
; In the forest, two together.
(monster owl "Owl" "Owl" (hp 36) (mp 18) (attack 12) (defense 4) (speed 14) (ap 12) (gold 8)
  (about "Wise, they say.")
  (anim swoop)
  (sight 2)
  (routine (wait 150) (wander 3) (wait 60) (wander 3))
  (on turn (when (chance 25) (skill haste)))
  (steal mind-scroll 20) (steal sushi 35)
  (on dead (drop question-seed 1) (drop owl-card 5) (drop mind-scroll 8) (drop egg 20)))
; An eye stares at someone, and the turn after strikes them hard.
(monster eye "Eye" "Eye" (hp 40) (mp 30) (attack 16) (defense 4) (speed 12) (ap 34) (gold 20)
  (about "Frail, but what it sees, it strikes.")
  (sight 2)
  (routine (face left) (wait 90) (face right) (wait 90) (face down) (wait 60))
  (immune thunder)
  (on turn
    (when (chance 20) (skill scan))
    (when (chance 10) (skill sap))
    (when (chance 60) (skill bolt))
    (attack))
  (steal thunder-scroll 25) (steal eye-broth 55)
  (on dead (drop question-seed 1) (drop eye-card 5) (drop thunder-scroll 8) (drop mind-scroll 8) (drop spring-water 20)))
; A chest till somebody opens it (`chest` and `monster` on one object). It
; swallows things out of the bag; beaten, it gives them back, and opens.
(monster mimic "Mimic" "Mimic" (hp 260) (mp 12) (attack 42) (defense 10) (speed 12) (ap 120) (gold 150)
  (about "All teeth. What it eats, it keeps.")
  (affinity)
  (anim bite)
  (on turn
    (when (chance 25) (say "Gulp!") (skill steal))
    (when (chance 30) (skill mime))
    (attack))
  (steal glass-charm 20) (steal ginseng 50)
  (on dead (drop mimic-card 100) (drop question-seed 5) (drop spring-water 40)))

; Sparring in the dojo; looks like the master. His blows are on time more
; often than not: seen here first, the star and the ding of it.
(monster master "Master" "Monk" (hp 150) (mp 32) (attack 14) (defense 8) (speed 12) (ap 40) (gold 0)
  (about "The dojo master, testing, not hating.")
  (timed 70)
  (anim palm)
  (knows still-blade falling-petals quick-draw))
; Never fought: he sleeps in the Guard's card (cards.lisp).
(monster guard "Guard" "Knight" (hp 240) (mp 12) (attack 16) (defense 16) (speed 7) (ap 0) (gold 0)
  (about "None shall pass.")
  (knows cover))
; Below the Hayate's deck, to try things out on, `(fight … practice)`: it hits
; back, hardly, for what runes do when struck. It's beaten when you've had
; enough.
(monster straw-man "Straw Man" "StrawMan" (hp 9999) (attack 1) (defense 10) (speed 8) (ap 0) (gold 0)
  (about "Made of straw, and patience.")
  (on turn (offer "STOP" self (end-battle)) (attack)))
; In Ponta's card; and himself, stolen from (ponta.lisp).
(monster ponta "Ponta" "MaskRacoon" (hp 160) (mp 12) (attack 15) (defense 7) (speed 12) (ap 0) (gold 0)
  (about "Does as you do, a moment later.")
  (affinity)
  (knows me-too)
  (on turn (skill mime)))
; Its Flams stand by it: hitting it while they do gets fire back. Once
; they've fallen it counts down, and calls them again, out of its brazier:
; what Call does by leaves, long before Hana has that. Ice puts the brazier
; out, and nobody comes; fire lights it again.
(monster cyclops "Cyclops" "DemonCyclop" (hp 360) (mp 32) (attack 24) (defense 8) (speed 6) (ap 300) (gold 400)
  (about "Its Flams guard it. It calls them back, out of the fire.")
  (anim smash)
  (music "34  - Fight") (boss) (immune fire) (immune status) (point brazier)
  (on turn
    (when (alone 1) (say "Four..."))
    (when (alone 2) (say "Three..."))
    (when (alone 3) (say "Two..."))
    (when (alone 4) (say "One..."))
    (when (alone 5)
      (when (point brazier) (skill fire-call))
      (emote question)
      (pass))
    (attack))
  (on attacked
    (unless (alone) (say "Counter: Fire!") (skill fire)))
  (on dead (drop cyclops-eye 100) (drop fury-scroll 100) (drop question-seed 2)))
(monster brazier "Brazier" "Brazier" (hp 99) (attack 0) (defense 99) (speed 1) (ap 0) (gold 0)
  (about "Burns hot. Things live in it.")
  (immune fire) (immune status)
  (on element ice (become cold-brazier)))
(monster cold-brazier "Brazier" "BrazierCold" (hp 99) (attack 0) (defense 99) (speed 1) (ap 0) (gold 0)
  (about "Ash, and stone cold.")
  (immune ice) (immune status)
  (on element fire (become brazier)))
; Kagemaru's weak point, seen only through Scan★: a blow to it hurts him
; five times as much.
(monster kagemaru-heart "Weak Point" "HeartRed" (hp 999) (attack 0) (defense 0) (speed 1) (ap 0) (gold 0)
  (about "His weak point: a blow here hurts him five times over.")
  (on hurt (hurt kagemaru (* (damage) 5))))

; The rogue ninja hunting Hana, met on the bridge (ambush.lisp): stronger
; than the Cyclops, but softer, so the party's blows tell. A Mirror for
; three of his turns, then two without, for spells; the techniques the
; scrolls teach; Sap now and then. He can be talked to, by each of them once,
; from the start: Rin talks herself up, and hits harder from then on; Hana
; gets through to him, and the Mirror's down; he hesitates at the Hero's
; hand. Long rather than hard, so there's some wind left for what he does after. Beaten, he's still on his feet: the
; bridge's scene goes on with him.
(monster kagemaru "Kagemaru" "NinjaDark" (hp 500) (mp 60) (attack 19) (defense 4) (speed 10) (ap 500) (gold 500)
  (about "Quick hands; spells bounce off his mirror.")
  (timed 50)
  (anim two-cuts) (anim sap wisp)
  (music "17 - Fight") (boss) (immune status) (point kagemaru-heart secret)
  (steal thorn-blade 15) (steal brawl-band 25) (steal mirror-scroll 40) (steal onigiri 60)
  (on turn
    (when (= (turn) 1)
      (offer "TALK" rin self
        (say "Rin: That's it? Trees hit harder.")
        (boost power 99))
      (offer "TALK" hana self
        (set self:shaken)
        (dispel)
        (say "Hana: You needn't do this, you know."))
      (offer "TALK" hiro self
        (set self:torn)
        (say "He holds out a hand.")))
    (when self:torn (clear self:torn) (emote dots) (pass))
    (when (= (% (turn) 5) 1)
      (unless self:shaken (skill mirror))
      (clear self:shaken))
    (when (chance 15) (say "I'll borrow that.") (skill sap))
    (one-of
      (skill quick-draw)
      (skill passing-cut)
      (skill stone-skip)
      (skill pinwheel)
      (skill falling-petals)
      (attack)
      (attack)))
  (on dead
    (drop smoke-bomb 100)
    (drop leak-scroll 100)
    (say "...Enough.")
    (retreat)))
(monster slime3 "Slime King" "SlimeKing" (hp 560) (mp 35) (attack 25) (defense 11) (speed 9) (ap 600) (gold 800)
  (about "A slime grown huge.")
  (anim squash)
  (music "34  - Fight") (boss) (absorb ice) (immune status)
  (on turn
    (when (= (% (turn) 4) 3) (emote alarm) (say "The slime swells up!") (skill crush))
    (attack))
  (on dead (drop small-key 100) (drop mind-scroll 100) (drop spring-water 100) (drop question-seed 2)
    (trigger king-falls)))

; The deepest mine's, on Kurogane: iron, cold or hot. Cold, blows hardly
; scratch him, and he holds a blade up high for whoever struck him last;
; lightning strikes it down. Every few turns he heats up, or at once by Fire:
; soft then, and quick, both blades around him and burning. Ice cools him
; down again, or he does by himself, till a third of his HP is left. Under
; half of it, Hana can call Akane from her bellows, once.
(monster kurogane "Kurogane" "KuroganeCold" (hp 1500) (mp 30) (attack 44) (defense 34) (speed 7) (ap 700) (gold 900)
  (about "Black iron, all through. Cold, nothing dents him.")
  (anim cleave)
  (music "34  - Fight") (boss) (immune ice) (immune status)
  (on turn
    (when (= (turn) 2)
      (unless self:told
        (offer "LOOK" rin self
          (set self:told)
          (say "Rin: I'd hate to hold that in a storm.")))
      (skill high-blade last))
    (when (> (turn) 4) (become kurogane-hot))
    (attack))
  (on element fire (become kurogane-hot))
  (on dead (drop iron-glaive 100) (drop question-seed 2) (trigger kurogane-fell)))
(monster kurogane-hot "Kurogane" "KuroganeHot" (hp 1500) (mp 30) (attack 41) (defense 6) (speed 13) (ap 700) (gold 900)
  (about "Red hot, and soft with it. Quick, too.")
  (anim cleave)
  (music "34  - Fight") (boss) (immune fire) (immune status) (inflicts burn 20)
  (on turn
    (when (and (hp-below 50) (not self:helped))
      (set self:helped)
      (offer "HELP" hana party (say "Hana: Akane! ...Please.") (heal)))
    (unless (hp-below 34) (when (> (turn) 5) (become kurogane)))
    (when (= (% (turn) 3) 1) (skill both-blades))
    (attack last))
  (on element ice (become kurogane))
  (on dead (drop iron-glaive 100) (drop question-seed 2) (trigger kurogane-fell)))
; Never fought: how he is in his card, not yet quite awake.
(monster kurogane-woken "Kurogane" "KuroganeCold" (hp 240) (mp 30) (attack 18) (defense 20) (speed 5) (ap 0) (gold 0)
  (about "Black iron, all through. On your side, today.")
  (anim cleave)
  (boss) (immune ice) (immune status)
  (knows high-blade both-blades))

; The Tengu, on the mountain's summit, out of a hermit's hat: whatever scroll he
; reads is what he's made of, till he puffs into the next. Hard for blows, soft
; for what's the opposite, and READ tells which; what it's called doesn't.
(monster tengu "Tengu" "TenguRed" (hp 1300) (mp 60) (attack 38) (defense 30) (speed 14) (ap 900) (gold 1200)
  (about "Proud of his nose, and of his scrolls. Reads aloud.")
  (anim swoop)
  (music "17 - Fight") (boss) (immune fire) (immune status)
  (on turn
    (when (= (turn) 1) (skill cold-bath))
    (when (> (turn) 4) (one-of (become tengu-ice) (become tengu-thunder) (become tengu-rock)))
    (when (and (> (turn) 2) (hp-below 40)) (one-of (become tengu-ice) (become tengu-thunder) (become tengu-rock)))
    (if (= (turn) 3) (skill falling-petals) (attack)))
  (on dead (drop tengu-card 100) (drop question-seed 2)))
(monster tengu-ice "Tengu" "TenguRed" (hp 1300) (mp 60) (attack 38) (defense 30) (speed 14) (ap 900) (gold 1200)
  (about "Proud of his nose, and of his scrolls. Reads aloud.")
  (anim swoop)
  (music "17 - Fight") (boss) (immune ice) (immune status)
  (on turn
    (when (= (turn) 1) (skill hot-soup))
    (when (> (turn) 4) (one-of (become tengu) (become tengu-thunder) (become tengu-rock)))
    (when (and (> (turn) 2) (hp-below 40)) (one-of (become tengu) (become tengu-thunder) (become tengu-rock)))
    (if (= (turn) 3) (skill falling-petals) (attack)))
  (on dead (drop tengu-card 100) (drop question-seed 2)))
(monster tengu-thunder "Tengu" "TenguRed" (hp 1300) (mp 60) (attack 38) (defense 30) (speed 14) (ap 900) (gold 1200)
  (about "Proud of his nose, and of his scrolls. Reads aloud.")
  (anim swoop)
  (music "17 - Fight") (boss) (immune thunder) (immune status)
  (on turn
    (when (= (turn) 1) (skill clear-sky))
    (when (> (turn) 4) (one-of (become tengu) (become tengu-ice) (become tengu-rock)))
    (when (and (> (turn) 2) (hp-below 40)) (one-of (become tengu) (become tengu-ice) (become tengu-rock)))
    (if (= (turn) 3) (skill falling-petals) (attack)))
  (on dead (drop tengu-card 100) (drop question-seed 2)))
(monster tengu-rock "Tengu" "TenguRed" (hp 1300) (mp 60) (attack 38) (defense 30) (speed 14) (ap 900) (gold 1200)
  (about "Proud of his nose, and of his scrolls. Reads aloud.")
  (anim swoop)
  (music "17 - Fight") (boss) (immune rock) (immune status)
  (on turn
    (when (= (turn) 1) (skill soft-bed))
    (when (> (turn) 4) (one-of (become tengu) (become tengu-ice) (become tengu-thunder)))
    (when (and (> (turn) 2) (hp-below 40)) (one-of (become tengu) (become tengu-ice) (become tengu-thunder)))
    (if (= (turn) 3) (skill falling-petals) (attack)))
  (on dead (drop tengu-card 100) (drop question-seed 2)))

; Never fought: how he is in his card, with a scroll he likes.
(monster tengu-read "Tengu" "TenguRed" (hp 220) (mp 40) (attack 19) (defense 12) (speed 14) (ap 0) (gold 0)
  (about "Proud of his nose. On your side, today.")
  (anim swoop)
  (boss) (immune status)
  (knows falling-petals pinwheel haste))

(monster YellowsBat "Yellow Bat" "YellowsBat" (hp 50) (mp 8) (attack 12) (defense 6) (speed 10) (ap 30) (gold 10)
  (about "Saps MP.")
  (anim swoop) (anim sap wisp)
  (routine (wander 3) (wait 25) (wander 3) (wait 25) (doze 240))
  (immune rock)
  (on turn (if (chance 30) (skill sap) (attack)))
  (steal dash-scroll 20) (steal noodles 55)
  (on dead (drop question-seed 1) (drop bat-card 5) (drop thunder-scroll 6) (drop dash-scroll 8) (drop onigiri 25) (drop apple 50)))
; they've fallen it counts down, and brings them back on its third turn.
(monster cyclops2 "Cyclops brother" "DemonCyclop2" (hp 900) (mp 64) (attack 39) (defense 15) (speed 6) (ap 600) (gold 800)
  (about "Its Flams guard it, and it calls them back.")
  (music "34  - Fight") (boss) (immune ice)
  (on turn
    (when (alone 1) (say "Four..."))
    (when (alone 2) (say "Three..."))
    (when (alone 3) (say "Two..."))
    (when (alone 4) (say "One..."))
    (when (alone 5) (say "Rise, my Cyclops!") (skill fire-call))
    (attack))
  (on attacked
    (unless (alone) (say "Counter: Ice!") (skill fire)))
  (on dead (drop cyclops-eye 100) (drop mind-scroll 100) (drop question-seed 4)))
(monster minicyclops "Mini Cyclops" "Cyclope2" (hp 140) (mp 32) (attack 28) (defense 6) (speed 9) (ap 70) (gold 30)
  (about "A mini cyclops brother. Fire feeds it.")
  (absorb fire)
  (on turn (when (chance 15) (skill fire)) (attack))
  (on dead (drop question-seed 1) (drop flam-card 3) (drop fire-scroll 6) (drop fury-scroll 8) (drop noodles 20) (drop apple 50)))
