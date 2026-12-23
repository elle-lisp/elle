(elle/epoch 22)
; audited: 2026-12-23
; Every fence of the spec documents that no group names holds its claims, and its source compiles to its function.
; docs/spec.md
;
; The counter-factual: `make doctest` only builds each document's module, so a
; fence whose claim went false, or whose source does not compile, would pass
; it. This file stops at the first such fence. A source whose function bears
; no name, as an anonymous closure does, still compiles and passes its check,
; and the census, which no gate runs, stops on it for want of the function.

(def spec ((import "./spec/fences.lisp")))

; deferred calls its thunk at its own first call alone, under the loader in
; force where deferred ran. The counter-factual: a thunk called at once, at
; each call, or under the loader of the call fails one of these.
(def {:deferred deferred} ((import "../../docs/spec.md")))
(def @calls 0)
(def later
  (parameterize ((*loader* (fn [request] {:spec (get request :spec)})))
    (deferred (fn []
                (assign calls (+ calls 1))
                (import "./nowhere")))))
(assert (= 0 calls) "deferred calls no thunk before its function is called")
(assert (= "./nowhere" (get (later) :spec))
        "the thunk imports under the loader in force where deferred ran")
(later)
(assert (= 1 calls) "deferred calls its thunk once")

; Every document lies in one test file. A group's documents are in its own, and
; the rest are here. The counter-factual: a group with no file, or a document
; in two groups, is checked never or twice, and every file still passes.
(def dir (path/parent (get (meta/location) :file)))
(def grouped (mapcat (fn [[_ files]] files) (->array (pairs spec:groups))))
(each name in (keys spec:groups)
  (assert (file-exists? (path/join dir (string "spec-" (string name) ".lisp")))
          (string "the group " name " has a test file")))
(assert (= (length grouped) (length (set ...grouped)))
        "no document lies in two groups")
(assert (= (spec:documents) (sort (concat (spec:ungrouped) grouped)))
        "the groups and the rest are every document")

(assert (< 0 (spec:check-documents (spec:ungrouped)))
        "the documents no group names hold a fence")

(println "spec: ok")
