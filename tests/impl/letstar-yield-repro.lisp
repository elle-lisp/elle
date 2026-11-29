#!/usr/bin/env elle
(elle/epoch 19)
# audited: 2026-11-29
# A struct a `let*` body stores into an outer table outlives the scope, while another fiber reads it.
# docs/impl/region/model.md
#
# `let*` nests one `let` per binding, so the innermost scope's body does
# not suspend even though an earlier binding does. The counter-factual:
# releasing that scope's allocations at its end frees the struct
# `store-in-table` built, and the reader's `get` meets freed memory.

(defn make-table []
  @{})

(defn store-in-table [table key value]
  "Create a heap struct and store it in an external table."
  (put table key @{:data value :ts (clock/monotonic)}))

(defn timed-op [table thunk &named attributes]
  "let* where second binding yields, body stores heap objects externally."
  (let* [start (clock/monotonic)
         result (thunk)
         elapsed (- (clock/monotonic) start)]
    (store-in-table table "latest" elapsed)
    result))

(def @table (make-table))
(def @errors @[])

# Background fiber that reads the table
(def reader
  (ev/spawn (fn []
              (def @checks 0)
              (while (< checks 200)
                (ev/sleep 0.001)
                (let [entry (get table "latest")]
                  (when entry
                    (let [[ok? err] (protect (get entry :data))]
                      (unless ok?
                        (push errors err)
                        (break)))))
                (assign checks (+ checks 1))))))

# Run many timed operations
(def @i 0)
(while (< i 50)
  (timed-op table
            (fn []
              (ev/sleep 0.001)
              :done) :attributes {:method "GET"})
  (assign i (+ i 1)))

(ev/sleep 0.05)

(assert (empty? errors)
        (string "use-after-free detected: " (string/join (freeze errors) "; ")))
(println "PASS: let* + yield + external heap store")
