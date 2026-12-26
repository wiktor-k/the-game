; The forest's own tests: its ways.

(test "the tent, in and out"
  (at tent-door)
  (exit up)
  (expect (on-map tent))
  (exit down)
  (expect (on-map forest)))

(test "a hidden way behind the trees east of the camp"
  (no-monsters)
  (at 27 5)
  (walk-to 33 4))

(test "Ice over the bend of the creek, and a slide to the chest behind it"
  (join hana)
  (no-monsters)
  (learn ice)
  (walk-to 3 4)
  (press left)
  (shot forest-creek)
  (press y)
  (press a)
  (wait 90)
  (press left 60)
  (interact)
  (expect (has bo-staff)))

(test "the log, from the path"
  (join hana)
  (no-monsters)
  (walk-to 2 15)
  (press left)
  (shot forest-log))
