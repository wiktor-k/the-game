; Findings of the world check (src/world.rs) that are fine, or known: the
; test fails on any other, and on an (allow …) that no longer matches.
; Run `cargo test -p game world -- --nocapture` for the report; each
; finding ends with its key, to copy here as (allow key).
;
; Keys: unreached map, never-runs map npc, missing item-or-flag,
; way-around map flag, repeatable map npc, start-hide map npc (an NPC
; without a name: at-x-y), unreachable-warp map at-x-y, unused item.

; One in a hundred rubs, on purpose.
(allow repeatable village statue)

; To fix: (unless flag) says these, and is checked all the time.
(allow start-hide cave rubble)
(allow start-hide cave cracked wall)
(allow start-hide cave2 locked door)
(allow start-hide forest burrow bush)
(allow start-hide grod-system-domow at-452-262)
(allow start-hide grod-system-domow at-328-236)
(allow start-hide grod-system-domow at-326-265)
(allow start-hide grod-system-domow at-328-300)

; To fix: we need ice on the water to reach that chest

; To come: what Shiohama's riddles give.
(allow unused glass-charm)
(allow unused gull-feather)
(allow unused coral-ring)
(allow unused storm-ring)
(allow unused ember-ring)
(allow unused pearl-ring)
