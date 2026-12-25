(elle/epoch 22)
; audited: 2026-12-23
;; A property's key, the stored cases the setting :check-cases names for it, and the line that reports a new case.
;; docs/stdlib/check/store.md
;; docs/stdlib/check/fence.md
;; docs/stdlib/check/overview.md

(fn [&named settings]
  (defn key-of [prop]
    "The key of PROP: its origin as the text file:line:col, or nil when PROP
     has no origin."
    (when-let [at (meta/origin prop)]
      (string (at :file) ":" (at :line) ":" (at :col))))

  (defn cases-for [key]
    "The choices of each case the setting :check-cases names for KEY, in
     order. None for a nil KEY, or when the text is nil."
    (let [text (when key (settings:setting :check-cases))]
      (if (nil? text)
        []
        (map (fn [c] (get c "choices"))
             (filter (fn [c] (= key (get c "origin"))) (json/parse text))))))

  (defn report [key choices]
    "Print the check-case line that reports the case CHOICES of the property
     whose key is KEY."
    (println (string "check-case "
                     (json/serialize {:origin key :choices choices}))))

  {:key-of key-of :cases-for cases-for :report report})
