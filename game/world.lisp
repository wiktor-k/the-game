; Findings of the world check (src/world.rs) that are fine, or known: the
; test fails on any other, and on an (allow …) that no longer matches.
; Run `cargo test -p game world -- --nocapture` for the report; each
; finding ends with its key, to copy here as (allow key).
;
; Keys: unreached map, never-runs map npc, missing item-or-flag,
; way-around map flag, repeatable map npc (an NPC without a name:
; at-x-y), unreachable-warp map at-x-y, unobtainable item (nothing that's
; reached gives it), unset flag (asked
; about, never set: the build fails on it too, till it's allowed), unread
; flag (set, never asked about: the build fails only for release), untold map npc (a code no (hint code …) tells),
; idle-hint map npc (told, but no lock's), undone errand, unheard
; song, absent character map npc (they speak, and may not be along),
; stuck map npc (walks into a wall), cheap map item (shops pay more
; for it). The report ends with the people who always say the same,
; nothing wrong with that.

; Kagemaru's master has it; the story isn't there yet.
(allow undone amulet)

; One in a hundred rubs, on purpose.
(allow repeatable village statue)

; Not in anyone's way: there one way, then another, for a spell.
(allow way-around shio-passage shio-seal-gone)
(allow way-around shiohama tomorrow:shio-iced)

; The mountain's: small stones that come down here and there.
(allow way-around kuro-road tengu-beaten)

; The auction's: a cushion's for sitting down on.
(allow way-around shio-auction here:sat)

; The shrine's: hidden in the open, and a gate of a dream that ends at it.
(allow way-around shrine shrine-suzu)
(allow way-around shrine-memory here:gate-open)

; To fix: we need ice on the water to reach that chest

; To fix: these two slimes walk three tiles right, into a wall.
(allow stuck grod at-151-119)
(allow stuck grod at-51-136)

; The cave in the clearing hidden on the overworld is for trying things out:
; nobody tells its code, so what's in there counts for nothing here either.
(allow untold clearing-cave clearing-cards)
(allow untold clearing-cave clearing-shop)
(allow untold clearing-cave clearing-tools)
(allow untold village at-456-365)
(allow unobtainable frog-medal)
; Only on clearing-cave so far, to try.
(allow unobtainable rune-ro-rx-rp)
(allow unobtainable rune-ro-rd)
(allow unobtainable rune-bt-bw-bx)
(allow unobtainable rune-bo-bd)
(allow unobtainable rune-bd-bp)
(allow unobtainable rune-gt-gx-gw)
(allow unobtainable rune-go-gp)
(allow unobtainable rune-yx-yt-yw)
(allow unobtainable rune-yo-yd)
(allow unobtainable rune-yt-yd)
(allow unobtainable rune-rt-rw-bx)
(allow unobtainable rune-gt-gx-yw)
(allow unobtainable rune-ro-gd)
(allow unobtainable rune-bp-yt)
(allow unobtainable rune-rd-yx)
(allow unobtainable rune-bo-gp)
(allow unobtainable rune-rprt-_rw-_rx)
(allow unobtainable rune-bxbd-bw)
(allow unobtainable rune-gpgo-_gx)
; Never in the bag: what a slot has where runes are laid.
(allow unobtainable own-scroll)
(allow repeatable clearing-cave clearing-shop)
(allow cheap clearing-cave katana)
(allow cheap clearing-cave big-sword)
(allow cheap clearing-cave sword)
(allow cheap clearing-cave harpoon)
(allow cheap clearing-cave bo-staff)
(allow missing the code up up down down x)

; To fix: the snake gives its key again each time it's asked.
(allow repeatable overworld snake)
