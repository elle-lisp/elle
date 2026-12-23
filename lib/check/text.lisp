(elle/epoch 22)
; audited: 2026-12-21
;; The generators of text: strings and grapheme clusters drawn by cluster.lisp, code points by break class, and keywords.
;; docs/stdlib/check/text.md
;; docs/stdlib/check/reflect.md
;; docs/stdlib/check/arguments.md
;;
;; Each generator goes back from its value to the draws that make it, and
;; reflect.lisp replays them, so a wrong way back answers nil.

(fn [&named errors cluster reflect]
  (defn parsed [v]
    "[count choices] of the clusters of V, as cluster:parse answers them,
     when V is an immutable string. Nil for any other value."
    (when (= :string (type-of v)) (cluster:parse (string/codepoints v))))

  (defn clusters [most &named @min]
    "A generator of an array of MIN to MOST strings, each one grapheme
     cluster, no two of which join when one follows the other; MIN is 0 by
     default. Each head follows the state the cluster before it left."
    (default min 0)
    (errors:expect-sizes "string" min most)
    (fn [draw]
      (var state :break)
      (draw (fn [draw]
              (let [out @[]]
                (assign state (cluster:cluster state out draw))
                (string/from-codepoints out))) min most)))

  (defn string-of [most &named @min]
    "A generator of a string of MIN to MOST grapheme clusters; MIN is 0 by
     default. It draws the clusters as (draw cluster MIN MOST), so the
     shrinker can delete one."
    (default min 0)
    (let [parts (clusters most :min min)
          forward (fn [draw] (string/join (parts draw) ""))]
      (reflect:reflective forward
                          (fn [v]
                            (let [[count choices] (or (parsed v) [-1 nil])]
                              (when (and (<= min count) (<= count most))
                                (freeze (concat [(- count min)] choices))))))))

  (defn grapheme []
    "A generator of a string of one grapheme cluster, drawn as the first
     cluster of a text."
    (let [forward (fn [draw]
                    (let [out @[]]
                      (cluster:cluster :break out draw)
                      (string/from-codepoints out)))]
      (reflect:reflective forward
                          (fn [v]
                            (let [[count choices] (or (parsed v) [-1 nil])]
                              (when (= 1 count) choices))))))

  (defn codepoint [& classes]
    "A generator of an integer: a scalar value of one of the break classes
     CLASSES, each class as often as any other. With no class, a scalar
     value of any class, drawn as the head of a text's first cluster."
    (each class in classes
      (errors:expect (keyword? class) "codepoint" "each class to be a keyword"
                     class)
      (errors:expect (first (protect (cluster:ranges class))) "codepoint"
                     "each class to be a break class" class))
    (let [named (apply array classes)
          count (length named)
          forward (if (= 0 count)
                    (fn [draw]
                      (let [h (cluster:heads :break)]
                        (cluster:point (get h:kinds (draw h:weights)) draw)))
                    (fn [draw]
                      (cluster:point (get named (if (= 1 count) 0 (draw count)))
                                     draw)))]
      (reflect:reflective forward
                          (fn [v]
                            (let [ks (if (= 0 count)
                                       ((cluster:heads :break) :kinds)
                                       named)
                                  at (when (int? v) (cluster:found ks v))]
                              (when at
                                (if (= 1 count)
                                  (get at 2)
                                  (freeze (concat [(get at 0)] (get at 2))))))))))

  (defn letter [draw]
    "A code point from a to z."
    (+ 0x61 (draw 26)))

  (defn keyword-of [most &named @min]
    "A generator of a keyword of MIN to MOST letters from a to z; MIN is 1
     by default."
    (default min 1)
    (errors:expect (and (int? min) (int? most) (<= 1 min) (<= min most))
                   "keyword" "1 <= min <= max" (string min " and " most))
    (let [forward (fn [draw]
                    (keyword (string/from-codepoints (draw letter min most))))]
      (reflect:reflective forward
                          (fn [v]
                            (let [cps (when (keyword? v)
                                        (string/codepoints (string v)))]
                              (when (and cps (<= min (length cps))
                                      (<= (length cps) most)
                                      (all? (fn [cp] (<= 0x61 cp 0x7a)) cps))
                                (freeze (concat [(- (length cps) min)]
                                          (map (fn [cp] (- cp 0x61)) cps)))))))))

  {:clusters clusters
   :string string-of
   :grapheme grapheme
   :codepoint codepoint
   :keyword keyword-of})
