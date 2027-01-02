; A garden square. What's sown is ripe the next day.
;   self:crop  what grows here, if anything
;   self:many  how many of it
;   self:day   the day it was sown, or last left bare
;   self:bush  a bush is in the way
;   self:bens  Ben's own cabbage, from the start
; The square's drawn by these; `weeds` in Tiled is how many days it's bare
; till there are some.

(on event rain
  (when self:crop (set self:day 0)))

(on interact
  (when self:bush (say "{bush}") (take-spell))
  (when self:crop
    (if (= self:day (day))
      (do (say "{soil-growing}") (when (can-cast heal) (take-spell)))
      (do
        (give (self:crop self:many))
        (clear self:crop)
        (set self:day (day))
        (when self:bens (clear self:bens) (trigger bens-cabbage))))
    (end))
  (when (>= (day) (+ self:day prop:weeds))
    (say "{soil-weeds}")
    (set self:day (day))
    (end))
  (unless (has (kind seed)) (say "{soil}") (end))
  (pick-item "{soil-ask}" (kind seed))
  (take (picked))
  (set self:crop (get (picked) grows))
  (set self:many (get (picked) yield 1))
  (set self:day (day))
  (say "{soil-planted}"))

(on cast
  (if self:bush
    (take-spell
      (fire (clear self:bush) (set self:day (day)) (say "{bush-burns}"))
      (rock (clear self:bush) (set self:day (day)) (say "{bush-smashed}"))
      (else))
    (when (and self:crop (= self:day (day)))
      (take-spell (heal (set self:day 0) (say "{soil-ripened}")) (else)))))

(test "a rain song ripens what's sown; and a seed that grows one"
  (map village)
  (at 12 3)
  (press down)
  (give carrot-seeds question-seed)
  (interact)
  (pick carrot-seeds)
  (interact)
  (expect (said "growing"))
  (expect (not (has carrot)))
  (learn-song raining)
  (play raining)
  (interact)
  (expect (= (count carrot) 2))
  (interact)
  (pick question-seed)
  (interact)
  (expect (said "growing"))
  (sleep)
  (interact)
  (expect (= (count gold-turnip) 1)))
