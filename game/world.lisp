; Findings of the world check (src/world.rs) that are fine, or known: the
; test fails on any other, and on an (allow …) that no longer matches.
; Run `cargo test -p game world -- --nocapture` for the report; each
; finding ends with its key, to copy here as (allow key).
;
; Keys: unreached map, never-runs map npc, missing item-or-flag,
; way-around map flag, repeatable map npc, start-hide map npc (an NPC
; without a name: at-x-y), unreachable-warp map at-x-y, unused item,
; unread flag (set, never asked about), undone errand, unheard song. The
; report ends with the people who always say the same, nothing wrong with
; that.

; Kagemaru's master has it; the story isn't there yet.
(allow undone amulet)

; One in a hundred rubs, on purpose.
(allow repeatable village statue)

; Not in anyone's way: there one way, then another, for a spell.
(allow way-around shio-passage shio-seal-gone)
(allow way-around shiohama tomorrow:shio-iced)

; The shrine's: hidden in the open, and a gate of a dream that ends at it.
(allow way-around shrine shrine-suzu)
(allow way-around shrine-memory here:gate-open)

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
