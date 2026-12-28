; Akane at Kurogane's bellows, her first night there. He beaten, the rest is
; in hall.lisp.
(on interact
  (emote gasp)
  (say "Akane: You PROMISED! You were to sleep late!"
    "Akane: Go. Before he turns round. Please."))

(on cast scan
  (think "Don't look at them. If I look at them I'll want to go."))

(test "found, and not glad of it"
  (join hana)
  (set mine-open)
  (set akane-gone)
  (at Akane)
  (interact)
  (expect (said "PROMISED")))
