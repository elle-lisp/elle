(elle/epoch 22)
; audited: 2026-12-21
;; The :Reflect trait of a generator: its way back from a value to choices, or the name of the part that has none.
;; docs/stdlib/check/reflect.md
;; docs/stdlib/check/overview.md
;;
;; A generator that reflects carries {:Reflect {:reflect back}}. `back` is a
;; function of a value that answers the choices of a case that makes it, or
;; nil. A generator built from a part with no way back carries {:Reflect
;; {:lacks what}}, the name of that part. So a generator knows when it is
;; built whether it reflects, and `reflect` raises for every value or none.

(fn [&named errors source case]
  (defn lack [g]
    "The name of the first part of G that has no way back, or nil when G
     reflects. A function that carries no :Reflect trait is a function of
     draw."
    (let [protocol (get (or (traits g) {}) :Reflect)]
      (if (nil? protocol) "a function of draw" (get protocol :lacks))))

  (defn lacking [forward what]
    "FORWARD, a function of draw, as a generator with no way back, which
     WHAT names."
    (with-traits forward {:Reflect {:lacks what}}))

  (defn part [forward parts back]
    "FORWARD, a function of draw, as a generator built from the generators
     PARTS. Its way back is BACK when each of PARTS reflects, and otherwise
     it lacks what the first of PARTS that does not reflect lacks."
    (let [what (each g in parts
                 (let [missing (lack g)]
                   (when missing (break missing))))]
      (if what
        (lacking forward what)
        (with-traits forward {:Reflect {:reflect back}}))))

  (defn reflect [g v]
    "The choices of a case of G whose value is identical to V, or nil when G
     makes no such value. Raise :argument-error when G is not a function, or holds a
     part with no way back."
    (errors:expect-fn "reflect" "g" g)
    (errors:expect (nil? (lack g)) "reflect" "a generator that reflects"
                   (lack g))
    (((get (traits g) :Reflect) :reflect) v))

  (defn holds [_]
    true)

  (defn reflective [g back]
    "G, a function of draw, as a generator that goes back through BACK, a
     function of a value that answers choices or nil. The way back replays
     those choices through G as a case. It answers the choices the replay
     drew when the replay made a value identical to the one asked for, and
     nil when it made another value, skipped or raised. Raise :argument-error when
     BACK answers neither nil nor an array of choices."
    (errors:expect-fn "reflective" "g" g)
    (errors:expect-fn "reflective" "back" back)
    (part g []
          (fn [v]
            (let [choices (back v)]
              (unless (nil? choices)
                (errors:expect (and (array? choices)
                                    (all? errors:count? choices)) "reflective"
                               "back to return nil or an array of choices"
                               choices)
                (let [c (case:run-case g holds (source:replay choices))]
                  (when (and (not (c :skipped)) (nil? (c :failed-in))
                             (identical? (c :value) v))
                    (c :choices))))))))

  {:lacking lacking :part part :reflect reflect :reflective reflective})
