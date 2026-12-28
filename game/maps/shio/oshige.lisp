; Oshige on the plaza, who knows everything first.
(on interact
  (face player)
  ; What's going round, once a visit.
  (when (and shio-lamp-lit (not here:oshige-news))
    (set here:oshige-news)
    (say "So it was you who lit Misaki! Tomoe told Ume, Ume told me, and I've told Shio.")
    (end))
  (one-of
    (say "Goro and Juro haven't spoken in nine years. Same house! Same soup!")
    (say "Nori's fish walk off at night. The cats, I say. Tama says a ghost. Well, she would.")
    (say "Kenji counts the stairs every morning. Nobody's stolen one yet.")
    (say "Nori sings as he guts his fish. Ding, dang, dong. Always the same bit.")
    (say "They say old Isao still talks numbers in his sleep. The bird answers.")))

(on cast scan
  (think "Nobody ever asks what I do all day."))

(test "Misaki's lamp lit, she knows by whom, once a visit"
  (interact)
  (expect (not (said "Misaki")))
  (set shio-lamp-lit)
  (interact)
  (expect (said "it was you"))
  (interact)
  (expect (not (said "it was you"))))
