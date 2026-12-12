; Findings of the world check (src/world.rs) that are fine, or known: the
; test fails on any other, and on an (allow …) that no longer matches.
; Run `cargo test -p game world -- --nocapture` for the report; each
; finding ends with its key, to copy here as (allow key).
;
; Keys: unreached map, never-runs map npc, missing item-or-flag,
; way-around map flag, repeatable map npc.

; One in a hundred rubs, on purpose.
(allow repeatable village statue)

; To fix: the player can walk past the guard into the mine.
(allow way-around village guard-moved)

; To fix: grod-system-domow sets met-MIKSEN.
(allow missing met-MIXEN)
